//! Status and error data consumed by overlays and runtime wiring.

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppStatus {
    initialization_error: Option<StatusError>,
    export_error: Option<StatusError>,
    message: Option<StatusMessage>,
}

impl AppStatus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn snapshot(&self) -> StatusSnapshot {
        StatusSnapshot {
            initialization_error: self.initialization_error.clone(),
            export_error: self.export_error.clone(),
            message: self.message.clone(),
        }
    }

    pub fn initialization_error(&self) -> Option<&StatusError> {
        self.initialization_error.as_ref()
    }

    pub fn export_error(&self) -> Option<&StatusError> {
        self.export_error.as_ref()
    }

    pub fn message(&self) -> Option<&StatusMessage> {
        self.message.as_ref()
    }

    pub fn report_initialization_failure(&mut self, message: impl Into<String>) {
        self.initialization_error = Some(StatusError::initialization(message));
    }

    pub fn clear_initialization_error(&mut self) {
        self.initialization_error = None;
    }

    pub fn report_export_failure(&mut self, message: impl Into<String>) {
        self.export_error = Some(StatusError::export(message));
    }

    pub fn clear_export_error(&mut self) {
        self.export_error = None;
    }

    pub fn record_export_success(&mut self) {
        self.clear_export_error();
    }

    pub fn set_non_critical_message(&mut self, message: impl Into<String>) {
        self.message = Some(StatusMessage::non_critical(message));
    }

    pub fn clear_message(&mut self) {
        self.message = None;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusSnapshot {
    pub initialization_error: Option<StatusError>,
    pub export_error: Option<StatusError>,
    pub message: Option<StatusMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusError {
    pub kind: StatusErrorKind,
    pub message: String,
}

impl StatusError {
    pub fn initialization(message: impl Into<String>) -> Self {
        Self {
            kind: StatusErrorKind::Initialization,
            message: message.into(),
        }
    }

    pub fn export(message: impl Into<String>) -> Self {
        Self {
            kind: StatusErrorKind::Export,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatusErrorKind {
    Initialization,
    Export,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusMessage {
    pub kind: StatusMessageKind,
    pub message: String,
}

impl StatusMessage {
    pub fn non_critical(message: impl Into<String>) -> Self {
        Self {
            kind: StatusMessageKind::NonCritical,
            message: message.into(),
        }
    }

    pub fn interrupts_exploration(&self) -> bool {
        self.kind.interrupts_exploration()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatusMessageKind {
    NonCritical,
}

impl StatusMessageKind {
    pub fn interrupts_exploration(self) -> bool {
        match self {
            Self::NonCritical => false,
        }
    }
}
