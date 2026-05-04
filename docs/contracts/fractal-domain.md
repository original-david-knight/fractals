# Fractal Domain Contract

This contract is provided by the `fractal-core` component. It narrows the architecture and app-config contracts for pure Mandelbrot, Julia, viewport, and palette state.

## Scope

- The domain layer is pure Rust data and calculation code under `src/fractal/**` and `src/palette/**`.
- It must not depend on windowing, GPU, renderer, export controller, overlay UI, persistence, network, or desktop APIs.
- CPU-side fractal coordinates use `f64` for normal double-precision viewport and Julia parameter state.
- The only supported fractal formula for v1 is the classic quadratic formula `z^2 + c`.

## Startup State

- `FractalExplorerState::default()` starts in `FractalMode::Mandelbrot`.
- The startup viewport is the standard full Mandelbrot view: center `(-0.75, 0.0)`, zoom `1.0`, and horizontal complex-plane width `3.5`, corresponding to the canonical real range `[-2.5, 1.0]` before target-aspect height adjustment.
- Startup palette generation creates a random `PaletteSeed` and derives the active palette from that seed.
- `FractalExplorerState::with_palette_seed(seed)` is the deterministic constructor for smoke tests and repeatable artifacts.

## Mandelbrot And Julia Formula Mapping

- `FractalRenderMode::Mandelbrot` maps each complex-plane sample point to `QuadraticOrbit { z0: 0 + 0i, c: point }`.
- `FractalRenderMode::Julia { c }` maps each complex-plane sample point to `QuadraticOrbit { z0: point, c }`.
- `QuadraticOrbit::next_z(z, c)` is the explicit `z^2 + c` step shared by future renderers.
- `Viewport::complex_at_pixel` samples at pixel centers and maps screen Y downward to negative imaginary movement, so panning up increases the imaginary center.

## Viewport Navigation

- `Viewport` stores center, zoom scale, and base plane width.
- `plane_width = base_plane_width / zoom`.
- Zooming is centered on the current viewport center; `zoom_by`, `zoom_in`, and `zoom_out` change only the zoom scale.
- Pan step size is `10%` of the current plane width, so panning becomes finer as zoom increases.
- Julia parameter fine edit step size is `0.25%` of the current plane width. The large edit step is `10x` the fine step.

## Mode And Julia Parameter State

- `FractalState` stores current mode, viewport, and Julia parameter.
- Toggling mode changes only the active mode and keeps viewport, Julia parameter, and palette state unchanged.
- Deriving Julia from Mandelbrot center sets the Julia parameter `c` to the current viewport center and switches to Julia mode.
- The derive action preserves viewport and palette data needed by later renderer, export, and overlay consumers.

## Palette State

- `PaletteSeed` is the palette identity shown by overlays and captured by export state.
- `Palette::from_seed(seed)` deterministically produces the same palette stops for the same seed.
- `Palette::random()` creates a new generated seed and derives a palette from it.
- A palette snapshot includes the seed, interior color, and generated escape-color stops.

## Public Snapshots

- `FractalSnapshot` exposes mode, viewport, Julia parameter, and render mode.
- `PaletteSnapshot` exposes palette seed and generated colors.
- `FractalExplorerSnapshot` combines fractal and palette snapshots for later app, renderer, export, and overlay integration.
