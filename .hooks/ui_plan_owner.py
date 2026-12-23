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
SURFACE_FORM = "put each route right after the surface kind, as in `Surface: Existing — /a, /b and /c, rendered by ...`"
DESTINATION_VERBS = tuple(
    "redirect redirects redirected redirecting link links linked linking navigate navigates goes".split()
)


def _names(line: str, name: str) -> bool:
    if name in line:
        return True
    written = _written_out(line) if "{" in line or "}" in line else line
    return name in written or any(
        (token.endswith("/") and name.startswith(token))
        or fnmatch.fnmatchcase(name, token)
        for token in PLAN_PATH_TOKEN.findall(written)
    )


def _written_out(line: str) -> str:
    """`line` with each brace form written out as its paths; a form that cannot be read is left out, so its folder is never named."""
    done, word, i = "", "", 0
    while i < len(line):
        if line[i] == "{" and (end := _brace_end(line, i)):
            word, i = word + line[i:end], end
            continue
        if line[i] == "`" or line[i].isspace():
            done, word = done + _brace_paths(word) + line[i], ""
        else:
            word += line[i]
        i += 1
    return done + _brace_paths(word)


def _brace_end(line: str, start: int) -> int:
    """The index after the `}` that closes the `{` at `start`, or 0 when none does before a backtick or the end."""
    depth = 0
    for i in range(start, len(line)):
        if line[i] == "`":
            break
        depth += (line[i] == "{") - (line[i] == "}")
        if not depth:
            return i + 1
    return 0


def _brace_paths(word: str) -> str:
    if "{" not in word and "}" not in word:
        return word
    head, _, rest = word.partition("{")
    body, closed, tail = rest.partition("}")
    parts = [part.strip() for part in body.split(",")]
    if not closed or "}" in head or "{" in body or len(parts) < 2:
        return ""
    if any(len(part.split()) != 1 for part in parts):
        return ""
    return " ".join(_brace_paths(head + part + tail) for part in parts)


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


def _surface_items(tail: str, parts: bool = False) -> list[str] | None:
    """The comma and "and" items of `tail`, or with `parts` its `;` parts: a `;` that a space, a `/`, a backtick or the end follows; never inside backticks."""
    items: list[str] = []
    start = i = 0
    while i < len(tail):
        if tail[i] == "`":
            if (end := tail.find("`", i + 1)) < 0:
                return None
            i = end + 1
            continue
        if parts:
            after = tail[i + 1 : i + 2]
            if tail[i] == ";" and (after in ("", "/", "`") or after.isspace()):
                items.append(tail[start:i])
                start = i = i + 1
                continue
        elif tail[i] == "," or tail[i].isspace():
            rest = tail[i + 1 :].lstrip()
            has_and = rest.startswith("and") and rest[3:4].isspace()
            if tail[i] == "," or has_and:
                items.append(tail[start:i])
                start = i = len(tail) - len(rest[3:].lstrip()) if has_and else i + 1
                continue
        i += 1
    return [*items, tail[start:]]


def surface_routes_or_problem(plan_text: str) -> tuple[list[str], str | None]:
    """The routes named on the plan's `Surface:` line, or a syntax refusal when a backtick is unclosed or a route item follows a `rendered by` part."""
    return section_routes(reference_section(plan_text))


def section_routes(section: str) -> tuple[list[str], str | None]:
    """The routes of the `Surface:` line of a ux_reference section, as `surface_routes_or_problem` reads them."""
    found = SURFACE_LINE.search(section)
    if not found:
        return [], None
    if (parts := _surface_items(found[1], parts=True)) is None:
        return (
            [],
            f"the plan's Surface line has an unclosed backtick: `{found[0]}`; close every backtick pair",
        )
    routes: list[str] = []
    described_texts: list[tuple[str, bool]] = []
    first_texts: list[str] = []
    read_before = seen = False
    for number, part in enumerate(parts):
        described = False
        for index, item in enumerate(_surface_items(part) or []):
            if not (text := item.strip()):
                continue
            own = described and not text.startswith("rendered by")
            described = described or text.startswith("rendered by")
            if not described:
                token = _route_token(text)
                newly = number > 0 and (index == 0 or read_before)
                if token.startswith("/") and not (newly and token in routes):
                    routes.append(token)
                lead, _, text = text.partition(" rendered by ")
                if seen:
                    described_texts.append((" ".join(lead.split()[1:]), False))
                else:
                    first_texts.append(lead)
            described_texts.append((text, own))
            seen = seen or "rendered by" in item
        read_before = read_before or described
    if problem := _first_problem(first_texts, routes, found[0]) or _unread_problem(
        described_texts, routes, found[0]
    ):
        return [], problem
    return routes, None


def _unread_problem(texts: list[tuple[str, bool]], routes: list[str], line: str) -> str:
    for text, own in texts:
        if unread := _unread_route(text, routes, own):
            return (
                f"the plan's Surface line names {unread} after a `rendered by` part, where it is not read: `{line}`; "
                f"{SURFACE_FORM}, "
                "or start its own part with `; `, as in `/a, rendered by A; /b, rendered by B`"
            )
    return ""


def _first_problem(items: list[str], routes: list[str], line: str) -> str:
    """The refusal for a route that an item before the first `rendered by` holds and the line does not read; a destination after `redirects to` and a `/` between two words are prose."""
    for item in items:
        words = item.split()
        for index, word in enumerate(words):
            destination = (
                index > 1
                and words[index - 1] == "to"
                and words[index - 2].lstrip("(`").lower() in DESTINATION_VERBS
            )
            separator = word == "/" and 0 < index < len(words) - 1
            if destination or separator or _route_token(word) in routes:
                continue
            if unread := _unread_route(word, routes, False):
                return (
                    f"the plan's Surface line names {unread} where it is not read: `{line}`; {SURFACE_FORM}; "
                    "a page that is only a destination follows a verb and `to`, as in `redirects to /login`"
                )
    return ""


def _unread_route(text: str, routes: list[str], own: bool) -> str:
    """The first word of a `rendered by` text that starts with `/`, has no dot in its last segment, as a file path has, and is not a route that the line reads; inside prose a parent of a read route is kept, but `/` is no parent, and the first word of an item of its own is a route."""
    for index, word in enumerate(text.split()):
        word = word.strip("`.,:;()")
        if not word.startswith("/") or "." in word.rpartition("/")[2] or word in routes:
            continue
        parent = word != "/" and any(
            route.startswith(word.rstrip("/") + "/") for route in routes
        )
        if not parent or (own and not index):
            return word
    return ""


def _route_token(text: str) -> str:
    if text[0] == "`":
        return (text[1:].partition("`")[0].strip().split(maxsplit=1) or [""])[0]
    token = text.split(maxsplit=1)[0].rstrip(".,:;")
    while token.endswith(")") and token.count(")") > token.count("("):
        token = token[:-1].rstrip(".,:;")
    return token
