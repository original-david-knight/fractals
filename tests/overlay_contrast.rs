use assert_cmd::Command;
use serde_json::Value;

#[test]
fn ui_smoke_captures_help_overlay_with_text_and_contrast_evidence() {
    let temp = tempfile::tempdir().unwrap();
    let output_path = temp.path().join("help.png");

    let json = run_ui_smoke("help", &output_path);

    assert!(output_path.exists());
    assert_eq!(json["status"], "done");
    assert_eq!(json["overlay"], "help");
    assert!(
        json["visible_labels"]
            .as_array()
            .unwrap()
            .iter()
            .any(|label| label == "Shift+Arrow")
    );
    assert!(
        json["contrast"]["minimum_contrast"].as_f64().unwrap() >= 4.5,
        "contrast evidence was {:#?}",
        json["contrast"]
    );
    assert_eq!(
        json["status_surface"]["export_success_confirmation_visible"],
        false
    );
    assert_eq!(json["status_surface"]["export_error_visible"], true);
}

#[test]
fn ui_smoke_captures_details_overlay_with_required_labels() {
    let temp = tempfile::tempdir().unwrap();
    let output_path = temp.path().join("details.png");

    let json = run_ui_smoke("details", &output_path);
    let labels = json["visible_labels"].as_array().unwrap();

    assert!(output_path.exists());
    assert_eq!(json["status"], "done");
    assert_eq!(json["overlay"], "details");
    for required in [
        "MODE",
        "CENTER X",
        "CENTER Y",
        "ZOOM SCALE",
        "ITERATIONS",
        "JULIA REAL",
        "JULIA IMAGINARY",
        "PALETTE SEED",
        "RENDER RESOLUTION",
        "EXPORT RESOLUTION",
    ] {
        assert!(
            labels.iter().any(|label| label == required),
            "missing label {required} in {labels:#?}"
        );
    }
    assert!(json["contrast"]["minimum_contrast"].as_f64().unwrap() >= 4.5);
}

fn run_ui_smoke(overlay: &str, output_path: &std::path::Path) -> Value {
    let output = Command::cargo_bin("fractals-ui-smoke")
        .unwrap()
        .args([
            "--overlay",
            overlay,
            "--width",
            "640",
            "--height",
            "360",
            "--iterations",
            "64",
            "--palette-seed",
            "12345",
            "--assert-text",
            "--assert-contrast-aa",
            "--out",
            output_path.to_str().unwrap(),
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    serde_json::from_slice(&output).unwrap()
}
