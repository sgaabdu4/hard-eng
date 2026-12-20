"""In a design-delta read, a quote of an added or changed line in the opening words of a Fail line is the design's words, never the reviewer's own claim, under every rule; the item text is checked in full, as on develop."""

import hashlib
import shutil
from pathlib import Path

import pytest
from conftest import commit, git
from test_look import (
    SOURCE,
    good_answer,
    install_agent,
    look_project,
    make_images,
    prompt_text,
    run_look,
)
from test_look_design_delta import (
    DELTA,
    DELTA_NOTE,
    PLACE,
    add_line,
    answer,
    captured,
    clean_round,
    designed,
    fail_line,
    item,
    next_round,
    not_counted,
)

project = pytest.fixture(look_project)


def opening(quote: str, element: str, note: str = "looks off", frame: int = 1) -> str:
    return f'"{quote}": image-{frame}.png: {element} [judgement] {note}'


def delta_round(
    tmp_path: Path, project: Path, line: str, rule: str, fail: str
) -> dict[str, object]:
    images = clean_round(tmp_path, project, count=1)
    add_line(project, line=line)
    return next_round(tmp_path, project, images, {rule: fail})[0]


@pytest.mark.parametrize(
    ("line", "quote"),
    [
        ("Use 16px body text.", "Use 16px body text"),
        ("Keep a 4.5:1 contrast on every hint.", "Keep a 4.5:1 contrast on every hint"),
        ("Paint every error text in #d32f2f.", "Paint every error text in #d32f2f"),
    ],
    ids=["size", "ratio", "colour"],
)
def test_a_value_in_a_quote_before_the_item_counts_under_craft(
    tmp_path: Path, project: Path, line: str, quote: str
) -> None:
    counted = opening(quote, "body text")
    record = delta_round(tmp_path, project, line, "Craft", counted)
    assert record["outcome"] == "findings"
    assert counted in fail_line(record, "Craft")


def aligned_round(
    tmp_path: Path, project: Path, line: str, rule: str, fail: str
) -> dict[str, object]:
    from test_look_facts import text_fact, values

    aligned = values(texts=[text_fact("Save", 14, align="start", centred=False)])
    designed(project)
    image = make_images(project, 1)[0]
    captured(project, image, aligned)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "claude", [image])["outcome"] == "clean"
    add_line(project, line=line)
    captured(project, image, aligned)
    return next_round(tmp_path, project, [image], {rule: fail})[0]


def test_a_claim_word_in_a_quote_before_the_item_counts_about_a_measured_text(
    tmp_path: Path, project: Path
) -> None:
    counted = opening("Keep the centred action bold", "Save", "looks weak")
    record = aligned_round(
        tmp_path, project, "Keep the centred action bold.", "Hierarchy", counted
    )
    assert record["outcome"] == "findings"
    assert counted in fail_line(record, "Hierarchy")


def test_a_quoted_size_in_the_item_is_refused_with_the_place_of_the_quote(
    tmp_path: Path, project: Path
) -> None:
    inside = item(1, "body text", "Use 16px body text")
    record = delta_round(tmp_path, project, "Use 16px body text.", "Craft", inside)
    outcome = str(record["outcome"])
    assert outcome.startswith("not done: a Fail line states 16px")
    assert PLACE in outcome


def test_a_quoted_claim_word_in_the_item_is_refused_with_the_place_of_the_quote(
    tmp_path: Path, project: Path
) -> None:
    inside = item(1, "Save", "Keep the centred action bold")
    record = aligned_round(
        tmp_path, project, "Keep the centred action bold.", "Hierarchy", inside
    )
    outcome = str(record["outcome"])
    assert outcome.startswith("not done: `image-1.png: Save [judgement]")
    assert PLACE in outcome


def test_a_quoted_size_that_matches_no_changed_line_is_still_refused(
    tmp_path: Path, project: Path
) -> None:
    own = opening("Use 12px caption text", "caption")
    record = delta_round(tmp_path, project, "Use 16px body text.", "Craft", own)
    outcome = str(record["outcome"])
    assert outcome.startswith("not done: a Fail line states 12px")
    assert PLACE not in outcome


def test_a_line_with_double_quotes_counts_a_quote_of_a_part_without_them(
    tmp_path: Path, project: Path
) -> None:
    counted = opening("to keep every change you made", "save row")
    record = delta_round(
        tmp_path,
        project,
        'Press "Save" to keep every change you made.',
        "Alignment",
        counted,
    )
    assert record["outcome"] == "findings"
    assert counted in fail_line(record, "Alignment")


def test_outer_spaces_of_a_quote_do_not_count_towards_its_length(
    tmp_path: Path, project: Path
) -> None:
    short = opening("Use red ", "error text")
    record = delta_round(
        tmp_path, project, "Use red text for every error.", "Alignment", short
    )
    assert not_counted(record) == [
        {
            "rule": "Alignment",
            "item": "image-1.png: error text [judgement] looks off",
            "reason": DELTA,
        }
    ]


def test_two_quotes_before_the_first_item_count_for_both_items_of_the_line(
    tmp_path: Path, project: Path
) -> None:
    images = clean_round(tmp_path, project, count=2)
    add_line(project, line="Use 16px body text.")
    add_line(project, line="Every card shows its status chip at the top right.")
    first = "image-1.png: body text [judgement] looks too large"
    second = "image-2.png: status chip [judgement] sits low"
    fail = (
        '"Use 16px body text" "Every card shows its status chip at the top right": '
        f"{first}; {second}"
    )
    record, _ = next_round(tmp_path, project, images, {"Craft": fail})
    assert record["outcome"] == "findings"
    assert first in fail_line(record, "Craft")
    assert second in fail_line(record, "Craft")


SHOWN = [
    (
        'Alignment: Fail — "Cards sit 16px apart": image-1.png: card [judgement] sits wrong Fix: change it.',
        "Alignment: Fail — image-1.png: card [judgement] sits wrong Fix: change it.",
    ),
    (
        'Craft: Fail — "Use 16px body text" "Paint every error in #d32f2f": '
        + "image-1.png: body text [judgement] looks off; image-2.png: error [judgement] looks off Fix: change it.",
        "Craft: Fail — image-1.png: body text [judgement] looks off; image-2.png: error [judgement] looks off Fix: change it.",
    ),
    (
        'Alignment: Fail — The chip breaks "Chips sit 16px from the top": image-1.png: chip [judgement] sits low Fix: change it.',
        "Alignment: Fail — The chip breaks: image-1.png: chip [judgement] sits low Fix: change it.",
    ),
    (
        'Alignment: Fail — Both cards: image-1.png: card [judgement] breaks "Cards sit 16px apart" Fix: change it.',
        'Alignment: Fail — Both cards: image-1.png: card [judgement] breaks "Cards sit 16px apart" Fix: change it.',
    ),
    (
        'Design system: Fail — "Brand navy on every header bar": image-1.png: header [judgement] is grey Fix: change it.',
        'Design system: Fail — "Brand navy on every header bar": image-1.png: header [judgement] is grey Fix: change it.',
    ),
]


@pytest.mark.parametrize(
    ("stored", "shown"), SHOWN, ids=["one", "two", "words", "none", "design-system"]
)
def test_an_earlier_line_is_shown_without_the_quotes_of_its_opening_words(
    stored: str, shown: str
) -> None:
    import look_records

    assert look_records.shown_line(stored) == shown


POINT = "image-1.png: status chip [judgement] sits wrong"
LINES = {
    "size": "Every card shows its status chip 16px from the top right.",
    "ratio": "Every status chip keeps a 4.5:1 contrast on its card.",
    "colour": "Every status chip is painted in #d32f2f on its card.",
}


def later_read(project: Path, read: str) -> None:
    from test_look_ends import branch_off

    if read == "delta":
        add_line(project, line="Buttons use the brand radius.")
        return
    if read == "full":
        branch_off(project)
        git(project, "checkout", "-q", "-b", "feature")
    (project / "later.txt").write_text(f"{read}\n")
    commit(project, "later")


def shown_point(tmp_path: Path, project: Path, images: list[Path]) -> str:
    copy = tmp_path / "copy"
    shutil.copytree(project, copy)
    moved = [copy / image.relative_to(project) for image in images]
    prompt = next_round(tmp_path, copy, moved, {})[1]
    return next(line for line in prompt.splitlines() if line.startswith("R1: "))


def repeated(
    tmp_path: Path, project: Path, line: str, read: str
) -> tuple[Path, dict[str, object], str]:
    """A design-delta read counts the point with the line quoted in its opening words; a later read shows it, and the reviewer repeats the shown line word for word."""
    import look

    images = clean_round(tmp_path, project, count=1)
    add_line(project, line=line)
    point = f'"{line.rstrip(".")}": {POINT}'
    assert (
        next_round(tmp_path, project, images, {"Alignment": point})[0]["outcome"]
        == "findings"
    )
    head = git(project, "rev-parse", "HEAD").strip()
    digests = [hashlib.sha256(image.read_bytes()).hexdigest() for image in images]
    earlier = look.record_path(project, head, digests)
    later_read(project, read)
    shown = shown_point(tmp_path, project, images)
    body = shown.removeprefix("R1: Alignment: Fail — ").rpartition(" Fix: change it.")[
        0
    ]
    assert (
        shown == f"R1: Alignment: Fail — {body} Fix: change it. (frames: image-1.png)"
    )
    still = "Recheck R1: still shown. image-1.png: status chip"
    log = install_agent(tmp_path, "claude", 1, answer(1, {"Alignment": body}, still))
    record = run_look(project, "claude", images)
    prompt = prompt_text(log)
    assert shown in prompt
    closing = "These images already had their open read on this branch: image-1.png"
    assert (DELTA_NOTE in prompt, closing in prompt) == {
        "delta": (True, False),
        "closing": (False, True),
        "full": (False, False),
    }[read]
    return earlier, record, shown


@pytest.mark.parametrize(
    ("value", "read"),
    [
        ("size", "closing"),
        ("ratio", "closing"),
        ("colour", "closing"),
        ("size", "full"),
        ("size", "delta"),
    ],
)
def test_an_earlier_point_repeated_as_shown_counts_as_the_same_point(
    tmp_path: Path, project: Path, value: str, read: str
) -> None:
    record = repeated(tmp_path, project, LINES[value], read)[1]
    assert record["outcome"] == "findings"
    assert POINT in fail_line(record, "Alignment")
    assert not_counted(record) == []


def test_the_earlier_record_and_its_look_block_keep_the_quote(
    tmp_path: Path, project: Path
) -> None:
    import json

    import look

    earlier, _, shown = repeated(tmp_path, project, LINES["size"], "closing")
    stored = json.loads(earlier.read_text())
    quoted = f'"{LINES["size"].rstrip(".")}": {POINT}'
    assert quoted in fail_line(stored, "Alignment")
    assert quoted in look.block_text(stored)
    assert '"' not in shown


TWO = {
    "plain": ("Use 16px body text.", "Use 12px captions."),
    "markdown": ("Use [Body](#body) at 16px.", "Use [Caption](#caption) at 12px."),
}
ELEMENTS = ("body text", "caption")


def with_lines(rule: str, lines: list[str], recheck: str = "") -> str:
    """An answer with these Fail lines for `rule`, each as written."""
    text = answer(1, {}, recheck)
    return text.replace(f"- {rule}: Pass — looked at it", "\n".join(lines))


def two_lines(
    tmp_path: Path, project: Path, kind: str, tag: str = "[judgement] "
) -> tuple[list[Path], dict[str, object]]:
    """Two Craft Fail lines, each quoting its own added line before its item."""
    images = clean_round(tmp_path, project, count=1)
    for line in TWO[kind]:
        add_line(project, line=line)
    fails = [
        f'- Craft: Fail — "{line.rstrip(".")}": image-1.png: {element} {tag}looks off Fix: change it.'
        for line, element in zip(TWO[kind], ELEMENTS, strict=True)
    ]
    install_agent(tmp_path, "claude", 1, with_lines("Craft", fails))
    return images, run_look(project, "claude", images)


@pytest.mark.parametrize("kind", ["plain", "markdown"])
@pytest.mark.parametrize("tag", ["[judgement] ", ""], ids=["tagged", "untagged"])
def test_two_fail_lines_of_one_rule_count_each_item_by_its_own_quote(
    tmp_path: Path, project: Path, kind: str, tag: str
) -> None:
    record = two_lines(tmp_path, project, kind, tag)[1]
    assert record["outcome"] == "findings"
    for element in ELEMENTS:
        assert f"image-1.png: {element} {tag}looks off" in fail_line(record, "Craft")
    assert not_counted(record) == []


@pytest.mark.parametrize("kind", ["plain", "markdown"])
def test_two_fail_lines_of_one_rule_repeated_as_shown_count_as_the_same_points(
    tmp_path: Path, project: Path, kind: str
) -> None:
    images = two_lines(tmp_path, project, kind)[0]
    later_read(project, "closing")
    shown = shown_point(tmp_path, project, images)
    line = shown.removeprefix("R1: ").rpartition(" (frames: ")[0]
    still = "Recheck R1: still shown. image-1.png: body text"
    install_agent(tmp_path, "claude", 1, with_lines("Craft", [f"- {line}"], still))
    record = run_look(project, "claude", images)
    assert record["outcome"] == "findings"
    for element in ELEMENTS:
        assert f"image-1.png: {element} [judgement] looks off" in fail_line(
            record, "Craft"
        )
    assert not_counted(record) == []


BODY = '"Use 16px body text": image-1.png: body text [judgement] looks off'
CAPTION = '"Use 12px captions": image-1.png: caption [judgement] looks off'
LINK = '"Use [Body](#body) at 16px": image-1.png: body text [judgement] looks off'
WORDS = "Captions run small: image-1.png: caption [judgement] looks off"
OLD = 'See [Caption](#caption) "Keep captions grey": image-1.png: caption [judgement] looks off'
BOTH = '"Use 16px body text" "Use 12px captions": '
JOINED = [
    (
        [BODY, CAPTION],
        f"{BOTH}image-1.png: body text [judgement] looks off; image-1.png: caption [judgement] looks off",
    ),
    (
        [BODY, WORDS],
        '"Use 16px body text": image-1.png: body text [judgement] looks off; '
        + "image-1.png: caption [judgement] looks off (Captions run small)",
    ),
    (
        [LINK, OLD],
        '"Use [Body](#body) at 16px": image-1.png: body text [judgement] looks off; '
        + 'image-1.png: caption [judgement] looks off (See (Caption)(#caption) "Keep captions grey")',
    ),
    (
        [f"Body text breaks {BODY}", CAPTION, WORDS],
        f"{BOTH}image-1.png: body text [judgement] looks off (Body text breaks); "
        + "image-1.png: caption [judgement] looks off; "
        + "image-1.png: caption [judgement] looks off (Captions run small)",
    ),
]
CITED = ("Use 16px body text", "Use 12px captions", "Use [Body](#body) at 16px")


@pytest.mark.parametrize(
    ("fails", "items"), JOINED, ids=["two", "one-cited", "markdown", "three"]
)
def test_a_joined_line_holds_each_cited_quote_before_its_first_item_as_written(
    fails: list[str], items: str
) -> None:
    import look_answer
    import look_records

    lines = [f"Craft: Fail — {fail} Fix: change it." for fail in fails]
    cited = {"image-1.png": CITED.__contains__}
    fixes = "; ".join("change it" for _ in fails)
    stored = look_answer.one_line_each(lines, ["Craft"], cited)
    assert stored == [f"Craft: Fail — {items} Fix: {fixes}"]
    plain = items.removeprefix(BOTH).replace('"Use 16px body text": ', "")
    plain = plain.replace('"Use [Body](#body) at 16px": ', "")
    assert look_records.shown_line(stored[0]) == f"Craft: Fail — {plain} Fix: {fixes}"
    assert look_answer.one_line_each(lines, ["Craft"]) == look_answer.one_line_each(
        lines, ["Craft"], {}
    )


def test_the_prompt_and_look_md_give_the_quote_place_in_the_same_words() -> None:
    from look_answer import QUOTE_PLACE

    look_md = SOURCE / ".agents/skills/he-ship/references/look.md"
    assert QUOTE_PLACE == PLACE
    assert PLACE in look_md.read_text()


@pytest.mark.parametrize("cited_first", [True, False], ids=["cited-first", "plain"])
def test_equal_items_on_two_fail_lines_count_as_one_point_when_one_line_quotes(
    tmp_path: Path, project: Path, cited_first: bool
) -> None:
    images = clean_round(tmp_path, project, count=1)
    add_line(project, line=TWO["plain"][0])
    quote = TWO["plain"][0].rstrip(".")
    card = "image-1.png: card [judgement] looks off"
    caption = "image-1.png: caption [judgement] looks off"
    cited = f'- Craft: Fail — "{quote}": {card} Fix: add the chip.'
    plain = f"- Craft: Fail — {card}; {caption} Fix: remove the shadow."
    lines = [cited, plain] if cited_first else [plain, cited]
    install_agent(tmp_path, "claude", 1, with_lines("Craft", lines))
    record = run_look(project, "claude", images)
    fixes = (
        "add the chip; remove the shadow"
        if cited_first
        else "remove the shadow; add the chip"
    )
    assert record["outcome"] == "findings"
    assert fail_line(record, "Craft") == (
        f'Craft: Fail — "{quote}": {card}; {card} Fix: {fixes}'
    )
    assert [(e["rule"], e["item"], e["reason"]) for e in not_counted(record)] == [
        ("Craft", caption, DELTA)
    ]
