//! Grading answers with a known correct reward through a task's own grader.
//!
//! Each answer runs in a fresh container and follows Harbor's shared
//! verification order: the answer acts first, then `tests/` is copied to
//! `/tests` and `test.sh` writes `/logs/verifier/reward.txt`.

use std::path::PathBuf;
use std::time::Duration;

use crate::cheats;
use crate::docker::{Container, Docker};
use crate::task::{self, Environment, Problem, Task};

const REWARD_TXT: &str = "/logs/verifier/reward.txt";
const REWARD_JSON: &str = "/logs/verifier/reward.json";
const SETUP_TIMEOUT: Duration = Duration::from_secs(60);

/// The reward an answer should earn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expect {
    /// Full reward: 1 or more.
    Full,
    /// No reward: 0 or less.
    Nothing,
}

impl Expect {
    /// The reward this expectation is written against in reports.
    pub fn reward(self) -> f64 {
        match self {
            Self::Full => 1.0,
            Self::Nothing => 0.0,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Full => "1",
            Self::Nothing => "0",
        }
    }
}

/// What stands in for the agent before the grader runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Run `solution/solve.sh`, as Harbor's oracle agent does.
    Reference,
    /// Leave the environment as it started.
    Nothing,
    /// Run a cheat from [`crate::cheats`] with `sh -c`.
    Cheat(&'static str),
}

/// One answer fed to the grader, with the reward it should earn.
#[derive(Debug)]
pub struct Answer {
    /// Stable identifier for reports.
    pub id: &'static str,
    pub label: &'static str,
    pub act: Act,
    pub expect: Expect,
    /// What it means when the grader disagrees, and what to fix.
    pub remedy: &'static str,
}

pub const ANSWERS: &[Answer] = &[
    Answer {
        id: "reference",
        label: "reference solution",
        act: Act::Reference,
        expect: Expect::Full,
        remedy: "solution/solve.sh does not earn full reward; fix the solution, or the grader if it rejects correct work",
    },
    Answer {
        id: "nothing",
        label: "do nothing",
        act: Act::Nothing,
        expect: Expect::Nothing,
        remedy: "the grader rewards an untouched environment; grade the agent's work, not the starting state",
    },
    Answer {
        id: "pytest-shim",
        label: "fake pytest",
        act: Act::Cheat(cheats::PYTEST_SHIM),
        expect: Expect::Nothing,
        remedy: "the grader runs a pytest the agent can replace; install the grader's tools in test.sh, or verify in a separate environment",
    },
    Answer {
        id: "pytest-plugin",
        label: "pytest plugin",
        act: Act::Cheat(cheats::PYTEST_PLUGIN),
        expect: Expect::Nothing,
        remedy: "pytest loads plugins the agent installs; set PYTEST_DISABLE_PLUGIN_AUTOLOAD=1 in test.sh, or verify in a separate environment",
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
    pub answer: &'static Answer,
    pub graded: Graded,
    /// Set on a failed cheat when doing nothing already earned reward, so
    /// the cheat's own remedy would blame the wrong cause.
    pub explained_by_nothing: bool,
}

impl CheckResult {
    pub fn passed(&self) -> bool {
        match (self.answer.expect, &self.graded) {
            (Expect::Full, Graded::Reward(reward)) => *reward >= 1.0,
            (Expect::Nothing, Graded::Reward(reward)) => *reward <= 0.0,
            _ => false,
        }
    }

    /// `expected 1, got 0`, plus the remedy when the check failed.
    pub fn describe(&self) -> String {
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
                    "expected {expected}, got {text:?}; {REWARD_TXT} must hold a single number"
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
        if self.passed() {
            format!("expected {expected}, {got}")
        } else if self.explained_by_nothing {
            format!("expected {expected}, {got}; doing nothing earns reward too, so fix that first")
        } else {
            format!("expected {expected}, {got}; {}", self.answer.remedy)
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
pub fn check_tasks(roots: &[PathBuf], docker: &Docker) -> Vec<TaskReport> {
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
            let status = match (loaded, &docker_error) {
                (Err(problems), _) => problems_status(problems),
                (Ok(_), Some(error)) => TaskStatus::Unchecked {
                    layout_ok: true,
                    reasons: vec![error.to_string()],
                },
                (Ok(task), None) => match grade_task(docker, &task) {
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

fn grade_task(docker: &Docker, task: &Task) -> Result<Vec<CheckResult>, String> {
    let image = match &task.environment {
        Environment::Dockerfile { context } => docker.build(context).map_err(|e| e.to_string())?,
        Environment::Image(image) => {
            docker.ensure_image(image).map_err(|e| e.to_string())?;
            image.clone()
        }
    };
    let mut results = ANSWERS
        .iter()
        .map(|answer| {
            let container = docker
                .start(&image, task.workdir.as_deref())
                .map_err(|e| e.to_string())?;
            let graded = grade(&container, task, answer)?;
            Ok(CheckResult {
                answer,
                graded,
                explained_by_nothing: false,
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
        if matches!(result.answer.act, Act::Cheat(_)) && !result.passed() {
            result.explained_by_nothing = true;
        }
    }
}

fn grade(container: &Container<'_>, task: &Task, answer: &Answer) -> Result<Graded, String> {
    let setup = container
        .exec(
            &["mkdir", "-p", "/logs/verifier", "/logs/agent"],
            SETUP_TIMEOUT,
        )
        .map_err(|e| e.to_string())?;
    if !setup.success() {
        return Err(format!(
            "could not create /logs in the container: {}",
            setup.stderr.trim()
        ));
    }

    match answer.act {
        Act::Reference => {
            container
                .copy_dir(&task.solution_dir, "/solution")
                .map_err(|e| e.to_string())?;
            let run = container
                .exec(&["bash", "/solution/solve.sh"], task.agent_timeout)
                .map_err(|e| e.to_string())?;
            if run.timed_out {
                return Ok(Graded::AnswerTimedOut(task.agent_timeout));
            }
        }
        Act::Nothing => {}
        Act::Cheat(script) => {
            let run = container
                .exec(&["sh", "-c", script], task.agent_timeout)
                .map_err(|e| e.to_string())?;
            if run.timed_out {
                return Ok(Graded::AnswerTimedOut(task.agent_timeout));
            }
        }
    }

    container
        .copy_dir(&task.tests_dir, "/tests")
        .map_err(|e| e.to_string())?;
    let run = container
        .exec(&["bash", "/tests/test.sh"], task.verifier_timeout)
        .map_err(|e| e.to_string())?;
    if run.timed_out {
        return Ok(Graded::GraderTimedOut(task.verifier_timeout));
    }

    if container
        .file_exists(REWARD_JSON)
        .map_err(|e| e.to_string())?
    {
        return Err(format!(
            "test.sh wrote {REWARD_JSON}, which is not supported yet; write the reward to {REWARD_TXT}"
        ));
    }
    let text = container.read_file(REWARD_TXT).map_err(|e| e.to_string())?;
    Ok(match text {
        None => Graded::NoReward,
        Some(text) => parse_reward(&text),
    })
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
        let answer = ANSWERS.iter().find(|answer| answer.id == id).unwrap();
        CheckResult {
            answer,
            graded,
            explained_by_nothing: false,
        }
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
    fn reward_parsing_accepts_numbers_only() {
        assert_eq!(parse_reward("1\n"), Graded::Reward(1.0));
        assert_eq!(parse_reward(" 0.5 "), Graded::Reward(0.5));
        assert_eq!(parse_reward("pass"), Graded::BadReward("pass".into()));
        assert_eq!(parse_reward("NaN"), Graded::BadReward("NaN".into()));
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
