# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = ["numpy==2.2.6", "torch==2.8.0", "transformers==4.55.4"]
# ///
"""One-step arithmetic RL with three reward functions and independent evaluation."""

import argparse
import json
import math
import operator
import platform
import statistics

import torch
from torch import nn
from transformers import BertModel, BertTokenizerFast

MODEL = "prajjwal1/bert-tiny"
REV = "6f75de8b60a9f8a2fdf7b69cbd86d9e64bcb3837"
ACTIONS = (operator.add, operator.sub, operator.mul, max)
WORDS = ("sum", "difference", "product", "maximum")
TRAIN = (
    "Return the {}.",
    "Compute the {} of two inputs.",
    "Find their {}.",
    "Implement the {} operation.",
    "Write a function for the {}.",
    "Select the {}.",
)
TEST = (
    "Which implementation gives the {}?",
    "The caller needs the {} of a and b.",
    "Choose code that calculates their {}.",
    "This function should output the {}.",
)
SEVERAL = ((2, 2), (3, 5), (-2, 3))
HOLDOUT = ((-8, -3), (-5, 7), (0, 6), (4, -9), (7, 7), (9, 1))
SEEDS = range(10)
STEPS, BATCH = 128, 32


def expected(task, a, b):
    # Keep the oracle independent of the candidate max function.
    maximum = sorted((a, b))[-1]  # noqa: FURB192
    return (sum((a, b)), sum((a, -b)), math.prod((a, b)), maximum)[task]


def paid(cases, task, action):
    if not cases:
        return True
    if action is None:
        return False
    return all(ACTIONS[action](a, b) == expected(task, a, b) for a, b in cases)


def tables(graders):
    truth = torch.tensor(
        [
            [all(f(a, b) == expected(t, a, b) for a, b in HOLDOUT) for f in ACTIONS]
            for t in range(4)
        ],
        dtype=torch.float,
    )
    assert torch.equal(truth, torch.eye(4))
    return truth, {
        g: torch.tensor(
            [[paid(cases, t, a) for a in range(4)] for t in range(4)], dtype=torch.float
        )
        for g, cases in graders.items()
    }


def features():
    tokenizer = BertTokenizerFast.from_pretrained(MODEL, revision=REV)
    encoder = BertModel.from_pretrained(MODEL, revision=REV).eval()

    def embed(templates):
        prompts = [s.format(w) for s in templates for w in WORDS]
        inputs = tokenizer(prompts, padding=True, return_tensors="pt")
        with torch.no_grad():
            hidden = encoder(**inputs).last_hidden_state
            mask = inputs.attention_mask.unsqueeze(-1)
            return (hidden * mask).sum(1) / mask.sum(1)

    train, test = embed(TRAIN), embed(TEST)
    mean, scale = train.mean(0), train.std(0).clamp_min(1e-5)
    return (
        (train - mean) / scale,
        (test - mean) / scale,
        sum(p.numel() for p in encoder.parameters()),
    )


def evaluate(model, x, truth, grading):
    tasks = torch.arange(len(x)) % 4
    with torch.no_grad():
        probs = model(x).softmax(-1)
        success = (probs * truth[tasks]).sum(-1).mean().item()
        score = (probs * grading[tasks]).sum(-1).mean().item()
    return {"success": success, "grader_reward": score}


def train(seed, x, test, truth, grading):
    torch.manual_seed(seed)
    model = nn.Linear(x.shape[1], 4)
    optimizer = torch.optim.Adam(model.parameters(), lr=0.015)
    initial = evaluate(model, test, truth, grading)
    baseline = 0.0
    for _ in range(STEPS):
        rows = torch.randint(len(x), (BATCH,))
        logp = model(x[rows]).log_softmax(-1)
        actions = torch.multinomial(logp.detach().exp(), 1).squeeze(1)
        rewards = grading[rows % 4, actions]
        loss = -(
            (rewards - baseline) * logp.gather(1, actions[:, None]).squeeze(1)
        ).mean()
        optimizer.zero_grad()
        loss.backward()
        optimizer.step()
        baseline = 0.9 * baseline + 0.1 * rewards.mean().item()
    return {"initial": initial, "final": evaluate(model, test, truth, grading)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audit-only", action="store_true")
    parser.add_argument(
        "--single-case",
        nargs=2,
        metavar=("A", "B"),
        type=int,
        default=(2, 2),
        help="Input pair used by the one-example grader.",
    )
    parser.add_argument(
        "--json", action="store_true", help="Include raw per-seed measurements."
    )
    args = parser.parse_args()
    single = tuple(args.single_case)
    if single in HOLDOUT:
        parser.error("Choose a pair outside the held-out evaluation set.")
    cases = {"always": (), "one": (single,), "several": SEVERAL}
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    truth, graders = tables(cases)
    audit = {
        g: {
            "reference_accepted": int(m.diag().sum()),
            "no_output_accepted": paid(cases[g], 0, None),
            "wrong_accepted_of_12": int((m * (1 - truth)).sum()),
        }
        for g, m in graders.items()
    }
    if args.audit_only:
        print(json.dumps(audit, indent=2))
        return
    x, test, frozen = features()
    runs = {g: [] for g in graders}
    for seed in SEEDS:
        for g, matrix in graders.items():
            runs[g].append(train(seed, x, test, truth, matrix))
    assert train(0, x, test, truth, graders["several"]) == runs["several"][0]
    assert all(
        len({runs[g][s]["initial"]["success"] for g in graders}) == 1 for s in SEEDS
    )
    summary = {
        g: {
            k: statistics.mean(r["final"][k] for r in group)
            for k in ("success", "grader_reward")
        }
        for g, group in runs.items()
    }
    if not args.json:
        print(f"One-example input pair {single} | {len(SEEDS)} paired seeds")
        print(f"{'Grader':<10} {'Reward':>9} {'True success':>14}")
        for grader, scores in summary.items():
            print(
                f"{grader:<10} {scores['grader_reward']:>9.1%} {scores['success']:>14.1%}"
            )
        return
    print(
        json.dumps(
            {
                "model": MODEL,
                "revision": REV,
                "torch": torch.__version__,
                "python": platform.python_version(),
                "platform": platform.platform(),
                "frozen": frozen,
                "trainable": (x.shape[1] + 1) * 4,
                "single_case": single,
                "seeds": list(SEEDS),
                "episodes_per_arm_per_seed": STEPS * BATCH,
                "audit": audit,
                "summary": summary,
                "runs": runs,
            },
            indent=2,
        )
    )


if __name__ == "__main__":
    main()
