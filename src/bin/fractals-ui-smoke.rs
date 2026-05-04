use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use fractals::app::{AppState, KeyboardAction};
use fractals::config::{PixelDimensions, RuntimeConfig};
use fractals::palette::PaletteSeed;
use fractals::renderer::{OffscreenRenderer, RenderRequest, RendererBackend};
use fractals::ui::{
    DETAILS_REQUIRED_LABELS, HELP_CONTROL_ENTRIES, OverlayCapture, OverlayRenderInstrumentation,
    OverlayRenderRequest, build_overlay_document, render_overlay_capture,
};
use image::RgbaImage;
use serde_json::json;

#[derive(Debug, Parser)]
#[command(name = "fractals-ui-smoke")]
#[command(about = "Render deterministic overlay PNG artifacts and readability evidence")]
struct Args {
    #[arg(long, value_enum, default_value_t = OverlayArg::Help)]
    overlay: OverlayArg,

    #[arg(long, default_value_t = 800)]
    width: u32,

    #[arg(long, default_value_t = 450)]
    height: u32,

    #[arg(long, default_value_t = 128)]
    iterations: u32,

    #[arg(long, default_value_t = 0x5eed)]
    palette_seed: u64,

    #[arg(long)]
    assert_text: bool,

    #[arg(long)]
    assert_contrast_aa: bool,

    #[arg(long, alias = "out")]
    output: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let dimensions = PixelDimensions::new(args.width, args.height)
        .with_context(|| format!("invalid dimensions {}x{}", args.width, args.height))?;
    let palette_seed = PaletteSeed::new(args.palette_seed);
    let mut state = AppState::with_palette_seed(RuntimeConfig::default(), dimensions, palette_seed);

    match args.overlay {
        OverlayArg::None => {}
        OverlayArg::Help => {
            state.apply_action(KeyboardAction::ToggleHelpOverlay);
        }
        OverlayArg::Details => {
            state.apply_action(KeyboardAction::ToggleDetailsOverlay);
        }
    }

    let render_request =
        RenderRequest::smoke(&state.explorer().snapshot(), dimensions, args.iterations)?;
    let rendered = OffscreenRenderer::new(RendererBackend::CpuOnly).render(&render_request)?;
    let overlay_request = OverlayRenderRequest::new(state.snapshot(), dimensions)
        .with_render_instrumentation(OverlayRenderInstrumentation::from(
            &rendered.instrumentation,
        ));
    let capture = render_overlay_capture(&rendered.pixels, &overlay_request)?;

    write_png(&args.output, &capture)?;

    let status_assertions = verify_status_surface(dimensions, palette_seed)?;
    if args.assert_text {
        assert_expected_overlay_text(args.overlay, &capture)?;
        status_assertions.assert_passed()?;
    }

    if args.assert_contrast_aa && !capture.contrast_report.passes_wcag_aa() {
        bail!(
            "overlay contrast failed WCAG AA: minimum {:.2}, failures {:?}",
            capture.contrast_report.minimum_contrast,
            capture.contrast_report.failures
        );
    }

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "status": "done",
            "output": args.output,
            "overlay": args.overlay.to_string(),
            "dimensions": dimensions.to_string(),
            "palette_seed": palette_seed.to_string(),
            "visible_labels": capture.document.labels(),
            "visible_text": capture.document.visible_text,
            "contrast": {
                "sample_count": capture.contrast_report.sample_count,
                "minimum_contrast": capture.contrast_report.minimum_contrast,
                "failures": capture.contrast_report.failures.iter().map(|failure| {
                    json!({
                        "label": failure.label,
                        "contrast": failure.contrast,
                        "foreground": {"x": failure.foreground.x, "y": failure.foreground.y},
                        "background": {"x": failure.background.x, "y": failure.background.y},
                    })
                }).collect::<Vec<_>>(),
            },
            "status_surface": status_assertions.to_json(),
        }))?
    );

    Ok(())
}

fn write_png(path: &Path, capture: &OverlayCapture) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }

    let image = RgbaImage::from_raw(
        capture.dimensions.width,
        capture.dimensions.height,
        capture.pixels.clone(),
    )
    .context("overlay capture dimensions did not match RGBA pixel buffer")?;
    image
        .save(path)
        .with_context(|| format!("failed to write {}", path.display()))?;

    Ok(())
}

fn assert_expected_overlay_text(overlay: OverlayArg, capture: &OverlayCapture) -> Result<()> {
    match overlay {
        OverlayArg::None => {
            if !capture.document.visible_text.is_empty() {
                bail!("none overlay unexpectedly rendered visible text");
            }
        }
        OverlayArg::Help => {
            for entry in HELP_CONTROL_ENTRIES {
                if !capture
                    .document
                    .labels()
                    .iter()
                    .any(|label| label == entry.key)
                {
                    bail!("help overlay missing key label `{}`", entry.key);
                }
            }
        }
        OverlayArg::Details => {
            for label in DETAILS_REQUIRED_LABELS {
                if !capture
                    .document
                    .labels()
                    .iter()
                    .any(|visible| visible == label)
                {
                    bail!("details overlay missing label `{label}`");
                }
            }
        }
    }

    Ok(())
}

fn verify_status_surface(
    dimensions: PixelDimensions,
    palette_seed: PaletteSeed,
) -> Result<StatusAssertions> {
    let mut export_error_state =
        AppState::with_palette_seed(RuntimeConfig::default(), dimensions, palette_seed);
    export_error_state
        .status_mut()
        .report_export_failure("png write failed");
    let export_error_document = build_overlay_document(&OverlayRenderRequest::new(
        export_error_state.snapshot(),
        dimensions,
    ));
    let export_error_visible = export_error_document.contains_text_case_insensitive("Export Error")
        && export_error_document.contains_text_case_insensitive("png write failed");

    let mut initialization_error_state =
        AppState::with_palette_seed(RuntimeConfig::default(), dimensions, palette_seed);
    initialization_error_state
        .status_mut()
        .report_initialization_failure("wgpu adapter unavailable");
    let initialization_error_document = build_overlay_document(&OverlayRenderRequest::new(
        initialization_error_state.snapshot(),
        dimensions,
    ));
    let initialization_error_visible = initialization_error_document
        .contains_text_case_insensitive("Initialization Error")
        && initialization_error_document.contains_text_case_insensitive("wgpu adapter unavailable");

    let mut export_success_state =
        AppState::with_palette_seed(RuntimeConfig::default(), dimensions, palette_seed);
    export_success_state
        .status_mut()
        .report_export_failure("old export failed");
    export_success_state.status_mut().record_export_success();
    let export_success_document = build_overlay_document(&OverlayRenderRequest::new(
        export_success_state.snapshot(),
        dimensions,
    ));
    let export_success_confirmation_visible = export_success_document
        .contains_text_case_insensitive("export success")
        || export_success_document.contains_text_case_insensitive("exported");

    let mut non_critical_state =
        AppState::with_palette_seed(RuntimeConfig::default(), dimensions, palette_seed);
    non_critical_state
        .status_mut()
        .set_non_critical_message("render refined");
    let non_critical_document = build_overlay_document(&OverlayRenderRequest::new(
        non_critical_state.snapshot(),
        dimensions,
    ));
    let non_critical_interrupts = non_critical_document.non_critical_status_interrupts;
    let non_critical_visible =
        non_critical_document.contains_text_case_insensitive("render refined");

    Ok(StatusAssertions {
        export_error_visible,
        initialization_error_visible,
        export_success_confirmation_visible,
        non_critical_interrupts,
        non_critical_visible,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StatusAssertions {
    export_error_visible: bool,
    initialization_error_visible: bool,
    export_success_confirmation_visible: bool,
    non_critical_interrupts: bool,
    non_critical_visible: bool,
}

impl StatusAssertions {
    fn assert_passed(self) -> Result<()> {
        if !self.export_error_visible {
            bail!("export errors were not visible in the overlay document");
        }
        if !self.initialization_error_visible {
            bail!("initialization errors were not visible in the overlay document");
        }
        if self.export_success_confirmation_visible {
            bail!("export success was shown as a required confirmation");
        }
        if self.non_critical_interrupts {
            bail!("non-critical status message was marked as interrupting exploration");
        }
        if self.non_critical_visible {
            bail!("non-critical status message rendered as interrupting overlay text");
        }

        Ok(())
    }

    fn to_json(self) -> serde_json::Value {
        json!({
            "export_error_visible": self.export_error_visible,
            "initialization_error_visible": self.initialization_error_visible,
            "export_success_confirmation_visible": self.export_success_confirmation_visible,
            "non_critical_interrupts": self.non_critical_interrupts,
            "non_critical_visible": self.non_critical_visible,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum OverlayArg {
    None,
    Help,
    Details,
}

impl std::fmt::Display for OverlayArg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => f.write_str("none"),
            Self::Help => f.write_str("help"),
            Self::Details => f.write_str("details"),
        }
    }
}
