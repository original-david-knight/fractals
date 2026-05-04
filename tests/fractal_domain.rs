use fractals::fractal::{
    ComplexPoint, DEFAULT_JULIA_PARAMETER, DEFAULT_MANDELBROT_CENTER,
    DEFAULT_MANDELBROT_PLANE_WIDTH, FractalExplorerState, FractalMode, FractalRenderMode,
    FractalState, JuliaComponent, JuliaEditStepSize, PanDirection, QuadraticOrbit, SignedStep,
    SurfaceDimensions, Viewport,
};
use fractals::palette::PaletteSeed;

#[test]
fn default_explorer_state_starts_in_standard_mandelbrot_with_generated_palette_seed() {
    let state = FractalExplorerState::default();
    let viewport = state.fractal().viewport();

    assert_eq!(state.fractal().mode(), FractalMode::Mandelbrot);
    assert_eq!(viewport.center(), DEFAULT_MANDELBROT_CENTER);
    assert_approx_eq(viewport.zoom(), 1.0);
    assert_approx_eq(viewport.base_plane_width(), DEFAULT_MANDELBROT_PLANE_WIDTH);
    assert_eq!(state.fractal().julia_parameter(), DEFAULT_JULIA_PARAMETER);
    assert_ne!(state.palette().seed().as_u64(), 0);
    assert_eq!(state.palette().stops().len(), 8);
}

#[test]
fn quadratic_orbit_mapping_is_explicit_for_mandelbrot_and_julia() {
    let point = ComplexPoint::new(-0.25, 0.5);
    let julia_c = ComplexPoint::new(-0.7, 0.27015);

    let mandelbrot = FractalRenderMode::Mandelbrot.quadratic_orbit_for_point(point);
    assert_eq!(
        mandelbrot,
        QuadraticOrbit {
            z0: ComplexPoint::ZERO,
            c: point
        }
    );
    assert_eq!(mandelbrot.first_step(), point);

    let julia = FractalRenderMode::Julia { c: julia_c }.quadratic_orbit_for_point(point);
    assert_eq!(
        julia,
        QuadraticOrbit {
            z0: point,
            c: julia_c
        }
    );
    assert_eq!(
        QuadraticOrbit::next_z(point, julia_c),
        point.square_plus(julia_c)
    );
}

#[test]
fn pixel_coordinates_are_mapped_from_viewport_center_and_zoom() {
    let viewport = Viewport::standard_mandelbrot();
    let dimensions = SurfaceDimensions::new(100, 50).unwrap();

    let top_left = viewport.complex_at_pixel(0, 0, dimensions);
    let bottom_right = viewport.complex_at_pixel(99, 49, dimensions);

    assert!(top_left.re < viewport.center().re);
    assert!(top_left.im > viewport.center().im);
    assert!(bottom_right.re > viewport.center().re);
    assert!(bottom_right.im < viewport.center().im);
}

#[test]
fn mode_switching_preserves_viewport_and_julia_data() {
    let mut state = FractalState::default();
    let viewport = state.viewport();
    let julia_parameter = state.julia_parameter();

    assert_eq!(state.toggle_mode(), FractalMode::Julia);
    assert_eq!(state.mode(), FractalMode::Julia);
    assert_eq!(state.viewport(), viewport);
    assert_eq!(state.julia_parameter(), julia_parameter);
    assert_eq!(
        state.render_mode(),
        FractalRenderMode::Julia { c: julia_parameter }
    );

    assert_eq!(state.toggle_mode(), FractalMode::Mandelbrot);
    assert_eq!(state.render_mode(), FractalRenderMode::Mandelbrot);
}

#[test]
fn pan_zoom_and_julia_edit_steps_scale_with_zoom() {
    let mut state = FractalState::default();
    let original_center = state.center();
    let initial_pan_step = state.pan_step();
    let initial_julia_step = state.julia_edit_step(JuliaEditStepSize::Fine);

    state.zoom_by(4.0).unwrap();

    assert_eq!(state.center(), original_center);
    assert_approx_eq(state.pan_step(), initial_pan_step / 4.0);
    assert_approx_eq(
        state.julia_edit_step(JuliaEditStepSize::Fine),
        initial_julia_step / 4.0,
    );
    assert_approx_eq(
        state.julia_edit_step(JuliaEditStepSize::Large),
        state.julia_edit_step(JuliaEditStepSize::Fine) * 10.0,
    );

    state.pan(PanDirection::Right);
    assert_approx_eq(
        state.center().re,
        original_center.re + initial_pan_step / 4.0,
    );

    let before_julia = state.julia_parameter();
    state.adjust_julia_parameter(
        JuliaComponent::Imaginary,
        SignedStep::Increase,
        JuliaEditStepSize::Fine,
    );
    assert_approx_eq(
        state.julia_parameter().im,
        before_julia.im + initial_julia_step / 4.0,
    );
}

#[test]
fn deriving_julia_from_mandelbrot_center_preserves_viewport_and_palette() {
    let seed = PaletteSeed::new(0x55aa);
    let mut state = FractalExplorerState::with_palette_seed(seed);
    state.fractal_mut().pan(PanDirection::Left);
    state.fractal_mut().pan(PanDirection::Up);
    let center = state.fractal().center();
    let viewport = state.fractal().viewport();
    let palette = state.palette().snapshot();

    state.derive_julia_from_mandelbrot_center();
    let snapshot = state.snapshot();

    assert_eq!(snapshot.fractal.mode, FractalMode::Julia);
    assert_eq!(snapshot.fractal.julia_parameter, center);
    assert_eq!(snapshot.fractal.viewport, viewport);
    assert_eq!(snapshot.palette, palette);
    assert_eq!(snapshot.palette.seed, seed);
}

fn assert_approx_eq(actual: f64, expected: f64) {
    let difference = (actual - expected).abs();
    assert!(
        difference <= 1.0e-12,
        "expected {actual} to equal {expected} within tolerance; difference was {difference}"
    );
}
