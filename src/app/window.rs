//! Native winit window, wgpu surface, and keyboard event-loop integration.

use std::sync::Arc;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use thiserror::Error;
use wgpu::util::DeviceExt;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::config::{PixelDimensions, RuntimeConfig};
use crate::palette::{PALETTE_STOP_COUNT, PaletteColor, PaletteSnapshot};
use crate::renderer::{RenderError, RenderRequest};

use super::input::{KeyboardInput, KeyboardKey, KeyboardModifiers};
use super::monitor::{
    FocusedMonitorCandidates, PhysicalPoint, WindowPhysicalFrame, focused_monitor_candidates,
    pixel_dimensions, query_hyprland_monitors, winit_monitor_info,
};
use super::runtime::{
    ExportControllerRuntimeHooks, RuntimeCommandHooks, dispatch_runtime_commands_with_status,
};
use super::state::{AppState, DEFAULT_INITIAL_RENDER_HEIGHT, DEFAULT_INITIAL_RENDER_WIDTH};

const WINDOW_TITLE: &str = "Fractals";
const LIVE_PALETTE_COLOR_COUNT: usize = PALETTE_STOP_COUNT + 1;
const LIVE_SHADER: &str = r#"
struct Params {
    min_re: f32,
    max_re: f32,
    min_im: f32,
    max_im: f32,
    julia_re: f32,
    julia_im: f32,
    width: f32,
    height: f32,
    iterations: u32,
    mode: u32,
    _pad0: u32,
    _pad1: u32,
};

struct Palette {
    colors: array<vec4<f32>, 9>,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> palette: Palette;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    return vec4<f32>(positions[vertex_index], 0.0, 1.0);
}

fn palette_escape(iteration: u32) -> vec4<f32> {
    let stop_count = 8u;
    let normalized = f32(iteration) / max(f32(params.iterations), 1.0);
    let scaled = fract(normalized * 4.0) * f32(stop_count);
    let left = u32(floor(scaled)) % stop_count;
    let right = (left + 1u) % stop_count;
    let amount = fract(scaled);
    return mix(palette.colors[left + 1u], palette.colors[right + 1u], amount);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let normalized_x = clamp((position.x + 0.5) / params.width, 0.0, 1.0);
    let normalized_y = clamp((position.y + 0.5) / params.height, 0.0, 1.0);
    let point = vec2<f32>(
        mix(params.min_re, params.max_re, normalized_x),
        mix(params.max_im, params.min_im, normalized_y),
    );

    var z: vec2<f32>;
    var c: vec2<f32>;
    if params.mode == 0u {
        z = vec2<f32>(0.0, 0.0);
        c = point;
    } else {
        z = point;
        c = vec2<f32>(params.julia_re, params.julia_im);
    }

    var iteration = 0u;
    loop {
        if iteration >= params.iterations || dot(z, z) > 4.0 {
            break;
        }
        z = vec2<f32>(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + c;
        iteration = iteration + 1u;
    }

    if iteration >= params.iterations {
        return palette.colors[0];
    }

    return palette_escape(iteration);
}
"#;

#[derive(Debug)]
pub struct DesktopWindow {
    window: Arc<Window>,
    renderer: LiveSurfaceRenderer,
}

impl DesktopWindow {
    fn new(event_loop: &ActiveEventLoop) -> Result<Self, WindowInitError> {
        let attributes = Window::default_attributes()
            .with_title(WINDOW_TITLE)
            .with_inner_size(LogicalSize::new(
                f64::from(DEFAULT_INITIAL_RENDER_WIDTH),
                f64::from(DEFAULT_INITIAL_RENDER_HEIGHT),
            ));
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(WindowInitError::CreateWindow)?,
        );
        let renderer = LiveSurfaceRenderer::new(window.clone())?;

        Ok(Self { window, renderer })
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn window(&self) -> &Window {
        &self.window
    }

    pub fn render_resolution(&self) -> PixelDimensions {
        self.renderer.render_resolution()
    }

    pub fn resize(
        &mut self,
        size: PhysicalSize<u32>,
    ) -> Result<Option<PixelDimensions>, WindowRenderError> {
        self.renderer.resize(size)
    }

    pub fn render(&mut self, state: &AppState) -> Result<(), WindowRenderError> {
        self.renderer.render(state)
    }

    pub fn request_redraw(&self) {
        self.window.request_redraw();
    }

    pub fn set_fullscreen(&self, active: bool) {
        if active {
            self.window
                .set_fullscreen(Some(Fullscreen::Borderless(self.window.current_monitor())));
        } else {
            self.window.set_fullscreen(None);
        }
    }

    pub fn monitor_candidates(&self) -> FocusedMonitorCandidates {
        monitor_candidates_for_window(&self.window)
    }
}

#[derive(Debug)]
struct LiveSurfaceRenderer {
    _instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    adapter_info: wgpu::AdapterInfo,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    params_buffer: wgpu::Buffer,
    palette_buffer: wgpu::Buffer,
    render_resolution: PixelDimensions,
}

impl LiveSurfaceRenderer {
    fn new(window: Arc<Window>) -> Result<Self, WindowInitError> {
        let size = window.inner_size();
        let render_resolution = pixel_dimensions_from_physical_size(size).map_err(|_| {
            WindowInitError::InvalidInitialSurfaceSize {
                width: size.width,
                height: size.height,
            }
        })?;
        let mut instance_descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        instance_descriptor.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(instance_descriptor);
        let surface = instance
            .create_surface(window.clone())
            .map_err(WindowInitError::CreateSurface)?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: Some(&surface),
        }))
        .map_err(|_| WindowInitError::AdapterUnavailable {
            backend: "Vulkan",
            surface_size: render_resolution,
        })?;
        let adapter_info = adapter.get_info();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("fractals live surface device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(WindowInitError::RequestDevice)?;
        let capabilities = surface.get_capabilities(&adapter);
        let surface_format = choose_surface_format(&capabilities).ok_or_else(|| {
            WindowInitError::SurfaceCapabilities {
                adapter_name: adapter_info.name.clone(),
                adapter_backend: format!("{:?}", adapter_info.backend),
            }
        })?;
        let present_mode = choose_present_mode(&capabilities);
        let alpha_mode = capabilities
            .alpha_modes
            .iter()
            .copied()
            .find(|mode| *mode == wgpu::CompositeAlphaMode::Opaque)
            .unwrap_or(wgpu::CompositeAlphaMode::Auto);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: render_resolution.width,
            height: render_resolution.height,
            present_mode,
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: Vec::new(),
        };
        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fractals live preview shader"),
            source: wgpu::ShaderSource::Wgsl(LIVE_SHADER.into()),
        });
        let params_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fractals live params"),
            contents: bytemuck::bytes_of(&LiveParams::default()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let palette_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fractals live palette"),
            contents: bytemuck::bytes_of(&LivePalette::default()),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fractals live bind group layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fractals live bind group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: palette_buffer.as_entire_binding(),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fractals live pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fractals live render pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            multiview_mask: None,
            cache: None,
        });

        Ok(Self {
            _instance: instance,
            surface,
            adapter_info,
            device,
            queue,
            config,
            pipeline,
            bind_group,
            params_buffer,
            palette_buffer,
            render_resolution,
        })
    }

    fn render_resolution(&self) -> PixelDimensions {
        self.render_resolution
    }

    fn resize(
        &mut self,
        size: PhysicalSize<u32>,
    ) -> Result<Option<PixelDimensions>, WindowRenderError> {
        if size.width == 0 || size.height == 0 {
            return Ok(None);
        }

        let dimensions = pixel_dimensions_from_physical_size(size).map_err(|_| {
            WindowRenderError::InvalidSurfaceSize {
                width: size.width,
                height: size.height,
            }
        })?;
        self.config.width = dimensions.width;
        self.config.height = dimensions.height;
        self.surface.configure(&self.device, &self.config);
        self.render_resolution = dimensions;

        Ok(Some(dimensions))
    }

    fn render(&mut self, state: &AppState) -> Result<(), WindowRenderError> {
        let snapshot = state.snapshot();
        let request = RenderRequest::live(&snapshot.explorer, snapshot.quality)
            .map_err(WindowRenderError::RenderRequest)?;
        let params = LiveParams::from_render_request(&request);
        let palette = LivePalette::from_snapshot(&request.palette);

        self.queue
            .write_buffer(&self.params_buffer, 0, bytemuck::bytes_of(&params));
        self.queue
            .write_buffer(&self.palette_buffer, 0, bytemuck::bytes_of(&palette));

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(WindowRenderError::SurfaceTextureValidation {
                    adapter_name: self.adapter_info.name.clone(),
                    adapter_backend: format!("{:?}", self.adapter_info.backend),
                });
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("fractals live render encoder"),
            });

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fractals live render pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            render_pass.set_pipeline(&self.pipeline);
            render_pass.set_bind_group(0, &self.bind_group, &[]);
            render_pass.draw(0..3, 0..1);
        }

        self.queue.submit([encoder.finish()]);
        frame.present();

        Ok(())
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct LiveParams {
    min_re: f32,
    max_re: f32,
    min_im: f32,
    max_im: f32,
    julia_re: f32,
    julia_im: f32,
    width: f32,
    height: f32,
    iterations: u32,
    mode: u32,
    _pad0: u32,
    _pad1: u32,
}

impl LiveParams {
    fn from_render_request(request: &RenderRequest) -> Self {
        let extents = request.coordinate_extents();
        let mode = match request.render_mode {
            crate::fractal::FractalRenderMode::Mandelbrot => 0,
            crate::fractal::FractalRenderMode::Julia { .. } => 1,
        };

        Self {
            min_re: extents.min_re as f32,
            max_re: extents.max_re as f32,
            min_im: extents.min_im as f32,
            max_im: extents.max_im as f32,
            julia_re: request.julia_parameter.re as f32,
            julia_im: request.julia_parameter.im as f32,
            width: request.target_dimensions.width as f32,
            height: request.target_dimensions.height as f32,
            iterations: request.quality.iterations,
            mode,
            _pad0: 0,
            _pad1: 0,
        }
    }
}

impl Default for LiveParams {
    fn default() -> Self {
        Self {
            min_re: -2.5,
            max_re: 1.0,
            min_im: -1.0,
            max_im: 1.0,
            julia_re: -0.8,
            julia_im: 0.156,
            width: DEFAULT_INITIAL_RENDER_WIDTH as f32,
            height: DEFAULT_INITIAL_RENDER_HEIGHT as f32,
            iterations: 64,
            mode: 0,
            _pad0: 0,
            _pad1: 0,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct LivePalette {
    colors: [[f32; 4]; LIVE_PALETTE_COLOR_COUNT],
}

impl LivePalette {
    fn from_snapshot(snapshot: &PaletteSnapshot) -> Self {
        let mut colors = [[0.0; 4]; LIVE_PALETTE_COLOR_COUNT];
        colors[0] = color_to_rgba(snapshot.interior);

        for (index, stop) in snapshot.stops.iter().take(PALETTE_STOP_COUNT).enumerate() {
            colors[index + 1] = color_to_rgba(stop.color);
        }

        Self { colors }
    }
}

impl Default for LivePalette {
    fn default() -> Self {
        let mut colors = [[0.0; 4]; LIVE_PALETTE_COLOR_COUNT];
        colors[0] = color_to_rgba(PaletteColor::BLACK);
        for color in colors.iter_mut().skip(1) {
            *color = [0.0, 0.3, 0.9, 1.0];
        }
        Self { colors }
    }
}

fn color_to_rgba(color: PaletteColor) -> [f32; 4] {
    [
        f32::from(color.r) / 255.0,
        f32::from(color.g) / 255.0,
        f32::from(color.b) / 255.0,
        1.0,
    ]
}

pub fn run_desktop_app(config: RuntimeConfig) -> Result<(), WindowRuntimeError> {
    let hooks = ExportControllerRuntimeHooks::for_runtime_config(&config);
    run_desktop_app_with_hooks(config, hooks)
}

pub fn run_desktop_app_with_hooks<H>(
    config: RuntimeConfig,
    hooks: H,
) -> Result<(), WindowRuntimeError>
where
    H: RuntimeCommandHooks,
{
    let event_loop = EventLoop::new().map_err(WindowRuntimeError::EventLoop)?;
    let mut app = FractalsApplication::new(config, hooks);
    event_loop
        .run_app(&mut app)
        .map_err(WindowRuntimeError::EventLoop)?;

    if let Some(error) = app.fatal_error {
        Err(error)
    } else {
        Ok(())
    }
}

#[derive(Debug)]
struct FractalsApplication<H>
where
    H: RuntimeCommandHooks,
{
    config: RuntimeConfig,
    hooks: H,
    state: Option<AppState>,
    window: Option<DesktopWindow>,
    modifiers: KeyboardModifiers,
    last_input_at: Option<Instant>,
    fatal_error: Option<WindowRuntimeError>,
}

impl<H> FractalsApplication<H>
where
    H: RuntimeCommandHooks,
{
    fn new(config: RuntimeConfig, hooks: H) -> Self {
        Self {
            config,
            hooks,
            state: None,
            window: None,
            modifiers: KeyboardModifiers::NONE,
            last_input_at: None,
            fatal_error: None,
        }
    }

    fn create_window(&mut self, event_loop: &ActiveEventLoop) -> Result<(), WindowInitError> {
        if self.window.is_some() {
            return Ok(());
        }

        let window = DesktopWindow::new(event_loop)?;
        let render_resolution = window.render_resolution();
        let state = AppState::new(self.config.clone(), render_resolution);

        window.request_redraw();
        self.state = Some(state);
        self.window = Some(window);

        Ok(())
    }

    fn handle_keyboard_event(&mut self, event_loop: &ActiveEventLoop, event: KeyEvent) {
        if event.state != ElementState::Pressed || event.repeat {
            return;
        }

        let Some(input) = keyboard_input_from_winit_event(&event, self.modifiers) else {
            return;
        };
        let Some(state) = self.state.as_mut() else {
            return;
        };

        let Some(outcome) = state.apply_keyboard_input(input) else {
            return;
        };
        self.last_input_at = Some(Instant::now());

        if let Some(window) = self.window.as_ref() {
            let monitor_candidates = window.monitor_candidates();
            let effects = dispatch_runtime_commands_with_status(
                &outcome.commands,
                state,
                &monitor_candidates,
                &mut self.hooks,
            );

            if let Some(active) = effects.fullscreen_request {
                window.set_fullscreen(active);
            }
            if effects.quit_requested {
                event_loop.exit();
            }
            window.request_redraw();
        }
    }
}

impl<H> ApplicationHandler for FractalsApplication<H>
where
    H: RuntimeCommandHooks,
{
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Err(error) = self.create_window(event_loop) {
            let render_resolution =
                pixel_dimensions(DEFAULT_INITIAL_RENDER_WIDTH, DEFAULT_INITIAL_RENDER_HEIGHT)
                    .expect("default render dimensions are positive");
            let mut state = AppState::new(self.config.clone(), render_resolution);
            state
                .status_mut()
                .report_initialization_failure(error.to_string());
            eprintln!("fractals window initialization failed: {error}");
            self.state = Some(state);
            self.fatal_error = Some(WindowRuntimeError::Initialization(error));
            event_loop.exit();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self.window.as_mut() else {
            return;
        };
        if window.id() != window_id {
            return;
        }

        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => event_loop.exit(),
            WindowEvent::Resized(size) => match window.resize(size) {
                Ok(Some(dimensions)) => {
                    if let Some(state) = self.state.as_mut() {
                        state.quality_mut().set_render_resolution(dimensions);
                    }
                    window.request_redraw();
                }
                Ok(None) => {}
                Err(error) => {
                    eprintln!("fractals surface resize failed: {error}");
                }
            },
            WindowEvent::ScaleFactorChanged { .. } => {
                let size = window.window().inner_size();
                if let Ok(Some(dimensions)) = window.resize(size)
                    && let Some(state) = self.state.as_mut()
                {
                    state.quality_mut().set_render_resolution(dimensions);
                }
                window.request_redraw();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = winit_modifiers_to_keyboard(modifiers.state());
            }
            WindowEvent::KeyboardInput { event, .. } => {
                self.handle_keyboard_event(event_loop, event);
            }
            WindowEvent::RedrawRequested => {
                if let Some(state) = self.state.as_mut()
                    && let Err(error) = window.render(state)
                {
                    eprintln!("fractals render failed: {error}");
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let (Some(state), Some(input_at)) = (self.state.as_mut(), self.last_input_at) {
            state
                .quality_mut()
                .update_after_inactivity(input_at.elapsed());
        }

        if let Some(window) = self.window.as_ref() {
            window.request_redraw();
        }
    }
}

pub fn keyboard_input_from_winit_event(
    event: &KeyEvent,
    modifiers: KeyboardModifiers,
) -> Option<KeyboardInput> {
    keyboard_key_from_winit_parts(
        &event.logical_key,
        &event.physical_key,
        event.text.as_deref(),
    )
    .map(|key| KeyboardInput::with_modifiers(key, modifiers))
}

pub fn keyboard_key_from_winit_parts(
    logical_key: &Key,
    physical_key: &PhysicalKey,
    text: Option<&str>,
) -> Option<KeyboardKey> {
    if let Some(key) = keyboard_key_from_named_or_character(logical_key) {
        return Some(key);
    }

    if let Some(text) = text {
        let mut chars = text.chars();
        if let Some(character) = chars.next()
            && chars.next().is_none()
            && !character.is_control()
        {
            return Some(KeyboardKey::Character(character));
        }
    }

    keyboard_key_from_physical_key(physical_key)
}

pub fn winit_modifiers_to_keyboard(modifiers: ModifiersState) -> KeyboardModifiers {
    KeyboardModifiers {
        shift: modifiers.shift_key(),
    }
}

pub fn monitor_candidates_for_window(window: &Window) -> FocusedMonitorCandidates {
    let current_monitor = window
        .current_monitor()
        .as_ref()
        .and_then(winit_monitor_info);
    let available_monitors = window
        .available_monitors()
        .filter_map(|monitor| winit_monitor_info(&monitor))
        .collect::<Vec<_>>();
    let window_frame = window_physical_frame(window);
    let hyprland_monitors = query_hyprland_monitors().unwrap_or_default();

    focused_monitor_candidates(
        current_monitor,
        available_monitors,
        window_frame,
        hyprland_monitors,
    )
}

pub fn pixel_dimensions_from_physical_size(
    size: PhysicalSize<u32>,
) -> Result<PixelDimensions, WindowRenderError> {
    pixel_dimensions(size.width, size.height).map_err(|_| WindowRenderError::InvalidSurfaceSize {
        width: size.width,
        height: size.height,
    })
}

fn keyboard_key_from_named_or_character(key: &Key) -> Option<KeyboardKey> {
    match key {
        Key::Named(NamedKey::Tab) => Some(KeyboardKey::Tab),
        Key::Named(NamedKey::Escape) => Some(KeyboardKey::Escape),
        Key::Named(NamedKey::ArrowLeft) => Some(KeyboardKey::ArrowLeft),
        Key::Named(NamedKey::ArrowRight) => Some(KeyboardKey::ArrowRight),
        Key::Named(NamedKey::ArrowDown) => Some(KeyboardKey::ArrowDown),
        Key::Named(NamedKey::ArrowUp) => Some(KeyboardKey::ArrowUp),
        Key::Character(character) => {
            let mut chars = character.chars();
            let character = chars.next()?;
            if chars.next().is_none() {
                Some(KeyboardKey::Character(character))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn keyboard_key_from_physical_key(key: &PhysicalKey) -> Option<KeyboardKey> {
    match key {
        PhysicalKey::Code(KeyCode::Tab) => Some(KeyboardKey::Tab),
        PhysicalKey::Code(KeyCode::Escape) => Some(KeyboardKey::Escape),
        PhysicalKey::Code(KeyCode::ArrowLeft) => Some(KeyboardKey::ArrowLeft),
        PhysicalKey::Code(KeyCode::ArrowRight) => Some(KeyboardKey::ArrowRight),
        PhysicalKey::Code(KeyCode::ArrowDown) => Some(KeyboardKey::ArrowDown),
        PhysicalKey::Code(KeyCode::ArrowUp) => Some(KeyboardKey::ArrowUp),
        PhysicalKey::Code(KeyCode::KeyW) => Some(KeyboardKey::Character('w')),
        PhysicalKey::Code(KeyCode::KeyA) => Some(KeyboardKey::Character('a')),
        PhysicalKey::Code(KeyCode::KeyS) => Some(KeyboardKey::Character('s')),
        PhysicalKey::Code(KeyCode::KeyD) => Some(KeyboardKey::Character('d')),
        PhysicalKey::Code(KeyCode::KeyJ) => Some(KeyboardKey::Character('j')),
        PhysicalKey::Code(KeyCode::KeyK) => Some(KeyboardKey::Character('k')),
        PhysicalKey::Code(KeyCode::KeyC) => Some(KeyboardKey::Character('c')),
        PhysicalKey::Code(KeyCode::KeyE) => Some(KeyboardKey::Character('e')),
        PhysicalKey::Code(KeyCode::KeyR) => Some(KeyboardKey::Character('r')),
        PhysicalKey::Code(KeyCode::KeyP) => Some(KeyboardKey::Character('p')),
        PhysicalKey::Code(KeyCode::KeyI) => Some(KeyboardKey::Character('i')),
        PhysicalKey::Code(KeyCode::KeyH) => Some(KeyboardKey::Character('h')),
        PhysicalKey::Code(KeyCode::KeyF) => Some(KeyboardKey::Character('f')),
        PhysicalKey::Code(KeyCode::KeyQ) => Some(KeyboardKey::Character('q')),
        _ => None,
    }
}

fn window_physical_frame(window: &Window) -> Option<WindowPhysicalFrame> {
    let origin = window.outer_position().ok()?;
    let size = pixel_dimensions_from_physical_size(window.inner_size()).ok()?;

    Some(WindowPhysicalFrame::new(
        PhysicalPoint::new(origin.x, origin.y),
        size,
    ))
}

fn choose_surface_format(capabilities: &wgpu::SurfaceCapabilities) -> Option<wgpu::TextureFormat> {
    capabilities
        .formats
        .iter()
        .copied()
        .find(|format| format.is_srgb())
        .or_else(|| capabilities.formats.first().copied())
}

fn choose_present_mode(capabilities: &wgpu::SurfaceCapabilities) -> wgpu::PresentMode {
    if capabilities
        .present_modes
        .contains(&wgpu::PresentMode::AutoVsync)
    {
        wgpu::PresentMode::AutoVsync
    } else if capabilities
        .present_modes
        .contains(&wgpu::PresentMode::Fifo)
    {
        wgpu::PresentMode::Fifo
    } else {
        capabilities
            .present_modes
            .first()
            .copied()
            .unwrap_or(wgpu::PresentMode::AutoVsync)
    }
}

#[derive(Debug, Error)]
pub enum WindowRuntimeError {
    #[error(transparent)]
    Initialization(#[from] WindowInitError),

    #[error("winit event loop failed: {0}")]
    EventLoop(#[source] winit::error::EventLoopError),
}

#[derive(Debug, Error)]
pub enum WindowInitError {
    #[error("failed to create normal desktop window: {0}")]
    CreateWindow(#[source] winit::error::OsError),

    #[error("failed to create wgpu surface for the window: {0}")]
    CreateSurface(#[source] wgpu::CreateSurfaceError),

    #[error("no {backend} GPU adapter can present to the window surface at {surface_size}")]
    AdapterUnavailable {
        backend: &'static str,
        surface_size: PixelDimensions,
    },

    #[error("failed to request wgpu device for live surface rendering: {0}")]
    RequestDevice(#[source] wgpu::RequestDeviceError),

    #[error(
        "surface capabilities were empty for adapter `{adapter_name}` ({adapter_backend}); no presentable texture format was reported"
    )]
    SurfaceCapabilities {
        adapter_name: String,
        adapter_backend: String,
    },

    #[error("initial window surface size must be positive, got {width}x{height}")]
    InvalidInitialSurfaceSize { width: u32, height: u32 },
}

#[derive(Debug, Error)]
pub enum WindowRenderError {
    #[error("window surface size must be positive, got {width}x{height}")]
    InvalidSurfaceSize { width: u32, height: u32 },

    #[error("failed to build live render request: {0}")]
    RenderRequest(#[source] RenderError),

    #[error(
        "wgpu surface texture validation failed while rendering on adapter `{adapter_name}` ({adapter_backend})"
    )]
    SurfaceTextureValidation {
        adapter_name: String,
        adapter_backend: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_shader_pipeline_builds_on_noop_device() {
        let (device, _queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fractals live preview shader test"),
            source: wgpu::ShaderSource::Wgsl(LIVE_SHADER.into()),
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fractals live shader test bind group layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fractals live shader test pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let _pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fractals live shader test pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            multiview_mask: None,
            cache: None,
        });
    }
}
