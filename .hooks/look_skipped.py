"""Images whose measure record at the head holds findings: code fails them, so the reviewer never gets them."""

from collections.abc import Collection, Mapping
from pathlib import Path
from typing import cast

NOT_READ = "not read: an image has measure findings at the head; fix them, capture again and run look"


def old_findings(
    root: Path, head: str, point: str, images: list[Path], digests: list[str]
) -> tuple[set[str], set[str], dict[str, str]]:
    """The digests whose measure record at the head holds findings that a clean capture at the branch point or before it records too, so the findings are old and fail nothing: a capture with the same bytes (see `look_ends.untouched`), or the base capture of the same screen (see `ui_regress.old_finder`). Second, the digests of the first kind: the change did not draw them. Third, for each other digest, the reason and recovery that `old_finder` gives. A finding that capture did not record is new, and its image fails. One line for each old image. A head with no branch point has none."""
    from look_ends import clean_commits, untouched
    from ui_proof import browser_record_files, measure_found

    if not point:
        return set(), set(), {}
    flagged: dict[str, list[dict[str, object]]] = {}
    for _, record in measure_found(root, head, digests):
        if record.get("findings"):
            flagged.setdefault(str(record["sha256"]), []).append(record)
    if not flagged:
        return set(), set(), {}
    from ui_regress import old_finder

    captures = [record for _, record in browser_record_files(root)]
    base = clean_commits(root, point, captures)
    new_findings = old_finder(root, root, lambda: point)
    same = {
        digest
        for digest, records in flagged.items()
        if all(untouched(digest, captures, base, record) for record in records)
    }
    reasons: dict[str, str] = {}
    for digest, records in flagged.items():
        if digest in same:
            continue
        reason = next(
            (
                why
                for record in records
                if not untouched(digest, captures, base, record)
                and (why := new_findings(record)) is not None
            ),
            None,
        )
        if reason is not None:
            reasons[digest] = reason
    old = set(flagged) - set(reasons)
    for image, digest in zip(images, digests, strict=True):
        if digest in old:
            why = (
                "a clean capture at the branch point has the same bytes and the same findings"
                if digest in same
                else "the base capture of the same screen records them"
            )
            print(
                f"Hard Eng: look: {image.name} has measure findings that are old: {why}. "
                "They fail nothing in this change."
            )
    return old, same, reasons


def drift_lines(root: Path, head: str, same: Collection[str] = ()) -> list[str]:
    """Each part that two captured pages of the head draw differently, found one time for each look run, before the review or after it. A page in `same`, with the bytes of a clean base capture, is left out: drift among pages the change did not draw is old, and a page that the change drew still counts against the others."""
    from project_files import keep
    from ui_drift import current_records, drift_problem

    return keep(
        "run",
        ("drift", str(root), head, *sorted(same)),
        lambda: drift_problem(
            [
                record
                for record in current_records(root, head, root)
                if str(record["sha256"]) not in same
            ]
        ),
    )


def measured_fails(
    root: Path, head: str, digests: list[str], old: set[str], same: set[str]
) -> set[str]:
    """The digests whose measure record at the head holds findings that are not old (`old_findings`); every digest when no record holds one and two captured pages draw one part differently, since code fails that run whatever the reviewer says. Only the pages in `same` leave that drift check."""
    from ui_proof import measure_found

    found = measure_found(root, head, digests)
    failing = {str(record["sha256"]) for _, record in found if record.get("findings")}
    if found and not failing - old and (clash := drift_lines(root, head, same)):
        print("\n".join(f"Hard Eng: look: {line}" for line in clash))
        return set(digests)
    return failing - old


def with_skipped(
    fresh: dict[str, object] | None,
    images: list[Path],
    digests: list[str],
    keys: list[str],
    skipped: set[str],
    judged: list[str],
    reasons: Mapping[str, str],
) -> dict[str, object] | None:
    """The review record with an unread entry, in image order, for each skipped image; with no review, a code record whose judged rules were not read."""
    if not skipped:
        return fresh
    entries = {
        digest: {
            "name": "",
            "file": image.name,
            "sha256": digest,
            "read": False,
            "read_at": "",
            "inputs": key,
            "skipped": "measure findings",
        }
        for image, digest, key in zip(images, digests, keys, strict=True)
        if digest in skipped
    }
    for digest, entry in entries.items():
        said = f"Hard Eng: look: {entry['file']} has measure findings, so the reviewer did not get it"
        reason = reasons.get(digest, "")
        print(
            f"{said}: {reason[:1].upper()}{reason[1:].rstrip('.')}."
            if reason
            else f"{said}; fix them, capture again and run look for its clean read."
        )
    record = fresh or {
        "reviewer": "code",
        "fresh_same_agent": False,
        "images": [],
        "outcome": "findings",
        "rules": [f"{name}: N/A — {NOT_READ}" for name in judged],
    }
    listed = cast(list[dict[str, object]], record["images"])
    sent = {str(item["sha256"]) for item in listed}
    reviewed = iter(listed)
    record["images"] = [
        entries[digest] if digest in entries else next(reviewed)
        for digest in digests
        if digest in entries or digest in sent
    ]
    return record
