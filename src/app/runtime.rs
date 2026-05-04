//! Runtime command dispatch and headless window smoke simulation.

use std::fmt;
use std::path::PathBuf;

use thiserror::Error;

use crate::config::{PixelDimensions, RuntimeConfig};
use crate::export::ExportPathPolicy;
use crate::palette::PaletteSeed;
use crate::renderer::RendererBackend;

use super::export_controller::{ExportController, ExportControllerOptions, ExportOutcome};
use super::input::{KeyboardInput, KeyboardKey, KeyboardModifiers};
use super::monitor::{
    FocusedMonitorCandidates, MonitorInfo, MonitorInfoSource, MonitorPosition, PhysicalPoint,
    WindowPhysicalFrame, focused_monitor_candidates, pixel_dimensions,
};
use super::state::{ActionContext, AppCommand, AppState, ExportRequest};
use super::status::AppStatus;

#[derive(Debug, Clone, PartialEq)]
pub struct ExportRuntimeContext {
    pub render_resolution: PixelDimensions,
    pub active_monitor: Option<MonitorInfo>,
    pub monitor_candidates: FocusedMonitorCandidates,
}

impl ExportRuntimeContext {
    pub fn active_monitor_physical_pixels(&self) -> Option<PixelDimensions> {
        self.active_monitor
            .as_ref()
            .map(|monitor| monitor.physical_size)
    }
}

pub trait RuntimeCommandHooks {
    fn export_requested(&mut self, _request: &ExportRequest, _context: &ExportRuntimeContext) {}

    fn export_requested_with_status(
        &mut self,
        request: &ExportRequest,
        context: &ExportRuntimeContext,
        _status: &mut AppStatus,
    ) {
        self.export_requested(request, context);
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NoopRuntimeCommandHooks;

impl RuntimeCommandHooks for NoopRuntimeCommandHooks {}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct RecordingRuntimeCommandHooks {
    pub exports: Vec<RecordedExportRequest>,
}

impl RuntimeCommandHooks for RecordingRuntimeCommandHooks {
    fn export_requested(&mut self, request: &ExportRequest, context: &ExportRuntimeContext) {
        self.exports.push(RecordedExportRequest {
            request: request.clone(),
            context: context.clone(),
        });
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordedExportRequest {
    pub request: ExportRequest,
    pub context: ExportRuntimeContext,
}

#[derive(Debug, Clone)]
pub struct ExportControllerRuntimeHooks {
    controller: ExportController,
    successful_exports: Vec<ExportOutcome>,
    export_errors: Vec<String>,
}

impl ExportControllerRuntimeHooks {
    pub fn new(controller: ExportController) -> Self {
        Self {
            controller,
            successful_exports: Vec::new(),
            export_errors: Vec::new(),
        }
    }

    pub fn with_options(options: ExportControllerOptions) -> Self {
        Self::new(ExportController::new(options))
    }

    pub fn for_runtime_config(config: &RuntimeConfig) -> Self {
        Self::with_options(ExportControllerOptions::new(config.quality.clone()))
    }

    pub fn successful_exports(&self) -> &[ExportOutcome] {
        &self.successful_exports
    }

    pub fn export_errors(&self) -> &[String] {
        &self.export_errors
    }

    fn record_export_result(&mut self, result: Result<ExportOutcome, crate::export::ExportError>) {
        match result {
            Ok(outcome) => self.successful_exports.push(outcome),
            Err(error) => self.export_errors.push(error.status_message()),
        }
    }
}

impl Default for ExportControllerRuntimeHooks {
    fn default() -> Self {
        Self::new(ExportController::default())
    }
}

impl RuntimeCommandHooks for ExportControllerRuntimeHooks {
    fn export_requested(&mut self, request: &ExportRequest, context: &ExportRuntimeContext) {
        let result = self.controller.export_for_runtime_context(request, context);
        self.record_export_result(result);
    }

    fn export_requested_with_status(
        &mut self,
        request: &ExportRequest,
        context: &ExportRuntimeContext,
        status: &mut AppStatus,
    ) {
        let result = self
            .controller
            .export_for_runtime_context_and_record_status(request, context, status);
        self.record_export_result(result);
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RuntimeCommandEffects {
    pub fullscreen_request: Option<bool>,
    pub quit_requested: bool,
    pub export_requested: bool,
}

impl RuntimeCommandEffects {
    pub fn command_names(&self) -> Vec<&'static str> {
        let mut names = Vec::new();
        if self.export_requested {
            names.push("request_export");
        }
        if self.fullscreen_request.is_some() {
            names.push("set_fullscreen");
        }
        if self.quit_requested {
            names.push("request_quit");
        }
        names
    }
}

pub fn dispatch_runtime_commands(
    commands: &[AppCommand],
    state: &AppState,
    monitor_candidates: &FocusedMonitorCandidates,
    hooks: &mut impl RuntimeCommandHooks,
) -> RuntimeCommandEffects {
    let mut effects = RuntimeCommandEffects::default();

    for command in commands {
        match command {
            AppCommand::RequestExport(request) => {
                let context = export_runtime_context(state, monitor_candidates);
                hooks.export_requested(request, &context);
                effects.export_requested = true;
            }
            AppCommand::SetFullscreen(request) => {
                effects.fullscreen_request = Some(request.active);
            }
            AppCommand::RequestQuit(_) => {
                effects.quit_requested = true;
            }
        }
    }

    effects
}

pub fn dispatch_runtime_commands_with_status(
    commands: &[AppCommand],
    state: &mut AppState,
    monitor_candidates: &FocusedMonitorCandidates,
    hooks: &mut impl RuntimeCommandHooks,
) -> RuntimeCommandEffects {
    let mut effects = RuntimeCommandEffects::default();

    for command in commands {
        match command {
            AppCommand::RequestExport(request) => {
                let context = export_runtime_context(state, monitor_candidates);
                hooks.export_requested_with_status(request, &context, state.status_mut());
                effects.export_requested = true;
            }
            AppCommand::SetFullscreen(request) => {
                effects.fullscreen_request = Some(request.active);
            }
            AppCommand::RequestQuit(_) => {
                effects.quit_requested = true;
            }
        }
    }

    effects
}

fn export_runtime_context(
    state: &AppState,
    monitor_candidates: &FocusedMonitorCandidates,
) -> ExportRuntimeContext {
    ExportRuntimeContext {
        render_resolution: state.quality().current_render_resolution(),
        active_monitor: monitor_candidates.active_monitor().cloned(),
        monitor_candidates: monitor_candidates.clone(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadlessWindowSmokeOptions {
    pub config: RuntimeConfig,
    pub render_resolution: PixelDimensions,
    pub palette_seed: PaletteSeed,
    pub sequence: String,
    pub monitor_candidates: FocusedMonitorCandidates,
    pub export_path_policy: Option<ExportPathPolicy>,
    pub export_renderer_backend: RendererBackend,
}

impl HeadlessWindowSmokeOptions {
    pub fn new(sequence: impl Into<String>) -> Self {
        let render_resolution =
            pixel_dimensions(800, 450).expect("default smoke dimensions are positive");
        let monitor_dimensions =
            pixel_dimensions(2560, 1440).expect("default smoke monitor dimensions are positive");
        let monitor = MonitorInfo::new(
            Some("smoke-monitor".to_owned()),
            monitor_dimensions,
            MonitorPosition::new(0, 0),
            1.0,
            MonitorInfoSource::TestFixture,
        )
        .with_focused(true);
        let monitor_candidates = focused_monitor_candidates(
            Some(monitor.clone()),
            vec![monitor.clone()],
            Some(WindowPhysicalFrame::new(
                PhysicalPoint::new(0, 0),
                render_resolution,
            )),
            vec![monitor],
        );

        Self {
            config: RuntimeConfig::default(),
            render_resolution,
            palette_seed: PaletteSeed::new(0x5eed),
            sequence: sequence.into(),
            monitor_candidates,
            export_path_policy: None,
            export_renderer_backend: RendererBackend::CpuOnly,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadlessWindowSmokeReport {
    pub initial_mode: String,
    pub initial_palette_seed: PaletteSeed,
    pub render_resolution: PixelDimensions,
    pub key_results: Vec<SimulatedKeyResult>,
    pub fullscreen_requests: Vec<bool>,
    pub export_requests: usize,
    pub quit_requested: bool,
    pub final_fullscreen: bool,
    pub final_julia_edit_mode: bool,
    pub final_details_overlay: bool,
    pub final_help_overlay: bool,
    pub export_outputs: Vec<PathBuf>,
    pub export_errors: Vec<String>,
    pub final_export_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimulatedKeyResult {
    pub token: String,
    pub action_name: Option<&'static str>,
    pub state_changed: bool,
    pub command_names: Vec<&'static str>,
}

pub fn simulate_headless_window_smoke(
    options: HeadlessWindowSmokeOptions,
) -> Result<HeadlessWindowSmokeReport, RuntimeError> {
    let tokenized_inputs = parse_key_sequence(&options.sequence)?;
    let quality = options.config.quality.clone();
    let mut state = AppState::with_palette_seed(
        options.config,
        options.render_resolution,
        options.palette_seed,
    );
    let initial_mode = state.explorer().fractal().mode().to_string();
    let mut hooks = HeadlessWindowSmokeCommandHooks::new(
        quality,
        options.export_path_policy.clone(),
        options.export_renderer_backend,
    );
    let mut key_results = Vec::with_capacity(tokenized_inputs.len());
    let mut fullscreen_requests = Vec::new();
    let mut quit_requested = false;
    let mut palette_regeneration_index = 0_u64;

    for tokenized in tokenized_inputs {
        let Some(action) = tokenized.input.action() else {
            key_results.push(SimulatedKeyResult {
                token: tokenized.token,
                action_name: None,
                state_changed: false,
                command_names: Vec::new(),
            });
            continue;
        };

        let outcome = if action.name() == "regenerate_palette" {
            palette_regeneration_index += 1;
            state.apply_action_with_context(
                action,
                ActionContext::with_palette_seed(PaletteSeed::new(
                    options
                        .palette_seed
                        .as_u64()
                        .wrapping_add(palette_regeneration_index),
                )),
            )
        } else {
            state.apply_action(action)
        };
        let effects = dispatch_runtime_commands_with_status(
            &outcome.commands,
            &mut state,
            &options.monitor_candidates,
            &mut hooks,
        );

        if let Some(active) = effects.fullscreen_request {
            fullscreen_requests.push(active);
        }
        if effects.quit_requested {
            quit_requested = true;
        }

        key_results.push(SimulatedKeyResult {
            token: tokenized.token,
            action_name: Some(outcome.action.name()),
            state_changed: outcome.state_changed,
            command_names: effects.command_names(),
        });

        if quit_requested {
            break;
        }
    }

    let snapshot = state.snapshot();
    let final_export_error = snapshot
        .status
        .export_error
        .as_ref()
        .map(|error| error.message.clone());

    Ok(HeadlessWindowSmokeReport {
        initial_mode,
        initial_palette_seed: options.palette_seed,
        render_resolution: options.render_resolution,
        key_results,
        fullscreen_requests,
        export_requests: hooks.exports.len(),
        quit_requested,
        final_fullscreen: snapshot.interaction.fullscreen,
        final_julia_edit_mode: snapshot.interaction.julia_edit_mode,
        final_details_overlay: snapshot.interaction.overlays.details_visible(),
        final_help_overlay: snapshot.interaction.overlays.help_visible(),
        export_outputs: hooks.export_outputs(),
        export_errors: hooks.export_errors().to_vec(),
        final_export_error,
    })
}

#[derive(Debug, Clone)]
struct HeadlessWindowSmokeCommandHooks {
    exports: Vec<RecordedExportRequest>,
    exporter: Option<ExportControllerRuntimeHooks>,
}

impl HeadlessWindowSmokeCommandHooks {
    fn new(
        quality: crate::config::QualityConfig,
        export_path_policy: Option<ExportPathPolicy>,
        renderer_backend: RendererBackend,
    ) -> Self {
        let exporter = export_path_policy.map(|path_policy| {
            ExportControllerRuntimeHooks::with_options(
                ExportControllerOptions::new(quality)
                    .with_path_policy(path_policy)
                    .with_renderer_backend(renderer_backend),
            )
        });

        Self {
            exports: Vec::new(),
            exporter,
        }
    }

    fn export_outputs(&self) -> Vec<PathBuf> {
        self.exporter
            .as_ref()
            .map(|exporter| {
                exporter
                    .successful_exports()
                    .iter()
                    .map(|outcome| outcome.path.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn export_errors(&self) -> &[String] {
        self.exporter
            .as_ref()
            .map(ExportControllerRuntimeHooks::export_errors)
            .unwrap_or(&[])
    }
}

impl RuntimeCommandHooks for HeadlessWindowSmokeCommandHooks {
    fn export_requested(&mut self, request: &ExportRequest, context: &ExportRuntimeContext) {
        self.exports.push(RecordedExportRequest {
            request: request.clone(),
            context: context.clone(),
        });
    }

    fn export_requested_with_status(
        &mut self,
        request: &ExportRequest,
        context: &ExportRuntimeContext,
        status: &mut AppStatus,
    ) {
        self.export_requested(request, context);
        if let Some(exporter) = self.exporter.as_mut() {
            exporter.export_requested_with_status(request, context, status);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenizedKeyboardInput {
    pub token: String,
    pub input: KeyboardInput,
}

pub fn parse_key_sequence(sequence: &str) -> Result<Vec<TokenizedKeyboardInput>, RuntimeError> {
    let mut inputs = Vec::new();

    for raw_token in sequence
        .split([',', ' ', '\n', '\t'])
        .map(str::trim)
        .filter(|token| !token.is_empty())
    {
        inputs.extend(inputs_for_token(raw_token)?);
    }

    if inputs.is_empty() {
        return Err(RuntimeError::EmptyKeySequence);
    }

    Ok(inputs)
}

fn inputs_for_token(token: &str) -> Result<Vec<TokenizedKeyboardInput>, RuntimeError> {
    let (shift, key_name) = match token.split_once('+') {
        Some((modifier, key)) if modifier.eq_ignore_ascii_case("shift") => (true, key),
        Some(_) => return Err(RuntimeError::UnsupportedKeyToken(token.to_owned())),
        None => (false, token),
    };

    if key_name.eq_ignore_ascii_case("arrow") {
        return Ok([
            KeyboardKey::ArrowLeft,
            KeyboardKey::ArrowRight,
            KeyboardKey::ArrowDown,
            KeyboardKey::ArrowUp,
        ]
        .into_iter()
        .map(|key| TokenizedKeyboardInput {
            token: token.to_owned(),
            input: input_with_shift(key, shift),
        })
        .collect());
    }

    let key = keyboard_key_for_name(key_name)
        .ok_or_else(|| RuntimeError::UnsupportedKeyToken(token.to_owned()))?;

    Ok(vec![TokenizedKeyboardInput {
        token: token.to_owned(),
        input: input_with_shift(key, shift),
    }])
}

fn keyboard_key_for_name(name: &str) -> Option<KeyboardKey> {
    match name.to_ascii_lowercase().as_str() {
        "tab" => Some(KeyboardKey::Tab),
        "esc" | "escape" => Some(KeyboardKey::Escape),
        "left" | "arrowleft" => Some(KeyboardKey::ArrowLeft),
        "right" | "arrowright" => Some(KeyboardKey::ArrowRight),
        "down" | "arrowdown" => Some(KeyboardKey::ArrowDown),
        "up" | "arrowup" => Some(KeyboardKey::ArrowUp),
        token => {
            let mut chars = token.chars();
            let character = chars.next()?;
            if chars.next().is_none() {
                Some(KeyboardKey::Character(character))
            } else {
                None
            }
        }
    }
}

fn input_with_shift(key: KeyboardKey, shift: bool) -> KeyboardInput {
    if shift {
        KeyboardInput::with_modifiers(key, KeyboardModifiers::SHIFT)
    } else {
        KeyboardInput::new(key)
    }
}

impl fmt::Display for SimulatedKeyResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.action_name {
            Some(action_name) => write!(f, "{} -> {action_name}", self.token),
            None => write!(f, "{} -> ignored", self.token),
        }
    }
}

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("window smoke key sequence was empty")]
    EmptyKeySequence,

    #[error("unsupported window smoke key token `{0}`")]
    UnsupportedKeyToken(String),
}
