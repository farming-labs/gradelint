use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Layout tests never reach Docker: a missing container CLI stops every
/// valid task right after its layout passes.
fn gradelint(args: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_gradelint"))
        .args(args)
        .env("GRADELINT_DOCKER", "gradelint-no-such-docker")
        .output()
        .expect("gradelint binary runs")
}

fn check(paths: &[&Path]) -> Output {
    let mut args = vec![std::ffi::OsStr::new("check")];
    args.extend(paths.iter().map(|path| path.as_os_str()));
    gradelint(&args)
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

/// Writes a complete task whose `task.toml` holds `toml`.
fn write_task(dir: &Path, toml: &str) {
    fs::create_dir_all(dir.join("environment")).unwrap();
    fs::create_dir_all(dir.join("solution")).unwrap();
    fs::create_dir_all(dir.join("tests")).unwrap();
    fs::write(dir.join("instruction.md"), "Do the thing.\n").unwrap();
    fs::write(dir.join("task.toml"), toml).unwrap();
    fs::write(dir.join("environment/Dockerfile"), "FROM alpine:3.20\n").unwrap();
    fs::write(dir.join("solution/solve.sh"), "#!/bin/sh\n").unwrap();
    fs::write(dir.join("tests/test.sh"), "#!/bin/sh\n").unwrap();
}

#[test]
fn complete_task_passes_layout_before_grading() {
    let output = check(&[&fixture("good-task")]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains("✓ layout"), "{text}");
    assert!(
        text.contains("not checked: gradelint-no-such-docker is not installed"),
        "{text}"
    );
    assert!(text.contains("1 of 1 task could not be checked"), "{text}");
}

#[test]
fn missing_path_is_a_usage_error() {
    let output = check(&[Path::new("does/not/exist")]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("does/not/exist does not exist"));
}

#[test]
fn folder_without_tasks_is_a_usage_error() {
    let dir = tempfile::tempdir().unwrap();
    let output = check(&[dir.path()]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("no Harbor tasks found"));
}

#[test]
fn every_layout_problem_is_reported_at_once() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("instruction.md"), "Do the thing.\n").unwrap();

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("missing task.toml"), "{text}");
    assert!(text.contains("missing environment/Dockerfile"), "{text}");
    assert!(text.contains("missing tests/test.sh"), "{text}");
    assert!(text.contains("missing solution/solve.sh"), "{text}");
    assert!(text.contains("1 of 1 task with problems"), "{text}");
}

#[test]
fn invalid_task_toml_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    write_task(dir.path(), "[agent\ntimeout_sec = 60\n");

    let output = check(&[dir.path()]);
    assert_eq!(output.status.code(), Some(3));
    assert!(stdout(&output).contains("task.toml is not valid"));
}

#[test]
fn docker_image_replaces_the_dockerfile() {
    let dir = tempfile::tempdir().unwrap();
    write_task(
        dir.path(),
        "[environment]\ndocker_image = \"python:3.12-slim\"\n",
    );
    fs::remove_file(dir.path().join("environment/Dockerfile")).unwrap();

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains("✓ layout"), "{text}");
}

#[test]
fn separate_verification_passes_layout() {
    let dir = tempfile::tempdir().unwrap();
    write_task(
        dir.path(),
        "artifacts = [\"/app/out.txt\", { source = \"/app/build\", exclude = [\"*.o\"] }]\n\
         [verifier]\nenvironment_mode = \"separate\"\n",
    );

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains("✓ layout"), "{text}");
    assert!(!text.contains("is not supported yet"), "{text}");
}

#[test]
fn verifier_image_brings_its_own_tests() {
    let dir = tempfile::tempdir().unwrap();
    write_task(
        dir.path(),
        "[verifier.environment]\ndocker_image = \"example/grader:1\"\n",
    );
    fs::remove_file(dir.path().join("tests/test.sh")).unwrap();

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains("✓ layout"), "{text}");
    assert!(!text.contains("missing tests/test.sh"), "{text}");
}

#[test]
fn shared_mode_conflicts_with_a_verifier_environment() {
    let dir = tempfile::tempdir().unwrap();
    write_task(
        dir.path(),
        "[verifier]\nenvironment_mode = \"shared\"\n\
         [verifier.environment]\ndocker_image = \"example/grader:1\"\n",
    );

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(
        text.contains("can't be combined with [verifier.environment]"),
        "{text}"
    );
}

#[test]
fn artifacts_must_be_absolute_container_paths() {
    let dir = tempfile::tempdir().unwrap();
    write_task(
        dir.path(),
        "artifacts = [\"out.txt\", \"/app/../etc\", \"/\", \"/app/out/.\"]\n[verifier]\nenvironment_mode = \"separate\"\n",
    );

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(
        text.contains("artifacts entry \"out.txt\" is not an absolute path"),
        "{text}"
    );
    assert!(
        text.contains("artifacts entry \"/app/../etc\" contains \"..\""),
        "{text}"
    );
    assert!(
        text.contains("artifacts entry \"/\" names the whole filesystem"),
        "{text}"
    );
    assert!(!text.contains("/app/out/."), "{text}");
}

#[test]
fn sidecar_artifacts_are_unsupported() {
    let dir = tempfile::tempdir().unwrap();
    write_task(
        dir.path(),
        "artifacts = [{ source = \"/data/dump.sql\", service = \"db\" }]\n\
         [verifier]\nenvironment_mode = \"separate\"\n",
    );

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(
        text.contains("artifacts from docker-compose service \"db\""),
        "{text}"
    );
}

#[test]
fn compose_environments_pass_layout() {
    // An agent environment, and a verifier that brings its own compose file.
    let dir = tempfile::tempdir().unwrap();
    write_task(dir.path(), "[verifier]\nenvironment_mode = \"separate\"\n");
    fs::write(
        dir.path().join("environment/docker-compose.yaml"),
        "services:\n  db:\n    image: postgres:16\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("tests/docker-compose.yaml"),
        "services: {}\n",
    )
    .unwrap();
    fs::remove_file(dir.path().join("tests/test.sh")).unwrap();

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains("✓ layout"), "{text}");
    assert!(!text.contains("not supported yet"), "{text}");
}

#[test]
fn compose_yml_is_not_read_by_harbor() {
    let dir = tempfile::tempdir().unwrap();
    write_task(dir.path(), "");
    fs::remove_file(dir.path().join("environment/Dockerfile")).unwrap();
    fs::write(
        dir.path().join("environment/docker-compose.yml"),
        "services: {}\n",
    )
    .unwrap();

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("so rename docker-compose.yml"), "{text}");
}

/// Writes a two-step task: steps one and two, each complete.
fn write_steps(dir: &Path, toml: &str) {
    fs::create_dir_all(dir.join("environment")).unwrap();
    fs::write(dir.join("environment/Dockerfile"), "FROM alpine:3.20\n").unwrap();
    fs::write(dir.join("task.toml"), toml).unwrap();
    for step in ["one", "two"] {
        let step_dir = dir.join("steps").join(step);
        fs::create_dir_all(step_dir.join("solution")).unwrap();
        fs::create_dir_all(step_dir.join("tests")).unwrap();
        fs::write(step_dir.join("instruction.md"), "Do it.\n").unwrap();
        fs::write(step_dir.join("solution/solve.sh"), "#!/bin/sh\n").unwrap();
        fs::write(step_dir.join("tests/test.sh"), "#!/bin/sh\n").unwrap();
    }
}

#[test]
fn multi_step_tasks_pass_layout() {
    let dir = tempfile::tempdir().unwrap();
    write_steps(
        dir.path(),
        "multi_step_reward_strategy = \"final\"\n\
         [[steps]]\nname = \"one\"\nmin_reward = 1.0\n\
         [[steps]]\nname = \"two\"\n",
    );

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains("✓ layout"), "{text}");
    assert!(!text.contains("missing instruction.md"), "{text}");
}

#[test]
fn every_step_needs_its_pieces() {
    let dir = tempfile::tempdir().unwrap();
    write_steps(
        dir.path(),
        "[[steps]]\nname = \"one\"\n[[steps]]\nname = \"two\"\n[[steps]]\nname = \"three\"\n",
    );
    fs::remove_file(dir.path().join("steps/two/instruction.md")).unwrap();
    fs::remove_file(dir.path().join("steps/two/solution/solve.sh")).unwrap();
    fs::remove_file(dir.path().join("steps/two/tests/test.sh")).unwrap();

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("missing steps/two/instruction.md"), "{text}");
    assert!(
        text.contains("missing steps/two/solution/solve.sh"),
        "{text}"
    );
    assert!(text.contains("missing steps/two/tests/test.sh"), "{text}");
    assert!(
        text.contains("[[steps]] name \"three\" has no steps/three/ folder"),
        "{text}"
    );
}

#[test]
fn shared_tests_stand_in_for_a_step_grader() {
    let dir = tempfile::tempdir().unwrap();
    write_steps(
        dir.path(),
        "[[steps]]\nname = \"one\"\n[[steps]]\nname = \"two\"\n",
    );
    fs::remove_file(dir.path().join("steps/two/tests/test.sh")).unwrap();
    fs::create_dir_all(dir.path().join("tests")).unwrap();
    fs::write(dir.path().join("tests/test.sh"), "#!/bin/sh\n").unwrap();

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains("✓ layout"), "{text}");
}

#[test]
fn steps_folder_needs_declared_steps() {
    let dir = tempfile::tempdir().unwrap();
    write_steps(dir.path(), "");

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("task.toml declares no [[steps]]"), "{text}");
}

#[test]
fn per_step_verifier_environments_are_unsupported() {
    let dir = tempfile::tempdir().unwrap();
    write_steps(
        dir.path(),
        "[[steps]]\nname = \"one\"\n[steps.verifier]\nenvironment_mode = \"separate\"\n\
         [[steps]]\nname = \"two\"\n",
    );

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(
        text.contains("step one: a per-step verifier environment or a mode other than the task's"),
        "{text}"
    );
}

#[test]
fn a_step_may_restate_the_task_mode() {
    let dir = tempfile::tempdir().unwrap();
    write_steps(
        dir.path(),
        "[[steps]]\nname = \"one\"\n[steps.verifier]\nenvironment_mode = \"shared\"\n\
         [[steps]]\nname = \"two\"\n",
    );

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains("✓ layout"), "{text}");
}

#[test]
fn step_names_must_be_unique_folders() {
    let dir = tempfile::tempdir().unwrap();
    write_steps(
        dir.path(),
        "[[steps]]\nname = \"one\"\n[[steps]]\nname = \"one\"\n[[steps]]\nname = \"..\"\n",
    );

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("name \"one\" appears twice"), "{text}");
    assert!(
        text.contains("name \"..\" has no steps/../ folder"),
        "{text}"
    );
}

#[test]
fn unknown_verifier_mode_is_a_problem() {
    let dir = tempfile::tempdir().unwrap();
    write_task(dir.path(), "[verifier]\nenvironment_mode = \"remote\"\n");

    let output = check(&[dir.path()]);
    assert_eq!(output.status.code(), Some(3));
    assert!(stdout(&output).contains("\"remote\" is not a Harbor mode"));
}

#[test]
fn folder_of_tasks_is_checked_in_name_order() {
    let dir = tempfile::tempdir().unwrap();
    write_task(&dir.path().join("b-task"), "");
    fs::create_dir_all(dir.path().join("a-task")).unwrap();
    fs::write(dir.path().join("a-task/instruction.md"), "Do it.\n").unwrap();
    fs::create_dir_all(dir.path().join("not-a-task")).unwrap();

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    let a = text.find("a-task").expect("a-task is listed");
    let b = text.find("b-task").expect("b-task is listed");
    assert!(a < b, "{text}");
    assert!(!text.contains("not-a-task"), "{text}");
    assert!(
        text.contains("1 of 2 tasks could not be checked; 1 with problems"),
        "{text}"
    );
}

#[test]
fn json_report_lists_every_problem_with_its_code() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("instruction.md"), "Do the thing.\n").unwrap();

    let output = gradelint(&[
        std::ffi::OsStr::new("check"),
        dir.path().as_os_str(),
        std::ffi::OsStr::new("--json"),
    ]);
    assert_eq!(output.status.code(), Some(3));
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout is one JSON document");

    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["summary"]["tasks"], 1);
    assert_eq!(report["summary"]["with_problems"], 1);
    assert_eq!(report["summary"]["exit_code"], 3);
    let task = &report["tasks"][0];
    assert_eq!(task["status"], "invalid");
    assert_eq!(task["layout_ok"], false);
    let codes: Vec<&str> = task["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|problem| problem["code"].as_str().unwrap())
        .collect();
    assert_eq!(
        codes,
        [
            "missing_task_toml",
            "missing_environment",
            "missing_grader",
            "missing_solution"
        ]
    );
}

#[test]
fn json_report_marks_tasks_docker_could_not_check() {
    let output = gradelint(&[
        std::ffi::OsStr::new("check"),
        fixture("good-task").as_os_str(),
        std::ffi::OsStr::new("--json"),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let task = &report["tasks"][0];
    assert_eq!(task["status"], "unchecked");
    assert_eq!(task["layout_ok"], true);
    assert!(
        task["reasons"][0]
            .as_str()
            .unwrap()
            .contains("is not installed")
    );
    assert_eq!(report["summary"]["exit_code"], 1);
}

#[test]
fn wrong_answers_need_a_script_and_a_plain_name() {
    let dir = tempfile::tempdir().unwrap();
    write_task(dir.path(), "");
    fs::create_dir_all(dir.path().join("wrong/no-script")).unwrap();
    fs::create_dir_all(dir.path().join("wrong/two words")).unwrap();
    fs::write(dir.path().join("wrong/two words/solve.sh"), "#!/bin/sh\n").unwrap();
    fs::write(dir.path().join("wrong/README.md"), "notes\n").unwrap();

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("wrong/no-script has no solve.sh"), "{text}");
    assert!(
        text.contains("wrong/two words has a name gradelint can't report"),
        "{text}"
    );
}

#[test]
fn valid_wrong_answers_pass_layout() {
    let dir = tempfile::tempdir().unwrap();
    write_task(dir.path(), "");
    fs::create_dir_all(dir.path().join("wrong/multiply")).unwrap();
    fs::write(dir.path().join("wrong/multiply/solve.sh"), "#!/bin/sh\n").unwrap();

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains("✓ layout"), "{text}");
}

#[test]
fn unreadable_wrong_folder_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    write_task(dir.path(), "");
    fs::write(dir.path().join("wrong"), "not a folder\n").unwrap();

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("could not read wrong/"), "{text}");
}

#[test]
fn limits_must_be_positive_numbers() {
    let dir = tempfile::tempdir().unwrap();
    write_task(dir.path(), "[environment]\ncpus = \"two\"\nmemory_mb = 0\n");

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(
        text.contains("[environment] cpus must be a positive number"),
        "{text}"
    );
    assert!(
        text.contains("[environment] memory_mb must be a positive number"),
        "{text}"
    );
}
