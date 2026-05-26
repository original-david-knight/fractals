use std::time::Duration;

use fractals::config::{
    AntialiasingMode, ExportResolutionPolicy, ExportSamplingConfig, PixelDimensions, QualityConfig,
};
use fractals::fractal::{ComplexPoint, FractalExplorerState, FractalMode, FractalRenderMode};
use fractals::palette::PaletteSeed;
use fractals::quality::QualityState;
use fractals::renderer::{
    OffscreenRenderer, RenderPurpose, RenderQuality, RenderRequest, RenderSampling, RendererBackend,
};

#[test]
fn same_request_interface_draws_mandelbrot_and_julia() {
    let dimensions = PixelDimensions::new(96, 64).unwrap();
    let renderer = OffscreenRenderer::new(RendererBackend::CpuOnly);
    let mandelbrot_snapshot =
        FractalExplorerState::with_palette_seed(PaletteSeed::new(0xabc)).snapshot();
    let mandelbrot_request = RenderRequest::smoke(&mandelbrot_snapshot, dimensions, 96).unwrap();

    let mut julia_state = FractalExplorerState::with_palette_seed(PaletteSeed::new(0xabc));
    julia_state.fractal_mut().set_mode(FractalMode::Julia);
    julia_state
        .fractal_mut()
        .set_julia_parameter(ComplexPoint::new(-0.4, 0.6));
    let julia_request = RenderRequest::smoke(&julia_state.snapshot(), dimensions, 96).unwrap();

    assert_eq!(
        mandelbrot_request.render_mode,
        FractalRenderMode::Mandelbrot
    );
    assert!(matches!(
        julia_request.render_mode,
        FractalRenderMode::Julia { .. }
    ));

    let mandelbrot = renderer.render(&mandelbrot_request).unwrap();
    let julia = renderer.render(&julia_request).unwrap();

    mandelbrot.assert_nonblank().unwrap();
    julia.assert_nonblank().unwrap();
    assert_ne!(mandelbrot.pixels, julia.pixels);
}

#[test]
fn palette_seed_changes_rendered_color_output_and_is_preserved() {
    let dimensions = PixelDimensions::new(96, 64).unwrap();
    let first_state = FractalExplorerState::with_palette_seed(PaletteSeed::new(1));
    let second_state = FractalExplorerState::with_palette_seed(PaletteSeed::new(2));
    let first_request = RenderRequest::smoke(&first_state.snapshot(), dimensions, 80).unwrap();
    let second_request = RenderRequest::smoke(&second_state.snapshot(), dimensions, 80).unwrap();
    let renderer = OffscreenRenderer::new(RendererBackend::CpuOnly);

    let first = renderer.render(&first_request).unwrap();
    let second = renderer.render(&second_request).unwrap();

    assert_eq!(first.palette_seed, PaletteSeed::new(1));
    assert_eq!(second.palette_seed, PaletteSeed::new(2));
    assert_ne!(first.pixels, second.pixels);
}

#[test]
fn live_and_export_requests_consume_different_quality_settings() {
    let quality_config = QualityConfig {
        live_iterations: 600,
        moving_live_iterations: 120,
        export_iterations: 2400,
        export_sampling: ExportSamplingConfig {
            supersampling: 3,
            antialiasing: AntialiasingMode::Box,
        },
        ..QualityConfig::default()
    };
    let mut quality_state = QualityState::new(
        quality_config.clone(),
        PixelDimensions::new(640, 360).unwrap(),
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels,
    );
    quality_state.record_movement();
    quality_state.update_after_inactivity(Duration::from_millis(1));

    let snapshot = FractalExplorerState::with_palette_seed(PaletteSeed::new(4)).snapshot();
    let live = RenderRequest::live(&snapshot, quality_state.snapshot()).unwrap();
    let export = RenderRequest::export(
        &snapshot,
        PixelDimensions::new(300, 200).unwrap(),
        &quality_config,
    )
    .unwrap();

    assert_eq!(live.purpose, RenderPurpose::Live);
    assert_eq!(
        live.quality.iterations,
        quality_config.moving_live_iterations
    );
    assert_eq!(
        live.quality.palette_iterations,
        quality_config.moving_live_iterations
    );
    assert_eq!(live.quality.sampling.effective_scale().unwrap(), 1);
    assert_eq!(export.purpose, RenderPurpose::Export);
    assert_eq!(export.quality.iterations, quality_config.export_iterations);
    assert_eq!(
        export.quality.palette_iterations,
        quality_config.export_iterations
    );
    assert_eq!(export.quality.sampling.effective_scale().unwrap(), 3);
}

#[test]
fn export_can_use_high_escape_iterations_without_shifting_live_palette_colors() {
    let dimensions = PixelDimensions::new(16, 1).unwrap();
    let snapshot = FractalExplorerState::with_palette_seed(PaletteSeed::new(0x5eed)).snapshot();
    let renderer = OffscreenRenderer::new(RendererBackend::CpuOnly);
    let live_quality = RenderQuality::new(128, RenderSampling::none()).unwrap();
    let export_quality =
        RenderQuality::new_with_palette_iterations(1024, 128, RenderSampling::none()).unwrap();
    let shifted_quality = RenderQuality::new(1024, RenderSampling::none()).unwrap();
    let live_request = RenderRequest::new(
        RenderPurpose::Live,
        snapshot.fractal,
        snapshot.palette.clone(),
        dimensions,
        live_quality,
    )
    .unwrap();
    let export_request = RenderRequest::new(
        RenderPurpose::Export,
        snapshot.fractal,
        snapshot.palette.clone(),
        dimensions,
        export_quality,
    )
    .unwrap();
    let shifted_request = RenderRequest::new(
        RenderPurpose::Export,
        snapshot.fractal,
        snapshot.palette,
        dimensions,
        shifted_quality,
    )
    .unwrap();

    let live = renderer.render(&live_request).unwrap();
    let export = renderer.render(&export_request).unwrap();
    let shifted = renderer.render(&shifted_request).unwrap();
    let quickly_escaped_pixel = 15 * 4;

    assert_eq!(
        &export.pixels[quickly_escaped_pixel..quickly_escaped_pixel + 4],
        &live.pixels[quickly_escaped_pixel..quickly_escaped_pixel + 4]
    );
    assert_ne!(
        &shifted.pixels[quickly_escaped_pixel..quickly_escaped_pixel + 4],
        &live.pixels[quickly_escaped_pixel..quickly_escaped_pixel + 4]
    );
}

#[test]
fn arbitrary_aspect_ratios_preserve_center_and_recalculate_extents() {
    let snapshot = FractalExplorerState::with_palette_seed(PaletteSeed::new(7)).snapshot();
    let square =
        RenderRequest::smoke(&snapshot, PixelDimensions::new(100, 100).unwrap(), 64).unwrap();
    let wide =
        RenderRequest::smoke(&snapshot, PixelDimensions::new(400, 100).unwrap(), 64).unwrap();
    let square_extents = square.coordinate_extents();
    let wide_extents = wide.coordinate_extents();

    assert_eq!(square_extents.center, wide_extents.center);
    assert_approx_eq(
        square_extents.width,
        snapshot.fractal.viewport.plane_width(),
    );
    assert_approx_eq(wide_extents.width, snapshot.fractal.viewport.plane_width());
    assert_approx_eq(square_extents.height, square_extents.width);
    assert_approx_eq(wide_extents.height, wide_extents.width / 4.0);

    let image = OffscreenRenderer::new(RendererBackend::CpuOnly)
        .render(&wide)
        .unwrap();
    assert_eq!(image.dimensions, PixelDimensions::new(400, 100).unwrap());
    image.assert_nonblank().unwrap();
}

fn assert_approx_eq(actual: f64, expected: f64) {
    let difference = (actual - expected).abs();
    assert!(
        difference <= 1.0e-12,
        "expected {actual} to equal {expected} within tolerance; difference was {difference}"
    );
}
