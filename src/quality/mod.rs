//! Pure quality policy state for live rendering, export rendering, and overlays.

use std::time::Duration;

use crate::config::{ExportResolutionPolicy, PixelDimensions, QualityConfig};

const SLOW_FRAME_ITERATION_REDUCTION_DENOMINATOR: u32 = 4;
const FAST_FRAME_ITERATION_RECOVERY_DENOMINATOR: u32 = 4;
const FRAME_TIMING_PREVIOUS_WEIGHT: u128 = 3;
const FRAME_TIMING_NEW_WEIGHT: u128 = 1;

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
    frame_timing: FrameTimingState,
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
            frame_timing: FrameTimingState::default(),
        }
    }

    pub fn snapshot(&self) -> QualitySnapshot {
        QualitySnapshot {
            current_live_iterations: self.current_live_iterations,
            export_iterations: self.export_iterations,
            current_render_resolution: self.current_render_resolution,
            export_resolution_policy: self.export_resolution_policy,
            adaptive_activity: self.adaptive_activity,
            frame_timing: self
                .frame_timing
                .snapshot(self.config.adaptive.target_frame_time),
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

    pub fn frame_timing(&self) -> FrameTimingSnapshot {
        self.frame_timing
            .snapshot(self.config.adaptive.target_frame_time)
    }

    pub fn instrumentation(&self) -> QualityInstrumentation {
        self.snapshot().instrumentation()
    }

    pub fn set_render_resolution(&mut self, dimensions: PixelDimensions) {
        self.current_render_resolution = dimensions;
    }

    pub fn set_export_resolution_policy(&mut self, policy: ExportResolutionPolicy) {
        self.export_resolution_policy = policy;
    }

    pub fn record_movement(&mut self) {
        self.adaptive_activity = AdaptiveActivity::Moving;
        self.current_live_iterations = self.moving_live_iterations();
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
        self.current_live_iterations = self.activity_target_iterations(adaptive_activity);

        adaptive_activity
    }

    pub fn record_live_frame(
        &mut self,
        frame_time: Duration,
        render_resolution: PixelDimensions,
    ) -> QualityFrameReport {
        self.set_render_resolution(render_resolution);
        self.record_frame_timing(frame_time)
    }

    pub fn record_frame_timing(&mut self, frame_time: Duration) -> QualityFrameReport {
        let previous_live_iterations = self.current_live_iterations;
        self.frame_timing
            .record(frame_time, self.config.adaptive.target_frame_time);
        self.adapt_live_iterations_to_frame_budget();

        QualityFrameReport {
            previous_live_iterations,
            current_live_iterations: self.current_live_iterations,
            adaptive_activity: self.adaptive_activity,
            frame_timing: self.frame_timing(),
        }
    }

    fn adapt_live_iterations_to_frame_budget(&mut self) {
        let target_frame_time = self.config.adaptive.target_frame_time;
        let Some(smoothed_frame_time) = self.frame_timing.smoothed_frame_time else {
            return;
        };

        if smoothed_frame_time > target_frame_time {
            self.current_live_iterations = reduce_iterations_toward(
                self.current_live_iterations,
                self.moving_live_iterations(),
            );
            return;
        }

        match self.adaptive_activity {
            AdaptiveActivity::Moving | AdaptiveActivity::IdlePendingRefinement => {
                self.current_live_iterations = self.moving_live_iterations();
            }
            AdaptiveActivity::IdleRefined => {
                self.current_live_iterations = increase_iterations_toward(
                    self.current_live_iterations,
                    self.config.live_iterations,
                );
            }
        }
    }

    fn activity_target_iterations(&self, adaptive_activity: AdaptiveActivity) -> u32 {
        match adaptive_activity {
            AdaptiveActivity::Moving | AdaptiveActivity::IdlePendingRefinement => {
                self.moving_live_iterations()
            }
            AdaptiveActivity::IdleRefined => self.config.live_iterations,
        }
    }

    fn moving_live_iterations(&self) -> u32 {
        self.config
            .moving_live_iterations
            .min(self.config.live_iterations)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QualitySnapshot {
    pub current_live_iterations: u32,
    pub export_iterations: u32,
    pub current_render_resolution: PixelDimensions,
    pub export_resolution_policy: ExportResolutionPolicy,
    pub adaptive_activity: AdaptiveActivity,
    pub frame_timing: FrameTimingSnapshot,
}

impl QualitySnapshot {
    pub fn active_live_iterations(self) -> u32 {
        self.current_live_iterations
    }

    pub fn instrumentation(self) -> QualityInstrumentation {
        QualityInstrumentation {
            active_live_iterations: self.current_live_iterations,
            current_render_resolution: self.current_render_resolution,
            export_resolution_policy: self.export_resolution_policy,
            frame_timing: self.frame_timing,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QualityInstrumentation {
    pub active_live_iterations: u32,
    pub current_render_resolution: PixelDimensions,
    pub export_resolution_policy: ExportResolutionPolicy,
    pub frame_timing: FrameTimingSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QualityFrameReport {
    pub previous_live_iterations: u32,
    pub current_live_iterations: u32,
    pub adaptive_activity: AdaptiveActivity,
    pub frame_timing: FrameTimingSnapshot,
}

impl QualityFrameReport {
    pub fn adjusted_live_iterations(self) -> bool {
        self.previous_live_iterations != self.current_live_iterations
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameTimingSnapshot {
    pub target_frame_time_micros: u32,
    pub latest_frame_time_micros: Option<u32>,
    pub smoothed_frame_time_micros: Option<u32>,
    pub frames_recorded: u64,
    pub latest_frame_within_target: Option<bool>,
}

impl FrameTimingSnapshot {
    pub fn target_frame_time(self) -> Duration {
        micros_to_duration(self.target_frame_time_micros)
    }

    pub fn latest_frame_time(self) -> Option<Duration> {
        self.latest_frame_time_micros.map(micros_to_duration)
    }

    pub fn smoothed_frame_time(self) -> Option<Duration> {
        self.smoothed_frame_time_micros.map(micros_to_duration)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
struct FrameTimingState {
    latest_frame_time: Option<Duration>,
    smoothed_frame_time: Option<Duration>,
    frames_recorded: u64,
    latest_frame_within_target: Option<bool>,
}

impl FrameTimingState {
    fn snapshot(self, target_frame_time: Duration) -> FrameTimingSnapshot {
        FrameTimingSnapshot {
            target_frame_time_micros: duration_to_micros(target_frame_time),
            latest_frame_time_micros: self.latest_frame_time.map(duration_to_micros),
            smoothed_frame_time_micros: self.smoothed_frame_time.map(duration_to_micros),
            frames_recorded: self.frames_recorded,
            latest_frame_within_target: self.latest_frame_within_target,
        }
    }

    fn record(&mut self, frame_time: Duration, target_frame_time: Duration) {
        self.latest_frame_time = Some(frame_time);
        self.smoothed_frame_time = Some(match self.smoothed_frame_time {
            Some(previous) => weighted_duration(previous, frame_time),
            None => frame_time,
        });
        self.frames_recorded = self.frames_recorded.saturating_add(1);
        self.latest_frame_within_target = Some(frame_time <= target_frame_time);
    }
}

fn reduce_iterations_toward(current: u32, floor: u32) -> u32 {
    if current <= floor {
        return current;
    }

    let reduction = (current / SLOW_FRAME_ITERATION_REDUCTION_DENOMINATOR).max(1);
    current.saturating_sub(reduction).max(floor)
}

fn increase_iterations_toward(current: u32, ceiling: u32) -> u32 {
    if current >= ceiling {
        return current;
    }

    let increase = (current / FAST_FRAME_ITERATION_RECOVERY_DENOMINATOR).max(1);
    current.saturating_add(increase).min(ceiling)
}

fn weighted_duration(previous: Duration, current: Duration) -> Duration {
    let weighted_nanos = previous
        .as_nanos()
        .saturating_mul(FRAME_TIMING_PREVIOUS_WEIGHT)
        .saturating_add(current.as_nanos().saturating_mul(FRAME_TIMING_NEW_WEIGHT))
        / (FRAME_TIMING_PREVIOUS_WEIGHT + FRAME_TIMING_NEW_WEIGHT);
    let nanos = u64::try_from(weighted_nanos).unwrap_or(u64::MAX);

    Duration::from_nanos(nanos)
}

fn duration_to_micros(duration: Duration) -> u32 {
    u32::try_from(duration.as_micros()).unwrap_or(u32::MAX)
}

fn micros_to_duration(micros: u32) -> Duration {
    Duration::from_micros(u64::from(micros))
}
