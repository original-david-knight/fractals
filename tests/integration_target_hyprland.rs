use std::env;
use std::fs;
use std::path::PathBuf;

use fractals::app::monitor::{focused_monitor_candidates, query_hyprland_monitors};
use fractals::app::{
    AppCommand, AppState, ExportController, ExportControllerOptions, ExportRuntimeContext,
    KeyboardAction,
};
use fractals::config::{ExportResolutionPolicy, PixelDimensions, RuntimeConfig};
use fractals::export::{ExportPathPolicy, pixel_sha256, read_rgba_png};
use fractals::palette::PaletteSeed;
use fractals::renderer::{RenderBackendUsed, RendererBackend};
use serde_json::json;

#[test]
fn target_hyprland_active_monitor_physical_pixel_export() {
    if env::var_os("FRACTALS_TARGET_HYPRLAND_VERIFY").is_none() {
        eprintln!(
            "skipping target Hyprland verification; FRACTALS_TARGET_HYPRLAND_VERIFY is not set"
        );
        return;
    }

    let artifact_dir = env::var_os("FRACTALS_TARGET_HYPRLAND_ARTIFACT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".vibedrive/artifacts/verification/target-hyprland"));
    fs::create_dir_all(&artifact_dir).unwrap();

    let export_iterations = env::var("FRACTALS_TARGET_HYPRLAND_EXPORT_ITERATIONS")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(8);
    let monitors = query_hyprland_monitors().unwrap();
    let candidates = focused_monitor_candidates(None, Vec::new(), None, monitors.clone());
    let active_monitor = candidates
        .active_monitor()
        .cloned()
        .expect("hyprctl should report an active monitor");
    assert!(
        active_monitor.focused,
        "target check should use the focused Hyprland monitor"
    );

    let render_resolution = PixelDimensions::new(320, 180).unwrap();
    let mut config = RuntimeConfig::default();
    config.quality.export_iterations = export_iterations;
    assert_eq!(
        config.export_resolution_policy,
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels
    );

    let mut state =
        AppState::with_palette_seed(config.clone(), render_resolution, PaletteSeed::new(0x5eed));
    let outcome = state.apply_action(KeyboardAction::RequestExport);
    let AppCommand::RequestExport(request) = &outcome.commands[0] else {
        panic!("P-triggered export did not emit an export request");
    };
    assert_eq!(
        request.quality.export_resolution_policy,
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels
    );

    let output = artifact_dir.join("active-monitor-export.png");
    let controller = ExportController::new(
        ExportControllerOptions::new(config.quality.clone())
            .with_path_policy(ExportPathPolicy::exact_path(&output))
            .with_renderer_backend(RendererBackend::Auto),
    );
    let context = ExportRuntimeContext {
        render_resolution,
        active_monitor: Some(active_monitor.clone()),
        monitor_candidates: candidates,
    };
    let exported = controller
        .export_for_runtime_context(request, &context)
        .expect("target active-monitor export should succeed");
    let decoded = read_rgba_png(&output).unwrap();

    assert_eq!(exported.dimensions, active_monitor.physical_size);
    assert_eq!(decoded.dimensions, active_monitor.physical_size);
    assert_eq!(exported.pixel_sha256, pixel_sha256(&decoded.pixels));

    let evidence = json!({
        "status": "done",
        "target": "hyprland",
        "output": output,
        "monitor": {
            "name": active_monitor.name,
            "physical_size": active_monitor.physical_size.to_string(),
            "position": {"x": active_monitor.position.x, "y": active_monitor.position.y},
            "scale_factor": active_monitor.scale_factor,
            "focused": active_monitor.focused,
            "source": active_monitor.source.to_string(),
        },
        "render_resolution": render_resolution.to_string(),
        "export_resolution_policy": "active-monitor-physical-pixels",
        "export_iterations": export_iterations,
        "exported_dimensions": exported.dimensions.to_string(),
        "pixel_sha256": exported.pixel_sha256,
        "backend": render_backend_label(exported.instrumentation.backend),
        "precision": exported.instrumentation.precision.to_string(),
        "adapter_name": exported.instrumentation.adapter_name,
        "adapter_backend": exported.instrumentation.adapter_backend,
        "fallback_reason": exported.instrumentation.fallback_reason,
    });
    fs::write(
        artifact_dir.join("target-active-monitor-export.json"),
        serde_json::to_vec_pretty(&evidence).unwrap(),
    )
    .unwrap();
}

fn render_backend_label(backend: RenderBackendUsed) -> &'static str {
    match backend {
        RenderBackendUsed::Gpu => "gpu",
        RenderBackendUsed::CpuFallback => "cpu-fallback",
        RenderBackendUsed::CpuRequested => "cpu-requested",
    }
}
