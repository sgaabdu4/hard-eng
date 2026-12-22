"""The schedules of the debt record: which `adopt` writes, which a change must hold, and the shrink finding for a PR that breaks them."""

from pathlib import Path

from debt import ADOPT, Record, added_schedule, growth, no_change
from gate_config import DEBT_FILE


def keeps_schedules(root: Path, base: str) -> bool:
    """A dependency bump or pure default-branch join keeps each schedule and counts no PR."""
    from debt_change import dependency_bump, join_source, join_target

    target = join_target(root, base) or base
    return (
        dependency_bump(root, target, planned=True)
        or join_source(root, target) is not None
    )


def recorded_schedules(
    root: Path,
    base: str | None,
    new: Record,
    before: Record | None,
    head: Record | None,
    updating: bool,
) -> list[tuple[int, int]]:
    """The schedules `adopt` writes: an update or the PR that records a waiting mark keeps each and starts one for its lines; another PR counts itself."""
    if before is not None and base is not None and (updating or before.pending):
        if not updating or no_change(root, base):
            return added_schedule(new, before)
        from debt_change import _clean_env_fix, first_record_kind

        kind = first_record_kind(root, base)
        if kind == "sole" or (kind == "env" and _clean_env_fix(root, base, new)):
            return added_schedule(new, before)
        added = sum(growth(new, before).values())
        return counted_schedules(head or new, before, True, added)[0]
    if (
        before is not None
        and base is not None
        and (no_change(root, base) or keeps_schedules(root, base))
    ):
        return before.schedules
    if before is not None:
        return before.counted()
    if head is not None and head.pending:
        return added_schedule(new, head)
    if base is None and head is not None:
        return head.schedules
    return new.schedules


def counted_schedules(
    current: Record, before: Record, updating: bool, added: int
) -> tuple[list[tuple[int, int]], bool]:
    """The schedules this change must hold, and whether it holds them: each base schedule counted once more, plus those an update in the change started."""
    n = len(before.schedules)
    expected, old, new = before.counted(), current.schedules[:n], current.schedules[n:]
    kept = len(old) == n and all(
        total == want and prs >= least
        for (total, prs), (want, least) in zip(old, expected, strict=True)
    )
    started = sum(total for total, _ in new) >= added if updating else not new
    if not kept or not started:
        return (old if kept else expected) + (
            [(added, 0)] if updating and added else []
        ), False
    return old + new, True


def schedule_problems(
    current: Record,
    before: Record,
    updating: bool = False,
    added: int = 0,
    base: str = "",
) -> list[str]:
    """A counted PR leaves at most each schedule's lines less a tenth for each PR counted since that schedule started, rounded up."""
    schedules, kept = counted_schedules(current, before, updating, added)
    allowed, count = Record({}, {}, schedules).allowed(), current.lines()
    if count > allowed:
        return [
            f"HE-DEBT-SHRINK-ONLY: this PR must bring {DEBT_FILE} to at most {allowed} lines, a tenth fewer of each schedule's lines, rounded up; it holds {count}. Fix {count - allowed} more recorded findings, then run {ADOPT}"
        ]
    if not kept:
        behind = any(
            prs < theirs
            for (_, prs), (_, theirs) in zip(current.schedules, before.schedules)
        )
        step = (
            f"{base} has counted more PRs since this branch took its record; merge {base}, run {ADOPT}, commit"
            if behind and base
            else f"run {ADOPT} to drop the fixed lines and count it"
        )
        return [f"HE-DEBT-SHRINK-ONLY: {DEBT_FILE} does not count this PR; {step}"]
    return []
