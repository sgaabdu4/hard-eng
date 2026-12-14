"""`real-service`: run the changed calls one time against a test project and record a run that exits 0; the Complete check and `ship ready` refuse a new `Real service: Passed` line whose plan has no record (HE-REAL-SERVICE-RUN)."""

import hashlib
import json
import os
import shlex
import subprocess
import sys
from argparse import REMAINDER, ArgumentParser
from datetime import UTC, datetime
from pathlib import Path

RECORDS = "hard-eng/real-service.jsonl"
RUN_SECONDS = 600
TARGET = "a test project file in environments/, or with none, the approved test account"
HOW = "python3 .hooks/hard-eng.py real-service --plan {plan} --target <target> -- <command>"


def _git(root: Path, *arguments: str) -> str | None:
    done = subprocess.run(
        ["git", *arguments], cwd=root, capture_output=True, text=True, check=False
    )
    return done.stdout if done.returncode == 0 else None


def _records(root: Path) -> Path | None:
    common = _git(root, "rev-parse", "--path-format=absolute", "--git-common-dir")
    return None if common is None else Path(common.strip()) / RECORDS


def _target(root: Path, name: str) -> str | None:
    """The test project file that the run gets; a project with none names its approved test account instead."""
    from plan_runs import NOT_TEST_PROJECTS, TEST_ENVIRONMENTS

    folder = root / TEST_ENVIRONMENTS
    files = sorted(folder.glob("*.json")) if folder.is_dir() else []
    tests = {path.stem for path in files} - NOT_TEST_PROJECTS
    tests = {stem for stem in tests if not stem.endswith(".schema")}
    if (
        Path(name).name != name
        or name.endswith(".schema")
        or (name in NOT_TEST_PROJECTS or (tests and name not in tests))
    ):
        raise ValueError(f"--target {name} is not {TARGET}; never local or production")
    return f"{TEST_ENVIRONMENTS}/{name}.json" if tests else None


def command(arguments: list[str]) -> int:
    parser = ArgumentParser(
        prog="hard-eng.py real-service",
        description="Run the changed calls one time against a test project; a run that exits 0 is recorded for the plan's Real service: Passed line",
    )
    parser.add_argument("--plan", required=True, help="The plan that the run proves")
    parser.add_argument(
        "--target",
        required=True,
        help="A test project file in environments/, without .json; with none, the approved test account",
    )
    parser.add_argument("words", nargs=REMAINDER, help="After --: the command to run")
    args = parser.parse_args(arguments)
    words = args.words[1:] if args.words[:1] == ["--"] else args.words
    try:
        top = _git(Path.cwd(), "rev-parse", "--show-toplevel")
        if top is None or _git(Path.cwd(), "rev-parse", "HEAD") is None:
            raise ValueError("run it inside a Git repository with a commit")
        root = Path(top.strip())
        plan = Path(args.plan).resolve().relative_to(root.resolve()).as_posix()
        if not (root / plan).is_file():
            raise ValueError(f"--plan {args.plan} is not a file of this repository")
        target = _target(root, args.target)
        if not words:
            raise ValueError("name the command after --")
    except ValueError as error:
        print(f"real-service: {error}", file=sys.stderr)
        return 2
    return _run(root, plan, args.target, target, words)


def _run(root: Path, plan: str, name: str, target: str | None, words: list[str]) -> int:
    head = (_git(root, "rev-parse", "HEAD") or "").strip()
    named = {"HARD_ENG_TARGET": target} if target else {}
    try:
        done = subprocess.run(
            words,
            cwd=root,
            env=os.environ | named,
            capture_output=True,
            timeout=RUN_SECONDS,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        print(
            f"real-service: `{shlex.join(words)}` did not finish, so no record was written: {error}",
            file=sys.stderr,
        )
        return 1
    sys.stdout.buffer.write(done.stdout)
    sys.stdout.flush()
    sys.stderr.buffer.write(done.stderr)
    sys.stderr.flush()
    if done.returncode:
        print(
            f"real-service: the run exited {done.returncode}, so no record was written",
            file=sys.stderr,
        )
        return done.returncode
    entry = {
        "commit": head,
        "branch": (_git(root, "branch", "--show-current") or "").strip(),
        "plan": plan,
        "target": name,
        "command": words,
        "digest": hashlib.sha256(done.stdout + done.stderr).hexdigest(),
        "time": datetime.now(UTC).isoformat(timespec="seconds"),
    }
    if (path := _records(root)) is None:
        print("real-service: the Git folder was not found; no record was written")
        return 1
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a") as file:
        file.write(json.dumps(entry) + "\n")
    print(f"real-service: recorded the run of {plan} on {name} at {head[:12]}")
    return 0


def _passed_line(text: str) -> str | None:
    from plan_runs import REAL, RUN_LINE
    from plans import field

    try:
        match = RUN_LINE.fullmatch(field(text, REAL))
    except ValueError:
        return None
    return match[0] if match and match[1] == "Passed" else None


def _recorded(root: Path, plan: str) -> bool:
    """A record of the plan at the head or an ancestor, or made on this branch, whose commits a rebase rewrites."""
    path = _records(root)
    branch = (_git(root, "branch", "--show-current") or "").strip()
    try:
        lines = path.read_text().splitlines() if path else []
    except OSError:
        return False
    for line in lines:
        try:
            entry = json.loads(line)
        except ValueError:
            continue
        if not isinstance(entry, dict) or entry.get("plan") != plan:
            continue
        if branch and entry.get("branch") == branch:
            return True
        at = entry.get("commit")
        if (
            isinstance(at, str)
            and at
            and _git(root, "merge-base", "--is-ancestor", at, "HEAD") is not None
        ):
            return True
    return False


def record_problem(root: Path, plan: str, base: str | None) -> str | None:
    """Why the plan's `Real service: Passed` line is refused: it differs from the plan at `base`, and no record of the plan is at the head or an ancestor of it. CI keeps no record, so it skips this."""
    if os.environ.get("GITHUB_ACTIONS") or os.environ.get("CI"):
        return None
    line = _passed_line((root / plan).read_text(errors="replace"))
    if line is None or _recorded(root, plan):
        return None
    before = _git(root, "show", f"{base}:{plan}") if base else None
    if before is not None and _passed_line(before) == line:
        return None
    return (
        f"{plan}: no record of this run; run it with `{HOW.format(plan=plan)}`, "
        f"where the target is {TARGET}; it records a run that exits 0 (HE-REAL-SERVICE-RUN)"
    )


def record_problems(root: Path, names: list[str]) -> list[str]:
    """The refusal of each named plan whose `Real service: Passed` line is new since the branch point and has no record."""
    from plans import default_branch_point

    point = default_branch_point(root)
    return [
        problem
        for name in names
        if (problem := record_problem(root, name, point)) is not None
    ]
