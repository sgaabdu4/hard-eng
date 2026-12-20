"""How a stored review is named in output."""


def fresh_review(reviewer: str) -> str:
    return f"review by a fresh {reviewer} session"


def same_model_text(record: dict[str, str]) -> str:
    """The label of a result by a session of the same agent as the working one, with the model that ran it."""
    model = record.get("model")
    return f"same model: {model}" if model else "same model"


CARRIED_LABELS = {
    "hard-eng-update": "across a Hard Eng update",
    "plan-only": "across plan/docs-only commits",
    "disjoint-rebase": "across a disjoint rebase",
    "same-change-rebase": "across a rebase with nothing new to read",
}


def reviewed_by(record: dict[str, str]) -> str:
    """Who reviewed, for the line that shipping prints: a fresh session of the same agent and a session of the host harness are named as such."""
    reviewer, via = record["reviewer"], record.get("via")
    if source := record.get("carried_from"):
        label = CARRIED_LABELS.get(
            record.get("carried_reason", "hard-eng-update"),
            CARRIED_LABELS["hard-eng-update"],
        )
        carried = (
            f", carried across an equal tree from {source[:12]}"
            if record.get("carried_reason") == "equal-tree"
            else f", carried from {source[:12]} {label}"
        )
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


def announce(
    reviewer: str,
    revision: str,
    result: tuple[str, str],
    fresh: str,
    via: str = "",
    model: str = "",
) -> None:
    """Say who reviewed a revision, with what result and where the review is."""
    outcome, output = result
    label = (
        fresh_review(reviewer).capitalize()
        if fresh
        else f"Independent review by {reviewer}" + (f" in a {via}" if via else "")
    )
    print(f"{label} at {revision}: {outcome}")
    if fresh:
        print(f"Fresh {reviewer} session reviewed, because: {fresh}")
        print(f"Result label: {same_model_text({'model': model})}")
    print(f"Reviewer output: {output}")
