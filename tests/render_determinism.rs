use assert_cmd::Command;
use fractals::config::{AntialiasingMode, PixelDimensions};
use fractals::fractal::FractalExplorerState;
use fractals::palette::{Palette, PaletteSeed};
use fractals::renderer::{
    OffscreenRenderer, PrecisionStrategy, RenderBackendUsed, RenderError, RenderPurpose,
    RenderQuality, RenderRequest, RenderSampling, RendererBackend,
};
use image::ImageReader;
use predicates::prelude::*;

#[test]
fn smoke_cli_writes_nonblank_deterministic_png_without_gpu_requirement() {
    let tempdir = tempfile::tempdir().unwrap();
    let output = tempdir.path().join("mandelbrot-smoke.png");

    Command::cargo_bin("fractals-render-smoke")
        .unwrap()
        .args([
            "--backend",
            "cpu",
            "--mode",
            "mandelbrot",
            "--width",
            "96",
            "--height",
            "64",
            "--iterations",
            "120",
            "--palette-seed",
            "3735928559",
            "--output",
            output.to_str().unwrap(),
            "--assert-nonblank",
            "--repeat-check",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"nonblank\":true"))
        .stdout(predicate::str::contains("\"backend\":\"cpu-requested\""));

    let image = ImageReader::open(output)
        .unwrap()
        .decode()
        .unwrap()
        .to_rgba8();
    assert_eq!(image.dimensions(), (96, 64));
}

#[test]
fn smoke_cli_accepts_plan_verify_flag_aliases_and_creates_output_parent() {
    let tempdir = tempfile::tempdir().unwrap();
    let output = tempdir
        .path()
        .join("nested")
        .join("render-smoke")
        .join("julia.png");

    Command::cargo_bin("fractals-render-smoke")
        .unwrap()
        .args([
            "--backend",
            "cpu",
            "--mode",
            "julia",
            "--width",
            "64",
            "--height",
            "40",
            "--iterations",
            "96",
            "--palette-seed",
            "12345",
            "--assert-nonblank",
            "--assert-deterministic",
            "--out",
            output.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"nonblank\":true"))
        .stdout(predicate::str::contains("\"backend\":\"cpu-requested\""));

    let image = ImageReader::open(output)
        .unwrap()
        .decode()
        .unwrap()
        .to_rgba8();
    assert_eq!(image.dimensions(), (64, 40));
}

#[test]
fn same_input_cpu_smoke_render_is_deterministic() {
    let snapshot = FractalExplorerState::with_palette_seed(PaletteSeed::new(0x1234)).snapshot();
    let request = RenderRequest::new(
        RenderPurpose::Smoke,
        snapshot.fractal,
        Palette::from_seed(PaletteSeed::new(0x1234)).snapshot(),
        PixelDimensions::new(80, 50).unwrap(),
        RenderQuality::new(
            128,
            RenderSampling {
                supersampling: 2,
                antialiasing: AntialiasingMode::Box,
            },
        )
        .unwrap(),
    )
    .unwrap();
    let renderer = OffscreenRenderer::new(RendererBackend::CpuOnly);

    let first = renderer.render(&request).unwrap();
    let second = renderer.render(&request).unwrap();

    first.assert_nonblank().unwrap();
    assert_eq!(first.pixels, second.pixels);
    assert_eq!(first.pixel_sha256(), second.pixel_sha256());
}

#[test]
fn gpu_only_and_auto_smoke_render_are_deterministic_when_adapter_is_available() {
    let snapshot = FractalExplorerState::with_palette_seed(PaletteSeed::new(0x5555)).snapshot();
    let request = RenderRequest::smoke(&snapshot, PixelDimensions::new(80, 50).unwrap(), 96)
        .expect("valid smoke request");
    let gpu_renderer = OffscreenRenderer::new(RendererBackend::GpuOnly);

    let first = match gpu_renderer.render(&request) {
        Ok(image) => image,
        Err(RenderError::AdapterUnavailable | RenderError::RequestDevice(_)) => {
            eprintln!("skipping GPU smoke: Vulkan adapter/device unavailable");
            return;
        }
        Err(error) => panic!("unexpected GPU render failure: {error}"),
    };
    let second = match gpu_renderer.render(&request) {
        Ok(image) => image,
        Err(RenderError::AdapterUnavailable | RenderError::RequestDevice(_)) => {
            panic!("GPU was available for first render but unavailable for repeat render")
        }
        Err(error) => panic!("unexpected GPU repeat render failure: {error}"),
    };

    first.assert_nonblank().unwrap();
    assert_eq!(first.instrumentation.backend, RenderBackendUsed::Gpu);
    assert!(matches!(
        first.instrumentation.precision,
        PrecisionStrategy::ShaderF64 | PrecisionStrategy::ShaderF32FromCpuF64Viewport
    ));
    assert_eq!(first.pixels, second.pixels);
    assert_eq!(first.pixel_sha256(), second.pixel_sha256());

    let auto = OffscreenRenderer::new(RendererBackend::Auto)
        .render(&request)
        .expect("auto renderer should use the available GPU once GpuOnly succeeded");
    auto.assert_nonblank().unwrap();
    assert_eq!(auto.instrumentation.backend, RenderBackendUsed::Gpu);
}
