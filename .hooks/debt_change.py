"""Which change may add the debt record: the change that installs or updates Hard Eng, or a merge that brings the record from a branch that holds it."""

import json
import subprocess
from collections import Counter
from pathlib import Path

from debt import (
    ADOPT,
    Record,
    base_record,
    git_file,
    parse,
    sole_update,
    update_change,
)
from gate_config import BASE_FIRST, DEBT_FILE, SOURCE_FILE

UPDATE_ALONE = f"HE-DEBT-SHRINK-ONLY: a first {DEBT_FILE}, or a waiting mark from another branch, is recorded only on the branch that holds the Hard Eng update alone; record it there with {ADOPT} and merge that branch first, then merge or rebase this work onto it again. If the update alone cannot pass its checks: {BASE_FIRST}"
NOT_PROVEN = f"HE-DEBT-SHRINK-ONLY: Hard Eng could not prove which files its update wrote ({{}}), so it cannot tell whether {DEBT_FILE} counts this change; run the same command again when GitHub answers"


def received_record(root: Path, base: str) -> tuple[str, Record] | None:
    """The commit the newest merge brings into the change from another branch, with its record: the merge in progress, else the newest merge on the change's own line whose other parent holds one and is not in the base. Only `adopt` reads it, on the branch itself; CI checks out a merge commit of its own."""
    from plans import _git_output

    merging = subprocess.run(
        ["git", "rev-parse", "-q", "--verify", "MERGE_HEAD"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    ).stdout.strip()
    line = _git_output(
        root, "rev-list", "--first-parent", "--merges", "--parents", f"{base}..HEAD"
    )
    others = [merging] if merging else []
    others += [merge.split()[2] for merge in line.splitlines()]
    for other in others:
        if (text := git_file(root, other, DEBT_FILE)) is not None and not ancestor(
            root, other, base
        ):
            return other, parse(json.loads(text))
    return None


def ancestor(root: Path, commit: str, base: str) -> bool:
    """A merge of the base's own history brings no record from another branch."""
    return not subprocess.run(
        ["git", "merge-base", "--is-ancestor", commit, base],
        cwd=root,
        capture_output=True,
        check=False,
    ).returncode


def kept_lines(
    ours: dict[str, Counter[str]],
    theirs: dict[str, Counter[str]],
    side: dict[str, Counter[str]],
    start: dict[str, Counter[str]] | None,
) -> dict[str, Counter[str]]:
    """Each line keeps the smaller of its two counts; with `start`, the record at the merge base, it also keeps what `side` added since then, up to `side`'s count."""
    lines = {}
    for key in ours.keys() | theirs.keys():
        found = ours.get(key, Counter()) & theirs.get(key, Counter())
        if start is not None:
            held = side.get(key, Counter())
            found = (found + (held - start.get(key, Counter()))) & held
        if found:
            lines[key] = found
    return lines


def combined(before: Record, received: Record, start: Record | None) -> Record | None:
    """A sync after main moved counts once against both records: each line keeps the smaller of its two counts and each shared schedule the larger PR count. When one side recorded a later update, its extra schedules come as it holds them, and its lines keep what it added since `start`, the record at the merge base. None when the shared schedules differ."""
    shared = min(len(before.schedules), len(received.schedules))
    if [total for total, _ in before.schedules[:shared]] != [
        total for total, _ in received.schedules[:shared]
    ]:
        return None
    side = max(before, received, key=lambda record: len(record.schedules))
    since = start if len(side.schedules) > shared else None
    schedules = [
        (total, max(ours, theirs))
        for (total, ours), (_, theirs) in zip(
            before.schedules[:shared], received.schedules[:shared], strict=True
        )
    ] + side.schedules[shared:]
    return Record(
        kept_lines(
            before.gates,
            received.gates,
            side.gates,
            None if since is None else since.gates,
        ),
        kept_lines(
            before.rules,
            received.rules,
            side.rules,
            None if since is None else since.rules,
        ),
        schedules,
    )


def merge_base_record(root: Path, base: str, commit: str) -> Record | None:
    from plans import _git_output

    try:
        point = _git_output(root, "merge-base", base, commit).strip()
    except subprocess.CalledProcessError:
        return None
    return base_record(root, point)


def recording_base(
    root: Path, base: str | None, update: bool
) -> tuple[Record | None, bool, bool]:
    """The record `adopt` counts against, whether it records a Hard Eng update, and whether that record came with a merge: the base's record, one a merge brought into a base with none, or both records together when the base holds one too. A change with a merged record counts against it once as an ordinary PR, and git's text merge of the file does not limit it."""
    if base is None:
        return None, False, False
    before = base_record(root, base)
    found = None if update else received_record(root, base)
    if found is None:
        return before, update_change(root, base), False
    commit, received = found
    if received.pending:
        raise ValueError(UPDATE_ALONE)
    if before is None and git_file(root, base, SOURCE_FILE):
        return received, False, True
    if before is not None:
        start = None
        if len(before.schedules) != len(received.schedules):
            start = merge_base_record(root, base, commit)
        both = combined(before, received, start)
        if both is not None and both.text() != before.text():
            return both, False, True
    return before, update_change(root, base), False


def beside_other_work(
    root: Path, base: str | None, before: Record | None, updating: bool, new: Record
) -> bool:
    """A first record that holds lines, written in a change that holds other work beside the update; a scan that finds nothing writes no record, so the check has nothing to refuse."""
    return bool(
        base is not None
        and before is None
        and updating
        and new.lines()
        and git_file(root, base, SOURCE_FILE)
        and not sole_update(root, base)
    )


def dependency_bump(root: Path, base: str) -> bool:
    """A change that moves only dependency versions or pins keeps each schedule and owes no tenth, as a sole Hard Eng update does."""
    from change_size import bump_only
    from plans import _git_output

    names = _git_output(root, "diff", "--name-only", "--no-renames", base, "--")
    return bump_only(root, base, set(names.splitlines()) - {DEBT_FILE})


def update_alone(root: Path, base: str, names: set[str]) -> bool:
    """Whether these committed names are exactly what the verified update wrote, asked one time while `references` is kept; an install, which no earlier release can prove, by the paths setup may write. A proof that cannot finish stops the run, so no record rests on a guess."""
    from local_edits import setup_may_write
    from project_files import keep
    from source_trees import tell_unproven
    from update import UNPROVEN, maybe_installed, update_since, update_wrote

    if (found := update_since(root, base)) is None:
        if git_file(root, base, SOURCE_FILE) is not None:
            return False
        return all(maybe_installed(name) or setup_may_write(name) for name in names)

    def wrote() -> bool:
        try:
            written = update_wrote(root, base, names, found, whole=True, known=True)
        except UNPROVEN as error:
            raise ValueError(NOT_PROVEN.format(str(error).rstrip("."))) from error
        except (ValueError, TypeError) as error:
            tell_unproven(error)
            return False
        return written == names

    key = ("update_alone", str(root), base, *found, *sorted(names))
    return keep("references", key, wrote)


def local_base_branch(root: Path) -> str:
    """The local branch that `default_branch_point` took the base from; empty when it is not a local branch."""
    from plans import _git_output, release_references

    for reference in release_references(root):
        try:
            _git_output(root, "merge-base", "HEAD", reference)
        except (subprocess.CalledProcessError, OSError):
            continue
        try:
            _git_output(root, "rev-parse", "--verify", "-q", f"refs/heads/{reference}")
        except (subprocess.CalledProcessError, OSError):
            return ""
        return reference
    return ""


def lone_install_step(root: Path, base: str) -> str:
    """The step that lets `adopt` pass when a local base branch that no remote holds is the install commit."""
    from plans import _git_output

    if (
        _git_output(root, "rev-parse", "HEAD").strip() != base
        or git_file(root, "HEAD~1", SOURCE_FILE) is not None
        or not (target := local_base_branch(root))
        or _git_output(root, "for-each-ref", f"refs/remotes/*/{target}").strip()
    ):
        return ""
    start = f"; the base branch `{target}` is not on a remote yet, so the install commit is the base"
    if _git_output(root, "rev-list", "--parents", "-n1", "HEAD").split()[1:]:
        undo = "git reset --soft HEAD~1"
    elif _git_output(root, "branch", "--show-current").strip() == target:
        undo = "git update-ref -d HEAD"
    else:
        moved = _git_output(root, "branch", "--show-current").strip()
        after = (
            f"; after the commit move your branch with `git branch -f {moved} {target}`"
            if moved
            else ""
        )
        return f"{start} and holds only the install commit: switch to `{target}`, then run `adopt` again for the next step{after}"
    return f"{start}: run `{undo}`, then `adopt`, then commit the install and the debt file together"


def refuse_new_debt(root: Path, base: str | None) -> str | None:
    """HE-DEBT-SHRINK-ONLY: only a change that installs or updates Hard Eng can add the debt file."""
    from plans import default_branch_point

    given = base is not None
    base = base or default_branch_point(root)
    if (
        base is not None
        and git_file(root, base, DEBT_FILE) is None
        and git_file(root, base, SOURCE_FILE) is not None
        and not update_change(root, base)
    ):
        raise ValueError(
            f"HE-DEBT-SHRINK-ONLY: only the change that installs or updates Hard Eng can add {DEBT_FILE}; repair the findings that `check` prints instead"
            + ("" if given else lone_install_step(root, base))
        )
    return base
