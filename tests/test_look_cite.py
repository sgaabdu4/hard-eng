"""A Design system Fail item must quote the DESIGN.md words or name the token or component it breaks, in double quotes that the design text holds."""

import look_answer
import look_dispute
import look_records
import ui_proof
from test_look import judged_rule_names
from test_look_facts import text_fact, values
from test_look_keys import keyed

DESIGN = (
    "# Design\n\n## Components\n\n"
    "- Search field: an icon inside the field and no text button beside it.\n"
    "- Primary button: one filled button with 8px corners.\n"
    "- Header line: text is centred above the list.\n"
)
NO_PLACEMENT = "- Primary button: one filled button with 8px corners.\n"
ITEM = "image-1.png: Add a landlord [judgement] is separated from the title by the search field"
SAMPLE = f"{ITEM} Fix: Put Add a landlord beside the title"
MEASURED = values(texts=[text_fact("Header line", 14, align="start", centred=False)])
MOVE = "Fix: move it"


def judged(
    fail: str,
    design: str = DESIGN,
    measured: dict[str, object] | None = None,
    rule: str = "Design system",
) -> tuple[str, list[str]]:
    lines = [
        f"- {name}: Fail — {fail}" if name == rule else f"- {name}: Pass — looked at it"
        for name in judged_rule_names()
    ]
    answer = "\n".join([*lines, "Image image-1.png: a card", "VERDICT: findings"])
    outcome, rules, _ = look_answer.judge(
        answer,
        ["image-1.png"],
        {"image-1.png": True},
        design=design,
        keys=keyed(measured) if measured is not None else {"image-1.png": {}},
    )
    return outcome, rules


def stands(fail: str) -> bool:
    outcome, rules = judged(fail)
    return outcome == "findings" and any(
        line.startswith("Design system: Fail") for line in rules
    )


def refused(fail: str, design: str = DESIGN) -> bool:
    return judged(fail, design)[0].startswith("not done: ")


def test_a_design_system_fail_with_no_source_is_refused() -> None:
    outcome, rules = judged(SAMPLE, NO_PLACEMENT)
    assert outcome.startswith("not done: "), outcome
    assert "quote" in outcome and "DESIGN.md" in outcome
    assert ITEM in outcome
    assert rules == []
    for loose in (
        f"{ITEM} sits far from the title {MOVE}",
        f"image-1.png: Add a landlord [judgement] breaks the search field rule {MOVE}",
        f"image-1.png: Add a landlord {MOVE}",
    ):
        assert refused(loose), loose


def test_a_quote_in_one_fail_line_is_no_source_for_the_items_of_another() -> None:
    quoted = (
        'This breaks the "Search field" rule: image-1.png: Search [judgement] '
        "has a text button beside it Fix: remove the button"
    )
    bare = f"{ITEM} sits far from the title {MOVE}"
    assert stands(quoted)
    assert refused(bare)
    for first, second in ((bare, quoted), (quoted, bare)):
        outcome, rules = judged(f"{first}\n- Design system: Fail — {second}")
        assert outcome.startswith("not done: "), outcome
        assert "cites no source" in outcome
        assert rules == []


SEARCH = "image-1.png: Search [judgement] has a text button beside it"
QUOTED = f'The search bar breaks "Search field": {SEARCH} Fix: remove the button'
SEARCH_OWN = f'{SEARCH} (The search bar breaks "Search field")'


def design_line(first: str, measured: dict[str, object] | None = None) -> str:
    outcome, rules = judged(
        f"{first}\n- Design system: Fail — {QUOTED}", DESIGN, measured
    )
    assert outcome == "findings", outcome
    return next(line for line in rules if line.startswith("Design system:"))


def test_each_fail_line_of_a_rule_is_read_on_its_own_before_the_lines_join() -> None:
    source = 'breaks "no text button beside it"'
    same = (
        f"image-1.png: Add a landlord [judgement] {source}; "
        "image-1.png: Add a tenant [judgement] same Fix: use an icon"
    )
    assert design_line(same) == (
        f"Design system: Fail — image-1.png: Add a landlord [judgement] {source}; "
        f"image-1.png: Add a tenant [judgement] {source}; {SEARCH_OWN} "
        "Fix: use an icon; remove the button"
    )


def test_the_opening_words_of_each_fail_line_stay_with_its_own_items() -> None:
    measured = values(texts=[text_fact("Hint", 9)])
    first = 'This breaks "Primary button": image-1.png: Hint [size] too small Fix: enlarge it'
    line = design_line(first, measured)
    assert SEARCH_OWN in look_records.decide_line(line, {"image-1.png": measured})
    found, items = look_dispute.locate({"rules": [line]}, SEARCH_OWN)
    assert look_dispute.items_text(found, items) == SEARCH_OWN


def test_the_opening_words_of_a_fail_line_stay_when_its_first_item_leaves() -> None:
    head = 'Design system: Fail — This breaks "Search field":'
    measured: dict[str, dict[str, object] | None] = {
        "image-1.png": values(texts=[text_fact("Hint", 9)])
    }
    decided = look_records.decide_line(
        f"{head} image-1.png: Hint [size] too small; {SEARCH} Fix: remove it", measured
    )
    assert decided.startswith(f"{head} {SEARCH}; image-1.png: Hint [size]"), decided
    second = SEARCH.replace("image-1.png", "image-2.png")
    live = look_records._without_held(
        f"{head} {SEARCH}; {second} Fix: remove it",
        {"image-1.png": "a.png", "image-2.png": "b.png"},
        {"b.png": "image-1.png"},
    )
    assert live == f"{head} {second} Fix: remove it"


def test_a_fail_that_quotes_a_design_line_or_names_a_token_still_fails_the_screen() -> (
    None
):
    for source in (
        '"an icon inside the field"',
        '"Search field"',
        '"AN ICON  inside the FIELD and no text button"',
        '"**Primary button**"',
    ):
        assert stands(
            f"image-1.png: Add a landlord [judgement] breaks {source} {MOVE}"
        ), source
    assert stands(
        'image-1.png: Add a landlord [judgement] breaks "no text button beside it"; '
        "image-1.png: Add a tenant [judgement] same Fix: use an icon"
    )


def test_a_quote_the_design_text_lacks_is_no_source() -> None:
    for source in (
        '"a button right of the title"',
        '"Search"',
        '"Search field in the header"',
        "an icon inside the field",
        "`Search field`",
    ):
        assert refused(
            f"image-1.png: Add a landlord [judgement] breaks {source} {MOVE}"
        ), source
    assert refused(
        'image-1.png: Add a landlord [judgement] breaks "Search field"; '
        "image-1.png: Add a tenant [judgement] sits too high Fix: move both"
    )


def test_a_verified_quote_may_hold_a_size_and_a_claim_word_beside_a_key() -> None:
    sized = f'image-1.png: Add a landlord [judgement] breaks "one filled button with 8px corners" {MOVE}'
    assert stands(sized)
    assert refused(f"image-1.png: Add a landlord [judgement] has 8px corners {MOVE}")
    assert refused(
        f'image-1.png: Add a landlord [judgement] breaks "a button with 9px corners" {MOVE}'
    )
    quoted = (
        'image-1.png: Add a landlord [judgement] breaks "Header line: text is centred above the list" '
        "Fix: left-align it"
    )
    outcome, rules = judged(quoted, measured=MEASURED)
    assert outcome == "findings", outcome
    assert any("text is centred above the list" in line for line in rules)
    bare = "image-1.png: Header line [judgement] is centred Fix: left-align it"
    named = judged(bare, measured=MEASURED, rule="Alignment")[0]
    assert "states a claim about a measured element" in named


def test_only_a_design_system_item_of_a_judgement_kind_needs_a_source() -> None:
    assert judged(f"{ITEM} {MOVE}", rule="Spacing")[0] == "findings"
    assert (
        judged("image-1.png: Header line [size] Fix: bigger", measured=MEASURED)[0]
        == "findings"
    )
    assert stands(
        f'The page repeats a card. image-1.png: Add a landlord [judgement] breaks "Search field" {MOVE}'
    )
    assert judged(SAMPLE, "")[0] == "findings"


def test_an_old_record_with_an_uncited_design_fail_still_reads() -> None:
    line = f"Design system: Fail — {ITEM} Fix: Put Add a landlord beside the title."
    record: dict[str, object] = {"outcome": "findings", "rules": [line]}
    found, _ = look_dispute.locate(record, ITEM)
    assert [item.label for item in found] == ["Design system"]
    assert look_records.decide_line(line, {"image-1.png": MEASURED}) == line
    problem = ui_proof._look_rules_problem(
        {"outcome": "clean", "rules": [line]}, ["Design system"]
    )
    assert problem is not None and "holds a Fail" in problem


def test_a_quote_on_another_rule_never_hides_a_claim_about_a_keyed_element() -> None:
    design = DESIGN + "- Search field: the button is far from its text on purpose.\n"
    item = 'image-1.png: Call tenant [judgement] is "far from its text" Fix: move it'
    reach = values(reach=[{"at": "Call tenant", "to": "412", "gap": 190, "row": 340}])
    outcome, _ = judged(item, design, measured=reach, rule="Alignment")
    assert "states a claim about a measured element" in outcome


def test_an_item_tagged_with_a_measured_kind_needs_a_source_unless_code_decides_it() -> (
    None
):
    chips = values(
        radii=[{"at": "Chip A", "px": 6, "corners": [6, 6, 6, 6], "clamped": False}],
        texts=[
            text_fact("Header line", 14, align="start", centred=False),
            text_fact("Total due", 14, weight=700),
        ],
    )
    uncited = judged(
        "image-1.png: Chip A [radius] too rounded Fix: change it", measured=chips
    )
    assert uncited[0].startswith("not done: ")
    assert "cites no source" in uncited[0]
    for element, kind, note in (
        ("Chip A", "radius", "square corners"),
        ("Total due", "weight", "bolder than Header line"),
    ):
        item = f"image-1.png: {element} [{kind}] {note} Fix: change it"
        assert "cites no source" in judged(item, measured=chips)[0], note
    centred = "image-1.png: Header line [align] centred Fix: left-align it"
    assert "cites no source" in judged(centred, measured=chips)[0]
    uncited_align = judged(
        "image-1.png: Header line [align] Fix: centre it", measured=chips
    )[0]
    assert "cites no source" in uncited_align
    assert (
        judged(
            'image-1.png: Chip A [radius] too rounded for "Primary button" Fix: change it',
            measured=chips,
        )[0]
        == "findings"
    )


def test_the_file_heading_that_look_adds_is_no_cite() -> None:
    wrapped = f"### DESIGN.md\n{DESIGN}"
    heading = 'image-1.png: Add a landlord [judgement] breaks "DESIGN.md" Fix: move it'
    assert judged(heading, wrapped)[0].startswith("not done: ")
    inside = (
        'image-1.png: Add a landlord [judgement] breaks "Search field" Fix: move it'
    )
    assert judged(inside, wrapped)[0] == "findings"


def test_a_source_in_the_opening_sentence_covers_each_item_of_its_line() -> None:
    opening = 'Save draft sits apart from the title, which breaks "an icon inside the field". '
    items = "image-1.png: Save draft [judgement]; image-2.png: Save draft [judgement]"
    lines = [
        f"- {name}: Fail — {opening}{items} {MOVE}"
        if name == "Design system"
        else f"- {name}: Pass — looked at it"
        for name in judged_rule_names()
    ]
    names = ["image-1.png", "image-2.png"]
    answer = "\n".join(
        [*lines, *(f"Image {name}: a card" for name in names), "VERDICT: findings"]
    )
    outcome, rules, _ = look_answer.judge(
        answer,
        names,
        dict.fromkeys(names, True),
        design=DESIGN,
        keys={name: {} for name in names},
    )
    assert outcome == "findings", outcome
    assert any(line.startswith("Design system: Fail") for line in rules)
    assert refused(
        "Save draft sits apart from the title. "
        "image-1.png: Save draft [judgement] breaks the field rule "
        f"{MOVE}"
    )
    assert refused(
        'Save draft breaks "an icon inside the field"; '
        f"image-1.png: Save draft [judgement] {MOVE}"
    )


def test_a_semicolon_inside_a_quote_does_not_split_an_item() -> None:
    quoted = "Align the title at the start; keep the icon beside it"
    line = (
        f'Design system: Fail — Title row breaks "{quoted}". '
        f"image-1.png: Title row [judgement]; image-2.png: Title row [judgement] breaks “{quoted}” {MOVE}"
    )
    parts, fix = look_answer.fail_parts(line)
    assert len(parts) == 2, parts
    assert all(look_answer.part_item(part)[1] for part in parts), parts
    assert quoted in parts[1]
    assert fix == MOVE


def test_a_lone_inch_mark_does_not_join_two_items() -> None:
    line = (
        "Alignment: Fail — image-1.png: Stand [judgement] sits low; "
        'image-2.png: 24" monitors [judgement] sit apart; '
        'image-3.png: Desk [judgement] breaks "a quote" Fix: line them up'
    )
    parts = look_answer.fail_parts(line)[0]
    assert len(parts) == 3, parts
    assert all(look_answer.part_item(part)[1] for part in parts), parts


def test_an_inch_mark_before_a_quoted_semicolon_keeps_each_item_whole() -> None:
    quoted = "Align the title at the start; keep the icon beside it"
    line = (
        f'Design system: Fail — Title row breaks "{quoted}". '
        "image-1.png: Title row [judgement]; "
        f'image-2.png: 24" monitor row [judgement] breaks "{quoted}" {MOVE}'
    )
    parts = look_answer.fail_parts(line)[0]
    assert len(parts) == 2, parts
    assert all(look_answer.part_item(part)[1] for part in parts), parts


def test_a_semicolon_just_before_the_fix_still_ends_the_last_item() -> None:
    line = (
        "Alignment: Fail — image-1.png: Title [align] centred; "
        f"image-2.png: Title [align] same; {MOVE}"
    )
    parts, fix = look_answer.fail_parts(line)
    assert [part.strip() for part in parts] == [
        "image-1.png: Title [align] centred",
        "image-2.png: Title [align] same",
    ], parts
    assert fix == MOVE
