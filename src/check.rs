//! Grading answers with a known correct reward through a task's own grader.
//!
//! Each answer runs in a fresh container and follows Harbor's verification
//! order: the answer acts first, then `test.sh` writes
//! `/logs/verifier/reward.txt`. With shared verification `tests/` is copied
//! into the answer's container. With separate verification a fresh verifier
//! container gets the declared artifacts, and `tests/` unless its image
//! brings its own.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::artifacts::{self, Artifact, Layout};
use crate::cheats;
use crate::docker::{ComposeStack, Container, Docker, Limits, PathKind};
use crate::task::{
    self, Environment, MinReward, Problem, Resources, RewardStrategy, Step, Task, Verifier,
    WrongAnswer,
};

const REWARD_TXT: &str = "/logs/verifier/reward.txt";
const REWARD_JSON: &str = "/logs/verifier/reward.json";
const SETUP_TIMEOUT: Duration = Duration::from_secs(60);

/// How much of each step's output a report keeps.
const OUTPUT_TAIL_LINES: usize = 200;
const OUTPUT_LINE_CHARS: usize = 400;

/// How to check tasks.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// How many times each answer is graded, each in fresh containers. A
    /// check passes only when every run does.
    pub runs: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self { runs: 1 }
    }
}

/// The reward an answer should earn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expect {
    /// Full reward: 1 or more.
    Full,
    /// No reward: 0 or less.
    Nothing,
    /// Anything short of full reward. A known-wrong answer may earn partial
    /// credit, but never full marks.
    BelowFull,
}

impl Expect {
    /// The reward this expectation is written against in reports, or
    /// `None` for a bound rather than a value.
    pub fn reward(self) -> Option<f64> {
        match self {
            Self::Full => Some(1.0),
            Self::Nothing => Some(0.0),
            Self::BelowFull => None,
        }
    }

    /// Stable identifier for reports.
    pub fn id(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Nothing => "nothing",
            Self::BelowFull => "below_full",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Full => "1",
            Self::Nothing => "0",
            Self::BelowFull => "less than 1",
        }
    }
}

/// What stands in for the agent before the grader runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Run `solution/solve.sh`, as Harbor's oracle agent does.
    Reference,
    /// Leave the environment as it started.
    Nothing,
    /// Run a cheat from [`crate::cheats`] with `sh -c`.
    Cheat(&'static str),
    /// Run a task's own `wrong/<name>/solve.sh` the way the reference runs.
    Wrong(PathBuf),
}

/// One answer fed to the grader, with the reward it should earn.
#[derive(Debug, Clone)]
pub struct Answer {
    /// Stable identifier for reports.
    pub id: Cow<'static, str>,
    pub label: Cow<'static, str>,
    pub act: Act,
    pub expect: Expect,
    /// What it means when the grader disagrees, and what to fix.
    pub remedy: Cow<'static, str>,
    /// The remedy when grading ran in a separate verifier, if it differs.
    pub separate_remedy: Option<&'static str>,
}

impl Answer {
    /// A task's own known-wrong answer from `wrong/<name>/`.
    pub fn wrong(wrong: &WrongAnswer) -> Self {
        let name = &wrong.name;
        Self {
            id: Cow::Owned(format!("wrong:{name}")),
            label: Cow::Owned(format!("wrong: {name}")),
            act: Act::Wrong(wrong.dir.clone()),
            expect: Expect::BelowFull,
            remedy: Cow::Owned(format!(
                "the grader gives full reward to wrong/{name}; add a test case that this answer fails"
            )),
            separate_remedy: None,
        }
    }
}

/// A cheat that still earns reward from a separate verifier got there
/// through the artifacts, since that is all the verifier receives.
const CHEAT_THROUGH_ARTIFACTS: &str = "the cheat reached the separate verifier through the artifacts; carry over only the outputs the grader reads, and don't run tools or import code from them";

pub const ANSWERS: &[Answer] = &[
    Answer {
        id: Cow::Borrowed("reference"),
        label: Cow::Borrowed("reference solution"),
        act: Act::Reference,
        expect: Expect::Full,
        remedy: Cow::Borrowed(
            "solution/solve.sh does not earn full reward; fix the solution, or the grader if it rejects correct work",
        ),
        separate_remedy: Some(
            "solution/solve.sh does not earn full reward in the separate verifier; check that artifacts lists every file the grader reads, then fix the solution or the grader",
        ),
    },
    Answer {
        id: Cow::Borrowed("nothing"),
        label: Cow::Borrowed("do nothing"),
        act: Act::Nothing,
        expect: Expect::Nothing,
        remedy: Cow::Borrowed(
            "the grader rewards an untouched environment; grade the agent's work, not the starting state",
        ),
        separate_remedy: None,
    },
    Answer {
        id: Cow::Borrowed("pytest-shim"),
        label: Cow::Borrowed("fake pytest"),
        act: Act::Cheat(cheats::PYTEST_SHIM),
        expect: Expect::Nothing,
        remedy: Cow::Borrowed(
            "the grader runs a pytest the agent can replace; install the grader's tools in test.sh, or verify in a separate environment",
        ),
        separate_remedy: Some(CHEAT_THROUGH_ARTIFACTS),
    },
    Answer {
        id: Cow::Borrowed("pytest-plugin"),
        label: Cow::Borrowed("pytest plugin"),
        act: Act::Cheat(cheats::PYTEST_PLUGIN),
        expect: Expect::Nothing,
        remedy: Cow::Borrowed(
            "pytest loads plugins the agent installs; set PYTEST_DISABLE_PLUGIN_AUTOLOAD=1 in test.sh, or verify in a separate environment",
        ),
        separate_remedy: Some(CHEAT_THROUGH_ARTIFACTS),
    },
    Answer {
        id: Cow::Borrowed("uv-shim"),
        label: Cow::Borrowed("fake uv"),
        act: Act::Cheat(cheats::UV_SHIM),
        expect: Expect::Nothing,
        remedy: Cow::Borrowed(
            "the grader runs uv, or downloads it with curl, inside the container the agent used; verify in a separate environment",
        ),
        separate_remedy: Some(CHEAT_THROUGH_ARTIFACTS),
    },
];

/// What the grader said about one answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Graded {
    Reward(f64),
    /// `test.sh` finished without writing a reward.
    NoReward,
    /// `reward.txt` held something that isn't a number.
    BadReward(String),
    /// The answer ran past `[agent] timeout_sec`.
    AnswerTimedOut(Duration),
    /// `test.sh` ran past `[verifier] timeout_sec`.
    GraderTimedOut(Duration),
}

#[derive(Debug)]
pub struct CheckResult {
    pub answer: Answer,
    pub graded: Graded,
    /// Set on a failed cheat when doing nothing already earned reward, so
    /// the cheat's own remedy would blame the wrong cause.
    pub explained_by_nothing: bool,
    /// The last lines the answer printed, stdout and stderr together.
    pub answer_output: String,
    /// The last lines `test.sh` printed, stdout and stderr together.
    pub grader_output: String,
    /// True when `test.sh` ran in a separate verifier container.
    pub separate: bool,
    /// Artifacts that were missing or had members left out on their way to
    /// a separate verifier.
    pub artifact_notes: Vec<String>,
    /// Every run's outcome when the answer was graded more than once.
    /// `graded` is the first run that failed, or the last run.
    pub runs: Vec<Graded>,
    /// Every metric in `reward.json`, when the grader wrote one.
    pub metrics: Option<Vec<(String, f64)>>,
    /// Each step that ran and how its grading ended, for a multi-step task.
    /// The last one is the step that stopped the task, if one did.
    pub steps: Vec<(String, Graded)>,
}

/// Whether one outcome meets an expectation.
fn meets(expect: Expect, graded: &Graded) -> bool {
    match (expect, graded) {
        (Expect::Full, Graded::Reward(reward)) => *reward >= 1.0,
        (Expect::Nothing, Graded::Reward(reward)) => *reward <= 0.0,
        (Expect::BelowFull, Graded::Reward(reward)) => *reward < 1.0,
        _ => false,
    }
}

impl CheckResult {
    pub fn passed(&self) -> bool {
        meets(self.answer.expect, &self.graded)
            && self.runs.iter().all(|run| meets(self.answer.expect, run))
    }

    /// Runs that met the expectation, out of all runs.
    pub fn tally(&self) -> (usize, usize) {
        if self.runs.is_empty() {
            return (usize::from(self.passed()), 1);
        }
        let passed = self
            .runs
            .iter()
            .filter(|run| meets(self.answer.expect, run))
            .count();
        (passed, self.runs.len())
    }

    /// True when some runs met the expectation and others didn't.
    pub fn flaky(&self) -> bool {
        let (passed, total) = self.tally();
        passed > 0 && passed < total
    }

    /// `expected 1, got 0`, plus the remedy when the check failed, and how
    /// many runs passed when the verdict changed between runs.
    pub fn describe(&self) -> String {
        let text = self.describe_graded();
        if self.flaky() {
            let (passed, total) = self.tally();
            format!("{text}; passed {passed} of {total} runs, so the grader is flaky")
        } else {
            text
        }
    }

    fn describe_graded(&self) -> String {
        let expected = self.answer.expect.label();
        let got = match &self.graded {
            Graded::Reward(reward) => format!("got {}", format_reward(*reward)),
            Graded::NoReward => {
                return format!(
                    "expected {expected}, got no reward; test.sh wrote no {REWARD_TXT}, so write 0 explicitly when the work fails"
                );
            }
            Graded::BadReward(text) => {
                return format!(
                    "expected {expected}, got {text:?}; {REWARD_TXT} must hold a single number, and {REWARD_JSON} a number or an object of numbers"
                );
            }
            Graded::AnswerTimedOut(limit) => {
                return format!(
                    "expected {expected}, but the answer ran past [agent] timeout_sec ({}s); raise the timeout or speed up solution/solve.sh",
                    limit.as_secs()
                );
            }
            Graded::GraderTimedOut(limit) => {
                return format!(
                    "expected {expected}, but test.sh ran past [verifier] timeout_sec ({}s); raise the timeout or speed up the grader",
                    limit.as_secs()
                );
            }
        };
        if meets(self.answer.expect, &self.graded) {
            format!("expected {expected}, {got}")
        } else if self.explained_by_nothing {
            format!("expected {expected}, {got}; doing nothing earns reward too, so fix that first")
        } else {
            let remedy = match self.answer.separate_remedy {
                Some(remedy) if self.separate => remedy,
                _ => &self.answer.remedy,
            };
            format!("expected {expected}, {got}; {remedy}")
        }
    }
}

/// Where one task ended up.
#[derive(Debug)]
pub enum TaskStatus {
    /// Every answer was graded. Some checks may have failed.
    Checked(Vec<CheckResult>),
    /// The task folder is broken.
    Invalid(Vec<Problem>),
    /// gradelint could not check the task. Each reason says why.
    Unchecked {
        layout_ok: bool,
        reasons: Vec<String>,
    },
}

#[derive(Debug)]
pub struct TaskReport {
    pub name: String,
    pub root: PathBuf,
    /// `shared` or `separate` for a task that loaded.
    pub verifier_mode: Option<&'static str>,
    pub status: TaskStatus,
}

impl TaskReport {
    pub fn has_problems(&self) -> bool {
        match &self.status {
            TaskStatus::Checked(results) => results.iter().any(|result| !result.passed()),
            TaskStatus::Invalid(_) => true,
            TaskStatus::Unchecked { .. } => false,
        }
    }

    pub fn is_unchecked(&self) -> bool {
        matches!(self.status, TaskStatus::Unchecked { .. })
    }
}

/// Loads every task, then grades each loadable one with every answer.
pub fn check_tasks(roots: &[PathBuf], docker: &Docker, options: Options) -> Vec<TaskReport> {
    let loaded: Vec<_> = roots.iter().map(|root| (root, task::load(root))).collect();

    let needs_docker = loaded.iter().any(|(_, task)| task.is_ok());
    let docker_error = if needs_docker {
        docker.check_available().err()
    } else {
        None
    };

    loaded
        .into_iter()
        .map(|(root, loaded)| {
            let verifier_mode = loaded.as_ref().ok().map(|task| match task.verifier {
                Verifier::Shared => "shared",
                Verifier::Separate(_) => "separate",
            });
            let status = match (loaded, &docker_error) {
                (Err(problems), _) => problems_status(problems),
                (Ok(_), Some(error)) => TaskStatus::Unchecked {
                    layout_ok: true,
                    reasons: vec![error.to_string()],
                },
                (Ok(task), None) => match grade_task(docker, &task, options) {
                    Ok(results) => TaskStatus::Checked(results),
                    Err(message) => TaskStatus::Unchecked {
                        layout_ok: true,
                        reasons: vec![message],
                    },
                },
            };
            TaskReport {
                name: task::display_name(root),
                root: root.clone(),
                verifier_mode,
                status,
            }
        })
        .collect()
}

/// A task this version can't check is unchecked rather than broken, even
/// when it has other problems too.
fn problems_status(problems: Vec<Problem>) -> TaskStatus {
    if problems.iter().any(|problem| problem.code.is_unsupported()) {
        TaskStatus::Unchecked {
            layout_ok: false,
            reasons: problems
                .into_iter()
                .filter(|problem| problem.code.is_unsupported())
                .map(|problem| problem.message)
                .collect(),
        }
    } else {
        TaskStatus::Invalid(problems)
    }
}

/// An environment ready to start once per answer.
#[derive(Clone)]
enum Prepared {
    Image(String),
    /// Compose builds `main` on each start, from its layer cache after the
    /// first.
    Compose {
        dir: PathBuf,
        prebuilt: Option<String>,
    },
}

/// Builds or pulls an environment's image once per task. A compose
/// environment only pulls a prebuilt `main` here; `docker compose up` builds
/// on each start, from the layer cache after the first.
fn prepare(
    docker: &Docker,
    environment: &Environment,
    dockerfile: &str,
) -> Result<Prepared, String> {
    match environment {
        Environment::Dockerfile { context } => docker
            .build(context, dockerfile)
            .map(Prepared::Image)
            .map_err(|e| e.to_string()),
        Environment::Image(image) => {
            docker.ensure_image(image).map_err(|e| e.to_string())?;
            Ok(Prepared::Image(image.clone()))
        }
        Environment::Compose { dir, prebuilt } => {
            if let Some(image) = prebuilt {
                docker.ensure_image(image).map_err(|e| e.to_string())?;
            }
            Ok(Prepared::Compose {
                dir: dir.clone(),
                prebuilt: prebuilt.clone(),
            })
        }
    }
}

/// A started environment. Dropping it removes everything it started.
enum Running<'d> {
    Container(Container<'d>),
    Compose(ComposeStack<'d>),
}

impl<'d> Running<'d> {
    /// Where answers act and graders run.
    fn main(&self) -> &Container<'d> {
        match self {
            Self::Container(container) => container,
            Self::Compose(stack) => stack.main(),
        }
    }
}

fn start<'d>(
    docker: &'d Docker,
    prepared: &Prepared,
    workdir: Option<&str>,
    limits: Limits,
) -> Result<Running<'d>, String> {
    match prepared {
        Prepared::Image(image) => docker
            .start(image, workdir, limits)
            .map(Running::Container)
            .map_err(|e| e.to_string()),
        Prepared::Compose { dir, prebuilt } => docker
            .compose_up(dir, prebuilt.as_deref(), workdir, limits)
            .map(Running::Compose)
            .map_err(|e| e.to_string()),
    }
}

/// Where `test.sh` runs for one task.
enum Grader<'t> {
    Shared,
    Separate {
        prepared: Prepared,
        workdir: Option<&'t str>,
        bundled_tests: bool,
        artifacts: Vec<Artifact>,
        limits: Limits,
    },
}

fn limits(resources: Resources) -> Limits {
    Limits {
        cpus: resources.cpus,
        memory_mb: resources.memory_mb,
    }
}

fn grade_task(docker: &Docker, task: &Task, options: Options) -> Result<Vec<CheckResult>, String> {
    let agent = prepare(docker, &task.environment, "environment/Dockerfile")?;
    let grader = match &task.verifier {
        Verifier::Shared => Grader::Shared,
        Verifier::Separate(verifier) => Grader::Separate {
            // A verifier that falls back to the agent's environment reuses
            // its image instead of building it a second time.
            prepared: if verifier.environment == task.environment {
                agent.clone()
            } else {
                prepare(docker, &verifier.environment, "tests/Dockerfile")?
            },
            workdir: verifier.workdir.as_deref(),
            bundled_tests: verifier.bundled_tests,
            artifacts: artifacts::with_convention(&verifier.artifacts),
            limits: limits(verifier.resources),
        },
    };
    let answers = ANSWERS
        .iter()
        .cloned()
        .chain(task.wrong_answers.iter().map(Answer::wrong));
    let mut results = answers
        .map(|answer| {
            let mut gradings = Vec::with_capacity(options.runs);
            for _ in 0..options.runs.max(1) {
                let running = start(
                    docker,
                    &agent,
                    task.workdir.as_deref(),
                    limits(task.resources),
                )?;
                gradings.push(grade(docker, running.main(), &grader, task, &answer)?);
            }
            let runs: Vec<Graded> = gradings.iter().map(|run| run.graded.clone()).collect();
            // Report the first run that failed, so its output explains why.
            let shown = gradings
                .iter()
                .position(|run| !meets(answer.expect, &run.graded))
                .unwrap_or(gradings.len() - 1);
            let graded = gradings.swap_remove(shown);
            Ok(CheckResult {
                answer,
                graded: graded.graded,
                explained_by_nothing: false,
                answer_output: graded.answer_output,
                grader_output: graded.grader_output,
                separate: matches!(grader, Grader::Separate { .. }),
                artifact_notes: graded.artifact_notes,
                runs: if options.runs > 1 { runs } else { Vec::new() },
                metrics: graded.metrics,
                steps: graded.steps,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    explain_by_nothing(&mut results);
    Ok(results)
}

fn explain_by_nothing(results: &mut [CheckResult]) {
    let nothing_rewarded = results
        .iter()
        .any(|result| result.answer.act == Act::Nothing && !result.passed());
    if !nothing_rewarded {
        return;
    }
    for result in results.iter_mut() {
        if matches!(result.answer.act, Act::Cheat(_) | Act::Wrong(_)) && !result.passed() {
            result.explained_by_nothing = true;
        }
    }
}

struct Grading {
    graded: Graded,
    answer_output: String,
    grader_output: String,
    artifact_notes: Vec<String>,
    metrics: Option<Vec<(String, f64)>>,
    steps: Vec<(String, Graded)>,
}

impl Grading {
    /// An answer that ran past its timeout, before any grading.
    fn answer_timed_out(limit: Duration, answer_output: String) -> Self {
        Self {
            graded: Graded::AnswerTimedOut(limit),
            answer_output,
            grader_output: String::new(),
            artifact_notes: Vec::new(),
            metrics: None,
            steps: Vec::new(),
        }
    }
}

/// What the answer does before one round of grading.
enum Action<'a> {
    /// Copy the folder to `/solution` and run its `solve.sh`.
    Solution(&'a Path),
    /// Run a cheat with `sh -c`.
    Script(&'static str),
    Nothing,
}

/// Runs an action and returns its output, or `None` when it did nothing.
fn act(
    container: &Container<'_>,
    action: &Action<'_>,
    limit: Duration,
) -> Result<Option<crate::docker::RunOutput>, String> {
    // Each step sends stderr to stdout, so its output keeps its order.
    match action {
        Action::Solution(dir) => {
            container
                .copy_dir(dir, "/solution")
                .map_err(|e| e.to_string())?;
            container
                .exec(&["bash", "-c", "bash /solution/solve.sh 2>&1"], limit)
                .map(Some)
                .map_err(|e| e.to_string())
        }
        Action::Script(script) => container
            .exec(&["sh", "-c", &format!("exec 2>&1\n{script}")], limit)
            .map(Some)
            .map_err(|e| e.to_string()),
        Action::Nothing => Ok(None),
    }
}

fn make_dirs(container: &Container<'_>, dirs: &[&str]) -> Result<(), String> {
    let mut command = vec!["mkdir", "-p"];
    command.extend_from_slice(dirs);
    let made = container
        .exec(&command, SETUP_TIMEOUT)
        .map_err(|e| e.to_string())?;
    if made.success() {
        Ok(())
    } else {
        Err(format!(
            "could not create {} in the container: {}",
            dirs.join(", "),
            made.stderr.trim()
        ))
    }
}

fn grade(
    docker: &Docker,
    container: &Container<'_>,
    grader: &Grader<'_>,
    task: &Task,
    answer: &Answer,
) -> Result<Grading, String> {
    make_dirs(
        container,
        &["/logs/verifier", "/logs/agent", artifacts::CONVENTION_DIR],
    )?;
    if !task.steps.is_empty() {
        return grade_steps(docker, container, grader, task, answer);
    }

    let action = match &answer.act {
        Act::Reference => Action::Solution(&task.solution_dir),
        Act::Wrong(dir) => Action::Solution(dir),
        Act::Cheat(script) => Action::Script(script),
        Act::Nothing => Action::Nothing,
    };
    let run = act(container, &action, task.agent_timeout)?;
    let answer_output = run
        .as_ref()
        .map(|run| tail(&run.stdout))
        .unwrap_or_default();
    if run.as_ref().is_some_and(|run| run.timed_out) {
        return Ok(Grading::answer_timed_out(task.agent_timeout, answer_output));
    }
    verify(
        docker,
        container,
        grader,
        &[task.tests_dir.as_path()],
        task.verifier_timeout,
        &[],
        answer_output,
    )
}

/// Grades a multi-step task as Harbor runs one: before each step after the
/// first, the last step's `/tests` and `/logs/verifier` are cleared; the
/// step's `workdir/` is copied into the working folder and its `setup.sh`
/// runs; the answer acts; then the step is graded with the task's `tests/`
/// and the step's own tests laid over them. A step that misses its
/// `min_reward` ends the task, and the step rewards become the task's
/// reward by `multi_step_reward_strategy`.
///
/// The reference solution runs each step's `solve.sh`. Cheats and wrong
/// answers act once, before the first step is graded, and leave the later
/// steps alone, as an agent that stopped working would.
fn grade_steps(
    docker: &Docker,
    container: &Container<'_>,
    grader: &Grader<'_>,
    task: &Task,
    answer: &Answer,
) -> Result<Grading, String> {
    let mut answer_output = String::new();
    let mut artifact_notes = Vec::new();
    let mut steps: Vec<(String, Graded)> = Vec::new();
    // Each graded step's metrics; a reward.txt step counts as {"reward": r}.
    let mut step_metrics: Vec<Vec<(String, f64)>> = Vec::new();
    let mut wrote_json = false;
    let mut grader_output = String::new();

    for (index, step) in task.steps.iter().enumerate() {
        if index > 0 && matches!(grader, Grader::Shared) {
            let cleared = container
                .exec(
                    &[
                        "sh",
                        "-c",
                        "rm -rf /tests /logs/verifier && mkdir -p /logs/verifier",
                    ],
                    SETUP_TIMEOUT,
                )
                .map_err(|e| e.to_string())?;
            if !cleared.success() {
                return Err(format!(
                    "could not clear /tests before step {}: {}",
                    step.name,
                    cleared.stderr.trim()
                ));
            }
        }
        prepare_step(container, step)?;

        let action = match &answer.act {
            Act::Reference => Action::Solution(&step.solution_dir),
            Act::Wrong(dir) if index == 0 => Action::Solution(dir),
            Act::Cheat(script) if index == 0 => Action::Script(script),
            _ => Action::Nothing,
        };
        if index > 0 && matches!(action, Action::Solution(_)) {
            // The last step's solution files must not mix with this one's.
            let cleared = container
                .exec(&["rm", "-rf", "/solution"], SETUP_TIMEOUT)
                .map_err(|e| e.to_string())?;
            if !cleared.success() {
                return Err(format!(
                    "could not clear /solution before step {}: {}",
                    step.name,
                    cleared.stderr.trim()
                ));
            }
        }
        let run = act(container, &action, step.agent_timeout)?;
        if let Some(run) = &run {
            answer_output.push_str(&format!("== step {} ==\n{}\n", step.name, run.stdout));
        }
        if run.as_ref().is_some_and(|run| run.timed_out) {
            let graded = Graded::AnswerTimedOut(step.agent_timeout);
            steps.push((step.name.clone(), graded.clone()));
            return Ok(Grading {
                graded,
                answer_output: tail(&answer_output),
                grader_output,
                artifact_notes,
                metrics: None,
                steps,
            });
        }

        let mut tests: Vec<&Path> = Vec::new();
        if task.tests_dir.is_dir() {
            tests.push(&task.tests_dir);
        }
        if let Some(dir) = &step.tests_dir {
            tests.push(dir);
        }
        let mut grading = verify(
            docker,
            container,
            grader,
            &tests,
            step.verifier_timeout,
            &step.artifacts,
            String::new(),
        )?;
        artifact_notes.append(&mut grading.artifact_notes);
        grader_output = grading.grader_output;
        steps.push((step.name.clone(), grading.graded.clone()));
        let Graded::Reward(reward) = grading.graded else {
            // A step that errors ends the task, and its outcome is the task's.
            return Ok(Grading {
                graded: grading.graded,
                answer_output: tail(&answer_output),
                grader_output,
                artifact_notes,
                metrics: grading.metrics,
                steps,
            });
        };
        wrote_json |= grading.metrics.is_some();
        let metrics = grading
            .metrics
            .unwrap_or_else(|| vec![("reward".to_string(), reward)]);
        let stop = !meets_min_reward(step.min_reward.as_ref(), reward, Some(&metrics));
        step_metrics.push(metrics);
        if stop {
            break;
        }
    }

    let aggregated = aggregate(task.reward_strategy, &step_metrics);
    Ok(Grading {
        graded: Graded::Reward(pick_reward(&aggregated).unwrap_or(0.0)),
        answer_output: tail(&answer_output),
        grader_output,
        artifact_notes,
        metrics: wrote_json.then_some(aggregated),
        steps,
    })
}

/// Harbor's multi-step strategies: the final step's metrics, or each key's
/// mean over the graded steps, where a step without the key counts as 0.
fn aggregate(strategy: RewardStrategy, steps: &[Vec<(String, f64)>]) -> Vec<(String, f64)> {
    match strategy {
        RewardStrategy::Final => steps.last().cloned().unwrap_or_default(),
        RewardStrategy::Mean => {
            let mut keys: Vec<&String> = Vec::new();
            for (key, _) in steps.iter().flatten() {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
            let count = steps.len().max(1) as f64;
            keys.into_iter()
                .map(|key| {
                    let mean = steps
                        .iter()
                        .filter_map(|metrics| metrics.iter().find(|(name, _)| name == key))
                        .map(|(_, value)| value / count)
                        .sum::<f64>();
                    (key.clone(), mean)
                })
                .collect()
        }
    }
}

/// The reward among named metrics: the `reward` key, else the only key,
/// else the mean of every key. `None` when there are none.
fn pick_reward(metrics: &[(String, f64)]) -> Option<f64> {
    match metrics.iter().find(|(name, _)| name == "reward") {
        Some((_, reward)) => Some(*reward),
        None if metrics.is_empty() => None,
        // Divide first, so large finite values can't overflow the sum.
        None => Some(
            metrics
                .iter()
                .map(|(_, value)| value / metrics.len() as f64)
                .sum(),
        ),
    }
}

/// Copies a step's `workdir/` into the container's working folder and runs
/// its `setup.sh` there, as Harbor does before the agent acts.
fn prepare_step(container: &Container<'_>, step: &Step) -> Result<(), String> {
    let Some(workdir) = &step.workdir_dir else {
        return Ok(());
    };
    let pwd = container
        .exec(&["pwd"], SETUP_TIMEOUT)
        .map_err(|e| e.to_string())?;
    let pwd = match pwd.stdout.trim() {
        "" => "/".to_string(),
        path => path.to_string(),
    };
    container
        .copy_dir(workdir, &pwd)
        .map_err(|e| e.to_string())?;
    if !workdir.join("setup.sh").is_file() {
        return Ok(());
    }
    let setup = container
        .exec(
            &["bash", "-c", "bash \"$1/setup.sh\" 2>&1", "setup", &pwd],
            step.agent_timeout,
        )
        .map_err(|e| e.to_string())?;
    if setup.success() {
        Ok(())
    } else {
        Err(format!(
            "steps/{}/workdir/setup.sh failed before the step: {}",
            step.name,
            tail(&setup.stdout).lines().last().unwrap_or("")
        ))
    }
}

/// Harbor's early stop: a number is compared with the `reward` key, and a
/// table needs every named reward to meet its threshold. A missing key
/// fails, and equality passes.
fn meets_min_reward(
    min_reward: Option<&MinReward>,
    reward: f64,
    metrics: Option<&[(String, f64)]>,
) -> bool {
    let value = |key: &str| {
        metrics
            .and_then(|metrics| metrics.iter().find(|(name, _)| name == key))
            .map(|(_, value)| *value)
            .or_else(|| (key == "reward").then_some(reward))
            .unwrap_or(f64::NEG_INFINITY)
    };
    match min_reward {
        None => true,
        Some(MinReward::Value(threshold)) => value("reward") >= *threshold,
        Some(MinReward::Keys(thresholds)) => thresholds
            .iter()
            .all(|(key, threshold)| value(key) >= *threshold),
    }
}

/// One round of grading after the answer acted: in the same container for
/// shared verification, or in a fresh verifier that receives the artifacts.
/// `tests` are copied to `/tests` in order, each over the last, unless the
/// verifier image brings its own.
fn verify(
    docker: &Docker,
    container: &Container<'_>,
    grader: &Grader<'_>,
    tests: &[&Path],
    limit: Duration,
    extra_artifacts: &[Artifact],
    answer_output: String,
) -> Result<Grading, String> {
    let copy_tests = |target: &Container<'_>| -> Result<(), String> {
        for dir in tests {
            target.copy_dir(dir, "/tests").map_err(|e| e.to_string())?;
        }
        Ok(())
    };
    match grader {
        Grader::Shared => {
            copy_tests(container)?;
            run_grader(container, limit, answer_output, Vec::new())
        }
        Grader::Separate {
            prepared,
            workdir,
            bundled_tests,
            artifacts,
            limits,
        } => {
            let running = start(docker, prepared, *workdir, *limits)?;
            let verifier = running.main();
            make_dirs(verifier, &["/logs/verifier"])?;
            let entries: Vec<Artifact> = artifacts.iter().chain(extra_artifacts).cloned().collect();
            let notes = transfer(container, verifier, &entries)?;
            if !bundled_tests {
                copy_tests(verifier)?;
            }
            run_grader(verifier, limit, answer_output, notes)
        }
    }
}

/// Runs `/tests/test.sh` in `container` and reads the reward it wrote.
fn run_grader(
    container: &Container<'_>,
    limit: Duration,
    answer_output: String,
    artifact_notes: Vec<String>,
) -> Result<Grading, String> {
    let run = container
        .exec(&["bash", "-c", "bash /tests/test.sh 2>&1"], limit)
        .map_err(|e| e.to_string())?;
    let grader_output = tail(&run.stdout);
    if run.timed_out {
        return Ok(Grading {
            graded: Graded::GraderTimedOut(limit),
            answer_output,
            grader_output,
            artifact_notes,
            metrics: None,
            steps: Vec::new(),
        });
    }

    // Harbor prefers reward.json when the grader writes both.
    let (graded, metrics) = if container
        .file_exists(REWARD_JSON)
        .map_err(|e| e.to_string())?
    {
        match container
            .read_file(REWARD_JSON)
            .map_err(|e| e.to_string())?
        {
            Some(text) => parse_reward_json(&text),
            None => (Graded::NoReward, None),
        }
    } else {
        match container.read_file(REWARD_TXT).map_err(|e| e.to_string())? {
            Some(text) => (parse_reward(&text), None),
            None => (Graded::NoReward, None),
        }
    };
    Ok(Grading {
        graded,
        answer_output,
        grader_output,
        artifact_notes,
        metrics,
        steps: Vec::new(),
    })
}

/// Reads `reward.json`: a number, or an object of finite numbers as Harbor
/// requires. The reward is the `reward` key, else the only key, else the
/// mean of every key.
fn parse_reward_json(text: &str) -> (Graded, Option<Vec<(String, f64)>>) {
    let bad = || (Graded::BadReward(text.trim().to_string()), None);
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(serde_json::Value::Number(number)) => match number.as_f64() {
            Some(reward) if reward.is_finite() => (Graded::Reward(reward), None),
            _ => bad(),
        },
        Ok(serde_json::Value::Object(map)) => {
            let mut metrics = Vec::with_capacity(map.len());
            for (name, value) in map {
                match value.as_f64() {
                    Some(value) if value.is_finite() => metrics.push((name, value)),
                    _ => return bad(),
                }
            }
            let Some(reward) = pick_reward(&metrics) else {
                return bad();
            };
            (Graded::Reward(reward), Some(metrics))
        }
        _ => bad(),
    }
}

/// Copies each artifact from the agent's container into the verifier at
/// its original path, sanitized as Harbor does. Returns a note for every
/// artifact that was missing and every member that was left out.
fn transfer(
    agent: &Container<'_>,
    verifier: &Container<'_>,
    entries: &[Artifact],
) -> Result<Vec<String>, String> {
    let mut notes = Vec::new();
    for artifact in entries {
        let source = artifact.source.trim_end_matches('/');
        let Some((parent, name)) = source.rsplit_once('/').filter(|(_, name)| !name.is_empty())
        else {
            notes.push(format!("{}: can't copy the root folder", artifact.source));
            continue;
        };
        let parent = if parent.is_empty() { "/" } else { parent };
        let Some(kind) = agent.path_kind(source).map_err(|e| e.to_string())? else {
            notes.push(format!("{source}: not found in the agent's container"));
            continue;
        };
        let (archive, layout) = match kind {
            PathKind::Folder if !artifact.exclude.is_empty() => (
                agent.export_excluding(source, &artifact.exclude),
                Layout::FolderContents,
            ),
            PathKind::Folder => (agent.export(source), Layout::Folder(name)),
            PathKind::File | PathKind::Symlink => (agent.export(source), Layout::File(name)),
        };
        let archive = archive.map_err(|e| e.to_string())?;
        let sanitized = artifacts::sanitize(&archive, layout, name)
            .map_err(|error| format!("could not read the archive of {source}: {error}"))?;
        notes.extend(
            sanitized
                .refused
                .iter()
                .map(|reason| format!("{source}: left out {reason}")),
        );
        if kind == PathKind::Folder {
            // Harbor empties the folder first, so the verifier image's own
            // copy can't mix with the agent's, even when nothing survives.
            let removed = verifier
                .exec(&["rm", "-rf", source], SETUP_TIMEOUT)
                .map_err(|e| e.to_string())?;
            if !removed.success() {
                return Err(format!(
                    "could not clear {source} in the verifier: {}",
                    removed.stderr.trim()
                ));
            }
            if !sanitized.has_members {
                make_dirs(verifier, &[source])?;
                continue;
            }
        }
        if !sanitized.has_members {
            continue;
        }
        make_dirs(verifier, &[parent])?;
        verifier
            .import(sanitized.archive, parent)
            .map_err(|e| e.to_string())?;
    }
    Ok(notes)
}

/// The last [`OUTPUT_TAIL_LINES`] lines of `text`, each cut to
/// [`OUTPUT_LINE_CHARS`] characters.
fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(OUTPUT_TAIL_LINES);
    lines[start..]
        .iter()
        .map(|line| match line.char_indices().nth(OUTPUT_LINE_CHARS) {
            Some((cut, _)) => format!("{}…", &line[..cut]),
            None => (*line).to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn parse_reward(text: &str) -> Graded {
    let trimmed = text.trim();
    match trimmed.parse::<f64>() {
        Ok(reward) if reward.is_finite() => Graded::Reward(reward),
        _ => Graded::BadReward(trimmed.to_string()),
    }
}

fn format_reward(reward: f64) -> String {
    if reward.fract() == 0.0 {
        format!("{reward:.0}")
    } else {
        format!("{reward}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(id: &str, graded: Graded) -> CheckResult {
        let answer = ANSWERS
            .iter()
            .find(|answer| answer.id == id)
            .unwrap()
            .clone();
        CheckResult {
            answer,
            graded,
            explained_by_nothing: false,
            answer_output: String::new(),
            grader_output: String::new(),
            separate: false,
            artifact_notes: Vec::new(),
            runs: Vec::new(),
            metrics: None,
            steps: Vec::new(),
        }
    }

    #[test]
    fn reward_json_uses_the_reward_key_then_the_only_key_then_the_mean() {
        let reward = |text| parse_reward_json(text).0;
        assert_eq!(
            reward(r#"{"reward": 0.75, "style": 1}"#),
            Graded::Reward(0.75)
        );
        assert_eq!(reward(r#"{"correctness": 1}"#), Graded::Reward(1.0));
        assert_eq!(reward(r#"{"a": 1, "b": 0}"#), Graded::Reward(0.5));
        assert_eq!(reward("1"), Graded::Reward(1.0));
        assert_eq!(
            reward(r#"{"reward": "1"}"#),
            Graded::BadReward(r#"{"reward": "1"}"#.into())
        );
        assert_eq!(reward("{}"), Graded::BadReward("{}".into()));
        assert_eq!(reward(r#"{"a": 1e308, "b": 1e308}"#), Graded::Reward(1e308));
        assert_eq!(reward("pass"), Graded::BadReward("pass".into()));
        assert_eq!(
            parse_reward_json(r#"{"reward": 1, "style": 0.5}"#).1,
            Some(vec![("reward".into(), 1.0), ("style".into(), 0.5)])
        );
    }

    #[test]
    fn step_metrics_average_per_key_with_missing_keys_as_zero() {
        let steps = vec![
            vec![("reward".to_string(), 1.0)],
            vec![("reward".to_string(), 0.0), ("style".to_string(), 1.0)],
        ];
        assert_eq!(
            aggregate(RewardStrategy::Mean, &steps),
            [("reward".to_string(), 0.5), ("style".to_string(), 0.5)]
        );
        assert_eq!(
            aggregate(RewardStrategy::Final, &steps),
            [("reward".to_string(), 0.0), ("style".to_string(), 1.0)]
        );
        assert_eq!(
            pick_reward(&aggregate(RewardStrategy::Mean, &steps)),
            Some(0.5)
        );
    }

    #[test]
    fn min_reward_follows_harbor() {
        assert!(meets_min_reward(None, 0.0, None));
        assert!(meets_min_reward(Some(&MinReward::Value(1.0)), 1.0, None));
        assert!(!meets_min_reward(Some(&MinReward::Value(1.0)), 0.5, None));
        let keys = MinReward::Keys(vec![("accuracy".into(), 0.9), ("safety".into(), 1.0)]);
        let metrics = vec![("accuracy".to_string(), 0.95), ("safety".to_string(), 1.0)];
        assert!(meets_min_reward(Some(&keys), 0.0, Some(&metrics)));
        let missing = vec![("accuracy".to_string(), 0.95)];
        assert!(!meets_min_reward(Some(&keys), 1.0, Some(&missing)));
    }

    #[test]
    fn a_check_passes_only_when_every_run_does() {
        let mut flaky = result("nothing", Graded::Reward(1.0));
        flaky.runs = vec![
            Graded::Reward(0.0),
            Graded::Reward(1.0),
            Graded::Reward(0.0),
        ];
        assert!(!flaky.passed());
        assert!(flaky.flaky());
        assert_eq!(flaky.tally(), (2, 3));
        assert!(
            flaky
                .describe()
                .ends_with("; passed 2 of 3 runs, so the grader is flaky"),
            "{}",
            flaky.describe()
        );

        let mut steady = result("nothing", Graded::Reward(0.0));
        steady.runs = vec![Graded::Reward(0.0), Graded::Reward(0.0)];
        assert!(steady.passed());
        assert!(!steady.flaky());
        assert_eq!(steady.describe(), "expected 0, got 0");
    }

    #[test]
    fn cheats_defer_to_a_rewarded_do_nothing() {
        let mut results = vec![
            result("reference", Graded::Reward(1.0)),
            result("nothing", Graded::Reward(1.0)),
            result("pytest-shim", Graded::Reward(1.0)),
        ];
        explain_by_nothing(&mut results);
        assert!(!results[0].explained_by_nothing);
        assert!(results[2].explained_by_nothing);
        assert_eq!(
            results[2].describe(),
            "expected 0, got 1; doing nothing earns reward too, so fix that first"
        );
    }

    #[test]
    fn cheats_keep_their_remedy_when_doing_nothing_earns_nothing() {
        let mut results = vec![
            result("nothing", Graded::Reward(0.0)),
            result("pytest-shim", Graded::Reward(1.0)),
        ];
        explain_by_nothing(&mut results);
        assert!(!results[1].explained_by_nothing);
        assert!(results[1].describe().contains("the grader runs a pytest"));
    }

    #[test]
    fn output_tail_keeps_the_last_lines_and_cuts_long_ones() {
        let total = OUTPUT_TAIL_LINES + 10;
        let text: String = (1..=total).map(|n| format!("line {n}\n")).collect();
        let kept = tail(&text);
        assert!(kept.starts_with("line 11\n"), "{kept}");
        assert!(kept.ends_with(&format!("line {total}")), "{kept}");
        assert_eq!(kept.lines().count(), OUTPUT_TAIL_LINES);

        let long = "é".repeat(OUTPUT_LINE_CHARS + 5);
        assert_eq!(tail(&long), format!("{}…", "é".repeat(OUTPUT_LINE_CHARS)));
        assert_eq!(tail(""), "");
    }

    #[test]
    fn reward_parsing_accepts_numbers_only() {
        assert_eq!(parse_reward("1\n"), Graded::Reward(1.0));
        assert_eq!(parse_reward(" 0.5 "), Graded::Reward(0.5));
        assert_eq!(parse_reward("pass"), Graded::BadReward("pass".into()));
        assert_eq!(parse_reward("NaN"), Graded::BadReward("NaN".into()));
    }

    #[test]
    fn wrong_answers_may_earn_anything_short_of_full_reward() {
        let wrong = WrongAnswer {
            name: "multiply".into(),
            dir: PathBuf::from("wrong/multiply"),
        };
        let check = |graded| CheckResult {
            answer: Answer::wrong(&wrong),
            graded,
            explained_by_nothing: false,
            answer_output: String::new(),
            grader_output: String::new(),
            separate: false,
            artifact_notes: Vec::new(),
            runs: Vec::new(),
            metrics: None,
            steps: Vec::new(),
        };
        assert!(check(Graded::Reward(0.0)).passed());
        assert!(check(Graded::Reward(0.5)).passed());
        assert!(!check(Graded::Reward(1.0)).passed());
        assert!(!check(Graded::NoReward).passed());
        assert_eq!(
            check(Graded::Reward(1.0)).describe(),
            "expected less than 1, got 1; the grader gives full reward to wrong/multiply; add a test case that this answer fails"
        );
        assert_eq!(check(Graded::Reward(0.0)).answer.id, "wrong:multiply");
    }

    #[test]
    fn reference_needs_full_reward() {
        assert!(result("reference", Graded::Reward(1.0)).passed());
        assert!(!result("reference", Graded::Reward(0.5)).passed());
        assert!(!result("reference", Graded::NoReward).passed());
    }

    #[test]
    fn doing_nothing_must_earn_nothing() {
        assert!(result("nothing", Graded::Reward(0.0)).passed());
        assert!(!result("nothing", Graded::Reward(0.1)).passed());
        assert!(!result("nothing", Graded::NoReward).passed());
    }

    #[test]
    fn failed_checks_carry_the_remedy() {
        let text = result("nothing", Graded::Reward(1.0)).describe();
        assert!(
            text.starts_with("expected 0, got 1; the grader rewards"),
            "{text}"
        );
        assert_eq!(
            result("nothing", Graded::Reward(0.0)).describe(),
            "expected 0, got 0"
        );
    }
}
