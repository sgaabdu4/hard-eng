"""Images whose measure record at the head holds findings: code fails them, so the reviewer never gets them."""

from pathlib import Path
from typing import cast

NOT_READ = "not read: an image has measure findings at the head; fix them, capture again and run look"


def measured_fails(root: Path, head: str, digests: list[str]) -> set[str]:
    """The digests whose measure record at the head holds findings."""
    from ui_proof import measure_found

    return {
        str(record["sha256"])
        for _, record in measure_found(root, head, digests)
        if record.get("findings")
    }


def with_skipped(
    fresh: dict[str, object] | None,
    images: list[Path],
    digests: list[str],
    keys: list[str],
    skipped: set[str],
    judged: list[str],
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
    for entry in entries.values():
        print(
            f"Hard Eng: look: {entry['file']} has measure findings, so the reviewer did "
            "not get it; fix them, capture again and run look for its clean read."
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
