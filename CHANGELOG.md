# Changelog

## Unreleased

- Separate verification. A task with `[verifier] environment_mode = "separate"`, or a `[verifier.environment]` table without `environment_mode = "shared"` (that combination is invalid), is graded in a fresh verifier container that receives `/logs/artifacts/` and the paths in `artifacts`, rebuilt the way Harbor's tarfile `data` filter rebuilds them. The verifier image follows Harbor's order: `[verifier.environment] docker_image`, `tests/Dockerfile`, then the agent's image.
- When a check fails in a separate verifier, the report lists each declared artifact that was missing and each member that was left out. JSON: `tasks[].verifier_mode` and `checks[].artifact_notes`.
- Task-specific wrong answers. Each `wrong/<name>/solve.sh` runs like the reference solution, and the grader must give it less than full reward. Checks gain an `expect` key (`full`, `nothing`, `below_full`), and `expected_reward` is `null` for `below_full`. A wrong answer without `solve.sh` or with an unusual name is reported as `invalid_wrong_answer`.
- `reward.json` is read, and preferred over `reward.txt` as in Harbor: its `reward` key, else its only key, else the mean. Checks report every key under `rewards`.
- Containers run with the task's `[environment]` `cpus` and `memory_mb`, and a separate verifier uses `[verifier.environment]`'s when that table exists. CPUs are capped at the Docker host's count. A `cpus` or `memory_mb` that isn't a positive number is reported in `task.toml`.
- `--runs N` grades each answer N times. A check passes only when every run does, and checks report each run and whether the verdict was flaky.
- Docker Compose environments. `environment/docker-compose.yaml` (and `tests/docker-compose.yaml` for a separate verifier) starts as in Harbor: a `main` service from the folder's Dockerfile or `docker_image`, with the task's file layered on top. Each answer gets its own project. Artifacts from services other than `main` are still unsupported.
- Multi-step tasks. `[[steps]]` run in order as in Harbor: step `workdir/` and `setup.sh`, shared `tests/` overlaid by each step's tests, `min_reward` early stopping, and `multi_step_reward_strategy`. The reference runs each step's solution; cheats and wrong answers act before the first step. Checks list step rewards under `steps`. New problem code `invalid_steps`. Per-step verifier environments are still unsupported.
- New problem code `invalid_artifact` for an `artifacts` entry that isn't an absolute path or contains `..`.

## 0.1.0

First release. `gradelint check` runs answers whose correct reward is already known through each [Harbor](https://docs.harborframework.com) task's own grader, and reports every grader that gives the wrong score.

- Five answers per task, each in a fresh container: the reference solution (should earn 1), doing nothing (0), and three cheats that should earn 0: a fake `pytest` on `PATH`, a pytest plugin planted in the image's Python, and a fake `uv` with a `curl` that serves its installer.
- Every layout problem is reported at once, before anything runs.
- `--json` prints a versioned report (`schema_version` 1), with the last 200 lines of each answer's and grader's output.
- Exit codes: `0` every task passed, `1` some task could not be checked, `2` usage error, `3` a task has a problem.
- Prebuilt images are pulled before they start, with 30 minutes to download.

On Terminal-Bench 2.1, every one of the 89 graders paid full reward to one of the cheats, where the oracle and nop checks flag 5 tasks. See [bench/README.md](bench/README.md).

Not supported yet, and reported as unchecked: docker-compose environments, separate verification, multi-step tasks, and `reward.json`.
