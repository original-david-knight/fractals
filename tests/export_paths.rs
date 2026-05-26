use std::path::Path;
use std::path::PathBuf;

use fractals::app::{
    AppCommand, AppState, ExportController, ExportControllerOptions, KeyboardAction, KeyboardInput,
    KeyboardKey,
};
use fractals::config::{
    ExportResolutionPolicy, PersistencePolicy, PixelDimensions, QualityConfig, RuntimeConfig,
};
use fractals::export::{
    ExportPathPolicy, current_export_timestamp, pictures_directory_for_home, read_rgba_png,
    timestamped_png_filename_at,
};
use fractals::palette::PaletteSeed;
use fractals::renderer::RendererBackend;
use tempfile::tempdir;
use time::macros::datetime;

#[test]
fn default_destination_is_home_pictures_with_timestamped_png_names() {
    let home = Path::new("/home/example");
    let timestamp = datetime!(2026-05-04 12:34:56.789 UTC);
    let filename = timestamped_png_filename_at(timestamp).unwrap();

    assert_eq!(pictures_directory_for_home(home), home.join("Pictures"));
    assert_eq!(filename, "fractals-20260504-123456-789.png");
    assert!(filename.ends_with(".png"));
    assert!(
        ExportPathPolicy::TimestampedDirectory(home.join("Pictures"))
            .resolve_path_at(timestamp)
            .unwrap()
            .ends_with(home.join("Pictures").join(filename))
    );

    let default_path = ExportPathPolicy::TimestampedPictures
        .resolve_path_at(current_export_timestamp())
        .unwrap();
    assert_eq!(
        default_path.parent().unwrap().file_name().unwrap(),
        "Pictures"
    );
    assert_eq!(
        default_path.extension().and_then(|ext| ext.to_str()),
        Some("png")
    );
}

#[test]
fn controller_writes_png_to_temp_destination_without_user_pictures() {
    let temp = tempdir().unwrap();
    let output = temp.path().join("export.png");
    let dimensions = PixelDimensions::new(96, 54).unwrap();
    let config = runtime_config(72, ExportResolutionPolicy::ActiveMonitorPhysicalPixels);
    let mut state =
        AppState::with_palette_seed(config.clone(), dimensions, PaletteSeed::new(0xabc123));
    let outcome = state
        .apply_keyboard_input(KeyboardInput::new(KeyboardKey::character('p')))
        .expect("P emits an action");
    let AppCommand::RequestExport(request) = &outcome.commands[0] else {
        panic!("P should emit a request export command");
    };
    let controller = ExportController::new(
        ExportControllerOptions::new(config.quality.clone())
            .with_path_policy(ExportPathPolicy::exact_path(&output))
            .with_renderer_backend(RendererBackend::CpuOnly),
    );
    let render_request = controller
        .render_request(request, Some(dimensions))
        .unwrap();

    let exported = controller.export(request, Some(dimensions)).unwrap();
    let decoded = read_rgba_png(&output).unwrap();

    assert_eq!(render_request.quality.iterations, 72);
    assert_eq!(
        render_request.quality.palette_iterations,
        config.quality.live_iterations
    );
    assert_eq!(exported.path, output);
    assert_eq!(exported.dimensions, dimensions);
    assert_eq!(decoded.dimensions, dimensions);
    assert_eq!(exported.palette_seed, PaletteSeed::new(0xabc123));
    assert_eq!(exported.capture.palette_seed, PaletteSeed::new(0xabc123));
    assert_eq!(exported.capture.dimensions, dimensions);
    assert_eq!(exported.capture.iterations, 72);
    assert!(!decoded.pixels.is_empty());
}

#[test]
fn export_errors_flow_through_existing_status_channel_without_success_message() {
    let dimensions = PixelDimensions::new(64, 36).unwrap();
    let config = runtime_config(48, ExportResolutionPolicy::ActiveMonitorPhysicalPixels);
    let mut state = AppState::with_palette_seed(config.clone(), dimensions, PaletteSeed::new(7));
    let outcome = state
        .apply_keyboard_input(KeyboardInput::new(KeyboardKey::character('p')))
        .unwrap();
    let AppCommand::RequestExport(request) = &outcome.commands[0] else {
        panic!("P should emit a request export command");
    };
    let controller = ExportController::new(
        ExportControllerOptions::new(config.quality.clone())
            .with_path_policy(ExportPathPolicy::exact_path("unused.png"))
            .with_renderer_backend(RendererBackend::CpuOnly),
    );

    let error = controller
        .export_and_record_status(request, None, state.status_mut())
        .expect_err("default monitor policy needs an active monitor");

    assert!(error.to_string().contains("active monitor"));
    assert!(
        state
            .status()
            .export_error()
            .is_some_and(|error| error.message.contains("active monitor"))
    );
    assert!(state.status().message().is_none());
}

#[test]
fn explicit_export_size_overrides_monitor_and_preserves_viewport_center_without_letterboxing() {
    let render_resolution = PixelDimensions::new(800, 450).unwrap();
    let explicit = PixelDimensions::new(320, 123).unwrap();
    let active_monitor = PixelDimensions::new(5120, 2880).unwrap();
    let config = runtime_config(80, ExportResolutionPolicy::Explicit(explicit));
    let mut state =
        AppState::with_palette_seed(config.clone(), render_resolution, PaletteSeed::new(99));
    state.apply_action(KeyboardAction::Pan(fractals::fractal::PanDirection::Right));
    state.apply_action(KeyboardAction::Zoom(fractals::fractal::ZoomDirection::In));
    let snapshot = state.explorer().snapshot();
    let outcome = state
        .apply_keyboard_input(KeyboardInput::new(KeyboardKey::character('p')))
        .unwrap();
    let AppCommand::RequestExport(request) = &outcome.commands[0] else {
        panic!("P should emit a request export command");
    };
    let controller = ExportController::new(
        ExportControllerOptions::new(config.quality.clone())
            .with_path_policy(ExportPathPolicy::exact_path("unused.png"))
            .with_renderer_backend(RendererBackend::CpuOnly),
    );

    let render_request = controller
        .render_request(request, Some(active_monitor))
        .expect("explicit dimensions do not need active monitor");
    let extents = render_request.coordinate_extents();

    assert_eq!(render_request.target_dimensions, explicit);
    assert_eq!(extents.center, snapshot.fractal.viewport.center());
    assert_approx_eq(extents.width, snapshot.fractal.viewport.plane_width());
    assert_approx_eq(
        extents.height,
        snapshot.fractal.viewport.plane_width() / (320.0 / 123.0),
    );
}

#[test]
fn export_pipeline_does_not_invoke_wallpaper_setting_tools() {
    let source_files = collect_rust_files(Path::new("src"));
    let banned = [
        "hyprpaper",
        "swww",
        "swaybg",
        "feh --bg",
        "hyprctl wallpaper",
        "set_wallpaper",
        "setwallpaper",
    ];

    for path in source_files {
        let contents = std::fs::read_to_string(&path).unwrap();
        let lowercase = contents.to_ascii_lowercase();
        for term in banned {
            assert!(
                !lowercase.contains(term),
                "{} contains wallpaper-setting term `{term}`",
                path.display()
            );
        }
    }
}

fn runtime_config(export_iterations: u32, policy: ExportResolutionPolicy) -> RuntimeConfig {
    RuntimeConfig {
        quality: QualityConfig {
            export_iterations,
            ..QualityConfig::default()
        },
        export_resolution_policy: policy,
        smoke_palette_seed: None,
        persistence: PersistencePolicy::RuntimeOnly,
    }
}

fn assert_approx_eq(actual: f64, expected: f64) {
    let difference = (actual - expected).abs();
    assert!(
        difference <= 1.0e-12,
        "expected {actual} to equal {expected}; difference was {difference}"
    );
}

fn collect_rust_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_rust_files_into(root, &mut files);
    files
}

fn collect_rust_files_into(root: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_rust_files_into(&path, files);
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("rs") {
            files.push(path);
        }
    }
}
