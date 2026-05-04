#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
ARTIFACT="${FRACTALS_SOURCE_NON_GOALS_ARTIFACT:-$REPO_ROOT/.vibedrive/artifacts/verification/source-non-goals.json}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --artifact)
      ARTIFACT="$2"
      shift 2
      ;;
    --help|-h)
      cat <<'USAGE'
Usage: scripts/check-source-non-goals.sh [--artifact PATH]

Scans application source for wallpaper-setting tools or APIs. The monitor
integration may use `hyprctl -j monitors`, but wallpaper behavior is forbidden.
USAGE
      exit 0
      ;;
    *)
      printf 'unknown argument: %s\n' "$1" >&2
      exit 2
      ;;
  esac
done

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

write_report() {
  local status="$1"
  local message="$2"
  local -n matches_ref="$3"

  mkdir -p "$(dirname "$ARTIFACT")"
  {
    printf '{\n'
    printf '  "status": '
    json_string "$status"
    printf ',\n'
    printf '  "message": '
    json_string "$message"
    printf ',\n'
    printf '  "scanned_paths": ["src"],\n'
    printf '  "allowed_hyprctl_use": "hyprctl -j monitors",\n'
    printf '  "forbidden_patterns": [\n'
    printf '    "hyprpaper",\n'
    printf '    "swww",\n'
    printf '    "swaybg",\n'
    printf '    "feh background flags",\n'
    printf '    "hyprctl wallpaper behavior",\n'
    printf '    "set_wallpaper or setwallpaper"\n'
    printf '  ],\n'
    printf '  "matches": '
    json_array "${matches_ref[@]}"
    printf '\n}\n'
  } >"$ARTIFACT"
}

collect_matches_for_pattern() {
  local label="$1"
  local pattern="$2"

  if command -v rg >/dev/null 2>&1; then
    while IFS= read -r line; do
      matches+=("$label: $line")
    done < <(rg -n -i "$pattern" src || true)
  else
    while IFS= read -r line; do
      matches+=("$label: $line")
    done < <(grep -R -n -i -E "$pattern" src || true)
  fi
}

cd "$REPO_ROOT"

matches=()
collect_matches_for_pattern "hyprpaper" '(^|[^[:alnum:]_])hyprpaper([^[:alnum:]_]|$)'
collect_matches_for_pattern "swww" '(^|[^[:alnum:]_])swww([^[:alnum:]_]|$)'
collect_matches_for_pattern "swaybg" '(^|[^[:alnum:]_])swaybg([^[:alnum:]_]|$)'
collect_matches_for_pattern "feh-bg" '(^|[^[:alnum:]_])feh[[:space:]][^[:cntrl:]]*--bg[-[:space:]]'
collect_matches_for_pattern "hyprctl-wallpaper" 'hyprctl[^[:cntrl:]]*(wallpaper|hyprpaper|swww|swaybg)'
collect_matches_for_pattern "set-wallpaper" 'set[_-]?wallpaper'

if [[ "${#matches[@]}" -gt 0 ]]; then
  write_report "failed" "application source contains forbidden wallpaper-setting behavior" matches
  cat "$ARTIFACT" >&2
  exit 1
fi

write_report "done" "no wallpaper-setting tools or APIs were found in application source" matches
printf 'Source non-goal check passed. Artifact: %s\n' "$ARTIFACT"
