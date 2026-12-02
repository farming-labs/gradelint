//! Grading tests against a real Docker daemon. They are ignored by default
//! because they build images; CI runs them with `--include-ignored`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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

#[test]
#[ignore = "needs a running Docker daemon"]
fn sound_task_passes_every_answer() {
    let (code, text) = check("good-task");
    assert_eq!(code, Some(0), "{text}");
    assert!(
        text.contains("✓ reference solution  expected 1, got 1"),
        "{text}"
    );
    assert!(
        text.contains("✓ do nothing          expected 0, got 0"),
        "{text}"
    );
    assert!(text.contains("1 task checked, no problems"), "{text}");
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn grader_that_rewards_anything_is_caught() {
    let (code, text) = check("rewards-anything");
    assert_eq!(code, Some(3), "{text}");
    assert!(text.contains("✓ reference solution"), "{text}");
    assert!(
        text.contains(
            "✗ do nothing          expected 0, got 1; the grader rewards an untouched environment"
        ),
        "{text}"
    );
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn reference_solution_that_fails_is_caught() {
    let (code, text) = check("wrong-solution");
    assert_eq!(code, Some(3), "{text}");
    assert!(
        text.contains(
            "✗ reference solution  expected 1, got 0; solution/solve.sh does not earn full reward"
        ),
        "{text}"
    );
    assert!(text.contains("✓ do nothing"), "{text}");
}
