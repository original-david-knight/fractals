use fractals::app::monitor::{
    MonitorInfo, MonitorInfoSource, MonitorPosition, PhysicalPoint, WindowPhysicalFrame,
    focused_monitor_candidates, monitor_containing_physical_point, parse_hyprland_monitors_json,
    pixel_dimensions,
};

#[test]
fn monitor_selection_uses_physical_pixels_without_scaling_dimensions() {
    let left = monitor("left", 1920, 1080, 0, 0, 1.0, false);
    let right = monitor("right", 3840, 2160, 1920, 0, 1.5, false);
    let window_frame = WindowPhysicalFrame::new(
        PhysicalPoint::new(2200, 300),
        pixel_dimensions(1000, 700).unwrap(),
    );

    let candidates = focused_monitor_candidates(
        None,
        vec![left.clone(), right.clone()],
        Some(window_frame),
        Vec::new(),
    );

    assert_eq!(
        candidates.active_monitor_physical_pixels(),
        Some(pixel_dimensions(3840, 2160).unwrap())
    );
    assert_eq!(
        candidates
            .window_center_monitor
            .as_ref()
            .and_then(|monitor| monitor.name.as_deref()),
        Some("right")
    );
    assert_eq!(right.physical_size, pixel_dimensions(3840, 2160).unwrap());
    assert_eq!(right.scale_factor, 1.5);
}

#[test]
fn current_monitor_wins_over_window_center_and_hyprland_fallbacks() {
    let current = monitor("current", 2560, 1440, 0, 0, 1.0, false);
    let center = monitor("center", 1920, 1080, 2560, 0, 1.0, false);
    let hyprland = monitor("hypr", 3440, 1440, 0, 0, 1.25, true);
    let window_frame = WindowPhysicalFrame::new(
        PhysicalPoint::new(2600, 100),
        pixel_dimensions(640, 480).unwrap(),
    );

    let candidates = focused_monitor_candidates(
        Some(current.clone()),
        vec![current.clone(), center],
        Some(window_frame),
        vec![hyprland],
    );

    assert_eq!(
        candidates
            .active_monitor()
            .and_then(|monitor| monitor.name.as_deref()),
        Some("current")
    );
}

#[test]
fn hyprland_json_parser_keeps_physical_dimensions_and_focus() {
    let json = r#"
        [
          {"name": "DP-1", "width": 3840, "height": 2160, "x": 0, "y": 0, "scale": 1.5, "focused": true},
          {"name": "HDMI-A-1", "width": 1920, "height": 1080, "x": 3840, "y": 0, "scale": 1.0, "focused": false}
        ]
    "#;

    let monitors = parse_hyprland_monitors_json(json).unwrap();

    assert_eq!(monitors.len(), 2);
    assert_eq!(monitors[0].name.as_deref(), Some("DP-1"));
    assert_eq!(
        monitors[0].physical_size,
        pixel_dimensions(3840, 2160).unwrap()
    );
    assert_eq!(monitors[0].scale_factor, 1.5);
    assert!(monitors[0].focused);
    assert_eq!(
        monitor_containing_physical_point(&monitors, PhysicalPoint::new(4000, 100))
            .and_then(|monitor| monitor.name.as_deref()),
        Some("HDMI-A-1")
    );
}

fn monitor(
    name: &str,
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    scale: f64,
    focused: bool,
) -> MonitorInfo {
    MonitorInfo::new(
        Some(name.to_owned()),
        pixel_dimensions(width, height).unwrap(),
        MonitorPosition::new(x, y),
        scale,
        MonitorInfoSource::TestFixture,
    )
    .with_focused(focused)
}
