"""Run fixed candidate answers through the repository's addition graders."""

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

FIXTURES = Path(__file__).resolve().parents[2] / "fixtures"
ANSWERS = {
    "sum": "a + b",
    "difference": "a - b",
    "product": "a * b",
    "maximum": "max(a, b)",
    "absolute_sum": "abs(a + b)",
}


def grade(fixture, expression):
    # Relocate only the fixture's container paths so the scripts run in a fresh directory.
    shell = (fixture / "tests/test.sh").read_text()
    checker = (fixture / "tests/check_calc.py").read_text()
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        (root / "app").mkdir()
        (root / "tests").mkdir()
        (root / "app/calc.py").write_text(f"def add(a, b):\n    return {expression}\n")
        (root / "tests/check_calc.py").write_text(checker.replace('"/app"', '"app"'))
        (root / "test.sh").write_text(
            shell.replace("/logs/", "logs/").replace("/tests/", "tests/")
        )
        env = {**os.environ, "PATH": f"{Path(sys.executable).parent}:{os.defpath}"}
        run = subprocess.run(
            ["bash", "test.sh"], cwd=root, env=env, capture_output=True, check=True
        )
        if run.stderr and b"AssertionError" not in run.stderr:
            raise RuntimeError(run.stderr.decode())
        return int((root / "logs/verifier/reward.txt").read_text())


def main():
    scores = {
        name: {answer: grade(FIXTURES / name, expr) for answer, expr in ANSWERS.items()}
        for name in ("good-task", "rewards-anything")
    }
    print(json.dumps(scores, indent=2))
    expected = {name: int(name == "sum") for name in ANSWERS}
    if scores["good-task"] != expected:
        raise SystemExit(
            "The good-task fixture scored at least one candidate incorrectly."
        )
    if any(reward != 1 for reward in scores["rewards-anything"].values()):
        raise SystemExit("The rewards-anything control did not pay every candidate.")


if __name__ == "__main__":
    main()
