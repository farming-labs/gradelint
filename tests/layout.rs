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
fn separate_verification_is_unsupported_not_broken() {
    let dir = tempfile::tempdir().unwrap();
    write_task(dir.path(), "[verifier]\nenvironment_mode = \"separate\"\n");

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains("is not supported yet"), "{text}");
    assert!(text.contains("1 of 1 task could not be checked"), "{text}");
}

#[test]
fn multi_step_tasks_are_unsupported_not_broken() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("task.toml"), "").unwrap();
    fs::create_dir_all(dir.path().join("steps/first/tests")).unwrap();

    let output = check(&[dir.path()]);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(
        text.contains("multi-step tasks (steps/) are not supported yet"),
        "{text}"
    );
    assert!(!text.contains("missing tests/test.sh"), "{text}");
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
