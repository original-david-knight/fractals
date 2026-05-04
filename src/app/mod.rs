//! Application input, state, and status models.

pub mod export_controller;
pub mod input;
pub mod monitor;
pub mod runtime;
pub mod state;
pub mod status;
pub mod window;

pub use export_controller::{
    ExportCapture, ExportController, ExportControllerOptions, ExportOutcome,
};
pub use input::{
    KeyboardAction, KeyboardInput, KeyboardKey, KeyboardModifiers, action_for_keyboard_input,
};
pub use monitor::{
    FocusedMonitorCandidates, MonitorInfo, MonitorInfoSource, MonitorPosition, PhysicalPoint,
    WindowPhysicalFrame,
};
pub use runtime::{
    ExportRuntimeContext, HeadlessWindowSmokeOptions, HeadlessWindowSmokeReport,
    NoopRuntimeCommandHooks, RecordingRuntimeCommandHooks, RuntimeCommandEffects,
    RuntimeCommandHooks, simulate_headless_window_smoke,
};
pub use state::{
    ActionContext, ActionOutcome, AppCommand, AppSnapshot, AppState, ExportRequest,
    FullscreenRequest, InteractionSnapshot, InteractionState, OverlayKind, OverlayState,
    QuitRequest,
};
pub use status::{
    AppStatus, StatusError, StatusErrorKind, StatusMessage, StatusMessageKind, StatusSnapshot,
};
