use std::time::Duration;

use fractals::config::{
    AntialiasingMode, ConfigError, DEFAULT_EXPORT_ITERATIONS, DEFAULT_LIVE_ITERATIONS,
    DEFAULT_MOVING_LIVE_ITERATIONS, ExportResolutionPolicy, PersistencePolicy, PixelDimensions,
    RuntimeConfig,
};

#[test]
fn defaults_are_runtime_only_and_use_active_monitor_export_policy() {
    let config = RuntimeConfig::default();

    assert_eq!(config.persistence, PersistencePolicy::RuntimeOnly);
    assert!(!config.uses_persistent_storage());
    assert_eq!(
        config.export_resolution_policy,
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels
    );
    assert!(config.smoke_palette_seed.is_none());
    assert_eq!(config.quality.live_iterations, DEFAULT_LIVE_ITERATIONS);
    assert_eq!(
        config.quality.moving_live_iterations,
        DEFAULT_MOVING_LIVE_ITERATIONS
    );
    assert_eq!(config.quality.export_iterations, DEFAULT_EXPORT_ITERATIONS);
    assert_ne!(
        config.quality.live_iterations,
        config.quality.export_iterations
    );
    assert_eq!(config.quality.export_sampling.supersampling, 1);
    assert_eq!(
        config.quality.export_sampling.antialiasing,
        AntialiasingMode::None
    );
}

#[test]
fn cli_parses_quality_seed_sampling_and_explicit_dimensions() {
    let config = RuntimeConfig::try_parse_from([
        "fractals",
        "--live-iterations",
        "700",
        "--moving-live-iterations",
        "175",
        "--export-iterations",
        "2800",
        "--adaptive-target-frame-ms",
        "17",
        "--adaptive-movement-idle-after-ms",
        "90",
        "--adaptive-idle-refine-after-ms",
        "220",
        "--export-width",
        "3840",
        "--export-height",
        "2160",
        "--export-supersampling",
        "2",
        "--export-antialiasing",
        "box",
        "--smoke-palette-seed",
        "123456789",
    ])
    .unwrap();

    assert_eq!(config.quality.live_iterations, 700);
    assert_eq!(config.quality.moving_live_iterations, 175);
    assert_eq!(config.quality.export_iterations, 2800);
    assert_eq!(
        config.quality.adaptive.target_frame_time,
        Duration::from_millis(17)
    );
    assert_eq!(
        config.quality.adaptive.movement_idle_after,
        Duration::from_millis(90)
    );
    assert_eq!(
        config.quality.adaptive.idle_refine_after,
        Duration::from_millis(220)
    );
    assert_eq!(config.quality.export_sampling.supersampling, 2);
    assert_eq!(
        config.quality.export_sampling.antialiasing,
        AntialiasingMode::Box
    );
    assert_eq!(config.smoke_palette_seed, Some(123456789));
    assert_eq!(
        config.export_resolution_policy,
        ExportResolutionPolicy::Explicit(PixelDimensions::new(3840, 2160).unwrap())
    );
}

#[test]
fn runtime_settings_are_not_carried_between_parse_calls() {
    let first = RuntimeConfig::try_parse_from([
        "fractals",
        "--live-iterations",
        "900",
        "--smoke-palette-seed",
        "42",
    ])
    .unwrap();
    let next_launch = RuntimeConfig::try_parse_from(["fractals"]).unwrap();

    assert_eq!(first.quality.live_iterations, 900);
    assert_eq!(first.smoke_palette_seed, Some(42));
    assert_eq!(next_launch.quality.live_iterations, DEFAULT_LIVE_ITERATIONS);
    assert_eq!(next_launch.smoke_palette_seed, None);
    assert!(!next_launch.uses_persistent_storage());
}

#[test]
fn explicit_export_dimensions_override_active_monitor_resolution() {
    let config = RuntimeConfig::try_parse_from([
        "fractals",
        "--export-width",
        "2560",
        "--export-height",
        "1440",
    ])
    .unwrap();
    let active_monitor = PixelDimensions::new(1920, 1080).unwrap();

    assert_eq!(
        config.export_resolution_policy.resolve(active_monitor),
        PixelDimensions::new(2560, 1440).unwrap()
    );
}

#[test]
fn default_export_resolution_uses_active_monitor_physical_pixels_without_display() {
    let config = RuntimeConfig::default();
    let active_monitor_physical = PixelDimensions::new(3440, 1440).unwrap();
    let logical_window_size = PixelDimensions::new(1720, 720).unwrap();

    assert_eq!(
        config
            .export_resolution_policy
            .resolve(active_monitor_physical),
        active_monitor_physical
    );
    assert_ne!(
        config
            .export_resolution_policy
            .resolve(active_monitor_physical),
        logical_window_size
    );
}

#[test]
fn cli_rejects_partial_export_dimensions() {
    let error = RuntimeConfig::try_parse_from(["fractals", "--export-width", "1920"])
        .expect_err("width without height should fail");

    assert!(matches!(error, ConfigError::IncompleteExportDimensions));
}

#[test]
fn cli_rejects_invalid_adaptive_threshold_order() {
    let error = RuntimeConfig::try_parse_from([
        "fractals",
        "--adaptive-movement-idle-after-ms",
        "300",
        "--adaptive-idle-refine-after-ms",
        "100",
    ])
    .expect_err("refine threshold before movement idle should fail");

    assert!(matches!(
        error,
        ConfigError::InvalidAdaptiveThresholds {
            movement_idle_after_ms: 300,
            idle_refine_after_ms: 100
        }
    ));
}
