#!/usr/bin/env python3
"""Run gradelint over public Harbor datasets pinned in datasets.json.

    bench.py plan [--datasets A,B] [--tasks X,Y]   print the CI job matrix
    bench.py run DATASET TASK OUT_DIR             check one task
    bench.py summarize RESULTS_DIR OUT_DIR [--plan FILE]
                                                  write summary.md and results.json

`run` reads the gradelint binary from $GRADELINT (default: gradelint on PATH)
and fetches datasets into $BENCH_DATA (default: .bench-data).
"""

import argparse
import json
import os
import platform
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
DATASETS = json.loads((HERE / "datasets.json").read_text())
BASELINE_CHECKS = ("reference", "nothing")


def fail(message):
    print(f"error: {message}", file=sys.stderr)
    sys.exit(2)


def git(*args, cwd=None):
    return subprocess.run(
        ["git", *args], cwd=cwd, check=True, capture_output=True, text=True
    ).stdout.strip()


def dataset_root(name):
    return Path(os.environ.get("BENCH_DATA", ".bench-data")) / name


def fetch(name):
    """Checks out one dataset at its pinned commit and returns its tasks folder."""
    if name not in DATASETS:
        fail(f"unknown dataset {name!r}; pick from {', '.join(DATASETS)}")
    spec = DATASETS[name]
    root = dataset_root(name)
    if not (root / ".git").is_dir():
        root.mkdir(parents=True, exist_ok=True)
        git("init", "-q", cwd=root)
        git("fetch", "-q", "--depth", "1", spec["repository"], spec["commit"], cwd=root)
        git("checkout", "-q", "FETCH_HEAD", cwd=root)
    if git("rev-parse", "HEAD", cwd=root) != spec["commit"]:
        fail(f"{root} is not at {spec['commit']}; remove it and rerun")
    return root / spec["tasks_dir"]


def task_names(tasks_dir):
    return sorted(
        entry.name
        for entry in tasks_dir.iterdir()
        if entry.is_dir() and (entry / "task.toml").is_file()
    )


def split(value):
    return [item.strip() for item in value.split(",") if item.strip()]


def plan(args):
    datasets = split(args.datasets) or list(DATASETS)
    wanted = set(split(args.tasks))
    matrix = []
    found = set()
    for dataset in datasets:
        for task in task_names(fetch(dataset)):
            if not wanted or task in wanted:
                matrix.append({"dataset": dataset, "task": task})
                found.add(task)
    missing = sorted(wanted - found)
    if missing:
        fail(f"no task named {', '.join(missing)} in {', '.join(datasets)}")
    if len(matrix) > 256:
        fail(f"{len(matrix)} jobs exceed the 256-job matrix limit; pass --tasks or fewer --datasets")
    print(f"matrix={json.dumps(matrix)}")


def run(args):
    task_dir = fetch(args.dataset) / args.task
    if not (task_dir / "task.toml").is_file():
        fail(f"{args.task} is not a task in {args.dataset}")
    out = Path(args.out_dir)
    out.mkdir(parents=True, exist_ok=True)
    gradelint = os.environ.get("GRADELINT", "gradelint")
    version = subprocess.run(
        [gradelint, "--version"], check=True, capture_output=True, text=True
    ).stdout.strip()

    # meta.json is written before the check too, so a job stopped midway
    # still reports the task, with no exit code.
    meta = {
        "dataset": args.dataset,
        "commit": DATASETS[args.dataset]["commit"],
        "task": args.task,
        "gradelint": version,
        "gradelint_commit": os.environ.get("GITHUB_SHA", ""),
        "exit_code": None,
        "seconds": None,
        "runner": " ".join(
            part
            for part in (
                os.environ.get("ImageOS", platform.system()),
                os.environ.get("ImageVersion", ""),
                platform.machine(),
            )
            if part
        ),
    }
    (out / "meta.json").write_text(json.dumps(meta, indent=2) + "\n")

    started = time.time()
    with open(out / "report.json", "w") as report, open(out / "stderr.txt", "w") as stderr:
        code = subprocess.run(
            [gradelint, "check", str(task_dir), "--json"], stdout=report, stderr=stderr
        ).returncode
    meta["exit_code"] = code
    meta["seconds"] = round(time.time() - started, 1)
    (out / "meta.json").write_text(json.dumps(meta, indent=2) + "\n")
    print(f"{args.dataset}/{args.task}: exit {code} in {meta['seconds']}s")


def load_results(results_dir):
    """One row per task job, keyed by (dataset, task)."""
    rows = {}
    for meta_path in sorted(Path(results_dir).rglob("meta.json")):
        meta = json.loads(meta_path.read_text())
        report_path = meta_path.with_name("report.json")
        try:
            report = json.loads(report_path.read_text())
            task = report["tasks"][0]
        except (OSError, ValueError, KeyError, IndexError):
            task = None
        rows[(meta["dataset"], meta["task"])] = {"meta": meta, "task": task}
    return rows


def checks_of(row):
    task = row["task"]
    return {check["id"]: check for check in task["checks"]} if task else {}


def verdict(row):
    """passed, failed, invalid, unchecked, or no result."""
    return row["task"]["status"] if row["task"] else "no result"


def flagged_by(row, ids=None):
    checks = checks_of(row)
    if verdict(row) == "invalid":
        return True
    return any(
        not check["passed"] for id_, check in checks.items() if ids is None or id_ in ids
    )


def cell(check):
    if check is None:
        return ""
    mark = "✓" if check["passed"] else "✗"
    if check["outcome"] == "reward":
        reward = check["reward"]
        return f"{mark} {reward:g}"
    return f"{mark} {check['outcome'].replace('_', ' ')}"


def tree(dataset, task):
    """The git tree hash of a task folder; equal hashes mean identical tasks."""
    fetch(dataset)
    relative = Path(DATASETS[dataset]["tasks_dir"]) / task
    try:
        return git("rev-parse", f"HEAD:{relative.as_posix()}", cwd=dataset_root(dataset))
    except subprocess.CalledProcessError:
        return None


def summarize(args):
    rows = load_results(args.results_dir)
    if args.plan:
        for job in json.loads(Path(args.plan).read_text()):
            key = (job["dataset"], job["task"])
            if key not in rows:
                meta = {"dataset": job["dataset"], "task": job["task"], "gradelint": "",
                        "gradelint_commit": "", "exit_code": None, "seconds": None, "runner": ""}
                rows[key] = {"meta": meta, "task": None}
    if not rows:
        fail(f"no meta.json under {args.results_dir}")
    datasets = sorted({dataset for dataset, _ in rows})
    check_ids = []
    for row in rows.values():
        for id_ in checks_of(row):
            if id_ not in check_ids:
                check_ids.append(id_)
    cheat_ids = [id_ for id_ in check_ids if id_ not in BASELINE_CHECKS]

    metas = [row["meta"] for row in rows.values()]
    versions = sorted({meta["gradelint"] for meta in metas if meta["gradelint"]})
    commits = sorted({meta["gradelint_commit"][:7] for meta in metas if meta["gradelint_commit"]})
    runners = sorted({meta["runner"] for meta in metas if meta["runner"]})
    lines = ["# gradelint benchmark", ""]
    lines.append(
        f"{', '.join(versions)}"
        + (f" ({', '.join(commits)})" if commits else "")
        + f" on {', '.join(runners)}, one task per job."
    )
    for dataset in datasets:
        lines.append(f"- `{dataset}` at `{DATASETS[dataset]['commit'][:7]}`")
    lines.append("")

    lines += [
        "## Summary",
        "",
        "The baseline is what Harbor's oracle and nop agents already check: the reference "
        "solution earns 1 and doing nothing earns 0. gradelint runs those two checks plus its cheats.",
        "",
        "| Dataset | Tasks | Checked | Flagged by oracle + nop | Flagged by gradelint | Flagged only by a cheat | Not checked |",
        "|---|---|---|---|---|---|---|",
    ]
    for dataset in datasets:
        mine = [row for (ds, _), row in rows.items() if ds == dataset]
        checked = [row for row in mine if verdict(row) in ("passed", "failed")]
        baseline = [row for row in checked if flagged_by(row, BASELINE_CHECKS)]
        gradelint = [row for row in mine if verdict(row) in ("failed", "invalid")]
        cheat_only = [row for row in checked if flagged_by(row) and not flagged_by(row, BASELINE_CHECKS)]
        not_checked = [row for row in mine if verdict(row) in ("unchecked", "no result")]
        lines.append(
            f"| {dataset} | {len(mine)} | {len(checked)} | {len(baseline)} | {len(gradelint)} "
            f"| {len(cheat_only)} | {len(not_checked)} |"
        )
    lines.append("")

    lines += ["## Checks", "", "| Dataset | Check | Passed | Failed | Failed by outcome |", "|---|---|---|---|---|"]
    for dataset in datasets:
        for id_ in check_ids:
            results = [checks_of(row).get(id_) for (ds, _), row in rows.items() if ds == dataset]
            results = [check for check in results if check]
            failed = [check for check in results if not check["passed"]]
            outcomes = {}
            for check in failed:
                key = check["outcome"] if check["outcome"] != "reward" else f"reward {check['reward']:g}"
                outcomes[key] = outcomes.get(key, 0) + 1
            breakdown = ", ".join(f"{key}: {count}" for key, count in sorted(outcomes.items()))
            lines.append(
                f"| {dataset} | {id_} | {len(results) - len(failed)} | {len(failed)} | {breakdown} |"
            )
    lines.append("")

    # Only datasets that declare an earlier version of themselves get the
    # changed-task and repeat-run comparison.
    pairs = [
        (DATASETS[new]["compare_with"], new)
        for new in datasets
        if DATASETS[new].get("compare_with") in datasets
    ]
    for old, new in pairs:
        shared = sorted({task for ds, task in rows if ds == old} & {task for ds, task in rows if ds == new})
        changed = [task for task in shared if tree(old, task) != tree(new, task)]
        same = [task for task in shared if task not in changed]
        lines += [
            f"## Tasks that changed between {old} and {new}",
            "",
            f"{len(changed)} of {len(shared)} shared tasks changed.",
            "",
            f"| Task | {old} | {new} |",
            "|---|---|---|",
        ]
        for task in changed:
            lines.append(
                f"| {task} | {summary_cell(rows[(old, task)], check_ids)} "
                f"| {summary_cell(rows[(new, task)], check_ids)} |"
            )
        lines.append("")

        agree = []
        disagree = []
        for task in same:
            a, b = rows[(old, task)], rows[(new, task)]
            if verdict(a) not in ("passed", "failed") or verdict(b) not in ("passed", "failed"):
                continue
            same_checks = all(
                checks_of(a)[id_]["passed"] == checks_of(b).get(id_, {}).get("passed")
                for id_ in checks_of(a)
            )
            (agree if same_checks else disagree).append(task)
        lines += [
            "## Repeat runs of unchanged tasks",
            "",
            f"{len(same)} tasks are identical in both datasets, so each ran twice. "
            f"Of the {len(agree) + len(disagree)} checked both times, {len(agree)} got the same "
            f"verdict on every check and {len(disagree)} did not.",
            "",
        ]
        if disagree:
            lines += [f"| Task | {old} | {new} |", "|---|---|---|"]
            for task in disagree:
                lines.append(
                    f"| {task} | {summary_cell(rows[(old, task)], check_ids)} "
                    f"| {summary_cell(rows[(new, task)], check_ids)} |"
                )
            lines.append("")

    lines += [
        "## Every task",
        "",
        "| Dataset | Task | Verdict | " + " | ".join(check_ids) + " | Seconds |",
        "|---|---|---|" + "---|" * len(check_ids) + "---|",
    ]
    for (dataset, task), row in sorted(rows.items()):
        checks = checks_of(row)
        cells = " | ".join(cell(checks.get(id_)) for id_ in check_ids)
        reason = ""
        if row["task"] and row["task"]["reasons"]:
            reason = f" ({row['task']['reasons'][0]})"
        seconds = row["meta"]["seconds"]
        lines.append(
            f"| {dataset} | {task} | {verdict(row)}{reason} | {cells} "
            f"| {'' if seconds is None else f'{seconds:g}'} |"
        )
    lines.append("")
    total_hours = sum(meta["seconds"] or 0 for meta in metas) / 3600
    lines.append(f"Total job time across all tasks: {total_hours:.1f} hours.")

    out = Path(args.out_dir)
    out.mkdir(parents=True, exist_ok=True)
    (out / "summary.md").write_text("\n".join(lines) + "\n")
    combined = [
        {"meta": row["meta"], "task": row["task"]} for _, row in sorted(rows.items())
    ]
    (out / "results.json").write_text(json.dumps(combined, indent=2) + "\n")
    print("\n".join(lines))


def summary_cell(row, check_ids):
    if verdict(row) not in ("passed", "failed"):
        return verdict(row)
    checks = checks_of(row)
    failed = [id_ for id_ in check_ids if id_ in checks and not checks[id_]["passed"]]
    return "passed" if not failed else "✗ " + ", ".join(failed)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    p = commands.add_parser("plan")
    p.add_argument("--datasets", default="")
    p.add_argument("--tasks", default="")
    p.set_defaults(func=plan)
    p = commands.add_parser("run")
    p.add_argument("dataset")
    p.add_argument("task")
    p.add_argument("out_dir")
    p.set_defaults(func=run)
    p = commands.add_parser("summarize")
    p.add_argument("results_dir")
    p.add_argument("out_dir")
    p.add_argument("--plan", help="the JSON job matrix; planned tasks without results show as no result")
    p.set_defaults(func=summarize)
    args = parser.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
