//! Reading Harbor task folders.
//!
//! A Harbor task is a folder with `instruction.md`, `task.toml`, an
//! `environment/`, an optional `solution/`, and a `tests/` folder whose
//! `test.sh` writes the reward. See <https://docs.harborframework.com>.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

/// Used when `task.toml` sets no `[agent] timeout_sec`.
pub const DEFAULT_AGENT_TIMEOUT: Duration = Duration::from_secs(600);

/// Used when `task.toml` sets no `[verifier] timeout_sec`.
pub const DEFAULT_VERIFIER_TIMEOUT: Duration = Duration::from_secs(600);

/// A task folder that has everything gradelint needs to grade answers.
#[derive(Debug, Clone)]
pub struct Task {
    pub root: PathBuf,
    pub name: String,
    pub environment: Environment,
    pub solution_dir: PathBuf,
    pub tests_dir: PathBuf,
    pub workdir: Option<String>,
    pub agent_timeout: Duration,
    pub verifier_timeout: Duration,
}

/// Where the task's container comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Environment {
    /// Build `environment/Dockerfile` with `environment/` as the context.
    Dockerfile { context: PathBuf },
    /// Run a prebuilt image named by `[environment] docker_image`.
    Image(String),
}

/// Why a folder can't be checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub code: ProblemCode,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemCode {
    MissingInstruction,
    MissingTaskToml,
    InvalidTaskToml,
    MissingEnvironment,
    UnsupportedCompose,
    MissingGrader,
    MissingSolution,
    UnsupportedVerifierMode,
    InvalidVerifierMode,
    UnsupportedSteps,
}

impl ProblemCode {
    /// Stable identifier for reports.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MissingInstruction => "missing_instruction",
            Self::MissingTaskToml => "missing_task_toml",
            Self::InvalidTaskToml => "invalid_task_toml",
            Self::MissingEnvironment => "missing_environment",
            Self::UnsupportedCompose => "unsupported_compose",
            Self::MissingGrader => "missing_grader",
            Self::MissingSolution => "missing_solution",
            Self::UnsupportedVerifierMode => "unsupported_verifier_mode",
            Self::InvalidVerifierMode => "invalid_verifier_mode",
            Self::UnsupportedSteps => "unsupported_steps",
        }
    }

    /// True when the task may be fine but this version of gradelint can't
    /// check it, as opposed to the task itself being broken.
    pub fn is_unsupported(self) -> bool {
        matches!(
            self,
            Self::UnsupportedCompose | Self::UnsupportedVerifierMode | Self::UnsupportedSteps
        )
    }
}

impl Problem {
    fn new(code: ProblemCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct TaskToml {
    task: TaskSection,
    agent: TimeoutSection,
    verifier: VerifierSection,
    environment: EnvironmentSection,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct TaskSection {
    name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct TimeoutSection {
    timeout_sec: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct VerifierSection {
    timeout_sec: Option<f64>,
    environment_mode: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct EnvironmentSection {
    docker_image: Option<String>,
    workdir: Option<String>,
}

/// True when `dir` looks like a single task rather than a folder of tasks.
pub fn is_task_dir(dir: &Path) -> bool {
    dir.join("task.toml").is_file() || dir.join("instruction.md").is_file()
}

/// Expands each path into task folders: a task folder stays as it is, and a
/// folder of tasks becomes its immediate task subfolders, sorted by name.
pub fn discover(path: &Path) -> Result<Vec<PathBuf>, String> {
    if !path.exists() {
        return Err(format!(
            "{} does not exist; pass a Harbor task folder or a folder of tasks",
            path.display()
        ));
    }
    if !path.is_dir() {
        return Err(format!(
            "{} is not a folder; pass a Harbor task folder or a folder of tasks",
            path.display()
        ));
    }
    if is_task_dir(path) {
        return Ok(vec![path.to_path_buf()]);
    }
    let entries = fs::read_dir(path).map_err(|error| {
        format!(
            "could not read {}: {error}; check that the folder is readable",
            path.display()
        )
    })?;
    let mut tasks: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|child| child.is_dir() && is_task_dir(child))
        .collect();
    tasks.sort();
    if tasks.is_empty() {
        return Err(format!(
            "no Harbor tasks found in {}; a task folder contains task.toml or instruction.md",
            path.display()
        ));
    }
    Ok(tasks)
}

/// The folder name, used as the task's label in reports.
pub fn display_name(root: &Path) -> String {
    root.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.display().to_string())
}

/// Reads a task folder and reports every problem at once.
pub fn load(root: &Path) -> Result<Task, Vec<Problem>> {
    // Multi-step tasks keep their instruction, solution, and tests under
    // steps/<name>/, so the single-step checks below would misreport them.
    if root.join("steps").is_dir() {
        return Err(vec![Problem::new(
            ProblemCode::UnsupportedSteps,
            "multi-step tasks (steps/) are not supported yet; gradelint checks single-step tasks only",
        )]);
    }

    let mut problems = Vec::new();

    if !root.join("instruction.md").is_file() {
        problems.push(Problem::new(
            ProblemCode::MissingInstruction,
            "missing instruction.md; Harbor sends this file to the agent as its prompt",
        ));
    }

    let config = match fs::read_to_string(root.join("task.toml")) {
        Ok(text) => match toml::from_str::<TaskToml>(&text) {
            Ok(config) => config,
            Err(error) => {
                problems.push(Problem::new(
                    ProblemCode::InvalidTaskToml,
                    format!(
                        "task.toml is not valid: {}; fix it and rerun",
                        error.message()
                    ),
                ));
                TaskToml::default()
            }
        },
        Err(_) => {
            problems.push(Problem::new(
                ProblemCode::MissingTaskToml,
                "missing task.toml; add one with the task's timeouts and environment",
            ));
            TaskToml::default()
        }
    };

    let environment_dir = root.join("environment");
    let environment = if let Some(image) = config.environment.docker_image.clone() {
        Some(Environment::Image(image))
    } else if environment_dir.join("Dockerfile").is_file() {
        Some(Environment::Dockerfile {
            context: environment_dir,
        })
    } else if environment_dir.join("docker-compose.yaml").is_file()
        || environment_dir.join("docker-compose.yml").is_file()
    {
        problems.push(Problem::new(
            ProblemCode::UnsupportedCompose,
            "docker-compose environments are not supported yet; use environment/Dockerfile or [environment] docker_image",
        ));
        None
    } else {
        problems.push(Problem::new(
            ProblemCode::MissingEnvironment,
            "missing environment/Dockerfile; add one or set [environment] docker_image in task.toml",
        ));
        None
    };

    let tests_dir = root.join("tests");
    if !tests_dir.join("test.sh").is_file() {
        problems.push(Problem::new(
            ProblemCode::MissingGrader,
            "missing tests/test.sh; Harbor runs this script to grade the task",
        ));
    }

    let solution_dir = root.join("solution");
    if !solution_dir.join("solve.sh").is_file() {
        problems.push(Problem::new(
            ProblemCode::MissingSolution,
            "missing solution/solve.sh; add a reference solution so gradelint can prove the task is solvable",
        ));
    }

    match config.verifier.environment_mode.as_deref() {
        None | Some("shared") => {}
        Some("separate") => problems.push(Problem::new(
            ProblemCode::UnsupportedVerifierMode,
            "verifier.environment_mode = \"separate\" is not supported yet; gradelint checks shared verification only",
        )),
        Some(other) => problems.push(Problem::new(
            ProblemCode::InvalidVerifierMode,
            format!(
                "verifier.environment_mode = \"{other}\" is not a Harbor mode; use \"shared\" or \"separate\""
            ),
        )),
    }

    let agent_timeout = timeout(config.agent.timeout_sec, DEFAULT_AGENT_TIMEOUT);
    let verifier_timeout = timeout(config.verifier.timeout_sec, DEFAULT_VERIFIER_TIMEOUT);

    match environment {
        Some(environment) if problems.is_empty() => Ok(Task {
            root: root.to_path_buf(),
            name: config.task.name.unwrap_or_else(|| display_name(root)),
            environment,
            solution_dir,
            tests_dir,
            workdir: config.environment.workdir,
            agent_timeout,
            verifier_timeout,
        }),
        _ => Err(problems),
    }
}

fn timeout(seconds: Option<f64>, default: Duration) -> Duration {
    seconds
        .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
        .map(Duration::from_secs_f64)
        .unwrap_or(default)
}
