use fractals::app::{
    AppCommand, AppState, ExportController, ExportControllerOptions, KeyboardAction, KeyboardInput,
    KeyboardKey,
};
use fractals::config::{
    ExportResolutionPolicy, PersistencePolicy, PixelDimensions, QualityConfig, RuntimeConfig,
};
use fractals::export::{ExportPathPolicy, pixel_sha256, read_rgba_png};
use fractals::palette::PaletteSeed;
use fractals::renderer::{OffscreenRenderer, RendererBackend};
use fractals::ui::{OverlayRenderRequest, render_overlay_capture};
use tempfile::tempdir;

#[test]
fn exported_png_contains_only_fractal_pixels_without_overlay_or_status_text() {
    let temp = tempdir().unwrap();
    let output = temp.path().join("pure.png");
    let dimensions = PixelDimensions::new(160, 90).unwrap();
    let config = runtime_config(96, ExportResolutionPolicy::ActiveMonitorPhysicalPixels);
    let mut state =
        AppState::with_palette_seed(config.clone(), dimensions, PaletteSeed::new(0x5eed));
    state.apply_action(KeyboardAction::ToggleHelpOverlay);
    state.apply_action(KeyboardAction::ToggleDetailsOverlay);
    state
        .status_mut()
        .set_non_critical_message("render refined");
    state
        .status_mut()
        .report_export_failure("previous export failure");

    let outcome = state
        .apply_keyboard_input(KeyboardInput::new(KeyboardKey::character('p')))
        .expect("P emits export action");
    let AppCommand::RequestExport(request) = &outcome.commands[0] else {
        panic!("P should emit a request export command");
    };
    let controller = ExportController::new(
        ExportControllerOptions::new(config.quality.clone())
            .with_path_policy(ExportPathPolicy::exact_path(&output))
            .with_renderer_backend(RendererBackend::CpuOnly),
    );

    let exported = controller.export(request, Some(dimensions)).unwrap();
    let exported_png = read_rgba_png(&output).unwrap();
    let direct_request = controller
        .render_request(request, Some(dimensions))
        .unwrap();
    let direct_fractal = OffscreenRenderer::new(RendererBackend::CpuOnly)
        .render(&direct_request)
        .unwrap();

    assert_eq!(exported_png.dimensions, dimensions);
    assert_eq!(exported.pixel_sha256, pixel_sha256(&exported_png.pixels));
    assert_eq!(exported_png.pixels, direct_fractal.pixels);

    let mut help_state =
        AppState::with_palette_seed(config.clone(), dimensions, PaletteSeed::new(0x5eed));
    help_state.apply_action(KeyboardAction::ToggleHelpOverlay);
    assert_overlay_capture_differs("help", &exported_png.pixels, &help_state, dimensions);

    let mut details_state =
        AppState::with_palette_seed(config.clone(), dimensions, PaletteSeed::new(0x5eed));
    details_state.apply_action(KeyboardAction::ToggleDetailsOverlay);
    assert_overlay_capture_differs("details", &exported_png.pixels, &details_state, dimensions);

    let mut error_state =
        AppState::with_palette_seed(config.clone(), dimensions, PaletteSeed::new(0x5eed));
    error_state
        .status_mut()
        .report_export_failure("png write failed");
    assert_overlay_capture_differs("error", &exported_png.pixels, &error_state, dimensions);

    let mut status_state =
        AppState::with_palette_seed(config, dimensions, PaletteSeed::new(0x5eed));
    status_state
        .status_mut()
        .set_non_critical_message("render refined");
    let status_capture = render_overlay_capture(
        &exported_png.pixels,
        &OverlayRenderRequest::new(status_state.snapshot(), dimensions),
    )
    .unwrap();
    assert!(status_capture.document.non_critical_status_present);
    assert!(!status_capture.document.non_critical_status_interrupts);
    assert!(
        !status_capture
            .document
            .contains_text_case_insensitive("render refined")
    );
    assert_eq!(status_capture.pixels, exported_png.pixels);
}

fn assert_overlay_capture_differs(
    label: &str,
    exported_pixels: &[u8],
    state: &AppState,
    dimensions: PixelDimensions,
) {
    let capture = render_overlay_capture(
        exported_pixels,
        &OverlayRenderRequest::new(state.snapshot(), dimensions),
    )
    .unwrap();

    assert!(
        !capture.document.visible_text.is_empty(),
        "{label} overlay should have visible text"
    );
    assert_ne!(
        capture.pixels, exported_pixels,
        "{label} overlay pixels should not be present in the exported PNG"
    );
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
