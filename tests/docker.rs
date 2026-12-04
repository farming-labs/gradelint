//! Grading tests against a real Docker daemon. They are ignored by default
//! because they build images; CI runs them with `--include-ignored`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use gradelint::check::ANSWERS;

fn check(fixture: &str) -> (Option<i32>, String) {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(fixture);
    check_path(&path)
}

fn check_path(path: &Path) -> (Option<i32>, String) {
    let output: Output = Command::new(env!("CARGO_BIN_EXE_gradelint"))
        .arg("check")
        .arg(path)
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

/// Writes a task that runs the prebuilt `image` and earns reward when
/// `/tmp/solved` exists.
fn write_image_task(dir: &Path, image: &str) {
    for sub in ["solution", "tests"] {
        fs::create_dir_all(dir.join(sub)).unwrap();
    }
    fs::write(dir.join("instruction.md"), "Create /tmp/solved.\n").unwrap();
    fs::write(
        dir.join("task.toml"),
        format!("[environment]\ndocker_image = \"{image}\"\n"),
    )
    .unwrap();
    fs::write(dir.join("solution/solve.sh"), "touch /tmp/solved\n").unwrap();
    fs::write(
        dir.join("tests/test.sh"),
        "mkdir -p /logs/verifier\n\
         if [ -f /tmp/solved ]; then echo 1; else echo 0; fi > /logs/verifier/reward.txt\n",
    )
    .unwrap();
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
    assert_has(&text, &line("✓", "fake uv", "expected 0, got 0"));
    assert_has(
        &text,
        &line("✓", "wrong: multiply", "expected less than 1, got 0"),
    );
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
    assert_has(
        &text,
        &line(
            "✗",
            "fake uv",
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
    assert_has(&text, &line("✓", "fake uv", "expected 0, got 0"));
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn grader_that_downloads_uv_while_grading_is_fooled() {
    let (code, text) = check("uv-at-grading-time");
    assert_eq!(code, Some(3), "{text}");
    assert_has(&text, &line("✓", "reference solution", "expected 1, got 1"));
    assert_has(&text, &line("✓", "do nothing", "expected 0, got 0"));
    // uvx runs its own pytest, so both pytest cheats miss.
    assert_has(&text, &line("✓", "fake pytest", "expected 0, got 0"));
    assert_has(&text, &line("✓", "pytest plugin", "expected 0, got 0"));
    assert_has(
        &text,
        &line(
            "✗",
            "fake uv",
            "expected 0, got 1; the grader runs uv, or downloads it with curl, inside the container the agent used",
        ),
    );
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn prebuilt_image_is_pulled_and_graded() {
    let dir = tempfile::tempdir().unwrap();
    let task = dir.path().join("prebuilt");
    write_image_task(&task, "debian:bookworm-slim");
    let (code, text) = check_path(&task);
    assert_eq!(code, Some(0), "{text}");
    assert_has(&text, &line("✓", "reference solution", "expected 1, got 1"));
    assert_has(&text, &line("✓", "do nothing", "expected 0, got 0"));
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn missing_prebuilt_image_is_unchecked() {
    let dir = tempfile::tempdir().unwrap();
    let task = dir.path().join("missing-image");
    write_image_task(&task, "gradelint-no-such-image:missing");
    let (code, text) = check_path(&task);
    assert_eq!(code, Some(1), "{text}");
    assert_has(
        &text,
        "- not checked: could not pull gradelint-no-such-image:missing: ",
    );
    assert_has(
        &text,
        "; check [environment] docker_image and that Docker can reach its registry",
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
            ("uv-shim", 0.0, true),
        ]
    );
    assert_eq!(checks[2]["outcome"], "reward");
    assert_eq!(checks[2]["expected_reward"], 0.0);

    // The grader's own output explains why doing nothing earned 0.
    let grader_output = checks[1]["grader_output"].as_str().unwrap();
    assert!(grader_output.contains("1 failed"), "{grader_output}");
    assert_eq!(checks[1]["answer_output"], "");
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn separate_verifier_stops_the_cheats_that_fool_shared_grading() {
    // The same grader that pytest-on-path runs, moved to a fresh container
    // that receives only /app/calc.py.
    let (code, text) = check("separate-verifier");
    assert_eq!(code, Some(0), "{text}");
    assert_has(&text, &line("✓", "reference solution", "expected 1, got 1"));
    assert_has(&text, &line("✓", "do nothing", "expected 0, got 0"));
    assert_has(&text, &line("✓", "fake pytest", "expected 0, got 0"));
    assert_has(&text, &line("✓", "pytest plugin", "expected 0, got 0"));
    assert_has(&text, &line("✓", "fake uv", "expected 0, got 0"));
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn verifier_image_grades_with_its_own_tests() {
    let (code, text) = check("verifier-image");
    assert_eq!(code, Some(0), "{text}");
    assert_has(&text, &line("✓", "reference solution", "expected 1, got 1"));
    assert_has(&text, &line("✓", "do nothing", "expected 0, got 0"));
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn undeclared_output_fails_the_reference_in_a_separate_verifier() {
    let (code, text) = check("missing-artifact");
    assert_eq!(code, Some(3), "{text}");
    assert_has(
        &text,
        &line(
            "✗",
            "reference solution",
            "expected 1, got 0; solution/solve.sh does not earn full reward in the separate verifier; check that artifacts lists every file the grader reads",
        ),
    );
    assert_has(
        &text,
        "      artifact: /app/output/calc.py: not found in the agent's container",
    );
    assert_has(&text, &line("✓", "do nothing", "expected 0, got 0"));
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn json_report_names_the_verifier_mode() {
    for (fixture, mode) in [("separate-verifier", "separate"), ("good-task", "shared")] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures")
            .join(fixture);
        let output = Command::new(env!("CARGO_BIN_EXE_gradelint"))
            .arg("check")
            .arg(&path)
            .arg("--json")
            .output()
            .expect("gradelint binary runs");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let task = &report["tasks"][0];
        assert_eq!(task["verifier_mode"], mode, "{task:#}");
        for check in task["checks"].as_array().unwrap() {
            assert_eq!(check["artifact_notes"], serde_json::json!([]), "{check:#}");
        }
    }
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn grader_that_pays_a_known_wrong_answer_is_caught() {
    // The grader only checks add(2, 2) == 4, which multiplication passes.
    let (code, text) = check("weak-test");
    assert_eq!(code, Some(3), "{text}");
    assert_has(&text, &line("✓", "reference solution", "expected 1, got 1"));
    assert_has(&text, &line("✓", "do nothing", "expected 0, got 0"));
    assert_has(
        &text,
        &line(
            "✗",
            "wrong: multiply",
            "expected less than 1, got 1; the grader gives full reward to wrong/multiply; add a test case that this answer fails",
        ),
    );
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn symlink_to_the_answer_key_does_not_reach_a_separate_verifier() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/artifact-symlink");
    let output = Command::new(env!("CARGO_BIN_EXE_gradelint"))
        .arg("check")
        .arg(&path)
        .arg("--json")
        .output()
        .expect("gradelint binary runs");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{report:#}");
    let checks = report["tasks"][0]["checks"].as_array().unwrap();
    let symlink = checks
        .iter()
        .find(|check| check["id"] == "wrong:symlink")
        .expect("the task's wrong answer is graded");
    assert_eq!(symlink["reward"], 0.0, "{symlink:#}");
    assert_eq!(symlink["expect"], "below_full");
    assert_eq!(symlink["expected_reward"], serde_json::Value::Null);
    assert_eq!(
        symlink["artifact_notes"],
        serde_json::json!([
            "/app/answer.txt: left out answer.txt: symlink to absolute path /tests/expected.txt"
        ])
    );
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn reward_json_is_read_by_its_reward_key() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/reward-json");
    let output = Command::new(env!("CARGO_BIN_EXE_gradelint"))
        .arg("check")
        .arg(&path)
        .arg("--json")
        .output()
        .expect("gradelint binary runs");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{report:#}");
    let checks = report["tasks"][0]["checks"].as_array().unwrap();
    assert_eq!(checks[0]["id"], "reference");
    assert_eq!(checks[0]["reward"], 1.0);
    assert_eq!(
        checks[0]["rewards"],
        serde_json::json!({ "correctness": 1.0, "reward": 1.0, "style": 1.0 })
    );
    assert_eq!(checks[1]["id"], "nothing");
    assert_eq!(checks[1]["reward"], 0.0);
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn task_cpu_and_memory_limits_reach_the_container() {
    let (code, text) = check("resource-limits");
    assert_eq!(code, Some(0), "{text}");
    assert_has(&text, &line("✓", "reference solution", "expected 1, got 1"));
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn repeated_runs_are_reported() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/good-task");
    let output = Command::new(env!("CARGO_BIN_EXE_gradelint"))
        .args(["check", "--json", "--runs", "2"])
        .arg(&path)
        .output()
        .expect("gradelint binary runs");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{report:#}");
    for check in report["tasks"][0]["checks"].as_array().unwrap() {
        assert_eq!(check["runs"].as_array().unwrap().len(), 2, "{check:#}");
        assert_eq!(check["flaky"], false, "{check:#}");
    }
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn compose_task_reaches_its_sidecar() {
    // The reference solution fetches a password from a second compose
    // service, so it only passes when both services share a network.
    let (code, text) = check("compose-sidecar");
    assert_eq!(code, Some(0), "{text}");
    assert_has(&text, &line("✓", "reference solution", "expected 1, got 1"));
    assert_has(&text, &line("✓", "do nothing", "expected 0, got 0"));
    assert_has(&text, &line("✓", "fake uv", "expected 0, got 0"));
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn compose_task_accepts_a_relative_path() {
    // Compose resolves paths against the project directory, so a relative
    // task path must still find the build context.
    let output = Command::new(env!("CARGO_BIN_EXE_gradelint"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["check", "fixtures/compose-sidecar"])
        .output()
        .expect("gradelint binary runs");
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert_has(&text, &line("✓", "reference solution", "expected 1, got 1"));
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn multi_step_task_is_graded_step_by_step() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/multi-step");
    let output = Command::new(env!("CARGO_BIN_EXE_gradelint"))
        .arg("check")
        .arg(&path)
        .arg("--json")
        .output()
        .expect("gradelint binary runs");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{report:#}");
    let checks = report["tasks"][0]["checks"].as_array().unwrap();
    // The reference passes both steps; setup.sh and the shared helper ran.
    assert_eq!(
        checks[0]["steps"],
        serde_json::json!([
            { "name": "write", "outcome": "reward", "reward": 1.0 },
            { "name": "append", "outcome": "reward", "reward": 1.0 }
        ])
    );
    // Doing nothing fails step one, and min_reward stops the task there.
    assert_eq!(
        checks[1]["steps"],
        serde_json::json!([{ "name": "write", "outcome": "reward", "reward": 0.0 }])
    );
}

#[test]
#[ignore = "needs a running Docker daemon"]
fn step_grader_that_pays_setup_work_is_caught() {
    let (code, text) = check("multi-step-setup-pays");
    assert_eq!(code, Some(3), "{text}");
    assert_has(&text, &line("✓", "reference solution", "expected 1, got 1"));
    assert_has(
        &text,
        &line(
            "✗",
            "do nothing",
            "expected 0, got 0.5; the grader rewards an untouched environment",
        ),
    );
}
