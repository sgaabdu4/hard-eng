"""One parser reads the `Decision:` lines of a plan's ux_reference section."""

from pathlib import Path

import pytest
from conftest import commit, init
from decision_lines import DECISION_ROUTE, scan_decisions

GIVEN = "maintainer, in session, 2026-12-01"


def plan(*lines: str, section: str = "ux_reference") -> str:
    return f"# Plan\n\n## {section}\n\n" + "\n".join(lines) + "\n"


def valid(text: str) -> list[int]:
    return [number for number, _, match in scan_decisions(text) if match]


def test_a_decision_line_with_the_owners_words_is_valid() -> None:
    assert valid(plan(f"Decision: keep it at the end — {GIVEN}")) == [5]


@pytest.mark.parametrize(
    "words",
    [
        "pending owner approval",
        "Awaiting the maintainer",
        "to be confirmed with the maintainer",
        "TBD",
        "tbc",
        "not yet approved",
        "unconfirmed",
        "approval still required",
        "Still needed from the maintainer",
    ],
)
def test_a_decision_line_that_says_the_approval_is_not_given_yet_is_not_valid(
    words: str,
) -> None:
    assert valid(plan(f"Decision: keep it at the end — {words}, 2026-12-01")) == []


def test_a_decision_line_inside_a_fenced_example_is_not_read() -> None:
    text = plan(
        "```",
        f"Decision: sample — {GIVEN}",
        "```",
        "~~~md",
        f"Decision: other sample — {GIVEN}",
        "~~~",
        f"Decision: real — {GIVEN}",
    )
    assert valid(text) == [11]


def test_a_fence_that_never_closes_hides_the_lines_after_it() -> None:
    assert valid(plan("```", f"Decision: sample — {GIVEN}")) == []


@pytest.mark.parametrize(
    ("text", "routes"),
    [
        ("on /users/jane.doe only", ["/users/jane.doe"]),
        ("on /leads.", ["/leads"]),
        ("on / and /leads, not /orders", ["/", "/leads", "/orders"]),
        ("on `/` only", ["/"]),
        ("on /leads/[id]/notes", ["/leads/[id]/notes"]),
        ("on /users/Jane%20Doe only", ["/users/Jane%20Doe"]),
        ("a and/or b, see https://example.com/page, or src/file.py", []),
        ("on /#/orders only", ["/#/orders"]),
        ("on /app/#/orders only", ["/app/#/orders"]),
        ("on /orders#/x only", ["/orders#/x"]),
        ("on /app#/orders/[id] and /#/", ["/app#/orders/[id]", "/#/"]),
        ("see /docs#top", ["/docs"]),
    ],
)
def test_a_route_is_read_whole_with_dots_and_the_home_route(
    text: str, routes: list[str]
) -> None:
    assert DECISION_ROUTE.findall(text) == routes


@pytest.mark.parametrize(
    ("captured", "applies"),
    [("/#/orders", True), ("/#/orders/5", True), ("/#/users", False)],
)
def test_a_decision_that_names_a_hash_route_applies_to_that_screen_only(
    captured: str, applies: bool
) -> None:
    from ui_proof import on_route

    named = DECISION_ROUTE.findall("Decision: keep the totals bar on /#/orders")
    assert any(on_route(captured, route) for route in named) is applies


HASH_BAR = f"5 Decision: keep the totals bar on /#/orders — {GIVEN}"
PATH_BAR = f"6 Decision: keep the totals bar on /orders — {GIVEN}"
ANY_GREY = f"7 Decision: keep Cancel grey — {GIVEN}"


@pytest.mark.parametrize(
    ("route", "kept"),
    [
        ("/#/orders", [HASH_BAR, ANY_GREY]),
        ("/#/orders?tab=2", [HASH_BAR, ANY_GREY]),
        ("/#/users", [ANY_GREY]),
        ("/", [ANY_GREY]),
        ("/orders", [PATH_BAR, ANY_GREY]),
    ],
)
def test_a_look_of_a_hash_screen_gets_only_the_decisions_for_that_screen(
    route: str, kept: list[str]
) -> None:
    from decision_lines import for_route
    from look_ends import decision_text

    texts = [decision_text(entry) for entry in (HASH_BAR, PATH_BAR, ANY_GREY)]
    assert for_route(texts, route, True) == [decision_text(line) for line in kept]


def test_look_refuses_a_decision_line_whose_approval_is_still_to_come() -> None:
    from look_ends import decisions_of

    text = plan("Decision: keep it at the end — pending owner approval, 2026-12-01")
    with pytest.raises(ValueError, match="still to come"):
        decisions_of("features/x/PLAN.md", text.encode())


ANSWERING = (
    "# Plan\n\n## ux_reference\n\n"
    'Decision: keep "Save" grey on /orders — the owner said "keep Save grey on orders" 2026-12-01\n'
    'Decision: keep "Cancel" grey — maintainer said so in the call\n'
    "```\n"
    f"Decision: sample — {GIVEN}\n"
    "```\n\n## Notes\n\n"
    f"Decision: outside the section — {GIVEN}\n"
)


def look_answers(text: str) -> list[str]:
    from look_dispute import owners
    from look_ends import decisions_of

    entries = decisions_of("features/a/PLAN.md", text.encode())
    found = [(e.partition(" ")[0], e.partition(" ")[2]) for e in entries]
    return [owner.place for owner in owners(found, set()) if owner.proven]


def challenge_answers(text: str) -> list[str]:
    from plan_texts import decided_places

    return decided_places([("features/a/PLAN.md", text)])


def test_look_and_challenge_answer_with_the_same_decision_lines() -> None:
    assert look_answers(ANSWERING) == ["features/a/PLAN.md:5"]
    assert challenge_answers(ANSWERING) == look_answers(ANSWERING)


def test_an_unquoted_dated_line_answers_challenge_but_not_look() -> None:
    text = f'# Plan\n\n## ux_reference\n\nDecision: keep "Save" grey — {GIVEN}\n'
    assert challenge_answers(text) == ["features/a/PLAN.md:5"]
    assert look_answers(text) == []


@pytest.mark.parametrize(
    "line",
    [
        "Decision: keep it — pending owner approval, 2026-12-01",
        "Decision: keep it, the maintainer said so",
    ],
)
def test_look_and_challenge_both_refuse_a_decision_line_they_cannot_read(
    line: str,
) -> None:
    from plan_texts import decided_in

    text = ANSWERING.replace("## Notes", f"{line}\n\n## Notes")
    with pytest.raises(ValueError, match="Decision line needs"):
        look_answers(text)
    with pytest.raises(ValueError, match="Decision line needs"):
        decided_in([("features/a/PLAN.md", text)])
    assert challenge_answers(text) == look_answers(ANSWERING)


def test_look_and_challenge_refuse_the_same_line_when_it_is_cited_alone() -> None:
    from look_dispute import owners

    line = "Decision: keep it — pending owner approval 2026-12-01"
    assert owners([("features/a/PLAN.md:5", line)], set()) == []
    assert challenge_answers(f"# Plan\n\n## ux_reference\n\n{line}\n") == []


def owned(line: str) -> frozenset[str]:
    from decision_lines import answered_names, read_line

    decision = read_line(line)
    assert decision is not None
    return answered_names(decision)


def test_quoted_yes_that_does_not_name_the_choice_answers_nothing() -> None:
    line = 'Decision: the `/reset` page has no `menu` or `footer` — the user approved the page with "Yes, ship it (Recommended)" 2026-12-17'
    assert owned(line) == frozenset()


def test_a_shared_word_in_the_choice_is_not_enough() -> None:
    line = 'Decision: ship the page with no `site menu` or `footer` — the owner said "Yes, ship it (Recommended)" 2026-12-17'
    assert owned(line) == frozenset()


@pytest.mark.parametrize(
    ("said", "names"),
    [
        ("Keep the Help menu in the site header", frozenset()),
        ("Drop the site menu on this page", frozenset({"site menu"})),
    ],
    ids=["words-apart", "phrase"],
)
def test_a_choice_name_counts_only_as_a_whole_phrase_of_the_owner_words(
    said: str, names: frozenset[str]
) -> None:
    line = f'Decision: the page has no `site menu` — the owner said "{said}" 2026-12-17'
    assert owned(line) == names


def test_yes_to_an_asked_question_that_names_the_choice_answers() -> None:
    line = 'Decision: the `/reset` page has no `footer` — asked "may the reset page drop the footer?", the owner said "yes" 2026-12-17'
    assert owned(line) == frozenset({"reset", "footer"})


def places(*lines: str) -> set[str]:
    from decision_lines import read_line, reused

    found = [(str(n), d) for n, line in enumerate(lines) if (d := read_line(line))]
    return reused(found)


YES = '"Yes, drop the menu and the footer" 2026-12-17'


def test_one_yes_split_over_two_plans_answers_neither() -> None:
    assert places(
        f"Decision: `menu` goes — the owner said {YES}",
        f"Decision: `footer` goes — the owner said {YES}",
    ) == {"0", "1"}


def test_one_yes_with_changed_punctuation_is_still_reuse() -> None:
    assert places(
        f"Decision: `menu` goes — the owner said {YES}",
        'Decision: `footer` goes — the owner said "yes drop the menu and the footer!" 2026-12-17',
    ) == {"0", "1"}


def test_two_yeses_to_two_quoted_questions_both_answer() -> None:
    assert (
        places(
            'Decision: `menu` goes — asked "drop the menu?", the owner said "yes" 2026-12-17',
            'Decision: `footer` goes — asked "drop the footer?", the owner said "yes" 2026-12-17',
        )
        == set()
    )


def test_one_asked_question_answers_only_the_lines_whose_part_it_names() -> None:
    asked = 'asked "drop the menu and the footer?", the owner said "yes" 2026-12-17'
    assert places(
        f"Decision: `menu` goes — {asked}",
        f"Decision: `footer` goes — {asked}",
        f"Decision: `badge` goes — {asked}",
    ) == {"2"}


ASKED_FOOTER = 'Decision: the `/reset` page has no `footer` — asked "may the reset page drop the footer?", the owner said'


@pytest.mark.parametrize(
    ("said", "names"),
    [
        ("No", frozenset()),
        ("No (Recommended)", frozenset()),
        ("not now", frozenset()),
        ("never", frozenset()),
        ("don't", frozenset()),
        ("pending", frozenset()),
        ("TBD", frozenset()),
        ("Please keep it", frozenset()),
        ("now is fine", frozenset()),
        ("noted, go ahead", frozenset()),
        ("good", frozenset()),
        ("yesterday was fine", frozenset()),
        ("yes", frozenset({"reset", "footer"})),
        ("Yes (Recommended)", frozenset({"reset", "footer"})),
        ("OK", frozenset({"reset", "footer"})),
        ("okay, drop it", frozenset()),
        ("Yes, but keep the footer", frozenset()),
        ("Yes.", frozenset({"reset", "footer"})),
        ("ok, go ahead", frozenset({"reset", "footer"})),
        ("yes please", frozenset({"reset", "footer"})),
        ("Yes, thanks!", frozenset({"reset", "footer"})),
        ("go ahead", frozenset({"reset", "footer"})),
        ("sure", frozenset({"reset", "footer"})),
        ("approved", frozenset({"reset", "footer"})),
        ("please do", frozenset({"reset", "footer"})),
        ("confirmed", frozenset({"reset", "footer"})),
    ],
    ids=[
        "no",
        "no-recommended",
        "not",
        "never",
        "dont",
        "pending",
        "tbd",
        "keep-it",
        "now-is-fine",
        "noted",
        "good",
        "yesterday",
        "yes",
        "yes-recommended",
        "ok",
        "okay-with-more-words",
        "yes-but",
        "yes-dot",
        "ok-go-ahead",
        "yes-please",
        "yes-thanks",
        "go-ahead",
        "sure",
        "approved",
        "please-do",
        "confirmed",
    ],
)
def test_an_asked_reply_answers_only_when_it_is_a_whole_phrase_of_agreement(
    said: str, names: frozenset[str]
) -> None:
    assert owned(f'{ASKED_FOOTER} "{said}" 2026-12-17') == names


def test_a_yes_that_keeps_what_the_line_removes_answers_nothing() -> None:
    line = 'Decision: the page has no `footer` — asked "Can we simplify the page and drop the footer?", the owner said "Yes, but keep the footer" 2026-12-17'
    assert owned(line) == frozenset()


def test_a_pending_word_in_the_quoted_question_does_not_refuse_the_line() -> None:
    line = 'Decision: keep the `Pending orders` tab — asked "keep the Pending orders tab?", the owner said "yes" 2026-12-17'
    assert owned(line) == frozenset({"pending orders"})


def test_a_pending_word_outside_the_quotes_still_refuses_the_line() -> None:
    from decision_lines import read_line

    line = 'Decision: keep the `Pending orders` tab — asked "keep the Pending orders tab?", the owner said "yes", approval pending 2026-12-17'
    assert read_line(line) is None


def test_words_in_backticks_after_the_dash_are_a_reference_not_owner_words() -> None:
    line = "Decision: keep the `footer` — the owner said `keep the footer` 2026-12-17"
    assert owned(line) == frozenset()


@pytest.mark.parametrize(
    ("approval", "answers"),
    [
        ('set by `"headerStyle": "compact"` in `app.json`, 2026-12-17', []),
        (
            'the owner said "keep the `footer` here" 2026-12-17',
            ["keep the footer here"],
        ),
    ],
    ids=["quotes-inside-backticks", "backticks-inside-quotes"],
)
def test_a_backtick_span_is_a_reference_before_any_spoken_quote(
    approval: str, answers: list[str]
) -> None:
    from decision_lines import owner_quotes

    assert owner_quotes(approval) == (answers, [])


@pytest.mark.parametrize(
    "said",
    [
        "do not add PromoSpinner",
        "no PromoSpinner",
        "never add PromoSpinner",
        "don't add PromoSpinner",
        "don’t add PromoSpinner",
        "we can't use PromoSpinner",
        "we cannot use PromoSpinner",
        "PromoSpinner isn't wanted",
        "Nope, leave PromoSpinner out",
    ],
)
def test_quoted_words_that_refuse_beside_the_name_answer_nothing(said: str) -> None:
    line = f'Decision: add `PromoSpinner` — the owner said "{said}" 2026-12-22'
    assert owned(line) == frozenset()


@pytest.mark.parametrize(
    ("name", "said"),
    [
        ("No results", "keep the No results view"),
        ("Do not disturb", "keep Do not disturb on the card"),
        ("Note", "keep the Note on the card"),
    ],
)
def test_a_refusal_word_inside_the_name_of_the_choice_still_answers(
    name: str, said: str
) -> None:
    line = f'Decision: keep `{name}` — the owner said "{said}" 2026-12-22'
    assert owned(line) == frozenset({name.lower()})


@pytest.mark.parametrize(
    "names",
    [["results", "no results"], ["no results", "results"]],
    ids=["short-first", "long-first"],
)
def test_a_name_inside_a_longer_name_does_not_change_the_answer(
    names: list[str],
) -> None:
    from decision_lines import refuses

    assert not refuses("show no results in the results table", names)


def test_the_decisions_command_prints_the_lines_that_hold_the_words(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """An agent finds the owner's earlier words, with their date, session and plan."""
    import gate_runner

    root = tmp_path / "repo"
    init(root)
    declined = 'Decision: the old badges — the owner said "do not fix the old badges" (session 0a1b) 2026-12-01'
    other = f"Decision: keep the totals bar — {GIVEN}"
    pending = "Decision: move the badges — pending owner approval 2026-12-02"
    (root / "features/a").mkdir(parents=True)
    (root / "features/a/PLAN.md").write_text(plan(declined, other, pending))
    (root / "PLAN.md").write_text(plan("```", declined, "```"))
    commit(root, "plans")
    monkeypatch.setattr(gate_runner, "ROOT", root)

    def found(*words: str) -> str:
        monkeypatch.setattr("sys.argv", ["hard-eng.py", "decisions", *words])
        assert gate_runner.main() == 0
        return capsys.readouterr().out

    assert found("BADGES", "old") == f"features/a/PLAN.md:5: {declined}\n"
    assert (
        found() == f"features/a/PLAN.md:5: {declined}\nfeatures/a/PLAN.md:6: {other}\n"
    )
    assert (
        found("spinner")
        == "No Decision line in the `ux_reference` part of a plan holds these words.\n"
    )
