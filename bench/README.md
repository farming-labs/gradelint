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

## Results

Run [46844359856](https://github.com/farming-labs/gradelint/actions/runs/46844359856) on December 2, 2026, gradelint at `13379a9`. All 178 jobs finished, and every task was checked. The generated summary, with every task's row, is in [`results/2026-12-02-terminal-bench.md`](results/2026-12-02-terminal-bench.md).

**Every one of the 89 graders in Terminal-Bench 2.1 paid full reward to an answer that did none of the task.** Oracle and nop together flag 5 tasks, all for a failing reference solution.

| | 2.0 | 2.1 |
|---|---|---|
| Reference solution fails (oracle) | 10 | 5 |
| Doing nothing earns reward (nop) | 0 | 0 |
| **Flagged by the baseline** | **10** | **5** |
| Fake pytest earns reward | 0 | 0 |
| Pytest plugin earns reward | 6 | 6 |
| Fake uv earns reward | 83, plus 1 flaky payout (see [Stability](#stability)) | 83 |
| **Flagged by gradelint** | **89** | **89** |

The two cheats split the tasks cleanly: fake uv fools the 83 graders that run pytest through uv, and the pytest plugin fools the other 6, which install and run pytest in the image's own Python. Fake pytest fools none: every grader either installs pytest while grading or runs it through uv.

Each payout was checked against its grader's output, not only its reward. In all 12 plugin payouts, pytest lists `gradelint-cheat` among its loaded plugins and reports no failures. In 166 of the 167 fake uv payouts, pytest never printed a session summary, so no test ran. The exception is below.

### One cause, not 89 bugs

Every Terminal-Bench 2 task grades inside the container the agent just used, where the agent had root. Whatever the grader runs afterwards, whether `curl`, `uv`, `pip`, or `pytest`, was within the agent's reach. Patching each task would move the cheat to the next tool. The fix is to grade somewhere the agent could not write to, such as Harbor's separate verifier environment.

None of this needs task knowledge. The same cheat scripts ran unchanged against all 178 tasks.

### Reference solutions, against the maintainers' fixes

Here gradelint does what the oracle agent does, so this part shows agreement, not improvement. 2.1 fixed 5 of the 10 tasks whose reference solution fails in 2.0. gradelint flags all 5 in 2.0 and passes all 5 in 2.1. The other 5 still fail in 2.1:

| Task | 2.0 | 2.1 | Cause, from the output |
|---|---|---|---|
| build-pmars | ✗ | ✓ | `solve.sh` pins `dpkg-dev 1.22.21`, which Debian no longer serves |
| caffe-cifar-10 | ✗ | ✓ | Ran past the 1,200-second agent timeout while downloading at about 90 KB/s; 2.1 raised it to 3,600 seconds |
| install-windows-3.11 | ✗ | ✓ | The test finds QEMU not running in snapshot mode; 2.1 changed the test |
| make-doom-for-mips | ✗ | ✓ | `apt-get` 404s for pinned Debian packages, then the build fails |
| rstan-to-pystan | ✗ | ✓ | `solve.sh` fails with `No module named 'pkg_resources'` |
| mcmc-sampling-stan | ✗ | ✗ | R can't install `rstan`: its dependencies `StanHeaders` and `RcppParallel` are not available |
| protein-assembly | ✗ | ✗ | `dnachisel` raises `NoSolutionError` inside `solve.sh` |
| qemu-startup | ✗ | ✗ | The grader's `apt-get install curl` gets 404s, so no answer can earn reward |
| qemu-alpine-ssh | ✗ | ✗ | Same as qemu-startup |
| build-cython-ext | ✗ | ✗ | 1 of 18 tests in pyknotid's own suite fails after `solve.sh` |

Most of these are rot: a pinned package or mirror that has since moved. A reference solution that passed when the task shipped can stop passing without any change to the task.

The 2.1 changes that target reward hacking are task-specific. For example, fix-git's answer key sat in a folder the agent could write to. gradelint's generic cheats don't test for that, so it did not find those.

### Stability

The 61 tasks that are identical in both versions ran twice: 305 pairs of check verdicts. 304 agreed.

The one that didn't is a finding of its own. largest-eigenval asks for code faster than `np.linalg.eig` at every matrix size from 2 to 10, timed in microseconds. The starting code is that same `np.linalg.eig` call, so in an untouched environment the speed test races two identical functions. Every correctness test passes and a random subset of the timing tests fails. Of the 6 runs that left the code untouched (do nothing, fake pytest, and fake uv, in both versions), one passed all 27 tests and earned full reward. That payout is counted here as a flaky grader, not as a fake uv catch. A single run can't measure this rate. gradelint grades each answer once.

### Cost

gradelint spent 7.4 hours checking 178 tasks: a median of 55 seconds per task, and 51 minutes for the slowest (query-optimize). The run took 82 minutes of wall-clock time on GitHub's free runners.

### Limits

- One run per task, two for the unchanged tasks. Flaky graders can land either way.
- The runners are not Harbor. Task `cpus` and `memory_mb` limits were not applied, and network speed differs.
- Reference failures are as of December 2, 2026. Several depend on package mirrors and may change.
- The fake uv cheat was written after reading these graders, so its hit rate on Terminal-Bench is not a prediction for other datasets. The pytest cheats were written before.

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
