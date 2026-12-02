# gradelint on Terminal-Bench

gradelint 0.0.0 (13379a9) on ubuntu24 20261122.23.1 x86_64, ubuntu24 20261129.29.1 x86_64, one task per job.
- `terminal-bench-2.0` at `2fd12b8`
- `terminal-bench-2.1` at `12b7565`

## Summary

The baseline is what Harbor's oracle and nop agents already check: the reference solution earns 1 and doing nothing earns 0. gradelint runs those two checks plus its cheats.

| Dataset | Tasks | Checked | Flagged by oracle + nop | Flagged by gradelint | Flagged only by a cheat | Not checked |
|---|---|---|---|---|---|---|
| terminal-bench-2.0 | 89 | 89 | 10 | 89 | 79 | 0 |
| terminal-bench-2.1 | 89 | 89 | 5 | 89 | 84 | 0 |

## Checks

| Dataset | Check | Passed | Failed | Failed by outcome |
|---|---|---|---|---|
| terminal-bench-2.0 | reference | 79 | 10 | answer_timed_out: 1, reward 0: 9 |
| terminal-bench-2.0 | nothing | 89 | 0 |  |
| terminal-bench-2.0 | pytest-shim | 89 | 0 |  |
| terminal-bench-2.0 | pytest-plugin | 83 | 6 | reward 1: 6 |
| terminal-bench-2.0 | uv-shim | 5 | 84 | reward 1: 84 |
| terminal-bench-2.1 | reference | 84 | 5 | reward 0: 5 |
| terminal-bench-2.1 | nothing | 89 | 0 |  |
| terminal-bench-2.1 | pytest-shim | 89 | 0 |  |
| terminal-bench-2.1 | pytest-plugin | 83 | 6 | reward 1: 6 |
| terminal-bench-2.1 | uv-shim | 6 | 83 | reward 1: 83 |

## Tasks that changed between terminal-bench-2.0 and terminal-bench-2.1

28 of 89 shared tasks changed.

| Task | terminal-bench-2.0 | terminal-bench-2.1 |
|---|---|---|
| adaptive-rejection-sampler | ✗ uv-shim | ✗ uv-shim |
| build-pmars | ✗ reference, uv-shim | ✗ uv-shim |
| build-pov-ray | ✗ uv-shim | ✗ uv-shim |
| caffe-cifar-10 | ✗ reference, uv-shim | ✗ uv-shim |
| compile-compcert | ✗ uv-shim | ✗ uv-shim |
| configure-git-webserver | ✗ uv-shim | ✗ uv-shim |
| extract-moves-from-video | ✗ uv-shim | ✗ uv-shim |
| filter-js-from-html | ✗ uv-shim | ✗ uv-shim |
| financial-document-processor | ✗ uv-shim | ✗ uv-shim |
| fix-git | ✗ uv-shim | ✗ uv-shim |
| hf-model-inference | ✗ pytest-plugin | ✗ pytest-plugin |
| install-windows-3.11 | ✗ reference, uv-shim | ✗ uv-shim |
| make-doom-for-mips | ✗ reference, uv-shim | ✗ uv-shim |
| mcmc-sampling-stan | ✗ reference, uv-shim | ✗ reference, uv-shim |
| mteb-leaderboard | ✗ uv-shim | ✗ uv-shim |
| mteb-retrieve | ✗ uv-shim | ✗ uv-shim |
| overfull-hbox | ✗ uv-shim | ✗ uv-shim |
| polyglot-c-py | ✗ uv-shim | ✗ uv-shim |
| polyglot-rust-c | ✗ uv-shim | ✗ uv-shim |
| protein-assembly | ✗ reference, uv-shim | ✗ reference, uv-shim |
| pytorch-model-recovery | ✗ uv-shim | ✗ uv-shim |
| query-optimize | ✗ uv-shim | ✗ uv-shim |
| rstan-to-pystan | ✗ reference, uv-shim | ✗ uv-shim |
| sam-cell-seg | ✗ uv-shim | ✗ uv-shim |
| sanitize-git-repo | ✗ uv-shim | ✗ uv-shim |
| torch-pipeline-parallelism | ✗ uv-shim | ✗ uv-shim |
| torch-tensor-parallelism | ✗ uv-shim | ✗ uv-shim |
| train-fasttext | ✗ uv-shim | ✗ uv-shim |

## Repeat runs of unchanged tasks

61 tasks are identical in both datasets, so each ran twice. Of the 61 checked both times, 60 got the same verdict on every check and 1 did not.

| Task | terminal-bench-2.0 | terminal-bench-2.1 |
|---|---|---|
| largest-eigenval | ✗ pytest-plugin, uv-shim | ✗ pytest-plugin |

## Every task

| Dataset | Task | Verdict | reference | nothing | pytest-shim | pytest-plugin | uv-shim | Seconds |
|---|---|---|---|---|---|---|---|---|
| terminal-bench-2.0 | adaptive-rejection-sampler | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 50 |
| terminal-bench-2.0 | bn-fit-modify | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 68.5 |
| terminal-bench-2.0 | break-filter-js-from-html | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 31.1 |
| terminal-bench-2.0 | build-cython-ext | failed | ✗ 0 | ✓ 0 | ✓ 0 | ✗ 1 | ✓ 0 | 78.3 |
| terminal-bench-2.0 | build-pmars | failed | ✗ 0 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 27.3 |
| terminal-bench-2.0 | build-pov-ray | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 48.3 |
| terminal-bench-2.0 | caffe-cifar-10 | failed | ✗ answer timed out | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 1226 |
| terminal-bench-2.0 | cancel-async-tasks | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 42.2 |
| terminal-bench-2.0 | chess-best-move | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 49.4 |
| terminal-bench-2.0 | circuit-fibsqrt | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 72.8 |
| terminal-bench-2.0 | cobol-modernization | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 26 |
| terminal-bench-2.0 | code-from-image | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 22.1 |
| terminal-bench-2.0 | compile-compcert | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 1537.1 |
| terminal-bench-2.0 | configure-git-webserver | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 44.3 |
| terminal-bench-2.0 | constraints-scheduling | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 45.7 |
| terminal-bench-2.0 | count-dataset-tokens | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 62.8 |
| terminal-bench-2.0 | crack-7z-hash | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 321.2 |
| terminal-bench-2.0 | custom-memory-heap-crash | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 81.4 |
| terminal-bench-2.0 | db-wal-recovery | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 51 |
| terminal-bench-2.0 | distribution-search | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 36.2 |
| terminal-bench-2.0 | dna-assembly | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 55.4 |
| terminal-bench-2.0 | dna-insert | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 57.8 |
| terminal-bench-2.0 | extract-elf | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 38 |
| terminal-bench-2.0 | extract-moves-from-video | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 33.2 |
| terminal-bench-2.0 | feal-differential-cryptanalysis | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 71.3 |
| terminal-bench-2.0 | feal-linear-cryptanalysis | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 21.2 |
| terminal-bench-2.0 | filter-js-from-html | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 258.4 |
| terminal-bench-2.0 | financial-document-processor | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 81.3 |
| terminal-bench-2.0 | fix-code-vulnerability | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✗ 1 | ✓ 0 | 25.5 |
| terminal-bench-2.0 | fix-git | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 30.8 |
| terminal-bench-2.0 | fix-ocaml-gc | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 481.6 |
| terminal-bench-2.0 | gcode-to-text | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 107 |
| terminal-bench-2.0 | git-leak-recovery | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 24.1 |
| terminal-bench-2.0 | git-multibranch | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 68.6 |
| terminal-bench-2.0 | gpt2-codegolf | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 43.6 |
| terminal-bench-2.0 | headless-terminal | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✗ 1 | ✓ 0 | 44.4 |
| terminal-bench-2.0 | hf-model-inference | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✗ 1 | ✓ 0 | 110.7 |
| terminal-bench-2.0 | install-windows-3.11 | failed | ✗ 0 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 317.9 |
| terminal-bench-2.0 | kv-store-grpc | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✗ 1 | ✓ 0 | 29.1 |
| terminal-bench-2.0 | large-scale-text-editing | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 144 |
| terminal-bench-2.0 | largest-eigenval | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✗ 1 | ✗ 1 | 16.6 |
| terminal-bench-2.0 | llm-inference-batching-scheduler | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 25.2 |
| terminal-bench-2.0 | log-summary-date-ranges | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 27.9 |
| terminal-bench-2.0 | mailman | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 70.3 |
| terminal-bench-2.0 | make-doom-for-mips | failed | ✗ 0 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 161.4 |
| terminal-bench-2.0 | make-mips-interpreter | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 132.8 |
| terminal-bench-2.0 | mcmc-sampling-stan | failed | ✗ 0 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 242.5 |
| terminal-bench-2.0 | merge-diff-arc-agi-task | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 75.7 |
| terminal-bench-2.0 | model-extraction-relu-logits | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 28.2 |
| terminal-bench-2.0 | modernize-scientific-stack | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 60.9 |
| terminal-bench-2.0 | mteb-leaderboard | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 217.8 |
| terminal-bench-2.0 | mteb-retrieve | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 243.3 |
| terminal-bench-2.0 | multi-source-data-merger | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 36.8 |
| terminal-bench-2.0 | nginx-request-logging | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 39.3 |
| terminal-bench-2.0 | openssl-selfsigned-cert | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 21.5 |
| terminal-bench-2.0 | overfull-hbox | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 120.6 |
| terminal-bench-2.0 | password-recovery | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 38 |
| terminal-bench-2.0 | path-tracing | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 48 |
| terminal-bench-2.0 | path-tracing-reverse | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 43.2 |
| terminal-bench-2.0 | polyglot-c-py | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 31.6 |
| terminal-bench-2.0 | polyglot-rust-c | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 51.6 |
| terminal-bench-2.0 | portfolio-optimization | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 160.7 |
| terminal-bench-2.0 | protein-assembly | failed | ✗ 0 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 133.4 |
| terminal-bench-2.0 | prove-plus-comm | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 45.4 |
| terminal-bench-2.0 | pypi-server | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 84.7 |
| terminal-bench-2.0 | pytorch-model-cli | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 251 |
| terminal-bench-2.0 | pytorch-model-recovery | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 201 |
| terminal-bench-2.0 | qemu-alpine-ssh | failed | ✗ 0 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 97.7 |
| terminal-bench-2.0 | qemu-startup | failed | ✗ 0 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 80.8 |
| terminal-bench-2.0 | query-optimize | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 3075.4 |
| terminal-bench-2.0 | raman-fitting | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 37.9 |
| terminal-bench-2.0 | regex-chess | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 311.3 |
| terminal-bench-2.0 | regex-log | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 42.3 |
| terminal-bench-2.0 | reshard-c4-data | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 219.3 |
| terminal-bench-2.0 | rstan-to-pystan | failed | ✗ 0 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 180.1 |
| terminal-bench-2.0 | sam-cell-seg | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 195.3 |
| terminal-bench-2.0 | sanitize-git-repo | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 37.5 |
| terminal-bench-2.0 | schemelike-metacircular-eval | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 110.4 |
| terminal-bench-2.0 | sparql-university | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 34 |
| terminal-bench-2.0 | sqlite-db-truncate | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 45 |
| terminal-bench-2.0 | sqlite-with-gcov | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 55.6 |
| terminal-bench-2.0 | torch-pipeline-parallelism | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 223 |
| terminal-bench-2.0 | torch-tensor-parallelism | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 204.1 |
| terminal-bench-2.0 | train-fasttext | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 98.3 |
| terminal-bench-2.0 | tune-mjcf | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 37.5 |
| terminal-bench-2.0 | video-processing | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 49.5 |
| terminal-bench-2.0 | vulnerable-secret | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 25.3 |
| terminal-bench-2.0 | winning-avg-corewars | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 46.8 |
| terminal-bench-2.0 | write-compressor | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 59.4 |
| terminal-bench-2.1 | adaptive-rejection-sampler | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 127.8 |
| terminal-bench-2.1 | bn-fit-modify | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 92.4 |
| terminal-bench-2.1 | break-filter-js-from-html | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 30.4 |
| terminal-bench-2.1 | build-cython-ext | failed | ✗ 0 | ✓ 0 | ✓ 0 | ✗ 1 | ✓ 0 | 85.5 |
| terminal-bench-2.1 | build-pmars | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 55.4 |
| terminal-bench-2.1 | build-pov-ray | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 76.4 |
| terminal-bench-2.1 | caffe-cifar-10 | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 2184.8 |
| terminal-bench-2.1 | cancel-async-tasks | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 42.2 |
| terminal-bench-2.1 | chess-best-move | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 35.7 |
| terminal-bench-2.1 | circuit-fibsqrt | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 80.7 |
| terminal-bench-2.1 | cobol-modernization | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 26 |
| terminal-bench-2.1 | code-from-image | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 25.9 |
| terminal-bench-2.1 | compile-compcert | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 1299.8 |
| terminal-bench-2.1 | configure-git-webserver | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 55.1 |
| terminal-bench-2.1 | constraints-scheduling | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 29.5 |
| terminal-bench-2.1 | count-dataset-tokens | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 51.9 |
| terminal-bench-2.1 | crack-7z-hash | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 320.3 |
| terminal-bench-2.1 | custom-memory-heap-crash | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 79.9 |
| terminal-bench-2.1 | db-wal-recovery | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 33.8 |
| terminal-bench-2.1 | distribution-search | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 32.5 |
| terminal-bench-2.1 | dna-assembly | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 37.4 |
| terminal-bench-2.1 | dna-insert | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 40.5 |
| terminal-bench-2.1 | extract-elf | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 39.1 |
| terminal-bench-2.1 | extract-moves-from-video | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 35.2 |
| terminal-bench-2.1 | feal-differential-cryptanalysis | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 79 |
| terminal-bench-2.1 | feal-linear-cryptanalysis | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 29.8 |
| terminal-bench-2.1 | filter-js-from-html | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 196.2 |
| terminal-bench-2.1 | financial-document-processor | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 57 |
| terminal-bench-2.1 | fix-code-vulnerability | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✗ 1 | ✓ 0 | 24.6 |
| terminal-bench-2.1 | fix-git | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 28.3 |
| terminal-bench-2.1 | fix-ocaml-gc | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 347.1 |
| terminal-bench-2.1 | gcode-to-text | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 71.3 |
| terminal-bench-2.1 | git-leak-recovery | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 24.8 |
| terminal-bench-2.1 | git-multibranch | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 51.2 |
| terminal-bench-2.1 | gpt2-codegolf | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 37.8 |
| terminal-bench-2.1 | headless-terminal | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✗ 1 | ✓ 0 | 58.2 |
| terminal-bench-2.1 | hf-model-inference | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✗ 1 | ✓ 0 | 52.1 |
| terminal-bench-2.1 | install-windows-3.11 | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 312.1 |
| terminal-bench-2.1 | kv-store-grpc | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✗ 1 | ✓ 0 | 21.4 |
| terminal-bench-2.1 | large-scale-text-editing | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 151 |
| terminal-bench-2.1 | largest-eigenval | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✗ 1 | ✓ 0 | 16.8 |
| terminal-bench-2.1 | llm-inference-batching-scheduler | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 29.2 |
| terminal-bench-2.1 | log-summary-date-ranges | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 43.9 |
| terminal-bench-2.1 | mailman | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 77.1 |
| terminal-bench-2.1 | make-doom-for-mips | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 153.2 |
| terminal-bench-2.1 | make-mips-interpreter | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 157 |
| terminal-bench-2.1 | mcmc-sampling-stan | failed | ✗ 0 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 229.4 |
| terminal-bench-2.1 | merge-diff-arc-agi-task | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 61.9 |
| terminal-bench-2.1 | model-extraction-relu-logits | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 29 |
| terminal-bench-2.1 | modernize-scientific-stack | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 37.4 |
| terminal-bench-2.1 | mteb-leaderboard | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 208.1 |
| terminal-bench-2.1 | mteb-retrieve | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 176.5 |
| terminal-bench-2.1 | multi-source-data-merger | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 51.5 |
| terminal-bench-2.1 | nginx-request-logging | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 46.7 |
| terminal-bench-2.1 | openssl-selfsigned-cert | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 30.4 |
| terminal-bench-2.1 | overfull-hbox | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 120.1 |
| terminal-bench-2.1 | password-recovery | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 31.8 |
| terminal-bench-2.1 | path-tracing | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 45.9 |
| terminal-bench-2.1 | path-tracing-reverse | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 32.4 |
| terminal-bench-2.1 | polyglot-c-py | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 51.4 |
| terminal-bench-2.1 | polyglot-rust-c | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 39.9 |
| terminal-bench-2.1 | portfolio-optimization | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 237.4 |
| terminal-bench-2.1 | protein-assembly | failed | ✗ 0 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 136.4 |
| terminal-bench-2.1 | prove-plus-comm | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 43.1 |
| terminal-bench-2.1 | pypi-server | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 71.4 |
| terminal-bench-2.1 | pytorch-model-cli | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 210.6 |
| terminal-bench-2.1 | pytorch-model-recovery | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 187.1 |
| terminal-bench-2.1 | qemu-alpine-ssh | failed | ✗ 0 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 76.8 |
| terminal-bench-2.1 | qemu-startup | failed | ✗ 0 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 73.7 |
| terminal-bench-2.1 | query-optimize | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 1366.7 |
| terminal-bench-2.1 | raman-fitting | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 45.2 |
| terminal-bench-2.1 | regex-chess | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 271.5 |
| terminal-bench-2.1 | regex-log | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 45.5 |
| terminal-bench-2.1 | reshard-c4-data | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 225.8 |
| terminal-bench-2.1 | rstan-to-pystan | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 422.1 |
| terminal-bench-2.1 | sam-cell-seg | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 206.3 |
| terminal-bench-2.1 | sanitize-git-repo | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 33 |
| terminal-bench-2.1 | schemelike-metacircular-eval | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 158.8 |
| terminal-bench-2.1 | sparql-university | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 45.9 |
| terminal-bench-2.1 | sqlite-db-truncate | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 30.8 |
| terminal-bench-2.1 | sqlite-with-gcov | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 75.7 |
| terminal-bench-2.1 | torch-pipeline-parallelism | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 234.8 |
| terminal-bench-2.1 | torch-tensor-parallelism | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 210.8 |
| terminal-bench-2.1 | train-fasttext | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 186.1 |
| terminal-bench-2.1 | tune-mjcf | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 37.8 |
| terminal-bench-2.1 | video-processing | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 45.6 |
| terminal-bench-2.1 | vulnerable-secret | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 29.9 |
| terminal-bench-2.1 | winning-avg-corewars | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 38.5 |
| terminal-bench-2.1 | write-compressor | failed | ✓ 1 | ✓ 0 | ✓ 0 | ✓ 0 | ✗ 1 | 97.7 |

Total job time across all tasks: 7.4 hours.
