use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use fractals::config::{AntialiasingMode, PixelDimensions};
use fractals::fractal::{ComplexPoint, FractalExplorerState, FractalMode};
use fractals::palette::{Palette, PaletteSeed};
use fractals::renderer::{
    OffscreenRenderer, RenderBackendUsed, RenderError, RenderPurpose, RenderQuality, RenderRequest,
    RenderSampling, RendererBackend,
};

#[derive(Debug, Parser)]
#[command(name = "fractals-render-smoke")]
#[command(about = "Render deterministic offscreen fractal PNG artifacts")]
struct Args {
    #[arg(long, value_enum, default_value_t = SmokeMode::Mandelbrot)]
    mode: SmokeMode,

    #[arg(long, default_value_t = 320)]
    width: u32,

    #[arg(long, default_value_t = 180)]
    height: u32,

    #[arg(long, default_value_t = 256)]
    iterations: u32,

    #[arg(long, default_value_t = 0x5eed)]
    palette_seed: u64,

    #[arg(long, default_value_t = -0.8, allow_hyphen_values = true)]
    julia_re: f64,

    #[arg(long, default_value_t = 0.156, allow_hyphen_values = true)]
    julia_im: f64,

    #[arg(long, default_value_t = 1)]
    supersampling: u32,

    #[arg(long, value_enum, default_value_t = AntialiasingArg::None)]
    antialiasing: AntialiasingArg,

    #[arg(long, value_enum, default_value_t = BackendArg::Auto)]
    backend: BackendArg,

    #[arg(long, alias = "out")]
    output: PathBuf,

    #[arg(long)]
    assert_nonblank: bool,

    #[arg(long, alias = "assert-deterministic")]
    repeat_check: bool,

    #[arg(long)]
    benchmark_frames: Option<u32>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let dimensions = PixelDimensions::new(args.width, args.height)
        .with_context(|| format!("invalid dimensions {}x{}", args.width, args.height))?;
    let seed = PaletteSeed::new(args.palette_seed);
    let mut state = FractalExplorerState::new(Default::default(), Palette::from_seed(seed));

    match args.mode {
        SmokeMode::Mandelbrot => state.fractal_mut().set_mode(FractalMode::Mandelbrot),
        SmokeMode::Julia => {
            state.fractal_mut().set_mode(FractalMode::Julia);
            state
                .fractal_mut()
                .set_julia_parameter(ComplexPoint::new(args.julia_re, args.julia_im));
        }
    }

    let quality = RenderQuality::new(
        args.iterations,
        RenderSampling {
            supersampling: args.supersampling,
            antialiasing: args.antialiasing.into(),
        },
    )?;
    let request = RenderRequest::new(
        RenderPurpose::Smoke,
        state.snapshot().fractal,
        state.snapshot().palette,
        dimensions,
        quality,
    )?;
    let renderer = OffscreenRenderer::new(args.backend.into());

    if let Some(frame_count) = args.benchmark_frames {
        return run_benchmark(&args, frame_count, dimensions, seed, &request, &renderer);
    }

    let image = renderer.render(&request)?;

    if args.assert_nonblank {
        image.assert_nonblank()?;
    }
    if args.repeat_check {
        let repeated = renderer.render(&request)?;
        if image.pixels != repeated.pixels {
            return Err(RenderError::NonDeterministic.into());
        }
    }

    if let Some(parent) = args.output.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }

    image
        .write_png(&args.output)
        .with_context(|| format!("failed to write {}", args.output.display()))?;

    let backend = render_backend_label(image.instrumentation.backend);
    if args.assert_nonblank && !image.is_nonblank() {
        bail!("rendered image was blank");
    }

    println!(
        "{}",
        serde_json::json!({
            "output": args.output,
            "mode": args.mode.to_string(),
            "dimensions": dimensions.to_string(),
            "iterations": args.iterations,
            "palette_seed": seed.to_string(),
            "backend": backend,
            "precision": image.instrumentation.precision.to_string(),
            "adapter_name": image.instrumentation.adapter_name,
            "adapter_backend": image.instrumentation.adapter_backend,
            "fallback_reason": image.instrumentation.fallback_reason,
            "pixel_sha256": image.pixel_sha256(),
            "nonblank": image.is_nonblank(),
        })
    );

    Ok(())
}

fn run_benchmark(
    args: &Args,
    frame_count: u32,
    dimensions: PixelDimensions,
    seed: PaletteSeed,
    request: &RenderRequest,
    renderer: &OffscreenRenderer,
) -> Result<()> {
    if frame_count == 0 {
        bail!("benchmark-frames must be greater than zero");
    }

    let mut frame_times_ms = Vec::with_capacity(frame_count as usize);
    let mut first_pixels = None;
    let mut first_pixel_sha256 = None;
    let mut first_nonblank = None;
    let mut first_instrumentation = None;

    for _ in 0..frame_count {
        let frame_started = Instant::now();
        let image = renderer.render(request)?;
        let frame_time = frame_started.elapsed();
        frame_times_ms.push(duration_millis(frame_time));

        if first_pixel_sha256.is_none() {
            if args.assert_nonblank {
                image.assert_nonblank()?;
            }
            first_nonblank = Some(image.is_nonblank());
            first_pixel_sha256 = Some(image.pixel_sha256());
            first_instrumentation = Some(image.instrumentation.clone());
            if args.repeat_check {
                first_pixels = Some(image.pixels.clone());
            }
        } else if args.repeat_check && first_pixels.as_deref() != Some(image.pixels.as_slice()) {
            return Err(RenderError::NonDeterministic.into());
        }
    }

    let instrumentation = first_instrumentation.expect("at least one benchmark frame was rendered");
    let timing = frame_timing_json(&frame_times_ms);
    let evidence = serde_json::json!({
        "status": "done",
        "output": args.output,
        "mode": args.mode.to_string(),
        "dimensions": dimensions.to_string(),
        "iterations": args.iterations,
        "palette_seed": seed.to_string(),
        "benchmark_frames": frame_count,
        "backend": render_backend_label(instrumentation.backend),
        "precision": instrumentation.precision.to_string(),
        "adapter_name": instrumentation.adapter_name,
        "adapter_backend": instrumentation.adapter_backend,
        "fallback_reason": instrumentation.fallback_reason,
        "pixel_sha256": first_pixel_sha256.expect("at least one benchmark hash exists"),
        "nonblank": first_nonblank.expect("at least one benchmark image exists"),
        "timing": timing,
    });

    if let Some(parent) = args.output.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    fs::write(&args.output, serde_json::to_vec_pretty(&evidence)?)
        .with_context(|| format!("failed to write {}", args.output.display()))?;

    println!("{}", serde_json::to_string_pretty(&evidence)?);

    Ok(())
}

fn render_backend_label(backend: RenderBackendUsed) -> &'static str {
    match backend {
        RenderBackendUsed::Gpu => "gpu",
        RenderBackendUsed::CpuFallback => "cpu-fallback",
        RenderBackendUsed::CpuRequested => "cpu-requested",
    }
}

fn frame_timing_json(frame_times_ms: &[f64]) -> serde_json::Value {
    let min_ms = frame_times_ms.iter().copied().fold(f64::INFINITY, f64::min);
    let max_ms = frame_times_ms
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let average_ms = frame_times_ms.iter().sum::<f64>() / frame_times_ms.len() as f64;

    serde_json::json!({
        "frame_times_ms": frame_times_ms,
        "min_ms": min_ms,
        "average_ms": average_ms,
        "max_ms": max_ms,
    })
}

fn duration_millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000.0
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum SmokeMode {
    Mandelbrot,
    Julia,
}

impl std::fmt::Display for SmokeMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Mandelbrot => f.write_str("mandelbrot"),
            Self::Julia => f.write_str("julia"),
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum BackendArg {
    Auto,
    Gpu,
    Cpu,
}

impl From<BackendArg> for RendererBackend {
    fn from(value: BackendArg) -> Self {
        match value {
            BackendArg::Auto => Self::Auto,
            BackendArg::Gpu => Self::GpuOnly,
            BackendArg::Cpu => Self::CpuOnly,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum AntialiasingArg {
    None,
    Box,
}

impl From<AntialiasingArg> for AntialiasingMode {
    fn from(value: AntialiasingArg) -> Self {
        match value {
            AntialiasingArg::None => Self::None,
            AntialiasingArg::Box => Self::Box,
        }
    }
}
