"""Foreground waits in a shell command (HE-NO-FOREGROUND-POLL); loaded only when one is named."""

import re

INTERPRETER_WORD = (
    r"(?:^|[\s;&|(/])(?:(?:ba|z|s)?sh|python[\d.]*|perl|ruby|node)(?=\s|$)"
)
QUOTE_TEXT = r"""(?:"(?:[^"\\]|\\.)*"|'[^']*')"""
LOOP = re.compile(
    r"(?:^|[;&|({`]|\b(?:do|then|else)\s)\s*"
    r"(?:(while|until)\b|for\b(?:[ \t]+\w+[ \t]+in[ \t]+([^;\n]*))?)",
    re.MULTILINE,
)
SHELL_SLEEP = re.compile(r"\bsleep\s+(\d+(?:\.\d+)?)([smhd]?)\b")
HIDDEN_SLEEP = re.compile(
    r"\btime\.sleep\(\s*(\d+(?:\.\d+)?)|\bselect\(\s*undef\s*,\s*undef\s*,\s*undef\s*,\s*(\d+(?:\.\d+)?)"
)
INTERPRETER = re.compile(INTERPRETER_WORD)
QUOTE = re.compile(QUOTE_TEXT)
HEREDOC = re.compile(
    r"^([^\n]*?)<<-?\s*(['\"]?)(\w+)\2([^\n]*)\n(.*?)^\s*\3$", re.MULTILINE | re.DOTALL
)
COMMENT_OR_QUOTE = re.compile(
    r"(?:^|(?<=\s))#[^\n]*"
    rf"|((?:{INTERPRETER_WORD}[^;&|\n'\"]*?\s-\w*[ce]"
    r"|(?:^|[\s;&|(])(?:ssh|eval)\b[^;&|\n'\"]*?)\s+)?"
    rf"({QUOTE_TEXT})",
    re.MULTILINE,
)
UNIT = {"": 1, "s": 1, "m": 60, "h": 3600, "d": 86400}


def shell_text(found: re.Match[str]) -> str:
    quote = found[2]
    if quote is None:
        return ""
    runs = found[1] or (quote[0] == '"' and ("$(" in quote or "`" in quote))
    return f"\n{quote[1:-1]}\n" if runs else " "


def run_text(command: str) -> str:
    """The text a shell or interpreter runs: no comments, quoted data or unrun heredoc bodies."""
    bodies: list[str] = []

    def heredoc(doc: re.Match[str]) -> str:
        head = doc[1] + doc[4]
        if INTERPRETER.search(QUOTE.sub("", head)):
            bodies.append(doc[5])
        return head

    text = COMMENT_OR_QUOTE.sub(shell_text, HEREDOC.sub(heredoc, command))
    return "\n".join([text, *bodies])


def rounds(loop: re.Match[str]) -> float:
    """How often a loop runs: no known end for `while`, `until` and a `for` loop over a list the shell builds; else the size of its word list, `seq` range or brace range."""
    words = loop[2]
    if loop[1] or words is None:
        return float("inf")
    parts = words.replace("$(", " ").replace(")", " ").split()
    numbers = [int(part) for part in parts[1:] if part.isdigit()]
    if parts[:1] == ["seq"] and 1 <= len(numbers) == len(parts) - 1 <= 3:
        return max(numbers[-1] - (numbers[0] if len(numbers) > 1 else 1) + 1, 0)
    ends = words.strip()[1:-1].split("..")
    if words.strip()[:1] == "{" and len(ends) == 2 and all(e.isdigit() for e in ends):
        return abs(int(ends[1]) - int(ends[0])) + 1
    return float("inf") if any(mark in words for mark in "$`*?[{") else len(parts)


def polls(command: str) -> bool:
    text = run_text(command)
    waits = [float(value) * UNIT[unit] for value, unit in SHELL_SLEEP.findall(text)]
    waits += [float(a or b) for a, b in HIDDEN_SLEEP.findall(text)]
    longest = max(waits, default=0)
    looped = longest >= 1 and any(
        rounds(loop) * longest >= 30 for loop in LOOP.finditer(text)
    )
    return looped or sum(waits) >= 30
