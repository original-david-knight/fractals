use std::fs;
use std::time::Duration;

use assert_cmd::Command;
use fractals::config::{
    AdaptiveQualityConfig, AntialiasingMode, ExportResolutionPolicy, ExportSamplingConfig,
    PixelDimensions, QualityConfig,
};
use fractals::quality::{AdaptiveActivity, QualityState};
use serde_json::Value;

#[test]
fn adaptive_frame_loop_lowers_slow_refined_quality_and_recovers_when_fast() {
    let config = QualityConfig {
        live_iterations: 800,
        moving_live_iterations: 200,
        adaptive: AdaptiveQualityConfig {
            target_frame_time: Duration::from_millis(16),
            movement_idle_after: Duration::from_millis(120),
            idle_refine_after: Duration::from_millis(260),
        },
        ..QualityConfig::default()
    };
    let mut quality = QualityState::new(
        config.clone(),
        PixelDimensions::new(800, 450).unwrap(),
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels,
    );

    let slow_report = quality.record_frame_timing(Duration::from_millis(40));
    assert!(slow_report.adjusted_live_iterations());
    assert_eq!(quality.current_live_iterations(), 600);
    assert_eq!(slow_report.frame_timing.frames_recorded, 1);
    assert_eq!(
        slow_report.frame_timing.latest_frame_within_target,
        Some(false)
    );

    for _ in 0..16 {
        quality.record_frame_timing(Duration::from_millis(8));
    }

    assert_eq!(quality.adaptive_activity(), AdaptiveActivity::IdleRefined);
    assert!(
        quality.current_live_iterations() > 600,
        "fast frames should allow refined quality to recover"
    );
    assert!(
        quality.current_live_iterations() <= config.live_iterations,
        "adaptive recovery must not exceed refined live quality"
    );
}

#[test]
fn movement_and_idle_transitions_keep_low_cost_quality_until_refinement() {
    let config = QualityConfig {
        live_iterations: 640,
        moving_live_iterations: 160,
        adaptive: AdaptiveQualityConfig {
            target_frame_time: Duration::from_millis(16),
            movement_idle_after: Duration::from_millis(100),
            idle_refine_after: Duration::from_millis(250),
        },
        ..QualityConfig::default()
    };
    let mut quality = QualityState::new(
        config.clone(),
        PixelDimensions::new(640, 360).unwrap(),
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels,
    );

    quality.record_movement();
    assert_eq!(quality.adaptive_activity(), AdaptiveActivity::Moving);
    assert_eq!(quality.current_live_iterations(), 160);

    quality.record_frame_timing(Duration::from_millis(6));
    assert_eq!(
        quality.current_live_iterations(),
        config.moving_live_iterations,
        "active movement should not climb above moving-live quality"
    );

    assert_eq!(
        quality.update_after_inactivity(Duration::from_millis(150)),
        AdaptiveActivity::IdlePendingRefinement
    );
    quality.record_frame_timing(Duration::from_millis(6));
    assert_eq!(quality.current_live_iterations(), 160);

    assert_eq!(
        quality.update_after_inactivity(Duration::from_millis(250)),
        AdaptiveActivity::IdleRefined
    );
    assert_eq!(quality.current_live_iterations(), 640);
}

#[test]
fn quality_boundaries_preserve_export_settings_and_lower_cost_live_floor() {
    let config = QualityConfig {
        live_iterations: 180,
        moving_live_iterations: 360,
        export_iterations: 2400,
        export_sampling: ExportSamplingConfig {
            supersampling: 2,
            antialiasing: AntialiasingMode::Box,
        },
        ..QualityConfig::default()
    };
    let mut quality = QualityState::new(
        config.clone(),
        PixelDimensions::new(320, 180).unwrap(),
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels,
    );

    quality.record_movement();
    assert_eq!(
        quality.current_live_iterations(),
        config.live_iterations,
        "moving-live quality must not become more expensive than refined live quality"
    );

    for _ in 0..4 {
        quality.record_frame_timing(Duration::from_millis(40));
    }

    assert_eq!(quality.current_live_iterations(), config.live_iterations);
    assert_eq!(quality.export_iterations(), config.export_iterations);
    assert_eq!(quality.config().export_sampling.supersampling, 2);
    assert_eq!(
        quality.config().export_sampling.antialiasing,
        AntialiasingMode::Box
    );
}

#[test]
fn instrumentation_snapshot_includes_timing_resolution_and_export_policy() {
    let config = QualityConfig {
        adaptive: AdaptiveQualityConfig {
            target_frame_time: Duration::from_millis(20),
            ..AdaptiveQualityConfig::default()
        },
        ..QualityConfig::default()
    };
    let mut quality = QualityState::new(
        config,
        PixelDimensions::new(800, 450).unwrap(),
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels,
    );
    let export_policy = ExportResolutionPolicy::Explicit(PixelDimensions::new(3840, 2160).unwrap());

    quality.set_export_resolution_policy(export_policy);
    let report = quality.record_live_frame(
        Duration::from_millis(18),
        PixelDimensions::new(1920, 1080).unwrap(),
    );
    let instrumentation = quality.instrumentation();

    assert_eq!(report.frame_timing.latest_frame_within_target, Some(true));
    assert_eq!(instrumentation.active_live_iterations, 512);
    assert_eq!(
        instrumentation.current_render_resolution,
        PixelDimensions::new(1920, 1080).unwrap()
    );
    assert_eq!(instrumentation.export_resolution_policy, export_policy);
    assert_eq!(
        instrumentation.frame_timing.latest_frame_time(),
        Some(Duration::from_millis(18))
    );
    assert_eq!(
        instrumentation.frame_timing.smoothed_frame_time(),
        Some(Duration::from_millis(18))
    );
    assert_eq!(instrumentation.frame_timing.frames_recorded, 1);
}

#[test]
fn render_smoke_benchmark_records_frame_timing_evidence_without_fps_gate() {
    let tempdir = tempfile::tempdir().unwrap();
    let output = tempdir.path().join("perf.json");

    Command::cargo_bin("fractals-render-smoke")
        .unwrap()
        .args([
            "--backend",
            "cpu",
            "--benchmark-frames",
            "3",
            "--width",
            "24",
            "--height",
            "16",
            "--palette-seed",
            "12345",
            "--iterations",
            "32",
            "--out",
            output.to_str().unwrap(),
        ])
        .assert()
        .success();

    let evidence: Value = serde_json::from_slice(&fs::read(output).unwrap()).unwrap();

    assert_eq!(evidence["status"], "done");
    assert_eq!(evidence["dimensions"], "24x16");
    assert_eq!(evidence["iterations"], 32);
    assert_eq!(evidence["benchmark_frames"], 3);
    assert_eq!(evidence["backend"], "cpu-requested");

    let frame_times = evidence["timing"]["frame_times_ms"].as_array().unwrap();
    assert_eq!(frame_times.len(), 3);
    assert!(
        frame_times.iter().all(|value| value
            .as_f64()
            .is_some_and(|milliseconds| milliseconds >= 0.0)),
        "benchmark evidence should record measured frame timings without enforcing 60 FPS"
    );
    assert!(evidence["timing"]["average_ms"].as_f64().unwrap() >= 0.0);
}
