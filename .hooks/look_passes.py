"""The clean reads of each look image: every run that sends an image to the reviewer and finds no counted Fail on it adds one commit id to the `passes` of its entry. Ship ready needs one read that counts at the current content of each image, and `look` holds an image back only when it has one."""

import json
from collections.abc import Callable
from pathlib import Path
from typing import cast

from look_answer import VERDICT_OUTCOMES, part_item
from look_pictures import Pictures, carried, same_picture
from look_records import (
    _carried_heads,
    _LegacyIndex,
    _same,
    branch_records,
    failing_images,
)

type Record = dict[str, object]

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


def entry_disputes(record: Record, item: Record) -> list[Record]:
    """The disputes of a record that clear an item on this entry. A carried dispute names its pictures by digest. Any other names the frames of its own review, so in a record with a review of its own it does not speak for a carried entry, whose frame name is from another run."""
    disputes = cast(list[Record], record.get("disputes") or [])
    if not disputes:
        return []
    from look_dispute import explaining

    digest = str(item.get("sha256"))
    named = [
        entry
        for entry in disputes
        if digest in cast(list[str], entry.get("images", []))
    ]
    if carried(item) and not all(
        carried(entry) for entry in cast(list[Record], record["images"])
    ):
        return named
    framed = [entry for entry in disputes if "images" not in entry]
    return [*named, *explaining({"images": [item], "disputes": framed}, {digest})]


def dispute_holds(root: Path, head: str, record: Record, dispute: Record) -> bool:
    """The one answer to whether a dispute of this record still holds at `head`: `look_dispute.cites_hold`, asked with the Decision lines stored on the dispute, or those of the record when it stores none."""
    from look_dispute import cites_hold

    decisions = dispute.get("decisions", record.get("decisions", []))
    return cites_hold(root, head, {"disputes": [dispute], "decisions": decisions})


def disputes_hold(root: Path, head: str, record: Record, item: Record) -> bool:
    """Whether each dispute that clears an item on this entry still holds at `head` (see `dispute_holds`)."""
    return all(
        dispute_holds(root, head, record, dispute)
        for dispute in entry_disputes(record, item)
    )


def carried_disputes(record: Record, covered: set[str]) -> list[Record]:
    """The disputes that clear an item on these pictures of a record, as another record carries them: with the digests of the pictures, the head of the dispute and the Decision lines of its record, since the frame names mean nothing there."""
    found: dict[int, tuple[Record, list[str]]] = {}
    for item in cast(list[Record], record.get("images", [])):
        digest = str(item.get("sha256"))
        for entry in entry_disputes(record, item) if digest in covered else []:
            pictures = found.setdefault(id(entry), (entry, []))[1]
            if digest not in pictures:
                pictures.append(digest)
    source = {
        "carried_from": record.get("head"),
        "decisions": record.get("decisions", []),
    }
    return [{**source, **entry, "images": names} for entry, names in found.values()]


def _clears(dispute: Record, rule: str, element: str) -> bool:
    """Whether a dispute cleared this element under this rule."""
    from look_ends import folded

    texts = [*cast(list[str], dispute.get("items", [])), str(dispute.get("item"))]
    return (
        dispute.get("verdict") in ("disproved", "decision")
        and rule in cast(list[str], dispute.get("rules", []))
        and any(
            (shown := part_item(text)[1]) and folded(shown.element) == element
            for text in texts
        )
    )


def _repeated(record: Record) -> dict[str, list[tuple[str, str]]]:
    """The items, (rule, folded element) each, that this run did not count because they are new in a later read, by the frame of their picture."""
    from look_ends import DELTA, NEW, folded

    found: dict[str, list[tuple[str, str]]] = {}
    for entry in cast(list[dict[str, str]], record.get("not_counted", [])):
        shown = part_item(entry["item"])[1]
        if shown and entry["reason"] in (NEW, DELTA):
            point = (entry["rule"], folded(shown.element))
            found.setdefault(shown.frame, []).append(point)
    return found


def repeated_disputes(
    root: Path, record: Record, records: list[Record], sent: set[str]
) -> list[Record]:
    """The disputes that a read of this run rests on: the reviewer repeated an item that an earlier dispute cleared on the same picture, and code did not count it because the dispute took it off the earlier points. Each such entry keeps the newest of these disputes with its cites, also when it does not hold any more, so it covers no later head then."""
    repeated = _repeated(record)
    if not repeated:
        return []
    known = Pictures.read(root)
    held = list(zip(records, known.held(records), strict=True))
    found: list[Record] = []
    for place, item in enumerate(cast(list[Record], record["images"]), 1):
        digest = str(item.get("sha256"))
        points = repeated.get(f"image-{place}.png", []) if digest in sent else []
        file, route = known.entry(item)
        names = {file, str(item.get("was") or file)}
        earlier = (
            entry
            for source, entries in held
            for other, picture in entries
            if points and any(same_picture(picture, (name, route)) for name in names)
            for entry in reversed(carried_disputes(source, {str(other["sha256"])}))
        )
        disputes = list(earlier)
        for rule, element in points:
            newest = next((e for e in disputes if _clears(e, rule, element)), None)
            if newest and (row := {**newest, "images": [digest]}) not in found:
                found.append(row)
    return found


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
    """Set the passes of each image entry of a record that this run writes, and the disputes that the entries rest on. `sent` holds the digests that the run gave to the reviewer; each other entry was carried from `base` and keeps the passes and disputes that it had there."""
    records = _verdicts(root, head)
    failing = _failing(record)
    pictures = {
        str(item.get("sha256")) for item in cast(list[Record], record["images"])
    }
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
    if disputes := [
        *carried_disputes(base, pictures - sent),
        *repeated_disputes(root, record, records, sent),
    ]:
        record["disputes"] = disputes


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
    """The covered digests whose entry in `base` has the passes that let `look` hold it back, and rests on no dispute that stopped to hold."""
    entries = {
        str(item.get("sha256")): item
        for item in cast(list[dict[str, object]], base.get("images", []))
    }
    return {
        digest
        for digest in covered
        if digest in entries
        and counted(root, head, point, entry_passes(base, entries[digest])) >= NEEDED
        and disputes_hold(root, head, base, entries[digest])
    }


def joined(
    root: Path, found: list[tuple[int, Record, set[str]]], wanted: set[str]
) -> tuple[Record, set[str]] | None:
    """One record for the pictures that these records cover, (file time, record, digests) each, and those digests. Each entry keeps the head, the passes, the disputes and the items that did not count of its own record; `parts` holds the records. The clean record that covers the most pictures gives the rest, so when no picture is left to read its verdict stands. With no clean record nothing gives a verdict for the whole set: then the one record that covers the most is used alone, and the other pictures are read."""
    if not found:
        return None
    covered = {digest for _, _, digests in found for digest in digests}
    clean = [row for row in found if row[1].get("outcome") == "clean"]
    alone = len(found) == 1 or (not clean and covered >= wanted)
    best = max(found if alone else clean or found, key=lambda r: (len(r[2]), r[0]))
    if alone:
        return best[1], best[2]
    from look_ends import carry_uncounted

    images = [
        {
            **item,
            "passes": entry_passes(record, item),
            "carried_from": record.get("head"),
            "carried_heads": _carried_heads(item, record, root),
        }
        for _, record, digests in found
        for item in cast(list[Record], record["images"])
        if str(item.get("sha256")) in digests
    ]
    disputes: list[Record] = []
    moved: list[object] = []
    for _, record, digests in found:
        disputes += carried_disputes(record, digests)
        part: Record = {"images": images}
        carry_uncounted(part, record, digests)
        moved += cast(list[object], part.get("not_counted", []))
    whole = ("head", "tree", "carried_from", "not_counted")
    base = {key: value for key, value in best[1].items() if key not in whole}
    base |= {"images": images, "disputes": disputes}
    base |= {"not_counted": moved} if moved else {}
    return {**base, "parts": [record for _, record, _ in found]}, covered


def unambiguous_keys(digests: list[str], keys: list[str]) -> dict[str, str]:
    """A digest can hold images back only when all of them have the same inputs."""
    wanted = dict(zip(digests, keys, strict=True))
    for digest, key in zip(digests, keys, strict=True):
        if wanted.get(digest) != key:
            wanted.pop(digest, None)
    return wanted


def covering_record(
    root: Path,
    head: str,
    wanted: dict[str, str],
    narrow: Callable[[dict[str, object], set[str]], set[str]],
) -> tuple[dict[str, object], set[str]] | None:
    """The clean or findings records of this branch that cover images with the wanted key (image digest to key), as one record (see `look_passes.joined`), and the digests it covers. For each digest, only the newest record that holds it with that key decides, in the order of `_newest_paths`: an older record never covers an image that a newer record failed or did not read, and a record of this head for the same images covers none, since the new record takes its place. A findings record covers only the images that no Fail item names first, and never the whole set. `narrow` cuts the digests that a record covers before the records are joined."""
    decided: set[str] = set()
    wanted_keys = set(wanted)
    found: list[tuple[int, dict[str, object], set[str]]] = []
    for path, record in branch_records(root, head, ("clean", "findings", "partial")):
        outcome = record.get("outcome")
        kept = cast(list[str], record.get("kept") or [])
        partial = bool(kept)
        images = cast(list[dict[str, object]], record.get("images", []))
        entries = [
            item
            for item in images
            if str(item.get("sha256")) not in decided
            and _same(item.get("inputs"), wanted.get(str(item.get("sha256"))))
        ]
        if not entries:
            continue
        same = {str(item.get("sha256")) for item in images} == wanted_keys
        if record.get("head") == head and same and not partial:
            decided.update(str(item["sha256"]) for item in entries)
            continue
        failing = set() if outcome == "clean" or partial else failing_images(record)
        covered = {
            str(item["sha256"])
            for item in entries
            if failing is not None
            and item.get("read") is True
            and str(item["sha256"]) not in failing
            and (not partial or item.get("name") in kept)
        }
        decided.update(str(item["sha256"]) for item in entries)
        for item in images:
            digest = str(item.get("sha256"))
            if digest in covered and item.get("inputs") != wanted[digest]:
                covered.discard(digest)
        covered = narrow(record, covered)
        whole = (outcome == "findings" or partial) and covered >= wanted_keys
        if covered and not whole:
            found.append((path.stat().st_mtime_ns, record, covered))
    return joined(root, found, wanted_keys)


def combined(
    images: list[Path],
    digests: list[str],
    base: dict[str, object],
    covered: set[str],
    fresh: dict[str, object] | None,
    root: Path | None = None,
) -> dict[str, object]:
    """One record for all images: each covered image keeps its entry from the earlier record, the others come from the new review."""
    record = dict(fresh if fresh is not None else base)
    index = _LegacyIndex()
    kept = {
        str(item["sha256"]): {
            **item,
            "carried_from": base.get("head") or item.get("carried_from"),
            "carried_heads": _carried_heads(item, base, root, index),
        }
        for item in cast(list[dict[str, object]], base.get("images", []))
        if str(item["sha256"]) in covered
    }
    reviewed = iter(cast(list[dict[str, object]], fresh["images"]) if fresh else [])
    entries = []
    for image, digest in zip(images, digests, strict=True):
        item = kept[digest] if digest in covered else next(reviewed)
        entry = {**item, "file": image.name}
        if digest in covered and item.get("file") != image.name:
            entry.pop("was", None)
        entries.append(entry)
    record["images"] = entries
    if covered or any("skipped" in entry for entry in entries):
        from look_ends import carry_uncounted

        carry_uncounted(record, base, covered)
    if fresh is None:
        for key in ("plan", "plan_sha256", "disputes", "parts"):
            record.pop(key, None)
    return record


def kept_verdict(
    root: Path, head: str, digests: list[str], keys: list[str], old: set[str]
) -> dict[str, object] | None:
    """The first clean or findings record of this head for these images, when each of its images has the key of this run; a run that ended `not done` never holds a head, and neither does one that skipped an image whose findings are now old (`look_skipped.old_findings`)."""
    from look import record_path

    path = record_path(root, head, digests)
    try:
        record = json.loads(path.read_text())
    except (OSError, ValueError):
        return None
    if not isinstance(record, dict) or record.get("outcome") not in VERDICT_OUTCOMES:
        return None
    entries = record.get("images")
    if not isinstance(entries, list) or any(
        not isinstance(item, dict)
        or (item.get("skipped") and item.get("sha256") in old)
        for item in entries
    ):
        return None
    saved = sorted((str(i.get("sha256")), str(i.get("inputs"))) for i in entries)
    return record if saved == sorted(zip(digests, keys, strict=True)) else None


def held_from(
    root: Path,
    head: str,
    point: str,
    kept: dict[str, object] | None,
    wanted: dict[str, str],
) -> tuple[dict[str, object], set[str]]:
    """The record that holds images back, and their digests. A kept verdict of this head holds back each image with a counted pass; the other records hold back what `covering_record` covers once each is cut to the images with a counted pass."""
    if kept:
        return kept, held_back(root, head, point, kept, set(wanted))
    found = covering_record(
        root,
        head,
        wanted,
        lambda record, covered: held_back(root, head, point, record, covered),
    )
    return found if found else ({}, set())


def sent_line(sent: int, digests: list[str], covered: set[str]) -> str:
    """How many pictures of the run the reviewer gets, an earlier read holds back and code refused; the three counts add up to the pictures of the run."""
    held = sum(digest in covered for digest in digests)
    refused = len(digests) - sent - held
    return (
        f"Hard Eng: look: sent {sent} of {len(digests)} pictures to the reviewer; held back {held}"
        + (f"; {refused} not sent because of measured findings" if refused else "")
    )


def announce_carry(base: Record, head: str, tree: str, covered: set[str]) -> None:
    """Name each earlier commit with the tree of this head whose record holds images back."""
    for record in cast(list[Record], base.get("parts", [base])) if covered else []:
        if (source := record.get("head")) != head and record.get("tree") == tree:
            print(
                f"Hard Eng: look: carried across an equal tree from {source}: the code is the same."
            )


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
