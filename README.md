# gradelint

**Test that RL task graders can't be fooled.**

> [!WARNING]
> Early exploration. This version checks task layout only; running answers through the grader is not implemented yet. The CLI, report format, and checks may change before `1.0`.

An RL task is a folder: an instruction, a container, a reference solution, and a grader script that writes a reward. During training, the model does more of whatever earns reward. If the grader can be fooled, the model learns to fool it.

gradelint plays the cheater before the model does. It runs answers whose correct reward is already known through the task's own grader, and reports every grader that gives the wrong score.

```
answer fed to the grader     should get   if the grader disagrees
───────────────────────────  ──────────   ───────────────────────────
reference solution           1            the task can't be solved
do nothing                   0            the grader rewards nothing
known cheat                  0            the model will learn the cheat
```

## Install

```sh
cargo install --git https://github.com/farming-labs/gradelint
```

## Usage

Point it at a [Harbor](https://docs.harborframework.com) task folder, or at a folder whose subfolders are tasks:

```
$ gradelint check ./tasks/fix-add-bug
fix-add-bug
  ✓ layout

1 task checked, no problems
```

Every layout problem in a task is reported at once:

```
$ gradelint check ./tasks/broken-task
broken-task
  ✗ missing tests/test.sh; Harbor runs this script to grade the task
  ✗ missing solution/solve.sh; add a reference solution so gradelint can prove the task is solvable

1 of 1 task with problems
```

| Exit code | Meaning |
|---|---|
| `0` | Every task passed. |
| `1` | gradelint could not check every task. |
| `2` | Usage error, such as a path that doesn't exist. |
| `3` | At least one task has a problem. |

## Supported tasks

| Task feature | Status |
|---|---|
| `environment/Dockerfile` or `[environment] docker_image` | Supported |
| Shared verification (the default when `[verifier] environment_mode` is unset) | Supported |
| `environment/docker-compose.yaml` | Not yet; reported as unchecked (exit `1`) |
| `[verifier] environment_mode = "separate"` | Not yet; reported as unchecked (exit `1`) |
| Multi-step tasks (`steps/`) | Not yet; reported as unchecked (exit `1`) |

A task without `solution/solve.sh` is reported as a problem: without a reference solution, gradelint can't show that the task is solvable.

## What it does not do

gradelint does not train models, host tasks, or judge whether a task is worth training on. A clean report means none of its known cheats fooled the grader. It does not prove the grader is safe.

## License

MIT
