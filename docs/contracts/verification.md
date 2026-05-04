# Verification Contract

This contract is provided by the `verification` component. It defines project-level verification harnesses and artifact semantics for execution agents and operators.

## Artifact Root

- Verification artifacts are written under `.vibedrive/artifacts/verification` by default.
- `FRACTALS_ARTIFACT_ROOT` may override the full regression artifact directory.
- `FRACTALS_TARGET_ARTIFACT_ROOT` or `scripts/verify_target_hyprland.sh --artifact-root` may override target-only artifact output.
- Artifacts include PNG captures, JSON evidence, logs, and environmental blocker records. They are ignored outputs and must not be treated as source-controlled fixtures.

## Full Regression

Run:

```sh
scripts/verify_all.sh
```

The full script orchestrates:

- `scripts/check-source-non-goals.sh` for source-level wallpaper non-goal checks.
- `scripts/check-no-orphan-tests.sh` for top-level `tests/*.rs` coverage by `cargo test --all-targets`.
- `cargo fmt --check`.
- `cargo test --all-targets`.
- `cargo clippy --all-targets -- -D warnings`.
- Deterministic offscreen Mandelbrot and Julia render smoke with fixed dimensions, fixed palette seed, CPU backend, nonblank assertions, and repeat comparison.
- Export smoke for Mandelbrot and Julia with fixed dimensions, deterministic seed, dimension assertions, and fractal-only pixel-purity assertions.
- Help and details overlay snapshot capture with expected text and WCAG AA contrast assertions.
- Headless key-simulation window smoke covering mode changes, Julia edit, palette regeneration, fullscreen request, overlay toggles, export request, and quit request.

## Deterministic Offscreen Checks

- Offscreen render/export/UI checks do not require a display server.
- They use fixed dimensions, fixed palette seed, explicit output paths, and CPU backend where deterministic comparison matters.
- Render determinism is asserted by `fractals-render-smoke --repeat-check`.
- Export pixel purity is asserted by `fractals-export-smoke --assert-fractal-only`, which compares exported PNG pixels against direct fractal render pixels and confirms overlay/status captures differ or remain absent as required.
- Overlay readability is asserted by `fractals-ui-smoke --assert-contrast-aa`; failing runs still leave PNG artifacts for inspection.

## Live Desktop And Target Checks

- `fractals-window-smoke --target headless` is the automation-safe desktop workflow check and is included in the full script.
- `fractals-window-smoke --target window` remains prerequisite-gated and is not part of unattended full regression.
- Target active-monitor export behavior is verified by:

```sh
scripts/verify_target_hyprland.sh --record-blocker-if-unavailable
```

The target script checks for Arch Linux, a Hyprland Wayland session, `hyprctl`, focused monitor JSON from `hyprctl -j monitors`, and NVIDIA driver or GPU evidence. When prerequisites are present, it runs the env-gated `tests/integration_target_hyprland.rs` check. That check queries Hyprland monitors through the application monitor integration, triggers the normal `P` export request with the default active-monitor policy, exports a low-iteration PNG, and asserts the exported PNG dimensions equal the focused Hyprland monitor physical pixel dimensions.

## Environmental Blockers

- With `--record-blocker-if-unavailable`, the target script exits successfully after writing `.vibedrive/artifacts/verification/target-hyprland/environmental-blocker.json` when target prerequisites are missing.
- The blocker artifact has `status: "blocked"`, `kind: "environmental-blocker"`, and a `missing_prerequisites` array.
- Outside the intended Arch Linux Hyprland NVIDIA machine, agents should report the blocker artifact as an environment result rather than an application regression.
- Without `--record-blocker-if-unavailable`, missing target prerequisites cause the target script to exit nonzero after writing the same blocker artifact.

## Static Source Non-Goals

`scripts/check-source-non-goals.sh` scans application source under `src` for wallpaper-setting tools or APIs:

- `hyprpaper`
- `swww`
- `swaybg`
- `feh` background flags
- `hyprctl` wallpaper behavior
- `set_wallpaper` or `setwallpaper`

`hyprctl -j monitors` remains allowed for monitor discovery and target verification.

## No-Orphan Test Policy

- The project-level full regression command must include `cargo test --all-targets`.
- `scripts/check-no-orphan-tests.sh` enumerates `tests/*.rs` and fails if nested Rust files under `tests/` would not be direct Cargo integration test targets.
- Component-specific smoke commands may still be documented in component contracts, but top-level integration test files must remain covered by the full regression script.
