use fractals::app::monitor::{
    MonitorInfo, MonitorInfoSource, MonitorPosition, PhysicalPoint, WindowPhysicalFrame,
    focused_monitor_candidates, parse_hyprland_monitors_json, pixel_dimensions,
};
use fractals::config::{ExportResolutionPolicy, PixelDimensions};
use fractals::export::resolve_export_dimensions;

#[test]
fn hyprland_scaled_fixture_uses_physical_dimensions_not_scale_adjusted_logical_size() {
    let monitors = parse_hyprland_monitors_json(include_str!(
        "fixtures/export/hyprland_scaled_monitors.json"
    ))
    .unwrap();
    let candidates = focused_monitor_candidates(None, Vec::new(), None, monitors.clone());
    let active = candidates.active_monitor().expect("focused monitor exists");

    assert_eq!(active.name.as_deref(), Some("DP-1"));
    assert_eq!(active.scale_factor, 1.75);
    assert_eq!(active.physical_size, pixel_dimensions(5120, 2880).unwrap());
    assert_eq!(
        resolve_export_dimensions(
            ExportResolutionPolicy::ActiveMonitorPhysicalPixels,
            candidates.active_monitor_physical_pixels(),
        )
        .unwrap(),
        pixel_dimensions(5120, 2880).unwrap()
    );
}

#[test]
fn focused_window_center_monitor_provides_default_export_resolution() {
    let left = monitor("left", 1920, 1080, 0, 0, 1.0);
    let right = monitor("right", 3840, 2160, 1920, 0, 1.5);
    let window_frame = WindowPhysicalFrame::new(
        PhysicalPoint::new(2500, 200),
        pixel_dimensions(900, 600).unwrap(),
    );

    let candidates =
        focused_monitor_candidates(None, vec![left, right], Some(window_frame), Vec::new());

    assert_eq!(
        candidates
            .active_monitor()
            .and_then(|monitor| monitor.name.as_deref()),
        Some("right")
    );
    assert_eq!(
        resolve_export_dimensions(
            ExportResolutionPolicy::ActiveMonitorPhysicalPixels,
            candidates.active_monitor_physical_pixels(),
        )
        .unwrap(),
        pixel_dimensions(3840, 2160).unwrap()
    );
}

#[test]
fn explicit_export_dimensions_override_active_monitor_default() {
    let explicit = PixelDimensions::new(1234, 321).unwrap();
    let active_monitor = PixelDimensions::new(5120, 2880).unwrap();

    assert_eq!(
        resolve_export_dimensions(
            ExportResolutionPolicy::Explicit(explicit),
            Some(active_monitor),
        )
        .unwrap(),
        explicit
    );
}

fn monitor(name: &str, width: u32, height: u32, x: i32, y: i32, scale: f64) -> MonitorInfo {
    MonitorInfo::new(
        Some(name.to_owned()),
        pixel_dimensions(width, height).unwrap(),
        MonitorPosition::new(x, y),
        scale,
        MonitorInfoSource::TestFixture,
    )
}
