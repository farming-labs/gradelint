use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use gradelint::exit::{self, Outcome};
use gradelint::task::{self, Problem};

const EXAMPLES: &str = "\
Examples:
  gradelint check ./tasks/fix-login-bug
  gradelint check ./tasks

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
    /// Check Harbor task folders.
    Check {
        /// A Harbor task folder, or a folder whose subfolders are tasks.
        #[arg(required = true, value_name = "PATH")]
        paths: Vec<PathBuf>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Check { paths } => check(&paths),
    }
}

fn check(paths: &[PathBuf]) -> ExitCode {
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

    let mut outcome = Outcome::default();
    for root in &roots {
        println!("{}", task::display_name(root));
        match task::load(root) {
            Ok(_) => println!("  ✓ layout"),
            Err(problems) => {
                print_problems(&problems);
                if problems.iter().any(|problem| problem.code.is_unsupported()) {
                    outcome.tasks_unchecked += 1;
                } else {
                    outcome.tasks_with_problems += 1;
                }
            }
        }
        println!();
    }

    println!("{}", summary(roots.len(), outcome));
    ExitCode::from(outcome.exit_code())
}

fn print_problems(problems: &[Problem]) {
    for problem in problems {
        let mark = if problem.code.is_unsupported() {
            "-"
        } else {
            "✗"
        };
        println!("  {mark} {}", problem.message);
    }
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
