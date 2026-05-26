//! Pure Mandelbrot and Julia domain state.

use std::fmt;

use thiserror::Error;

use crate::palette::{Palette, PaletteSeed, PaletteSnapshot};

pub const QUADRATIC_FORMULA: &str = "z^2 + c";
pub const DEFAULT_MANDELBROT_CENTER: ComplexPoint = ComplexPoint { re: -0.75, im: 0.0 };
pub const DEFAULT_MANDELBROT_PLANE_WIDTH: f64 = 3.5;
pub const DEFAULT_ZOOM: f64 = 1.0;
pub const DEFAULT_JULIA_PARAMETER: ComplexPoint = ComplexPoint {
    re: -0.8,
    im: 0.156,
};
pub const PAN_STEP_FRACTION_OF_VIEW: f64 = 0.10;
pub const JULIA_FINE_STEP_FRACTION_OF_VIEW: f64 = 0.0025;
pub const JULIA_LARGE_STEP_MULTIPLIER: f64 = 10.0;
pub const ZOOM_STEP_FACTOR: f64 = 1.25;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComplexPoint {
    pub re: f64,
    pub im: f64,
}

impl ComplexPoint {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };

    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub fn square(self) -> Self {
        Self {
            re: self.re.mul_add(self.re, -(self.im * self.im)),
            im: 2.0 * self.re * self.im,
        }
    }

    pub fn square_plus(self, c: Self) -> Self {
        self.square() + c
    }

    pub fn abs_squared(self) -> f64 {
        self.re.mul_add(self.re, self.im * self.im)
    }
}

impl std::ops::Add for ComplexPoint {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }
}

impl std::ops::Sub for ComplexPoint {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }
}

impl fmt::Display for ComplexPoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.12}{:+.12}i", self.re, self.im)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    center: ComplexPoint,
    zoom: f64,
    base_plane_width: f64,
}

impl Viewport {
    pub fn new(center: ComplexPoint, zoom: f64) -> Result<Self, FractalDomainError> {
        validate_positive_finite("zoom", zoom)?;

        Ok(Self {
            center,
            zoom,
            base_plane_width: DEFAULT_MANDELBROT_PLANE_WIDTH,
        })
    }

    pub fn standard_mandelbrot() -> Self {
        Self {
            center: DEFAULT_MANDELBROT_CENTER,
            zoom: DEFAULT_ZOOM,
            base_plane_width: DEFAULT_MANDELBROT_PLANE_WIDTH,
        }
    }

    pub fn center(self) -> ComplexPoint {
        self.center
    }

    pub fn zoom(self) -> f64 {
        self.zoom
    }

    pub fn base_plane_width(self) -> f64 {
        self.base_plane_width
    }

    pub fn plane_width(self) -> f64 {
        self.base_plane_width / self.zoom
    }

    pub fn plane_height_for_aspect(self, aspect_ratio: f64) -> Result<f64, FractalDomainError> {
        validate_positive_finite("aspect_ratio", aspect_ratio)?;
        Ok(self.plane_width() / aspect_ratio)
    }

    pub fn complex_at_normalized(
        self,
        normalized_x: f64,
        normalized_y: f64,
        aspect_ratio: f64,
    ) -> Result<ComplexPoint, FractalDomainError> {
        validate_positive_finite("aspect_ratio", aspect_ratio)?;

        let plane_width = self.plane_width();
        let plane_height = plane_width / aspect_ratio;

        Ok(ComplexPoint {
            re: self.center.re + (normalized_x - 0.5) * plane_width,
            im: self.center.im + (0.5 - normalized_y) * plane_height,
        })
    }

    pub fn complex_at_pixel(
        self,
        pixel_x: u32,
        pixel_y: u32,
        dimensions: SurfaceDimensions,
    ) -> ComplexPoint {
        let normalized_x = (f64::from(pixel_x) + 0.5) / f64::from(dimensions.width);
        let normalized_y = (f64::from(pixel_y) + 0.5) / f64::from(dimensions.height);

        self.complex_at_normalized(normalized_x, normalized_y, dimensions.aspect_ratio())
            .expect("SurfaceDimensions always has a positive finite aspect ratio")
    }

    pub fn pan_step(self) -> f64 {
        self.plane_width() * PAN_STEP_FRACTION_OF_VIEW
    }

    pub fn julia_edit_step(self, size: JuliaEditStepSize) -> f64 {
        let fine_step = self.plane_width() * JULIA_FINE_STEP_FRACTION_OF_VIEW;
        match size {
            JuliaEditStepSize::Fine => fine_step,
            JuliaEditStepSize::Large => fine_step * JULIA_LARGE_STEP_MULTIPLIER,
        }
    }

    pub fn pan(&mut self, direction: PanDirection) {
        self.pan_by(direction, self.pan_step())
            .expect("pan_step is positive and finite");
    }

    pub fn pan_by(
        &mut self,
        direction: PanDirection,
        distance: f64,
    ) -> Result<(), FractalDomainError> {
        validate_positive_finite("pan_distance", distance)?;
        self.center = match direction {
            PanDirection::Up => ComplexPoint::new(self.center.re, self.center.im + distance),
            PanDirection::Down => ComplexPoint::new(self.center.re, self.center.im - distance),
            PanDirection::Left => ComplexPoint::new(self.center.re - distance, self.center.im),
            PanDirection::Right => ComplexPoint::new(self.center.re + distance, self.center.im),
        };
        Ok(())
    }

    pub fn zoom_by(&mut self, factor: f64) -> Result<(), FractalDomainError> {
        validate_positive_finite("zoom_factor", factor)?;
        let zoom = self.zoom * factor;
        validate_positive_finite("zoom", zoom)?;
        self.zoom = zoom;
        Ok(())
    }

    pub fn zoom_in(&mut self) {
        self.zoom_by(ZOOM_STEP_FACTOR)
            .expect("ZOOM_STEP_FACTOR is a positive finite constant");
    }

    pub fn zoom_out(&mut self) {
        self.zoom_by(1.0 / ZOOM_STEP_FACTOR)
            .expect("ZOOM_STEP_FACTOR is a positive finite constant");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SurfaceDimensions {
    pub width: u32,
    pub height: u32,
}

impl SurfaceDimensions {
    pub fn new(width: u32, height: u32) -> Result<Self, FractalDomainError> {
        if width == 0 {
            return Err(FractalDomainError::NonPositiveDimension { field: "width" });
        }
        if height == 0 {
            return Err(FractalDomainError::NonPositiveDimension { field: "height" });
        }

        Ok(Self { width, height })
    }

    pub fn aspect_ratio(self) -> f64 {
        f64::from(self.width) / f64::from(self.height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FractalMode {
    Mandelbrot,
    Julia,
}

impl FractalMode {
    pub fn toggled(self) -> Self {
        match self {
            Self::Mandelbrot => Self::Julia,
            Self::Julia => Self::Mandelbrot,
        }
    }
}

impl fmt::Display for FractalMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mandelbrot => f.write_str("Mandelbrot"),
            Self::Julia => f.write_str("Julia"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ZoomDirection {
    In,
    Out,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JuliaComponent {
    Real,
    Imaginary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignedStep {
    Decrease,
    Increase,
}

impl SignedStep {
    fn sign(self) -> f64 {
        match self {
            Self::Decrease => -1.0,
            Self::Increase => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JuliaEditStepSize {
    Fine,
    Large,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FractalRenderMode {
    Mandelbrot,
    Julia { c: ComplexPoint },
}

impl FractalRenderMode {
    pub fn quadratic_orbit_for_point(self, point: ComplexPoint) -> QuadraticOrbit {
        match self {
            Self::Mandelbrot => QuadraticOrbit::mandelbrot(point),
            Self::Julia { c } => QuadraticOrbit::julia(point, c),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuadraticOrbit {
    pub z0: ComplexPoint,
    pub c: ComplexPoint,
}

impl QuadraticOrbit {
    pub const FORMULA: &'static str = QUADRATIC_FORMULA;

    pub fn mandelbrot(point: ComplexPoint) -> Self {
        Self {
            z0: ComplexPoint::ZERO,
            c: point,
        }
    }

    pub fn julia(point: ComplexPoint, c: ComplexPoint) -> Self {
        Self { z0: point, c }
    }

    pub fn next_z(z: ComplexPoint, c: ComplexPoint) -> ComplexPoint {
        z.square_plus(c)
    }

    pub fn first_step(self) -> ComplexPoint {
        Self::next_z(self.z0, self.c)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FractalState {
    mode: FractalMode,
    viewport: Viewport,
    julia_parameter: ComplexPoint,
}

impl FractalState {
    pub fn standard_mandelbrot() -> Self {
        Self {
            mode: FractalMode::Mandelbrot,
            viewport: Viewport::standard_mandelbrot(),
            julia_parameter: DEFAULT_JULIA_PARAMETER,
        }
    }

    pub fn mode(&self) -> FractalMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: FractalMode) {
        self.mode = mode;
    }

    pub fn toggle_mode(&mut self) -> FractalMode {
        self.mode = self.mode.toggled();
        self.mode
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    pub fn viewport_mut(&mut self) -> &mut Viewport {
        &mut self.viewport
    }

    pub fn center(&self) -> ComplexPoint {
        self.viewport.center()
    }

    pub fn zoom_scale(&self) -> f64 {
        self.viewport.zoom()
    }

    pub fn julia_parameter(&self) -> ComplexPoint {
        self.julia_parameter
    }

    pub fn set_julia_parameter(&mut self, c: ComplexPoint) {
        self.julia_parameter = c;
    }

    pub fn render_mode(&self) -> FractalRenderMode {
        match self.mode {
            FractalMode::Mandelbrot => FractalRenderMode::Mandelbrot,
            FractalMode::Julia => FractalRenderMode::Julia {
                c: self.julia_parameter,
            },
        }
    }

    pub fn pan_step(&self) -> f64 {
        self.viewport.pan_step()
    }

    pub fn julia_edit_step(&self, size: JuliaEditStepSize) -> f64 {
        self.viewport.julia_edit_step(size)
    }

    pub fn pan(&mut self, direction: PanDirection) {
        self.viewport.pan(direction);
    }

    pub fn pan_by_steps(
        &mut self,
        direction: PanDirection,
        steps: f64,
    ) -> Result<(), FractalDomainError> {
        validate_positive_finite("pan_steps", steps)?;
        self.viewport.pan_by(direction, self.pan_step() * steps)
    }

    pub fn zoom_by(&mut self, factor: f64) -> Result<(), FractalDomainError> {
        self.viewport.zoom_by(factor)
    }

    pub fn zoom(&mut self, direction: ZoomDirection) {
        match direction {
            ZoomDirection::In => self.viewport.zoom_in(),
            ZoomDirection::Out => self.viewport.zoom_out(),
        }
    }

    pub fn zoom_by_steps(
        &mut self,
        direction: ZoomDirection,
        steps: f64,
    ) -> Result<(), FractalDomainError> {
        validate_positive_finite("zoom_steps", steps)?;
        let factor = ZOOM_STEP_FACTOR.powf(steps);
        match direction {
            ZoomDirection::In => self.viewport.zoom_by(factor),
            ZoomDirection::Out => self.viewport.zoom_by(1.0 / factor),
        }
    }

    pub fn adjust_julia_parameter(
        &mut self,
        component: JuliaComponent,
        direction: SignedStep,
        size: JuliaEditStepSize,
    ) {
        self.adjust_julia_parameter_by(component, direction, self.julia_edit_step(size))
            .expect("Julia edit steps are positive and finite");
    }

    pub fn adjust_julia_parameter_by_steps(
        &mut self,
        component: JuliaComponent,
        direction: SignedStep,
        size: JuliaEditStepSize,
        steps: f64,
    ) -> Result<(), FractalDomainError> {
        validate_positive_finite("julia_edit_steps", steps)?;
        self.adjust_julia_parameter_by(component, direction, self.julia_edit_step(size) * steps)
    }

    pub fn adjust_julia_parameter_by(
        &mut self,
        component: JuliaComponent,
        direction: SignedStep,
        amount: f64,
    ) -> Result<(), FractalDomainError> {
        validate_positive_finite("julia_edit_amount", amount)?;
        let delta = direction.sign() * amount;
        match component {
            JuliaComponent::Real => {
                self.julia_parameter.re += delta;
            }
            JuliaComponent::Imaginary => {
                self.julia_parameter.im += delta;
            }
        }
        Ok(())
    }

    pub fn derive_julia_from_center(&mut self) {
        self.julia_parameter = self.viewport.center();
        self.mode = FractalMode::Julia;
    }

    pub fn snapshot(&self) -> FractalSnapshot {
        FractalSnapshot {
            mode: self.mode,
            viewport: self.viewport,
            julia_parameter: self.julia_parameter,
            render_mode: self.render_mode(),
        }
    }
}

impl Default for FractalState {
    fn default() -> Self {
        Self::standard_mandelbrot()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FractalSnapshot {
    pub mode: FractalMode,
    pub viewport: Viewport,
    pub julia_parameter: ComplexPoint,
    pub render_mode: FractalRenderMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FractalExplorerState {
    fractal: FractalState,
    palette: Palette,
}

impl FractalExplorerState {
    pub fn new(fractal: FractalState, palette: Palette) -> Self {
        Self { fractal, palette }
    }

    pub fn with_palette_seed(seed: PaletteSeed) -> Self {
        Self {
            fractal: FractalState::default(),
            palette: Palette::from_seed(seed),
        }
    }

    pub fn fractal(&self) -> &FractalState {
        &self.fractal
    }

    pub fn fractal_mut(&mut self) -> &mut FractalState {
        &mut self.fractal
    }

    pub fn palette(&self) -> &Palette {
        &self.palette
    }

    pub fn regenerate_palette(&mut self) {
        self.palette = Palette::random();
    }

    pub fn regenerate_palette_from_seed(&mut self, seed: PaletteSeed) {
        self.palette = Palette::from_seed(seed);
    }

    pub fn derive_julia_from_mandelbrot_center(&mut self) {
        self.fractal.derive_julia_from_center();
    }

    pub fn snapshot(&self) -> FractalExplorerSnapshot {
        FractalExplorerSnapshot {
            fractal: self.fractal.snapshot(),
            palette: self.palette.snapshot(),
        }
    }
}

impl Default for FractalExplorerState {
    fn default() -> Self {
        Self {
            fractal: FractalState::default(),
            palette: Palette::random(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FractalExplorerSnapshot {
    pub fractal: FractalSnapshot,
    pub palette: PaletteSnapshot,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum FractalDomainError {
    #[error("{field} must be greater than zero")]
    NonPositiveDimension { field: &'static str },

    #[error("{field} must be finite and greater than zero")]
    NonPositiveFinite { field: &'static str },
}

fn validate_positive_finite(field: &'static str, value: f64) -> Result<(), FractalDomainError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(FractalDomainError::NonPositiveFinite { field });
    }

    Ok(())
}
