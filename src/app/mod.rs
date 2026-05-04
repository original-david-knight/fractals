//! Application input, state, and status models.

pub mod input;
pub mod state;
pub mod status;

pub use input::{
    KeyboardAction, KeyboardInput, KeyboardKey, KeyboardModifiers, action_for_keyboard_input,
};
pub use state::{
    ActionContext, ActionOutcome, AppCommand, AppSnapshot, AppState, ExportRequest,
    FullscreenRequest, InteractionSnapshot, InteractionState, OverlayKind, OverlayState,
    QuitRequest,
};
pub use status::{
    AppStatus, StatusError, StatusErrorKind, StatusMessage, StatusMessageKind, StatusSnapshot,
};
