//! Shared app state and deterministic keyboard action transitions.

use std::time::Duration;

use crate::config::{PixelDimensions, RuntimeConfig};
use crate::fractal::{FractalExplorerSnapshot, FractalExplorerState, FractalMode};
use crate::palette::PaletteSeed;
use crate::quality::{QualitySnapshot, QualityState};

use super::input::{KeyboardAction, KeyboardInput};
use super::status::{AppStatus, StatusSnapshot};

pub const DEFAULT_INITIAL_RENDER_WIDTH: u32 = 1280;
pub const DEFAULT_INITIAL_RENDER_HEIGHT: u32 = 720;
pub const CONTINUOUS_NAVIGATION_STEPS_PER_SECOND: f64 = 6.0;

#[derive(Debug, Clone, PartialEq)]
pub struct AppState {
    explorer: FractalExplorerState,
    quality: QualityState,
    interaction: InteractionState,
    status: AppStatus,
}

impl AppState {
    pub fn new(config: RuntimeConfig, current_render_resolution: PixelDimensions) -> Self {
        let explorer = match config.smoke_palette_seed {
            Some(seed) => FractalExplorerState::with_palette_seed(PaletteSeed::new(seed)),
            None => FractalExplorerState::default(),
        };
        let quality = QualityState::new(
            config.quality,
            current_render_resolution,
            config.export_resolution_policy,
        );

        Self {
            explorer,
            quality,
            interaction: InteractionState::default(),
            status: AppStatus::default(),
        }
    }

    pub fn with_palette_seed(
        config: RuntimeConfig,
        current_render_resolution: PixelDimensions,
        palette_seed: PaletteSeed,
    ) -> Self {
        let quality = QualityState::new(
            config.quality,
            current_render_resolution,
            config.export_resolution_policy,
        );

        Self {
            explorer: FractalExplorerState::with_palette_seed(palette_seed),
            quality,
            interaction: InteractionState::default(),
            status: AppStatus::default(),
        }
    }

    pub fn explorer(&self) -> &FractalExplorerState {
        &self.explorer
    }

    pub fn explorer_mut(&mut self) -> &mut FractalExplorerState {
        &mut self.explorer
    }

    pub fn quality(&self) -> &QualityState {
        &self.quality
    }

    pub fn quality_mut(&mut self) -> &mut QualityState {
        &mut self.quality
    }

    pub fn interaction(&self) -> &InteractionState {
        &self.interaction
    }

    pub fn interaction_mut(&mut self) -> &mut InteractionState {
        &mut self.interaction
    }

    pub fn status(&self) -> &AppStatus {
        &self.status
    }

    pub fn status_mut(&mut self) -> &mut AppStatus {
        &mut self.status
    }

    pub fn snapshot(&self) -> AppSnapshot {
        AppSnapshot {
            explorer: self.explorer.snapshot(),
            quality: self.quality.snapshot(),
            interaction: self.interaction.snapshot(),
            status: self.status.snapshot(),
        }
    }

    pub fn apply_keyboard_input(&mut self, input: KeyboardInput) -> Option<ActionOutcome> {
        input.action().map(|action| self.apply_action(action))
    }

    pub fn apply_action(&mut self, action: KeyboardAction) -> ActionOutcome {
        self.apply_action_with_context(action, ActionContext::default())
    }

    pub fn apply_continuous_action(
        &mut self,
        action: KeyboardAction,
        elapsed: Duration,
    ) -> Option<ActionOutcome> {
        let mut outcome = ActionOutcome::new(action);
        let steps = elapsed.as_secs_f64() * CONTINUOUS_NAVIGATION_STEPS_PER_SECOND;

        if !steps.is_finite() || steps <= 0.0 {
            return Some(outcome);
        }

        match action {
            KeyboardAction::Pan(direction) => {
                self.explorer
                    .fractal_mut()
                    .pan_by_steps(direction, steps)
                    .expect("continuous pan steps are positive and finite");
                self.quality.record_movement();
                outcome.state_changed = true;
            }
            KeyboardAction::Zoom(direction) => {
                self.explorer
                    .fractal_mut()
                    .zoom_by_steps(direction, steps)
                    .expect("continuous zoom steps are positive and finite");
                self.quality.record_movement();
                outcome.state_changed = true;
            }
            KeyboardAction::AdjustJuliaParameter {
                component,
                direction,
                step_size,
            } => {
                if self.interaction.julia_edit_mode {
                    self.explorer
                        .fractal_mut()
                        .adjust_julia_parameter_by_steps(component, direction, step_size, steps)
                        .expect("continuous Julia edit steps are positive and finite");
                    self.quality.record_movement();
                    outcome.state_changed = true;
                }
            }
            _ => return None,
        }

        Some(outcome)
    }

    pub fn apply_action_with_context(
        &mut self,
        action: KeyboardAction,
        context: ActionContext,
    ) -> ActionOutcome {
        let mut outcome = ActionOutcome::new(action);

        match action {
            KeyboardAction::Pan(direction) => {
                self.explorer.fractal_mut().pan(direction);
                self.quality.record_movement();
                outcome.state_changed = true;
            }
            KeyboardAction::Zoom(direction) => {
                self.explorer.fractal_mut().zoom(direction);
                self.quality.record_movement();
                outcome.state_changed = true;
            }
            KeyboardAction::ToggleFractalMode => {
                self.explorer.fractal_mut().toggle_mode();
                outcome.state_changed = true;
            }
            KeyboardAction::DeriveJuliaFromMandelbrotCenter => {
                if self.explorer.fractal().mode() == FractalMode::Mandelbrot {
                    self.explorer.derive_julia_from_mandelbrot_center();
                    outcome.state_changed = true;
                }
            }
            KeyboardAction::ToggleJuliaEditMode => {
                self.interaction.julia_edit_mode = !self.interaction.julia_edit_mode;
                outcome.state_changed = true;
            }
            KeyboardAction::AdjustJuliaParameter {
                component,
                direction,
                step_size,
            } => {
                if self.interaction.julia_edit_mode {
                    self.explorer
                        .fractal_mut()
                        .adjust_julia_parameter(component, direction, step_size);
                    self.quality.record_movement();
                    outcome.state_changed = true;
                }
            }
            KeyboardAction::RegeneratePalette => {
                self.explorer
                    .regenerate_palette_from_seed(context.next_palette_seed());
                outcome.state_changed = true;
            }
            KeyboardAction::RequestExport => {
                outcome
                    .commands
                    .push(AppCommand::RequestExport(ExportRequest::from_state(self)));
            }
            KeyboardAction::ToggleDetailsOverlay => {
                self.interaction.overlays.toggle(OverlayKind::Details);
                outcome.state_changed = true;
            }
            KeyboardAction::ToggleHelpOverlay => {
                self.interaction.overlays.toggle(OverlayKind::Help);
                outcome.state_changed = true;
            }
            KeyboardAction::ToggleFullscreen => {
                self.interaction.fullscreen = !self.interaction.fullscreen;
                outcome
                    .commands
                    .push(AppCommand::SetFullscreen(FullscreenRequest {
                        active: self.interaction.fullscreen,
                    }));
                outcome.state_changed = true;
            }
            KeyboardAction::DismissOrLeave => {
                if self.interaction.overlays.dismiss_active().is_some() {
                    outcome.state_changed = true;
                } else if self.interaction.julia_edit_mode {
                    self.interaction.julia_edit_mode = false;
                    outcome.state_changed = true;
                } else if self.interaction.fullscreen {
                    self.interaction.fullscreen = false;
                    outcome
                        .commands
                        .push(AppCommand::SetFullscreen(FullscreenRequest {
                            active: false,
                        }));
                    outcome.state_changed = true;
                }
            }
            KeyboardAction::RequestQuit => {
                outcome.commands.push(AppCommand::RequestQuit(QuitRequest));
            }
        }

        outcome
    }
}

impl Default for AppState {
    fn default() -> Self {
        let render_resolution =
            PixelDimensions::new(DEFAULT_INITIAL_RENDER_WIDTH, DEFAULT_INITIAL_RENDER_HEIGHT)
                .expect("default initial render dimensions are positive");
        Self::new(RuntimeConfig::default(), render_resolution)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppSnapshot {
    pub explorer: FractalExplorerSnapshot,
    pub quality: QualitySnapshot,
    pub interaction: InteractionSnapshot,
    pub status: StatusSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InteractionState {
    overlays: OverlayState,
    julia_edit_mode: bool,
    fullscreen: bool,
}

impl InteractionState {
    pub fn overlays(&self) -> OverlayState {
        self.overlays
    }

    pub fn julia_edit_mode(&self) -> bool {
        self.julia_edit_mode
    }

    pub fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }

    pub fn snapshot(&self) -> InteractionSnapshot {
        InteractionSnapshot {
            overlays: self.overlays,
            julia_edit_mode: self.julia_edit_mode,
            fullscreen: self.fullscreen,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct InteractionSnapshot {
    pub overlays: OverlayState,
    pub julia_edit_mode: bool,
    pub fullscreen: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OverlayKind {
    Details,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct OverlayState {
    details_visible: bool,
    help_visible: bool,
    active: Option<OverlayKind>,
}

impl OverlayState {
    pub fn details_visible(self) -> bool {
        self.details_visible
    }

    pub fn help_visible(self) -> bool {
        self.help_visible
    }

    pub fn active(self) -> Option<OverlayKind> {
        self.active
    }

    pub fn has_visible_overlay(self) -> bool {
        self.details_visible || self.help_visible
    }

    pub fn is_visible(self, kind: OverlayKind) -> bool {
        match kind {
            OverlayKind::Details => self.details_visible,
            OverlayKind::Help => self.help_visible,
        }
    }

    pub fn toggle(&mut self, kind: OverlayKind) {
        if self.is_visible(kind) {
            self.hide(kind);
        } else {
            self.show(kind);
        }
    }

    pub fn show(&mut self, kind: OverlayKind) {
        self.set_visible(kind, true);
        self.active = Some(kind);
    }

    pub fn hide(&mut self, kind: OverlayKind) {
        self.set_visible(kind, false);
        if self.active == Some(kind) {
            self.active = self.first_visible_overlay();
        }
    }

    pub fn dismiss_active(&mut self) -> Option<OverlayKind> {
        let active = self.active.or_else(|| self.first_visible_overlay())?;
        self.hide(active);
        Some(active)
    }

    fn set_visible(&mut self, kind: OverlayKind, visible: bool) {
        match kind {
            OverlayKind::Details => self.details_visible = visible,
            OverlayKind::Help => self.help_visible = visible,
        }
    }

    fn first_visible_overlay(self) -> Option<OverlayKind> {
        if self.help_visible {
            Some(OverlayKind::Help)
        } else if self.details_visible {
            Some(OverlayKind::Details)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ActionContext {
    pub palette_seed: Option<PaletteSeed>,
}

impl ActionContext {
    pub const fn with_palette_seed(palette_seed: PaletteSeed) -> Self {
        Self {
            palette_seed: Some(palette_seed),
        }
    }

    fn next_palette_seed(self) -> PaletteSeed {
        self.palette_seed.unwrap_or_else(PaletteSeed::generate)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActionOutcome {
    pub action: KeyboardAction,
    pub state_changed: bool,
    pub commands: Vec<AppCommand>,
}

impl ActionOutcome {
    pub fn new(action: KeyboardAction) -> Self {
        Self {
            action,
            state_changed: false,
            commands: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AppCommand {
    RequestExport(ExportRequest),
    SetFullscreen(FullscreenRequest),
    RequestQuit(QuitRequest),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportRequest {
    pub explorer: FractalExplorerSnapshot,
    pub quality: QualitySnapshot,
}

impl ExportRequest {
    pub fn from_state(state: &AppState) -> Self {
        Self {
            explorer: state.explorer.snapshot(),
            quality: state.quality.snapshot(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FullscreenRequest {
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct QuitRequest;
