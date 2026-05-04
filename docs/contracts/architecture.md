# Architecture Contract

This contract is the foundation-owned source of truth for component boundaries in the `fractals` Rust package. Later tasks should read the narrow contracts listed for their component, keep edits inside their owned paths, and preserve the source requirements from `IDEA.md` and `PRD.md`.

## Product Invariants

- Build a desktop-only Mandelbrot and Julia fractal explorer for creating PNG desktop backgrounds.
- Target system: Arch Linux, Hyprland, NVIDIA GPU. Optimize for this target rather than general cross-platform support.
- Preferred stack: Rust, `wgpu` for GPU rendering, and `winit` for the native desktop window/event loop on Wayland/Hyprland.
- The app is fully operable by keyboard. Mouse, touchpad, touchscreen, drag, wheel, and mobile interaction are non-goals for v1.
- The app starts in a normal window for testing. Fullscreen is available by keyboard and must not be the startup default.
- The default interface is immersive and minimal, with the fractal view as the primary visual focus.
- Startup state is Mandelbrot mode, the standard full Mandelbrot view, and a random color palette.
- Mandelbrot and Julia rendering are limited to the classic `z^2 + c` formula. Alternate formulas, 3D fractals, video export, and animation export are non-goals.
- No state is persisted between launches. Saved presets, undo/redo history, export history, share links, copyable parameter strings, manual palette editing, accounts, cloud sync, and network features are non-goals.
- The app must never automatically set an exported PNG as the desktop wallpaper.

## Fractal Contract

- Mandelbrot mode renders `z = z^2 + c` with `z0 = 0` and `c` from the complex-plane point for each pixel.
- Julia mode renders `z = z^2 + c` with `z0` from the complex-plane point for each pixel and `c` from the current Julia parameter.
- CPU-side viewport and parameter state use normal double-precision coordinates for v1. GPU-side rendering should use normal GPU double precision where practical on the target stack; if impractical, the renderer contract must document the actual precision strategy without introducing deep-zoom requirements.
- The current Mandelbrot viewport center can become the Julia parameter `c`, and that action switches to Julia mode.
- Julia edit mode adjusts real and imaginary components from the keyboard. Step size should scale with zoom.
- Pan and zoom step sizes may scale with zoom so navigation remains useful at different magnifications.
- Zoom is centered on the current viewport center.
- Palette generation is randomized at app launch and can be regenerated from the keyboard. The active palette must have a seed or equivalent identifier for details overlay and export capture.

## Input Contract

Every required control is keyboard driven:

| Key | Required behavior |
| --- | --- |
| `W` | Pan up |
| `A` | Pan left |
| `S` | Pan down |
| `D` | Pan right |
| `J` | Zoom in |
| `K` | Zoom out |
| `Tab` | Toggle Mandelbrot/Julia mode |
| `C` | In Mandelbrot mode, set Julia `c` from current Mandelbrot center and switch to Julia mode |
| `E` | Toggle Julia parameter edit mode |
| `Left` / `Right` | In Julia edit mode, decrease/increase Julia real component |
| `Down` / `Up` | In Julia edit mode, decrease/increase Julia imaginary component |
| `Shift + Arrow` | In Julia edit mode, use the larger component adjustment step |
| `R` | Generate a new random color palette |
| `P` | Request PNG export of the current fractal view |
| `I` | Toggle details overlay |
| `H` or `?` | Toggle help overlay |
| `F` | Toggle fullscreen |
| `Esc` | Close active overlay or Julia edit mode; if neither is active and fullscreen, leave fullscreen; otherwise no required action in normal non-fullscreen operation |
| `Q` | Quit |

The action model must not require pointer input. It must not introduce remapping, persistence, presets, history, alternate formulas, wallpaper setting, or network behavior.

## Quality And Configuration Contract

- Runtime quality configuration uses command-line flags parsed into `src/config.rs` defaults.
- Settings are runtime-only and are not persisted.
- Config must include separate live and export iteration counts.
- Config must include adaptive quality thresholds for active movement and idle refinement so live interaction can target 60 FPS where practical.
- Config must leave room for optional supersampling or antialiasing settings when implemented, especially for export quality.
- Config must include optional explicit export width and height. When absent, export dimensions default to the active monitor physical pixel dimensions.
- Live rendering may use lower quality during active pan, zoom, or Julia parameter edits, then refine after input stops.
- Export quality is configurable separately and should be higher quality than the interactive preview when practical.
- Details overlay consumers need the current live iteration count, export iteration count, current render resolution, export resolution policy, and adaptive movement or idle state.

## Window And Monitor Contract

- The application opens a normal desktop window by default.
- Fullscreen is available with `F`; `Esc` leaves fullscreen only after overlay and Julia edit mode priorities are handled.
- The window layer owns the winit event loop, wgpu surface integration, keyboard event routing, redraw scheduling, and quit behavior.
- The active monitor for export is the monitor containing the focused app window when export is requested.
- On Hyprland systems with monitor scaling, monitor dimensions used for default export must be physical pixels, not scaled logical size and not current window size.
- Monitor integration may use `winit::monitor::MonitorHandle` and, where needed for Hyprland validation, a `hyprctl` cross-check in verification or target-only code.
- GPU, adapter, surface, or renderer initialization failures should be shown clearly enough to diagnose the target-machine problem.

## Rendering Contract

- Rendering is GPU-accelerated with `wgpu` where it improves speed.
- Live interaction targets 60 FPS where practical on the target system.
- The renderer accepts a single render request shape for Mandelbrot and Julia, including mode, viewport, Julia parameter, palette identity, target dimensions, and quality settings.
- Export render requests may use higher iteration counts, supersampling, antialiasing, or equivalent improvements when practical.
- Arbitrary export aspect ratios preserve viewport center and fill requested pixel dimensions by recalculating complex-plane extents. Do not letterbox and do not stretch pixels.
- Offscreen render smoke tooling must support deterministic fixed-seed renders, nonblank assertions, and repeatable artifact output without a live display when possible.

## Export Contract

- Export format is PNG.
- Default destination is `~/Pictures`.
- Default filename format is timestamp-based.
- Default resolution is the active monitor physical pixel resolution.
- Explicit configured export width and height override the active-monitor default and may be any practical arbitrary resolution.
- Export captures the current fractal mode, viewport, Julia parameters, and color palette identity.
- Exported PNGs contain only fractal pixels. They must exclude help overlays, details overlays, status messages, export errors, and initialization error text.
- Successful export does not require an on-screen confirmation.
- Export failures must be shown in-app through the existing status/error surface.
- Export must never set the exported image as the wallpaper.

## Overlay Contract

- Default UI remains minimal over the fractal view.
- Help overlay lists every supported keyboard control in the input contract.
- Details overlay shows current fractal mode, center X coordinate, center Y coordinate, zoom scale, iteration count, Julia parameter real component, Julia parameter imaginary component, palette seed or equivalent identifier, current render resolution, and export resolution.
- Overlay text must be readable against varied fractal backgrounds with legible sizing and sufficient contrast.
- Initialization and export errors must be displayable in-app. Non-critical status messages should not interrupt exploration.

## Public Module Registry

The bootstrapped `src/lib.rs` reserves the public namespaces `app`, `config`, `fractal`, `palette`, `quality`, `renderer`, `ui`, `export`, and `verification`. These placeholders make the initial crate buildable without taking ownership of later component source files.

When a later component replaces its placeholder with real file-backed modules, the expected edit is limited to the corresponding declaration in `src/lib.rs` and must be recorded in that task's notes because the plan does not assign `src/lib.rs` to later components. The intended backing paths are:

| Public namespace | Intended implementation ownership |
| --- | --- |
| `fractals::app` | `src/app/**` across interaction, windowing, and export-controller tasks |
| `fractals::config` | `src/config.rs` |
| `fractals::fractal` | `src/fractal/**` |
| `fractals::palette` | `src/palette/**` |
| `fractals::quality` | `src/quality/**` |
| `fractals::renderer` | `src/render/**` |
| `fractals::ui` | `src/ui/**` |
| `fractals::export` | `src/export/**` |
| `fractals::verification` | `src/bin/fractals-*-smoke.rs`, `scripts/**`, and integration fixtures |

## Component Boundary Matrix

### Project Foundation

- Owned paths: `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.gitignore`, `src/lib.rs`, `docs/contracts/architecture.md`.
- Public interface: crate metadata, dependency families, pinned Rust toolchain, public module namespace reservation, and this architecture contract.
- Provides contract: `docs/contracts/architecture.md`.
- Integration checkpoint: `cargo fmt --check` and `cargo check`.
- Narrow read context for future agents: future tasks should read this contract first, then only the contracts and source paths listed by their own task metadata.

### Application Configuration And Quality Policy

- Owned paths: `src/config.rs`, `src/quality/**`, `tests/config_*.rs`, `tests/quality_*.rs`, `docs/contracts/app-config.md`.
- Public interfaces to define: CLI parser, `RuntimeConfig`, `QualityConfig`, `ExportResolutionPolicy`, deterministic smoke seed config, adaptive quality state, and display/export instrumentation values.
- Shared contracts consumed: architecture.
- Shared contracts provided: app-config.
- Integration checkpoints: config/default parsing tests, quality-policy tests, clippy, and later adaptive-quality performance tests.
- Minimum read context: this contract plus `src/lib.rs`; do not read renderer/window/export internals until their contracts exist.

### Fractal Domain And Palette

- Owned paths: `src/fractal/**`, `src/palette/**`, `tests/fractal_*.rs`, `tests/palette_*.rs`, `docs/contracts/fractal-domain.md`.
- Public interfaces to define: fractal mode, viewport, zoom scale, Julia parameter, Julia edit step policy, palette seed/identifier, deterministic palette generation, and state snapshots needed by renderer/export/overlays.
- Shared contracts consumed: architecture and app-config.
- Shared contracts provided: fractal-domain.
- Integration checkpoints: pure unit tests for startup state, mode switching, `C` Julia derivation, zoom-scaled pan/edit steps, and deterministic palette output.
- Minimum read context: architecture, app-config, `src/config.rs`, and `src/quality/**`.

### Keyboard Interaction And App State

- Owned paths: `src/app/mod.rs`, `src/app/input.rs`, `src/app/state.rs`, `src/app/status.rs`, `tests/input_*.rs`, `tests/state_*.rs`, `docs/contracts/interaction.md`.
- Public interfaces to define: key-to-action mapping, app state transition model, command requests for export/fullscreen/quit, overlay/edit-mode state, and status/error data consumed by overlays and runtime.
- Shared contracts consumed: architecture, app-config, fractal-domain.
- Shared contracts provided: interaction.
- Integration checkpoints: unit tests for every keybinding, `Esc` priority, export request emission, fullscreen request emission, status/error shape, and absence of pointer-required behavior.
- Minimum read context: architecture, app-config, fractal-domain, `src/fractal/**`, `src/palette/**`, and `src/quality/**`.

### GPU Fractal Renderer

- Owned paths: `src/render/**`, `src/bin/fractals-render-smoke.rs`, `shaders/**`, `tests/render_*.rs`, `docs/contracts/rendering.md`.
- Public interfaces to define: `RenderRequest`, render target dimensions, render quality selection, palette input, precision strategy, offscreen image output, deterministic smoke CLI, and render instrumentation.
- Shared contracts consumed: architecture, app-config, fractal-domain.
- Shared contracts provided: rendering.
- Integration checkpoints: render-request tests, deterministic offscreen Mandelbrot and Julia smoke artifacts, nonblank checks, precision strategy documentation, and clippy.
- Minimum read context: architecture, app-config, fractal-domain, `src/config.rs`, `src/fractal/**`, `src/palette/**`, and `src/quality/**`.

### Renderer Precision Follow-Up

- Owned paths when triggered: `src/render/precision.rs`, `src/render/precision/**`, `shaders/precision.wgsl`, `tests/render_precision_*.rs`.
- Public interfaces to define when triggered: centralized coordinate conversion and shader precision helpers behind the rendering contract.
- Shared contracts consumed: rendering and fractal-domain.
- Shared contracts provided: none.
- Integration checkpoint: only run if the renderer records broad precision-abstraction risk; otherwise record no-op notes without source churn.
- Minimum read context: rendering contract, fractal-domain contract, `src/render/**`, and `shaders/**`.

### Desktop Window And Runtime

- Owned paths: `src/main.rs`, `src/app/window.rs`, `src/app/runtime.rs`, `src/app/monitor.rs`, `src/bin/fractals-window-smoke.rs`, `tests/window_*.rs`, `tests/monitor_*.rs`, `docs/contracts/windowing.md`.
- Public interfaces to define: runtime startup, normal-window creation, fullscreen state hook, event loop, keyboard event adapter, redraw scheduling, focused-window monitor resolution lookup, initialization error reporting, and export command hook.
- Shared contracts consumed: architecture, app-config, fractal-domain, interaction, rendering.
- Shared contracts provided: windowing.
- Integration checkpoints: normal startup smoke, simulated keyboard sequence smoke, monitor physical-pixel tests, fullscreen/Esc tests, and target Hyprland prerequisite gating.
- Minimum read context: listed contracts, `src/app/input.rs`, `src/app/state.rs`, `src/app/status.rs`, and `src/render/**`.

### Overlays UI

- Owned paths: `src/ui/**`, `src/bin/fractals-ui-smoke.rs`, `tests/overlay_*.rs`, `docs/contracts/overlays.md`.
- Public interfaces to define: help overlay model, details overlay model, status/error presentation data, overlay render request, text readability instrumentation, and deterministic overlay smoke CLI.
- Shared contracts consumed: architecture, app-config, fractal-domain, interaction, rendering, windowing.
- Shared contracts provided: overlays.
- Integration checkpoints: help text completeness, details field completeness, contrast/readability checks, overlay screenshot artifacts, and export-success non-confirmation behavior.
- Minimum read context: listed contracts plus `src/app/state.rs`, `src/app/status.rs`, and `src/app/window.rs`.

### Adaptive Quality Integration

- Owned paths: `src/quality/**`, `tests/quality_*.rs`.
- Public interfaces to extend: adaptive scheduler and instrumentation already established by app-config and rendering contracts.
- Shared contracts consumed: app-config, rendering, overlays.
- Shared contracts provided: none.
- Integration checkpoints: movement/idle transitions, benchmark smoke evidence, details overlay instrumentation values, and no hard off-target 60 FPS gate.
- Minimum read context: app-config, rendering, overlays, `src/quality/**`, `src/render/**`, and `src/ui/**`.

### Adaptive Quality Stabilization Follow-Up

- Owned paths when triggered: `src/quality/scheduler.rs`, `src/quality/adaptive.rs`, `tests/quality_integration_*.rs`.
- Public interfaces to define when triggered: a shared adaptive scheduling abstraction consumed by renderer and overlays.
- Shared contracts consumed: app-config, rendering, windowing, overlays.
- Shared contracts provided: none.
- Integration checkpoint: only run if the interactive checkpoint records structural scheduling or coupling risk; otherwise record no-op notes.
- Minimum read context: listed contracts, `src/quality/**`, and `src/render/**`.

### Export Pipeline

- Owned paths: `src/export/**`, `src/app/export_controller.rs`, `src/bin/fractals-export-smoke.rs`, `tests/export_*.rs`, `tests/fixtures/export/**`, `docs/contracts/export.md`.
- Public interfaces to define: `ExportRequest`, `ExportController`, destination resolver, timestamp filename builder, active-monitor/default resolution resolver, explicit dimension override, render-to-PNG flow, export error type, and deterministic export smoke CLI.
- Shared contracts consumed: architecture, app-config, fractal-domain, interaction, rendering, windowing, overlays.
- Shared contracts provided: export.
- Integration checkpoints: destination tests using temporary paths, Hyprland monitor-scaling fixtures, arbitrary dimensions, fractal-only pixel-purity checks, error propagation shape, and no wallpaper-setting checks.
- Minimum read context: listed contracts plus `src/app/monitor.rs`, `src/app/status.rs`, and `src/render/**`.

### Export Runtime Integration

- Owned paths: `src/app/runtime.rs`, `tests/window_export_*.rs`.
- Public interfaces to wire: runtime handling of the `P` command into export controller with current app state, focused monitor physical dimensions, and quality/export config.
- Shared contracts consumed: interaction, windowing, overlays, export.
- Shared contracts provided: none.
- Integration checkpoints: simulated `P` key dispatch, temporary export destination, forced failure error propagation, and no edits to input bindings, overlay rendering, renderer internals, or export implementation unless owner contracts change.
- Minimum read context: listed contracts plus `src/app/runtime.rs`, `src/app/monitor.rs`, `src/app/status.rs`, and `src/app/export_controller.rs`.

### Verification

- Owned paths: `scripts/**`, `tests/integration_*.rs`, `tests/fixtures/integration/**`, `docs/contracts/verification.md`.
- Public interfaces to define: full verification script, target Hyprland verification script, artifact paths, blocker artifact semantics, no-orphan-test checks, static non-goal checks, and smoke command orchestration.
- Shared contracts consumed: all contracts.
- Shared contracts provided: verification.
- Integration checkpoints: full regression script, target-only Hyprland/NVIDIA prerequisite gate, deterministic render/export artifacts, overlay contrast artifacts, export pixel-purity artifacts, no wallpaper-setting static check, and final release checkpoint.
- Minimum read context: all contracts, `src/bin/**`, `tests/**`, and `scripts/**` after those paths exist.

## Verification-Facing Binaries

The following binary names are reserved for deterministic, scriptable evidence:

- `fractals-render-smoke`: offscreen Mandelbrot/Julia rendering, deterministic fixed-seed output, nonblank assertions, optional frame timing.
- `fractals-window-smoke`: normal startup or headless-safe event-loop simulation, key sequence simulation, monitor artifact output.
- `fractals-ui-smoke`: help/details/status/error overlay rendering, expected text assertions, contrast checks, screenshot artifacts.
- `fractals-export-smoke`: PNG export smoke for fixed fractal state, arbitrary dimensions, deterministic output, fractal-only purity assertions.

Smoke binaries should accept explicit dimensions, seeds, modes, iteration counts, output paths under `.vibedrive/artifacts`, and assertion flags. They must fail with clear messages or record explicit environmental blockers rather than hanging when target prerequisites are unavailable.

## Dependency Baseline

The foundation manifest intentionally declares the expected dependency families up front so later tasks do not need manifest ownership:

- Rendering: `wgpu`, `bytemuck`, `glam`, `pollster`.
- Windowing: `winit` with Wayland/raw-window-handle features for Hyprland.
- PNG/image output: `image`, `png`.
- Runtime configuration and deterministic smoke CLIs: `clap`, `serde`, `serde_json`, `toml`, `sha2`, `hex`, `assert_cmd`, `predicates`, `tempfile`.
- Random palettes: `rand`, `rand_chacha`.
- Errors, tracing, paths, timestamps: `anyhow`, `thiserror`, `tracing`, `tracing-subscriber`, `directories`, `time`.

Feature choices are target-biased: `wgpu` is configured for Vulkan/WGSL plus noop support for smoke tooling, and `winit` is configured for Wayland/Hyprland rather than broad platform defaults.
