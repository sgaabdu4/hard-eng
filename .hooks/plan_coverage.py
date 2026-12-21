"""HE-SOURCE-COVERAGE: the form of a plan's Sources + coverage section; it proves no truth."""

import re
from collections.abc import Callable
from pathlib import Path

import plans
from plan_runs import PERSON_QUOTE, skip_cases
from source_scan import split_outside

SECTION = "Sources + coverage"
STATUSES = ("In scope", "Later", "Proposal", "Open")
DECIDERS = ("user", "client")
OWNER_FORMS = (
    "For a choice by the task owner or coordinator, write a `Proposal` row that "
    "ends `; yes — user|client, <place of the standing authority>`, or `Later — "
    'coordinator — Authority: "<quote>" (<place>)` when AGENTS.md, '
    "AGENTS.override.md or docs/adr/*.md holds the quote"
)
FORMS = (
    "`- <item>: In scope — <exact words from the Acceptance + steps line that "
    "names and proves it>`, `- <item>: Later — user|client, <place of the "
    "decision>`, `- <item>: Proposal — <your own rule, limit or exclusion>; yes — "
    "user|client, <place of the answer>` or `- <item>: Open — <question for the "
    f"client or the user>`. {OWNER_FORMS}"
)
ROWS = (
    "one row for each person or role, team, screen, rule and requested outcome "
    f"that the sources name: {FORMS}"
)
ASK = "The plan is not Ready before the answer"
PAUSE = "in Blockers, and set the plan to Draft with `Handoff: Clarification`"
NO_READER = ("pending", "n/a", "none")
AUTHORITY = ' — Authority: "([^"\n]{3,})" \\(([^()\n]+)\\)'
BY_COORDINATOR, LATER = "excluded by the coordinator", ": Later — coordinator"
COORDINATOR_FORMS = {
    marker: re.compile(re.escape(marker) + AUTHORITY)
    for marker in (BY_COORDINATOR, LATER)
}
STANDING_RECORDS = ("AGENTS.md", "AGENTS.override.md", "docs/adr/*.md")
LINES = {
    "Sources": (
        "each source the user gave, separated by `;`, each with the words `read "
        "in full`, or `N/A — reason` when the request is the only source"
    ),
    "Reviewer": (
        "what a second reader found after it read only the sources and the plan, "
        "or `N/A — reason` for one small source"
    ),
    "Deliverables": (
        "each thing that you make for the client outside the repository, or `None`"
    ),
}


def decided(text: str) -> bool:
    who, _, place = text.partition(",")
    name, _, note = who.strip().lower().partition(" ")
    named = not note or (note.startswith("(") and note.endswith(")"))
    return name in DECIDERS and named and bool(place.strip())


def asked(blockers: str, text: str) -> bool:
    words = text.lower().strip("`?. ")
    return bool(words) and words in blockers


def row_status(row: str) -> tuple[int, str]:
    marks = [(row.find(f": {status} — "), status) for status in STATUSES]
    return min((mark for mark in marks if mark[0] > 0), default=(0, ""))


def row_error(row: str, acceptance: list[str], blockers: str) -> str | None:
    at, status = row_status(row)
    rest = row[at + len(status) + 5 :].strip()
    name = f"row '{row[:60]}'"
    if not status:
        return f"{name} has no status; give this row one of these forms: {FORMS}"
    if status == "In scope":
        words = rest.strip("`")
        if not words or not any(words in line for line in acceptance):
            return (
                f"{name} points to no acceptance line; after `In scope — ` copy "
                "exact words from the Acceptance + steps line that names this item "
                "and proves it"
            )
    elif status == "Later" and not (decided(rest) or LATER in row):
        return (
            f"{name} names no decider; after `Later — ` write `client`, or `user` "
            "when the work is for the user, then a comma and the place of the "
            "decision. A name can follow the word in brackets: `client (head "
            "teacher), call minute 18`. Your own exclusion is a "
            f"`Proposal` row, never a decision of the client. {OWNER_FORMS}"
        )
    elif status == "Open" and not asked(blockers, rest):
        return (
            f"{name} is an open question. Set `Status: Draft` and `Handoff: "
            "Clarification`, copy the question of this row into Blockers and "
            f"ask the user. {ASK}"
        )
    elif status == "Proposal":
        proposal, mark, answer = rest.rpartition("; yes — ")
        answered = mark and proposal.strip() and decided(answer)
        if not answered and not asked(blockers, proposal or rest):
            return (
                f"{name} is a proposal with no answer. Set `Status: Draft` and "
                "`Handoff: Approval` (`Clarification` while an `Open` row "
                "waits), copy the proposal of this row into Blockers as a "
                f"question and ask the user. {ASK}. After a yes, add `; yes — "
                "user|client, <place of the answer>`"
            )
    return None


def records_yes(sections: dict[str, str], name: str) -> bool:
    """A `Proposal` row that names `name` and holds a person's yes."""
    for line in sections.get(SECTION, "").splitlines():
        row = line.strip()
        at, status = row_status(row)
        if row.startswith(("- ", "* ", "+ ")) and status == "Proposal":
            proposal, mark, answer = row[at + len(status) + 5 :].rpartition("; yes — ")
            if (
                mark
                and proposal.strip()
                and decided(answer)
                and name in row[:at] + proposal
            ):
                return True
    return False


EDIT_REFUSAL = (
    "HE-UI-SOURCE: this change edits DESIGN.md, the source of the fonts, colours and sizes of the screens. "
    "Drop the edit when it changes no token, value or rule: labels and screen text live in the code. "
    "Or use a value that DESIGN.md already holds. "
    "Or ask the person, then record their yes in a row of Sources + coverage in a plan of this branch: "
    "`- <item>: Proposal — <the change to DESIGN.md>; yes — user, <place of the answer>`"
)


def edit_refusals(root: Path, changed: set[str]) -> list[str]:
    """The refusal of a change to DESIGN.md in a project whose token rules read it (one that lists `ui_paths`), unless a plan changed in the same branch records the person's yes; a push judges the range since the last push, so the plans are read over the whole branch."""
    from gate_config import changed_files
    from shipping import ShippingError, load_policy

    try:
        policy = load_policy(root, required=False)
    except ShippingError:
        return []
    if policy is None or not policy["ui_paths"]:
        return []
    point = plans.default_branch_point(root)
    for name in sorted(changed | ((point and changed_files(root, point)) or set())):
        path = root / name
        if plans.is_plan_path(Path(name)) and path.is_file():
            sections, _ = plans._parse_sections(
                path.read_text(errors="replace"), allow_placeholders=True
            )
            if records_yes(sections, "DESIGN.md"):
                return []
    return [EDIT_REFUSAL]


def standing_words(plan: Path) -> str:
    """The person's standing words that the project records: its agent rules and its decision records."""
    root = next(
        (folder for folder in plan.resolve().parents if (folder / ".git").exists()),
        plan.parent,
    )
    files = [path for form in STANDING_RECORDS for path in sorted(root.glob(form))]
    return " ".join(
        " ".join(path.read_text(errors="replace").split()) for path in files
    )


def coordinator_errors(
    entries: list[str], rows: list[str], plan: Path | None
) -> list[str]:
    """A part that the coordinator excluded or put off cites the person's standing words that allow it, as the project records them."""
    if plan is None:
        return []
    cited = [(text, BY_COORDINATOR) for text in entries if BY_COORDINATOR in text]
    cited += [(text, LATER) for text in rows if LATER in text]
    for text, marker in cited:
        found = COORDINATOR_FORMS[marker].search(text)
        if found is None:
            problem = (
                f"names the coordinator; write `{marker.strip(': ')} — Authority: "
                '"<the person\'s standing words, quoted>" (<place>)`'
            )
        elif " ".join(found[1].split()) not in standing_words(plan):
            problem = (
                "quotes words that no record of the person's standing words holds; "
                "copy the words exactly from AGENTS.md, AGENTS.override.md or a "
                "decision record in docs/adr/"
            )
        else:
            continue
        return [f"`{text[:80]}` {problem}"]
    return []


ISSUE_REFERENCE = re.compile(r"(?<![^\s\[(*_`])#([0-9]+)(?![^\s.,;:!?\])*_`])")
SOURCE_START = re.compile(
    r"\[[^\[\]\n]*\]\(|https?://|/(?:issues|pull)/[0-9]+(?![^/#\s.,;:!?\])*_`])"
    f"|{ISSUE_REFERENCE.pattern}"
)
ISSUE_PATH = re.compile(r"/(?:issues|pull)/([0-9]+)(?:/|$)")


def target_end(text: str, start: int, bare: bool) -> int:
    depth = 0
    for index in range(start, len(text)):
        char = text[index]
        if char == "(":
            depth += 1
        elif char == ")":
            if not depth:
                return index
            depth -= 1
        elif bare and (
            char.isspace()
            or char in '<>]"`'
            or text.startswith((",http://", ",https://"), index)
        ):
            return index
        elif char == "\n":
            break
    return len(text)


def link_target(text: str, match: re.Match[str]) -> tuple[str, int]:
    if match[0].startswith("["):
        end = target_end(text, match.end(), False)
        if end == len(text):
            return "", match.end()
        return text[match.end() : end], end + 1
    start = match.start()
    end = target_end(text, match.end(), True)
    target = text[start:end].rstrip(".,;:!?")
    for mark in ("**", "__", "*", "_"):
        if text.endswith(mark, 0, start):
            target = target.removesuffix(mark)
            break
    return target, end


def link_sources(opening: str, target: str) -> set[tuple[str, str]]:
    numbers = ISSUE_REFERENCE.findall(opening) if opening.startswith("[") else []
    path = target.partition("#")[0].partition("?")[0]
    if path.startswith(("http://", "https://")):
        path = "/" + path.partition("://")[2].partition("/")[2]
    if issue := ISSUE_PATH.search(path):
        numbers.append(issue[1])
    return {("issue", number) for number in numbers} or {("link", target)}


def several_sources(text: str) -> bool:
    if "#" not in text and "/" not in text and "](" not in text:
        return False
    sources: set[tuple[str, str]] = set()
    pos = 0
    while match := SOURCE_START.search(text, pos):
        if number := match[1]:
            sources.add(("issue", number))
            pos = match.end()
        else:
            target, pos = link_target(text, match)
            if target:
                sources.update(link_sources(match[0], target))
        if len(sources) > 1:
            return True
    return False


def request_only_errors(acceptance: str, rows: list[str]) -> list[str]:
    problems = []
    if several_sources("\n".join([acceptance, *rows])):
        problems.append("the request is not the only source")
    if rows:
        problems.append(
            "`Sources: N/A` holds no rows; delete the rows, or name each "
            "source on the `Sources:` line"
        )
    return problems


def form_errors(sections: dict[str, str], plan: Path | None = None) -> list[str]:
    part = sections.get(SECTION, "")
    lines = [line.strip() for line in part.splitlines()]
    found = {
        name: [
            line[len(name) + 1 :].strip()
            for line in lines
            if line.startswith(f"{name}:")
        ]
        for name in LINES
    }
    sources = found["Sources"]
    rows = [line[2:].strip() for line in lines if line.startswith(("- ", "* ", "+ "))]
    if not part.strip():
        return [
            (
                f"plan needs one '## {SECTION}' section. The request is the only "
                "source: write `Sources: N/A — reason`, with no `Reviewer:` line "
                "and no rows. Else write a "
                "`Sources:` line with each source the user gave and the words "
                "`read in full`, a `Reviewer:` line, a `Deliverables:` line, then "
                f"{ROWS}"
            )
        ]
    if len(sources) == 1 and sources[0].startswith("N/A — "):
        return request_only_errors(sections.get("Acceptance + steps", ""), rows)
    missing_lines = [
        f"needs one '{name}:' line: {wanted}"
        for name, wanted in LINES.items()
        if len(found[name]) != 1 or not found[name][0]
    ]
    if missing_lines:
        return missing_lines
    entries = [entry.strip() for entry in split_outside(sources[0]) if entry.strip()]
    unread = [entry for entry in entries if not read_state(entry)]
    problems: list[str] = []
    if any(several_sources(entry) for entry in entries):
        problems.append("separate the sources with `;`")
    if unread:
        problems.append(
            f"source '{unread[0][:60]}' is not read in full; read the parts that you have not read, and change "
            "the entry to `<the source>, read in full`. If you cannot read a part, name that part in "
            f"this entry and {PAUSE}. After the user excludes it in this session, add "
            "`excluded by the user, \"<the person's own sentence that excludes "
            'it>"` to this entry'
        )
    unquoted = [
        entry
        for entry in entries
        if "excluded by the user" in entry and not PERSON_QUOTE.search(entry)
    ]
    if unquoted:
        problems.append(
            f"the source entry `{unquoted[0]}` says that the user excluded a "
            f"part, but it quotes none of the person's words:{skip_cases('source')}"
        )
    problems += coordinator_errors(entries, rows, plan)
    reviewer = found["Reviewer"][0].lower()
    if reviewer.startswith(NO_READER if len(entries) > 1 else "pending"):
        problems.append(
            "the second reader has not run; a second reader is required for "
            "more than one source and for one large source. Start a "
            "reader, give it only the sources and the plan, repair what it "
            "finds and write its result on the 'Reviewer:' line. No reader "
            f"can start: set `Reviewer: Pending` and write that {PAUSE}"
        )
    if not rows:
        return [*problems, f"needs {ROWS}"]
    decisions = "\n" + sections.get("Decisions + authorization", "")
    block = decisions.partition("\nBlockers:")[2].partition("\nHandoff:")[0]
    label = block.partition("\n")[0].strip()
    blockers = "" if not label or plans.no_blockers(label) else block.lower()
    acceptance = sections.get("Acceptance + steps", "").splitlines()
    return problems + [
        error for row in rows if (error := row_error(row, acceptance, blockers))
    ]


def read_state(entry: str) -> bool:
    full = "read in full" in entry and "not read in full" not in entry
    return full or "excluded by the user" in entry or BY_COORDINATOR in entry


def coverage_errors(
    sections: dict[str, str],
    legacy: bool,
    age: Callable[[], bool] | None,
    plan: Path | None = None,
) -> list[str]:
    """A Complete plan from before the rule stays valid: an unchanged one, and one last edited before the installed update."""
    errors: list[str] = [] if legacy else form_errors(sections, plan)
    if errors and age is not None and not age():
        return []
    return [f"{SECTION}: {error} (HE-SOURCE-COVERAGE)" for error in errors]
