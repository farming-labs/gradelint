//! Reading Harbor task folders.
//!
//! A Harbor task is a folder with `instruction.md`, `task.toml`, an
//! `environment/`, an optional `solution/`, and a `tests/` folder whose
//! `test.sh` writes the reward. See <https://docs.harborframework.com>.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::artifacts::Artifact;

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
    pub verifier: Verifier,
    /// The task's own known-wrong answers from `wrong/<name>/`, by name.
    pub wrong_answers: Vec<WrongAnswer>,
    /// `[environment] cpus` and `memory_mb`, applied to the agent's container.
    pub resources: Resources,
    /// `[[steps]]` in order. Empty for a single-step task.
    pub steps: Vec<Step>,
    /// How a multi-step task's step rewards become its reward.
    pub reward_strategy: RewardStrategy,
}

/// One `[[steps]]` entry and its `steps/<name>/` folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub name: String,
    /// `steps/<name>/solution/`, which holds `solve.sh`.
    pub solution_dir: PathBuf,
    /// `steps/<name>/tests/`, laid over the task's `tests/` when present.
    pub tests_dir: Option<PathBuf>,
    /// `steps/<name>/workdir/`, copied into the working folder before the
    /// step; its `setup.sh` then runs.
    pub workdir_dir: Option<PathBuf>,
    pub agent_timeout: Duration,
    pub verifier_timeout: Duration,
    pub min_reward: Option<MinReward>,
    /// Extra artifacts for a separate verifier, after the task's own.
    pub artifacts: Vec<Artifact>,
}

/// A step's `min_reward`: later steps run only when it is met.
#[derive(Debug, Clone, PartialEq)]
pub enum MinReward {
    /// Compared with the `reward` key.
    Value(f64),
    /// Every named reward must meet its threshold.
    Keys(Vec<(String, f64)>),
}

/// `multi_step_reward_strategy`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RewardStrategy {
    /// The mean over the steps that were graded.
    #[default]
    Mean,
    /// The last graded step's reward.
    Final,
}

/// CPU and memory limits from an environment table. `None` means no limit.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Resources {
    pub cpus: Option<f64>,
    pub memory_mb: Option<u64>,
}

/// A known-wrong answer a task author ships in `wrong/<name>/solve.sh`.
/// It runs the way the reference solution runs, and the grader must not
/// give it full reward.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrongAnswer {
    pub name: String,
    pub dir: PathBuf,
}

/// Where `tests/test.sh` runs.
#[derive(Debug, Clone, PartialEq)]
pub enum Verifier {
    /// In the container the agent used, after `tests/` is copied to `/tests`.
    Shared,
    /// In a fresh container that gets only the declared artifacts.
    Separate(SeparateVerifier),
}

/// A verifier container of its own, as Harbor resolves it.
#[derive(Debug, Clone, PartialEq)]
pub struct SeparateVerifier {
    pub environment: Environment,
    /// True when the verifier image provides `/tests` itself, so `tests/`
    /// is not copied in.
    pub bundled_tests: bool,
    pub workdir: Option<String>,
    /// Declared `artifacts`, without the `/logs/artifacts` convention entry.
    pub artifacts: Vec<Artifact>,
    /// From `[verifier.environment]` when there is one, else `[environment]`.
    pub resources: Resources,
}

/// Where the task's container comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Environment {
    /// Build `environment/Dockerfile` with `environment/` as the context.
    Dockerfile { context: PathBuf },
    /// Run a prebuilt image named by `[environment] docker_image`.
    Image(String),
    /// Start `dir/docker-compose.yaml` with a `main` service that is built
    /// from `dir/Dockerfile`, or runs `prebuilt` when the task names an image,
    /// as Harbor does. Answers act and graders run in `main`.
    Compose {
        dir: PathBuf,
        prebuilt: Option<String>,
    },
}

/// The environment Harbor runs from `dir`: a compose project when it holds
/// `docker-compose.yaml`, else `prebuilt`, else `dir/Dockerfile`.
fn environment_in(dir: &Path, prebuilt: Option<String>) -> Option<Environment> {
    if dir.join("docker-compose.yaml").is_file() {
        Some(Environment::Compose {
            dir: dir.to_path_buf(),
            prebuilt,
        })
    } else if let Some(image) = prebuilt {
        Some(Environment::Image(image))
    } else if dir.join("Dockerfile").is_file() {
        Some(Environment::Dockerfile {
            context: dir.to_path_buf(),
        })
    } else {
        None
    }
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
    InvalidVerifierMode,
    InvalidArtifact,
    InvalidWrongAnswer,
    InvalidSteps,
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
            Self::InvalidVerifierMode => "invalid_verifier_mode",
            Self::InvalidArtifact => "invalid_artifact",
            Self::InvalidWrongAnswer => "invalid_wrong_answer",
            Self::InvalidSteps => "invalid_steps",
            Self::UnsupportedSteps => "unsupported_steps",
        }
    }

    /// True when the task may be fine but this version of gradelint can't
    /// check it, as opposed to the task itself being broken.
    pub fn is_unsupported(self) -> bool {
        matches!(self, Self::UnsupportedCompose | Self::UnsupportedSteps)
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
    artifacts: Vec<ArtifactEntry>,
    multi_step_reward_strategy: Option<String>,
    steps: Vec<StepSection>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct StepSection {
    name: String,
    agent: TimeoutSection,
    verifier: VerifierSection,
    min_reward: Option<toml::Value>,
    artifacts: Vec<ArtifactEntry>,
}

/// `artifacts` holds paths, or tables with a `source` and options.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ArtifactEntry {
    Path(String),
    Table {
        source: String,
        #[serde(default)]
        exclude: Vec<String>,
        #[serde(default)]
        service: Option<String>,
    },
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
    environment: Option<EnvironmentSection>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct EnvironmentSection {
    docker_image: Option<String>,
    workdir: Option<String>,
    /// An integer or a float in Harbor.
    cpus: Option<toml::Value>,
    memory_mb: Option<u64>,
}

impl EnvironmentSection {
    /// The limits in this table. A value Harbor would reject is reported
    /// rather than read as "no limit", which would grade under different
    /// constraints than Harbor.
    fn resources(&self, table: &str, problems: &mut Vec<Problem>) -> Resources {
        let cpus = match &self.cpus {
            None => None,
            Some(toml::Value::Integer(cpus)) => Some(*cpus as f64),
            Some(toml::Value::Float(cpus)) => Some(*cpus),
            Some(_) => Some(f64::NAN),
        };
        let cpus = match cpus {
            Some(cpus) if !(cpus.is_finite() && cpus > 0.0) => {
                problems.push(Problem::new(
                    ProblemCode::InvalidTaskToml,
                    format!("{table} cpus must be a positive number"),
                ));
                None
            }
            cpus => cpus,
        };
        if self.memory_mb == Some(0) {
            problems.push(Problem::new(
                ProblemCode::InvalidTaskToml,
                format!("{table} memory_mb must be a positive number"),
            ));
        }
        Resources {
            cpus,
            memory_mb: self.memory_mb.filter(|memory| *memory > 0),
        }
    }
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
    let mut problems = Vec::new();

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

    // Multi-step tasks keep each instruction, solution, and test under
    // steps/<name>/, and may share helpers in tests/.
    let multi_step = root.join("steps").is_dir() || !config.steps.is_empty();
    if !multi_step && !root.join("instruction.md").is_file() {
        problems.push(Problem::new(
            ProblemCode::MissingInstruction,
            "missing instruction.md; Harbor sends this file to the agent as its prompt",
        ));
    }

    let environment_dir = root.join("environment");
    let environment = environment_in(&environment_dir, config.environment.docker_image.clone());
    if environment.is_none() {
        problems.push(Problem::new(
            ProblemCode::MissingEnvironment,
            if environment_dir.join("docker-compose.yml").is_file() {
                "missing environment/Dockerfile; Harbor reads environment/docker-compose.yaml, so rename docker-compose.yml"
            } else {
                "missing environment/Dockerfile; add one or set [environment] docker_image in task.toml"
            },
        ));
    }

    let tests_dir = root.join("tests");
    let separate = verifier_mode(&config.verifier, &mut problems);
    let artifacts = artifacts(&config.artifacts, &mut problems);
    let verifier_definition = separate
        .then(|| separate_environment(&config, root))
        .flatten();
    let bundled_tests = verifier_definition
        .as_ref()
        .is_some_and(|(_, bundled)| *bundled);
    let solution_dir = root.join("solution");
    if !multi_step {
        if !bundled_tests && !tests_dir.join("test.sh").is_file() {
            problems.push(Problem::new(
                ProblemCode::MissingGrader,
                "missing tests/test.sh; Harbor runs this script to grade the task",
            ));
        }
        if !solution_dir.join("solve.sh").is_file() {
            problems.push(Problem::new(
                ProblemCode::MissingSolution,
                "missing solution/solve.sh; add a reference solution so gradelint can prove the task is solvable",
            ));
        }
    }

    let wrong_answers = wrong_answers(root, &mut problems);
    let agent_timeout = timeout(config.agent.timeout_sec, DEFAULT_AGENT_TIMEOUT);
    let verifier_timeout = timeout(config.verifier.timeout_sec, DEFAULT_VERIFIER_TIMEOUT);
    let steps = if multi_step {
        steps(
            root,
            &config,
            separate,
            bundled_tests,
            (agent_timeout, verifier_timeout),
            &mut problems,
        )
    } else {
        Vec::new()
    };
    let reward_strategy = match config.multi_step_reward_strategy.as_deref() {
        None | Some("mean") => RewardStrategy::Mean,
        Some("final") => RewardStrategy::Final,
        Some(other) => {
            problems.push(Problem::new(
                ProblemCode::InvalidSteps,
                format!(
                    "multi_step_reward_strategy = \"{other}\" is not a Harbor strategy; use \"mean\" or \"final\""
                ),
            ));
            RewardStrategy::Mean
        }
    };

    let resources = config.environment.resources("[environment]", &mut problems);
    let verifier = match verifier_definition {
        Some((environment, bundled_tests)) => Verifier::Separate(SeparateVerifier {
            environment,
            bundled_tests,
            // Harbor gives the verifier the [verifier.environment] table
            // when there is one, and a copy of [environment] otherwise.
            workdir: match &config.verifier.environment {
                Some(section) => section.workdir.clone(),
                None => config.environment.workdir.clone(),
            },
            artifacts,
            resources: match &config.verifier.environment {
                Some(section) => section.resources("[verifier.environment]", &mut problems),
                None => resources,
            },
        }),
        None => Verifier::Shared,
    };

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
            verifier,
            wrong_answers,
            resources,
            steps,
            reward_strategy,
        }),
        _ => Err(problems),
    }
}

/// Reads `[[steps]]` and checks each `steps/<name>/` folder: an
/// instruction, a reference solution, and a grader in the step's tests or
/// the task's shared tests, unless the verifier image brings its own.
fn steps(
    root: &Path,
    config: &TaskToml,
    separate: bool,
    bundled_tests: bool,
    (agent_timeout, verifier_timeout): (Duration, Duration),
    problems: &mut Vec<Problem>,
) -> Vec<Step> {
    if config.steps.is_empty() {
        problems.push(Problem::new(
            ProblemCode::InvalidSteps,
            "steps/ exists, but task.toml declares no [[steps]]; Harbor runs the steps it declares, in order",
        ));
        return Vec::new();
    }
    let shared_grader = root.join("tests/test.sh").is_file();
    let mut steps = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for section in &config.steps {
        let name = section.name.as_str();
        if !seen.insert(name) {
            problems.push(Problem::new(
                ProblemCode::InvalidSteps,
                format!("[[steps]] name {name:?} appears twice; each step runs once, from its own folder"),
            ));
            continue;
        }
        let dir = root.join("steps").join(name);
        // "." and ".." would name steps/ or the task itself.
        let valid_name = !matches!(name, "" | "." | "..")
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        if !valid_name || !dir.is_dir() {
            problems.push(Problem::new(
                ProblemCode::InvalidSteps,
                format!("[[steps]] name {name:?} has no steps/{name}/ folder; each step needs one"),
            ));
            continue;
        }
        // A step may restate the task's mode; only a different mode or its
        // own verifier environment needs per-step support.
        let step_separate = match section.verifier.environment_mode.as_deref() {
            Some("separate") => true,
            Some("shared") => false,
            Some(other) => {
                problems.push(Problem::new(
                    ProblemCode::InvalidVerifierMode,
                    format!(
                        "step {name}: environment_mode = \"{other}\" is not a Harbor mode; use \"shared\" or \"separate\""
                    ),
                ));
                separate
            }
            None => separate || section.verifier.environment.is_some(),
        };
        if section.verifier.environment.is_some() || step_separate != separate {
            problems.push(Problem::new(
                ProblemCode::UnsupportedSteps,
                format!(
                    "step {name}: a per-step verifier environment or a mode other than the task's is not supported yet"
                ),
            ));
        }
        if !dir.join("instruction.md").is_file() {
            problems.push(Problem::new(
                ProblemCode::MissingInstruction,
                format!("missing steps/{name}/instruction.md; Harbor sends it to the agent for this step"),
            ));
        }
        let solution_dir = dir.join("solution");
        if !solution_dir.join("solve.sh").is_file() {
            problems.push(Problem::new(
                ProblemCode::MissingSolution,
                format!(
                    "missing steps/{name}/solution/solve.sh; add a reference solution so gradelint can prove the step is solvable"
                ),
            ));
        }
        let tests_dir = dir.join("tests");
        if !bundled_tests && !shared_grader && !tests_dir.join("test.sh").is_file() {
            problems.push(Problem::new(
                ProblemCode::MissingGrader,
                format!(
                    "missing steps/{name}/tests/test.sh, and tests/test.sh doesn't stand in for it; Harbor runs this script to grade the step"
                ),
            ));
        }
        let min_reward = match &section.min_reward {
            None => None,
            Some(toml::Value::Integer(value)) => Some(MinReward::Value(*value as f64)),
            Some(toml::Value::Float(value)) => Some(MinReward::Value(*value)),
            Some(toml::Value::Table(table)) => {
                let keys: Option<Vec<(String, f64)>> = table
                    .iter()
                    .map(|(key, value)| match value {
                        toml::Value::Integer(value) => Some((key.clone(), *value as f64)),
                        toml::Value::Float(value) => Some((key.clone(), *value)),
                        _ => None,
                    })
                    .collect();
                if keys.is_none() {
                    problems.push(Problem::new(
                        ProblemCode::InvalidSteps,
                        format!("step {name}: min_reward thresholds must be numbers"),
                    ));
                }
                keys.map(MinReward::Keys)
            }
            Some(_) => {
                problems.push(Problem::new(
                    ProblemCode::InvalidSteps,
                    format!("step {name}: min_reward must be a number or a table of numbers"),
                ));
                None
            }
        };
        steps.push(Step {
            name: name.to_string(),
            solution_dir,
            tests_dir: tests_dir.is_dir().then_some(tests_dir),
            workdir_dir: Some(dir.join("workdir")).filter(|workdir| workdir.is_dir()),
            agent_timeout: section.agent.timeout_sec.map_or(agent_timeout, |seconds| {
                timeout(Some(seconds), agent_timeout)
            }),
            verifier_timeout: section
                .verifier
                .timeout_sec
                .map_or(verifier_timeout, |seconds| {
                    timeout(Some(seconds), verifier_timeout)
                }),
            min_reward,
            artifacts: artifacts(&section.artifacts, problems),
        });
    }
    steps
}

/// Every `wrong/<name>/` folder, sorted by name. Each needs a `solve.sh`,
/// and a name that reads cleanly in reports.
fn wrong_answers(root: &Path, problems: &mut Vec<Problem>) -> Vec<WrongAnswer> {
    let wrong = root.join("wrong");
    if !wrong.exists() {
        return Vec::new();
    }
    let entries = match fs::read_dir(&wrong) {
        Ok(entries) => entries,
        Err(error) => {
            problems.push(Problem::new(
                ProblemCode::InvalidWrongAnswer,
                format!(
                    "could not read wrong/: {error}; make it a readable folder of wrong answers"
                ),
            ));
            return Vec::new();
        }
    };
    let mut answers: Vec<WrongAnswer> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter_map(|dir| {
            let name = dir.file_name()?.to_string_lossy().into_owned();
            Some(WrongAnswer { name, dir })
        })
        .collect();
    answers.sort_by(|a, b| a.name.cmp(&b.name));
    answers.retain(|answer| {
        let valid_name = answer
            .name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        if !valid_name {
            problems.push(Problem::new(
                ProblemCode::InvalidWrongAnswer,
                format!(
                    "wrong/{} has a name gradelint can't report; use letters, digits, '-', '_' or '.'",
                    answer.name
                ),
            ));
            return false;
        }
        if !answer.dir.join("solve.sh").is_file() {
            problems.push(Problem::new(
                ProblemCode::InvalidWrongAnswer,
                format!(
                    "wrong/{} has no solve.sh; add the script that produces this wrong answer",
                    answer.name
                ),
            ));
            return false;
        }
        true
    });
    answers
}

/// True for separate verification. `environment_mode` wins when set; a
/// `[verifier.environment]` table implies separate, as in Harbor.
fn verifier_mode(verifier: &VerifierSection, problems: &mut Vec<Problem>) -> bool {
    let has_environment = verifier.environment.is_some();
    match verifier.environment_mode.as_deref() {
        None => has_environment,
        Some("separate") => true,
        Some("shared") => {
            if has_environment {
                problems.push(Problem::new(
                    ProblemCode::InvalidVerifierMode,
                    "verifier.environment_mode = \"shared\" can't be combined with [verifier.environment]; remove one of them",
                ));
            }
            false
        }
        Some(other) => {
            problems.push(Problem::new(
                ProblemCode::InvalidVerifierMode,
                format!(
                    "verifier.environment_mode = \"{other}\" is not a Harbor mode; use \"shared\" or \"separate\""
                ),
            ));
            false
        }
    }
}

/// The separate verifier's environment, in Harbor's order: `[verifier.environment]
/// docker_image`, then `tests/Dockerfile` or `tests/docker-compose.yaml`
/// (these bring their own `/tests`), then the agent's environment with
/// `tests/` copied in. The flag is true when the environment brings its own
/// tests.
fn separate_environment(config: &TaskToml, root: &Path) -> Option<(Environment, bool)> {
    let tests_dir = root.join("tests");
    if let Some(image) = config
        .verifier
        .environment
        .as_ref()
        .and_then(|section| section.docker_image.clone())
    {
        return environment_in(&tests_dir, Some(image)).map(|environment| (environment, true));
    }
    if tests_dir.join("Dockerfile").is_file() || tests_dir.join("docker-compose.yaml").is_file() {
        return environment_in(&tests_dir, None).map(|environment| (environment, true));
    }
    // A missing agent environment is already reported.
    environment_in(
        &root.join("environment"),
        config.environment.docker_image.clone(),
    )
    .map(|environment| (environment, false))
}

/// Validates `artifacts` the way Harbor does: absolute container paths with
/// no `..`, collected from the agent's own container.
fn artifacts(entries: &[ArtifactEntry], problems: &mut Vec<Problem>) -> Vec<Artifact> {
    let mut artifacts = Vec::new();
    for entry in entries {
        let (source, exclude, service) = match entry {
            ArtifactEntry::Path(source) => (source.clone(), Vec::new(), None),
            ArtifactEntry::Table {
                source,
                exclude,
                service,
            } => (source.clone(), exclude.clone(), service.clone()),
        };
        if !source.starts_with('/') {
            problems.push(Problem::new(
                ProblemCode::InvalidArtifact,
                format!(
                    "artifacts entry {source:?} is not an absolute path; name the file or folder by its full path in the container"
                ),
            ));
            continue;
        }
        if source.split('/').any(|part| part == "..") {
            problems.push(Problem::new(
                ProblemCode::InvalidArtifact,
                format!("artifacts entry {source:?} contains \"..\"; Harbor rejects it"),
            ));
            continue;
        }
        // Harbor reads sources as paths, so "/app/out/." and "/app//out" both
        // name /app/out.
        let parts: Vec<&str> = source
            .split('/')
            .filter(|part| !part.is_empty() && *part != ".")
            .collect();
        if parts.is_empty() {
            problems.push(Problem::new(
                ProblemCode::InvalidArtifact,
                format!(
                    "artifacts entry {source:?} names the whole filesystem; list the files or folders the grader reads"
                ),
            ));
            continue;
        }
        let source = format!("/{}", parts.join("/"));
        if let Some(service) = service.filter(|service| service != "main") {
            problems.push(Problem::new(
                ProblemCode::UnsupportedCompose,
                format!(
                    "artifacts from docker-compose service {service:?} are not supported yet; gradelint collects from the agent's container only"
                ),
            ));
            continue;
        }
        artifacts.push(Artifact { source, exclude });
    }
    artifacts
}

fn timeout(seconds: Option<f64>, default: Duration) -> Duration {
    seconds
        .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
        .map(Duration::from_secs_f64)
        .unwrap_or(default)
}
