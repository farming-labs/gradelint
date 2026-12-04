use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use gradelint::check::{self, TaskReport, TaskStatus};
use gradelint::docker::Docker;
use gradelint::exit::{self, Outcome};
use gradelint::{report, task};

const EXAMPLES: &str = "\
Examples:
  gradelint check ./tasks/fix-login-bug
  gradelint check ./tasks
  gradelint check ./tasks --json > gradelint.json
  gradelint check ./tasks --runs 3

Environment:
  GRADELINT_DOCKER  container CLI to run (default: docker)

Exit codes:
  0  every task passed
  1  gradelint could not check every task
  2  usage error
  3  at least one task has a problem";

/// Test that RL task graders can't be fooled.
#[derive(Parser)]
#[command(name = "gradelint", version, about, after_help = EXAMPLES)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run answers with a known reward through each task's grader.
    Check {
        /// A Harbor task folder, or a folder whose subfolders are tasks.
        #[arg(required = true, value_name = "PATH")]
        paths: Vec<PathBuf>,

        /// Print a JSON report (schema_version 1) instead of text.
        #[arg(long)]
        json: bool,

        /// Grade each answer this many times; a check passes only when
        /// every run does, which exposes flaky graders.
        #[arg(long, default_value_t = 1, value_name = "N", value_parser = clap::value_parser!(u16).range(1..=100))]
        runs: u16,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Check { paths, json, runs } => run_check(
            &paths,
            json,
            check::Options {
                runs: usize::from(runs),
            },
        ),
    }
}

fn run_check(paths: &[PathBuf], json: bool, options: check::Options) -> ExitCode {
    let mut roots = Vec::new();
    let mut usage_errors = Vec::new();
    for path in paths {
        match task::discover(path) {
            Ok(found) => roots.extend(found),
            Err(message) => usage_errors.push(message),
        }
    }
    if !usage_errors.is_empty() {
        for message in usage_errors {
            eprintln!("error: {message}");
        }
        return ExitCode::from(exit::USAGE);
    }

    let reports = check::check_tasks(&roots, &Docker::from_env(), options);
    let mut outcome = Outcome::default();
    for report in &reports {
        if report.is_unchecked() {
            outcome.tasks_unchecked += 1;
        } else if report.has_problems() {
            outcome.tasks_with_problems += 1;
        }
    }

    if json {
        println!("{:#}", report::to_json(&reports, outcome));
    } else {
        for task_report in &reports {
            print_report(task_report);
        }
        println!("{}", summary(reports.len(), outcome));
    }
    ExitCode::from(outcome.exit_code())
}

fn print_report(report: &TaskReport) {
    println!("{}", report.name);
    match &report.status {
        TaskStatus::Checked(results) => {
            let width = results
                .iter()
                .map(|result| result.answer.label.chars().count())
                .max()
                .unwrap_or(0);
            println!("  ✓ layout");
            for result in results {
                let mark = if result.passed() { "✓" } else { "✗" };
                println!(
                    "  {mark} {:<width$}  {}",
                    result.answer.label,
                    result.describe()
                );
                if !result.passed() {
                    for note in &result.artifact_notes {
                        println!("      artifact: {note}");
                    }
                }
            }
        }
        TaskStatus::Invalid(problems) => {
            for problem in problems {
                println!("  ✗ {}", problem.message);
            }
        }
        TaskStatus::Unchecked { layout_ok, reasons } => {
            if *layout_ok {
                println!("  ✓ layout");
            }
            for reason in reasons {
                println!("  - not checked: {reason}");
            }
        }
    }
    println!();
}

fn summary(total: usize, outcome: Outcome) -> String {
    let tasks = plural(total, "task");
    if outcome.tasks_unchecked > 0 {
        format!(
            "{} of {tasks} could not be checked; {} with problems",
            outcome.tasks_unchecked, outcome.tasks_with_problems
        )
    } else if outcome.tasks_with_problems > 0 {
        format!("{} of {tasks} with problems", outcome.tasks_with_problems)
    } else {
        format!("{tasks} checked, no problems")
    }
}

fn plural(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}
