use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use fractals::app::{
    AppCommand, AppState, ExportController, ExportControllerOptions, KeyboardAction,
};
use fractals::config::{
    ExportResolutionPolicy, PersistencePolicy, PixelDimensions, QualityConfig, RuntimeConfig,
};
use fractals::export::{ExportPathPolicy, pixel_sha256, read_rgba_png};
use fractals::fractal::{ComplexPoint, FractalMode};
use fractals::palette::PaletteSeed;
use fractals::renderer::{OffscreenRenderer, RendererBackend};
use fractals::ui::{OverlayRenderRequest, render_overlay_capture};
use serde_json::json;

#[derive(Debug, Parser)]
#[command(name = "fractals-export-smoke")]
#[command(about = "Export deterministic PNG artifacts and assert fractal-only purity")]
struct Args {
    #[arg(long, value_enum, default_value_t = SmokeMode::Mandelbrot)]
    mode: SmokeMode,

    #[arg(long, default_value_t = 384)]
    width: u32,

    #[arg(long, default_value_t = 216)]
    height: u32,

    #[arg(long, default_value_t = 512)]
    iterations: u32,

    #[arg(long, default_value_t = 0x5eed)]
    palette_seed: u64,

    #[arg(long, default_value_t = -0.8, allow_hyphen_values = true)]
    julia_re: f64,

    #[arg(long, default_value_t = 0.156, allow_hyphen_values = true)]
    julia_im: f64,

    #[arg(long, value_enum, default_value_t = BackendArg::Auto)]
    backend: BackendArg,

    #[arg(long)]
    assert_dimensions: Option<String>,

    #[arg(long)]
    assert_fractal_only: bool,

    #[arg(long, alias = "output")]
    out: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let dimensions = PixelDimensions::new(args.width, args.height)
        .with_context(|| format!("invalid dimensions {}x{}", args.width, args.height))?;
    let palette_seed = PaletteSeed::new(args.palette_seed);
    let config = runtime_config(
        args.iterations,
        ExportResolutionPolicy::Explicit(dimensions),
    );
    let mut state = AppState::with_palette_seed(config.clone(), dimensions, palette_seed);
    apply_mode(&mut state, args.mode, args.julia_re, args.julia_im);

    let outcome = state.apply_action(KeyboardAction::RequestExport);
    let AppCommand::RequestExport(request) = &outcome.commands[0] else {
        bail!("P-triggered export action did not emit an export request");
    };
    let backend = RendererBackend::from(args.backend);
    let controller = ExportController::new(
        ExportControllerOptions::new(config.quality.clone())
            .with_path_policy(ExportPathPolicy::exact_path(&args.out))
            .with_renderer_backend(backend),
    );
    let exported = controller
        .export(request, Some(dimensions))
        .with_context(|| format!("failed to export {}", args.out.display()))?;
    let decoded = read_rgba_png(&args.out)?;

    if let Some(assert_dimensions) = args.assert_dimensions.as_deref() {
        let expected = parse_dimensions(assert_dimensions)?;
        if decoded.dimensions != expected {
            bail!(
                "exported PNG dimensions were {}, expected {}",
                decoded.dimensions,
                expected
            );
        }
    }

    let mut purity_checks = Vec::new();
    if args.assert_fractal_only {
        purity_checks = assert_fractal_only(
            &decoded.pixels,
            decoded.dimensions,
            &config,
            args.mode,
            args.julia_re,
            args.julia_im,
            palette_seed,
            backend,
            request,
        )?;
    }

    let evidence = json!({
        "status": "done",
        "output": args.out,
        "mode": args.mode.to_string(),
        "dimensions": decoded.dimensions.to_string(),
        "iterations": args.iterations,
        "palette_seed": palette_seed.to_string(),
        "pixel_sha256": pixel_sha256(&decoded.pixels),
        "outcome_pixel_sha256": exported.pixel_sha256,
        "backend": render_backend_label(exported.instrumentation.backend),
        "precision": exported.instrumentation.precision.to_string(),
        "adapter_name": exported.instrumentation.adapter_name,
        "adapter_backend": exported.instrumentation.adapter_backend,
        "fallback_reason": exported.instrumentation.fallback_reason,
        "sample_scale": exported.instrumentation.sample_scale,
        "fractal_only_checks": purity_checks,
    });
    println!("{}", serde_json::to_string_pretty(&evidence)?);

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn assert_fractal_only(
    exported_pixels: &[u8],
    dimensions: PixelDimensions,
    config: &RuntimeConfig,
    mode: SmokeMode,
    julia_re: f64,
    julia_im: f64,
    palette_seed: PaletteSeed,
    backend: RendererBackend,
    request: &fractals::app::ExportRequest,
) -> Result<Vec<&'static str>> {
    let direct_request = fractals::renderer::RenderRequest::export_with_palette_iterations(
        &request.explorer,
        dimensions,
        &config.quality,
        request.quality.active_live_iterations(),
    )?;
    let direct = OffscreenRenderer::new(backend).render(&direct_request)?;
    if direct.pixels != exported_pixels {
        bail!("exported PNG pixels differ from direct fractal render");
    }

    let mut passed = Vec::new();
    for overlay in [
        OverlayScenario::Help,
        OverlayScenario::Details,
        OverlayScenario::ExportError,
    ] {
        let mut state = AppState::with_palette_seed(config.clone(), dimensions, palette_seed);
        apply_mode(&mut state, mode, julia_re, julia_im);
        overlay.apply(&mut state);
        let capture = render_overlay_capture(
            exported_pixels,
            &OverlayRenderRequest::new(state.snapshot(), dimensions),
        )?;
        if capture.document.visible_text.is_empty() {
            bail!("{overlay:?} overlay did not produce visible verification text");
        }
        if capture.pixels == exported_pixels {
            bail!("{overlay:?} overlay pixels matched exported PNG pixels");
        }
        passed.push(overlay.label());
    }

    let mut status_state = AppState::with_palette_seed(config.clone(), dimensions, palette_seed);
    apply_mode(&mut status_state, mode, julia_re, julia_im);
    status_state
        .status_mut()
        .set_non_critical_message("render refined");
    let status_capture = render_overlay_capture(
        exported_pixels,
        &OverlayRenderRequest::new(status_state.snapshot(), dimensions),
    )?;
    if status_capture
        .document
        .contains_text_case_insensitive("render refined")
    {
        bail!("non-critical status text was visible in overlay verification");
    }
    if status_capture.pixels != exported_pixels {
        bail!("non-critical status changed visible pixels");
    }
    passed.push("status-message");

    Ok(passed)
}

fn apply_mode(state: &mut AppState, mode: SmokeMode, julia_re: f64, julia_im: f64) {
    match mode {
        SmokeMode::Mandelbrot => state
            .explorer_mut()
            .fractal_mut()
            .set_mode(FractalMode::Mandelbrot),
        SmokeMode::Julia => {
            state
                .explorer_mut()
                .fractal_mut()
                .set_mode(FractalMode::Julia);
            state
                .explorer_mut()
                .fractal_mut()
                .set_julia_parameter(ComplexPoint::new(julia_re, julia_im));
        }
    }
}

fn parse_dimensions(input: &str) -> Result<PixelDimensions> {
    let Some((width, height)) = input.split_once('x') else {
        bail!("assert-dimensions must be formatted as WIDTHxHEIGHT");
    };

    PixelDimensions::new(width.parse()?, height.parse()?)
        .with_context(|| format!("invalid assert-dimensions {input}"))
}

fn runtime_config(export_iterations: u32, policy: ExportResolutionPolicy) -> RuntimeConfig {
    RuntimeConfig {
        quality: QualityConfig {
            export_iterations,
            ..QualityConfig::default()
        },
        export_resolution_policy: policy,
        smoke_palette_seed: None,
        persistence: PersistencePolicy::RuntimeOnly,
    }
}

fn render_backend_label(backend: fractals::renderer::RenderBackendUsed) -> &'static str {
    match backend {
        fractals::renderer::RenderBackendUsed::Gpu => "gpu",
        fractals::renderer::RenderBackendUsed::CpuFallback => "cpu-fallback",
        fractals::renderer::RenderBackendUsed::CpuRequested => "cpu-requested",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OverlayScenario {
    Help,
    Details,
    ExportError,
}

impl OverlayScenario {
    fn apply(self, state: &mut AppState) {
        match self {
            Self::Help => {
                state.apply_action(KeyboardAction::ToggleHelpOverlay);
            }
            Self::Details => {
                state.apply_action(KeyboardAction::ToggleDetailsOverlay);
            }
            Self::ExportError => {
                state.status_mut().report_export_failure("png write failed");
            }
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Help => "help-overlay",
            Self::Details => "details-overlay",
            Self::ExportError => "error-text",
        }
    }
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
