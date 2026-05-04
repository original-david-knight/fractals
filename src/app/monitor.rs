//! Focused-window monitor resolution helpers for export defaults.

use std::fmt;
use std::process::Command;

use serde_json::Value;
use thiserror::Error;

use crate::config::PixelDimensions;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MonitorPosition {
    pub x: i32,
    pub y: i32,
}

impl MonitorPosition {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    pub name: Option<String>,
    pub physical_size: PixelDimensions,
    pub position: MonitorPosition,
    pub scale_factor: f64,
    pub source: MonitorInfoSource,
    pub focused: bool,
}

impl MonitorInfo {
    pub fn new(
        name: Option<String>,
        physical_size: PixelDimensions,
        position: MonitorPosition,
        scale_factor: f64,
        source: MonitorInfoSource,
    ) -> Self {
        Self {
            name,
            physical_size,
            position,
            scale_factor,
            source,
            focused: false,
        }
    }

    pub fn with_focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn right_edge(&self) -> i64 {
        i64::from(self.position.x) + i64::from(self.physical_size.width)
    }

    pub fn bottom_edge(&self) -> i64 {
        i64::from(self.position.y) + i64::from(self.physical_size.height)
    }

    pub fn contains_physical_point(&self, point: PhysicalPoint) -> bool {
        let x = i64::from(point.x);
        let y = i64::from(point.y);

        x >= i64::from(self.position.x)
            && x < self.right_edge()
            && y >= i64::from(self.position.y)
            && y < self.bottom_edge()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MonitorInfoSource {
    Winit,
    Hyprland,
    TestFixture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PhysicalPoint {
    pub x: i32,
    pub y: i32,
}

impl PhysicalPoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowPhysicalFrame {
    pub origin: PhysicalPoint,
    pub size: PixelDimensions,
}

impl WindowPhysicalFrame {
    pub const fn new(origin: PhysicalPoint, size: PixelDimensions) -> Self {
        Self { origin, size }
    }

    pub fn center(self) -> PhysicalPoint {
        PhysicalPoint {
            x: saturating_i64_to_i32(i64::from(self.origin.x) + i64::from(self.size.width) / 2),
            y: saturating_i64_to_i32(i64::from(self.origin.y) + i64::from(self.size.height) / 2),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FocusedMonitorCandidates {
    pub current_monitor: Option<MonitorInfo>,
    pub window_center_monitor: Option<MonitorInfo>,
    pub focused_hyprland_monitor: Option<MonitorInfo>,
    pub available_monitors: Vec<MonitorInfo>,
    pub hyprland_monitors: Vec<MonitorInfo>,
}

impl FocusedMonitorCandidates {
    pub fn active_monitor(&self) -> Option<&MonitorInfo> {
        self.current_monitor
            .as_ref()
            .or(self.window_center_monitor.as_ref())
            .or(self.focused_hyprland_monitor.as_ref())
            .or_else(|| self.available_monitors.first())
            .or_else(|| self.hyprland_monitors.first())
    }

    pub fn active_monitor_physical_pixels(&self) -> Option<PixelDimensions> {
        self.active_monitor().map(|monitor| monitor.physical_size)
    }
}

pub fn focused_monitor_candidates(
    current_monitor: Option<MonitorInfo>,
    available_monitors: Vec<MonitorInfo>,
    window_frame: Option<WindowPhysicalFrame>,
    hyprland_monitors: Vec<MonitorInfo>,
) -> FocusedMonitorCandidates {
    let window_center_monitor = window_frame
        .and_then(|frame| monitor_containing_physical_point(&available_monitors, frame.center()))
        .cloned();
    let focused_hyprland_monitor = hyprland_monitors
        .iter()
        .find(|monitor| monitor.focused)
        .cloned();

    FocusedMonitorCandidates {
        current_monitor,
        window_center_monitor,
        focused_hyprland_monitor,
        available_monitors,
        hyprland_monitors,
    }
}

pub fn monitor_containing_physical_point(
    monitors: &[MonitorInfo],
    point: PhysicalPoint,
) -> Option<&MonitorInfo> {
    monitors
        .iter()
        .find(|monitor| monitor.contains_physical_point(point))
}

pub fn parse_hyprland_monitors_json(input: &str) -> Result<Vec<MonitorInfo>, MonitorError> {
    let value: Value = serde_json::from_str(input).map_err(MonitorError::HyprlandJson)?;
    let monitors = value.as_array().ok_or(MonitorError::HyprlandShape(
        "top-level value must be an array",
    ))?;

    monitors
        .iter()
        .map(parse_hyprland_monitor)
        .collect::<Result<Vec<_>, _>>()
}

pub fn query_hyprland_monitors() -> Result<Vec<MonitorInfo>, MonitorError> {
    let output = Command::new("hyprctl")
        .args(["-j", "monitors"])
        .output()
        .map_err(MonitorError::HyprlandCommand)?;

    if !output.status.success() {
        return Err(MonitorError::HyprlandCommandStatus {
            status: output.status.to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }

    let stdout = String::from_utf8(output.stdout).map_err(MonitorError::HyprlandUtf8)?;
    parse_hyprland_monitors_json(&stdout)
}

pub fn pixel_dimensions(width: u32, height: u32) -> Result<PixelDimensions, MonitorError> {
    PixelDimensions::new(width, height)
        .map_err(|_| MonitorError::NonPositiveDimensions { width, height })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn winit_monitor_info(handle: &winit::monitor::MonitorHandle) -> Option<MonitorInfo> {
    let size = handle.size();
    let position = handle.position();
    let physical_size = pixel_dimensions(size.width, size.height).ok()?;

    Some(MonitorInfo::new(
        handle.name(),
        physical_size,
        MonitorPosition::new(position.x, position.y),
        handle.scale_factor(),
        MonitorInfoSource::Winit,
    ))
}

fn parse_hyprland_monitor(value: &Value) -> Result<MonitorInfo, MonitorError> {
    let width = required_u32(value, "width")?;
    let height = required_u32(value, "height")?;
    let x = required_i32(value, "x")?;
    let y = required_i32(value, "y")?;
    let scale_factor = value.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
    let name = value
        .get("name")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let focused = value
        .get("focused")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    Ok(MonitorInfo::new(
        name,
        pixel_dimensions(width, height)?,
        MonitorPosition::new(x, y),
        scale_factor,
        MonitorInfoSource::Hyprland,
    )
    .with_focused(focused))
}

fn required_u32(value: &Value, field: &'static str) -> Result<u32, MonitorError> {
    let raw = value
        .get(field)
        .and_then(Value::as_u64)
        .ok_or(MonitorError::HyprlandField(field))?;
    u32::try_from(raw).map_err(|_| MonitorError::HyprlandField(field))
}

fn required_i32(value: &Value, field: &'static str) -> Result<i32, MonitorError> {
    let raw = value
        .get(field)
        .and_then(Value::as_i64)
        .ok_or(MonitorError::HyprlandField(field))?;
    i32::try_from(raw).map_err(|_| MonitorError::HyprlandField(field))
}

fn saturating_i64_to_i32(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

impl fmt::Display for MonitorInfoSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Winit => f.write_str("winit"),
            Self::Hyprland => f.write_str("hyprland"),
            Self::TestFixture => f.write_str("test-fixture"),
        }
    }
}

#[derive(Debug, Error)]
pub enum MonitorError {
    #[error("monitor physical dimensions must be positive, got {width}x{height}")]
    NonPositiveDimensions { width: u32, height: u32 },

    #[error("failed to run hyprctl -j monitors: {0}")]
    HyprlandCommand(#[source] std::io::Error),

    #[error("hyprctl -j monitors failed with status {status}: {stderr}")]
    HyprlandCommandStatus { status: String, stderr: String },

    #[error("hyprctl output was not UTF-8: {0}")]
    HyprlandUtf8(#[source] std::string::FromUtf8Error),

    #[error("failed to parse hyprctl monitor JSON: {0}")]
    HyprlandJson(#[source] serde_json::Error),

    #[error("unexpected hyprctl monitor JSON shape: {0}")]
    HyprlandShape(&'static str),

    #[error("missing or invalid hyprctl monitor field `{0}`")]
    HyprlandField(&'static str),
}
