use std::time::Duration;

use fractals::config::{ExportResolutionPolicy, PixelDimensions, QualityConfig, RuntimeConfig};
use fractals::quality::{AdaptiveActivity, QualityState};

#[test]
fn quality_state_exposes_overlay_snapshot_values() {
    let config = RuntimeConfig::default();
    let render_resolution = PixelDimensions::new(1280, 720).unwrap();
    let quality = QualityState::new(
        config.quality.clone(),
        render_resolution,
        config.export_resolution_policy,
    );
    let snapshot = quality.snapshot();

    assert_eq!(
        snapshot.current_live_iterations,
        config.quality.live_iterations
    );
    assert_eq!(snapshot.export_iterations, config.quality.export_iterations);
    assert_eq!(snapshot.current_render_resolution, render_resolution);
    assert_eq!(
        snapshot.export_resolution_policy,
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels
    );
    assert_eq!(snapshot.adaptive_activity, AdaptiveActivity::IdleRefined);
    assert_eq!(
        snapshot.frame_timing.target_frame_time(),
        config.quality.adaptive.target_frame_time
    );
    assert_eq!(snapshot.frame_timing.latest_frame_time(), None);
    assert_eq!(snapshot.frame_timing.smoothed_frame_time(), None);
    assert_eq!(snapshot.frame_timing.frames_recorded, 0);

    let instrumentation = snapshot.instrumentation();
    assert_eq!(
        instrumentation.active_live_iterations,
        config.quality.live_iterations
    );
    assert_eq!(instrumentation.current_render_resolution, render_resolution);
    assert_eq!(
        instrumentation.export_resolution_policy,
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels
    );
}

#[test]
fn live_and_export_iteration_counts_are_independent() {
    let config = QualityConfig {
        live_iterations: 600,
        moving_live_iterations: 150,
        export_iterations: 3000,
        ..QualityConfig::default()
    };
    let mut quality = QualityState::new(
        config,
        PixelDimensions::new(800, 600).unwrap(),
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels,
    );

    assert_eq!(quality.current_live_iterations(), 600);
    assert_eq!(quality.export_iterations(), 3000);

    quality.record_movement();

    assert_eq!(quality.current_live_iterations(), 150);
    assert_eq!(quality.export_iterations(), 3000);
}

#[test]
fn adaptive_policy_transitions_without_renderer_or_window() {
    let config = QualityConfig {
        live_iterations: 500,
        moving_live_iterations: 125,
        export_iterations: 2500,
        ..QualityConfig::default()
    };
    let mut quality = QualityState::new(
        config.clone(),
        PixelDimensions::new(640, 480).unwrap(),
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels,
    );

    quality.record_movement();
    assert_eq!(quality.adaptive_activity(), AdaptiveActivity::Moving);
    assert_eq!(
        quality.current_live_iterations(),
        config.moving_live_iterations
    );

    let still_moving = config.adaptive.movement_idle_after - Duration::from_millis(1);
    assert_eq!(
        quality.update_after_inactivity(still_moving),
        AdaptiveActivity::Moving
    );
    assert_eq!(
        quality.current_live_iterations(),
        config.moving_live_iterations
    );

    assert_eq!(
        quality.update_after_inactivity(config.adaptive.movement_idle_after),
        AdaptiveActivity::IdlePendingRefinement
    );
    assert_eq!(
        quality.current_live_iterations(),
        config.moving_live_iterations
    );

    assert_eq!(
        quality.update_after_inactivity(config.adaptive.idle_refine_after),
        AdaptiveActivity::IdleRefined
    );
    assert_eq!(quality.current_live_iterations(), config.live_iterations);
}

#[test]
fn quality_state_tracks_render_resolution_and_export_policy_changes() {
    let mut quality = QualityState::new(
        QualityConfig::default(),
        PixelDimensions::new(800, 600).unwrap(),
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels,
    );
    let explicit_export =
        ExportResolutionPolicy::Explicit(PixelDimensions::new(3000, 2000).unwrap());

    quality.set_render_resolution(PixelDimensions::new(1920, 1080).unwrap());
    quality.set_export_resolution_policy(explicit_export);

    let snapshot = quality.snapshot();
    assert_eq!(
        snapshot.current_render_resolution,
        PixelDimensions::new(1920, 1080).unwrap()
    );
    assert_eq!(snapshot.export_resolution_policy, explicit_export);
}
