#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
ARTIFACT_ROOT="${FRACTALS_TARGET_ARTIFACT_ROOT:-$REPO_ROOT/.vibedrive/artifacts/verification/target-hyprland}"
RECORD_BLOCKER_IF_UNAVAILABLE=0
EXPORT_ITERATIONS="${FRACTALS_TARGET_EXPORT_ITERATIONS:-8}"
TARGET_TIMEOUT="${FRACTALS_TARGET_TIMEOUT:-240s}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --record-blocker-if-unavailable)
      RECORD_BLOCKER_IF_UNAVAILABLE=1
      shift
      ;;
    --artifact-root)
      ARTIFACT_ROOT="$2"
      shift 2
      ;;
    --export-iterations)
      EXPORT_ITERATIONS="$2"
      shift 2
      ;;
    --timeout)
      TARGET_TIMEOUT="$2"
      shift 2
      ;;
    --help|-h)
      cat <<'USAGE'
Usage: scripts/verify_target_hyprland.sh [OPTIONS]

Verifies active-monitor physical-pixel export behavior on the intended Arch
Linux Hyprland NVIDIA target.

Options:
  --record-blocker-if-unavailable  Write an environmental blocker JSON and
                                   exit successfully when target prerequisites
                                   are missing.
  --artifact-root PATH             Artifact directory.
  --export-iterations COUNT        Low export iteration count for target smoke.
  --timeout DURATION               timeout(1) duration for the cargo test run.
USAGE
      exit 0
      ;;
    *)
      printf 'unknown argument: %s\n' "$1" >&2
      exit 2
      ;;
  esac
done

mkdir -p "$ARTIFACT_ROOT"

json_string() {
  local value="$1"
  value="${value//\\/\\\\}"
  value="${value//\"/\\\"}"
  printf '"%s"' "$value"
}

json_array() {
  local first=1
  printf '['
  for item in "$@"; do
    if [[ "$first" -eq 0 ]]; then
      printf ', '
    fi
    first=0
    json_string "$item"
  done
  printf ']'
}

missing=()

add_missing() {
  missing+=("$1: $2")
}

write_blocker() {
  local blocker="$ARTIFACT_ROOT/environmental-blocker.json"
  {
    printf '{\n'
    printf '  "status": "blocked",\n'
    printf '  "kind": "environmental-blocker",\n'
    printf '  "script": "scripts/verify_target_hyprland.sh",\n'
    printf '  "artifact_root": '
    json_string "$ARTIFACT_ROOT"
    printf ',\n'
    printf '  "missing_prerequisites": '
    json_array "${missing[@]}"
    printf ',\n'
    printf '  "interpretation": "Run this check on the intended Arch Linux Hyprland NVIDIA desktop. Outside that target, this blocker is an environment result, not an application failure."\n'
    printf '}\n'
  } >"$blocker"
  printf '%s\n' "$blocker"
}

if [[ ! -f /etc/arch-release ]]; then
  add_missing "arch-linux" "/etc/arch-release is not present"
fi

if [[ -z "${WAYLAND_DISPLAY:-}" ]]; then
  add_missing "display" "WAYLAND_DISPLAY is not set"
fi

if [[ -z "${HYPRLAND_INSTANCE_SIGNATURE:-}" && "${XDG_CURRENT_DESKTOP:-}" != *Hyprland* ]]; then
  add_missing "hyprland-session" "HYPRLAND_INSTANCE_SIGNATURE is not set and XDG_CURRENT_DESKTOP does not name Hyprland"
fi

if ! command -v hyprctl >/dev/null 2>&1; then
  add_missing "hyprctl" "hyprctl is not installed or not on PATH"
else
  if ! hyprctl -j monitors >"$ARTIFACT_ROOT/hyprctl-monitors.json" 2>"$ARTIFACT_ROOT/hyprctl-monitors.stderr.log"; then
    add_missing "hyprctl-monitors" "hyprctl -j monitors did not complete successfully"
  elif ! grep -q '"focused"[[:space:]]*:[[:space:]]*true' "$ARTIFACT_ROOT/hyprctl-monitors.json"; then
    add_missing "hyprland-focused-monitor" "hyprctl monitor JSON did not identify a focused monitor"
  fi
fi

if command -v nvidia-smi >/dev/null 2>&1 && nvidia-smi -L >"$ARTIFACT_ROOT/nvidia-smi.txt" 2>&1; then
  :
elif [[ -r /proc/driver/nvidia/version ]]; then
  cp /proc/driver/nvidia/version "$ARTIFACT_ROOT/nvidia-driver-version.txt"
elif command -v lspci >/dev/null 2>&1 && lspci | grep -qi nvidia; then
  lspci >"$ARTIFACT_ROOT/lspci.txt"
else
  add_missing "nvidia" "no NVIDIA GPU or driver evidence was found through nvidia-smi, /proc/driver/nvidia/version, or lspci"
fi

if [[ "${#missing[@]}" -gt 0 ]]; then
  blocker_path="$(write_blocker)"
  cat "$blocker_path"
  if [[ "$RECORD_BLOCKER_IF_UNAVAILABLE" -eq 1 ]]; then
    exit 0
  fi
  exit 2
fi

printf '==> target-hyprland-active-monitor-export\n'
if (
  cd "$REPO_ROOT"
  export FRACTALS_TARGET_HYPRLAND_VERIFY=1
  export FRACTALS_TARGET_HYPRLAND_ARTIFACT_DIR="$ARTIFACT_ROOT"
  export FRACTALS_TARGET_HYPRLAND_EXPORT_ITERATIONS="$EXPORT_ITERATIONS"
  if command -v timeout >/dev/null 2>&1; then
    timeout "$TARGET_TIMEOUT" cargo test --test integration_target_hyprland target_hyprland_active_monitor_physical_pixel_export -- --nocapture
  else
    cargo test --test integration_target_hyprland target_hyprland_active_monitor_physical_pixel_export -- --nocapture
  fi
) >"$ARTIFACT_ROOT/target-hyprland-test.log" 2>&1; then
  cat >"$ARTIFACT_ROOT/summary.json" <<EOF
{
  "status": "done",
  "script": "scripts/verify_target_hyprland.sh",
  "artifact_root": "$ARTIFACT_ROOT",
  "hyprctl_monitors": "$ARTIFACT_ROOT/hyprctl-monitors.json",
  "target_evidence": "$ARTIFACT_ROOT/target-active-monitor-export.json"
}
EOF
  printf 'Target Hyprland verification completed. Artifacts: %s\n' "$ARTIFACT_ROOT"
else
  cat "$ARTIFACT_ROOT/target-hyprland-test.log" >&2
  exit 1
fi
