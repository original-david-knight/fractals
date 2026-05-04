use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, ValueEnum};
use fractals::app::monitor::pixel_dimensions;
use fractals::app::runtime::{HeadlessWindowSmokeOptions, simulate_headless_window_smoke};
use fractals::export::ExportPathPolicy;
use fractals::palette::PaletteSeed;
use serde_json::json;

#[derive(Debug, Parser)]
#[command(name = "fractals-window-smoke")]
#[command(about = "Headless-safe smoke harness for window keyboard/runtime behavior")]
struct Args {
    #[arg(long, value_enum, default_value_t = SmokeTarget::Headless)]
    target: SmokeTarget,

    #[arg(
        long,
        alias = "simulate-keys",
        default_value = "Tab,C,E,Arrow,R,F,Esc,I,H,Q"
    )]
    sequence: String,

    #[arg(long)]
    headless_ok: bool,

    #[arg(long, default_value_t = 1)]
    frames: u32,

    #[arg(long, default_value_t = 800)]
    width: u32,

    #[arg(long, default_value_t = 450)]
    height: u32,

    #[arg(long, default_value_t = 0x5eed)]
    palette_seed: u64,

    #[arg(long, alias = "out")]
    output: Option<PathBuf>,

    #[arg(long)]
    export_dest: Option<PathBuf>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let document = match args.target {
        SmokeTarget::Headless => run_headless(&args)?,
        SmokeTarget::Window => gated_window_target(),
    };

    if let Some(output) = args.output.as_ref() {
        if let Some(parent) = output.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create {}", parent.display()))?;
        }
        fs::write(output, serde_json::to_vec_pretty(&document)?)
            .with_context(|| format!("failed to write {}", output.display()))?;
    }

    println!("{}", serde_json::to_string_pretty(&document)?);

    Ok(())
}

fn run_headless(args: &Args) -> Result<serde_json::Value> {
    let mut options = HeadlessWindowSmokeOptions::new(args.sequence.clone());
    options.render_resolution = pixel_dimensions(args.width, args.height)
        .with_context(|| format!("invalid smoke dimensions {}x{}", args.width, args.height))?;
    options.palette_seed = PaletteSeed::new(args.palette_seed);
    if let Some(export_dest) = args.export_dest.as_ref() {
        options.export_path_policy =
            Some(ExportPathPolicy::timestamped_directory(export_dest.clone()));
    }

    let report = simulate_headless_window_smoke(options)?;
    let export_outputs = report
        .export_outputs
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>();
    let key_results = report
        .key_results
        .iter()
        .map(|result| {
            json!({
                "token": result.token,
                "action": result.action_name,
                "state_changed": result.state_changed,
                "commands": result.command_names,
            })
        })
        .collect::<Vec<_>>();

    Ok(json!({
        "status": "done",
        "target": "headless",
        "headless_ok": args.headless_ok,
        "frames": args.frames,
        "initial_mode": report.initial_mode,
        "initial_palette_seed": report.initial_palette_seed.to_string(),
        "render_resolution": report.render_resolution.to_string(),
        "key_results": key_results,
        "fullscreen_requests": report.fullscreen_requests,
        "export_requests": report.export_requests,
        "export_outputs": export_outputs,
        "export_errors": report.export_errors,
        "final_export_error": report.final_export_error,
        "quit_requested": report.quit_requested,
        "final_fullscreen": report.final_fullscreen,
        "final_julia_edit_mode": report.final_julia_edit_mode,
        "final_details_overlay": report.final_details_overlay,
        "final_help_overlay": report.final_help_overlay,
    }))
}

fn gated_window_target() -> serde_json::Value {
    let wayland_display = std::env::var_os("WAYLAND_DISPLAY");
    let x11_display = std::env::var_os("DISPLAY");
    let display_available = wayland_display.is_some() || x11_display.is_some();

    json!({
        "status": "skipped",
        "target": "window",
        "display_available": display_available,
        "reason": if display_available {
            "interactive live-window smoke is gated to avoid hanging automation; use the default app binary for manual normal-window launch"
        } else {
            "no WAYLAND_DISPLAY or DISPLAY was present; use --target headless for deterministic automation"
        },
    })
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum SmokeTarget {
    Headless,
    Window,
}
