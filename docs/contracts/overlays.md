# Overlays Contract

This contract is provided by the `overlays-ui` component. It narrows the architecture, app-config, fractal-domain, interaction, rendering, and windowing contracts for minimal in-app overlay presentation.

## Scope

- Overlay code lives under `src/ui/**` and is presentation-only.
- It consumes `AppSnapshot`, `StatusSnapshot`, quality data, fractal/palette snapshots, optional render instrumentation, and optional resolved export dimensions.
- It does not own keyboard mappings, app commands, export execution, status mutation, renderer internals, persistence, pointer input, networking, presets, history, alternate formulas, video export, or wallpaper behavior.

## Visible Behavior

- With no visible overlay and no critical error, the overlay layer is transparent so the fractal remains the primary visual focus.
- The active visible overlay is selected from interaction state. If help and details are both visible, the active overlay is drawn; dismissing it reveals the other visible overlay according to the interaction contract.
- Initialization and export errors are drawn as in-app error text even when help/details are hidden.
- Non-critical status messages are tracked as non-interrupting data and are not rendered as blocking overlay panels.
- Successful export has no required confirmation surface.

## Help Overlay

The help overlay lists every supported keyboard control:

| Key | Displayed behavior |
| --- | --- |
| `W` | Pan up |
| `A` | Pan left |
| `S` | Pan down |
| `D` | Pan right |
| `J` | Zoom in |
| `K` | Zoom out |
| `Tab` | Toggle mode |
| `C` | Julia from center |
| `E` | Julia edit |
| `Left` | Julia real decrease |
| `Right` | Julia real increase |
| `Up` | Julia imaginary increase |
| `Down` | Julia imaginary decrease |
| `Shift+Arrow` | Large Julia edit step |
| `R` | New palette |
| `P` | Export PNG |
| `I` | Details |
| `H` | Help |
| `?` | Help |
| `F` | Fullscreen |
| `Esc` | Close overlay |
| `Q` | Quit |

## Details Overlay

The details overlay displays:

- Fractal mode.
- Center X coordinate.
- Center Y coordinate.
- Zoom scale.
- Current live iteration count from quality instrumentation.
- Julia parameter real component.
- Julia parameter imaginary component.
- Palette seed.
- Current render resolution.
- Export resolution policy or resolved export resolution when provided.
- Export iteration count.
- Adaptive quality state.
- Optional render backend, precision, and sample scale when render instrumentation is provided.

## Rendering And Readability

- `src/ui` renders transparent RGBA overlay layers that can be composited over live or smoke fractal pixels.
- Overlay panels use high-opacity dark backgrounds, light text, and deterministic bitmap glyphs so smoke artifacts do not depend on system fonts.
- The UI smoke harness renders fixed-seed fractal backgrounds, captures help/details PNG artifacts, samples text pixels and nearby panel-background pixels, and asserts WCAG AA normal-text contrast (`4.5:1`) when requested.
- If contrast fails, the smoke command exits with an error after writing the requested PNG artifact so the failing pixels can be inspected.

## Smoke Harness

- `fractals-ui-smoke` is deterministic and display-server-independent.
- It supports `--overlay help`, `--overlay details`, and `--overlay none`.
- It accepts fixed dimensions, palette seed, and render iterations, writes a PNG artifact, and emits JSON evidence including visible labels, contrast results, and status-surface assertions.
