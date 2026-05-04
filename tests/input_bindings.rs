use fractals::app::{
    KeyboardAction, KeyboardInput, KeyboardKey, KeyboardModifiers, action_for_keyboard_input,
};
use fractals::fractal::{
    JuliaComponent, JuliaEditStepSize, PanDirection, SignedStep, ZoomDirection,
};

#[test]
fn required_keybindings_map_to_named_actions() {
    let cases = [
        (
            KeyboardInput::new(KeyboardKey::character('W')),
            KeyboardAction::Pan(PanDirection::Up),
            "pan_up",
        ),
        (
            KeyboardInput::new(KeyboardKey::character('A')),
            KeyboardAction::Pan(PanDirection::Left),
            "pan_left",
        ),
        (
            KeyboardInput::new(KeyboardKey::character('S')),
            KeyboardAction::Pan(PanDirection::Down),
            "pan_down",
        ),
        (
            KeyboardInput::new(KeyboardKey::character('D')),
            KeyboardAction::Pan(PanDirection::Right),
            "pan_right",
        ),
        (
            KeyboardInput::new(KeyboardKey::character('J')),
            KeyboardAction::Zoom(ZoomDirection::In),
            "zoom_in",
        ),
        (
            KeyboardInput::new(KeyboardKey::character('K')),
            KeyboardAction::Zoom(ZoomDirection::Out),
            "zoom_out",
        ),
        (
            KeyboardInput::new(KeyboardKey::Tab),
            KeyboardAction::ToggleFractalMode,
            "toggle_fractal_mode",
        ),
        (
            KeyboardInput::new(KeyboardKey::character('C')),
            KeyboardAction::DeriveJuliaFromMandelbrotCenter,
            "derive_julia_from_mandelbrot_center",
        ),
        (
            KeyboardInput::new(KeyboardKey::character('E')),
            KeyboardAction::ToggleJuliaEditMode,
            "toggle_julia_edit_mode",
        ),
        (
            KeyboardInput::new(KeyboardKey::character('R')),
            KeyboardAction::RegeneratePalette,
            "regenerate_palette",
        ),
        (
            KeyboardInput::new(KeyboardKey::character('P')),
            KeyboardAction::RequestExport,
            "request_export",
        ),
        (
            KeyboardInput::new(KeyboardKey::character('I')),
            KeyboardAction::ToggleDetailsOverlay,
            "toggle_details_overlay",
        ),
        (
            KeyboardInput::new(KeyboardKey::character('H')),
            KeyboardAction::ToggleHelpOverlay,
            "toggle_help_overlay",
        ),
        (
            KeyboardInput::new(KeyboardKey::character('?')),
            KeyboardAction::ToggleHelpOverlay,
            "toggle_help_overlay",
        ),
        (
            KeyboardInput::new(KeyboardKey::character('F')),
            KeyboardAction::ToggleFullscreen,
            "toggle_fullscreen",
        ),
        (
            KeyboardInput::new(KeyboardKey::Escape),
            KeyboardAction::DismissOrLeave,
            "dismiss_or_leave",
        ),
        (
            KeyboardInput::new(KeyboardKey::character('Q')),
            KeyboardAction::RequestQuit,
            "request_quit",
        ),
    ];

    for (input, expected_action, expected_name) in cases {
        let action = input
            .action()
            .expect("required key should map to an action");
        assert_eq!(action, expected_action);
        assert_eq!(action.name(), expected_name);
    }
}

#[test]
fn arrow_keys_map_to_fine_julia_parameter_edits_without_shift() {
    let cases = [
        (
            KeyboardKey::ArrowLeft,
            JuliaComponent::Real,
            SignedStep::Decrease,
            "adjust_julia_real_decrease_fine",
        ),
        (
            KeyboardKey::ArrowRight,
            JuliaComponent::Real,
            SignedStep::Increase,
            "adjust_julia_real_increase_fine",
        ),
        (
            KeyboardKey::ArrowDown,
            JuliaComponent::Imaginary,
            SignedStep::Decrease,
            "adjust_julia_imaginary_decrease_fine",
        ),
        (
            KeyboardKey::ArrowUp,
            JuliaComponent::Imaginary,
            SignedStep::Increase,
            "adjust_julia_imaginary_increase_fine",
        ),
    ];

    for (key, component, direction, expected_name) in cases {
        let action = KeyboardInput::new(key)
            .action()
            .expect("arrow key should map to Julia edit action");
        assert_eq!(
            action,
            KeyboardAction::AdjustJuliaParameter {
                component,
                direction,
                step_size: JuliaEditStepSize::Fine
            }
        );
        assert_eq!(action.name(), expected_name);
    }
}

#[test]
fn shift_arrow_keys_map_to_large_julia_parameter_edits() {
    let cases = [
        (
            KeyboardKey::ArrowLeft,
            JuliaComponent::Real,
            SignedStep::Decrease,
            "adjust_julia_real_decrease_large",
        ),
        (
            KeyboardKey::ArrowRight,
            JuliaComponent::Real,
            SignedStep::Increase,
            "adjust_julia_real_increase_large",
        ),
        (
            KeyboardKey::ArrowDown,
            JuliaComponent::Imaginary,
            SignedStep::Decrease,
            "adjust_julia_imaginary_decrease_large",
        ),
        (
            KeyboardKey::ArrowUp,
            JuliaComponent::Imaginary,
            SignedStep::Increase,
            "adjust_julia_imaginary_increase_large",
        ),
    ];

    for (key, component, direction, expected_name) in cases {
        let action = KeyboardInput::with_shift(key)
            .action()
            .expect("shift arrow key should map to Julia edit action");
        assert_eq!(
            action,
            KeyboardAction::AdjustJuliaParameter {
                component,
                direction,
                step_size: JuliaEditStepSize::Large
            }
        );
        assert_eq!(action.name(), expected_name);
    }
}

#[test]
fn shift_does_not_create_alternate_non_arrow_actions() {
    let shifted_pan = KeyboardInput::with_modifiers(
        KeyboardKey::character('w'),
        KeyboardModifiers { shift: true },
    );

    assert_eq!(
        action_for_keyboard_input(shifted_pan),
        Some(KeyboardAction::Pan(PanDirection::Up))
    );
}

#[test]
fn unsupported_keyboard_characters_have_no_action() {
    assert_eq!(
        KeyboardInput::new(KeyboardKey::character('x')).action(),
        None
    );
}
