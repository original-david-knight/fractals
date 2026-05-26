//! App-facing PNG export controller.

use std::path::PathBuf;

use crate::app::runtime::ExportRuntimeContext;
use crate::app::state::ExportRequest;
use crate::app::status::AppStatus;
use crate::config::{PixelDimensions, QualityConfig};
use crate::export::{
    ExportError, ExportPathPolicy, ensure_export_parent_directory, pixel_sha256,
    resolve_export_dimensions,
};
use crate::fractal::{ComplexPoint, FractalRenderMode, Viewport};
use crate::palette::PaletteSeed;
use crate::renderer::{OffscreenRenderer, RenderInstrumentation, RenderRequest, RendererBackend};

#[derive(Debug, Clone)]
pub struct ExportController {
    options: ExportControllerOptions,
    renderer: OffscreenRenderer,
}

impl ExportController {
    pub fn new(options: ExportControllerOptions) -> Self {
        let renderer = OffscreenRenderer::new(options.renderer_backend);
        Self { options, renderer }
    }

    pub fn with_default_options() -> Self {
        Self::new(ExportControllerOptions::default())
    }

    pub fn options(&self) -> &ExportControllerOptions {
        &self.options
    }

    pub fn resolve_dimensions(
        &self,
        request: &ExportRequest,
        active_monitor_physical_pixels: Option<PixelDimensions>,
    ) -> Result<PixelDimensions, ExportError> {
        resolve_export_dimensions(
            request.quality.export_resolution_policy,
            active_monitor_physical_pixels,
        )
    }

    pub fn render_request(
        &self,
        request: &ExportRequest,
        active_monitor_physical_pixels: Option<PixelDimensions>,
    ) -> Result<RenderRequest, ExportError> {
        let dimensions = self.resolve_dimensions(request, active_monitor_physical_pixels)?;
        let mut quality = self.options.quality.clone();
        quality.export_iterations = request.quality.export_iterations;

        RenderRequest::export_with_palette_iterations(
            &request.explorer,
            dimensions,
            &quality,
            request.quality.active_live_iterations(),
        )
        .map_err(ExportError::RenderRequest)
    }

    pub fn export(
        &self,
        request: &ExportRequest,
        active_monitor_physical_pixels: Option<PixelDimensions>,
    ) -> Result<ExportOutcome, ExportError> {
        let render_request = self.render_request(request, active_monitor_physical_pixels)?;
        let path = self.options.path_policy.resolve_path()?;
        ensure_export_parent_directory(&path)?;

        let rendered = self
            .renderer
            .render(&render_request)
            .map_err(ExportError::Render)?;
        rendered
            .write_png(&path)
            .map_err(|source| ExportError::WriteRenderImage {
                path: path.clone(),
                source,
            })?;

        Ok(ExportOutcome {
            path,
            dimensions: rendered.dimensions,
            palette_seed: rendered.palette_seed,
            pixel_sha256: pixel_sha256(&rendered.pixels),
            capture: ExportCapture::from_render_request(&render_request),
            instrumentation: rendered.instrumentation,
        })
    }

    pub fn export_for_runtime_context(
        &self,
        request: &ExportRequest,
        context: &ExportRuntimeContext,
    ) -> Result<ExportOutcome, ExportError> {
        self.export(request, context.active_monitor_physical_pixels())
    }

    pub fn export_and_record_status(
        &self,
        request: &ExportRequest,
        active_monitor_physical_pixels: Option<PixelDimensions>,
        status: &mut AppStatus,
    ) -> Result<ExportOutcome, ExportError> {
        match self.export(request, active_monitor_physical_pixels) {
            Ok(outcome) => {
                status.record_export_success();
                Ok(outcome)
            }
            Err(error) => {
                status.report_export_failure(error.status_message());
                Err(error)
            }
        }
    }

    pub fn export_for_runtime_context_and_record_status(
        &self,
        request: &ExportRequest,
        context: &ExportRuntimeContext,
        status: &mut AppStatus,
    ) -> Result<ExportOutcome, ExportError> {
        self.export_and_record_status(request, context.active_monitor_physical_pixels(), status)
    }
}

impl Default for ExportController {
    fn default() -> Self {
        Self::with_default_options()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportControllerOptions {
    pub path_policy: ExportPathPolicy,
    pub quality: QualityConfig,
    pub renderer_backend: RendererBackend,
}

impl ExportControllerOptions {
    pub fn new(quality: QualityConfig) -> Self {
        Self {
            quality,
            ..Self::default()
        }
    }

    pub fn with_path_policy(mut self, path_policy: ExportPathPolicy) -> Self {
        self.path_policy = path_policy;
        self
    }

    pub fn with_quality(mut self, quality: QualityConfig) -> Self {
        self.quality = quality;
        self
    }

    pub fn with_renderer_backend(mut self, renderer_backend: RendererBackend) -> Self {
        self.renderer_backend = renderer_backend;
        self
    }
}

impl Default for ExportControllerOptions {
    fn default() -> Self {
        Self {
            path_policy: ExportPathPolicy::TimestampedPictures,
            quality: QualityConfig::default(),
            renderer_backend: RendererBackend::Auto,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportOutcome {
    pub path: PathBuf,
    pub dimensions: PixelDimensions,
    pub palette_seed: PaletteSeed,
    pub pixel_sha256: String,
    pub capture: ExportCapture,
    pub instrumentation: RenderInstrumentation,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExportCapture {
    pub render_mode: FractalRenderMode,
    pub viewport: Viewport,
    pub julia_parameter: ComplexPoint,
    pub palette_seed: PaletteSeed,
    pub dimensions: PixelDimensions,
    pub iterations: u32,
    pub sample_scale: u32,
}

impl ExportCapture {
    fn from_render_request(request: &RenderRequest) -> Self {
        let sample_scale = request
            .quality
            .sampling
            .effective_scale()
            .expect("render requests validate sampling scale");

        Self {
            render_mode: request.render_mode,
            viewport: request.viewport,
            julia_parameter: request.julia_parameter,
            palette_seed: request.palette_seed(),
            dimensions: request.target_dimensions,
            iterations: request.quality.iterations,
            sample_scale,
        }
    }
}
