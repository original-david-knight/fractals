use anyhow::{Context, Result};

use fractals::app::window::run_desktop_app;
use fractals::config::RuntimeConfig;

fn main() -> Result<()> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init();

    let config =
        RuntimeConfig::try_parse_from(std::env::args_os()).context("invalid fractals options")?;

    run_desktop_app(config).context("fractals desktop runtime failed")
}
