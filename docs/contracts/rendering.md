# Rendering Contract

This contract is provided by the `fractal-renderer` component.

## Public Request

- `fractals::renderer::RenderRequest` is the single public render request shape for Mandelbrot and Julia rendering.
- A request contains render purpose, `FractalRenderMode`, viewport, Julia parameter, palette snapshot and seed, target pixel dimensions, iteration count, and sampling settings.
- `RenderRequest::live` consumes `FractalExplorerSnapshot` plus `QualitySnapshot` and uses current live dimensions and current live iteration count.
- `RenderRequest::export` consumes `FractalExplorerSnapshot`, explicit resolved export dimensions, and `QualityConfig`; it uses export iterations and export sampling settings.
- Rendered images contain only fractal pixels. Overlay, status, and error text are outside this component.

## Aspect Ratio

- Target dimensions are always filled exactly. The renderer does not letterbox and does not stretch pixels.
- The viewport center and current horizontal complex-plane width are preserved.
- The vertical complex-plane extent is recalculated from `target_width / target_height`, so arbitrary export aspect ratios change the visible imaginary range while keeping the center fixed.

## Palette

- `PaletteSnapshot::seed` is preserved in `RenderedImage::palette_seed` and render instrumentation.
- Escape colors are sampled from the generated palette stops. Different seeds are expected to change pixel output for the same fractal request.
- Interior points use the palette interior color.

## Quality And Sampling

- Live requests use `QualitySnapshot::current_live_iterations` and no supersampling.
- Export requests use `QualityConfig::export_iterations` and `QualityConfig::export_sampling`.
  App-triggered export keeps the captured live iteration count as the palette color scale so higher export escape iterations do not shift the visible color scheme.
- `AntialiasingMode::Box` uses at least a 2x box downsample. `export_supersampling > 1` renders at the requested multiple and downsamples to the requested output dimensions.

## GPU And Precision

- The primary implementation is an offscreen `wgpu` compute renderer targeting Vulkan without a display server.
- CPU-side viewport and aspect-ratio calculations remain `f64`.
- On adapters that advertise `wgpu::Features::SHADER_F64`, the renderer requests that feature and uses WGSL `f64` coordinates in the compute shader.
- If `SHADER_F64` is unavailable, the GPU path uses WGSL `f32` coordinates converted from CPU `f64` extents. This preserves GPU acceleration but limits useful coordinate precision to normal single-precision exploration, not deep zoom.
- The deterministic CPU `f64` renderer is a smoke/adapter-unavailable fallback, not the live rendering strategy.
- No double-single emulation, precision shim, or broad precision abstraction was added in this phase. The precision follow-up task is not triggered by this implementation; trigger `address-render-precision-tech-debt-if-needed` if future target validation shows Vulkan `SHADER_F64` is unavailable or too slow for the required zoom range and a double-single shader layer is needed.

## Smoke Harness

- `fractals-render-smoke` renders Mandelbrot or Julia PNGs offscreen without a display server.
- The smoke harness accepts fixed dimensions, fixed palette seed, fixed iteration count, backend selection, nonblank assertion, and same-input repeat comparison.
- `RendererBackend::Auto` tries the Vulkan GPU renderer first and falls back to deterministic CPU rendering only when GPU adapter/device initialization is unavailable.
