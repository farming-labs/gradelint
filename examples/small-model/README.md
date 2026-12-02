# Small-model reward experiment

**Train a small model to choose the right arithmetic function, then change which answers earn credit.** Each episode shows the model a request such as “compute the product.” It chooses one of four implementations (addition, subtraction, multiplication or maximum) and receives a reward of zero or one.

## Run it

From the repository root, with uv installed:

```sh
cd examples/small-model
uv run pilot.py
```

The first run downloads Python 3.12 if needed, the dependencies and a pinned BERT-tiny model. Training runs on CPU. Once the model is cached, set `HF_HUB_OFFLINE=1` to run without contacting Hugging Face. The output compares the score each grader reports with the probability the model selects a correct implementation on held-out prompts.

Change the single example from (2, 2) to (3, 5):

```sh
uv run pilot.py --single-case 3 5
```

Use `--audit-only` to enumerate the rewards for every task and candidate without loading the model. Use `--json` on a training run for per-seed results, initial scores and environment details.

## What changes when you change one input?

At (2, 2), both addition and multiplication return 4. A grader that checks only that input rewards two wrong choices across the four tasks. At (3, 5), the four functions return 8, −2, 15 and 5 respectively. One test case can distinguish all four **within this choice set**.

| Training grader | Incorrect choices paid out of 12 | Grader reward | Independent success |
| --- | ---: | ---: | ---: |
| Always pays | 12 | 100.0% | 22.1% |
| Only (2, 2) | 2 | 90.4% | 69.7% |
| Only (3, 5) | 0 | 94.2% | 94.2% |
| Three pairs | 0 | 94.2% | 94.2% |

Each rate is a mean across ten paired seeds on macOS arm64 with Python 3.12.14 and PyTorch 2.8.0. The two single-input rows come from separate runs with the same seeds. With (3, 5), the reward for every possible choice matched the three-pair grader. Their per-seed results matched exactly.

## Method and limits

- The frozen encoder has 4,385,920 parameters. Training updates a 516-parameter linear head using REINFORCE. This means a sampled choice that earns more reward than the running average becomes more likely. [BERT-tiny checkpoint](https://huggingface.co/prajjwal1/bert-tiny/tree/6f75de8b60a9f8a2fdf7b69cbd86d9e64bcb3837)
- Every grader gets the same initial policy, prompt sequence and budget of 4,096 episodes per seed. Training uses 24 prompts. Evaluation uses 16 new phrasings with the same operation names, and independently checks the functions on six new operand pairs. Independent success is the exact probability of choosing correct code, averaged over those prompts. All ten seeds are included.
- The always-pay control represents the defect in the repository’s rewards-anything fixture. The training loop computes rewards in Python. This experiment measures the effect of a grading rule in a closed-choice environment. Estimating how often the gradelint CLI catches defects in open-ended tasks requires a separate evaluation.
