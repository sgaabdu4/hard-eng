"""Which changed plan answers for the screen files of a change: the plan whose text names them."""

import fnmatch
import re
from collections.abc import Mapping

from plans import CHECKBOX_LABEL
from ui_proof import reference_problem

PLAN_PATH_TOKEN = re.compile(
    r"[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_.*-]+)+/?|[A-Za-z0-9_.-]+/"
)
SCOPE_FIELDS = ("Owners:", "Surface:", "Controls:")


def _names(line: str, name: str) -> bool:
    return name in line or any(
        (token.endswith("/") and name.startswith(token))
        or fnmatch.fnmatchcase(name, token)
        for token in PLAN_PATH_TOKEN.findall(line)
    )


def owner_lines(text: str, visible: list[str]) -> dict[str, str]:
    """Each visible file that the plan names on a scope line (`Owners:`, `Surface:`, `Controls:` or a checkbox row in `## Acceptance + steps`), by path, by folder or by glob, with that line; prose such as a non-goal names no file."""
    from rule_files import prose_lines

    lines: list[str] = []
    in_acceptance = False
    for _, line in prose_lines(text):
        if line.startswith("## "):
            in_acceptance = line[3:].strip() == "Acceptance + steps"
        elif line.startswith(SCOPE_FIELDS) or (
            in_acceptance and CHECKBOX_LABEL.match(line)
        ):
            lines.append(line)
    return {
        name: line
        for name in visible
        if (line := next((line for line in lines if _names(line, name)), ""))
    }


ONE_PLAN = "the one plan that this change judges, so it answers for every changed file of the branch"
OWNER_PLAN = "which is judged on these files because it names them on {lines}"
NO_OWNER = (
    "(no plan of this change names these files, and each other plan fails on them too)"
)


def plans_reference_problem(
    plans: Mapping[str, str],
    visible: list[str],
    body: str = "",
    unchanged_note: bool = False,
) -> str | None:
    """The reference problem of the changed plans (path to text) on a visible change: with several plans, each plan that names a visible file is judged on those files, and otherwise one plan that fits all of them is enough. The problem names the plan that it judged and says why that plan answers for the files."""
    for plan, text in plans.items():
        if len(plans) == 1:
            owned, why = visible, f" in {plan}, {ONE_PLAN}"
        else:
            lines = owner_lines(text, visible)
            owned = list(lines)
            named = " and ".join(f"`{line}`" for line in dict.fromkeys(lines.values()))
            why = f" in {plan}, {OWNER_PLAN.format(lines=named)}"
        if (len(plans) == 1 or owned) and (
            problem := reference_problem(
                text, owned or visible, body, unchanged_note, why
            )
        ):
            return problem
    problems = [
        reference_problem(text, visible, body, unchanged_note, f" in {plan} {NO_OWNER}")
        for plan, text in plans.items()
    ]
    return None if None in problems or not problems else problems[0]
