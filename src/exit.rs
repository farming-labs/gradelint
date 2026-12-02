//! Exit codes. One function maps a run's outcome to its code so the two
//! can't drift.

/// Every task was checked and nothing was wrong.
pub const OK: u8 = 0;
/// gradelint could not finish checking: a tool was missing or a task used a
/// feature this version can't check.
pub const FAILURE: u8 = 1;
/// The command line was wrong, for example a path that doesn't exist.
pub const USAGE: u8 = 2;
/// At least one task has a problem.
pub const FINDINGS: u8 = 3;

/// What happened across every task in one run.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    /// Tasks that have at least one problem.
    pub tasks_with_problems: usize,
    /// Tasks gradelint could not check.
    pub tasks_unchecked: usize,
}

impl Outcome {
    /// An incomplete run fails before findings do, so a partial result is
    /// never reported as a verdict.
    pub fn exit_code(self) -> u8 {
        if self.tasks_unchecked > 0 {
            FAILURE
        } else if self.tasks_with_problems > 0 {
            FINDINGS
        } else {
            OK
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_run_exits_zero() {
        assert_eq!(Outcome::default().exit_code(), OK);
    }

    #[test]
    fn problems_exit_with_findings() {
        let outcome = Outcome {
            tasks_with_problems: 2,
            tasks_unchecked: 0,
        };
        assert_eq!(outcome.exit_code(), FINDINGS);
    }

    #[test]
    fn unchecked_tasks_win_over_findings() {
        let outcome = Outcome {
            tasks_with_problems: 2,
            tasks_unchecked: 1,
        };
        assert_eq!(outcome.exit_code(), FAILURE);
    }
}
