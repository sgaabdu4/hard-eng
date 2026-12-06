"""The Craft rule of `look`: one checklist file that every review and critique carries, a cited line on each Craft Fail, and committed pages with known faults."""

import json
import re
import shutil
from pathlib import Path
from types import ModuleType

import look_critique
import pytest
from conftest import SOURCE
from test_browser import plain_step, session
from test_look import (
    good_answer,
    install_agent,
    judged_rule_names,
    look_project,
    make_images,
    prompt_text,
    run_look,
)
from test_ui_audit_guards import measured, open_board

project = pytest.fixture(look_project)

REFERENCES = SOURCE / ".agents/skills/he-plan/references"
CRAFT = REFERENCES / "craft.md"
PAGES = SOURCE / "tests/fixtures/craft"
NUMBERED = re.compile(r"^(\d+)\. ")
SOURCE_CODE = re.compile(r"\b[AB]\d+\b|\bemil\b")
MAX_TELLS = 14
MAX_ITEM = 320
OWNER = re.compile(r"\[(final|code: [a-z-]+)\]")
ALWAYS_LOADED = {
    "AGENTS.md": 3919,
    ".agents/skills/appwrite-backend/SKILL.md": 10606,
    ".agents/skills/building-flutter-apps/SKILL.md": 20324,
    ".agents/skills/client-report/SKILL.md": 1332,
    ".agents/skills/code-review/SKILL.md": 690,
    ".agents/skills/codebase-design/SKILL.md": 672,
    ".agents/skills/e2e/SKILL.md": 6737,
    ".agents/skills/gitlab/SKILL.md": 3427,
    ".agents/skills/he-build/SKILL.md": 7997,
    ".agents/skills/he-learn/SKILL.md": 7996,
    ".agents/skills/he-plan/SKILL.md": 7994,
    ".agents/skills/he-ship/SKILL.md": 7997,
    ".agents/skills/he/SKILL.md": 1523,
    ".agents/skills/research/SKILL.md": 3016,
    ".agents/skills/security-review/SKILL.md": 3144,
    ".agents/skills/supabase-backend/SKILL.md": 4104,
    ".agents/skills/trello-coordinator/SKILL.md": 5057,
    ".agents/skills/visual-artifact/SKILL.md": 3518,
    ".agents/skills/writing-great-skills/SKILL.md": 2832,
}


def checklist_lines() -> list[str]:
    return [line for line in CRAFT.read_text().splitlines() if NUMBERED.match(line)]


def test_the_craft_rule_is_one_short_item_and_look_adds_no_checklist(
    tmp_path: Path, project: Path
) -> None:
    from ui_measure import PROOF_KINDS

    lines = checklist_lines()
    item = next(
        line
        for line in (REFERENCES / "ux.md").read_text().splitlines()
        if line.startswith("  - Craft:")
    )
    assert len(item) <= MAX_ITEM and "](craft.md)" in item
    assert PROOF_KINDS["Craft"] == ("judgement",)
    images = make_images(project, 1)
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "codex", images)
    prompt = prompt_text(log)
    assert "Craft" in judged_rule_names()
    assert not any(line in prompt for line in lines)
    critique = look_critique.prompt_for(["ref-1.png"], ["image-1.png"])
    assert all(line in critique for line in lines)


def test_the_checklist_lines_cite_a_source_and_say_who_decides() -> None:
    from ui_measure import FINDING_RULES

    lines = checklist_lines()
    assert [int(line.split(".")[0]) for line in lines] == list(range(1, len(lines) + 1))
    assert len([line for line in lines if "emil" not in line]) <= MAX_TELLS
    owners = [OWNER.findall(line) for line in lines]
    assert all(SOURCE_CODE.search(line) for line in lines)
    assert all(len(found) == 1 for found in owners), owners
    rules = {found[0].removeprefix("code: ") for found in owners} - {"final"}
    assert rules <= set(FINDING_RULES), rules - set(FINDING_RULES)


def test_always_loaded_text_keeps_its_size() -> None:
    grown = {
        path: size
        for path, limit in ALWAYS_LOADED.items()
        if (size := (SOURCE / path).stat().st_size) > limit
    }
    assert not grown, grown
    found = {
        str(path.relative_to(SOURCE))
        for path in (SOURCE / ".agents/skills").glob("*/SKILL.md")
    }
    assert found == set(ALWAYS_LOADED) - {"AGENTS.md"}


def render_fixture(
    page: str, tmp_path: Path, site: str, browser: ModuleType, width: int = 768
) -> tuple[set[str], set[int]]:
    shutil.copy(PAGES / f"{page}.html", tmp_path / "pages" / f"{page}.html")
    name = session()
    open_board(tmp_path, site, name, page, width)
    try:
        rules = {str(rule) for rule, _ in measured(tmp_path, browser, name, width)}
    finally:
        plain_step(tmp_path, name, "close")
    record = json.loads(
        (tmp_path / f".hard-eng/browser/state-{width}.json").read_text()
    )
    return rules, {item["px"] for item in record["measured"]["radii"] if item["px"]}


def test_the_craft_fixture_pages_render_with_their_known_faults(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    rules, radii = render_fixture("faulty", tmp_path, site, browser)
    assert radii == {6, 10, 16, 22}
    assert {"nested-radius", "radius-mix"} <= rules
    assert render_fixture("clean", tmp_path, site, browser) == (set(), {4, 8, 12})
    for width in (390, 1280):
        assert render_fixture("clean", tmp_path, site, browser, width)[0] == set()
