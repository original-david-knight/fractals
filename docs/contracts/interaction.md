# Interaction Contract

This contract is provided by the `interaction-state` component. It narrows the architecture, app-config, and fractal-domain contracts for pure keyboard input, shared app state, command requests, overlays, fullscreen intent, and status data.

## Scope

- The interaction layer is pure Rust data under `src/app/input.rs`, `src/app/state.rs`, and `src/app/status.rs`.
- It does not depend on `winit`, `wgpu`, a live window, a display server, pointer input, touch input, persistence, network access, accounts, presets, undo/history, alternate formulas, video export, or wallpaper behavior.
- Runtime/window code adapts platform keyboard events into `KeyboardInput` and applies the resulting `KeyboardAction` to `AppState`.

## Keyboard Input

Every required control maps to a named `KeyboardAction`:

| Key | Action |
| --- | --- |
| `W` | `pan_up` |
| `A` | `pan_left` |
| `S` | `pan_down` |
| `D` | `pan_right` |
| `J` | `zoom_in` |
| `K` | `zoom_out` |
| `Tab` | `toggle_fractal_mode` |
| `C` | `derive_julia_from_mandelbrot_center` |
| `E` | `toggle_julia_edit_mode` |
| `Left` / `Right` | `adjust_julia_real_decrease_fine` / `adjust_julia_real_increase_fine` |
| `Down` / `Up` | `adjust_julia_imaginary_decrease_fine` / `adjust_julia_imaginary_increase_fine` |
| `Shift + Arrow` | The same Julia component action with the `large` step name |
| `R` | `regenerate_palette` |
| `P` | `request_export` |
| `I` | `toggle_details_overlay` |
| `H` or `?` | `toggle_help_overlay` |
| `F` | `toggle_fullscreen` |
| `Esc` | `dismiss_or_leave` |
| `Q` | `request_quit` |

Character matching is ASCII case-insensitive. Unsupported keys return no action. Shift only changes Arrow-key Julia edit step size.

## State Transitions

- Pan and zoom actions mutate the fractal viewport through the domain layer and mark quality state as active movement.
- `Tab` toggles Mandelbrot/Julia mode while preserving viewport, Julia parameter, and palette state.
- `C` derives the Julia parameter from the current Mandelbrot center and switches to Julia mode only while currently in Mandelbrot mode.
- `E` toggles Julia parameter edit mode.
- Arrow actions mutate the Julia parameter only while Julia edit mode is active. Fine and large step sizes are provided by the fractal domain and scale with zoom.
- `R` regenerates the palette. Tests and deterministic smoke code may provide a fixed `PaletteSeed` through `ActionContext`; runtime use may generate a fresh seed.
- Overlay toggles are independent. The most recently shown overlay is active for `Esc`.

## Commands

Actions that require external systems emit commands instead of owning those systems:

- `P` emits `AppCommand::RequestExport(ExportRequest)`.
- `F` emits `AppCommand::SetFullscreen(FullscreenRequest { active })` and updates the tracked fullscreen intent.
- `Q` emits `AppCommand::RequestQuit(QuitRequest)`.

`ExportRequest` captures the current `FractalExplorerSnapshot` and `QualitySnapshot`, including fractal mode, viewport, Julia parameter, palette seed, live/export iteration data, current render resolution, and export resolution policy. Active-monitor resolution, destination paths, timestamped filenames, PNG encoding, and export failures remain export/window responsibilities.

## Esc Priority

`Esc` is deterministic and ordered:

1. Close the active overlay if any overlay is visible.
2. Otherwise leave Julia edit mode if active.
3. Otherwise leave fullscreen if currently fullscreen and emit `SetFullscreen { active: false }`.
4. Otherwise do nothing in normal non-fullscreen operation.

## Status Data

`AppStatus` exposes a `StatusSnapshot` for overlays:

- `initialization_error`: GPU, surface, renderer, or other startup failures.
- `export_error`: PNG/export failures.
- `message`: non-critical status text.

Non-critical messages report `interrupts_exploration() == false`. Successful export does not require or create a success confirmation; export wiring may call `record_export_success()` to clear a previous export error.
