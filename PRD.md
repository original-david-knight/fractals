# PRD: Mandelbrot and Julia Fractal Explorer

## Overview

Build a desktop fractal explorer for creating high-quality PNG desktop backgrounds. The app is a personal tool intended to run on one target system: Arch Linux using Hyprland with an NVIDIA GPU.

The product should prioritize fast keyboard-driven exploration, a minimal visual interface, randomized color palettes, and reliable active-monitor physical-pixel-resolution image export.

## Goals

- Explore classic Mandelbrot and Julia fractals interactively.
- Support fully keyboard-driven navigation and controls.
- Maintain a smooth interactive experience, targeting 60 FPS where practical.
- Use GPU acceleration as much as possible when it improves performance.
- Export the current fractal view as a high-quality PNG at the active monitor's physical pixel resolution, suitable for use as a desktop background.
- Keep the default interface immersive, with minimal overlay UI.

## Target User

The primary user is the developer/operator of this machine. The primary use case is creating desktop background images through visual exploration of Mandelbrot and Julia fractals.

## Target Platform

- Desktop app only.
- Target OS: Arch Linux.
- Target compositor/window manager: Hyprland.
- Target GPU: NVIDIA.
- Mouse support is not required.
- Mobile support is not required.

## Implementation Direction

- Preferred implementation stack: Rust with `wgpu` for GPU rendering.
- Use a minimal native desktop windowing layer compatible with Arch Linux and Hyprland, such as `winit`.
- The implementation should optimize for the target system rather than broad cross-platform support.

## Fractal Scope

### Required

- Render the classic Mandelbrot set using the formula `z^2 + c`.
- Render classic Julia sets using the formula `z^2 + c`.
- Start in Mandelbrot mode.
- Start from the standard full Mandelbrot view.
- Generate a random color palette on app launch.

### Julia Behavior

- The app must support switching between Mandelbrot and Julia modes.
- When viewing the Mandelbrot set, the user must be able to use the current Mandelbrot center point as the Julia parameter `c`.
- The app must provide a Julia parameter edit mode.
- In Julia parameter edit mode, keyboard controls must increment and decrement the real and imaginary components of the Julia parameter.
- Julia parameter adjustment step size should scale with the current zoom level so changes remain useful at different magnifications.

## Interaction Requirements

The app must be usable without a mouse.

### Required Keybindings

- `W`: pan up.
- `A`: pan left.
- `S`: pan down.
- `D`: pan right.
- `J`: zoom in.
- `K`: zoom out.
- `Tab`: toggle between Mandelbrot and Julia mode.
- `C`: when in Mandelbrot mode, set Julia parameter `c` from the current Mandelbrot center and switch to Julia mode.
- `E`: toggle Julia parameter edit mode.
- `Left` / `Right`: in Julia edit mode, decrease/increase Julia real component.
- `Down` / `Up`: in Julia edit mode, decrease/increase Julia imaginary component.
- `Shift + Arrow`: in Julia edit mode, adjust the selected Julia component by a larger step.
- `R`: generate a new random color palette.
- `P`: export the current view as a PNG.
- `I`: toggle details overlay.
- `H` or `?`: toggle help overlay.
- `F`: toggle fullscreen.
- `Esc`: close the active overlay or Julia parameter edit mode; if no overlay or edit mode is active and the app is fullscreen, leave fullscreen.
- `Q`: quit the app.

### Navigation Behavior

- Pan and zoom controls should feel immediate.
- Zoom should be centered on the current viewport center.
- Movement step size may scale with zoom level so navigation remains useful at different magnifications.
- No click, drag, wheel, or pointer interaction is required for v1.
- When no overlay or Julia parameter edit mode is active and the app is not fullscreen, `Esc` does not need to perform any action.

## Rendering Requirements

- Live interaction should target 60 FPS on the target machine.
- It is acceptable for live rendering to use lower-quality settings during active movement, then refine after input stops.
- The app should use GPU acceleration as much as possible where it improves rendering speed.
- Export rendering may use higher-quality settings than the live viewport if practical.
- Higher-quality export may include increased iteration count, antialiasing, supersampling, or other quality improvements.
- Live render quality and export render quality must be configurable.
- The quality configuration mechanism may be chosen by the implementation.
- Default iteration counts, supersampling values, and adaptive quality thresholds may be chosen by the implementation.
- v1 should use normal GPU double precision for fractal coordinates where practical.
- Deep-zoom techniques beyond normal GPU double precision are not required in v1.

## Color Requirements

- v1 must support randomized color palettes.
- A keyboard shortcut must regenerate the palette.
- The active palette must be represented by a seed or equivalent identifier in the details overlay.
- Manual palette editing is not required in v1.

## Export Requirements

- Export format: PNG.
- Export destination: `~/Pictures`.
- Export resolution: active monitor physical pixel resolution.
- The active monitor is the monitor containing the focused app window when export is requested.
- On Hyprland systems with monitor scaling, export must use physical pixel dimensions rather than scaled logical/window dimensions.
- Filename format: timestamp-based.
- Export must capture the current fractal mode, viewport, Julia parameters, and color palette.
- Exported PNGs must contain only the fractal image, excluding help overlays, details overlays, status messages, and error text.
- Export should render at higher quality than the interactive preview when practical.
- Successful export does not need to show an on-screen confirmation.
- Export errors must be shown on screen.
- The app must not automatically set the exported image as the wallpaper.

## UI Requirements

- The default UI should be a minimal overlay on top of the fractal view.
- The fractal view should be the primary visual focus.
- The app should start in a normal window for testing.
- Fullscreen must be available through a keyboard shortcut.
- Keyboard shortcuts must be discoverable through an in-app help overlay.
- Details must be available through a toggleable overlay.

### Details Overlay

The details overlay must show:

- Current fractal mode.
- Center X coordinate.
- Center Y coordinate.
- Zoom scale.
- Iteration count.
- Julia parameter real component.
- Julia parameter imaginary component.
- Palette seed or equivalent palette identifier.
- Current render resolution.
- Export resolution.

### Help Overlay

The help overlay must show all keyboard controls supported by the app.

## Accessibility Requirements

- The app must be fully operable by keyboard.
- Overlay text must be readable against varied fractal backgrounds.
- Help and details overlays must use legible text sizing and sufficient contrast.
- Key remapping is not required in v1.

## Persistence Requirements

- The app does not need to save state between launches.
- Runtime quality configuration changes do not need to be persisted between launches.
- The app does not need saved presets.
- The app does not need export history.
- The app does not need shareable URLs or copyable parameter strings.

## Error Handling Requirements

- Export failures must be shown in-app.
- GPU or rendering initialization failures should be shown clearly enough to diagnose the problem.
- Non-critical status messages should not interrupt exploration.

## Non-Goals

- Mouse, touchpad, or touchscreen interaction.
- Mobile support.
- Saved presets.
- Undo/redo view history.
- Share links or copyable parameter strings.
- Manual palette editor.
- Alternate fractal formulas beyond classic `z^2 + c`.
- 3D fractals.
- Video export or animation export.
- Accounts, cloud sync, or network features.
- Automatically setting the exported PNG as the desktop wallpaper.
- General cross-platform support beyond the target Arch Linux/Hyprland/NVIDIA system.

## Success Criteria

- The app launches into a window showing the Mandelbrot set with a random palette.
- The fractal can be explored using only the keyboard.
- Panning and zooming feel responsive and target 60 FPS on the target machine.
- The user can switch to Julia mode and adjust Julia parameters without using a mouse.
- The user can randomize palettes from the keyboard.
- The user can export a timestamped PNG to `~/Pictures` at the active monitor's physical pixel resolution.
- The help overlay lists every keyboard control.
- The details overlay displays all required numeric render and fractal settings.
