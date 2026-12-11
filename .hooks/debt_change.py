"""Which change may add the debt record: the change that installs or updates Hard Eng, or a merge that brings the record from a branch that holds it."""

import json
import os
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

UPDATE_ALONE = f"HE-DEBT-SHRINK-ONLY: the first {DEBT_FILE} comes from a branch that holds the Hard Eng update alone, and this branch holds other work too; run {ADOPT} on a branch with only the update, merge it, then rebase this work onto it. If the update alone cannot pass its checks: {BASE_FIRST}"
WAITS = f"{DEBT_FILE} waits for a PR into {{0}} to record the old findings, so this branch keeps it as it is and owes nothing; once that PR merges, merge {{0}} into this branch, run {ADOPT} and commit."
KEPT = f"HE-DEBT-SHRINK-ONLY: {DEBT_FILE} waits for a PR into {{}} to record the old findings; a PR into another branch keeps the file as the base or the merged branch holds it"
NOT_PROVEN = f"HE-DEBT-SHRINK-ONLY: Hard Eng could not prove which files its update wrote ({{}}), so it cannot tell whether {DEBT_FILE} counts this change; run the same command again when GitHub answers"


def pr_head(root: Path) -> str:
    """The PR head: the second parent of the merge commit that a GitHub pull_request run or a GitLab merged-results pipeline checks out, else HEAD; a sync merge at a branch tip has the base as its first parent too."""
    from plans import _git_output

    merged = os.environ.get("CI_MERGE_REQUEST_EVENT_TYPE") == "merged_result" or (
        os.environ.get("GITHUB_ACTIONS") == "true"
        and os.environ.get("GITHUB_EVENT_NAME") == "pull_request"
    )
    if not merged:
        return "HEAD"
    parents = _git_output(root, "rev-list", "--parents", "-n1", "HEAD").split()[1:]
    return parents[1] if len(parents) == 2 else "HEAD"


def received_record(root: Path, base: str) -> tuple[str, Record] | None:
    """The commit the newest merge brings into the change from another branch, with its record, found one time while `references` is kept: the merge in progress, else the newest merge on the PR head's own first-parent line whose other parent holds one. A merge of the base's own history, or of a branch that left the change's own line, brings none. `adopt` and the check both read it here."""
    from project_files import keep

    return keep(
        "references", ("received_record", str(root), base), lambda: newest(root, base)
    )


def newest(root: Path, base: str) -> tuple[str, Record] | None:
    from plans import _git_output

    head = pr_head(root)
    merging = ""
    if head == "HEAD":
        merging = subprocess.run(
            ["git", "rev-parse", "-q", "--verify", "MERGE_HEAD"],
            cwd=root,
            capture_output=True,
            text=True,
            check=False,
        ).stdout.strip()
    span = f"{base}..{head}"
    line = set(_git_output(root, "rev-list", "--first-parent", span).split())
    merges = [("HEAD", merging)] if merging else []
    found = _git_output(
        root, "rev-list", "--first-parent", "--merges", "--parents", span
    )
    merges += [(merge.split()[1], merge.split()[2]) for merge in found.splitlines()]
    for first, other in merges:
        text = git_file(root, other, DEBT_FILE)
        if text is None or ancestor(root, other, base):
            continue
        meet = _git_output(root, "merge-base", first, other).strip()
        if meet not in line:
            return other, parse(json.loads(text))
    return None


def ancestor(root: Path, commit: str, base: str) -> bool:
    return not subprocess.run(
        ["git", "merge-base", "--is-ancestor", commit, base],
        cwd=root,
        capture_output=True,
        check=False,
    ).returncode


def committed_base(root: Path, revision: str) -> str:
    """The shipping base that the gates file committed at `revision` names; empty when it holds no usable policy."""
    from shipping import ShippingError, pushed_policy, reading_newer_policy_keys

    try:
        with reading_newer_policy_keys():
            return pushed_policy(root, revision)["base"]
    except ShippingError:
        return ""


def default_branch_base(root: Path) -> str:
    """The shipping base that the default branch's committed gates file names, else that branch's name, read from this clone's `origin/<default branch>` with no network call, never from the working tree; empty when the clone has no `origin/HEAD` or it names a branch that a prune removed."""
    from plans import origin_default

    if not (default := origin_default(root)):
        return ""
    if base := committed_base(root, f"origin/{default}"):
        return base
    tracking = f"refs/remotes/origin/{default}"
    verify = ["git", "rev-parse", "--verify", "-q", tracking]
    kept = subprocess.run(verify, cwd=root, capture_output=True, check=False)
    return default if kept.returncode == 0 else ""


def recorded_default(root: Path, default: str) -> str:
    """The base that the remote's `default` branch names, in a clone with no `origin/HEAD` or a dangling one: fetch that branch and record it, as `git clone` does, so the debt mark reads the same policy."""
    from update_runner import fetch_base

    fetch_base(root, default)
    subprocess.run(
        ["git", "remote", "set-head", "origin", default],
        cwd=root,
        capture_output=True,
        check=True,
    )
    return default_branch_base(root) or default


def marked_branch(root: Path) -> str:
    """The branch whose PR records an update's waiting mark: the shipping base the updater opens its PR into, else the remote's default branch as this clone last saw it; the plan step makes no network call."""
    return default_branch_base(root) or "main"


class Waiting(ValueError):
    """A mark for another branch: `adopt` names the step and writes nothing."""


def foreign(root: Path, base: str, record: Record | None) -> bool:
    """A waiting mark that names another branch than the base commit's shipping base: a merge brought it, and only a PR into that branch records it."""
    if record is None or not record.pending:
        return False
    from project_files import keep

    named = keep(
        "references",
        ("base branch", str(root), base),
        lambda: committed_base(root, base),
    )
    return bool(named) and named != record.pending


def own_record(root: Path, base: str) -> Record | None:
    """The base's record as its own PRs count against it; a mark for another branch is none."""
    record = base_record(root, base)
    return None if foreign(root, base, record) else record


def kept_mark(root: Path, base: str, current: Record) -> list[str] | None:
    """A PR keeps a mark for another branch as the base holds it or a merge brought it, and owes nothing; None when the change holds no such mark."""
    if not foreign(root, base, current):
        return None
    found = received_record(root, base)
    held = (base_record(root, base), found[1] if found else None)
    if any(record and record.text() == current.text() for record in held):
        return []
    return [KEPT.format(current.pending)]


def merged_change(root: Path, base: str, current: Record) -> bool:
    """A change that keeps a mark for another branch, or counts once against a record a merge brought into a base with none of its own: the check judges it as an ordinary PR, not as an update."""
    if foreign(root, base, current):
        return True
    if own_record(root, base) is not None:
        return False
    found = received_record(root, base)
    return found is not None and not found[1].pending


def received_base(root: Path, base: str | None) -> tuple[Record | None, bool]:
    """The record the check counts a change against, and whether the change records an update: the base's own, or at a base with none the record a merge brought, which the change counts once as an ordinary PR, as `adopt` does."""
    if base is None:
        return None, False
    before = own_record(root, base)
    found = None if before is not None else received_record(root, base)
    if found is not None and not found[1].pending:
        return found[1], False
    return before, update_change(root, base)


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
    """The record `adopt` counts against, whether it records a Hard Eng update, and whether that record came with a merge: the base's own record, one a merge brought into a base with none, or both records together when the base holds one too. A change with a merged record counts against it once as an ordinary PR, and git's text merge of the file does not limit it. A mark for another branch waits for that branch's PR."""
    if base is None:
        return None, False, False
    held = base_record(root, base)
    before = None if foreign(root, base, held) else held
    found = None if update else received_record(root, base)
    refuse_mark(root, base, (held, before), found, update)
    if found is None or found[1].pending:
        return before, update_change(root, base), False
    commit, received = found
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


def refuse_mark(
    root: Path,
    base: str,
    records: tuple[Record | None, Record | None],
    found: tuple[str, Record] | None,
    update: bool,
) -> None:
    """`adopt` writes nothing for a mark that another branch's PR records, which the branch keeps as it came, and refuses the branch's own mark that a merge brought beside other work."""
    held, before = records
    if found is None:
        if held is not None and before is None and not update:
            raise Waiting(WAITS.format(held.pending))
        return
    commit, received = found
    path = root / DEBT_FILE
    whole = path.is_file() and path.read_text() == git_file(root, commit, DEBT_FILE)
    if foreign(root, base, received) and (before is None or whole):
        raise Waiting(WAITS.format(received.pending))
    if received.pending and before is None:
        raise ValueError(UPDATE_ALONE)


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
    from gate_config import changed_files

    names = changed_files(root, base)
    return names is not None and bump_only(root, base, names - {DEBT_FILE})


def unchanged_growth(
    root: Path, base: str, current: Record, before: Record
) -> list[str]:
    """The gates that grew in a change holding a Hard Eng update beside other work, though the release did not change them: those new lines are the project's own findings. A base that waits for its record holds none to compare; with no gate grown, git is not asked."""
    from debt import growth
    from debt_update import changed_gate_keys

    grown = [key for key in growth(current, before) if key[:5] != "rule "]
    if before.pending or not grown:
        return []
    changed = changed_gate_keys(root, base, release_written(root, base))
    return [key for key in sorted(grown) if key not in changed]


def release_written(root: Path, base: str) -> set[str]:
    """The committed names of this change that its verified update wrote, as CI's update judge reads them; none when no update is proven, so the project's own edits never count as the release's."""
    from plans import _git_output
    from update import update_since, update_wrote

    diff = _git_output(root, "diff", "--name-only", "--no-renames", base, "HEAD", "--")
    names = set(diff.splitlines()) - {DEBT_FILE}
    if (found := update_since(root, base)) is None:
        return set()
    return update_wrote(root, base, names, found)


def release_lines_only(
    root: Path, base: str, new: Record, before: Record, left_out: Counter[str]
) -> None:
    """In a change that holds a Hard Eng update, a gate the release did not change keeps only the base's lines it still finds, so the project's own edits, committed or not, add none."""
    from debt import still_found

    for key in unchanged_growth(root, base, new, before):
        kept = still_found(before.gates.get(key, Counter()), new.gates[key])
        left_out[key] += (new.gates[key] - kept).total()
        if kept:
            new.gates[key] = kept
        else:
            del new.gates[key]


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
        except (ValueError, TypeError) as error:
            tell_unproven(error)
            return False
        except UNPROVEN as error:
            raise ValueError(NOT_PROVEN.format(str(error).rstrip("."))) from error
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
        and received_record(root, base) is None
    ):
        raise ValueError(
            f"HE-DEBT-SHRINK-ONLY: only the change that installs or updates Hard Eng, or a merge that brings a record, can add {DEBT_FILE}; repair the findings that `check` prints instead"
            + ("" if given else lone_install_step(root, base))
        )
    return base
