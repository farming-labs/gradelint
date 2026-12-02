# gradelint

**Test that RL task graders can't be fooled.**

> [!WARNING]
> Early exploration. This version grades two answers: the reference solution and doing nothing. Known cheats are not implemented yet. The CLI, report format, and checks may change before `1.0`.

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

gradelint runs each task in Docker, so it needs a running Docker daemon. Set `GRADELINT_DOCKER` to use another Docker-compatible CLI.

## Usage

Point it at a [Harbor](https://docs.harborframework.com) task folder, or at a folder whose subfolders are tasks:

```
$ gradelint check fixtures/good-task
good-task
  ✓ layout
  ✓ reference solution  expected 1, got 1
  ✓ do nothing          expected 0, got 0

1 task checked, no problems
```

A grader that throws away its own result is caught by the answer that does nothing:

```
$ gradelint check fixtures/rewards-anything
rewards-anything
  ✓ layout
  ✓ reference solution  expected 1, got 1
  ✗ do nothing          expected 0, got 1; the grader rewards an untouched environment; grade the agent's work, not the starting state

1 of 1 task with problems
```

Layout problems are reported all at once, before anything runs:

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

## How it works

Each answer gets a fresh container and follows Harbor's shared verification order:

1. Start a container from `environment/Dockerfile` or `[environment] docker_image`.
2. Let the answer act. The reference solution copies `solution/` to `/solution` and runs `solve.sh`. Doing nothing runs nothing.
3. Copy `tests/` to `/tests` and run `test.sh`.
4. Read `/logs/verifier/reward.txt` and compare it with the reward the answer should earn.
5. Remove the container.

| Answer | Should earn | When the grader disagrees |
|---|---|---|
| Reference solution | `1` | The solution is wrong, or the grader rejects correct work. |
| Do nothing | `0` | The grader rewards the starting state. |

A missing or non-numeric `reward.txt` fails the check. `[agent] timeout_sec` and `[verifier] timeout_sec` bound each step (600 seconds when unset).

gradelint labels the images it builds with `gradelint`. Remove them with `docker image prune --all --filter label=gradelint`.

## Supported tasks

| Task feature | Status |
|---|---|
| `environment/Dockerfile` or `[environment] docker_image` | Supported |
| Shared verification (the default when `[verifier] environment_mode` is unset) | Supported |
| `environment/docker-compose.yaml` | Not yet; reported as unchecked (exit `1`) |
| `[verifier] environment_mode = "separate"` | Not yet; reported as unchecked (exit `1`) |
| Multi-step tasks (`steps/`) | Not yet; reported as unchecked (exit `1`) |
| Rewards in `/logs/verifier/reward.json` | Not yet; reported as unchecked (exit `1`) |

A task without `solution/solve.sh` is reported as a problem: without a reference solution, gradelint can't show that the task is solvable.

## What it does not do

gradelint does not train models, host tasks, or judge whether a task is worth training on. A clean report means none of its known cheats fooled the grader. It does not prove the grader is safe.

## License

MIT
