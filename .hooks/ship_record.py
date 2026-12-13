"""The passed ship record that the merge hook reads, and the merge method that the record names."""

import json
import os
import subprocess
import time
from pathlib import Path
from typing import TYPE_CHECKING, Protocol

if TYPE_CHECKING:
    from collections.abc import Callable

METHODS = (("squashMergeAllowed", "squash"), ("mergeCommitAllowed", "merge"))
SETTING_NAMES = ("rebaseMergeAllowed", *(name for name, _ in METHODS))


class Pull(Protocol):
    @property
    def head_sha(self) -> str: ...
    @property
    def head_ref(self) -> str: ...
    @property
    def base_ref(self) -> str: ...
    @property
    def rebaseable(self) -> bool | None: ...
    @property
    def default_branch(self) -> str | None: ...


def is_release(pull: Pull, base: str) -> bool:
    """A release pull request merges the base branch itself into another branch."""
    return pull.head_ref == base and pull.base_ref != base


def _is_ancestor(root: Path, ancestor: str, commit: str) -> bool:
    return (
        subprocess.run(
            ["git", "merge-base", "--is-ancestor", ancestor, commit],
            cwd=root,
            capture_output=True,
            check=False,
        ).returncode
        == 0
    )


def _remote_tip(root: Path, branch: str) -> str | None:
    ref = "refs/remotes/origin/" + branch + "^{commit}"
    done = subprocess.run(
        ["git", "rev-parse", "--verify", "-q", ref],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    return done.stdout.strip() if done.returncode == 0 else None


def _carries_own_work(root: Path, head: str, tip: str, base_tip: str) -> bool:
    """Whether a non-merge commit between the base and the head is not on the default branch."""
    span = base_tip + ".." + head
    done = subprocess.run(
        ["git", "rev-list", "--no-merges", span, "--not", tip],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    return done.returncode != 0 or bool(done.stdout.strip())


def base_before_merge(root: Path, head_sha: str, merge_sha: str | None) -> str | None:
    """The base tip that a merged pull request joined: the first parent of its merge commit, when the head is the second parent."""
    if not merge_sha:
        return None
    done = subprocess.run(
        ["git", "rev-list", "--parents", "-n", "1", merge_sha],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    parents = done.stdout.split()[1:]
    return parents[0] if len(parents) == 2 and parents[1] == head_sha else None


def is_join(root: Path, pull: Pull, default: str, before: str | None = None) -> bool:
    """The head holds the default branch's tip, which the base lacks, and adds no work of its own; `before` is the base tip before a merge; local refs, so fetch first."""
    tip = _remote_tip(root, default)
    base_tip = before or _remote_tip(root, pull.base_ref)
    return (
        tip is not None
        and base_tip is not None
        and _adds_only(root, pull.head_sha, tip, base_tip)
    )


def _adds_only(root: Path, head: str, tip: str, base_tip: str) -> bool:
    return (
        _is_ancestor(root, tip, head)
        and not _is_ancestor(root, tip, base_tip)
        and not _carries_own_work(root, head, tip, base_tip)
    )


def _ci_target_branch() -> str:
    if os.environ.get("GITHUB_ACTIONS") == "true":
        event = os.environ.get("GITHUB_EVENT_NAME", "")
        if event == "pull_request":
            return os.environ.get("GITHUB_BASE_REF", "")
        if event == "push":
            return os.environ.get("GITHUB_REF_NAME") or os.environ.get(
                "GITHUB_REF", ""
            ).removeprefix("refs/heads/")
    if os.environ.get("CI_MERGE_REQUEST_IID"):
        return os.environ.get("CI_MERGE_REQUEST_TARGET_BRANCH_NAME", "")
    if os.environ.get("GITLAB_CI") == "true":
        return os.environ.get("CI_COMMIT_BRANCH", "")
    return ""


def _joins_other_base(root: Path, head: str, base: str, default: str, tip: str) -> bool:
    """Whether `(base, head)` targets a shipping base other than `default`, never `default` itself."""
    from debt_change import committed_base
    from project_files import keep

    ci_target = _ci_target_branch()
    if ci_target == default:
        return False
    named = keep(
        "references",
        ("base branch", str(root), base),
        lambda: committed_base(root, base),
    )
    if named == default:
        return False
    if head == "HEAD":
        branch = subprocess.run(
            ["git", "branch", "--show-current"],
            cwd=root,
            capture_output=True,
            text=True,
            check=False,
        ).stdout.strip()
        if branch == default:
            return False
    if named and _is_ancestor(root, base, tip):
        target_tip = _remote_tip(root, named)
        if target_tip is not None and not _is_ancestor(root, base, target_tip):
            return False
    return True


def join_tip(root: Path, head: str, base: str, merging: str = "") -> str | None:
    """The remote default-branch tip when `head` (or an in-progress merge of `merging`) joins it into `base` with no own non-merge commits; else None."""
    from forge import release_branch

    default = release_branch(root)
    tip = _remote_tip(root, default) if default else None
    if tip is None or _is_ancestor(root, tip, base):
        return None
    matched = (
        _is_ancestor(root, tip, head) and not _carries_own_work(root, head, tip, base)
    ) or (
        bool(merging)
        and _is_ancestor(root, tip, merging)
        and not _carries_own_work(root, head, tip, base)
        and not _carries_own_work(root, merging, tip, base)
    )
    if not matched or not _joins_other_base(root, head, base, default, tip):
        return None
    return tip


def joins_cleanly(root: Path, head: str, point: str | None) -> bool:
    """`head` joins the default branch into the base at `point` with no hand-made change: it adds only default-branch commits, and each merge it adds holds git's own merge of its parents."""
    if point is None or (tip := join_tip(root, head, point)) is None:
        return False
    span = point + ".." + head
    merges = subprocess.run(
        ["git", "rev-list", "--merges", "--parents", span, "--not", tip],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    return merges.returncode == 0 and all(
        _unedited(root, *line.split()) for line in merges.stdout.splitlines()
    )


def join_refusal(root: Path, head: str, point: str | None) -> "Callable[[str], None]":
    """A refusal that raises its message unless `head` joins the default branch cleanly, so the join test runs only where a review would be asked for."""

    def refuse(message: str) -> None:
        if not joins_cleanly(root, head, point):
            raise ValueError(message)

    return refuse


def _unedited(root: Path, merge: str, *parents: str) -> bool:
    joined = subprocess.run(
        ["git", "merge-tree", "--write-tree", *parents],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    ref = merge + "^{tree}"
    tree = subprocess.run(
        ["git", "rev-parse", ref],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    ).stdout.strip()
    return (
        len(parents) == 2
        and joined.returncode == 0
        and joined.stdout.split()[:1] == [tree]
    )


def route(root: Path, pull: Pull, base: str, before: str | None = None) -> str | None:
    """release, hotfix or join when the pull request moves work between the base and the default branch; else None. After a merge, `before` is the base tip that it joined."""
    default = pull.default_branch
    if is_release(pull, base) and default in (None, pull.base_ref):
        return "release"
    if default is None or default == base:
        return None
    if pull.base_ref == default and pull.head_ref.startswith("hotfix/"):
        return "hotfix"
    if pull.base_ref == base and is_join(root, pull, default, before):
        return "join"
    return None


def base_matches(root: Path, pull: Pull, base: str) -> bool:
    return pull.base_ref == base or route(root, pull, base) is not None


def merge_method(root: Path, repository: str, pull: Pull, base: str) -> str:
    """rebase; a merge commit for a release or hotfix; join for a join, which needs its protection step; or the method a rebase-forbidding repository allows."""
    from shipping import ShippingError, merge_settings

    found = route(root, pull, base)
    if found is not None:
        return "join" if found == "join" else "merge"
    if pull.rebaseable is not False:
        return "rebase"
    try:
        allowed = merge_settings(root, repository, SETTING_NAMES)
    except ShippingError:
        return "rebase"
    if allowed.get("rebaseMergeAllowed") is False:
        for key, method in METHODS:
            if allowed.get(key) is True:
                return method
    return "rebase"


def record_ship(
    root: Path,
    number: int,
    head: str,
    method: str,
    delivery_target: str | None = None,
) -> None:
    """Write the record `ship ready` leaves for the merge hook: head, time, result and method."""
    path = subprocess.run(
        ["git", "rev-parse", "--git-path", "hard-eng/ship"],
        cwd=root,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()
    folder = root / path
    folder.mkdir(parents=True, exist_ok=True)
    payload: dict[str, object] = {
        "head": head,
        "time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "result": "passed",
        "method": method,
    }
    if delivery_target is not None:
        payload["delivery_target"] = delivery_target
    (folder / f"{number}.json").write_text(json.dumps(payload))


def has_merge_head(root: Path) -> bool:
    """Whether `root` has an in-progress git merge (`MERGE_HEAD`), checked without starting a subprocess."""
    dot = root / ".git"
    if dot.is_dir():
        return (dot / "MERGE_HEAD").is_file()
    if dot.is_file():
        line = dot.read_text().strip()
        if line.startswith("gitdir:"):
            path = Path(line.split(":", 1)[1].strip())
            return (
                (path if path.is_absolute() else root / path) / "MERGE_HEAD"
            ).is_file()
    return False


SHIPPED_REV_FILTER = ("--ignore-missing", "--not", "refs/remotes/origin/HEAD")


def branch_history(root: Path, point: str) -> list[str] | None:
    """`rev-list --parents` lines of `point..HEAD` excluding `origin/HEAD`, cached while `references` is kept."""
    from plans import _git_output
    from project_files import keep

    def read() -> list[str] | None:
        try:
            return _git_output(
                root, "rev-list", "--parents", f"{point}..HEAD", *SHIPPED_REV_FILTER
            ).splitlines()
        except (subprocess.CalledProcessError, OSError):
            return None

    return keep("references", ("branch_history", str(root), point), read)


def forget_ship(root: Path, number: int) -> None:
    """Remove the record of an earlier `ship ready` before the review check can refuse this head."""
    path = subprocess.run(
        ["git", "rev-parse", "--git-path", "hard-eng/ship"],
        cwd=root,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()
    (root / path / f"{number}.json").unlink(missing_ok=True)


def require_stage_options(
    stage: str, worktree: str | None, merge_method: str | None
) -> None:
    if stage not in {"ready", "merge", "delivered", "cleanup"}:
        raise ValueError("Unknown shipping stage")
    if stage == "merge" and merge_method != "rebase":
        raise ValueError(
            "Hard Eng merges by rebase only; squash and merge commits are refused"
        )
    if stage == "cleanup" and not worktree:
        raise ValueError(
            "Cleanup needs --worktree <path of the task's worktree>; "
            "run it from the repository's main checkout."
        )


def common_directory(root: Path) -> Path:
    from shipping import git

    return Path(
        git(root, "rev-parse", "--path-format=absolute", "--git-common-dir").strip()
    ).resolve()


def _parse_hooks_val(root: Path, val: str) -> str | None:
    if "\\" in val or ('"' in val and ("#" in val or ";" in val)):
        return None
    val = val.split("#", 1)[0].split(";", 1)[0].strip()
    val = val[1:-1] if len(val) >= 2 and val[0] == val[-1] == '"' else val
    if not val:
        return None
    exp = os.path.expanduser(val)
    if val.startswith("~") and exp.startswith("~"):
        return None
    p = Path(exp)
    return str(p if p.is_absolute() else root / p)


def _worktree_hooks(root: Path, cfg: Path) -> tuple[bool, str | None]:
    text = cfg.read_text(errors="replace")
    low = text.lower()
    if "include" in low:
        return False, None
    if "hookspath" not in low:
        return True, None
    in_core, found = False, None
    for line in (r.strip() for r in text.splitlines()):
        if not line or line[0] in "#;":
            continue
        if line[0] == "[":
            head = line.split("#", 1)[0].split(";", 1)[0].strip()
            if not head.endswith("]"):
                return False, None
            in_core = head[1:-1].strip().lower() == "core"
        elif in_core:
            key, sep, val = line.partition("=")
            if key.strip().lower() == "hookspath":
                if not sep or (parsed := _parse_hooks_val(root, val)) is None:
                    return False, None
                found = parsed
    return True, found


def root_hooks_dir(root: Path, checkout: Path, ch_hooks: str) -> str | None:
    try:
        dot = root / ".git"
        if dot.is_dir():
            gd = dot
        else:
            line = dot.read_text().strip()
            if not line.startswith("gitdir: "):
                return None
            raw = Path(line.removeprefix("gitdir: "))
            gd = raw if raw.is_absolute() else (root / raw).resolve()
        if (cfg := gd / "config.worktree").is_file():
            ok, override = _worktree_hooks(root, cfg)
            if not ok or override is not None:
                return override
    except OSError:
        return None
    hp, cr = Path(ch_hooks).resolve(), checkout.resolve()
    return str(root / hp.relative_to(cr)) if hp.is_relative_to(cr) else ch_hooks
