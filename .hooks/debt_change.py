"""Which change may add the debt record: the change that installs or updates Hard Eng, or a merge that brings the record from a branch that holds it."""

import json
import os
import subprocess
from collections import Counter
from pathlib import Path
from typing import cast

from debt import (
    ADOPT,
    Record,
    base_record,
    git_file,
    parse,
    sole_update,
    update_change,
)
from gate_config import BASE_FIRST, DEBT_FILE, SOURCE_FILE, Gate, Group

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


def _merge_head(root: Path) -> str:
    return subprocess.run(
        ["git", "rev-parse", "-q", "--verify", "MERGE_HEAD"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    ).stdout.strip()


def newest(root: Path, base: str) -> tuple[str, Record] | None:
    from plans import _git_output

    head = pr_head(root)
    merging = _merge_head(root) if head == "HEAD" else ""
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


def default_branch(root: Path) -> tuple[str, str]:
    """The remote's default branch as this clone last saw it, and the shipping base its committed gates file names, read from this clone's `origin/<default branch>` with no network call, never from the working tree; each empty when unknown."""
    from plans import origin_default

    default = origin_default(root)
    return default, committed_base(root, f"origin/{default}") if default else ""


def recorded_default(root: Path, default: str) -> str:
    """The base that the remote's `default` branch names, in a clone with no `origin/HEAD`: fetch that branch and record it, as `git clone` does, so the debt mark reads the same policy."""
    from update_runner import fetch_base

    fetch_base(root, default)
    subprocess.run(
        ["git", "remote", "set-head", "origin", default],
        cwd=root,
        capture_output=True,
        check=True,
    )
    return default_branch(root)[1] or default


def marked_branch(root: Path) -> str:
    """The branch whose PR records an update's waiting mark: the shipping base the updater opens its PR into, else the remote's default branch as this clone last saw it; the plan step makes no network call."""
    seen, base = default_branch(root)
    return base or seen or "main"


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


def _is_push_ci() -> bool:
    if os.environ.get("GITHUB_ACTIONS") == "true":
        return os.environ.get("GITHUB_EVENT_NAME") == "push"
    return (
        os.environ.get("GITLAB_CI") == "true"
        and not os.environ.get("CI_MERGE_REQUEST_IID")
        and bool(os.environ.get("CI_COMMIT_BRANCH"))
    )


def _landed_direct_join(root: Path, base: str) -> str | None:
    """The default-branch parent of a landed CI push merge on the shipping base, when HEAD is git's own merge of `(base, main)` and `parents[1]` is on the default branch's first-parent line after `base`."""
    if not _is_push_ci():
        return None
    from forge import release_branch
    from plans import _git_output
    from ship_record import _remote_tip, _unedited

    parents = _git_output(root, "rev-list", "--parents", "-n1", "HEAD").split()[1:]
    if len(parents) != 2:
        return None
    ref = f"{base}^{{commit}}"
    base_sha = _git_output(root, "rev-parse", "--verify", ref).strip()
    if parents[0] != base_sha:
        return None
    default = release_branch(root)
    tip = _remote_tip(root, default) if default else None
    if tip is None:
        return None
    try:
        line = set(
            _git_output(
                root, "rev-list", "--first-parent", f"{base_sha}..{tip}"
            ).split()
        )
    except subprocess.CalledProcessError:
        return None
    if parents[1] not in line or not _unedited(root, "HEAD", parents[0], parents[1]):
        return None
    return parents[1]


def join_target(root: Path, base: str | None) -> str | None:
    """For a GitLab merged-results join, the target parent of the synthetic merge (not the fork point); else `base`."""
    if base is None or os.environ.get("CI_MERGE_REQUEST_EVENT_TYPE") != "merged_result":
        return base
    from plans import _git_output
    from ship_record import join_tip

    parents = _git_output(root, "rev-list", "--parents", "-n1", "HEAD").split()[1:]
    if len(parents) == 2 and join_tip(root, parents[1], parents[0]) is not None:
        return parents[0]
    return base


def _join_source(root: Path, base: str) -> str | None:
    from ship_record import join_tip

    head = pr_head(root)
    merging = _merge_head(root) if head == "HEAD" else ""
    if (tip := join_tip(root, head, base, merging)) is not None:
        return tip
    return _landed_direct_join(root, base) if head == "HEAD" else None


def join_source(root: Path, base: str | None) -> str | None:
    """The remote default-branch tip when this change is a pure join into `base` (committed, in-progress merge, direct PR, or its landed CI push), cached while `references` is kept; else None."""
    target = join_target(root, base)
    if target is None:
        return None
    from project_files import keep

    return keep(
        "references",
        ("join_source", str(root), target),
        lambda: _join_source(root, target),
    )


def direct_join(root: Path, base: str | None) -> bool:
    """A CI direct PR from the default branch into `base`, or its landed CI push merge on `base`: neither can drop lines fixed only on `base`."""
    target = join_target(root, base)
    if target is None:
        return False
    head = pr_head(root)
    if head != "HEAD":
        if (tip := join_source(root, target)) is None:
            return False
        from plans import _git_output

        ref = f"{head}^{{commit}}"
        return _git_output(root, "rev-parse", ref).strip() == tip
    return _landed_direct_join(root, target) is not None


def direct_join_active(root: Path) -> bool:
    """Whether the active check (or CI merge base) is a direct join of the default branch."""
    if pr_head(root) == "HEAD" and not _is_push_ci():
        return False
    from plans import _git_output, default_branch_point
    from project_files import KEPT

    named = cast(
        "tuple[Path, str] | None",
        KEPT.get("references", {}).get(("freshness base",)),
    )
    if named is not None and named[0] == root and named[1]:
        base: str | None = named[1]
    else:
        parents = _git_output(root, "rev-list", "--parents", "-n1", "HEAD").split()[1:]
        base = parents[0] if len(parents) == 2 else default_branch_point(root)
    return direct_join(root, base)


def fixed_line_problem(
    root: Path, group: Group, gate: Gate, fixed: Counter[str]
) -> bool:
    """Refuse fixed recorded gate lines unless this is a verified CI direct join whose head cannot drop lines fixed only on the base."""
    if direct_join_active(root):
        return False
    print(
        f"FAIL {gate['name']} @ {group['path']}: {fixed.total()} recorded lines are fixed; run "
        f"{ADOPT} to drop them from {DEBT_FILE}"
    )
    return True


def merged_record(root: Path, base: str) -> tuple[str, Record] | None:
    """The default tip and its record on a pure join, else the commit and record brought by the newest merge."""
    target = join_target(root, base) or base
    if (tip := join_source(root, target)) is not None and (
        record := base_record(root, tip)
    ) is not None:
        return tip, record
    return received_record(root, target)


def kept_mark(root: Path, base: str, current: Record) -> list[str] | None:
    """A PR keeps a mark for another branch as the base holds it or a merge brought it, and owes nothing; None when the change holds no such mark."""
    target = join_target(root, base) or base
    if not foreign(root, target, current):
        return None
    if (before := base_record(root, target)) and before.text() == current.text():
        return []
    found = received_record(root, target)
    if found and found[1].text() == current.text():
        return []
    if (
        (tip := join_source(root, target)) is not None
        and (tip_rec := base_record(root, tip)) is not None
        and tip_rec.text() == current.text()
    ):
        return []
    return [KEPT.format(current.pending)]


def _no_debt_or_source_change(root: Path, target: str) -> bool:
    from gate_config import changed_files

    changed = changed_files(root, target)
    return changed is not None and not ({DEBT_FILE, SOURCE_FILE} & changed)


def _foreign_mark_cleared(
    root: Path, target: str, found: tuple[str, Record] | None
) -> bool:
    if found is not None:
        return True
    if (tip := join_source(root, target)) is None:
        return False
    tip_rec = base_record(root, tip)
    return tip_rec is None or not foreign(root, target, tip_rec)


def dropped_foreign_mark(
    root: Path, base: str | None, current: Record | None, full: bool
) -> list[str]:
    """Refuse deleting or overwriting a foreign waiting mark unless a merge brought a non-foreign record or a join cleared it."""
    if not full or base is None:
        return []
    target = join_target(root, base) or base
    if current is None and _no_debt_or_source_change(root, target):
        return []
    found = merged_record(root, target)
    if found is not None and foreign(root, target, found[1]):
        return [KEPT.format(found[1].pending)]
    before = base_record(root, target)
    if before is None or not foreign(root, target, before):
        return []
    if _foreign_mark_cleared(root, target, found):
        return []
    return [KEPT.format(before.pending)]


def merged_change(root: Path, base: str, current: Record) -> bool:
    """A change that keeps a mark for another branch, or counts once against a record a merge brought into a base with none of its own: the check judges it as an ordinary PR, not as an update."""
    target = join_target(root, base) or base
    if foreign(root, target, current):
        return True
    if own_record(root, target) is not None:
        return False
    found = received_record(root, target)
    return found is not None and not found[1].pending


def received_base(root: Path, base: str | None) -> tuple[Record | None, bool]:
    """The record the check counts a change against, and whether the change records an update: the base's own, or at a base with none the record a merge brought, which the change counts once as an ordinary PR, as `adopt` does."""
    if base is None:
        return None, False
    target = join_target(root, base) or base
    before = own_record(root, target)
    found = None if before is not None else received_record(root, target)
    if found is not None and not found[1].pending:
        return found[1], False
    return before, update_change(root, target)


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


def _merge_base(root: Path, base: str, commit: str) -> str | None:
    from plans import _git_output

    try:
        return _git_output(root, "merge-base", base, commit).strip()
    except subprocess.CalledProcessError:
        return None


def merge_base_record(root: Path, base: str, commit: str) -> Record | None:
    point = _merge_base(root, base, commit)
    return None if point is None else base_record(root, point)


def _retained_debt(
    root: Path, point: str, commit: str, start: Record, current: Record
) -> bool:
    """Whether `commit` kept `start`'s schedules without ever deleting and recreating the debt file since `point`."""
    n = len(start.schedules)
    if len(current.schedules) < n or any(
        total != old_total or prs < old_prs
        for (total, prs), (old_total, old_prs) in zip(
            current.schedules[:n], start.schedules, strict=True
        )
    ):
        return False
    from plans import _git_output

    deleted = _git_output(
        root,
        "log",
        "-m",
        "--first-parent",
        "--diff-filter=D",
        "--format=%H",
        f"{point}..{commit}",
        "--",
        DEBT_FILE,
    ).strip()
    return not deleted


def _independent_lines(
    ours: dict[str, Counter[str]],
    theirs: dict[str, Counter[str]],
    start: dict[str, Counter[str]],
    kept_start: tuple[bool, bool],
) -> dict[str, Counter[str]]:
    """Keep shared lines still on both sides plus lines added independently on either side since `start`, without doubling shared additions."""
    left_keeps, right_keeps = kept_start
    lines = {}
    for key in ours.keys() | theirs.keys():
        old = start.get(key, Counter())
        shared_old = old if left_keeps and right_keeps else Counter()
        left_old = old if left_keeps else Counter()
        right_old = old if right_keeps else Counter()
        left, right = ours.get(key, Counter()), theirs.get(key, Counter())
        kept = (
            (left & right & shared_old) + ((left - left_old) | (right - right_old))
        ) & (left | right)
        if kept:
            lines[key] = kept
    return lines


def _table_overlap(
    ours: dict[str, Counter[str]],
    theirs: dict[str, Counter[str]],
    start: dict[str, Counter[str]],
    kept: tuple[bool, bool],
) -> int:
    """Findings added independently on both sides since `start` that overlap."""
    left_keeps, right_keeps = kept
    total = 0
    for key in ours.keys() & theirs.keys():
        old = start.get(key, Counter())
        left_added = ours[key] - (old if left_keeps else Counter())
        right_added = theirs[key] - (old if right_keeps else Counter())
        total += (left_added & right_added).total()
    return total


def _trim_schedules(
    schedules: list[tuple[int, int]], drop: int
) -> list[tuple[int, int]]:
    """Reduce independent schedule totals by `drop` so overlapping additions count once."""
    trimmed: list[tuple[int, int]] = []
    for total, prs in schedules:
        cut = min(total, drop)
        drop -= cut
        if total > cut:
            trimmed.append((total - cut, prs))
    return trimmed


def _merged_extras(
    ours: list[tuple[int, int]], theirs: list[tuple[int, int]], overlap: int
) -> list[tuple[int, int]]:
    if not overlap:
        return theirs + ours
    ours_prs = max((prs for _, prs in ours), default=0)
    theirs_prs = max((prs for _, prs in theirs), default=0)
    if theirs_prs >= ours_prs:
        return theirs + _trim_schedules(ours, overlap)
    return ours + _trim_schedules(theirs, overlap)


def _shared_only_join(
    before: Record,
    received: Record,
    start: Record | None,
    shared_schedules: list[tuple[int, int]],
    extras: tuple[list[tuple[int, int]], list[tuple[int, int]]],
) -> Record:
    ours_extra, theirs_extra = extras
    side = received if theirs_extra else before
    since = start if ours_extra or theirs_extra else None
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
        shared_schedules + theirs_extra + ours_extra,
    )


def join_combined(
    before: Record,
    received: Record,
    start: Record | None,
    kept: tuple[bool, bool],
) -> Record:
    """Combine `before` (shipping base) and `received` (default branch) at their common ancestor `start`, keeping retained shared schedules at the larger PR count and counting overlapping independent additions once."""
    left_keeps, right_keeps = kept
    n = 0 if start is None else len(start.schedules)
    shared = n if left_keeps and right_keeps else 0
    shared_schedules = [
        (total, max(ours, theirs))
        for (total, ours), (_, theirs) in zip(
            before.schedules[:shared], received.schedules[:shared], strict=True
        )
    ]
    ours_extra = before.schedules[n:] if left_keeps else before.schedules
    theirs_extra = received.schedules[n:] if right_keeps else received.schedules
    if left_keeps and right_keeps and not (ours_extra and theirs_extra):
        return _shared_only_join(
            before, received, start, shared_schedules, (ours_extra, theirs_extra)
        )
    start_gates = {} if start is None else start.gates
    start_rules = {} if start is None else start.rules
    overlap = _table_overlap(
        before.gates, received.gates, start_gates, kept
    ) + _table_overlap(before.rules, received.rules, start_rules, kept)
    return Record(
        _independent_lines(before.gates, received.gates, start_gates, kept),
        _independent_lines(before.rules, received.rules, start_rules, kept),
        shared_schedules + _merged_extras(ours_extra, theirs_extra, overlap),
    )


def join_base(root: Path, base: str | None, before: Record | None) -> Record | None:
    """The expected debt record of a pure join into `base` (without counting a PR); None when not a join or a waiting mark applies."""
    target = join_target(root, base)
    if target is None or (before is not None and before.pending):
        return None
    if (tip := join_source(root, target)) is None:
        return None
    received = base_record(root, tip)
    if received is not None and received.pending:
        return None
    if before is None:
        return received
    if received is None:
        return before
    point = _merge_base(root, target, tip)
    start = None if point is None else base_record(root, point)
    retained = (
        (
            _retained_debt(root, point, target, start, before),
            _retained_debt(root, point, tip, start, received),
        )
        if point is not None and start is not None
        else (False, False)
    )
    return join_combined(before, received, start, retained)


def join_problems(root: Path, base: str, current: Record) -> list[str] | None:
    """A pure join of the remote default branch keeps the joined schedules with zero debt growth and no fabricated waiting mark; None when this change is not a join."""
    from debt import growth

    target = join_target(root, base) or base
    expected = join_base(root, target, own_record(root, target))
    if expected is None:
        return None
    if current.pending:
        return [
            f"HE-DEBT-SHRINK-ONLY: only a Hard Eng update marks {DEBT_FILE} as waiting; run {ADOPT}"
        ]
    if grown := growth(current, expected):
        return [
            f"HE-DEBT-SHRINK-ONLY: {DEBT_FILE} grew for {', '.join(sorted(grown))}; repair the new findings instead"
        ]
    if current.schedules != expected.schedules:
        return [
            f"HE-DEBT-SHRINK-ONLY: a join keeps the joined schedules of {DEBT_FILE}; run {ADOPT}"
        ]
    return []


def record_problems(
    root: Path,
    base: str | None,
    current: Record,
    before: Record | None,
    updating: bool,
    full: bool,
) -> list[str]:
    """Judge `current` after waiting-mark checks: enforce exact joined schedules before the ordinary PR fast path."""
    from debt import (
        growth,
        new_file_problems,
        no_change,
        schedule_problems,
        update_problems,
    )

    if before is None or base is None:
        if (
            base is not None
            and (joined := join_problems(root, base, current)) is not None
        ):
            return joined
        return new_file_problems(root, base, current)
    if full and (joined := join_problems(root, base, current)) is not None:
        return joined
    grown = growth(current, before)
    if not grown and (
        not (full and schedule_problems(current, before, base=base))
        or no_change(root, base)
        or (current.schedules == before.schedules and dependency_bump(root, base))
    ):
        return []
    if not full and (joined := join_problems(root, base, current)) is not None:
        return joined
    if updating:
        return update_problems(root, base, current, before, full)
    if grown:
        return [
            f"HE-DEBT-SHRINK-ONLY: {DEBT_FILE} grew for {', '.join(sorted(grown))}; repair the new findings instead"
        ]
    return schedule_problems(current, before, base=base)


def keeps_schedules(root: Path, base: str) -> bool:
    """A dependency bump or pure default-branch join keeps each schedule and counts no PR."""
    target = join_target(root, base) or base
    return dependency_bump(root, target) or join_source(root, target) is not None


def keeps_fixed_rules(root: Path, base: str | None) -> bool:
    """An update PR or a verified CI direct default-branch join does not fail on recorded rule lines that are already fixed."""
    target = join_target(root, base)
    return target is not None and (
        update_change(root, target) or direct_join(root, target)
    )


def recording_base(
    root: Path, base: str | None, update: bool
) -> tuple[Record | None, bool, bool]:
    """The record `adopt` counts against, whether it records a Hard Eng update, and whether that record came with a merge: the base's own record, one a merge brought into a base with none, or both records together when the base holds one too. A change with a merged record counts against it once as an ordinary PR, and git's text merge of the file does not limit it. A mark for another branch waits for that branch's PR."""
    if base is None:
        return None, False, False
    target = join_target(root, base) or base
    held = base_record(root, target)
    before = None if foreign(root, target, held) else held
    found = None if update else merged_record(root, target)
    refuse_mark(root, target, (held, before), found, update)
    if not update and (joined := join_base(root, target, before)) is not None:
        return joined, False, True
    if found is None or found[1].pending:
        return before, update_change(root, target), False
    commit, received = found
    if before is None and git_file(root, target, SOURCE_FILE):
        return received, False, True
    if before is not None:
        start = None
        if len(before.schedules) != len(received.schedules):
            start = merge_base_record(root, target, commit)
        both = combined(before, received, start)
        if both is not None and both.text() != before.text():
            return both, False, True
    return before, update_change(root, target), False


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
    """A change that moves only dependency versions or pins, alone or beside root documentation, keeps each schedule and owes no tenth, as a sole Hard Eng update does."""
    from change_size import bump_with_notes
    from gate_config import changed_files

    names = changed_files(root, base)
    return names is not None and bump_with_notes(root, base, names)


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
        own = {n for n in names if not (maybe_installed(n) or setup_may_write(n))}
        rest = names - deleted_path_edits(root, base, own, names) if own else names
        try:
            written = update_wrote(root, base, rest, found, whole=True, known=True)
        except (ValueError, TypeError) as error:
            tell_unproven(error)
            return False
        except UNPROVEN as error:
            raise ValueError(NOT_PROVEN.format(str(error).rstrip("."))) from error
        return written == rest

    key = ("update_alone", str(root), base, *found, *sorted(names))
    return keep("references", key, wrote)


def deleted_path_edits(
    root: Path, base: str, own: set[str], names: set[str]
) -> set[str]:
    """The project files among `own` whose committed text only drops names of paths this change deletes, each with its quote pair and at most one run of commas, spaces, line breaks or newline escapes, or the start of the run after it, beside it, as the update's own removal needs."""
    import re

    from plans import _git_output

    diff = ["diff", "--name-only", "--diff-filter=D", "--no-renames", base, "HEAD"]
    gone = set(_git_output(root, *diff, "--").splitlines()) & names
    if not gone:
        return set()
    paths = "|".join(map(re.escape, sorted(gone, key=len, reverse=True)))
    name = r"[\w./@+-]"
    hit = re.compile(rf"(?:(?<!{name})|(?<=\\n))(['\"`]?)(?:{paths})\1(?!{name})")

    def dropped(old: str | None, new: str | None) -> bool:
        if old is None or new is None or len(new) >= len(old):
            return False
        return only_drops(old, new, {m.start(): m.end() for m in hit.finditer(old)})

    return {
        f
        for f in own - gone
        if dropped(git_file(root, base, f), git_file(root, "HEAD", f))
    }


def joiner_stops(text: str, at: int) -> list[int]:
    """Each place where the run of commas, spaces, line breaks or newline escapes that starts at `at` may end, `at` first."""
    stops = [at]
    while at < len(text):
        step = 2 if text.startswith("\\n", at) else int(text[at] in " \t\r\n,")
        if not step:
            break
        at += step
        stops.append(at)
    return stops


def only_drops(old: str, new: str, ends: dict[int, int]) -> bool:
    """Whether `new` is `old` with some of the spans in `ends` taken out, each with at most one joiner run, or part of the run after it, beside it."""
    reach: dict[int, set[int]] = {0: {0}}
    for at, char in enumerate(old):
        if not (here := reach.pop(at, set())):
            continue
        jumps = joiner_stops(old, ends[at]) if at in ends else []
        if (stop := joiner_stops(old, at)[-1]) > at and stop in ends:
            jumps.append(ends[stop])
        for spot in jumps:
            reach.setdefault(spot, set()).update(here)
        kept = {j + 1 for j in here if j < len(new) and new[j] == char}
        reach.setdefault(at + 1, set()).update(kept)
    return len(new) in reach.get(len(old), set())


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
    target = join_target(root, base)
    if (
        target is not None
        and git_file(root, target, DEBT_FILE) is None
        and git_file(root, target, SOURCE_FILE) is not None
        and not update_change(root, target)
        and merged_record(root, target) is None
    ):
        raise ValueError(
            f"HE-DEBT-SHRINK-ONLY: only the change that installs or updates Hard Eng, or a merge that brings a record, can add {DEBT_FILE}; repair the findings that `check` prints instead"
            + ("" if given else lone_install_step(root, target))
        )
    return target
