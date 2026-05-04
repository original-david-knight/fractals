use fractals::app::{AppState, KeyboardAction};
use fractals::config::{ExportResolutionPolicy, PixelDimensions, RuntimeConfig};
use fractals::fractal::PanDirection;
use fractals::palette::PaletteSeed;
use fractals::ui::{
    DETAILS_REQUIRED_LABELS, HELP_CONTROL_ENTRIES, OverlayRenderRequest, build_overlay_document,
    render_overlay_capture,
};

#[test]
fn default_overlay_document_has_no_visible_chrome() {
    let state = test_state(RuntimeConfig::default());
    let document = build_overlay_document(&OverlayRenderRequest::new(
        state.snapshot(),
        PixelDimensions::new(800, 450).unwrap(),
    ));

    assert!(document.panels.is_empty());
    assert!(document.visible_text.is_empty());
    assert!(!document.export_success_confirmation_visible);
}

#[test]
fn help_overlay_lists_every_supported_keyboard_control() {
    let mut state = test_state(RuntimeConfig::default());
    state.apply_action(KeyboardAction::ToggleHelpOverlay);

    let document = build_overlay_document(&OverlayRenderRequest::new(
        state.snapshot(),
        PixelDimensions::new(800, 450).unwrap(),
    ));
    let labels = document.labels();

    for entry in HELP_CONTROL_ENTRIES {
        assert!(
            labels.iter().any(|label| label == entry.key),
            "missing help key label {}",
            entry.key
        );
    }
}

#[test]
fn details_overlay_shows_required_snapshot_and_quality_fields() {
    let config = RuntimeConfig {
        export_resolution_policy: ExportResolutionPolicy::Explicit(
            PixelDimensions::new(3840, 2160).unwrap(),
        ),
        ..RuntimeConfig::default()
    };
    let mut state = test_state(config);
    state.apply_action(KeyboardAction::Pan(PanDirection::Right));
    state.apply_action(KeyboardAction::ToggleDetailsOverlay);

    let document = build_overlay_document(&OverlayRenderRequest::new(
        state.snapshot(),
        PixelDimensions::new(800, 450).unwrap(),
    ));
    let labels = document.labels();

    for label in DETAILS_REQUIRED_LABELS {
        assert!(
            labels.iter().any(|visible| visible == label),
            "missing details label {label}"
        );
    }
    assert!(document.contains_text_case_insensitive("ITERATIONS: 160"));
    assert!(document.contains_text_case_insensitive("EXPORT ITERATIONS: 2048"));
    assert!(document.contains_text_case_insensitive("PALETTE SEED: 0x0000000000001234"));
    assert!(document.contains_text_case_insensitive("RENDER RESOLUTION: 800x450"));
    assert!(document.contains_text_case_insensitive("EXPORT RESOLUTION: 3840x2160"));
}

#[test]
fn details_overlay_can_show_resolved_active_monitor_export_resolution() {
    let mut state = test_state(RuntimeConfig::default());
    state.apply_action(KeyboardAction::ToggleDetailsOverlay);

    let document = build_overlay_document(
        &OverlayRenderRequest::new(state.snapshot(), PixelDimensions::new(800, 450).unwrap())
            .with_resolved_export_resolution(PixelDimensions::new(2560, 1440).unwrap()),
    );

    assert!(document.contains_text_case_insensitive("EXPORT RESOLUTION: 2560x1440 active monitor"));
}

#[test]
fn status_errors_are_visible_but_success_and_noncritical_messages_do_not_interrupt() {
    let mut state = test_state(RuntimeConfig::default());
    state
        .status_mut()
        .report_initialization_failure("wgpu adapter unavailable");
    state.status_mut().report_export_failure("png write failed");
    state
        .status_mut()
        .set_non_critical_message("render refined");

    let document = build_overlay_document(&OverlayRenderRequest::new(
        state.snapshot(),
        PixelDimensions::new(800, 450).unwrap(),
    ));

    assert!(document.contains_text_case_insensitive("Initialization Error"));
    assert!(document.contains_text_case_insensitive("Export Error"));
    assert!(document.non_critical_status_present);
    assert!(!document.non_critical_status_interrupts);
    assert!(!document.contains_text_case_insensitive("render refined"));

    let mut success_state = test_state(RuntimeConfig::default());
    success_state
        .status_mut()
        .report_export_failure("old failure");
    success_state.status_mut().record_export_success();
    let success_document = build_overlay_document(&OverlayRenderRequest::new(
        success_state.snapshot(),
        PixelDimensions::new(800, 450).unwrap(),
    ));
    assert!(!success_document.export_success_confirmation_visible);
    assert!(!success_document.contains_text_case_insensitive("export success"));
}

#[test]
fn overlay_text_passes_contrast_on_bright_backgrounds() {
    let mut state = test_state(RuntimeConfig::default());
    state.apply_action(KeyboardAction::ToggleHelpOverlay);
    let dimensions = PixelDimensions::new(800, 450).unwrap();
    let bright_background = vec![255; (dimensions.width * dimensions.height * 4) as usize];

    let capture = render_overlay_capture(
        &bright_background,
        &OverlayRenderRequest::new(state.snapshot(), dimensions),
    )
    .expect("overlay capture should render");

    assert!(capture.contrast_report.sample_count > 0);
    assert!(
        capture.contrast_report.minimum_contrast >= 4.5,
        "minimum contrast was {}",
        capture.contrast_report.minimum_contrast
    );
    assert!(capture.contrast_report.failures.is_empty());
}

fn test_state(config: RuntimeConfig) -> AppState {
    AppState::with_palette_seed(
        config,
        PixelDimensions::new(800, 450).unwrap(),
        PaletteSeed::new(0x1234),
    )
}
