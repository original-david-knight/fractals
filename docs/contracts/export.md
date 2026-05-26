# Export Contract

This contract is provided by the `export-pipeline` component.

## Scope

- PNG export code lives under `src/export/**` and the app-facing controller lives in `src/app/export_controller.rs`.
- Export consumes the existing P-triggered `app::ExportRequest`; it does not own keyboard mapping, runtime dispatch, app state transitions, overlay rendering, or the status data model.
- Export writes PNG files only. It does not set desktop wallpaper, invoke wallpaper tools, persist presets, open network connections, or render UI overlays into the exported image.

## Request Capture

- The controller accepts `app::ExportRequest`, which captures the current fractal mode, viewport, Julia parameter, palette snapshot and seed, live/export quality snapshot, current live render resolution, and export resolution policy.
- The controller uses the request snapshot as immutable input. Later runtime integration supplies the focused active monitor physical pixel dimensions and, when needed, a mutable `AppStatus` reference for error reporting.

## Destination And Filenames

- The default path policy is `~/Pictures` with timestamped PNG filenames.
- Timestamped filenames use the `fractals-YYYYMMDD-HHMMSS-mmm.png` shape.
- Tests and smoke tooling use explicit temporary directories or exact output paths, so automated verification does not write real user images.

## Resolution

- `ExportResolutionPolicy::ActiveMonitorPhysicalPixels` resolves from the active monitor physical pixel dimensions supplied by window/monitor code.
- Missing active monitor dimensions are an export error.
- `ExportResolutionPolicy::Explicit(PixelDimensions)` overrides active monitor dimensions and supports arbitrary practical screenshot sizes.
- Arbitrary aspect ratios are passed to the renderer as exact target dimensions. The renderer preserves viewport center, keeps the horizontal complex-plane width, recalculates vertical extent, and does not letterbox or stretch pixels.

## Rendering And Purity

- Export builds a renderer export request from the captured fractal snapshot, resolved dimensions, palette seed, export iterations, captured live palette iteration scale, and export sampling configuration.
- Default export quality uses the export quality settings, which are separate from live preview settings and default to more iterations than live preview.
- The exported PNG contains only fractal pixels from the offscreen renderer. Help overlays, details overlays, status messages, export errors, and initialization text are not inputs to export rendering.
- Pixel-purity tests compare a fixed-seed exported PNG against direct fractal render output and overlay-composited UI captures.

## Status And Errors

- Export failures use `ExportError` and can be surfaced with `ExportController::export_and_record_status`, which calls the existing `AppStatus::report_export_failure`.
- Successful export calls `AppStatus::record_export_success` only when the status-recording controller API is used; this clears stale export errors without requiring an on-screen success confirmation.
