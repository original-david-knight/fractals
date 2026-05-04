//! Pure quality policy state for live rendering, export rendering, and overlays.

use std::time::Duration;

use crate::config::{ExportResolutionPolicy, PixelDimensions, QualityConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AdaptiveActivity {
    Moving,
    IdlePendingRefinement,
    IdleRefined,
}

impl AdaptiveActivity {
    pub fn is_moving(self) -> bool {
        matches!(self, Self::Moving)
    }

    pub fn is_idle(self) -> bool {
        matches!(self, Self::IdlePendingRefinement | Self::IdleRefined)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QualityState {
    config: QualityConfig,
    current_live_iterations: u32,
    export_iterations: u32,
    current_render_resolution: PixelDimensions,
    export_resolution_policy: ExportResolutionPolicy,
    adaptive_activity: AdaptiveActivity,
}

impl QualityState {
    pub fn new(
        config: QualityConfig,
        current_render_resolution: PixelDimensions,
        export_resolution_policy: ExportResolutionPolicy,
    ) -> Self {
        Self {
            current_live_iterations: config.live_iterations,
            export_iterations: config.export_iterations,
            config,
            current_render_resolution,
            export_resolution_policy,
            adaptive_activity: AdaptiveActivity::IdleRefined,
        }
    }

    pub fn snapshot(&self) -> QualitySnapshot {
        QualitySnapshot {
            current_live_iterations: self.current_live_iterations,
            export_iterations: self.export_iterations,
            current_render_resolution: self.current_render_resolution,
            export_resolution_policy: self.export_resolution_policy,
            adaptive_activity: self.adaptive_activity,
        }
    }

    pub fn config(&self) -> &QualityConfig {
        &self.config
    }

    pub fn current_live_iterations(&self) -> u32 {
        self.current_live_iterations
    }

    pub fn export_iterations(&self) -> u32 {
        self.export_iterations
    }

    pub fn current_render_resolution(&self) -> PixelDimensions {
        self.current_render_resolution
    }

    pub fn export_resolution_policy(&self) -> ExportResolutionPolicy {
        self.export_resolution_policy
    }

    pub fn adaptive_activity(&self) -> AdaptiveActivity {
        self.adaptive_activity
    }

    pub fn set_render_resolution(&mut self, dimensions: PixelDimensions) {
        self.current_render_resolution = dimensions;
    }

    pub fn set_export_resolution_policy(&mut self, policy: ExportResolutionPolicy) {
        self.export_resolution_policy = policy;
    }

    pub fn record_movement(&mut self) {
        self.adaptive_activity = AdaptiveActivity::Moving;
        self.current_live_iterations = self.config.moving_live_iterations;
    }

    pub fn update_after_inactivity(&mut self, elapsed_since_input: Duration) -> AdaptiveActivity {
        let adaptive_activity = if elapsed_since_input < self.config.adaptive.movement_idle_after {
            AdaptiveActivity::Moving
        } else if elapsed_since_input < self.config.adaptive.idle_refine_after {
            AdaptiveActivity::IdlePendingRefinement
        } else {
            AdaptiveActivity::IdleRefined
        };

        self.adaptive_activity = adaptive_activity;
        self.current_live_iterations = match adaptive_activity {
            AdaptiveActivity::Moving | AdaptiveActivity::IdlePendingRefinement => {
                self.config.moving_live_iterations
            }
            AdaptiveActivity::IdleRefined => self.config.live_iterations,
        };

        adaptive_activity
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QualitySnapshot {
    pub current_live_iterations: u32,
    pub export_iterations: u32,
    pub current_render_resolution: PixelDimensions,
    pub export_resolution_policy: ExportResolutionPolicy,
    pub adaptive_activity: AdaptiveActivity,
}
