#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
ARTIFACT_ROOT="${FRACTALS_ARTIFACT_ROOT:-$REPO_ROOT/.vibedrive/artifacts/verification/full}"
LOG_DIR="$ARTIFACT_ROOT/logs"

mkdir -p \
  "$LOG_DIR" \
  "$ARTIFACT_ROOT/render" \
  "$ARTIFACT_ROOT/export" \
  "$ARTIFACT_ROOT/overlay" \
  "$ARTIFACT_ROOT/window"

run_step() {
  local name="$1"
  shift
  local log="$LOG_DIR/$name.log"

  printf '==> %s\n' "$name"
  if ! (cd "$REPO_ROOT" && CARGO_TERM_COLOR=never "$@") >"$log" 2>&1; then
    printf 'verification step failed: %s\n\n' "$name" >&2
    cat "$log" >&2
    exit 1
  fi
}

run_json_step() {
  local name="$1"
  local json_output="$2"
  shift 2
  local log="$LOG_DIR/$name.stderr.log"

  printf '==> %s\n' "$name"
  if ! (cd "$REPO_ROOT" && CARGO_TERM_COLOR=never "$@") >"$json_output" 2>"$log"; then
    printf 'verification step failed: %s\n\n' "$name" >&2
    cat "$log" >&2
    if [[ -s "$json_output" ]]; then
      printf '\nstdout artifact:\n' >&2
      cat "$json_output" >&2
    fi
    exit 1
  fi
}

run_step "source-non-goals" bash scripts/check-source-non-goals.sh \
  --artifact "$ARTIFACT_ROOT/source-non-goals.json"
run_step "no-orphan-tests" bash scripts/check-no-orphan-tests.sh \
  --artifact "$ARTIFACT_ROOT/no-orphan-tests.json"
run_step "fmt" cargo fmt --check
run_step "tests-all-targets" cargo test --all-targets
run_step "clippy" cargo clippy --all-targets -- -D warnings

run_json_step "render-mandelbrot" "$ARTIFACT_ROOT/render/mandelbrot.json" \
  cargo run --quiet --bin fractals-render-smoke -- \
    --mode mandelbrot \
    --width 320 \
    --height 180 \
    --iterations 96 \
    --palette-seed 24301 \
    --backend cpu \
    --output "$ARTIFACT_ROOT/render/mandelbrot.png" \
    --assert-nonblank \
    --repeat-check

run_json_step "render-julia" "$ARTIFACT_ROOT/render/julia.json" \
  cargo run --quiet --bin fractals-render-smoke -- \
    --mode julia \
    --width 320 \
    --height 180 \
    --iterations 96 \
    --palette-seed 24301 \
    --backend cpu \
    --output "$ARTIFACT_ROOT/render/julia.png" \
    --assert-nonblank \
    --repeat-check

run_json_step "export-mandelbrot" "$ARTIFACT_ROOT/export/mandelbrot.json" \
  cargo run --quiet --bin fractals-export-smoke -- \
    --mode mandelbrot \
    --width 384 \
    --height 216 \
    --iterations 96 \
    --palette-seed 24301 \
    --backend cpu \
    --assert-dimensions 384x216 \
    --assert-fractal-only \
    --out "$ARTIFACT_ROOT/export/mandelbrot.png"

run_json_step "export-julia" "$ARTIFACT_ROOT/export/julia.json" \
  cargo run --quiet --bin fractals-export-smoke -- \
    --mode julia \
    --width 384 \
    --height 216 \
    --iterations 96 \
    --palette-seed 24301 \
    --backend cpu \
    --assert-dimensions 384x216 \
    --assert-fractal-only \
    --out "$ARTIFACT_ROOT/export/julia.png"

run_json_step "overlay-help" "$ARTIFACT_ROOT/overlay/help.json" \
  cargo run --quiet --bin fractals-ui-smoke -- \
    --overlay help \
    --width 800 \
    --height 450 \
    --iterations 96 \
    --palette-seed 24301 \
    --assert-text \
    --assert-contrast-aa \
    --output "$ARTIFACT_ROOT/overlay/help.png"

run_json_step "overlay-details" "$ARTIFACT_ROOT/overlay/details.json" \
  cargo run --quiet --bin fractals-ui-smoke -- \
    --overlay details \
    --width 800 \
    --height 450 \
    --iterations 96 \
    --palette-seed 24301 \
    --assert-text \
    --assert-contrast-aa \
    --output "$ARTIFACT_ROOT/overlay/details.png"

run_json_step "window-headless" "$ARTIFACT_ROOT/window/headless.json" \
  cargo run --quiet --bin fractals-window-smoke -- \
    --target headless \
    --headless-ok \
    --sequence "Tab,C,E,Shift+Arrow,R,F,Esc,I,H,P,Q" \
    --frames 2 \
    --width 800 \
    --height 450 \
    --palette-seed 24301 \
    --output "$ARTIFACT_ROOT/window/headless-output.json"

cat >"$ARTIFACT_ROOT/summary.json" <<EOF
{
  "status": "done",
  "script": "scripts/verify_all.sh",
  "artifact_root": "$ARTIFACT_ROOT",
  "checks": [
    "source-non-goals",
    "no-orphan-tests",
    "cargo fmt --check",
    "cargo test --all-targets",
    "cargo clippy --all-targets -- -D warnings",
    "deterministic render smoke",
    "export smoke with pixel-purity assertions",
    "overlay capture and WCAG contrast checks",
    "headless key-simulation window smoke"
  ]
}
EOF

printf 'Full verification completed. Artifacts: %s\n' "$ARTIFACT_ROOT"
