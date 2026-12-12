"""The clean reads of each look image: every run that sends an image to the reviewer and finds no counted Fail on it adds one commit id to the `passes` of its entry. Ship ready needs one read that counts at the current content of each image, and `look` holds an image back only when it has one."""

from pathlib import Path
from typing import cast

from look_records import _same, branch_records, failing_images

NEEDED = 1
VERDICTS = ("clean", "findings")


def branch_point(root: Path, head: str) -> str:
    """The commit where the branch left the base of the shipping policy, as `ui_proof.merge_base` finds it for ship ready; empty when the project has no policy, the base is unknown, or the head is on the base itself, so that every read in its history counts."""
    from ui_proof import merge_base

    base = policy_base(root)
    point = merge_base(root, base, head=head) if base else ""
    return "" if point == head else point


def policy_base(root: Path) -> str:
    """The base branch of the shipping policy, read one time for each run; empty with no policy."""
    from project_files import keep

    return keep("run", ("policy base", str(root)), lambda: _read_base(root))


def _read_base(root: Path) -> str:
    from shipping import ShippingError, load_policy

    try:
        policy = load_policy(root, required=False)
    except ShippingError:
        return ""
    return policy["base"] if policy else ""


def base_point(root: Path, head: str, point: str, plan: str) -> str:
    """The point that the untouched checks judge from: the branch point, or on a commit of the base itself the point of the pull request of this plan (see `merged_point`)."""
    return point or (merged_point(root, head, plan) if plan else "")


def merged_point(root: Path, head: str, plan: str) -> str:
    """On a commit of the base's first-parent line, the point of the pull request whose look records name this plan, as delivered judges it: the first parent of the merge commit whose second parent is a head of those records, or where such a head left the base when a commit after it on the line has its tree (a rebase merge). Empty when the head is off that line, no head fits, or the heads give different points; a fast-forward merge leaves no trace of the old base tip, so it has none."""
    from challenge import git_text
    from challenge_tree import trees_of
    from look_records import _record_paths
    from project_files import json_record

    base = policy_base(root)
    heads = {
        path.stem.rpartition("-")[0]
        for path in _record_paths(root)
        if (record := json_record(path)) and record.get("plan") == plan
    } - {head}
    if not base or not heads or not on_base_line(root, head, base):
        return ""
    points: set[str] = set()
    for merged, tree in trees_of(root, heads).items():
        fork = git_text(root, "merge-base", merged, head)
        rows = [
            row.split()
            for row in git_text(
                root, "rev-list", "--first-parent", "--parents", f"{fork}..{head}"
            ).splitlines()
        ]
        if fork == merged:
            points |= {row[1] for row in rows if row[2:3] == [merged]}
        elif tree in trees_of(root, (row[0] for row in rows)).values():
            points.add(fork)
    return points.pop() if len(points) == 1 else ""


def on_base_line(root: Path, head: str, base: str) -> bool:
    """Whether `head` is a commit of the first-parent line of the remote base."""
    import subprocess

    tip = f"refs/remotes/origin/{base}"
    span = f"{head}..{tip}"
    done = subprocess.run(
        ["git", "rev-list", "--first-parent", "--parents", span],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode:
        return False
    rows = done.stdout.split("\n")
    last = [row for row in rows if row][-1:]
    if last:
        return last[0].split()[1:2] == [head]
    from challenge import git_text

    return git_text(root, "rev-parse", tip) == head


def counted(root: Path, head: str, point: str, passes: list[str]) -> int:
    """How many of these passes are reads on this branch: a commit of the branch of `head` (see `of_branch`) that is not `point` or before it."""
    wanted = set(passes)
    if wanted <= {head}:
        return len(passes)
    from look_branch import branch_commits, held_by

    held = branch_commits(root, wanted, head, point)
    before = held_by(root, held, point) if point else set()
    return sum(commit in held and commit not in before for commit in passes)


def entry_passes(record: dict[str, object], item: dict[str, object]) -> list[str]:
    """The passes of an image entry. A record from before this field holds one pass, the head of its run, when the entry was read by that run and no Fail names the image; none when the record holds a disproved dispute, since a disproved Fail does not make its read clean."""
    stored = item.get("passes")
    if isinstance(stored, list):
        return [commit for commit in stored if isinstance(commit, str)]
    owner = record.get("carried_from") or record.get("head")
    disputed = any(
        entry.get("verdict") == "disproved"
        for entry in cast(list[dict[str, object]], record.get("disputes", []))
    )
    if item.get("read") is not True or "carried_from" in item or not owner or disputed:
        return []
    outcome = record.get("outcome")
    if outcome == "clean":
        return [str(owner)]
    failing = failing_images(record) if outcome == "findings" else None
    return (
        [str(owner)]
        if failing is not None and item.get("sha256") not in failing
        else []
    )


def _verdicts(root: Path, head: str) -> list[dict[str, object]]:
    """The clean and findings records of this branch, newest first."""
    return [record for _, record in branch_records(root, head, (*VERDICTS, "partial"))]


def _earlier(records: list[dict[str, object]], item: dict[str, object]) -> list[str]:
    """The passes of the newest record that holds this digest under this key."""
    for record in records:
        for other in cast(list[dict[str, object]], record.get("images", [])):
            if other.get("sha256") == item.get("sha256") and _same(
                other.get("inputs"), item.get("inputs")
            ):
                return entry_passes(record, other)
    return []


def _failing(record: dict[str, object]) -> set[str] | None:
    """The digests that a Fail names in a findings record, none in any other record, and None when the Fails name no image."""
    return failing_images(record) if record.get("outcome") == "findings" else set()


def rewritten(root: Path, head: str, passes: list[str]) -> bool:
    """Whether the newest read, the last pass, is an earlier head of this branch that a history rewrite left out of `head`: only the branch's reflog holds it, so a carry adds its own head to keep the read on another branch with the same tree. A newest read that `head` holds already travels with it, and a stamp would move it past a later branch point."""
    from look_branch import branch_heads, held_by

    newest = passes[-1] if passes else head
    return (
        newest != head
        and newest in branch_heads(root, head)
        and not held_by(root, [newest], head)
    )


def with_passes(
    root: Path,
    record: dict[str, object],
    head: str,
    sent: set[str],
    base: dict[str, object],
) -> None:
    """Set the passes of each image entry of a record that this run writes. `sent` holds the digests that the run gave to the reviewer; each other entry was carried from `base` and keeps the passes that it had there."""
    records = _verdicts(root, head)
    failing = _failing(record)
    kept = {
        str(item.get("sha256")): item
        for item in cast(list[dict[str, object]], base.get("images", []))
    }
    for item in cast(list[dict[str, object]], record["images"]):
        digest = str(item.get("sha256"))
        if digest not in sent:
            carried = entry_passes(base, kept[digest])
            stamp = rewritten(root, head, carried)
            item["passes"] = [*carried, head] if stamp else carried
            continue
        passes: list[str] = _earlier(records, item)
        if (
            item.get("read") is True
            and "carried_from" not in item
            and (
                record.get("outcome") in VERDICTS
                or item.get("name") in cast(list[str], record.get("kept", []))
            )
        ):
            held = failing is None or digest in failing
            passes = [] if held else [*passes, head]
        item["passes"] = passes


def with_cleared(record: dict[str, object], head: str, frames: set[str]) -> None:
    """After a dispute by a Decision line, give the pass of this head to each image of these frames that its own run read and that no counted Fail names any more."""
    failing = _failing(record)
    for item in cast(list[dict[str, object]], record["images"]):
        passes = cast(list[str], item.get("passes", []))
        if (
            item.get("name") in frames
            and item.get("read") is True
            and "carried_from" not in item
            and failing is not None
            and item.get("sha256") not in failing
            and head not in passes
        ):
            item["passes"] = [*passes, head]


def held_back(
    root: Path, head: str, point: str, base: dict[str, object], covered: set[str]
) -> set[str]:
    """The covered digests whose entry in `base` has the passes that let `look` hold it back."""
    entries = {
        str(item.get("sha256")): item
        for item in cast(list[dict[str, object]], base.get("images", []))
    }
    return {
        digest
        for digest in covered
        if digest in entries
        and counted(root, head, point, entry_passes(base, entries[digest])) >= NEEDED
    }


def short_images(root: Path, head: str, point: str, record: dict[str, object]) -> int:
    """How many images of a record have no counted pass."""
    return sum(
        counted(root, head, point, cast(list[str], item.get("passes", []))) < NEEDED
        for item in cast(list[dict[str, object]], record["images"])
    )


def read_notice(root: Path, head: str, point: str, record: dict[str, object]) -> None:
    """Print the step that gives a clean read when a clean record has images with no counted pass."""
    if short := short_images(root, head, point, record):
        total = len(cast(list[object], record["images"]))
        print(
            f"Hard Eng: look: {short} of {total} images have no clean read at their "
            "current content. Run `look` on the same images again."
        )


def clean_read_problem(
    root: Path,
    head: str,
    backing: dict[str, object],
    digests: list[str],
    point: str,
) -> str | None:
    """None when each of these After images has a counted pass in the record that backs the head: a clean read on this branch at its current content, by a look run after the branch left the base at `point`."""
    entries = {
        str(item.get("sha256")): item
        for item in cast(list[dict[str, object]], backing.get("images", []))
    }
    wanted = set(digests)
    short = [
        digest
        for digest in wanted
        if digest not in entries
        or counted(root, head, point, entry_passes(backing, entries[digest])) < NEEDED
    ]
    if not short:
        return None
    plan = backing.get("plan")
    scope = f" --plan {plan}" if isinstance(plan, str) and plan else ""
    own = branch_point(root, head)
    held = any(
        digest in entries
        and counted(root, head, own, entry_passes(backing, entries[digest])) >= NEEDED
        for digest in short
    )
    again = " --all" if held else ""
    return (
        f"Look review: {len(short)} of {len(wanted)} After images lack a clean read on this branch; "
        f"run `python3 .hooks/hard-eng.py look{scope}{again} <After images>` again, "
        "paste its block into the PR body, then run ready again"
    )
