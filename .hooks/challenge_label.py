"""How a stored review and repair advice are shown."""

FIX_RULES = (
    "Verify each finding against source first. Check reachability, broken rules and unneeded parts. "
    "In a repair round, fix or decline only the listed `must fix` points and remove dead code. "
    "No new behaviour, no fix of a base fault, no rebase onto an unmerged branch. "
    "`must fix` needs a fix or a decline; a `worth fixing` point does not block. Record it after merge. "
    "Name the mistake and fix every place in the change that has it, once in shared code if possible. "
    "Keep fixes minimal: a check in the faulty code and a test are fine, and a new mode, option, "
    "fallback or stored state is not. If a fix needs one, or the part is unneeded, remove the part "
    "or ask the user. If you cannot tell whether the outcome needs a part, keep it and ask. "
    "Trace failing and normal cases through changed functions and callers. "
    "For disproved points, cases outside a heuristic's documented scope or user refusals, add "
    "`Review declined: <file:line> <finding> :: <reason>` to a changed plan, with every file:line "
    "of the finding before the `::`. For an owner's choice, add `Decision: <choice> — <the owner's "
    "words and a date>` to ux_reference instead. It answers a finding citing that plan line."
)
ROUNDS = "This change has had {count} review rounds with findings. "
GENERAL = (
    "Before one more fix round, ask of each real finding: does the intended outcome "
    "need the part that holds the fault? Yes: fix the fault as usual. No: remove "
    "the part or ask the user, and add no more code to it."
)
REPEATED = (
    "Stop case repairs in {files}. Name the one cause. "
    'Write one closed rule for the whole input family, with "every other case exactly as the base". '
    "List the counterexamples. Prove the rule with one generated table "
    "using expected values from a run on the base branch, or remove the added part."
)
MOVE_LIMIT = "Limit: a fault that moved to another file is not seen."


def repair_advice(count: int, repeated: set[str], origins: object) -> None:
    if isinstance(origins, dict):
        later = (
            f"{origins['repair']} made by a repair, {origins['join']} made by a join, "
            if "repair" in origins
            else ""
        )
        print(
            f"Placed must fix: {later}{origins['first_change']} first change, {origins['base']} base."
        )
    else:
        print("Placed must fix: Git could not determine origins.")
    print(FIX_RULES)
    if count >= 2:
        advice = (
            REPEATED.format(files=", ".join(sorted(repeated))) if repeated else GENERAL
        )
        print(ROUNDS.format(count=count) + advice + " " + MOVE_LIMIT)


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
