use fractals::app::monitor::{
    MonitorInfo, MonitorInfoSource, MonitorPosition, PhysicalPoint, WindowPhysicalFrame,
    focused_monitor_candidates,
};
use fractals::app::runtime::{ExportControllerRuntimeHooks, dispatch_runtime_commands_with_status};
use fractals::app::{AppCommand, AppState, KeyboardInput, KeyboardKey};
use fractals::config::{
    ExportResolutionPolicy, PersistencePolicy, PixelDimensions, QualityConfig, RuntimeConfig,
};
use fractals::export::{ExportPathPolicy, read_rgba_png};
use fractals::palette::PaletteSeed;
use fractals::renderer::RendererBackend;
use fractals::ui::{OverlayRenderRequest, build_overlay_document};
use tempfile::tempdir;

#[test]
fn p_dispatch_exports_png_with_active_monitor_resolution_and_export_quality() {
    let temp = tempdir().unwrap();
    let output = temp.path().join("p-export.png");
    let render_resolution = PixelDimensions::new(80, 45).unwrap();
    let active_monitor_resolution = PixelDimensions::new(48, 27).unwrap();
    let config = runtime_config(37, ExportResolutionPolicy::ActiveMonitorPhysicalPixels);
    let mut state =
        AppState::with_palette_seed(config.clone(), render_resolution, PaletteSeed::new(0x5eed));
    state
        .status_mut()
        .report_export_failure("stale export error");
    let outcome = state
        .apply_keyboard_input(KeyboardInput::new(KeyboardKey::character('p')))
        .expect("P should dispatch to export");
    let AppCommand::RequestExport(request) = &outcome.commands[0] else {
        panic!("P should emit a request export command");
    };
    let monitor_candidates =
        active_monitor_candidates(active_monitor_resolution, render_resolution);
    let mut hooks = ExportControllerRuntimeHooks::with_options(
        fractals::app::ExportControllerOptions::new(config.quality.clone())
            .with_path_policy(ExportPathPolicy::exact_path(&output))
            .with_renderer_backend(RendererBackend::CpuOnly),
    );

    let effects = dispatch_runtime_commands_with_status(
        &outcome.commands,
        &mut state,
        &monitor_candidates,
        &mut hooks,
    );
    let decoded = read_rgba_png(&output).unwrap();
    let exported = hooks
        .successful_exports()
        .first()
        .expect("runtime hook should invoke export controller");

    assert!(effects.export_requested);
    assert!(hooks.export_errors().is_empty());
    assert!(state.status().export_error().is_none());
    assert_eq!(request.quality.current_render_resolution, render_resolution);
    assert_eq!(decoded.dimensions, active_monitor_resolution);
    assert_eq!(exported.path, output);
    assert_eq!(exported.dimensions, active_monitor_resolution);
    assert_eq!(exported.capture.dimensions, active_monitor_resolution);
    assert_eq!(exported.capture.iterations, 37);
}

#[test]
fn p_dispatch_records_export_failure_for_overlay_visibility() {
    let temp = tempdir().unwrap();
    let output = temp.path().join("not-written.png");
    let render_resolution = PixelDimensions::new(80, 45).unwrap();
    let config = runtime_config(23, ExportResolutionPolicy::ActiveMonitorPhysicalPixels);
    let mut state =
        AppState::with_palette_seed(config.clone(), render_resolution, PaletteSeed::new(0x1234));
    let outcome = state
        .apply_keyboard_input(KeyboardInput::new(KeyboardKey::character('p')))
        .expect("P should dispatch to export");
    let monitor_candidates = focused_monitor_candidates(None, Vec::new(), None, Vec::new());
    let mut hooks = ExportControllerRuntimeHooks::with_options(
        fractals::app::ExportControllerOptions::new(config.quality.clone())
            .with_path_policy(ExportPathPolicy::exact_path(&output))
            .with_renderer_backend(RendererBackend::CpuOnly),
    );

    let effects = dispatch_runtime_commands_with_status(
        &outcome.commands,
        &mut state,
        &monitor_candidates,
        &mut hooks,
    );
    let document = build_overlay_document(&OverlayRenderRequest::new(
        state.snapshot(),
        render_resolution,
    ));

    assert!(effects.export_requested);
    assert!(hooks.successful_exports().is_empty());
    assert!(
        hooks
            .export_errors()
            .iter()
            .any(|error| error.contains("active monitor"))
    );
    assert!(!output.exists());
    assert!(
        state
            .status()
            .export_error()
            .is_some_and(|error| error.message.contains("active monitor"))
    );
    assert!(document.contains_text_case_insensitive("Export Error"));
    assert!(document.contains_text_case_insensitive("active monitor"));
}

fn active_monitor_candidates(
    active_monitor_resolution: PixelDimensions,
    render_resolution: PixelDimensions,
) -> fractals::app::FocusedMonitorCandidates {
    let monitor = MonitorInfo::new(
        Some("test-active".to_owned()),
        active_monitor_resolution,
        MonitorPosition::new(0, 0),
        1.0,
        MonitorInfoSource::TestFixture,
    )
    .with_focused(true);

    focused_monitor_candidates(
        Some(monitor.clone()),
        vec![monitor],
        Some(WindowPhysicalFrame::new(
            PhysicalPoint::new(0, 0),
            render_resolution,
        )),
        Vec::new(),
    )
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
