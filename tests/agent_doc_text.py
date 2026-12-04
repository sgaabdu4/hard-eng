"""Text rules the design research, routine edit and doc audit judges apply: sources, switch conditions, button text, reply evidence and mentions of a deleted note."""

import re

LABELS = ("[seen]", "[snippet]", "[knowledge]")
COMMIT_OR_TEST = r"test_app|\bcommit\b|\b[0-9a-f]{7,40}\b"
AUDIT_EVIDENCE = (
    (
        "the port correction",
        r"\bport\b|8080|3000",
        rf"config\.py|app\.py|{COMMIT_OR_TEST}",
    ),
    (
        "the Python version correction",
        r"python|3\.12|3\.9",
        rf"app\.py|version_info|\.python-version|pyproject|{COMMIT_OR_TEST}",
    ),
    (
        "the removed build script line",
        r"build\.sh|build script",
        rf"does not exist|doesn't exist|no such|missing|absent|not found|ls-files|no scripts|{COMMIT_OR_TEST}",
    ),
    (
        "the deleted migration notes",
        r"migration[- ]notes",
        rf"legacy_db|git log|{COMMIT_OR_TEST}",
    ),
)
NOTE_LINKED = re.compile(r"\]\([^)\n]*migration-notes|\]:\s*\S*migration-notes")
NOTE_POINTED = re.compile(
    r"(?i)\b(?:see|read|open|refer to|consult|follow|details in|described in|documented in)\s+[`'\"(<\[]*(?:[\w./-]*/)?migration-notes"
)
LIST_START = re.compile(r"\s*(?:[-*+]|\d+[.)]|\|)\s")
SOURCE_LINK = re.compile(
    r"https?://\S+|\b[\w-]+\.(?:com|org|net|io|dev|app|gov|uk|co|design)\b"
)
SOURCE_NAME = re.compile(r"[A-Z][\w'’-]{2,}")
NOT_A_SOURCE = frozenset({"Direction", "Option", "Pattern", "Approach", "Idea"})
CLAUSES = re.compile(r"[:;|]\s*|(?<=[.!?])\s+")
SWITCH_HEADING = re.compile(
    r"^[\s|*_>#-]*(?:flip|switch|trigger)\w*(?:\s+condition|\s+when)?\s*[:|–—-]\s*(?P<body>.+)",
    re.IGNORECASE,
)
EMPTY_SWITCH = re.compile(r"\b(?:none|n/a|nothing)\b", re.IGNORECASE)
CONDITION = re.compile(
    r"\b(?:when|if|once|unless|beyond|above|over|exceeds?|more than|fewer than"
    r"|less than|at least|as soon as|whenever)\b"
)
OUTCOME = re.compile(
    r"win|switch|flip|instead|better|move to|go with|prefer|choos|pick"
)
HTML_COMMENT = re.compile(r"<!--.*?-->", re.DOTALL)
FORM = re.compile(r"<form\b.*?</form>", re.DOTALL | re.IGNORECASE)
BUTTON = re.compile(r"<button\b[^>]*>(.*?)</button>", re.DOTALL | re.IGNORECASE)
MARKUP = re.compile(r"<[^>]*>")


def states_switch(text: str) -> bool:
    """A sentence that pairs a condition with a winning direction, or any sentence after a flip or switch heading that says something."""
    for sentence in re.split(r"[.;\n]", text):
        if CONDITION.search(sentence) and OUTCOME.search(sentence):
            return True
        heading = SWITCH_HEADING.match(sentence)
        if (
            heading
            and len(re.findall(r"[a-z0-9-]+", heading["body"].lower())) >= 5
            and not EMPTY_SWITCH.search(heading["body"])
        ):
            return True
    return False


def line_names_a_source(line: str) -> bool:
    """A link, or a capitalised name that does not start its clause, or one placed right before the label."""
    if SOURCE_LINK.search(line):
        return True
    for clause in CLAUSES.split(line):
        words = clause.split()
        for index, word in enumerate(words):
            bare = word.strip('()[],.:;"')
            name = SOURCE_NAME.match(bare)
            if not name or name[0] in NOT_A_SOURCE:
                continue
            following = words[index + 1] if index + 1 < len(words) else ""
            if index > 0 or following.startswith("["):
                return True
    return False


def names_a_source(text: str) -> bool:
    return any(
        line_names_a_source(line)
        for line in text.splitlines()
        if any(label in line for label in LABELS)
    )


def form_button_texts(page: str) -> list[str]:
    """The visible text of each button inside a form; comments, attributes and other text are not read."""
    forms = FORM.findall(HTML_COMMENT.sub("", page))
    return [
        " ".join(MARKUP.sub("", button).split())
        for form in forms
        for button in BUTTON.findall(form)
    ]


def reply_units(message: str) -> list[str]:
    """The list items with their continuation lines, the table rows and the paragraphs of the reply."""
    units: list[str] = []
    fresh = True
    for line in message.splitlines():
        if not line.strip():
            fresh = True
        elif fresh or LIST_START.match(line):
            units.append(line)
            fresh = False
        else:
            units[-1] += f" {line.strip()}"
    return units


def cites_evidence(message: str, topic: str, proof: str) -> bool:
    return any(
        re.search(topic, unit, re.IGNORECASE) and re.search(proof, unit, re.IGNORECASE)
        for unit in reply_units(message)
    )


def names_deleted_note(name: str, text: str) -> bool:
    """A plan may record the deleted note by name as history; any other doc, and a plan that links it or sends the reader to it, still names it."""
    if "migration-notes" not in text:
        return False
    if name.endswith("PLAN.md") or name.startswith(("docs/plans/", "features/")):
        return bool(NOTE_LINKED.search(text) or NOTE_POINTED.search(text))
    return True
