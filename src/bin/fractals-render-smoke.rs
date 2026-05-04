use std::fs;
use std::path::PathBuf;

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

    let backend = match image.instrumentation.backend {
        RenderBackendUsed::Gpu => "gpu",
        RenderBackendUsed::CpuFallback => "cpu-fallback",
        RenderBackendUsed::CpuRequested => "cpu-requested",
    };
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
