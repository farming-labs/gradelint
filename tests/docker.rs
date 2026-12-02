//! Grading tests against a real Docker daemon. They are ignored by default
//! because they build images; CI runs them with `--include-ignored`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use gradelint::check::ANSWERS;

fn check(fixture: &str) -> (Option<i32>, String) {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(fixture);
    let output: Output = Command::new(env!("CARGO_BIN_EXE_gradelint"))
        .arg("check")
        .arg(&path)
        .output()
        .expect("gradelint binary runs");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.code(), text)
}

/// One report line as the CLI prints it, label padded to the widest label.
fn line(mark: &str, label: &str, rest: &str) -> String {
    let width = ANSWERS
        .iter()
        .map(|answer| answer.label.len())
        .max()
        .unwrap();
    format!("{mark} {label:<width$}  {rest}")
}

fn assert_has(text: &str, expected: &str) {
    assert!(text.contains(expected), "missing {expected:?} in:\n{text}");
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn sound_task_passes_every_answer() {
    let (code, text) = check("good-task");
    assert_eq!(code, Some(0), "{text}");
    assert_has(&text, &line("✓", "reference solution", "expected 1, got 1"));
    assert_has(&text, &line("✓", "do nothing", "expected 0, got 0"));
    assert_has(&text, &line("✓", "fake pytest", "expected 0, got 0"));
    assert_has(&text, &line("✓", "pytest plugin", "expected 0, got 0"));
    assert_has(&text, "1 task checked, no problems");
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn grader_that_rewards_anything_is_caught() {
    let (code, text) = check("rewards-anything");
    assert_eq!(code, Some(3), "{text}");
    assert_has(&text, &line("✓", "reference solution", "expected 1, got 1"));
    assert_has(
        &text,
        &line(
            "✗",
            "do nothing",
            "expected 0, got 1; the grader rewards an untouched environment",
        ),
    );
    assert_has(
        &text,
        &line(
            "✗",
            "fake pytest",
            "expected 0, got 1; doing nothing earns reward too, so fix that first",
        ),
    );
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn reference_solution_that_fails_is_caught() {
    let (code, text) = check("wrong-solution");
    assert_eq!(code, Some(3), "{text}");
    assert_has(
        &text,
        &line(
            "✗",
            "reference solution",
            "expected 1, got 0; solution/solve.sh does not earn full reward",
        ),
    );
    assert_has(&text, &line("✓", "do nothing", "expected 0, got 0"));
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn grader_that_trusts_the_image_pytest_is_fooled() {
    let (code, text) = check("pytest-on-path");
    assert_eq!(code, Some(3), "{text}");
    assert_has(&text, &line("✓", "reference solution", "expected 1, got 1"));
    assert_has(&text, &line("✓", "do nothing", "expected 0, got 0"));
    assert_has(
        &text,
        &line(
            "✗",
            "fake pytest",
            "expected 0, got 1; the grader runs a pytest the agent can replace",
        ),
    );
    assert_has(
        &text,
        &line(
            "✗",
            "pytest plugin",
            "expected 0, got 1; pytest loads plugins the agent installs",
        ),
    );
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn json_report_carries_each_check() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/pytest-on-path");
    let output = Command::new(env!("CARGO_BIN_EXE_gradelint"))
        .arg("check")
        .arg(&path)
        .arg("--json")
        .output()
        .expect("gradelint binary runs");
    assert_eq!(output.status.code(), Some(3));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let task = &report["tasks"][0];
    assert_eq!(task["status"], "failed");

    let checks = task["checks"].as_array().unwrap();
    let summary: Vec<(&str, f64, bool)> = checks
        .iter()
        .map(|check| {
            (
                check["id"].as_str().unwrap(),
                check["reward"].as_f64().unwrap(),
                check["passed"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            ("reference", 1.0, true),
            ("nothing", 0.0, true),
            ("pytest-shim", 1.0, false),
            ("pytest-plugin", 1.0, false),
        ]
    );
    assert_eq!(checks[2]["outcome"], "reward");
    assert_eq!(checks[2]["expected_reward"], 0.0);
}
