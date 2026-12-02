# Benchmark

**gradelint run over every task in Terminal-Bench 2.0 and 2.1, one task per GitHub Actions job.**

Two questions:

1. Does gradelint find graders that pay out when the work wasn't done, beyond what the existing checks find?
2. Does it hold up on real tasks: images of several gigabytes, hour-long reference solutions, graders that download their own tools?

## Baseline

Harbor already ships two of gradelint's checks as built-in agents, for checking tasks. The oracle agent runs `solution/solve.sh` and should earn 1. The nop agent does nothing and should earn 0. They match gradelint's `reference` and `nothing` checks, so the baseline is those two checks, run the same way in the same job.

Anything gradelint flags beyond the baseline comes from a cheat: `pytest-shim`, `pytest-plugin`, or `uv-shim`. A cheat does none of the task, so when a grader pays a cheat anything above 0, the grader was fooled. No judgement call is needed to count it.

The pytest cheats were written before looking at Terminal-Bench. `uv-shim` was written after reading its graders: 82 of 89 tasks in 2.0 download uv with `curl` while grading and run pytest through `uvx`, which the pytest cheats can't reach.

## Ground truth

Terminal-Bench 2.1 is the maintainers' corrected 2.0. Its README says 26 tasks were modified "to fix bugs, modify timeouts or resources, or improve robustness to reward hacking". Comparing the folders, 28 of the 89 tasks differ in at least one file. Running both versions shows two things:

- Whether gradelint flags a 2.0 task that 2.1 fixed, and stops flagging it in 2.1.
- How stable each verdict is. The 61 tasks that are identical in both versions run twice, and any check that changes its verdict between the two runs is noise.

## Setup

| | |
|---|---|
| Datasets | [terminal-bench-2](https://github.com/harbor-framework/terminal-bench-2) at `2fd12b8`, [terminal-bench-2-1](https://github.com/harbor-framework/terminal-bench-2-1) at `12b7565` (pinned in [`datasets.json`](datasets.json)) |
| Runner | GitHub-hosted `ubuntu-24.04` (4 vCPU, 16 GB RAM), one task per job |
| Limits | Each task's own `[agent]` and `[verifier]` timeouts, and 330 minutes per job |
| Not applied | Each task's `cpus`, `memory_mb`, and `storage_mb` limits. gradelint does not set container limits yet. |

## Run it

```sh
gh workflow run benchmark.yml                              # both datasets, every task
gh workflow run benchmark.yml -f datasets=terminal-bench-2.1 -f tasks=fix-git,chess-best-move
```

The Summarize job writes the tables to the run page and uploads `benchmark-summary` with `summary.md` and `results.json`, which carries every check's reward and output tail.

To check one task locally with Docker running:

```sh
cargo build --release
GRADELINT=target/release/gradelint python3 bench/bench.py run terminal-bench-2.0 fix-git out/fix-git
```
