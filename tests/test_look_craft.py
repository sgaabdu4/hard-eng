"""The Craft rule of `look`: one checklist file that every review and critique carries, a cited line on each Craft Fail, and committed pages with known faults."""

import json
import re
import shutil
from pathlib import Path
from types import ModuleType

import look_critique
import pytest
from conftest import SOURCE
from plans import usability_rules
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
ALWAYS_LOADED = {
    "AGENTS.md": 3919,
    ".agents/skills/appwrite-backend/SKILL.md": 10593,
    ".agents/skills/building-flutter-apps/SKILL.md": 20324,
    ".agents/skills/client-report/SKILL.md": 1332,
    ".agents/skills/code-review/SKILL.md": 690,
    ".agents/skills/codebase-design/SKILL.md": 672,
    ".agents/skills/e2e/SKILL.md": 5870,
    ".agents/skills/gitlab/SKILL.md": 3427,
    ".agents/skills/he-build/SKILL.md": 7714,
    ".agents/skills/he-learn/SKILL.md": 7996,
    ".agents/skills/he-plan/SKILL.md": 7997,
    ".agents/skills/he-ship/SKILL.md": 7989,
    ".agents/skills/he/SKILL.md": 1431,
    ".agents/skills/research/SKILL.md": 3016,
    ".agents/skills/security-review/SKILL.md": 3144,
    ".agents/skills/supabase-backend/SKILL.md": 4104,
    ".agents/skills/trello-coordinator/SKILL.md": 5057,
    ".agents/skills/visual-artifact/SKILL.md": 3518,
    ".agents/skills/writing-great-skills/SKILL.md": 2832,
}


def checklist_lines() -> list[str]:
    return [line for line in CRAFT.read_text().splitlines() if NUMBERED.match(line)]


def test_every_look_review_carries_the_craft_checklist_from_one_file(
    tmp_path: Path, project: Path
) -> None:
    lines = checklist_lines()
    assert lines
    images = make_images(project, 1)
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "codex", images)
    prompt = prompt_text(log)
    assert "Craft" in judged_rule_names()
    assert "Craft line" in prompt
    assert all(line in prompt for line in lines)
    critique = look_critique.prompt_for(["ref-1.png"], ["image-1.png"])
    assert all(line in critique for line in lines)


def test_the_checklist_lines_cite_a_source() -> None:
    lines = checklist_lines()
    assert [int(line.split(".")[0]) for line in lines] == list(
        range(1, len(lines) + 1)
    )
    assert len([line for line in lines if "emil" not in line]) <= MAX_TELLS
    assert all(SOURCE_CODE.search(line) for line in lines)
    assert "](craft.md)" in (REFERENCES / "ux.md").read_text()


def craft_answer(item: str) -> str:
    rules = [
        f"Craft: Fail — image-1.png: {item} Fix: use one radius for each level."
        if name == "Craft"
        else f"{name}: Pass — ok"
        for name, _ in usability_rules()
    ]
    return "\n".join([*rules, "Image image-1.png: a card", "VERDICT: findings"])


def test_a_craft_item_without_a_checklist_line_is_refused(
    tmp_path: Path, project: Path
) -> None:
    images = make_images(project, 1)
    install_agent(
        tmp_path, "claude", 1, craft_answer("four corner radii in one row [judgement].")
    )
    refused = run_look(project, "codex", images)
    assert str(refused["outcome"]).startswith("not done")
    assert "Craft line" in str(refused["outcome"])
    install_agent(
        tmp_path,
        "claude",
        1,
        craft_answer("Craft line 1: four corner radii in one row [judgement]."),
    )
    assert run_look(project, "codex", images)["outcome"] == "findings"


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


def radius_pixels(
    page: str, tmp_path: Path, site: str, browser: ModuleType
) -> set[int]:
    shutil.copy(PAGES / f"{page}.html", tmp_path / "pages" / f"{page}.html")
    name = session()
    open_board(tmp_path, site, name, page)
    try:
        assert measured(tmp_path, browser, name) == []
    finally:
        plain_step(tmp_path, name, "close")
    record = json.loads((tmp_path / ".hard-eng/browser/state-768.json").read_text())
    return {item["px"] for item in record["measured"]["radii"] if item["px"]}


def test_the_craft_fixture_pages_render_with_their_known_faults(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert radius_pixels("faulty", tmp_path, site, browser) == {6, 10, 16, 22}
    assert radius_pixels("clean", tmp_path, site, browser) == {4, 8, 12}
