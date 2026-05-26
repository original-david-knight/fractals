//! Offscreen Mandelbrot and Julia rendering behind one request interface.

use std::borrow::Cow;
use std::fmt;
use std::path::Path;
use std::sync::mpsc;

use bytemuck::{Pod, Zeroable};
use image::RgbaImage;
use sha2::{Digest, Sha256};
use thiserror::Error;
use wgpu::util::DeviceExt;

use crate::config::{AntialiasingMode, ExportSamplingConfig, PixelDimensions, QualityConfig};
use crate::fractal::{
    ComplexPoint, FractalExplorerSnapshot, FractalRenderMode, FractalSnapshot, Viewport,
};
use crate::palette::{PALETTE_STOP_COUNT, PaletteColor, PaletteSeed, PaletteSnapshot};
use crate::quality::QualitySnapshot;

const WORKGROUP_SIZE: u32 = 8;
const TEXTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Current renderer precision policy.
pub const PRECISION_CONTRACT_SUMMARY: &str = "CPU viewport math stays f64. The Vulkan/wgpu path requests SHADER_F64 and uses WGSL f64 \
     coordinates when the adapter supports it; otherwise it falls back to GPU f32 coordinates \
     derived from CPU f64 extents. The f32 fallback is for normal exploration/export ranges, not \
     deep zoom. No double-single emulation layer is implemented in this task.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderPurpose {
    Live,
    Export,
    Smoke,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderSampling {
    pub supersampling: u32,
    pub antialiasing: AntialiasingMode,
}

impl RenderSampling {
    pub const fn none() -> Self {
        Self {
            supersampling: 1,
            antialiasing: AntialiasingMode::None,
        }
    }

    pub const fn from_export_config(config: ExportSamplingConfig) -> Self {
        Self {
            supersampling: config.supersampling,
            antialiasing: config.antialiasing,
        }
    }

    pub fn effective_scale(self) -> Result<u32, RenderError> {
        if self.supersampling == 0 {
            return Err(RenderError::NonPositiveSampling);
        }

        let antialiasing_floor = match self.antialiasing {
            AntialiasingMode::None => 1,
            AntialiasingMode::Box => 2,
        };

        Ok(self.supersampling.max(antialiasing_floor))
    }
}

impl Default for RenderSampling {
    fn default() -> Self {
        Self::none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderQuality {
    pub iterations: u32,
    pub palette_iterations: u32,
    pub sampling: RenderSampling,
}

impl RenderQuality {
    pub fn live(snapshot: QualitySnapshot) -> Result<Self, RenderError> {
        Self::new(snapshot.current_live_iterations, RenderSampling::none())
    }

    pub fn export(config: &QualityConfig) -> Result<Self, RenderError> {
        Self::new(
            config.export_iterations,
            RenderSampling::from_export_config(config.export_sampling),
        )
    }

    pub fn export_with_palette_iterations(
        config: &QualityConfig,
        palette_iterations: u32,
    ) -> Result<Self, RenderError> {
        Self::new_with_palette_iterations(
            config.export_iterations,
            palette_iterations,
            RenderSampling::from_export_config(config.export_sampling),
        )
    }

    pub fn smoke(iterations: u32) -> Result<Self, RenderError> {
        Self::new(iterations, RenderSampling::none())
    }

    pub fn new(iterations: u32, sampling: RenderSampling) -> Result<Self, RenderError> {
        Self::new_with_palette_iterations(iterations, iterations, sampling)
    }

    pub fn new_with_palette_iterations(
        iterations: u32,
        palette_iterations: u32,
        sampling: RenderSampling,
    ) -> Result<Self, RenderError> {
        if iterations == 0 {
            return Err(RenderError::NonPositiveIterations);
        }
        if palette_iterations == 0 {
            return Err(RenderError::NonPositiveIterations);
        }
        sampling.effective_scale()?;

        Ok(Self {
            iterations,
            palette_iterations,
            sampling,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderRequest {
    pub purpose: RenderPurpose,
    pub render_mode: FractalRenderMode,
    pub viewport: Viewport,
    pub julia_parameter: ComplexPoint,
    pub palette: PaletteSnapshot,
    pub target_dimensions: PixelDimensions,
    pub quality: RenderQuality,
}

impl RenderRequest {
    pub fn new(
        purpose: RenderPurpose,
        fractal: FractalSnapshot,
        palette: PaletteSnapshot,
        target_dimensions: PixelDimensions,
        quality: RenderQuality,
    ) -> Result<Self, RenderError> {
        quality.sampling.effective_scale()?;
        if quality.iterations == 0 {
            return Err(RenderError::NonPositiveIterations);
        }
        if quality.palette_iterations == 0 {
            return Err(RenderError::NonPositiveIterations);
        }

        Ok(Self {
            purpose,
            render_mode: fractal.render_mode,
            viewport: fractal.viewport,
            julia_parameter: fractal.julia_parameter,
            palette,
            target_dimensions,
            quality,
        })
    }

    pub fn live(
        snapshot: &FractalExplorerSnapshot,
        quality: QualitySnapshot,
    ) -> Result<Self, RenderError> {
        Self::new(
            RenderPurpose::Live,
            snapshot.fractal,
            snapshot.palette.clone(),
            quality.current_render_resolution,
            RenderQuality::live(quality)?,
        )
    }

    pub fn export(
        snapshot: &FractalExplorerSnapshot,
        target_dimensions: PixelDimensions,
        config: &QualityConfig,
    ) -> Result<Self, RenderError> {
        Self::new(
            RenderPurpose::Export,
            snapshot.fractal,
            snapshot.palette.clone(),
            target_dimensions,
            RenderQuality::export(config)?,
        )
    }

    pub fn export_with_palette_iterations(
        snapshot: &FractalExplorerSnapshot,
        target_dimensions: PixelDimensions,
        config: &QualityConfig,
        palette_iterations: u32,
    ) -> Result<Self, RenderError> {
        Self::new(
            RenderPurpose::Export,
            snapshot.fractal,
            snapshot.palette.clone(),
            target_dimensions,
            RenderQuality::export_with_palette_iterations(config, palette_iterations)?,
        )
    }

    pub fn smoke(
        snapshot: &FractalExplorerSnapshot,
        target_dimensions: PixelDimensions,
        iterations: u32,
    ) -> Result<Self, RenderError> {
        Self::new(
            RenderPurpose::Smoke,
            snapshot.fractal,
            snapshot.palette.clone(),
            target_dimensions,
            RenderQuality::smoke(iterations)?,
        )
    }

    pub fn palette_seed(&self) -> PaletteSeed {
        self.palette.seed
    }

    pub fn coordinate_extents(&self) -> ComplexPlaneExtents {
        ComplexPlaneExtents::from_viewport(self.viewport, self.target_dimensions)
    }

    pub fn sample_dimensions(&self) -> Result<PixelDimensions, RenderError> {
        let scale = self.quality.sampling.effective_scale()?;
        scaled_dimensions(self.target_dimensions, scale)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComplexPlaneExtents {
    pub center: ComplexPoint,
    pub width: f64,
    pub height: f64,
    pub min_re: f64,
    pub max_re: f64,
    pub min_im: f64,
    pub max_im: f64,
}

impl ComplexPlaneExtents {
    pub fn from_viewport(viewport: Viewport, dimensions: PixelDimensions) -> Self {
        let aspect_ratio = f64::from(dimensions.width) / f64::from(dimensions.height);
        let width = viewport.plane_width();
        let height = width / aspect_ratio;
        let center = viewport.center();

        Self {
            center,
            width,
            height,
            min_re: center.re - width / 2.0,
            max_re: center.re + width / 2.0,
            min_im: center.im - height / 2.0,
            max_im: center.im + height / 2.0,
        }
    }

    fn point_at_sample(self, x: u32, y: u32, dimensions: PixelDimensions) -> ComplexPoint {
        let normalized_x = (f64::from(x) + 0.5) / f64::from(dimensions.width);
        let normalized_y = (f64::from(y) + 0.5) / f64::from(dimensions.height);

        ComplexPoint {
            re: self.min_re + normalized_x * self.width,
            im: self.max_im - normalized_y * self.height,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RendererBackend {
    Auto,
    GpuOnly,
    CpuOnly,
}

impl Default for RendererBackend {
    fn default() -> Self {
        Self::Auto
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderBackendUsed {
    Gpu,
    CpuFallback,
    CpuRequested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrecisionStrategy {
    ShaderF64,
    ShaderF32FromCpuF64Viewport,
    SoftwareF64,
}

impl fmt::Display for PrecisionStrategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ShaderF64 => f.write_str("shader-f64"),
            Self::ShaderF32FromCpuF64Viewport => f.write_str("shader-f32-from-cpu-f64-viewport"),
            Self::SoftwareF64 => f.write_str("software-f64"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderInstrumentation {
    pub backend: RenderBackendUsed,
    pub precision: PrecisionStrategy,
    pub adapter_name: Option<String>,
    pub adapter_backend: Option<String>,
    pub fallback_reason: Option<String>,
    pub iterations: u32,
    pub sample_scale: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedImage {
    pub dimensions: PixelDimensions,
    pub palette_seed: PaletteSeed,
    pub pixels: Vec<u8>,
    pub instrumentation: RenderInstrumentation,
}

impl RenderedImage {
    pub fn is_nonblank(&self) -> bool {
        let Some(first) = self.pixels.chunks_exact(4).next() else {
            return false;
        };

        self.pixels
            .chunks_exact(4)
            .any(|pixel| pixel != first && pixel[3] != 0)
    }

    pub fn assert_nonblank(&self) -> Result<(), RenderError> {
        if self.is_nonblank() {
            Ok(())
        } else {
            Err(RenderError::BlankImage)
        }
    }

    pub fn pixel_sha256(&self) -> String {
        let digest = Sha256::digest(&self.pixels);
        hex::encode(digest)
    }

    pub fn write_png(&self, path: impl AsRef<Path>) -> Result<(), RenderError> {
        let image = RgbaImage::from_raw(
            self.dimensions.width,
            self.dimensions.height,
            self.pixels.clone(),
        )
        .ok_or(RenderError::ImageBufferCreation)?;

        image.save(path).map_err(RenderError::Image)
    }
}

#[derive(Debug, Clone)]
pub struct OffscreenRenderer {
    backend: RendererBackend,
}

impl OffscreenRenderer {
    pub const fn new(backend: RendererBackend) -> Self {
        Self { backend }
    }

    pub fn render(&self, request: &RenderRequest) -> Result<RenderedImage, RenderError> {
        match self.backend {
            RendererBackend::CpuOnly => {
                SoftwareFractalRenderer::render(request, RenderBackendUsed::CpuRequested, None)
            }
            RendererBackend::GpuOnly => GpuFractalRenderer::new()?.render(request),
            RendererBackend::Auto => match GpuFractalRenderer::new() {
                Ok(renderer) => renderer.render(request),
                Err(error) if error.is_gpu_initialization_error() => {
                    SoftwareFractalRenderer::render(
                        request,
                        RenderBackendUsed::CpuFallback,
                        Some(error.to_string()),
                    )
                }
                Err(error) => Err(error),
            },
        }
    }
}

impl Default for OffscreenRenderer {
    fn default() -> Self {
        Self::new(RendererBackend::Auto)
    }
}

#[derive(Debug)]
pub struct GpuFractalRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    bind_group_layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
    precision: PrecisionStrategy,
    adapter_name: String,
    adapter_backend: String,
}

impl GpuFractalRenderer {
    pub fn new() -> Result<Self, RenderError> {
        let mut instance_descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        instance_descriptor.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(instance_descriptor);

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
        }))
        .map_err(|_| RenderError::AdapterUnavailable)?;

        let adapter_info = adapter.get_info();
        let supports_f64 = adapter.features().contains(wgpu::Features::SHADER_F64);
        let precision = if supports_f64 {
            PrecisionStrategy::ShaderF64
        } else {
            PrecisionStrategy::ShaderF32FromCpuF64Viewport
        };
        let required_features = if supports_f64 {
            wgpu::Features::SHADER_F64
        } else {
            wgpu::Features::empty()
        };

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("fractals offscreen device"),
            required_features,
            required_limits: wgpu::Limits::default(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(RenderError::RequestDevice)?;

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fractals compute bind group layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: TEXTURE_FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let shader_source = match precision {
            PrecisionStrategy::ShaderF64 => include_str!("../../shaders/fractal_f64.wgsl"),
            PrecisionStrategy::ShaderF32FromCpuF64Viewport => {
                include_str!("../../shaders/fractal_f32.wgsl")
            }
            PrecisionStrategy::SoftwareF64 => {
                unreachable!("GPU renderer never uses software shader")
            }
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fractals compute shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(shader_source)),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fractals compute pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("fractals compute pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });

        Ok(Self {
            device,
            queue,
            bind_group_layout,
            pipeline,
            precision,
            adapter_name: adapter_info.name,
            adapter_backend: format!("{:?}", adapter_info.backend),
        })
    }

    pub fn precision(&self) -> PrecisionStrategy {
        self.precision
    }

    pub fn render(&self, request: &RenderRequest) -> Result<RenderedImage, RenderError> {
        let scale = request.quality.sampling.effective_scale()?;
        let sample_dimensions = request.sample_dimensions()?;
        let sample_pixels = self.render_sample_pixels(request, sample_dimensions)?;
        let pixels = downsample_box(&sample_pixels, request.target_dimensions, scale)?;

        Ok(RenderedImage {
            dimensions: request.target_dimensions,
            palette_seed: request.palette_seed(),
            pixels,
            instrumentation: RenderInstrumentation {
                backend: RenderBackendUsed::Gpu,
                precision: self.precision,
                adapter_name: Some(self.adapter_name.clone()),
                adapter_backend: Some(self.adapter_backend.clone()),
                fallback_reason: None,
                iterations: request.quality.iterations,
                sample_scale: scale,
            },
        })
    }

    fn render_sample_pixels(
        &self,
        request: &RenderRequest,
        sample_dimensions: PixelDimensions,
    ) -> Result<Vec<u8>, RenderError> {
        let extent = wgpu::Extent3d {
            width: sample_dimensions.width,
            height: sample_dimensions.height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("fractals offscreen texture"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TEXTURE_FORMAT,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let params_buffer = match self.precision {
            PrecisionStrategy::ShaderF64 => {
                self.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("fractals f64 params"),
                        contents: bytemuck::bytes_of(&GpuParamsF64::from_request(
                            request,
                            sample_dimensions,
                        )),
                        usage: wgpu::BufferUsages::STORAGE,
                    })
            }
            PrecisionStrategy::ShaderF32FromCpuF64Viewport => {
                self.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("fractals f32 params"),
                        contents: bytemuck::bytes_of(&GpuParamsF32::from_request(
                            request,
                            sample_dimensions,
                        )),
                        usage: wgpu::BufferUsages::STORAGE,
                    })
            }
            PrecisionStrategy::SoftwareF64 => {
                unreachable!("GPU renderer never uses software params")
            }
        };
        let palette = GpuPalette::from_snapshot(&request.palette);
        let palette_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("fractals palette"),
                contents: bytemuck::bytes_of(&palette),
                usage: wgpu::BufferUsages::STORAGE,
            });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fractals compute bind group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: palette_buffer.as_entire_binding(),
                },
            ],
        });

        let unpadded_bytes_per_row =
            sample_dimensions
                .width
                .checked_mul(4)
                .ok_or(RenderError::DimensionOverflow {
                    dimensions: sample_dimensions,
                    scale: 1,
                })?;
        let padded_bytes_per_row =
            align_to(unpadded_bytes_per_row, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let output_buffer_size = u64::from(padded_bytes_per_row)
            .checked_mul(u64::from(sample_dimensions.height))
            .ok_or(RenderError::DimensionOverflow {
                dimensions: sample_dimensions,
                scale: 1,
            })?;
        let output_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fractals readback buffer"),
            size: output_buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("fractals render encoder"),
            });
        {
            let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("fractals compute pass"),
                timestamp_writes: None,
            });
            compute_pass.set_pipeline(&self.pipeline);
            compute_pass.set_bind_group(0, &bind_group, &[]);
            compute_pass.dispatch_workgroups(
                sample_dimensions.width.div_ceil(WORKGROUP_SIZE),
                sample_dimensions.height.div_ceil(WORKGROUP_SIZE),
                1,
            );
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &output_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(sample_dimensions.height),
                },
            },
            extent,
        );
        let submission = self.queue.submit([encoder.finish()]);

        let buffer_slice = output_buffer.slice(..);
        let (sender, receiver) = mpsc::channel();
        buffer_slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: None,
            })
            .map_err(RenderError::Poll)?;
        receiver
            .recv()
            .map_err(|_| RenderError::MapChannelClosed)?
            .map_err(RenderError::BufferMap)?;

        let mapped = buffer_slice.get_mapped_range();
        let mut pixels = vec![
            0;
            usize::try_from(
                u64::from(unpadded_bytes_per_row)
                    .checked_mul(u64::from(sample_dimensions.height))
                    .ok_or(RenderError::DimensionOverflow {
                        dimensions: sample_dimensions,
                        scale: 1,
                    })?
            )
            .map_err(|_| RenderError::DimensionOverflow {
                dimensions: sample_dimensions,
                scale: 1,
            })?
        ];
        let padded_row =
            usize::try_from(padded_bytes_per_row).map_err(|_| RenderError::DimensionOverflow {
                dimensions: sample_dimensions,
                scale: 1,
            })?;
        let unpadded_row = usize::try_from(unpadded_bytes_per_row).map_err(|_| {
            RenderError::DimensionOverflow {
                dimensions: sample_dimensions,
                scale: 1,
            }
        })?;
        for y in 0..usize::try_from(sample_dimensions.height).map_err(|_| {
            RenderError::DimensionOverflow {
                dimensions: sample_dimensions,
                scale: 1,
            }
        })? {
            let src_start = y * padded_row;
            let dst_start = y * unpadded_row;
            pixels[dst_start..dst_start + unpadded_row]
                .copy_from_slice(&mapped[src_start..src_start + unpadded_row]);
        }
        drop(mapped);
        output_buffer.unmap();

        Ok(pixels)
    }
}

#[derive(Debug, Clone, Copy)]
struct SoftwareFractalRenderer;

impl SoftwareFractalRenderer {
    fn render(
        request: &RenderRequest,
        backend: RenderBackendUsed,
        fallback_reason: Option<String>,
    ) -> Result<RenderedImage, RenderError> {
        let scale = request.quality.sampling.effective_scale()?;
        let sample_dimensions = request.sample_dimensions()?;
        let sample_pixels = render_software_sample_pixels(request, sample_dimensions)?;
        let pixels = downsample_box(&sample_pixels, request.target_dimensions, scale)?;

        Ok(RenderedImage {
            dimensions: request.target_dimensions,
            palette_seed: request.palette_seed(),
            pixels,
            instrumentation: RenderInstrumentation {
                backend,
                precision: PrecisionStrategy::SoftwareF64,
                adapter_name: None,
                adapter_backend: None,
                fallback_reason,
                iterations: request.quality.iterations,
                sample_scale: scale,
            },
        })
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GpuParamsF32 {
    min_re: f32,
    max_re: f32,
    min_im: f32,
    max_im: f32,
    julia_re: f32,
    julia_im: f32,
    width: u32,
    height: u32,
    iterations: u32,
    palette_iterations: u32,
    mode: u32,
}

impl GpuParamsF32 {
    fn from_request(request: &RenderRequest, dimensions: PixelDimensions) -> Self {
        let extents = request.coordinate_extents();
        let julia_c = julia_c_for_request(request);

        Self {
            min_re: extents.min_re as f32,
            max_re: extents.max_re as f32,
            min_im: extents.min_im as f32,
            max_im: extents.max_im as f32,
            julia_re: julia_c.re as f32,
            julia_im: julia_c.im as f32,
            width: dimensions.width,
            height: dimensions.height,
            iterations: request.quality.iterations,
            palette_iterations: request.quality.palette_iterations,
            mode: shader_mode(request.render_mode),
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GpuParamsF64 {
    min_re: f64,
    max_re: f64,
    min_im: f64,
    max_im: f64,
    julia_re: f64,
    julia_im: f64,
    width: u32,
    height: u32,
    iterations: u32,
    palette_iterations: u32,
    mode: u32,
    _pad0: u32,
}

impl GpuParamsF64 {
    fn from_request(request: &RenderRequest, dimensions: PixelDimensions) -> Self {
        let extents = request.coordinate_extents();
        let julia_c = julia_c_for_request(request);

        Self {
            min_re: extents.min_re,
            max_re: extents.max_re,
            min_im: extents.min_im,
            max_im: extents.max_im,
            julia_re: julia_c.re,
            julia_im: julia_c.im,
            width: dimensions.width,
            height: dimensions.height,
            iterations: request.quality.iterations,
            palette_iterations: request.quality.palette_iterations,
            mode: shader_mode(request.render_mode),
            _pad0: 0,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GpuColor {
    rgba: [f32; 4],
}

impl GpuColor {
    fn from_palette_color(color: PaletteColor) -> Self {
        Self {
            rgba: [
                f32::from(color.r) / 255.0,
                f32::from(color.g) / 255.0,
                f32::from(color.b) / 255.0,
                1.0,
            ],
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GpuPalette {
    colors: [GpuColor; PALETTE_STOP_COUNT + 1],
}

impl GpuPalette {
    fn from_snapshot(snapshot: &PaletteSnapshot) -> Self {
        let mut colors = [GpuColor::from_palette_color(snapshot.interior); PALETTE_STOP_COUNT + 1];
        for (index, stop) in snapshot.stops.iter().take(PALETTE_STOP_COUNT).enumerate() {
            colors[index + 1] = GpuColor::from_palette_color(stop.color);
        }
        Self { colors }
    }
}

fn render_software_sample_pixels(
    request: &RenderRequest,
    dimensions: PixelDimensions,
) -> Result<Vec<u8>, RenderError> {
    let extents = request.coordinate_extents();
    let byte_len = usize::try_from(
        u64::from(dimensions.width)
            .checked_mul(u64::from(dimensions.height))
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(RenderError::DimensionOverflow {
                dimensions,
                scale: 1,
            })?,
    )
    .map_err(|_| RenderError::DimensionOverflow {
        dimensions,
        scale: 1,
    })?;
    let mut pixels = Vec::with_capacity(byte_len);

    for y in 0..dimensions.height {
        for x in 0..dimensions.width {
            let point = extents.point_at_sample(x, y, dimensions);
            let color = render_point(
                request.render_mode,
                point,
                &request.palette,
                request.quality.iterations,
                request.quality.palette_iterations,
            );
            pixels.extend_from_slice(&[color.r, color.g, color.b, 255]);
        }
    }

    Ok(pixels)
}

fn render_point(
    mode: FractalRenderMode,
    point: ComplexPoint,
    palette: &PaletteSnapshot,
    iterations: u32,
    palette_iterations: u32,
) -> PaletteColor {
    let (mut z, c) = match mode {
        FractalRenderMode::Mandelbrot => (ComplexPoint::ZERO, point),
        FractalRenderMode::Julia { c } => (point, c),
    };

    let mut escaped_at = iterations;
    for index in 0..iterations {
        if z.abs_squared() > 4.0 {
            escaped_at = index;
            break;
        }
        z = z.square_plus(c);
    }

    if escaped_at == iterations {
        palette.interior
    } else {
        let normalized_escape = (f64::from(escaped_at) / f64::from(palette_iterations)) * 4.0;
        sample_palette_snapshot(palette, normalized_escape)
    }
}

fn sample_palette_snapshot(palette: &PaletteSnapshot, normalized_escape: f64) -> PaletteColor {
    if palette.stops.is_empty() {
        return palette.interior;
    }

    let wrapped = normalized_escape.rem_euclid(1.0);
    let scaled = wrapped * palette.stops.len() as f64;
    let left_index = scaled.floor() as usize % palette.stops.len();
    let right_index = (left_index + 1) % palette.stops.len();
    let amount = scaled - scaled.floor();
    let left = palette.stops[left_index].color;
    let right = palette.stops[right_index].color;

    PaletteColor {
        r: lerp_byte(left.r, right.r, amount),
        g: lerp_byte(left.g, right.g, amount),
        b: lerp_byte(left.b, right.b, amount),
    }
}

fn lerp_byte(left: u8, right: u8, amount: f64) -> u8 {
    (f64::from(left) + (f64::from(right) - f64::from(left)) * amount).round() as u8
}

fn downsample_box(
    source: &[u8],
    target_dimensions: PixelDimensions,
    scale: u32,
) -> Result<Vec<u8>, RenderError> {
    if scale == 0 {
        return Err(RenderError::NonPositiveSampling);
    }
    if scale == 1 {
        return Ok(source.to_vec());
    }

    let sample_dimensions = scaled_dimensions(target_dimensions, scale)?;
    let expected_source_len = usize::try_from(
        u64::from(sample_dimensions.width)
            .checked_mul(u64::from(sample_dimensions.height))
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(RenderError::DimensionOverflow {
                dimensions: target_dimensions,
                scale,
            })?,
    )
    .map_err(|_| RenderError::DimensionOverflow {
        dimensions: target_dimensions,
        scale,
    })?;
    if source.len() != expected_source_len {
        return Err(RenderError::UnexpectedPixelBufferLength {
            expected: expected_source_len,
            actual: source.len(),
        });
    }

    let target_len = usize::try_from(
        u64::from(target_dimensions.width)
            .checked_mul(u64::from(target_dimensions.height))
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(RenderError::DimensionOverflow {
                dimensions: target_dimensions,
                scale,
            })?,
    )
    .map_err(|_| RenderError::DimensionOverflow {
        dimensions: target_dimensions,
        scale,
    })?;
    let mut output = vec![0_u8; target_len];
    let samples_per_pixel = scale * scale;

    for y in 0..target_dimensions.height {
        for x in 0..target_dimensions.width {
            let mut sum = [0_u32; 4];
            for sample_y in 0..scale {
                for sample_x in 0..scale {
                    let source_x = x * scale + sample_x;
                    let source_y = y * scale + sample_y;
                    let source_index = usize::try_from(
                        (u64::from(source_y) * u64::from(sample_dimensions.width)
                            + u64::from(source_x))
                            * 4,
                    )
                    .map_err(|_| RenderError::DimensionOverflow {
                        dimensions: target_dimensions,
                        scale,
                    })?;
                    for channel in 0..4 {
                        sum[channel] += u32::from(source[source_index + channel]);
                    }
                }
            }

            let output_index = usize::try_from(
                (u64::from(y) * u64::from(target_dimensions.width) + u64::from(x)) * 4,
            )
            .map_err(|_| RenderError::DimensionOverflow {
                dimensions: target_dimensions,
                scale,
            })?;
            for channel in 0..4 {
                output[output_index + channel] =
                    u8::try_from((sum[channel] + samples_per_pixel / 2) / samples_per_pixel)
                        .unwrap_or(u8::MAX);
            }
        }
    }

    Ok(output)
}

fn scaled_dimensions(
    dimensions: PixelDimensions,
    scale: u32,
) -> Result<PixelDimensions, RenderError> {
    if scale == 0 {
        return Err(RenderError::NonPositiveSampling);
    }

    let width = dimensions
        .width
        .checked_mul(scale)
        .ok_or(RenderError::DimensionOverflow { dimensions, scale })?;
    let height = dimensions
        .height
        .checked_mul(scale)
        .ok_or(RenderError::DimensionOverflow { dimensions, scale })?;

    Ok(PixelDimensions { width, height })
}

fn align_to(value: u32, alignment: u32) -> u32 {
    value.div_ceil(alignment) * alignment
}

fn shader_mode(mode: FractalRenderMode) -> u32 {
    match mode {
        FractalRenderMode::Mandelbrot => 0,
        FractalRenderMode::Julia { .. } => 1,
    }
}

fn julia_c_for_request(request: &RenderRequest) -> ComplexPoint {
    match request.render_mode {
        FractalRenderMode::Mandelbrot => request.julia_parameter,
        FractalRenderMode::Julia { c } => c,
    }
}

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("render iterations must be greater than zero")]
    NonPositiveIterations,

    #[error("render sampling scale must be greater than zero")]
    NonPositiveSampling,

    #[error("render dimensions overflow for {dimensions} at sample scale {scale}")]
    DimensionOverflow {
        dimensions: PixelDimensions,
        scale: u32,
    },

    #[error("no Vulkan wgpu adapter is available for offscreen rendering")]
    AdapterUnavailable,

    #[error("failed to request wgpu device: {0}")]
    RequestDevice(wgpu::RequestDeviceError),

    #[error("failed while polling wgpu device: {0}")]
    Poll(wgpu::PollError),

    #[error("failed to map wgpu readback buffer: {0}")]
    BufferMap(wgpu::BufferAsyncError),

    #[error("wgpu readback map channel closed")]
    MapChannelClosed,

    #[error("expected {expected} image bytes, got {actual}")]
    UnexpectedPixelBufferLength { expected: usize, actual: usize },

    #[error("render produced a blank image")]
    BlankImage,

    #[error("same-input render comparison produced different pixels")]
    NonDeterministic,

    #[error("failed to construct RGBA image buffer")]
    ImageBufferCreation,

    #[error("failed to write image: {0}")]
    Image(image::ImageError),
}

impl RenderError {
    fn is_gpu_initialization_error(&self) -> bool {
        matches!(self, Self::AdapterUnavailable | Self::RequestDevice(_))
    }
}
