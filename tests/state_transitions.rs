use std::time::Duration;

use fractals::app::state::CONTINUOUS_NAVIGATION_STEPS_PER_SECOND;
use fractals::app::{
    ActionContext, AppCommand, AppState, FullscreenRequest, KeyboardAction, KeyboardInput,
    KeyboardKey, OverlayKind, StatusErrorKind,
};
use fractals::config::{ExportResolutionPolicy, PixelDimensions, RuntimeConfig};
use fractals::fractal::{
    DEFAULT_JULIA_PARAMETER, FractalMode, JuliaComponent, JuliaEditStepSize, PanDirection,
    SignedStep, ZOOM_STEP_FACTOR, ZoomDirection,
};
use fractals::palette::PaletteSeed;
use fractals::quality::AdaptiveActivity;

#[test]
fn pan_and_zoom_actions_update_viewport_and_mark_quality_moving() {
    let mut state = test_state();
    let start = state.explorer().fractal().center();
    let pan_step = state.explorer().fractal().pan_step();

    let pan = state.apply_action(KeyboardAction::Pan(PanDirection::Right));
    assert!(pan.state_changed);
    assert!(pan.commands.is_empty());
    assert_approx_eq(state.explorer().fractal().center().re, start.re + pan_step);
    assert_approx_eq(state.explorer().fractal().center().im, start.im);
    assert_eq!(
        state.quality().adaptive_activity(),
        AdaptiveActivity::Moving
    );

    let zoom = state.apply_action(KeyboardAction::Zoom(ZoomDirection::In));
    assert!(zoom.state_changed);
    assert!(zoom.commands.is_empty());
    assert!(state.explorer().fractal().zoom_scale() > 1.0);
}

#[test]
fn continuous_navigation_actions_scale_by_elapsed_time() {
    let mut state = test_state();
    let start = state.explorer().fractal().center();
    let pan_step = state.explorer().fractal().pan_step();
    let elapsed = Duration::from_millis(100);
    let expected_steps = elapsed.as_secs_f64() * CONTINUOUS_NAVIGATION_STEPS_PER_SECOND;

    let pan = state
        .apply_continuous_action(KeyboardAction::Pan(PanDirection::Right), elapsed)
        .expect("pan supports continuous application");

    assert!(pan.state_changed);
    assert!(pan.commands.is_empty());
    assert!(expected_steps < 1.0);
    assert_approx_eq(
        state.explorer().fractal().center().re,
        start.re + pan_step * expected_steps,
    );
    assert_approx_eq(state.explorer().fractal().center().im, start.im);

    let zoom_start = state.explorer().fractal().zoom_scale();
    state
        .apply_continuous_action(KeyboardAction::Zoom(ZoomDirection::In), elapsed)
        .expect("zoom supports continuous application");
    assert_approx_eq(
        state.explorer().fractal().zoom_scale(),
        zoom_start * ZOOM_STEP_FACTOR.powf(expected_steps),
    );
}

#[test]
fn continuous_julia_parameter_edits_respect_edit_mode_and_elapsed_time() {
    let mut state = test_state();
    let start = state.explorer().fractal().julia_parameter();
    let fine_step = state
        .explorer()
        .fractal()
        .julia_edit_step(JuliaEditStepSize::Fine);
    let elapsed = Duration::from_millis(50);
    let expected_steps = elapsed.as_secs_f64() * CONTINUOUS_NAVIGATION_STEPS_PER_SECOND;
    let action = KeyboardAction::AdjustJuliaParameter {
        component: JuliaComponent::Real,
        direction: SignedStep::Increase,
        step_size: JuliaEditStepSize::Fine,
    };

    let ignored = state
        .apply_continuous_action(action, elapsed)
        .expect("Julia edit supports continuous application");
    assert!(!ignored.state_changed);
    assert_eq!(state.explorer().fractal().julia_parameter(), start);

    state.apply_action(KeyboardAction::ToggleJuliaEditMode);
    let edited = state
        .apply_continuous_action(action, elapsed)
        .expect("Julia edit supports continuous application");

    assert!(edited.state_changed);
    assert_approx_eq(
        state.explorer().fractal().julia_parameter().re,
        start.re + fine_step * expected_steps,
    );
    assert_approx_eq(state.explorer().fractal().julia_parameter().im, start.im);
}

#[test]
fn tab_toggles_mode_and_c_derives_julia_from_mandelbrot_center() {
    let mut state = test_state();
    state.apply_action(KeyboardAction::Pan(PanDirection::Left));
    state.apply_action(KeyboardAction::Pan(PanDirection::Up));
    let center = state.explorer().fractal().center();

    let derive = state.apply_action(KeyboardAction::DeriveJuliaFromMandelbrotCenter);
    assert!(derive.state_changed);
    assert_eq!(state.explorer().fractal().mode(), FractalMode::Julia);
    assert_eq!(state.explorer().fractal().julia_parameter(), center);

    let ignored_in_julia = state.apply_action(KeyboardAction::DeriveJuliaFromMandelbrotCenter);
    assert!(!ignored_in_julia.state_changed);

    let toggle = state.apply_action(KeyboardAction::ToggleFractalMode);
    assert!(toggle.state_changed);
    assert_eq!(state.explorer().fractal().mode(), FractalMode::Mandelbrot);
    assert_eq!(state.explorer().fractal().julia_parameter(), center);
}

#[test]
fn julia_parameter_edits_only_apply_in_edit_mode_with_shift_step_behavior() {
    let mut state = test_state();
    let start = state.explorer().fractal().julia_parameter();
    let fine_step = state
        .explorer()
        .fractal()
        .julia_edit_step(JuliaEditStepSize::Fine);
    let large_step = state
        .explorer()
        .fractal()
        .julia_edit_step(JuliaEditStepSize::Large);

    let ignored = state.apply_action(KeyboardAction::AdjustJuliaParameter {
        component: JuliaComponent::Real,
        direction: SignedStep::Increase,
        step_size: JuliaEditStepSize::Fine,
    });
    assert!(!ignored.state_changed);
    assert_eq!(state.explorer().fractal().julia_parameter(), start);

    state.apply_action(KeyboardAction::ToggleJuliaEditMode);
    assert!(state.interaction().julia_edit_mode());

    state.apply_action(KeyboardAction::AdjustJuliaParameter {
        component: JuliaComponent::Real,
        direction: SignedStep::Increase,
        step_size: JuliaEditStepSize::Fine,
    });
    state.apply_action(KeyboardAction::AdjustJuliaParameter {
        component: JuliaComponent::Imaginary,
        direction: SignedStep::Decrease,
        step_size: JuliaEditStepSize::Large,
    });

    let edited = state.explorer().fractal().julia_parameter();
    assert_approx_eq(edited.re, start.re + fine_step);
    assert_approx_eq(edited.im, start.im - large_step);
    assert_eq!(
        state.quality().adaptive_activity(),
        AdaptiveActivity::Moving
    );
}

#[test]
fn keyboard_input_dispatches_through_the_action_model() {
    let mut state = test_state();
    let start = state.explorer().fractal().center();

    let outcome = state
        .apply_keyboard_input(KeyboardInput::new(KeyboardKey::character('d')))
        .expect("D should dispatch");

    assert_eq!(outcome.action, KeyboardAction::Pan(PanDirection::Right));
    assert!(state.explorer().fractal().center().re > start.re);
}

#[test]
fn palette_regeneration_can_be_seeded_for_deterministic_tests() {
    let mut state = test_state();
    let replacement_seed = PaletteSeed::new(0xfeed_beef);

    let outcome = state.apply_action_with_context(
        KeyboardAction::RegeneratePalette,
        ActionContext::with_palette_seed(replacement_seed),
    );

    assert!(outcome.state_changed);
    assert!(outcome.commands.is_empty());
    assert_eq!(state.explorer().palette().seed(), replacement_seed);
}

#[test]
fn export_request_command_captures_fractal_palette_and_quality_snapshot() {
    let mut state = test_state();
    state.apply_action(KeyboardAction::Pan(PanDirection::Right));
    let expected_explorer = state.explorer().snapshot();
    let expected_quality = state.quality().snapshot();

    let outcome = state.apply_action(KeyboardAction::RequestExport);

    assert!(!outcome.state_changed);
    assert_eq!(outcome.commands.len(), 1);
    let AppCommand::RequestExport(request) = &outcome.commands[0] else {
        panic!("P should request export");
    };
    assert_eq!(request.explorer, expected_explorer);
    assert_eq!(request.quality, expected_quality);
    assert!(state.status().message().is_none());
}

#[test]
fn fullscreen_toggle_and_esc_emit_deterministic_fullscreen_requests() {
    let mut state = test_state();

    let enter = state.apply_action(KeyboardAction::ToggleFullscreen);
    assert!(state.interaction().fullscreen());
    assert_eq!(
        enter.commands,
        vec![AppCommand::SetFullscreen(FullscreenRequest {
            active: true
        })]
    );

    let leave = state.apply_action(KeyboardAction::ToggleFullscreen);
    assert!(!state.interaction().fullscreen());
    assert_eq!(
        leave.commands,
        vec![AppCommand::SetFullscreen(FullscreenRequest {
            active: false
        })]
    );
}

#[test]
fn quit_action_emits_quit_request_without_state_change() {
    let mut state = test_state();

    let outcome = state.apply_action(KeyboardAction::RequestQuit);

    assert!(!outcome.state_changed);
    assert_eq!(
        outcome.commands,
        vec![AppCommand::RequestQuit(Default::default())]
    );
}

#[test]
fn overlay_toggles_are_independent_and_track_the_active_overlay() {
    let mut state = test_state();

    state.apply_action(KeyboardAction::ToggleDetailsOverlay);
    assert!(state.interaction().overlays().details_visible());
    assert_eq!(
        state.interaction().overlays().active(),
        Some(OverlayKind::Details)
    );

    state.apply_action(KeyboardAction::ToggleHelpOverlay);
    assert!(state.interaction().overlays().details_visible());
    assert!(state.interaction().overlays().help_visible());
    assert_eq!(
        state.interaction().overlays().active(),
        Some(OverlayKind::Help)
    );

    state.apply_action(KeyboardAction::ToggleHelpOverlay);
    assert!(state.interaction().overlays().details_visible());
    assert!(!state.interaction().overlays().help_visible());
    assert_eq!(
        state.interaction().overlays().active(),
        Some(OverlayKind::Details)
    );
}

#[test]
fn esc_priority_closes_overlays_before_edit_mode_and_fullscreen() {
    let mut state = test_state();
    state.apply_action(KeyboardAction::ToggleFullscreen);
    state.apply_action(KeyboardAction::ToggleJuliaEditMode);
    state.apply_action(KeyboardAction::ToggleDetailsOverlay);
    state.apply_action(KeyboardAction::ToggleHelpOverlay);

    let close_help = state.apply_action(KeyboardAction::DismissOrLeave);
    assert!(close_help.state_changed);
    assert!(close_help.commands.is_empty());
    assert!(state.interaction().overlays().details_visible());
    assert!(!state.interaction().overlays().help_visible());
    assert!(state.interaction().julia_edit_mode());
    assert!(state.interaction().fullscreen());

    let close_details = state.apply_action(KeyboardAction::DismissOrLeave);
    assert!(close_details.state_changed);
    assert!(!state.interaction().overlays().has_visible_overlay());
    assert!(state.interaction().julia_edit_mode());
    assert!(state.interaction().fullscreen());

    let leave_edit = state.apply_action(KeyboardAction::DismissOrLeave);
    assert!(leave_edit.state_changed);
    assert!(leave_edit.commands.is_empty());
    assert!(!state.interaction().julia_edit_mode());
    assert!(state.interaction().fullscreen());

    let leave_fullscreen = state.apply_action(KeyboardAction::DismissOrLeave);
    assert!(leave_fullscreen.state_changed);
    assert_eq!(
        leave_fullscreen.commands,
        vec![AppCommand::SetFullscreen(FullscreenRequest {
            active: false
        })]
    );
    assert!(!state.interaction().fullscreen());

    let no_op = state.apply_action(KeyboardAction::DismissOrLeave);
    assert!(!no_op.state_changed);
    assert!(no_op.commands.is_empty());
}

#[test]
fn status_model_supports_init_export_errors_and_non_critical_messages() {
    let mut state = test_state();

    state
        .status_mut()
        .report_initialization_failure("wgpu adapter unavailable");
    state.status_mut().report_export_failure("png write failed");
    state
        .status_mut()
        .set_non_critical_message("render refined");

    let snapshot = state.snapshot().status;
    assert_eq!(
        snapshot
            .initialization_error
            .as_ref()
            .map(|error| error.kind),
        Some(StatusErrorKind::Initialization)
    );
    assert_eq!(
        snapshot.export_error.as_ref().map(|error| error.kind),
        Some(StatusErrorKind::Export)
    );
    let message = snapshot.message.expect("non-critical message should exist");
    assert_eq!(message.message, "render refined");
    assert!(!message.interrupts_exploration());

    state.status_mut().record_export_success();
    assert!(state.status().export_error().is_none());
    assert!(state.status().message().is_some());
}

#[test]
fn default_state_uses_keyboard_only_interaction_defaults() {
    let state = test_state();
    let snapshot = state.snapshot();

    assert_eq!(snapshot.explorer.fractal.mode, FractalMode::Mandelbrot);
    assert_eq!(
        snapshot.explorer.fractal.julia_parameter,
        DEFAULT_JULIA_PARAMETER
    );
    assert!(!snapshot.interaction.fullscreen);
    assert!(!snapshot.interaction.julia_edit_mode);
    assert!(!snapshot.interaction.overlays.has_visible_overlay());
    assert_eq!(
        snapshot.quality.current_render_resolution,
        PixelDimensions::new(800, 600).unwrap()
    );
    assert_eq!(
        snapshot.quality.export_resolution_policy,
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels
    );
}

fn test_state() -> AppState {
    AppState::with_palette_seed(
        RuntimeConfig::default(),
        PixelDimensions::new(800, 600).unwrap(),
        PaletteSeed::new(0x1234),
    )
}

fn assert_approx_eq(actual: f64, expected: f64) {
    let difference = (actual - expected).abs();
    assert!(
        difference <= 1.0e-12,
        "expected {actual} to equal {expected} within tolerance; difference was {difference}"
    );
}
