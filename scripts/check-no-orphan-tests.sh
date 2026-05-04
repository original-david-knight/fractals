#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
ARTIFACT="${FRACTALS_NO_ORPHAN_ARTIFACT:-$REPO_ROOT/.vibedrive/artifacts/verification/no-orphan-tests.json}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --artifact)
      ARTIFACT="$2"
      shift 2
      ;;
    --help|-h)
      cat <<'USAGE'
Usage: scripts/check-no-orphan-tests.sh [--artifact PATH]

Checks that every tests/*.rs integration test source file is covered by the
project full verification command, and that no nested Rust test source exists
under tests/ where Cargo would not run it as an integration test target.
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
  local -n report_tests_ref="$3"
  local -n report_nested_ref="$4"

  mkdir -p "$(dirname "$ARTIFACT")"
  {
    printf '{\n'
    printf '  "status": '
    json_string "$status"
    printf ',\n'
    printf '  "message": '
    json_string "$message"
    printf ',\n'
    printf '  "coverage_mode": "cargo test --all-targets",\n'
    printf '  "covered_by": "scripts/verify_all.sh",\n'
    printf '  "test_files": '
    json_array "${report_tests_ref[@]}"
    printf ',\n'
    printf '  "nested_rust_test_files": '
    json_array "${report_nested_ref[@]}"
    printf '\n}\n'
  } >"$ARTIFACT"
}

cd "$REPO_ROOT"

test_files=()
nested_rust_test_files=()
while IFS= read -r -d '' path; do
  if [[ "$path" == tests/*.rs && "$path" != tests/*/* ]]; then
    test_files+=("$path")
  else
    nested_rust_test_files+=("$path")
  fi
done < <(find tests -type f -name '*.rs' -print0 | sort -z)

if [[ "${#nested_rust_test_files[@]}" -gt 0 ]]; then
  write_report "failed" "nested Rust files under tests/ are not direct Cargo integration targets" test_files nested_rust_test_files
  cat "$ARTIFACT" >&2
  exit 1
fi

if [[ "${#test_files[@]}" -eq 0 ]]; then
  write_report "failed" "no tests/*.rs integration files were found" test_files nested_rust_test_files
  cat "$ARTIFACT" >&2
  exit 1
fi

if ! grep -Eq 'cargo[[:space:]]+test([[:space:]][^[:space:]]*)*[[:space:]]--all-targets' scripts/verify_all.sh; then
  write_report "failed" "scripts/verify_all.sh does not run cargo test --all-targets" test_files nested_rust_test_files
  cat "$ARTIFACT" >&2
  exit 1
fi

write_report "done" "all top-level tests/*.rs files are covered by cargo test --all-targets" test_files nested_rust_test_files
printf 'No orphan test files found. Artifact: %s\n' "$ARTIFACT"
