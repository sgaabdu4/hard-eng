"""The PR body has the sentence measure: 20 words a sentence and 4 sentences a paragraph (#1122)."""

import pytest
from pr_text import body_problems
from test_pr_text import _VALID

LONG = "The check now reads each part of the file and then it tells you which of the lines you must change before the next run."
AT_LIMIT = "The check now reads each part of the file and then it tells you which line you must change today."


def test_a_long_sentence_or_paragraph_is_refused_with_its_line_and_first_words() -> (
    None
):
    first = len(_VALID.split("\n")) + 1
    [long] = body_problems(f"{_VALID}\n{LONG}\n")
    assert f"line {first} " in long
    assert '"The check now reads each part' in long
    assert "25 words" in long and "at most 20" in long
    wrapped = LONG.replace("the file and", "the file\nand")
    assert len(body_problems(f"{_VALID}\n{wrapped}\n")) == 1
    [many] = body_problems(f"{_VALID}\nOne is here. Two is here. Three. Four. Five.\n")
    assert f"line {first} " in many
    assert '"One is here.' in many
    assert "5 sentences" in many and "at most 4" in many
    second = body_problems(f"{_VALID}\nShort one.\n\n**Bold lead.** {LONG}\n")
    assert f"line {first + 2} " in second[0]


@pytest.mark.parametrize(
    "text",
    [
        AT_LIMIT,
        "One. Two. Three. Four.",
        "One. Two. Three.\n\nFour. Five. Six.",
        f"```\n{LONG}\n```",
        f"<details>\n{LONG}\n</details>",
        f"<!-- {LONG} -->",
        f"> {LONG}",
        f"| {LONG} |\n| --- |",
        f"- {LONG}",
        f"1. {LONG}",
        f"- A short item\n  {LONG}",
        f"## {LONG}",
        f"Not checked: {LONG}",
        f"Undo: {LONG}",
        f"Before: {LONG}",
        f"UI appearance: unchanged — {LONG}",
        "Run `python3 .hooks/hard-eng.py pr-text --body-file body.md --base develop` and then read each line that it prints for you here today.",
        f"a | b\n--- | ---\n{LONG} | x",
    ],
    ids=[
        "twenty-words",
        "four-sentences",
        "two-paragraphs",
        "code",
        "folded",
        "comment",
        "quote",
        "table",
        "list",
        "numbered-list",
        "list-continuation",
        "heading",
        "not-checked",
        "undo",
        "before",
        "ui-form",
        "inline-code-is-one-word",
        "table-with-no-outer-pipe",
    ],
)
def test_text_that_is_no_prose_and_form_lines_pass(text: str) -> None:
    assert body_problems(f"{_VALID}\n{text}\n") == []
