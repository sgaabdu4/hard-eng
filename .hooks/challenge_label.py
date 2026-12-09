"""How a stored review is named in output, and whether it counts for its own run only."""

from collections.abc import Callable
from pathlib import Path

from change_size import size_verdict


def fresh_review(reviewer: str) -> str:
    return f"review by a fresh {reviewer} session"


def same_model_text(record: dict[str, str]) -> str:
    """The label of a result by a session of the same agent as the working one, with the model that ran it."""
    model = record.get("model")
    return f"same model: {model}" if model else "same model"


def counts_once_in(root: Path) -> Callable[[dict[str, str]], bool]:
    """Tells for each result whether it counts for its own run only: a same-model result on a change over the small-change size; the size is measured once, at the first same-model result."""
    big: list[bool] = []

    def counts(record: dict[str, str]) -> bool:
        if not record.get("fresh"):
            return False
        if not big:
            big.append(not size_verdict(root)[0])
        return big[0]

    return counts


def counts_once(root: Path, record: dict[str, str]) -> bool:
    return counts_once_in(root)(record)


CARRIED_LABELS = {
    "hard-eng-update": "across a Hard Eng update",
    "plan-only": "across plan/docs-only commits",
    "disjoint-rebase": "across a disjoint rebase",
}


def reviewed_by(record: dict[str, str]) -> str:
    """Who reviewed, for the line that shipping prints: a fresh session of the same agent and a session of the host harness are named as such."""
    reviewer, via = record["reviewer"], record.get("via")
    if source := record.get("carried_from"):
        label = CARRIED_LABELS.get(
            record.get("carried_reason", "hard-eng-update"),
            CARRIED_LABELS["hard-eng-update"],
        )
        carried = f", carried from {source[:12]} {label}"
    elif settled := record.get("settled_from"):
        carried = f", settled in code from {settled[:12]}"
    else:
        carried = ""
    if not (fresh := record.get("fresh")):
        return (
            f"Independent review by {reviewer}"
            + (f" in a {via}" if via else "")
            + carried
        )
    why = fresh if via else f"other agents failed: {fresh}"
    return f"{fresh_review(reviewer).capitalize()} ({why}; {same_model_text(record)}){carried}"
