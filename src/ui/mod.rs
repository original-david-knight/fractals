//! Minimal overlay presentation and deterministic overlay rendering.

use thiserror::Error;

use crate::app::{AppSnapshot, OverlayKind, StatusSnapshot};
use crate::config::{ExportResolutionPolicy, PixelDimensions};
use crate::quality::AdaptiveActivity;
use crate::renderer::{RenderBackendUsed, RenderInstrumentation};

pub const WCAG_AA_NORMAL_TEXT_CONTRAST: f64 = 4.5;

const PANEL_ALPHA: u8 = 235;
const ERROR_PANEL_ALPHA: u8 = 242;
const PANEL_PADDING: u32 = 20;
const PAGE_MARGIN: u32 = 24;
const HELP_BODY_SCALE: u32 = 2;
const DETAILS_BODY_SCALE: u32 = 2;
const TITLE_SCALE: u32 = 3;
const FONT_WIDTH: usize = 5;
const FONT_HEIGHT: usize = 7;
const GLYPH_SPACING: u32 = 1;

const TEXT_COLOR: Rgba = Rgba::new(248, 250, 252, 255);
const PANEL_COLOR: Rgba = Rgba::new(4, 8, 12, PANEL_ALPHA);
const PANEL_BORDER_COLOR: Rgba = Rgba::new(226, 232, 240, 72);
const ERROR_PANEL_COLOR: Rgba = Rgba::new(30, 6, 10, ERROR_PANEL_ALPHA);
const ERROR_BORDER_COLOR: Rgba = Rgba::new(255, 120, 140, 150);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelpControlEntry {
    pub key: &'static str,
    pub description: &'static str,
}

pub const HELP_CONTROL_ENTRIES: &[HelpControlEntry] = &[
    HelpControlEntry {
        key: "W",
        description: "Pan up",
    },
    HelpControlEntry {
        key: "A",
        description: "Pan left",
    },
    HelpControlEntry {
        key: "S",
        description: "Pan down",
    },
    HelpControlEntry {
        key: "D",
        description: "Pan right",
    },
    HelpControlEntry {
        key: "J",
        description: "Zoom in",
    },
    HelpControlEntry {
        key: "K",
        description: "Zoom out",
    },
    HelpControlEntry {
        key: "Tab",
        description: "Toggle mode",
    },
    HelpControlEntry {
        key: "C",
        description: "Julia from center",
    },
    HelpControlEntry {
        key: "E",
        description: "Julia edit",
    },
    HelpControlEntry {
        key: "Left",
        description: "Julia real -",
    },
    HelpControlEntry {
        key: "Right",
        description: "Julia real +",
    },
    HelpControlEntry {
        key: "Up",
        description: "Julia imag +",
    },
    HelpControlEntry {
        key: "Down",
        description: "Julia imag -",
    },
    HelpControlEntry {
        key: "Shift+Arrow",
        description: "Large step",
    },
    HelpControlEntry {
        key: "R",
        description: "New palette",
    },
    HelpControlEntry {
        key: "P",
        description: "Export PNG",
    },
    HelpControlEntry {
        key: "I",
        description: "Details",
    },
    HelpControlEntry {
        key: "H",
        description: "Help",
    },
    HelpControlEntry {
        key: "?",
        description: "Help",
    },
    HelpControlEntry {
        key: "F",
        description: "Fullscreen",
    },
    HelpControlEntry {
        key: "Esc",
        description: "Close",
    },
    HelpControlEntry {
        key: "Q",
        description: "Quit",
    },
];

pub const DETAILS_REQUIRED_LABELS: &[&str] = &[
    "MODE",
    "CENTER X",
    "CENTER Y",
    "ZOOM SCALE",
    "ITERATIONS",
    "JULIA REAL",
    "JULIA IMAGINARY",
    "PALETTE SEED",
    "RENDER RESOLUTION",
    "EXPORT RESOLUTION",
];

#[derive(Debug, Clone, PartialEq)]
pub struct OverlayRenderRequest {
    pub snapshot: AppSnapshot,
    pub target_dimensions: PixelDimensions,
    pub render_instrumentation: Option<OverlayRenderInstrumentation>,
    pub resolved_export_resolution: Option<PixelDimensions>,
}

impl OverlayRenderRequest {
    pub fn new(snapshot: AppSnapshot, target_dimensions: PixelDimensions) -> Self {
        Self {
            snapshot,
            target_dimensions,
            render_instrumentation: None,
            resolved_export_resolution: None,
        }
    }

    pub fn with_render_instrumentation(
        mut self,
        instrumentation: OverlayRenderInstrumentation,
    ) -> Self {
        self.render_instrumentation = Some(instrumentation);
        self
    }

    pub fn with_resolved_export_resolution(mut self, dimensions: PixelDimensions) -> Self {
        self.resolved_export_resolution = Some(dimensions);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayRenderInstrumentation {
    pub iterations: u32,
    pub backend: String,
    pub precision: String,
    pub sample_scale: u32,
}

impl From<&RenderInstrumentation> for OverlayRenderInstrumentation {
    fn from(value: &RenderInstrumentation) -> Self {
        Self {
            iterations: value.iterations,
            backend: render_backend_label(value.backend).to_owned(),
            precision: value.precision.to_string(),
            sample_scale: value.sample_scale,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailsOverlayModel {
    pub rows: Vec<DetailsRow>,
}

impl DetailsOverlayModel {
    pub fn from_request(request: &OverlayRenderRequest) -> Self {
        let fractal = &request.snapshot.explorer.fractal;
        let quality = &request.snapshot.quality;
        let center = fractal.viewport.center();
        let julia = fractal.julia_parameter;

        let mut rows = vec![
            DetailsRow::new("MODE", fractal.mode.to_string()),
            DetailsRow::new("CENTER X", format!("{:.12}", center.re)),
            DetailsRow::new("CENTER Y", format!("{:.12}", center.im)),
            DetailsRow::new("ZOOM SCALE", format!("{:.6}", fractal.viewport.zoom())),
            DetailsRow::new("ITERATIONS", quality.current_live_iterations.to_string()),
            DetailsRow::new("JULIA REAL", format!("{:.12}", julia.re)),
            DetailsRow::new("JULIA IMAGINARY", format!("{:.12}", julia.im)),
            DetailsRow::new(
                "PALETTE SEED",
                request.snapshot.explorer.palette.seed.to_string(),
            ),
            DetailsRow::new(
                "RENDER RESOLUTION",
                quality.current_render_resolution.to_string(),
            ),
            DetailsRow::new(
                "EXPORT RESOLUTION",
                format_export_resolution(
                    quality.export_resolution_policy,
                    request.resolved_export_resolution,
                ),
            ),
            DetailsRow::new("EXPORT ITERATIONS", quality.export_iterations.to_string()),
            DetailsRow::new(
                "ADAPTIVE STATE",
                adaptive_activity_label(quality.adaptive_activity),
            ),
        ];

        if let Some(instrumentation) = request.render_instrumentation.as_ref() {
            rows.extend([
                DetailsRow::new("RENDER BACKEND", instrumentation.backend.clone()),
                DetailsRow::new("RENDER PRECISION", instrumentation.precision.clone()),
                DetailsRow::new("SAMPLE SCALE", instrumentation.sample_scale.to_string()),
            ]);
        }

        Self { rows }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailsRow {
    pub label: &'static str,
    pub value: String,
}

impl DetailsRow {
    pub fn new(label: &'static str, value: impl Into<String>) -> Self {
        Self {
            label,
            value: value.into(),
        }
    }

    pub fn display_text(&self) -> String {
        format!("{}: {}", self.label, self.value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayDocument {
    pub active_overlay: Option<OverlayKind>,
    pub panels: Vec<OverlayPanelDocument>,
    pub visible_text: Vec<String>,
    pub non_critical_status_present: bool,
    pub non_critical_status_interrupts: bool,
    pub export_success_confirmation_visible: bool,
}

impl OverlayDocument {
    pub fn contains_text_case_insensitive(&self, needle: &str) -> bool {
        let needle = needle.to_ascii_uppercase();
        self.visible_text
            .iter()
            .any(|text| text.to_ascii_uppercase().contains(&needle))
    }

    pub fn labels(&self) -> Vec<String> {
        self.panels
            .iter()
            .flat_map(|panel| panel.labels.iter().cloned())
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayPanelDocument {
    pub kind: OverlayPanelKind,
    pub title: String,
    pub lines: Vec<String>,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OverlayPanelKind {
    Help,
    Details,
    Error,
}

pub fn build_overlay_document(request: &OverlayRenderRequest) -> OverlayDocument {
    let mut panels = Vec::new();
    let mut visible_text = Vec::new();
    let status = &request.snapshot.status;

    if let Some(error_panel) = error_panel_document(status) {
        visible_text.push(error_panel.title.clone());
        visible_text.extend(error_panel.lines.iter().cloned());
        panels.push(error_panel);
    }

    let active_overlay = active_visible_overlay(request.snapshot.interaction.overlays);
    match active_overlay {
        Some(OverlayKind::Help) => {
            let lines = HELP_CONTROL_ENTRIES
                .iter()
                .map(|entry| format!("{:<12} {}", entry.key, entry.description))
                .collect::<Vec<_>>();
            let labels = HELP_CONTROL_ENTRIES
                .iter()
                .map(|entry| entry.key.to_owned())
                .collect::<Vec<_>>();
            let panel = OverlayPanelDocument {
                kind: OverlayPanelKind::Help,
                title: "Help".to_owned(),
                lines,
                labels,
            };
            visible_text.push(panel.title.clone());
            visible_text.extend(panel.lines.iter().cloned());
            panels.push(panel);
        }
        Some(OverlayKind::Details) => {
            let model = DetailsOverlayModel::from_request(request);
            let panel = OverlayPanelDocument {
                kind: OverlayPanelKind::Details,
                title: "Details".to_owned(),
                lines: model.rows.iter().map(DetailsRow::display_text).collect(),
                labels: model.rows.iter().map(|row| row.label.to_owned()).collect(),
            };
            visible_text.push(panel.title.clone());
            visible_text.extend(panel.lines.iter().cloned());
            panels.push(panel);
        }
        None => {}
    }

    let non_critical_status_present = status.message.is_some();
    let non_critical_status_interrupts = status
        .message
        .as_ref()
        .is_some_and(|message| message.interrupts_exploration());

    OverlayDocument {
        active_overlay,
        panels,
        visible_text,
        non_critical_status_present,
        non_critical_status_interrupts,
        export_success_confirmation_visible: false,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayLayer {
    pub dimensions: PixelDimensions,
    pub pixels: Vec<u8>,
    pub document: OverlayDocument,
    pub readability_samples: Vec<OverlayReadabilitySample>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverlayCapture {
    pub dimensions: PixelDimensions,
    pub pixels: Vec<u8>,
    pub document: OverlayDocument,
    pub readability_samples: Vec<OverlayReadabilitySample>,
    pub contrast_report: ContrastReport,
}

pub fn render_overlay_layer(request: &OverlayRenderRequest) -> OverlayLayer {
    let document = build_overlay_document(request);
    let mut canvas = Canvas::transparent(request.target_dimensions);
    draw_document(&mut canvas, &document);

    OverlayLayer {
        dimensions: request.target_dimensions,
        pixels: canvas.pixels,
        document,
        readability_samples: canvas.samples,
    }
}

pub fn render_overlay_capture(
    base_pixels: &[u8],
    request: &OverlayRenderRequest,
) -> Result<OverlayCapture, OverlayError> {
    let expected_len = rgba_len(request.target_dimensions);
    if base_pixels.len() != expected_len {
        return Err(OverlayError::InvalidBasePixelLength {
            expected: expected_len,
            actual: base_pixels.len(),
        });
    }

    let layer = render_overlay_layer(request);
    let pixels = composite_overlay_pixels(base_pixels, &layer.pixels, request.target_dimensions)?;
    let contrast_report = ContrastReport::evaluate(
        &pixels,
        request.target_dimensions,
        &layer.readability_samples,
    )?;

    Ok(OverlayCapture {
        dimensions: request.target_dimensions,
        pixels,
        document: layer.document,
        readability_samples: layer.readability_samples,
        contrast_report,
    })
}

pub fn composite_overlay_pixels(
    base_pixels: &[u8],
    overlay_pixels: &[u8],
    dimensions: PixelDimensions,
) -> Result<Vec<u8>, OverlayError> {
    let expected_len = rgba_len(dimensions);
    if base_pixels.len() != expected_len {
        return Err(OverlayError::InvalidBasePixelLength {
            expected: expected_len,
            actual: base_pixels.len(),
        });
    }
    if overlay_pixels.len() != expected_len {
        return Err(OverlayError::InvalidOverlayPixelLength {
            expected: expected_len,
            actual: overlay_pixels.len(),
        });
    }

    let mut pixels = Vec::with_capacity(expected_len);
    for (base, overlay) in base_pixels
        .chunks_exact(4)
        .zip(overlay_pixels.chunks_exact(4))
    {
        let source_alpha = f64::from(overlay[3]) / 255.0;
        let inverse_alpha = 1.0 - source_alpha;
        pixels.push(blend_channel(
            overlay[0],
            base[0],
            source_alpha,
            inverse_alpha,
        ));
        pixels.push(blend_channel(
            overlay[1],
            base[1],
            source_alpha,
            inverse_alpha,
        ));
        pixels.push(blend_channel(
            overlay[2],
            base[2],
            source_alpha,
            inverse_alpha,
        ));
        pixels.push(255);
    }

    Ok(pixels)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastReport {
    pub sample_count: usize,
    pub minimum_contrast: f64,
    pub failures: Vec<ContrastFailure>,
}

impl ContrastReport {
    pub fn evaluate(
        pixels: &[u8],
        dimensions: PixelDimensions,
        samples: &[OverlayReadabilitySample],
    ) -> Result<Self, OverlayError> {
        let expected_len = rgba_len(dimensions);
        if pixels.len() != expected_len {
            return Err(OverlayError::InvalidBasePixelLength {
                expected: expected_len,
                actual: pixels.len(),
            });
        }

        let mut minimum_contrast = f64::INFINITY;
        let mut failures = Vec::new();
        for sample in samples {
            let foreground = read_rgba(pixels, dimensions, sample.foreground)?;
            let background = read_rgba(pixels, dimensions, sample.background)?;
            let contrast = contrast_ratio(foreground, background);
            minimum_contrast = minimum_contrast.min(contrast);
            if contrast < WCAG_AA_NORMAL_TEXT_CONTRAST {
                failures.push(ContrastFailure {
                    label: sample.label.clone(),
                    foreground: sample.foreground,
                    background: sample.background,
                    contrast,
                });
            }
        }

        if samples.is_empty() {
            minimum_contrast = 0.0;
        }

        Ok(Self {
            sample_count: samples.len(),
            minimum_contrast,
            failures,
        })
    }

    pub fn passes_wcag_aa(&self) -> bool {
        self.failures.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastFailure {
    pub label: String,
    pub foreground: PixelPoint,
    pub background: PixelPoint,
    pub contrast: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayReadabilitySample {
    pub label: String,
    pub foreground: PixelPoint,
    pub background: PixelPoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PixelPoint {
    pub x: u32,
    pub y: u32,
}

impl PixelPoint {
    pub const fn new(x: u32, y: u32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Error)]
pub enum OverlayError {
    #[error("base image length mismatch: expected {expected} RGBA bytes, got {actual}")]
    InvalidBasePixelLength { expected: usize, actual: usize },

    #[error("overlay image length mismatch: expected {expected} RGBA bytes, got {actual}")]
    InvalidOverlayPixelLength { expected: usize, actual: usize },

    #[error("sample point {point:?} is outside overlay dimensions {dimensions}")]
    SampleOutOfBounds {
        point: PixelPoint,
        dimensions: PixelDimensions,
    },
}

fn error_panel_document(status: &StatusSnapshot) -> Option<OverlayPanelDocument> {
    let mut lines = Vec::new();
    let mut labels = Vec::new();

    if let Some(error) = status.initialization_error.as_ref() {
        labels.push("INITIALIZATION ERROR".to_owned());
        lines.extend(wrap_line(
            &format!("Initialization Error: {}", error.message),
            62,
        ));
    }

    if let Some(error) = status.export_error.as_ref() {
        labels.push("EXPORT ERROR".to_owned());
        lines.extend(wrap_line(&format!("Export Error: {}", error.message), 62));
    }

    if lines.is_empty() {
        None
    } else {
        Some(OverlayPanelDocument {
            kind: OverlayPanelKind::Error,
            title: "Errors".to_owned(),
            lines,
            labels,
        })
    }
}

fn active_visible_overlay(overlays: crate::app::OverlayState) -> Option<OverlayKind> {
    if let Some(active) = overlays.active()
        && overlays.is_visible(active)
    {
        return Some(active);
    }

    if overlays.help_visible() {
        Some(OverlayKind::Help)
    } else if overlays.details_visible() {
        Some(OverlayKind::Details)
    } else {
        None
    }
}

fn draw_document(canvas: &mut Canvas, document: &OverlayDocument) {
    let mut y = PAGE_MARGIN;

    for panel in &document.panels {
        match panel.kind {
            OverlayPanelKind::Error => {
                let height = draw_error_panel(canvas, panel, y);
                y = y.saturating_add(height).saturating_add(14);
            }
            OverlayPanelKind::Help => {
                draw_help_panel(canvas, panel, y);
            }
            OverlayPanelKind::Details => {
                draw_details_panel(canvas, panel, y);
            }
        }
    }
}

fn draw_error_panel(canvas: &mut Canvas, panel: &OverlayPanelDocument, y: u32) -> u32 {
    let width = canvas
        .dimensions
        .width
        .saturating_sub(PAGE_MARGIN * 2)
        .min(720);
    let title_height = text_pixel_height(TITLE_SCALE);
    let line_height = line_height(DETAILS_BODY_SCALE);
    let height = PANEL_PADDING * 2
        + title_height
        + 10
        + line_height * u32::try_from(panel.lines.len()).unwrap_or(u32::MAX);
    let rect = Rect::new(PAGE_MARGIN, y, width, height);
    canvas.draw_panel(rect, ERROR_PANEL_COLOR, ERROR_BORDER_COLOR);

    let text_x = rect.x + PANEL_PADDING;
    let mut text_y = rect.y + PANEL_PADDING;
    canvas.draw_text(&panel.title, text_x, text_y, TITLE_SCALE, TEXT_COLOR, None);
    text_y += title_height + 10;
    for line in &panel.lines {
        canvas.draw_text(
            line,
            text_x,
            text_y,
            DETAILS_BODY_SCALE,
            TEXT_COLOR,
            Some(line),
        );
        text_y += line_height;
    }

    height
}

fn draw_help_panel(canvas: &mut Canvas, panel: &OverlayPanelDocument, y: u32) {
    let width = canvas.dimensions.width.saturating_sub(PAGE_MARGIN * 2);
    let entries_per_column = HELP_CONTROL_ENTRIES.len().div_ceil(2);
    let title_height = text_pixel_height(TITLE_SCALE);
    let body_line_height = line_height(HELP_BODY_SCALE);
    let body_height = body_line_height * u32::try_from(entries_per_column).unwrap_or(u32::MAX);
    let height = PANEL_PADDING * 2 + title_height + 16 + body_height;
    let rect = Rect::new(PAGE_MARGIN, y, width, height);
    canvas.draw_panel(rect, PANEL_COLOR, PANEL_BORDER_COLOR);

    let content_x = rect.x + PANEL_PADDING;
    let content_y = rect.y + PANEL_PADDING;
    canvas.draw_text(
        &panel.title,
        content_x,
        content_y,
        TITLE_SCALE,
        TEXT_COLOR,
        None,
    );

    let body_y = content_y + title_height + 16;
    let gutter = 28;
    let column_width = width
        .saturating_sub(PANEL_PADDING * 2)
        .saturating_sub(gutter)
        / 2;
    for (index, line) in panel.lines.iter().enumerate() {
        let column = index / entries_per_column;
        let row = index % entries_per_column;
        let x = content_x + u32::try_from(column).unwrap_or(0) * (column_width + gutter);
        let y = body_y + u32::try_from(row).unwrap_or(0) * body_line_height;
        canvas.draw_text(line, x, y, HELP_BODY_SCALE, TEXT_COLOR, Some(line));
    }
}

fn draw_details_panel(canvas: &mut Canvas, panel: &OverlayPanelDocument, y: u32) {
    let width = canvas
        .dimensions
        .width
        .saturating_sub(PAGE_MARGIN * 2)
        .min(650);
    let dense = details_panel_height(panel.lines.len(), TITLE_SCALE, DETAILS_BODY_SCALE, 14)
        .saturating_add(y)
        > canvas.dimensions.height;
    let title_scale = if dense { 2 } else { TITLE_SCALE };
    let body_scale = if dense { 1 } else { DETAILS_BODY_SCALE };
    let panel_padding = if dense { 14 } else { PANEL_PADDING };
    let title_gap = if dense { 8 } else { 14 };
    let title_height = text_pixel_height(title_scale);
    let body_line_height = line_height(body_scale);
    let height = panel_padding * 2
        + title_height
        + title_gap
        + body_line_height * u32::try_from(panel.lines.len()).unwrap_or(u32::MAX);
    let rect = Rect::new(PAGE_MARGIN, y, width, height);
    canvas.draw_panel(rect, PANEL_COLOR, PANEL_BORDER_COLOR);

    let text_x = rect.x + panel_padding;
    let mut text_y = rect.y + panel_padding;
    canvas.draw_text(&panel.title, text_x, text_y, title_scale, TEXT_COLOR, None);
    text_y += title_height + title_gap;
    for line in &panel.lines {
        canvas.draw_text(line, text_x, text_y, body_scale, TEXT_COLOR, Some(line));
        text_y += body_line_height;
    }
}

fn details_panel_height(
    line_count: usize,
    title_scale: u32,
    body_scale: u32,
    title_gap: u32,
) -> u32 {
    PANEL_PADDING * 2
        + text_pixel_height(title_scale)
        + title_gap
        + line_height(body_scale) * u32::try_from(line_count).unwrap_or(u32::MAX)
}

fn text_pixel_height(scale: u32) -> u32 {
    u32::try_from(FONT_HEIGHT).expect("font height fits u32") * scale
}

fn line_height(scale: u32) -> u32 {
    text_pixel_height(scale) + 4 * scale
}

fn format_export_resolution(
    policy: ExportResolutionPolicy,
    resolved_export_resolution: Option<PixelDimensions>,
) -> String {
    match policy {
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels => match resolved_export_resolution {
            Some(dimensions) => format!("{dimensions} active monitor"),
            None => "active monitor physical pixels".to_owned(),
        },
        ExportResolutionPolicy::Explicit(dimensions) => dimensions.to_string(),
    }
}

fn adaptive_activity_label(activity: AdaptiveActivity) -> &'static str {
    match activity {
        AdaptiveActivity::Moving => "moving",
        AdaptiveActivity::IdlePendingRefinement => "idle pending refinement",
        AdaptiveActivity::IdleRefined => "idle refined",
    }
}

fn render_backend_label(backend: RenderBackendUsed) -> &'static str {
    match backend {
        RenderBackendUsed::Gpu => "gpu",
        RenderBackendUsed::CpuFallback => "cpu fallback",
        RenderBackendUsed::CpuRequested => "cpu requested",
    }
}

fn wrap_line(line: &str, max_chars: usize) -> Vec<String> {
    if line.chars().count() <= max_chars {
        return vec![line.to_owned()];
    }

    let mut lines = Vec::new();
    let mut current = String::new();
    for word in line.split_whitespace() {
        let separator = if current.is_empty() { 0 } else { 1 };
        if current.chars().count() + separator + word.chars().count() > max_chars
            && !current.is_empty()
        {
            lines.push(current);
            current = String::new();
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }

    if !current.is_empty() {
        lines.push(current);
    }

    lines
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl Rect {
    const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rgba {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

impl Rgba {
    const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

#[derive(Debug, Clone)]
struct Canvas {
    dimensions: PixelDimensions,
    pixels: Vec<u8>,
    samples: Vec<OverlayReadabilitySample>,
}

impl Canvas {
    fn transparent(dimensions: PixelDimensions) -> Self {
        Self {
            dimensions,
            pixels: vec![0; rgba_len(dimensions)],
            samples: Vec::new(),
        }
    }

    fn draw_panel(&mut self, rect: Rect, fill: Rgba, border: Rgba) {
        self.fill_rect(rect, fill);
        self.fill_rect(Rect::new(rect.x, rect.y, rect.width, 1), border);
        self.fill_rect(
            Rect::new(
                rect.x,
                rect.y.saturating_add(rect.height.saturating_sub(1)),
                rect.width,
                1,
            ),
            border,
        );
        self.fill_rect(Rect::new(rect.x, rect.y, 1, rect.height), border);
        self.fill_rect(
            Rect::new(
                rect.x.saturating_add(rect.width.saturating_sub(1)),
                rect.y,
                1,
                rect.height,
            ),
            border,
        );
    }

    fn draw_text(
        &mut self,
        text: &str,
        x: u32,
        y: u32,
        scale: u32,
        color: Rgba,
        sample_label: Option<&str>,
    ) {
        let mut cursor_x = x;
        let mut first_foreground = None;
        let normalized = text.to_ascii_uppercase();

        for character in normalized.chars() {
            let pattern = glyph_pattern(character);
            for (row, pattern_row) in pattern.iter().enumerate() {
                for (column, bit) in pattern_row.as_bytes().iter().enumerate() {
                    if *bit != b'1' {
                        continue;
                    }
                    let pixel_x =
                        cursor_x + u32::try_from(column).expect("font column fits u32") * scale;
                    let pixel_y = y + u32::try_from(row).expect("font row fits u32") * scale;
                    if first_foreground.is_none()
                        && pixel_x < self.dimensions.width
                        && pixel_y < self.dimensions.height
                    {
                        first_foreground = Some(PixelPoint::new(pixel_x, pixel_y));
                    }
                    self.fill_rect(Rect::new(pixel_x, pixel_y, scale, scale), color);
                }
            }

            cursor_x +=
                (u32::try_from(FONT_WIDTH).expect("font width fits u32") + GLYPH_SPACING) * scale;
        }

        if let (Some(label), Some(foreground)) = (sample_label, first_foreground) {
            let background = PixelPoint::new(
                x.saturating_sub(3 * scale)
                    .min(self.dimensions.width.saturating_sub(1)),
                (y + text_pixel_height(scale) / 2).min(self.dimensions.height.saturating_sub(1)),
            );
            self.samples.push(OverlayReadabilitySample {
                label: label.to_owned(),
                foreground,
                background,
            });
        }
    }

    fn fill_rect(&mut self, rect: Rect, color: Rgba) {
        let max_x = rect.x.saturating_add(rect.width).min(self.dimensions.width);
        let max_y = rect
            .y
            .saturating_add(rect.height)
            .min(self.dimensions.height);
        for y in rect.y.min(self.dimensions.height)..max_y {
            for x in rect.x.min(self.dimensions.width)..max_x {
                self.blend_pixel(PixelPoint::new(x, y), color);
            }
        }
    }

    fn blend_pixel(&mut self, point: PixelPoint, source: Rgba) {
        let index = pixel_index(self.dimensions, point).expect("fill_rect keeps points in bounds");
        let destination = Rgba::new(
            self.pixels[index],
            self.pixels[index + 1],
            self.pixels[index + 2],
            self.pixels[index + 3],
        );
        let blended = blend_rgba(source, destination);
        self.pixels[index] = blended.r;
        self.pixels[index + 1] = blended.g;
        self.pixels[index + 2] = blended.b;
        self.pixels[index + 3] = blended.a;
    }
}

fn read_rgba(
    pixels: &[u8],
    dimensions: PixelDimensions,
    point: PixelPoint,
) -> Result<Rgba, OverlayError> {
    let index = pixel_index(dimensions, point)
        .ok_or(OverlayError::SampleOutOfBounds { point, dimensions })?;
    Ok(Rgba::new(
        pixels[index],
        pixels[index + 1],
        pixels[index + 2],
        pixels[index + 3],
    ))
}

fn pixel_index(dimensions: PixelDimensions, point: PixelPoint) -> Option<usize> {
    if point.x >= dimensions.width || point.y >= dimensions.height {
        return None;
    }

    let index = u64::from(point.y)
        .checked_mul(u64::from(dimensions.width))?
        .checked_add(u64::from(point.x))?
        .checked_mul(4)?;
    usize::try_from(index).ok()
}

fn rgba_len(dimensions: PixelDimensions) -> usize {
    usize::try_from(u64::from(dimensions.width) * u64::from(dimensions.height) * 4)
        .expect("overlay dimensions fit addressable memory")
}

fn blend_rgba(source: Rgba, destination: Rgba) -> Rgba {
    let source_alpha = f64::from(source.a) / 255.0;
    let destination_alpha = f64::from(destination.a) / 255.0;
    let output_alpha = source_alpha + destination_alpha * (1.0 - source_alpha);

    if output_alpha <= f64::EPSILON {
        return Rgba::new(0, 0, 0, 0);
    }

    let r = blend_straight_alpha_channel(source.r, destination.r, source_alpha, destination_alpha);
    let g = blend_straight_alpha_channel(source.g, destination.g, source_alpha, destination_alpha);
    let b = blend_straight_alpha_channel(source.b, destination.b, source_alpha, destination_alpha);

    Rgba::new(r, g, b, (output_alpha * 255.0).round() as u8)
}

fn blend_straight_alpha_channel(
    source: u8,
    destination: u8,
    source_alpha: f64,
    destination_alpha: f64,
) -> u8 {
    let output_alpha = source_alpha + destination_alpha * (1.0 - source_alpha);
    let value = (f64::from(source) * source_alpha
        + f64::from(destination) * destination_alpha * (1.0 - source_alpha))
        / output_alpha;
    value.round().clamp(0.0, 255.0) as u8
}

fn blend_channel(source: u8, destination: u8, source_alpha: f64, inverse_alpha: f64) -> u8 {
    (f64::from(source) * source_alpha + f64::from(destination) * inverse_alpha)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn contrast_ratio(foreground: Rgba, background: Rgba) -> f64 {
    let foreground_luminance = relative_luminance(foreground);
    let background_luminance = relative_luminance(background);
    let lighter = foreground_luminance.max(background_luminance);
    let darker = foreground_luminance.min(background_luminance);
    (lighter + 0.05) / (darker + 0.05)
}

fn relative_luminance(color: Rgba) -> f64 {
    let r = linearized_srgb(color.r);
    let g = linearized_srgb(color.g);
    let b = linearized_srgb(color.b);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn linearized_srgb(channel: u8) -> f64 {
    let value = f64::from(channel) / 255.0;
    if value <= 0.03928 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn glyph_pattern(character: char) -> [&'static str; FONT_HEIGHT] {
    match character {
        'A' => [
            "01110", "10001", "10001", "11111", "10001", "10001", "10001",
        ],
        'B' => [
            "11110", "10001", "10001", "11110", "10001", "10001", "11110",
        ],
        'C' => [
            "01111", "10000", "10000", "10000", "10000", "10000", "01111",
        ],
        'D' => [
            "11110", "10001", "10001", "10001", "10001", "10001", "11110",
        ],
        'E' => [
            "11111", "10000", "10000", "11110", "10000", "10000", "11111",
        ],
        'F' => [
            "11111", "10000", "10000", "11110", "10000", "10000", "10000",
        ],
        'G' => [
            "01111", "10000", "10000", "10111", "10001", "10001", "01110",
        ],
        'H' => [
            "10001", "10001", "10001", "11111", "10001", "10001", "10001",
        ],
        'I' => [
            "11111", "00100", "00100", "00100", "00100", "00100", "11111",
        ],
        'J' => [
            "00111", "00010", "00010", "00010", "00010", "10010", "01100",
        ],
        'K' => [
            "10001", "10010", "10100", "11000", "10100", "10010", "10001",
        ],
        'L' => [
            "10000", "10000", "10000", "10000", "10000", "10000", "11111",
        ],
        'M' => [
            "10001", "11011", "10101", "10101", "10001", "10001", "10001",
        ],
        'N' => [
            "10001", "11001", "10101", "10011", "10001", "10001", "10001",
        ],
        'O' => [
            "01110", "10001", "10001", "10001", "10001", "10001", "01110",
        ],
        'P' => [
            "11110", "10001", "10001", "11110", "10000", "10000", "10000",
        ],
        'Q' => [
            "01110", "10001", "10001", "10001", "10101", "10010", "01101",
        ],
        'R' => [
            "11110", "10001", "10001", "11110", "10100", "10010", "10001",
        ],
        'S' => [
            "01111", "10000", "10000", "01110", "00001", "00001", "11110",
        ],
        'T' => [
            "11111", "00100", "00100", "00100", "00100", "00100", "00100",
        ],
        'U' => [
            "10001", "10001", "10001", "10001", "10001", "10001", "01110",
        ],
        'V' => [
            "10001", "10001", "10001", "10001", "10001", "01010", "00100",
        ],
        'W' => [
            "10001", "10001", "10001", "10101", "10101", "10101", "01010",
        ],
        'X' => [
            "10001", "10001", "01010", "00100", "01010", "10001", "10001",
        ],
        'Y' => [
            "10001", "10001", "01010", "00100", "00100", "00100", "00100",
        ],
        'Z' => [
            "11111", "00001", "00010", "00100", "01000", "10000", "11111",
        ],
        '0' => [
            "01110", "10001", "10011", "10101", "11001", "10001", "01110",
        ],
        '1' => [
            "00100", "01100", "00100", "00100", "00100", "00100", "01110",
        ],
        '2' => [
            "01110", "10001", "00001", "00010", "00100", "01000", "11111",
        ],
        '3' => [
            "11110", "00001", "00001", "01110", "00001", "00001", "11110",
        ],
        '4' => [
            "00010", "00110", "01010", "10010", "11111", "00010", "00010",
        ],
        '5' => [
            "11111", "10000", "10000", "11110", "00001", "00001", "11110",
        ],
        '6' => [
            "01110", "10000", "10000", "11110", "10001", "10001", "01110",
        ],
        '7' => [
            "11111", "00001", "00010", "00100", "01000", "01000", "01000",
        ],
        '8' => [
            "01110", "10001", "10001", "01110", "10001", "10001", "01110",
        ],
        '9' => [
            "01110", "10001", "10001", "01111", "00001", "00001", "01110",
        ],
        ':' => [
            "00000", "00100", "00100", "00000", "00100", "00100", "00000",
        ],
        '.' => [
            "00000", "00000", "00000", "00000", "00000", "01100", "01100",
        ],
        ',' => [
            "00000", "00000", "00000", "00000", "00100", "00100", "01000",
        ],
        '-' => [
            "00000", "00000", "00000", "11111", "00000", "00000", "00000",
        ],
        '+' => [
            "00000", "00100", "00100", "11111", "00100", "00100", "00000",
        ],
        '/' => [
            "00001", "00010", "00010", "00100", "01000", "01000", "10000",
        ],
        '?' => [
            "01110", "10001", "00001", "00010", "00100", "00000", "00100",
        ],
        '(' => [
            "00010", "00100", "01000", "01000", "01000", "00100", "00010",
        ],
        ')' => [
            "01000", "00100", "00010", "00010", "00010", "00100", "01000",
        ],
        '_' => [
            "00000", "00000", "00000", "00000", "00000", "00000", "11111",
        ],
        ' ' => [
            "00000", "00000", "00000", "00000", "00000", "00000", "00000",
        ],
        _ => [
            "01110", "10001", "00001", "00010", "00100", "00000", "00100",
        ],
    }
}
