use std::fs;
use std::process::Command;

use tempfile::tempdir;

#[test]
fn full_verification_script_orchestrates_required_checks() {
    let script = fs::read_to_string("scripts/verify_all.sh").unwrap();
    let required = [
        "cargo fmt --check",
        "cargo test --all-targets",
        "cargo clippy --all-targets -- -D warnings",
        "scripts/check-source-non-goals.sh",
        "scripts/check-no-orphan-tests.sh",
        "fractals-render-smoke",
        "--repeat-check",
        "fractals-export-smoke",
        "--assert-fractal-only",
        "fractals-ui-smoke",
        "--assert-contrast-aa",
        "fractals-window-smoke",
        "P,Q",
    ];

    for needle in required {
        assert!(
            script.contains(needle),
            "scripts/verify_all.sh should include `{needle}`"
        );
    }
}

#[test]
fn source_non_goal_check_passes_current_application_source() {
    let temp = tempdir().unwrap();
    let artifact = temp.path().join("source-non-goals.json");

    let status = Command::new("bash")
        .args([
            "scripts/check-source-non-goals.sh",
            "--artifact",
            artifact.to_str().unwrap(),
        ])
        .status()
        .unwrap();

    assert!(status.success(), "source non-goal check failed");
    let report = fs::read_to_string(artifact).unwrap();
    assert!(report.contains("\"status\": \"done\""));
    assert!(report.contains("hyprctl -j monitors"));
}

#[test]
fn no_orphan_test_file_check_passes_current_layout() {
    let temp = tempdir().unwrap();
    let artifact = temp.path().join("no-orphan-tests.json");

    let status = Command::new("bash")
        .args([
            "scripts/check-no-orphan-tests.sh",
            "--artifact",
            artifact.to_str().unwrap(),
        ])
        .status()
        .unwrap();

    assert!(status.success(), "no-orphan test check failed");
    let report = fs::read_to_string(artifact).unwrap();
    assert!(report.contains("\"status\": \"done\""));
    assert!(report.contains("integration_verification.rs"));
}

#[test]
fn verification_contract_documents_target_blocker_semantics() {
    let contract = fs::read_to_string("docs/contracts/verification.md").unwrap();
    for needle in [
        "scripts/verify_all.sh",
        "scripts/verify_target_hyprland.sh --record-blocker-if-unavailable",
        "environmental-blocker",
        "cargo test --all-targets",
        "WCAG AA",
        "hyprctl -j monitors",
        "active-monitor",
    ] {
        assert!(
            contract.contains(needle),
            "verification contract should mention `{needle}`"
        );
    }
}
