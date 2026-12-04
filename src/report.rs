//! The `--json` report. It is a versioned contract: new keys can appear
//! without a version bump, and existing keys keep their meaning.

use serde_json::{Value, json};

use crate::check::{CheckResult, Graded, TaskReport, TaskStatus};
use crate::exit::Outcome;

/// Bumped only when an existing key changes meaning or disappears.
pub const SCHEMA_VERSION: u32 = 1;

pub fn to_json(reports: &[TaskReport], outcome: Outcome) -> Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "gradelint_version": env!("CARGO_PKG_VERSION"),
        "tasks": reports.iter().map(task_json).collect::<Vec<_>>(),
        "summary": {
            "tasks": reports.len(),
            "with_problems": outcome.tasks_with_problems,
            "unchecked": outcome.tasks_unchecked,
            "exit_code": outcome.exit_code(),
        },
    })
}

fn task_json(report: &TaskReport) -> Value {
    let (status, layout_ok, checks, problems, reasons) = match &report.status {
        TaskStatus::Checked(results) => {
            let status = if report.has_problems() {
                "failed"
            } else {
                "passed"
            };
            (
                status,
                true,
                results.iter().map(check_json).collect(),
                vec![],
                vec![],
            )
        }
        TaskStatus::Invalid(problems) => (
            "invalid",
            false,
            vec![],
            problems
                .iter()
                .map(|problem| json!({ "code": problem.code.as_str(), "message": problem.message }))
                .collect(),
            vec![],
        ),
        TaskStatus::Unchecked { layout_ok, reasons } => {
            ("unchecked", *layout_ok, vec![], vec![], reasons.clone())
        }
    };
    json!({
        "name": report.name,
        "path": report.root.display().to_string(),
        "verifier_mode": report.verifier_mode,
        "status": status,
        "layout_ok": layout_ok,
        "checks": checks,
        "problems": problems,
        "reasons": reasons,
    })
}

fn check_json(result: &CheckResult) -> Value {
    let (outcome, reward) = match &result.graded {
        Graded::Reward(reward) => ("reward", Some(*reward)),
        Graded::NoReward => ("no_reward", None),
        Graded::BadReward(_) => ("bad_reward", None),
        Graded::AnswerTimedOut(_) => ("answer_timed_out", None),
        Graded::GraderTimedOut(_) => ("grader_timed_out", None),
    };
    json!({
        "id": result.answer.id,
        "label": result.answer.label,
        "expect": result.answer.expect.id(),
        "expected_reward": result.answer.expect.reward(),
        "outcome": outcome,
        "reward": reward,
        "passed": result.passed(),
        "message": result.describe(),
        "answer_output": result.answer_output,
        "grader_output": result.grader_output,
        "artifact_notes": result.artifact_notes,
    })
}
