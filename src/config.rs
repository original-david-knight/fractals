//! Runtime-only application configuration parsed from command-line flags.

use std::ffi::OsString;
use std::fmt;
use std::time::Duration;

use clap::{Parser, ValueEnum};
use thiserror::Error;

pub const DEFAULT_LIVE_ITERATIONS: u32 = 512;
pub const DEFAULT_MOVING_LIVE_ITERATIONS: u32 = 160;
pub const DEFAULT_EXPORT_ITERATIONS: u32 = 2_048;
pub const DEFAULT_ADAPTIVE_TARGET_FRAME_MS: u64 = 16;
pub const DEFAULT_ADAPTIVE_MOVEMENT_IDLE_AFTER_MS: u64 = 120;
pub const DEFAULT_ADAPTIVE_IDLE_REFINE_AFTER_MS: u64 = 260;
pub const DEFAULT_EXPORT_SUPERSAMPLING: u32 = 1;

/// Command-line flags for v1 runtime configuration.
#[derive(Debug, Clone, Parser, PartialEq, Eq)]
#[command(
    name = "fractals",
    about = "Keyboard-driven Mandelbrot and Julia fractal explorer"
)]
pub struct AppConfigArgs {
    /// Refined live viewport iteration count used after interaction settles.
    #[arg(long, default_value_t = DEFAULT_LIVE_ITERATIONS)]
    pub live_iterations: u32,

    /// Lower live viewport iteration count used during active movement.
    #[arg(long, default_value_t = DEFAULT_MOVING_LIVE_ITERATIONS)]
    pub moving_live_iterations: u32,

    /// High-quality offscreen export iteration count.
    #[arg(long, default_value_t = DEFAULT_EXPORT_ITERATIONS)]
    pub export_iterations: u32,

    /// Frame budget used by adaptive quality decisions, in milliseconds.
    #[arg(long, default_value_t = DEFAULT_ADAPTIVE_TARGET_FRAME_MS)]
    pub adaptive_target_frame_ms: u64,

    /// Inactivity threshold before movement is considered stopped, in milliseconds.
    #[arg(long, default_value_t = DEFAULT_ADAPTIVE_MOVEMENT_IDLE_AFTER_MS)]
    pub adaptive_movement_idle_after_ms: u64,

    /// Inactivity threshold before refined live quality is restored, in milliseconds.
    #[arg(long, default_value_t = DEFAULT_ADAPTIVE_IDLE_REFINE_AFTER_MS)]
    pub adaptive_idle_refine_after_ms: u64,

    /// Explicit PNG export width in physical pixels. Must be paired with --export-height.
    #[arg(long)]
    pub export_width: Option<u32>,

    /// Explicit PNG export height in physical pixels. Must be paired with --export-width.
    #[arg(long)]
    pub export_height: Option<u32>,

    /// Export supersampling factor. 1 disables supersampling.
    #[arg(long, default_value_t = DEFAULT_EXPORT_SUPERSAMPLING)]
    pub export_supersampling: u32,

    /// Export antialiasing mode for renderers that support it.
    #[arg(long, value_enum, default_value_t = AntialiasingMode::None)]
    pub export_antialiasing: AntialiasingMode,

    /// Fixed palette seed for deterministic smoke runs.
    #[arg(long)]
    pub smoke_palette_seed: Option<u64>,
}

impl Default for AppConfigArgs {
    fn default() -> Self {
        Self {
            live_iterations: DEFAULT_LIVE_ITERATIONS,
            moving_live_iterations: DEFAULT_MOVING_LIVE_ITERATIONS,
            export_iterations: DEFAULT_EXPORT_ITERATIONS,
            adaptive_target_frame_ms: DEFAULT_ADAPTIVE_TARGET_FRAME_MS,
            adaptive_movement_idle_after_ms: DEFAULT_ADAPTIVE_MOVEMENT_IDLE_AFTER_MS,
            adaptive_idle_refine_after_ms: DEFAULT_ADAPTIVE_IDLE_REFINE_AFTER_MS,
            export_width: None,
            export_height: None,
            export_supersampling: DEFAULT_EXPORT_SUPERSAMPLING,
            export_antialiasing: AntialiasingMode::None,
            smoke_palette_seed: None,
        }
    }
}

/// Fully validated runtime configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeConfig {
    pub quality: QualityConfig,
    pub export_resolution_policy: ExportResolutionPolicy,
    pub smoke_palette_seed: Option<u64>,
    pub persistence: PersistencePolicy,
}

impl RuntimeConfig {
    pub fn try_parse_from<I, T>(args: I) -> Result<Self, ConfigError>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        let args = AppConfigArgs::try_parse_from(args).map_err(ConfigError::Cli)?;
        Self::try_from(args)
    }

    pub fn uses_persistent_storage(&self) -> bool {
        self.persistence.uses_storage()
    }
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            quality: QualityConfig::default(),
            export_resolution_policy: ExportResolutionPolicy::default(),
            smoke_palette_seed: None,
            persistence: PersistencePolicy::RuntimeOnly,
        }
    }
}

impl TryFrom<AppConfigArgs> for RuntimeConfig {
    type Error = ConfigError;

    fn try_from(args: AppConfigArgs) -> Result<Self, Self::Error> {
        validate_positive("live_iterations", args.live_iterations)?;
        validate_positive("moving_live_iterations", args.moving_live_iterations)?;
        validate_positive("export_iterations", args.export_iterations)?;
        validate_positive("adaptive_target_frame_ms", args.adaptive_target_frame_ms)?;
        validate_positive(
            "adaptive_movement_idle_after_ms",
            args.adaptive_movement_idle_after_ms,
        )?;
        validate_positive(
            "adaptive_idle_refine_after_ms",
            args.adaptive_idle_refine_after_ms,
        )?;
        validate_positive("export_supersampling", args.export_supersampling)?;

        if args.adaptive_idle_refine_after_ms < args.adaptive_movement_idle_after_ms {
            return Err(ConfigError::InvalidAdaptiveThresholds {
                movement_idle_after_ms: args.adaptive_movement_idle_after_ms,
                idle_refine_after_ms: args.adaptive_idle_refine_after_ms,
            });
        }

        let export_resolution_policy = match (args.export_width, args.export_height) {
            (Some(width), Some(height)) => {
                ExportResolutionPolicy::Explicit(PixelDimensions::new(width, height)?)
            }
            (None, None) => ExportResolutionPolicy::ActiveMonitorPhysicalPixels,
            _ => return Err(ConfigError::IncompleteExportDimensions),
        };

        Ok(Self {
            quality: QualityConfig {
                live_iterations: args.live_iterations,
                moving_live_iterations: args.moving_live_iterations,
                export_iterations: args.export_iterations,
                adaptive: AdaptiveQualityConfig {
                    target_frame_time: Duration::from_millis(args.adaptive_target_frame_ms),
                    movement_idle_after: Duration::from_millis(
                        args.adaptive_movement_idle_after_ms,
                    ),
                    idle_refine_after: Duration::from_millis(args.adaptive_idle_refine_after_ms),
                },
                export_sampling: ExportSamplingConfig {
                    supersampling: args.export_supersampling,
                    antialiasing: args.export_antialiasing,
                },
            },
            export_resolution_policy,
            smoke_palette_seed: args.smoke_palette_seed,
            persistence: PersistencePolicy::RuntimeOnly,
        })
    }
}

/// Live and export render quality settings that are independent of renderer internals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QualityConfig {
    pub live_iterations: u32,
    pub moving_live_iterations: u32,
    pub export_iterations: u32,
    pub adaptive: AdaptiveQualityConfig,
    pub export_sampling: ExportSamplingConfig,
}

impl Default for QualityConfig {
    fn default() -> Self {
        Self {
            live_iterations: DEFAULT_LIVE_ITERATIONS,
            moving_live_iterations: DEFAULT_MOVING_LIVE_ITERATIONS,
            export_iterations: DEFAULT_EXPORT_ITERATIONS,
            adaptive: AdaptiveQualityConfig::default(),
            export_sampling: ExportSamplingConfig::default(),
        }
    }
}

/// Thresholds used by the pure adaptive-quality state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdaptiveQualityConfig {
    pub target_frame_time: Duration,
    pub movement_idle_after: Duration,
    pub idle_refine_after: Duration,
}

impl Default for AdaptiveQualityConfig {
    fn default() -> Self {
        Self {
            target_frame_time: Duration::from_millis(DEFAULT_ADAPTIVE_TARGET_FRAME_MS),
            movement_idle_after: Duration::from_millis(DEFAULT_ADAPTIVE_MOVEMENT_IDLE_AFTER_MS),
            idle_refine_after: Duration::from_millis(DEFAULT_ADAPTIVE_IDLE_REFINE_AFTER_MS),
        }
    }
}

/// Export sampling knobs reserved for renderer/export implementation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportSamplingConfig {
    pub supersampling: u32,
    pub antialiasing: AntialiasingMode,
}

impl Default for ExportSamplingConfig {
    fn default() -> Self {
        Self {
            supersampling: DEFAULT_EXPORT_SUPERSAMPLING,
            antialiasing: AntialiasingMode::None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum AntialiasingMode {
    None,
    Box,
}

impl fmt::Display for AntialiasingMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("none"),
            Self::Box => f.write_str("box"),
        }
    }
}

/// Export resolution selection. The default delegates to the active monitor's
/// physical pixel dimensions and deliberately carries no logical-window input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExportResolutionPolicy {
    ActiveMonitorPhysicalPixels,
    Explicit(PixelDimensions),
}

impl ExportResolutionPolicy {
    pub fn resolve(self, active_monitor_physical_pixels: PixelDimensions) -> PixelDimensions {
        match self {
            Self::ActiveMonitorPhysicalPixels => active_monitor_physical_pixels,
            Self::Explicit(dimensions) => dimensions,
        }
    }

    pub fn is_active_monitor_default(self) -> bool {
        matches!(self, Self::ActiveMonitorPhysicalPixels)
    }
}

impl Default for ExportResolutionPolicy {
    fn default() -> Self {
        Self::ActiveMonitorPhysicalPixels
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PixelDimensions {
    pub width: u32,
    pub height: u32,
}

impl PixelDimensions {
    pub fn new(width: u32, height: u32) -> Result<Self, ConfigError> {
        validate_positive("width", width)?;
        validate_positive("height", height)?;
        Ok(Self { width, height })
    }
}

impl fmt::Display for PixelDimensions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{}", self.width, self.height)
    }
}

/// Config is never loaded from or saved to persistent storage in v1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PersistencePolicy {
    RuntimeOnly,
}

impl PersistencePolicy {
    pub fn uses_storage(self) -> bool {
        match self {
            Self::RuntimeOnly => false,
        }
    }
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error(transparent)]
    Cli(#[from] clap::Error),

    #[error("{field} must be greater than zero")]
    NonPositive { field: &'static str },

    #[error("export width and export height must be provided together")]
    IncompleteExportDimensions,

    #[error(
        "adaptive idle refinement threshold ({idle_refine_after_ms} ms) must be greater than or equal to movement idle threshold ({movement_idle_after_ms} ms)"
    )]
    InvalidAdaptiveThresholds {
        movement_idle_after_ms: u64,
        idle_refine_after_ms: u64,
    },
}

fn validate_positive<T>(field: &'static str, value: T) -> Result<(), ConfigError>
where
    T: PartialEq + From<u8>,
{
    if value == T::from(0) {
        return Err(ConfigError::NonPositive { field });
    }

    Ok(())
}
