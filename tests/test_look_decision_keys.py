"""An image key holds the judged rule lines and only the Decision and scope lines that apply to the screen of that image, never the prompt wording."""

import json
from pathlib import Path

import look
import look_answer
import look_records
import pytest

PLACE = "features/x/PLAN.md"


def decision(line: int, text: str) -> str:
    return f"{PLACE}:{line} Decision: {text} — maintainer: yes (chat)"


def capture(root: Path, name: str, digest: str, route: str) -> None:
    folder = root / ".hard-eng/browser"
    folder.mkdir(parents=True, exist_ok=True)
    (folder / f"{name}.json").write_text(
        json.dumps({"image": f"{name}.png", "sha256": digest, "route": route})
    )


def keys(
    root: Path, decisions: list[str], digests: list[str], scope: str = "scope"
) -> list[str]:
    return look_records.image_keys(
        root, scope, "design-hash", digests, False, decisions
    )


def two_screens(root: Path) -> list[str]:
    capture(root, "settings", "a" * 64, "/settings")
    capture(root, "orders", "b" * 64, "/orders/42")
    return ["a" * 64, "b" * 64]


def test_a_decision_edit_for_one_screen_rereads_only_that_screen(
    tmp_path: Path,
) -> None:
    digests = two_screens(tmp_path)
    before = keys(
        tmp_path,
        [
            decision(5, "one primary action on /settings"),
            decision(6, "cards on /orders/[id]"),
        ],
        digests,
    )
    after = keys(
        tmp_path,
        [
            decision(5, "two primary actions on /settings"),
            decision(6, "cards on /orders/[id]"),
        ],
        digests,
    )
    assert after[0] != before[0]
    assert after[1] == before[1]


def test_a_decision_that_names_no_screen_changes_every_key(tmp_path: Path) -> None:
    digests = two_screens(tmp_path)
    before = keys(tmp_path, [decision(5, "round corners")], digests)
    after = keys(tmp_path, [decision(5, "square corners")], digests)
    assert after[0] != before[0]
    assert after[1] != before[1]


def test_an_image_with_no_known_screen_keeps_every_decision(tmp_path: Path) -> None:
    capture(tmp_path, "settings", "a" * 64, "/settings")
    digests: list[str] = ["a" * 64, "c" * 64]
    before = keys(tmp_path, [decision(5, "cards on /orders")], digests)
    after = keys(tmp_path, [decision(5, "tables on /orders")], digests)
    assert after[0] == before[0]
    assert after[1] != before[1]


def test_a_decision_names_the_screens_below_its_route(tmp_path: Path) -> None:
    capture(tmp_path, "profile", "a" * 64, "/settings/profile")
    before = keys(tmp_path, [decision(5, "one action on /settings")], ["a" * 64])
    after = keys(tmp_path, [decision(5, "two actions on /settings")], ["a" * 64])
    assert after != before


def test_a_route_inside_a_longer_word_or_path_names_no_screen(tmp_path: Path) -> None:
    digests = two_screens(tmp_path)
    before = keys(
        tmp_path, [decision(5, "show and/or hide the note in src/orders")], digests
    )
    after = keys(
        tmp_path, [decision(5, "show and/or hide the hint in src/orders")], digests
    )
    assert after[0] != before[0]
    assert after[1] != before[1]


def test_decisions_that_name_no_screen_give_the_key_of_an_image_with_no_record(
    tmp_path: Path,
) -> None:
    capture(tmp_path, "settings", "a" * 64, "/settings")
    lines = [decision(5, "round corners")]
    known = keys(tmp_path, lines, ["a" * 64])
    assert known == keys(tmp_path / "other", lines, ["a" * 64])


def test_a_prompt_wording_edit_with_no_rule_change_keeps_every_key(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    digests = two_screens(tmp_path)
    before = keys(tmp_path, [decision(5, "round corners")], digests)
    monkeypatch.setattr(look, "PROMPT", look.PROMPT + " Be brief.")
    assert keys(tmp_path, [decision(5, "round corners")], digests) == before


def test_a_judged_rule_line_edit_changes_every_key(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    digests = two_screens(tmp_path)
    before = keys(tmp_path, [], digests)
    lines = look_answer.usability_lines()
    monkeypatch.setattr(
        look_answer, "usability_lines", lambda: [f"{lines[0]} More words.", *lines[1:]]
    )
    after = keys(tmp_path, [], digests)
    assert after[0] != before[0]
    assert after[1] != before[1]


def test_a_scope_line_that_names_no_screen_keeps_every_key(tmp_path: Path) -> None:
    digests = two_screens(tmp_path)
    before = keys(tmp_path, [], digests, "A KPI board with one card.")
    after = keys(tmp_path, [], digests, "A KPI board with two cards.")
    assert after == before


def test_a_scope_line_that_names_one_screen_changes_only_its_key(
    tmp_path: Path,
) -> None:
    digests = two_screens(tmp_path)
    before = keys(tmp_path, [], digests, "Board.\n/settings shows one card.")
    after = keys(tmp_path, [], digests, "Board.\n/settings shows two cards.")
    assert after[0] != before[0]
    assert after[1] == before[1]


def test_a_removed_page_decision_rereads_an_image_that_two_pages_captured_alike(
    tmp_path: Path,
) -> None:
    capture(tmp_path, "leads", "c" * 64, "/leads")
    capture(tmp_path, "orders", "c" * 64, "/orders")
    leads = decision(5, "the `footer` stays on /leads")
    other = decision(6, "the `badge` goes")
    before = keys(tmp_path, [leads, other], ["c" * 64])
    after = keys(tmp_path, [other], ["c" * 64])
    assert after != before
