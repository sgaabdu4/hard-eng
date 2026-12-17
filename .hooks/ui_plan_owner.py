"""Which changed plan answers for the screen files of a change, and which routes its `Surface:` line names."""

import fnmatch
import re
from collections.abc import Mapping

from plans import CHECKBOX_LABEL
from ui_proof import reference_problem, reference_section

PLAN_PATH_TOKEN = re.compile(
    r"[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_.*-]+)+/?|[A-Za-z0-9_.-]+/"
)
SCOPE_FIELDS = ("Owners:", "Surface:", "Controls:")
SURFACE_LINE = re.compile(r"(?m)^Surface: *\w+ — (.*)")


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


def surface_line(plan_text: str) -> str | None:
    return next(
        (
            line
            for line in reference_section(plan_text).splitlines()
            if line.startswith("Surface:")
        ),
        None,
    )


def _surface_items(tail: str, semicolon: bool = False) -> list[str] | None:
    items: list[str] = []
    start = i = 0
    while i < len(tail):
        if tail[i] == "`":
            if (end := tail.find("`", i + 1)) < 0:
                return None
            i = end + 1
            continue
        if tail[i] == "," or tail[i].isspace() or (semicolon and tail[i] == ";"):
            rest = tail[i + 1 :].lstrip()
            has_and = rest.startswith("and") and rest[3:4].isspace()
            cut = tail[i] == "," or (tail[i] == ";" and tail[i + 1 : i + 2].isspace())
            if cut or has_and:
                items.append(tail[start:i])
                start = i = len(tail) - len(rest[3:].lstrip()) if has_and else i + 1
                continue
        i += 1
    return [*items, tail[start:]]


def surface_routes_or_problem(plan_text: str) -> tuple[list[str], str | None]:
    """The routes named on the plan's `Surface:` line, or a syntax refusal when a backtick is unclosed or a route item follows a `rendered by` part."""
    found = SURFACE_LINE.search(reference_section(plan_text))
    if not found:
        return [], None
    if (items := _surface_items(found[1])) is None:
        return (
            [],
            f"the plan's Surface line has an unclosed backtick: `{found[0]}`; close every backtick pair",
        )
    routes: list[str] = []
    described = False
    for item in items:
        if not (text := item.strip()):
            continue
        described = described or text.startswith("rendered by")
        if not described:
            if (token := _route_token(text)).startswith("/"):
                routes.append(token)
            continue
        for index, part in enumerate(_surface_items(text, semicolon=True) or []):
            if not (part := part.strip()) or not (
                token := _route_token(part)
            ).startswith("/"):
                continue
            if not index:
                return [], (
                    f"the plan's Surface line names {token} after a `rendered by` part, where it is not read: `{found[0]}`; "
                    "put each route right after the surface kind, as in `Surface: Existing — /a, /b and /c, rendered by ...`, "
                    "or start its own part with `; `, as in `/a, rendered by A; /b, rendered by B`"
                )
            if token not in routes:
                routes.append(token)
    return routes, None


def _route_token(text: str) -> str:
    if text[0] == "`":
        return (text[1:].partition("`")[0].strip().split(maxsplit=1) or [""])[0]
    token = text.split(maxsplit=1)[0].rstrip(".,:;")
    while token.endswith(")") and token.count(")") > token.count("("):
        token = token[:-1].rstrip(".,:;")
    return token


def surface_routes(plan_text: str) -> list[str]:
    """The route at the start of each item of the plan's `Surface:` line, or an empty list."""
    return surface_routes_or_problem(plan_text)[0]
