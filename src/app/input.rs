//! Display-server-independent keyboard input mapping.

use crate::fractal::{JuliaComponent, JuliaEditStepSize, PanDirection, SignedStep, ZoomDirection};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct KeyboardModifiers {
    pub shift: bool,
}

impl KeyboardModifiers {
    pub const NONE: Self = Self { shift: false };
    pub const SHIFT: Self = Self { shift: true };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyboardKey {
    Character(char),
    Tab,
    Escape,
    ArrowLeft,
    ArrowRight,
    ArrowDown,
    ArrowUp,
}

impl KeyboardKey {
    pub const fn character(character: char) -> Self {
        Self::Character(character)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyboardInput {
    pub key: KeyboardKey,
    pub modifiers: KeyboardModifiers,
}

impl KeyboardInput {
    pub const fn new(key: KeyboardKey) -> Self {
        Self {
            key,
            modifiers: KeyboardModifiers::NONE,
        }
    }

    pub const fn with_modifiers(key: KeyboardKey, modifiers: KeyboardModifiers) -> Self {
        Self { key, modifiers }
    }

    pub const fn with_shift(key: KeyboardKey) -> Self {
        Self::with_modifiers(key, KeyboardModifiers::SHIFT)
    }

    pub fn action(self) -> Option<KeyboardAction> {
        action_for_keyboard_input(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyboardAction {
    Pan(PanDirection),
    Zoom(ZoomDirection),
    ToggleFractalMode,
    DeriveJuliaFromMandelbrotCenter,
    ToggleJuliaEditMode,
    AdjustJuliaParameter {
        component: JuliaComponent,
        direction: SignedStep,
        step_size: JuliaEditStepSize,
    },
    RegeneratePalette,
    RequestExport,
    ToggleDetailsOverlay,
    ToggleHelpOverlay,
    ToggleFullscreen,
    DismissOrLeave,
    RequestQuit,
}

impl KeyboardAction {
    pub fn name(self) -> &'static str {
        match self {
            Self::Pan(PanDirection::Up) => "pan_up",
            Self::Pan(PanDirection::Down) => "pan_down",
            Self::Pan(PanDirection::Left) => "pan_left",
            Self::Pan(PanDirection::Right) => "pan_right",
            Self::Zoom(ZoomDirection::In) => "zoom_in",
            Self::Zoom(ZoomDirection::Out) => "zoom_out",
            Self::ToggleFractalMode => "toggle_fractal_mode",
            Self::DeriveJuliaFromMandelbrotCenter => "derive_julia_from_mandelbrot_center",
            Self::ToggleJuliaEditMode => "toggle_julia_edit_mode",
            Self::AdjustJuliaParameter {
                component: JuliaComponent::Real,
                direction: SignedStep::Decrease,
                step_size: JuliaEditStepSize::Fine,
            } => "adjust_julia_real_decrease_fine",
            Self::AdjustJuliaParameter {
                component: JuliaComponent::Real,
                direction: SignedStep::Increase,
                step_size: JuliaEditStepSize::Fine,
            } => "adjust_julia_real_increase_fine",
            Self::AdjustJuliaParameter {
                component: JuliaComponent::Imaginary,
                direction: SignedStep::Decrease,
                step_size: JuliaEditStepSize::Fine,
            } => "adjust_julia_imaginary_decrease_fine",
            Self::AdjustJuliaParameter {
                component: JuliaComponent::Imaginary,
                direction: SignedStep::Increase,
                step_size: JuliaEditStepSize::Fine,
            } => "adjust_julia_imaginary_increase_fine",
            Self::AdjustJuliaParameter {
                component: JuliaComponent::Real,
                direction: SignedStep::Decrease,
                step_size: JuliaEditStepSize::Large,
            } => "adjust_julia_real_decrease_large",
            Self::AdjustJuliaParameter {
                component: JuliaComponent::Real,
                direction: SignedStep::Increase,
                step_size: JuliaEditStepSize::Large,
            } => "adjust_julia_real_increase_large",
            Self::AdjustJuliaParameter {
                component: JuliaComponent::Imaginary,
                direction: SignedStep::Decrease,
                step_size: JuliaEditStepSize::Large,
            } => "adjust_julia_imaginary_decrease_large",
            Self::AdjustJuliaParameter {
                component: JuliaComponent::Imaginary,
                direction: SignedStep::Increase,
                step_size: JuliaEditStepSize::Large,
            } => "adjust_julia_imaginary_increase_large",
            Self::RegeneratePalette => "regenerate_palette",
            Self::RequestExport => "request_export",
            Self::ToggleDetailsOverlay => "toggle_details_overlay",
            Self::ToggleHelpOverlay => "toggle_help_overlay",
            Self::ToggleFullscreen => "toggle_fullscreen",
            Self::DismissOrLeave => "dismiss_or_leave",
            Self::RequestQuit => "request_quit",
        }
    }
}

pub fn action_for_keyboard_input(input: KeyboardInput) -> Option<KeyboardAction> {
    let step_size = if input.modifiers.shift {
        JuliaEditStepSize::Large
    } else {
        JuliaEditStepSize::Fine
    };

    match input.key {
        KeyboardKey::Character(character) => action_for_character(character),
        KeyboardKey::Tab => Some(KeyboardAction::ToggleFractalMode),
        KeyboardKey::Escape => Some(KeyboardAction::DismissOrLeave),
        KeyboardKey::ArrowLeft => Some(KeyboardAction::AdjustJuliaParameter {
            component: JuliaComponent::Real,
            direction: SignedStep::Decrease,
            step_size,
        }),
        KeyboardKey::ArrowRight => Some(KeyboardAction::AdjustJuliaParameter {
            component: JuliaComponent::Real,
            direction: SignedStep::Increase,
            step_size,
        }),
        KeyboardKey::ArrowDown => Some(KeyboardAction::AdjustJuliaParameter {
            component: JuliaComponent::Imaginary,
            direction: SignedStep::Decrease,
            step_size,
        }),
        KeyboardKey::ArrowUp => Some(KeyboardAction::AdjustJuliaParameter {
            component: JuliaComponent::Imaginary,
            direction: SignedStep::Increase,
            step_size,
        }),
    }
}

fn action_for_character(character: char) -> Option<KeyboardAction> {
    match character.to_ascii_lowercase() {
        'w' => Some(KeyboardAction::Pan(PanDirection::Up)),
        'a' => Some(KeyboardAction::Pan(PanDirection::Left)),
        's' => Some(KeyboardAction::Pan(PanDirection::Down)),
        'd' => Some(KeyboardAction::Pan(PanDirection::Right)),
        'j' => Some(KeyboardAction::Zoom(ZoomDirection::In)),
        'k' => Some(KeyboardAction::Zoom(ZoomDirection::Out)),
        'c' => Some(KeyboardAction::DeriveJuliaFromMandelbrotCenter),
        'e' => Some(KeyboardAction::ToggleJuliaEditMode),
        'r' => Some(KeyboardAction::RegeneratePalette),
        'p' => Some(KeyboardAction::RequestExport),
        'i' => Some(KeyboardAction::ToggleDetailsOverlay),
        'h' | '?' => Some(KeyboardAction::ToggleHelpOverlay),
        'f' => Some(KeyboardAction::ToggleFullscreen),
        'q' => Some(KeyboardAction::RequestQuit),
        _ => None,
    }
}
