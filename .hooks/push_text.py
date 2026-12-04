"""The quick judgements of a push whose full check is left to CI: plan stage, plan records and changed-line text rules."""

import json
import os
import subprocess
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from collections.abc import Callable

    from shipping import ShippingPolicy


def package_in_submodule(root: Path, revision: str) -> bool:
    """A package of the pushed gates file that sits in a submodule needs its files in the copy."""
    from shipping import ShippingError, git

    try:
        config = json.loads(git(root, "show", f"{revision}:hard-eng.gates.json"))
        if not isinstance(config, dict):
            return True
        paths = [package["path"] for package in config.get("packages", [])]
        needs_check = any(
            ".." in Path(path).parts or os.path.normpath(path) != "." for path in paths
        )
    except (ShippingError, ValueError, TypeError, KeyError, AttributeError):
        return True
    if not needs_check:
        return False
    modules_blob = f"{revision}:.gitmodules"
    has_modules = subprocess.run(
        ["git", "cat-file", "-e", modules_blob],
        cwd=root,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        check=False,
    )
    if has_modules.returncode != 0:
        return False
    listed = subprocess.run(
        [
            "git",
            "config",
            "--blob",
            modules_blob,
            "-z",
            "--get-regexp",
            r"^submodule\..*\.path$",
        ],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    if listed.returncode == 1 and not listed.stderr.strip():
        return False
    if listed.returncode != 0:
        return True
    modules: list[Path] = []
    for entry in filter(None, listed.stdout.split("\0")):
        _, sep, value = entry.partition("\n")
        if not sep or not value:
            return True
        modules.append(Path(os.path.normpath(value)))
    return any(
        ".." in Path(path).parts or Path(os.path.normpath(path)).is_relative_to(module)
        for path in paths
        for module in modules
    )


def runs_every_gate(root: Path, revision: str, base: str) -> bool:
    """Whether the pass that ran with an earlier base ran every gate that a full check against this base selects; any doubt is False."""
    import contextlib
    import io

    from gate_config import load_groups
    from process_group import PASSED_FILE, state_path
    from project_files import clean_tree

    try:
        ran = {
            tuple(gate)
            for gate in json.loads(state_path(root, PASSED_FILE).read_text())["gates"]
        }
        if clean_tree(root) != (revision, True):
            return False
        with contextlib.redirect_stdout(io.StringIO()):
            groups = load_groups(root, base)
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
        return False
    return {
        (group["path"], gate["name"]) for group in groups for gate in group["checks"]
    } <= ran


def spared(root: Path, revision: str, base: str | None) -> tuple[bool, bool]:
    """Say so when a full check passed on this exact commit with this base, or with an earlier one that ran every gate this base selects; give whether it did and whether its base was earlier."""
    from process_group import passed_minutes, passed_note

    found = None if base is None else passed_minutes(root, revision, base)
    if (
        found is not None
        and found[1]
        and not runs_every_gate(root, revision, str(base))
    ):
        found = None
    if found is not None:
        print(passed_note(*found), flush=True)
    return found is not None, bool(found and found[1])


def runner_text(checkout: Path) -> str:
    """The script text of a pushed revision; an older revision has no runner module."""
    hooks = checkout / ".hooks"
    modules = (hooks / name for name in ("gate_runner.py", "ci_jobs.py"))
    return (hooks / "hard-eng.py").read_text() + "".join(
        module.read_text() for module in modules if module.is_file()
    )


def push_check(runner: str, base: str | None, quick: bool) -> list[str]:
    """The check for a push; a pass that stands in for the full check leaves a quick one."""
    if quick:
        return ["check", "--base", str(base), "--quick"]
    # A pushed revision older than these options runs its full check.
    narrow = [
        option
        for option in ("--without-dependents", "--related-tests")
        if option in runner
    ]
    return ["check", *(["--base", base, *narrow] if base else [])]


def warn_push_budget(elapsed: float, policy: "ShippingPolicy") -> None:
    if elapsed > policy["pre_push_seconds"]:
        print(
            f"Hard Eng warning: pre-push checks passed in {elapsed:.0f}s, over the "
            f"{policy['pre_push_seconds']:.0f}s pre_push_seconds budget; the push "
            "continues. The elapsed time of each gate above shows what to speed up.",
            flush=True,
        )


def attempt[Result](
    problems: list[str], check: "Callable[[], Result]"
) -> Result | None:
    """What the check returns; a refusal joins the list, so one push names every failed record."""
    try:
        return check()
    except ValueError as error:
        problems.append(str(error))
        return None


def push_text_checks(root: Path, base: str | None) -> int:
    from ci_setup import push_base, require_ci_base

    require_ci_base(base, root)
    base = push_base(root, base)
    import change_size
    import plans
    from comments import validate_rules

    problems: list[str] = []
    stage = attempt(problems, lambda: change_size.judged_stage(root, base, "Complete"))
    attempt(problems, lambda: plans.validate_records(root, base))
    changed_names = attempt(problems, lambda: validate_rules(root, base))
    if (
        stage is not None
        and not os.environ.get("GITHUB_ACTIONS")
        and not os.environ.get("CI")
    ):
        from local_ui_proof import validate_local_ui_proof

        attempt(problems, lambda: validate_local_ui_proof(root, base, changed_names))
    if problems:
        print("\n".join(f"Hard Eng: {problem}" for problem in problems))
        return 1
    print("Hard Eng: the plan checks and the changed-line text rules passed.")
    return 0


PUSH_REF = "HARD_ENG_PUSH_REF"
PUSH_TARGET = "HARD_ENG_PUSH_TARGET"


def commit_secrets_check(root: Path, base: str | None) -> int:
    """The push judgements and the commit secret scan; the commit warning runs beside them and prints last."""
    from threading import Thread

    import change_size
    from gate_times import gate_budget
    from gitleaks_scan import commit_secret_scan
    from project_files import keeping

    note = [""]

    def write_note() -> None:
        note[0] = change_size.commit_note(root, os.environ.get(PUSH_TARGET) or base)

    worker = Thread(target=write_note)
    worker.start()
    with keeping("references", "listings"):
        judged = push_text_checks(root, base)
        scanned = commit_secret_scan(root, base, gate_budget(root))
    worker.join()
    if note[0]:
        print(note[0])
    return scanned or judged
