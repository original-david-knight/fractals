# App Config Contract

This contract is provided by the `app-config-quality` component. It narrows the architecture contract for command-line configuration, export resolution policy, and renderer-independent quality state.

## Configuration Mechanism

- v1 runtime quality configuration is command-line only.
- The parser lives in `src/config.rs` as `AppConfigArgs` and validates into `RuntimeConfig`.
- Settings are runtime-only. The app does not read config files, write config files, persist quality changes between launches, or define a saved preset format.
- `RuntimeConfig::persistence` is always `PersistencePolicy::RuntimeOnly`; `RuntimeConfig::uses_persistent_storage()` returns `false`.

## Command-Line Flags

The pinned v1 flags are:

| Flag | Default | Meaning |
| --- | ---: | --- |
| `--live-iterations <COUNT>` | `512` | Refined live viewport iteration count. |
| `--moving-live-iterations <COUNT>` | `160` | Lower live iteration count while pan, zoom, or Julia parameter movement is active. |
| `--export-iterations <COUNT>` | `2048` | Export render iteration count, separate from live quality. |
| `--adaptive-target-frame-ms <MS>` | `16` | Frame-time budget used by adaptive quality policy. |
| `--adaptive-movement-idle-after-ms <MS>` | `120` | Inactivity threshold before movement is considered stopped. |
| `--adaptive-idle-refine-after-ms <MS>` | `260` | Inactivity threshold before refined live quality is restored. |
| `--export-width <PX>` | unset | Explicit export width in physical pixels. Must be paired with `--export-height`. |
| `--export-height <PX>` | unset | Explicit export height in physical pixels. Must be paired with `--export-width`. |
| `--export-supersampling <FACTOR>` | `1` | Export supersampling factor. `1` disables supersampling. |
| `--export-antialiasing <none\|box>` | `none` | Export antialiasing mode for renderers that support it. |
| `--smoke-palette-seed <SEED>` | unset | Fixed palette seed for deterministic smoke and artifact generation. |

All count, duration, dimension, and supersampling values must be greater than zero. `--adaptive-idle-refine-after-ms` must be greater than or equal to `--adaptive-movement-idle-after-ms`.

## Export Resolution

`ExportResolutionPolicy` has two variants:

- `ActiveMonitorPhysicalPixels`: the default. Later window/export code must resolve this using the focused window's active monitor physical pixel dimensions. Logical window size, logical monitor size, and current viewport size must not be used for this default.
- `Explicit(PixelDimensions)`: selected only when both `--export-width` and `--export-height` are present. Explicit dimensions override the active-monitor default and may use arbitrary practical aspect ratios.

`ExportResolutionPolicy::resolve(active_monitor_physical_pixels)` is intentionally pure and accepts only active-monitor physical pixels, so it can be tested without a display server.

## Quality State

`QualityConfig` contains separate live, moving-live, and export iteration counts, adaptive thresholds, and export sampling knobs.

`src/quality` owns renderer-independent quality state:

- `QualityState` exposes `current_live_iterations`, `export_iterations`, `current_render_resolution`, `export_resolution_policy`, and `adaptive_activity`.
- `AdaptiveActivity` is `Moving`, `IdlePendingRefinement`, or `IdleRefined`.
- Active movement uses `moving_live_iterations`; after enough inactivity for `IdleRefined`, live rendering returns to `live_iterations`.
- Export quality never depends on the adaptive live state.

This state is pure Rust data and must not depend on `winit`, `wgpu`, a live window, a display server, or renderer implementation details.
