"""Send the merge of a reviewed head, wait out a rate limit, and prove a merge that landed while its command failed."""

import re
import time
from collections.abc import Callable
from pathlib import Path

from forge import parse_gitlab_mr_url
from merge_guard import record_for
from shipping import PendingCheck, Shipment, ShippingError, _PullRequest, git

RATE_LIMIT = re.compile(r"rate.limit|too many requests", re.IGNORECASE)
RATE_WAITS = (15.0, 30.0, 60.0)


class NotOpen(ShippingError):
    """The ready proof refused a request that is not open; a merge run reads whether it landed."""


def require_open(pull: _PullRequest, noun: str) -> None:
    if pull.state != "open" or pull.draft:
        raise NotOpen(f"{noun} must be open and ready for review")


def noun(url: str) -> str:
    return "MR" if parse_gitlab_mr_url(url) else "PR"


def read_pull(root: Path, url: str) -> _PullRequest:
    if (parsed := parse_gitlab_mr_url(url)) is not None:
        from gitlab_ship import fetch_gitlab_pull

        return fetch_gitlab_pull(root, *parsed)[0]
    from shipping import _pr_url, _pull

    return _pull(root, *_pr_url(url))


def landed(root: Path, url: str, head: str) -> bool:
    """True when the request is merged at head, False while it is open; any other state is refused."""
    pull = read_pull(root, url)
    if pull.merged and pull.head_sha == head:
        return True
    if pull.merged:
        raise ShippingError(
            f"{noun(url)} was merged at {pull.head_sha}, not at the reviewed head {head}"
        )
    if pull.state != "open":
        raise ShippingError(f"{noun(url)} was closed without merge")
    return False


def _landed_after(root: Path, url: str, head: str, error: ShippingError) -> bool:
    try:
        return landed(root, url, head)
    except ShippingError as unread:
        raise ShippingError(f"{error}; then {unread}") from error


def send_merge(root: Path, url: str, head: str, command: Callable[[], object]) -> None:
    """Send the merge; after a failure read the request, so a merge that landed is never sent again."""
    waits = iter(RATE_WAITS)
    while True:
        try:
            command()
            return
        except ShippingError as error:
            pause = next(waits, None) if RATE_LIMIT.search(str(error)) else None
            if pause is not None:
                time.sleep(pause)
            if _landed_after(root, url, head, error):
                return
            if pause is None:
                raise


def prove_merged(
    root: Path,
    plan: Path | None,
    url: str,
    verify: Callable[[Path, Path | None, str, str], Shipment],
) -> Shipment:
    """Run the delivered proof after a merge; a failure there never reads as an undone merge."""
    try:
        return verify(root, plan, url, "delivered")
    except PendingCheck as error:
        raise ShippingError(
            f"Merged; base-branch CI has not finished ({error}). Run ship "
            "--stage delivered once it completes; do not retry the merge."
        ) from error
    except ShippingError as error:
        raise ShippingError(
            "Merge command succeeded; post-merge delivery verification is pending "
            f"or failed: {error}. Inspect the {noun(url)} before retrying and do not claim "
            "that the merge was undone."
        ) from error


def merged_before(
    root: Path,
    plan: Path | None,
    url: str,
    refused: NotOpen,
    verify: Callable[[Path, Path | None, str, str], Shipment],
) -> Shipment:
    """After the ready proof refused, prove a merge that landed at the head `ship ready` passed; else raise the refusal."""
    head = git(root, "rev-parse", "HEAD").strip()
    if not _landed_after(root, url, head, refused):
        raise refused
    record = record_for(str(root), int(url.rsplit("/", 1)[1])) or {}
    if record.get("result") != "passed" or record.get("head") != head:
        raise ShippingError(
            f"{noun(url)} was merged at {head}, but no passed ship ready "
            "is recorded for that head; prove it with ship --stage delivered"
        ) from refused
    return prove_merged(root, plan, url, verify)


def stage_proof(
    root: Path,
    plan: Path | None,
    url: str,
    stage: str,
    verify: Callable[[Path, Path | None, str, str], Shipment],
) -> tuple[Shipment, bool]:
    """The proof of a ship stage, and whether a merge run found its merge already landed."""
    proof = "ready" if stage in {"ready", "merge"} else "delivered"
    try:
        return verify(root, plan, url, proof), False
    except NotOpen as refused:
        if stage != "merge":
            raise
        return merged_before(root, plan, url, refused, verify), True
