#![forbid(unsafe_code)]
#![doc = include_str!("../docs/contracts/architecture.md")]

/// Application runtime, input, state, status, and desktop integration namespace.
pub mod app;

/// Runtime configuration and command-line defaults namespace.
pub mod config;

/// PNG export request, destination, and controller namespace.
pub mod export {}

/// Mandelbrot and Julia domain state namespace.
pub mod fractal;

/// Randomized palette generation and palette identity namespace.
pub mod palette;

/// Live/export quality policy and instrumentation namespace.
pub mod quality;

/// wgpu fractal renderer namespace.
#[path = "render/mod.rs"]
pub mod renderer;

/// Minimal overlay UI namespace.
pub mod ui {}

/// Verification-facing binary names reserved by the architecture contract.
pub mod verification {
    /// Offscreen renderer smoke binary.
    pub const RENDER_SMOKE_BIN: &str = "fractals-render-smoke";

    /// Window/event-loop smoke binary.
    pub const WINDOW_SMOKE_BIN: &str = "fractals-window-smoke";

    /// Overlay smoke binary.
    pub const UI_SMOKE_BIN: &str = "fractals-ui-smoke";

    /// Export smoke binary.
    pub const EXPORT_SMOKE_BIN: &str = "fractals-export-smoke";
}
