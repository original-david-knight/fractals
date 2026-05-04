# Windowing Contract

This contract is provided by the `desktop-window` component. It narrows the architecture, interaction, and rendering contracts for the native desktop shell.

## Runtime Scope

- The default app binary starts a normal decorated desktop window. Fullscreen is never the startup default.
- The window layer owns `winit` event-loop startup, window creation, `wgpu` surface/device initialization, surface resize handling, redraw requests, keyboard adaptation, fullscreen requests, and quit requests.
- Pointer, drag, wheel, touch, mobile, remapping, persistence, export writing, and wallpaper integration remain outside this component.

## Rendering Surface

- Live window rendering initializes a Vulkan `wgpu` surface for the `winit` window and presents a fullscreen fractal preview as the primary visual.
- The live surface renderer consumes `fractals::renderer::RenderRequest::live`, so Mandelbrot/Julia mode, viewport, Julia parameter, palette identity, render resolution, and live iteration count come from the shared state and rendering request shape.
- CPU-side viewport state remains `f64`; live surface shader parameters are converted to `f32` for presentation. The offscreen/export renderer remains the source of higher-quality render behavior.
- Resize and scale-factor events update `QualityState::current_render_resolution` using physical pixel dimensions.

## Keyboard And Commands

- `winit` keyboard events are adapted into `KeyboardInput` and routed through `AppState`; window code does not duplicate the interaction transition model.
- `F` applies the emitted `SetFullscreen` command to `Window::set_fullscreen`.
- `Esc` behavior is inherited from the interaction model: active overlay, then Julia edit mode, then fullscreen, then no-op.
- `Q` exits the event loop.
- `P` invokes a runtime command hook with the captured `ExportRequest` and monitor context. The hook is intentionally export-code-free so the export pipeline can be attached later.

## Monitor Resolution

- Current render resolution is the `winit` window inner size in physical pixels.
- Export monitor candidates are exposed as:
  - `Window::current_monitor()` converted from `winit::monitor::MonitorHandle::size()`.
  - the available monitor containing the focused window center when window position is available.
  - the focused Hyprland monitor from `hyprctl -j monitors` when available.
- All monitor dimensions are physical pixels. `MonitorHandle::scale_factor()` and Hyprland `scale` are recorded for cross-checking, not multiplied into export dimensions.
- Active monitor selection prefers `current_monitor`, then window-center match, then focused Hyprland monitor, then the first available monitor.

## Initialization Errors

- Window creation, surface creation, adapter selection, device request, empty surface capabilities, invalid surface dimensions, live render request failures, and surface texture validation failures produce typed errors with adapter/backend or surface-size context where available.
- Startup failures are also recorded in `AppStatus::initialization_error` before the event loop exits.

## Smoke Harness

- `fractals-window-smoke --target headless` simulates keyboard sequences without a live display and emits deterministic JSON evidence.
- The default sequence covers `Tab`, `C`, `E`, `Arrow`, `R`, `F`, `Esc`, `I`, `H`, and `Q`.
- `--target window` is prerequisite-gated and emits a skipped JSON artifact instead of hanging automation when a live interactive display run is not appropriate.
