"""The quick judgements of a push whose full check is left to CI: plan stage, plan records and changed-line text rules."""

import json
import os
import subprocess
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from collections.abc import Callable, Sequence

    from shipping import ShippingPolicy

EXCLUDED_PUSH_BRANCHES = frozenset(
    {
        "refs/heads/main",
        "refs/heads/master",
        "refs/heads/develop",
        "refs/heads/hard-eng/update",
    }
)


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
    except (
        OSError,
        ValueError,
        KeyError,
        TypeError,
        ImportError,
        subprocess.SubprocessError,
    ):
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


def _is_shallow(root: Path) -> bool:
    from challenge import git_text

    try:
        return git_text(root, "rev-parse", "--is-shallow-repository") == "true"
    except (subprocess.CalledProcessError, OSError):
        return False


def _has_complete_plan_at(root: Path, revision: str) -> bool:
    from plan_texts import _blob_text
    from plans import _git_output, is_plan_path, plan_status

    try:
        top = _git_output(root, "ls-tree", "--name-only", "-z", revision).split("\0")
    except (subprocess.CalledProcessError, OSError):
        return True
    candidates = [name for name in top if name and is_plan_path(Path(name))]
    if "features" in top:
        try:
            nested = _git_output(
                root, "ls-tree", "-r", "--name-only", "-z", revision, "--", "features"
            ).split("\0")
        except (subprocess.CalledProcessError, OSError):
            return True
        candidates.extend(name for name in nested if name and is_plan_path(Path(name)))
    return any(
        (text := _blob_text(root, revision, name)) is not None
        and plan_status(text) == "Complete"
        for name in candidates
    )


def _check_shallow_boundary(root: Path, revision: str, base_branch: str) -> None:
    if _is_shallow(root) and _has_complete_plan_at(root, revision):
        raise ValueError(
            "Cannot verify branch history for challenge on a shallow clone; "
            "run `git fetch --unshallow` and "
            f"`git fetch origin {base_branch}:refs/remotes/origin/{base_branch}` first."
        )


def branch_point(
    root: Path,
    revision: str,
    base_branch: str,
    resolve_base_tip: "Callable[[], str | None] | None" = None,
) -> str | None:
    """Local merge base of `revision` with `origin/<base_branch>`, `<base_branch>`, or lazily resolved release base tip."""
    from challenge import git_text

    for reference in (f"origin/{base_branch}", base_branch):
        try:
            point = git_text(root, "merge-base", revision, reference)
        except (subprocess.CalledProcessError, OSError):
            continue
        return None if point == revision else point
    if resolve_base_tip is not None:
        try:
            tip = resolve_base_tip()
        except (subprocess.CalledProcessError, OSError, ValueError):
            tip = None
        if tip is not None:
            try:
                point = git_text(root, "merge-base", revision, tip)
            except (subprocess.CalledProcessError, OSError):
                pass
            else:
                return None if point == revision else point
    _check_shallow_boundary(root, revision, base_branch)
    return None


def _has_clean_challenge(root: Path, revision: str, point: str) -> bool:
    from challenge import store

    path = store(root, revision).with_suffix(".json")
    if not path.is_file():
        return False
    try:
        record = json.loads(path.read_text())
    except (OSError, ValueError):
        return False
    return (
        isinstance(record, dict)
        and record.get("outcome") == "clean"
        and record.get("covers") == point
        and isinstance(record.get("reviewer"), str)
    )


def _edited_complete_plan(
    root: Path,
    point: str,
    revision: str,
    kind: str,
    name: str,
    deleted_blobs: "Sequence[str]",
) -> bool:
    from plan_texts import _blob_text, _is_unedited_plan
    from plans import plan_status

    after = _blob_text(root, revision, name)
    if after is None or plan_status(after) != "Complete":
        return False
    return not _is_unedited_plan(root, point, kind, name, after, deleted_blobs)


def enforce_push_challenge(
    root: Path,
    revision: str,
    target: str,
    policy: "ShippingPolicy",
    base: str | None,
    resolve_base_tip: "Callable[[], str | None] | None" = None,
) -> None:
    """Refuse pushing a big change with an edited Complete plan unless `challenge` passed for `revision`."""
    if (
        set(revision) == {"0"}
        or base is None
        or not target.startswith("refs/heads/")
        or target in EXCLUDED_PUSH_BRANCHES
        or target == f"refs/heads/{policy['base']}"
    ):
        return
    from challenge import checked_review
    from change_size import _committed_change, size_verdict
    from plan_texts import _deleted_plan_blobs, _plan_diff_entries

    point = branch_point(root, revision, policy["base"], resolve_base_tip)
    if point is None or _has_clean_challenge(root, revision, point):
        return
    status, counts = _committed_change(root, point, revision)
    changed_plans, deleted_plans = _plan_diff_entries(status)
    deleted_blobs = _deleted_plan_blobs(root, point, changed_plans, deleted_plans)
    if not changed_plans or not any(
        _edited_complete_plan(root, point, revision, kind, name, deleted_blobs)
        for kind, name in changed_plans
    ):
        return
    verdict = size_verdict(root, revision=revision, point=point, diff=(status, counts))
    if verdict[0]:
        return
    checked_review(root, revision, point=point, verdict=verdict)


def runner_text(checkout: Path) -> str:
    """The text that names a pushed revision's check options: ci_jobs holds them now; an older revision has them in its runner, or has no runner module."""
    text = ""
    for name in ("ci_jobs.py", "hard-eng.py", "gate_runner.py"):
        path = checkout / ".hooks" / name
        if name == "hard-eng.py" or path.is_file():
            text += path.read_text()
        if all(option in text for option in NARROW_OPTIONS):
            break
    return text


def push_check(runner: str, base: str | None, quick: bool) -> list[str]:
    """The check for a push; a pass that stands in for the full check leaves a quick one."""
    if quick:
        return ["check", "--base", str(base), "--quick"]
    # A pushed revision older than these options runs its full check.
    narrow = [option for option in NARROW_OPTIONS if option in runner]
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


def waiting(root: Path) -> bool:
    """One fixed-size read of the debt file's head; the record is never parsed here."""
    from gate_config import DEBT_FILE, WAITING_HEAD

    try:
        with (root / DEBT_FILE).open("rb") as handle:
            return handle.read(len(WAITING_HEAD)) == WAITING_HEAD.encode()
    except OSError:
        return False


def push_text_checks(root: Path, base: str | None) -> int:
    from ci_setup import push_base, require_ci_base

    require_ci_base(base, root)
    base = push_base(root, base)
    import change_size
    import plans
    from comments import validate_rules

    problems: list[str] = []
    if waiting(root):
        from debt import shrink_problems

        problems += attempt(problems, lambda: shrink_problems(root, base, False)) or []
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
        print("Hard Eng: a pre-push check failed, not the commit secret scan:")
        print("\n".join(f"Hard Eng: {problem}" for problem in problems))
        return 1
    print("Hard Eng: the plan checks and the changed-line text rules passed.")
    return 0


PUSH_REF = "HARD_ENG_PUSH_REF"
NARROW_OPTIONS = ("--without-dependents", "--related-tests")
PUSH_TARGET = "HARD_ENG_PUSH_TARGET"


def commit_secrets_check(root: Path, base: str | None) -> int:
    """The push judgements and the commit secret scan; the commit count over the shipping base runs beside them and prints last, and a branch over the HE-PR-COMMITS cap is refused."""
    from threading import Thread

    import change_size
    from gate_times import gate_budget
    from gitleaks_scan import commit_secret_scan
    from project_files import keeping

    target = os.environ.get(PUSH_TARGET)
    counted: list[int | None] = [None]

    def count_commits() -> None:
        counted[0] = change_size.branch_commits(root, target or base)

    worker = Thread(target=count_commits)
    worker.start()
    with keeping("references", "listings", "records"):
        judged = push_text_checks(root, base)
        scanned = commit_secret_scan(root, base, gate_budget(root))
    worker.join()
    count = counted[0]
    refusal = None if count is None else change_size.commits_problem(count)
    if refusal:
        print(f"Hard Eng: {refusal}")
        return 1
    if note := change_size.count_note(count):
        print(note)
    return scanned or judged


def _strip_main_copies(
    root: Path,
    checkout: Path,
    pre: list[str],
    untracked: set[str],
    main_roots: set[Path],
    in_root: "Callable[[Path, Path], bool]",
) -> None:
    resolved = root.resolve()
    for name in pre:
        if name not in untracked or not in_root(root / name, resolved):
            continue
        raw = (checkout / name).read_bytes()
        if raw != (root / name).read_bytes() and any(
            (m / name).is_file()
            and in_root(m / name, m)
            and (m / name).read_bytes() == raw
            for m in main_roots
        ):
            (checkout / name).unlink()


def main_roots(
    root: Path,
    cache: list[set[Path]],
    list_worktrees: "Callable[[Path], list[dict[str, str]]]",
) -> set[Path]:
    if not cache:
        roots: set[Path] = set()
        try:
            listed = list_worktrees(root)
            if (
                listed
                and "bare" not in listed[0]
                and (top := listed[0].get("worktree"))
            ):
                roots = {Path(top), Path(top).resolve()}
        except (OSError, ValueError):
            pass
        cache.append(roots)
    return cache[0]


def copyable_local_source(
    source: Path,
    name: str,
    in_root: "Callable[[Path, Path], bool]",
    load_main: "Callable[[], set[Path]]",
) -> bool:
    """True when `source` is a legacy same-path `.dart` link pointing inside the main checkout."""
    roots = load_main()
    return source.readlink() in {r / name for r in roots} and any(
        in_root(source, r) for r in roots
    )


def strip_snapshot_links(
    root: Path,
    checkout: Path,
    wanted: list[tuple[str, bool]],
    linked: bool,
    helpers: "tuple[Callable[..., str], Callable[[Path, Path], bool], Callable[[Path, str], bool], Callable[[], set[Path]]]",
) -> None:
    """Remove untracked legacy `.dart` symlinks and main-checkout pre-copies from a push snapshot."""
    run_git, in_root, is_generated, load_main = helpers
    copied = {n for n, c in wanted if c}
    links = {n for n in copied if n.endswith(".dart") and (checkout / n).is_symlink()}
    if linked:
        snap = run_git(
            checkout,
            "ls-files",
            "-z",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--",
            "*.dart",
        )
        links |= {n for n in snap.split("\0") if n and (checkout / n).is_symlink()}
    pre = [
        n
        for n in copied
        if linked and (checkout / n).is_file() and not (checkout / n).is_symlink()
    ]
    if not links and not pre:
        return
    main_roots = load_main()
    roots = {root, root.resolve()} | main_roots
    legacy = [n for n in links if (checkout / n).readlink() in {r / n for r in roots}]
    if not (candidates := [*legacy, *pre]):
        return
    untracked = set(
        run_git(checkout, "ls-files", "-z", "--others", "--", *candidates).split("\0")
    ) - {""}
    for name in legacy:
        if name not in untracked:
            continue
        target = (checkout / name).readlink()
        (checkout / name).unlink()
        if (
            name not in copied
            and target.is_file()
            and any(in_root(target, r) for r in main_roots)
            and not is_generated(checkout, name)
        ):
            import shutil

            shutil.copy2(target, checkout / name)
    if pre:
        _strip_main_copies(root, checkout, pre, untracked, main_roots, in_root)
