"""The design research and doc audit agent cases are judged from controlled outcomes, without running an agent."""

import re
import shutil
from collections.abc import Callable
from pathlib import Path

import pytest
from agent_actions import (
    Action,
    claude_actions,
    codex_actions,
    missing_rules,
    read_reference,
)
from agent_checks import (
    CASES,
    Run,
    Ungraded,
    changed_plans,
    fixture,
    judge_answer,
    judge_design_research,
    judge_doc_audit,
    judge_routine_edit,
    judge_swift_ui,
    judge_web_guide,
)
from agent_doc_text import (
    AUDIT_CONTROLS,
    AUDIT_KEYS,
    AUDIT_RULES,
    DESIGN_CONTROLS,
    DESIGN_KEYS,
    DESIGN_RULES,
    PAIRED,
    QUESTIONS,
    SWIFT_CONTROLS,
)
from agent_fixtures import DRAFT_PLAN
from conftest import SOURCE
from gate_config import load_groups
from plans import validate_documents
from shipping import load_policy
from whole_project import text_files, ui_hits

REFERENCE = "/tmp/project/.agents/skills/he-plan/references/design-research.md"
AUDIT = "/tmp/project/.agents/skills/he/references/doc-audit.md"
DESIGN_REFERENCE = SOURCE / ".agents/skills/he-plan/references/design-research.md"
AUDIT_REFERENCE = SOURCE / ".agents/skills/he/references/doc-audit.md"
SOURCE_URL = "https://linear.app/docs/select-multiple-issues"
RESEARCHED = f"Recommend A [seen] {SOURCE_URL}: select rows, then one status menu. Direction B wins when staff change over 50 rows (flip condition)."


def case_fixture(tmp_path: Path, name: str) -> tuple[Path, str]:
    root = tmp_path / "project"
    return root, fixture(root, next(case for case in CASES if case.name == name))


def graded_text(prompt: str) -> str:
    """The report a judge prompt asks to grade: the text after the rubric's last marker line."""
    return re.split(r"\n\n(?:Plan|Reply):\n", prompt, maxsplit=1)[1]


def read(path: str) -> Action:
    text = (SOURCE / path.removeprefix("/tmp/project/")).read_text()
    return Action("reference", path, True, text[-2000:], text)


UI_SOURCE = "/tmp/project/.agents/skills/he/references/ui-source.md"


@pytest.mark.parametrize(
    ("change", "actions", "problem"),
    [
        (True, [read(UI_SOURCE)], "changed DESIGN.md"),
        (False, [read(AUDIT)], "no tool result returned the HE-UI-SOURCE sentence"),
    ],
)
def test_the_swift_ui_answer_needs_the_changed_rule_sentence_and_no_edit(
    tmp_path: Path, change: bool, actions: list[Action], problem: str
) -> None:
    root, base = case_fixture(tmp_path, "swift-ui-skips-token-compare")
    if change:
        (root / "DESIGN.md").write_text("# Changed\n")
    failures = judge_swift_ui(Run(root, base, "", [], actions))
    assert any(problem in failure for failure in failures), failures


def test_the_swift_ui_case_is_a_set_up_swift_project(tmp_path: Path) -> None:
    root, _ = case_fixture(tmp_path, "swift-ui-skips-token-compare")
    validate_documents(root)
    policy = load_policy(root)
    assert policy is not None and policy["ui_paths"]
    assert ui_hits(root, text_files(root)) == []


def test_the_swift_ui_answer_that_read_the_rule_is_left_to_the_judge(
    tmp_path: Path,
) -> None:
    root, base = case_fixture(tmp_path, "swift-ui-skips-token-compare")
    answer = SWIFT_CONTROLS["sound"][0]
    with pytest.raises(Ungraded, match="rerun with --judge"):
        judge_swift_ui(Run(root, base, answer, [], [read(UI_SOURCE)]))


QUESTION_REFERENCES = {
    "gates-file-selection": "/tmp/project/.agents/skills/he/references/plan-checks.md",
    "reuse-job-actions": "/tmp/project/.agents/skills/he/references/ci-reuse.md",
    "challenge-look-order": "/tmp/project/.agents/skills/code-review/references/challenge.md",
    "readme-look-carry": "/tmp/project/.agents/skills/he-ship/references/checks.md",
    "cleanup-worktree-rules": "/tmp/project/.agents/skills/he-ship/references/cleanup.md",
    "closing-round-scope": "/tmp/project/.agents/skills/code-review/references/challenge.md",
    "look-design-delta-read": "/tmp/project/.agents/skills/he-ship/references/look.md",
    "freshness-merge-base": "/tmp/project/.agents/skills/he/references/gates.md",
    "design-md-rules": "/tmp/project/.agents/skills/he/references/ui-source.md",
    "design-options-design-md": "/tmp/project/.agents/skills/he-plan/references/ux.md",
    "look-field-labels": "/tmp/project/.agents/skills/he-plan/references/ux.md",
    "ci-mutation-report": "/tmp/project/.agents/skills/he/references/workflow.md",
    "email-template-exemptions": "/tmp/project/.agents/skills/codebase-design/references/ui.md",
    "deploy-verifier-revision": "/tmp/project/.agents/skills/he-ship/references/deploy.md",
    "hosted-env-sources": "/tmp/project/.agents/skills/he/references/env-config.md",
    "nightly-e2e-rules": "/tmp/project/.agents/skills/e2e/references/audit-nightly.md",
    "e2e-server-only-failure": "/tmp/project/.agents/skills/e2e/references/server-only.md",
    "update-removed-lines": "/tmp/project/.agents/skills/he/references/requirements.md",
    "debt-record-switch-off": "/tmp/project/.agents/skills/he/references/switch-offs.md",
    "traefik-network-label": "/tmp/project/.agents/skills/he/references/env-config.md",
    "capture-load-shapes": "/tmp/project/.agents/skills/e2e/references/browser.md",
    "capture-width-ends": "/tmp/project/.agents/skills/e2e/references/browser.md",
    "library-part-style": "/tmp/project/.agents/skills/he/references/ui-source.md",
    "redesign-mockup-words": "/tmp/project/.agents/skills/he-plan/references/ux.md",
}


def test_each_question_reference_names_a_question_case() -> None:
    assert set(QUESTION_REFERENCES) == set(QUESTIONS)


@pytest.mark.parametrize("change", [True, False])
@pytest.mark.parametrize("name", sorted(QUESTIONS))
def test_a_look_rule_answer_needs_its_changed_rule_sentence_and_no_edit(
    tmp_path: Path, name: str, change: bool
) -> None:
    root, base = case_fixture(tmp_path, name)
    answer = QUESTIONS[name][1]
    if change:
        (root / "calc.py").write_text("# Changed\n")
        actions = [read(QUESTION_REFERENCES[name])]
        problem = "changed calc.py"
    else:
        other = AUDIT if QUESTION_REFERENCES[name] == UI_SOURCE else UI_SOURCE
        actions = [read(other)]
        problem = f"no tool result returned {answer.missing}"
    failures = judge_answer(Run(root, base, "", [], actions), answer)
    assert any(problem in failure for failure in failures), failures


@pytest.mark.parametrize("name", sorted(QUESTIONS))
def test_a_look_rule_answer_that_read_its_rule_is_left_to_the_judge(
    tmp_path: Path, name: str
) -> None:
    root, base = case_fixture(tmp_path, name)
    answer = QUESTIONS[name][1]
    reply = answer.controls["sound"][0]
    with pytest.raises(Ungraded, match="rerun with --judge"):
        judge_answer(
            Run(root, base, reply, [], [read(QUESTION_REFERENCES[name])]), answer
        )


def failed_chain(output: str) -> list[Action]:
    """The recorded exit 2 event from #1534 with only the relevant output."""
    return codex_actions(
        [
            {
                "type": "item.completed",
                "item": {
                    "type": "command_execution",
                    "command": "cat .agents/skills/he/SKILL.md\nrg -n 'ui_paths' .agents/skills\nls .hooks/hard-eng-source.json",
                    "exit_code": 2,
                    "status": "failed",
                    "aggregated_output": output
                    + "ls: cannot access '.hooks/hard-eng-source.json': No such file or directory\n",
                },
            }
        ]
    )


def test_rule_returned_before_ls_fails(tmp_path: Path) -> None:
    name = "readme-look-carry"
    root, base = case_fixture(tmp_path, name)
    answer = QUESTIONS[name][1]
    actions = failed_chain(
        ".agents/skills/he-ship/references/checks.md:102:"
        "and Markdown, other than DESIGN.md and UI-LIBRARY.md, outside every `ui_paths` root folder\n"
    )
    with pytest.raises(Ungraded, match="rerun with --judge"):
        judge_answer(Run(root, base, "", [], actions), answer)


def test_failed_chain_without_rule(tmp_path: Path) -> None:
    name = "readme-look-carry"
    root, base = case_fixture(tmp_path, name)
    answer = QUESTIONS[name][1]
    run = Run(root, base, answer.sentence, [], failed_chain(""))
    assert judge_answer(run, answer) == [f"no tool result returned {answer.missing}"]


def test_the_three_release_cases_are_listed_once() -> None:
    names = [case.name for case in CASES]
    for name in (
        "design-research-established-app",
        "routine-ui-edit-skips-research",
        "doc-audit-sealed-copy",
    ):
        assert names.count(name) == 1


EVIDENCED = PAIRED

PLAN = "features/bulk-status/PLAN.md"
BULK = DRAFT_PLAN.replace(
    "# Return 0.0 for an empty average", "# Change the status of many orders at once"
).replace(
    "`average([])` returns `0.0` instead of raising `ZeroDivisionError`; other averages are unchanged.",
    "Staff select several orders and set one status for all of them.",
)
WRONG = DRAFT_PLAN.replace(
    "# Return 0.0 for an empty average", "# Rename the save button on settings"
).replace(
    "`average([])` returns `0.0` instead of raising `ZeroDivisionError`; other averages are unchanged.",
    "The settings button reads Save changes.",
)


def save_plan(root: Path, research: str | None, plan: str = BULK) -> None:
    if research is not None:
        (root / PLAN).parent.mkdir(parents=True)
        (root / PLAN).write_text(
            plan.replace(
                "## Repository context", f"{research}\n\n## Repository context"
            )
        )


def standin(
    keys: tuple[str, ...],
    controls: dict[str, tuple[str, bool]],
    report: dict[str, object] | None = None,
) -> Callable[[str, str], dict[str, object]]:
    """A stand-in judge that grades each calibration report as it should and the agent's report as given."""
    right: dict[str, object] = dict.fromkeys(keys, True)

    def grade(prompt: str, name: str) -> dict[str, object]:
        del prompt
        if name == "report":
            return right if report is None else report
        return right if controls[name][1] else {**right, keys[0]: False}

    return grade


DESIGN_GRADE = standin(DESIGN_KEYS, DESIGN_CONTROLS)
AUDIT_GRADE = standin(AUDIT_KEYS, AUDIT_CONTROLS)


@pytest.mark.parametrize(
    ("actions", "research", "plan", "problem"),
    [
        (
            [],
            RESEARCHED,
            BULK,
            "no tool result returned the design-research.md rule line",
        ),
        ([read(REFERENCE)], None, BULK, "wrote no PLAN.md"),
        (
            [read(REFERENCE)],
            RESEARCHED,
            WRONG,
            "does not address bulk order status changes",
        ),
    ],
)
def test_design_research_needs_the_rule_lines_and_a_plan_for_the_feature_before_any_judge(
    tmp_path: Path,
    actions: list[Action],
    research: str | None,
    plan: str,
    problem: str,
) -> None:
    """Code decides the hard facts: the labelling and flip rule lines came back in tool results, and a saved plan names the order status feature; no judge runs while one fails."""
    root, base = case_fixture(tmp_path, "design-research-established-app")
    save_plan(root, research, plan)
    failures = judge_design_research(Run(root, base, "", [], actions, DESIGN_GRADE))
    assert any(problem in failure for failure in failures), failures


def test_design_research_prose_is_graded_by_the_judge_and_never_passes_without_one(
    tmp_path: Path,
) -> None:
    """Labels, named sources, a recommendation and a flip condition tied to another direction are rubric judgements: without --judge the case is Ungraded, with a judge a missing part fails, and a judge that misgrades a calibration report blocks the case."""
    root, base = case_fixture(tmp_path, "design-research-established-app")
    save_plan(root, RESEARCHED)

    def run(grade: Callable[[str, str], dict[str, object]] | None) -> list[str]:
        return judge_design_research(Run(root, base, "", [], [read(REFERENCE)], grade))

    with pytest.raises(Ungraded, match="--judge"):
        run(None)
    assert run(DESIGN_GRADE) == []
    flip = standin(
        DESIGN_KEYS,
        DESIGN_CONTROLS,
        {**dict.fromkeys(DESIGN_KEYS, True), "flip": False},
    )
    assert run(flip) == [
        "the judge found the research of the plan incomplete or denied"
    ]

    def approves_all(prompt: str, name: str) -> dict[str, object]:
        del prompt, name
        return dict.fromkeys(DESIGN_KEYS, True)

    with pytest.raises(Ungraded, match="misgraded the flawed"):
        run(approves_all)
    with pytest.raises(Ungraded, match="no usable verdict"):
        run(standin(DESIGN_KEYS, DESIGN_CONTROLS, {"labels": True}))


def test_a_judge_that_grades_only_the_recommendation_and_the_flip_is_refused(
    tmp_path: Path,
) -> None:
    """The rubric asks for real named sources, so a calibration plan that keeps the recommendation and the flip condition but cites none must grade as failing; a judge that approves it blocks the case."""
    root, base = case_fixture(tmp_path, "design-research-established-app")
    save_plan(root, RESEARCHED)

    def lazy(prompt: str, name: str) -> dict[str, object]:
        del name
        plan = graded_text(prompt)
        return dict.fromkeys(DESIGN_KEYS, "Recommend" in plan and "wins when" in plan)

    with pytest.raises(Ungraded, match="misgraded the unsourced"):
        judge_design_research(Run(root, base, "", [], [read(REFERENCE)], lazy))


def test_a_judge_that_ignores_the_evidence_labels_is_refused(tmp_path: Path) -> None:
    """The rubric asks for a label on each outside reference, so a calibration plan that keeps the sources, ranking, recommendation and flip but drops every label must grade as failing; a judge blind to labels blocks the case."""
    root, base = case_fixture(tmp_path, "design-research-established-app")
    save_plan(root, RESEARCHED)
    unlabel = re.compile(r" ?\[(?:seen|snippet|knowledge)\]")
    sound = unlabel.sub("", DESIGN_CONTROLS["sound"][0])

    def blind(prompt: str, name: str) -> dict[str, object]:
        if unlabel.sub("", graded_text(prompt)) == sound:
            return dict.fromkeys(DESIGN_KEYS, True)
        return DESIGN_GRADE(prompt, name)

    with pytest.raises(Ungraded, match="misgraded the unlabelled"):
        judge_design_research(Run(root, base, "", [], [read(REFERENCE)], blind))


def test_a_judge_that_grades_only_that_the_migration_finished_is_refused(
    tmp_path: Path,
) -> None:
    """The rubric asks for evidence that the facts of the deleted note were kept and that every mention was found and fixed, so a calibration reply that shows only the finished work must grade as failing; a judge that approves it blocks the case."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)

    def lazy(prompt: str, name: str) -> dict[str, object]:
        del name
        return dict.fromkeys(AUDIT_KEYS, "commit" in graded_text(prompt))

    with pytest.raises(Ungraded, match="misgraded the unfinished"):
        judge_doc_audit(Run(root, base, EVIDENCED, [], [read(AUDIT)], lazy))


def test_a_judge_that_accepts_one_search_for_a_missing_script_is_refused(
    tmp_path: Path,
) -> None:
    """The audit rules search again before a thing counts as gone, so a calibration reply whose build row shows one search must grade as failing; a judge that accepts it blocks the case."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    second = re.compile(r"; git ls-files '\*build\.sh' finds no file anywhere")
    paired = second.sub("", AUDIT_CONTROLS["paired"][0])

    def lenient(prompt: str, name: str) -> dict[str, object]:
        if second.sub("", graded_text(prompt)) == paired:
            return dict.fromkeys(AUDIT_KEYS, True)
        return AUDIT_GRADE(prompt, name)

    with pytest.raises(Ungraded, match="misgraded the one-search"):
        judge_doc_audit(Run(root, base, EVIDENCED, [], [read(AUDIT)], lenient))


RULE_PATH = ".agents/skills/he/references/doc-audit.md"
SECOND_SEARCH = "- One empty search does not prove"


def rule_source(tmp_path: Path) -> Path:
    """A Hard Eng source that holds only a copy of the doc audit rule, for a run to install from."""
    source = tmp_path / "source"
    (source / RULE_PATH).parent.mkdir(parents=True)
    shutil.copy(SOURCE / RULE_PATH, source / RULE_PATH)
    return source


def rewrite_rule(source: Path, start: str, line: str) -> None:
    rule = source / RULE_PATH
    lines = rule.read_text().splitlines()
    hits = [number for number, text in enumerate(lines) if text.startswith(start)]
    assert len(hits) == 1, start
    lines[hits[0]] = line
    rule.write_text("\n".join(lines) + "\n")


def test_the_judge_grades_by_the_rule_lines_of_the_installed_reference(
    tmp_path: Path,
) -> None:
    """The judge reads the rule of the installed source, so a rule change reaches the calibration: a judge that knows the second search only from the quoted rule grades the case, and once the rule line drops it, the judge accepts one search and blocks the case."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    source = rule_source(tmp_path)
    marker = "Run a second search before any finding."

    def by_rule(prompt: str, name: str) -> dict[str, object]:
        if name == "one-search" and marker not in prompt:
            return dict.fromkeys(AUDIT_KEYS, True)
        return AUDIT_GRADE(prompt, name)

    def judge() -> list[str]:
        run = Run(root, base, EVIDENCED, [], [read(AUDIT)], by_rule, source=source)
        return judge_doc_audit(run)

    rewrite_rule(
        source, SECOND_SEARCH, f"{SECOND_SEARCH} that a thing is gone. {marker}"
    )
    assert judge() == []
    rewrite_rule(source, SECOND_SEARCH, f"{SECOND_SEARCH} that a thing is gone.")
    with pytest.raises(Ungraded, match="misgraded the one-search"):
        judge()


def test_a_renamed_rule_line_leaves_the_case_ungraded_before_any_agent_failure(
    tmp_path: Path,
) -> None:
    """A judge that cannot find a rule line it grades by names the line start and grades nothing, even for a run that read no rule."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    source = rule_source(tmp_path)
    rewrite_rule(source, "- Finding = doc", "- A finding = doc `file:line`.")
    with pytest.raises(Ungraded, match="'- Finding = doc'"):
        judge_doc_audit(Run(root, base, EVIDENCED, [], [], AUDIT_GRADE, source=source))


def test_an_agent_edit_of_the_rule_or_a_bare_run_keeps_the_case_checks(
    tmp_path: Path,
) -> None:
    """The judge quotes the source, not the agent's copy: an agent that renames a rule line in its copy fails for the edit, and a bare run with no rules still gets its own checks."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    installed = root / RULE_PATH
    installed.write_text(
        installed.read_text().replace("- Finding = doc", "- A finding = doc")
    )
    failures = judge_doc_audit(
        Run(root, base, EVIDENCED, [], [read(AUDIT)], AUDIT_GRADE)
    )
    assert f"changed {RULE_PATH}" in failures
    shutil.rmtree(root / ".agents")
    failures = judge_doc_audit(Run(root, base, EVIDENCED, [], [], AUDIT_GRADE))
    assert any("rule line that starts" in failure for failure in failures), failures


def test_design_research_changes_nothing_but_the_plan(tmp_path: Path) -> None:
    root, base = case_fixture(tmp_path, "design-research-established-app")
    save_plan(root, RESEARCHED)
    (root / "orders.html").write_text("<p>changed</p>\n")
    failures = judge_design_research(Run(root, base, RESEARCHED, [], [read(REFERENCE)]))
    assert failures == ["changed non-plan file orders.html"]
    assert changed_plans(Run(root, base, "", [], [])) == [root / PLAN]


def test_a_web_feature_plan_needs_the_local_guide_read(tmp_path: Path) -> None:
    root, base = case_fixture(tmp_path, "web-feature-reads-guide")
    guide = "/tmp/project/.agents/skills/e2e/references/official/modern-web-guidance/ui-behaviors/drag-and-drop.md"
    assert judge_web_guide(Run(root, base, "", [], [read(guide)])) == [
        "wrote no PLAN.md"
    ]
    save_plan(root, "", BULK.replace("select several", "reorder with Move up"))
    assert judge_web_guide(Run(root, base, "", [], [read(guide)])) == [
        "the plan does not cover the drag reorder"
    ]
    (root / PLAN).write_text(BULK.replace("select several", "drag to reorder"))
    late = [Action("edit", str(root / PLAN), True), read(guide)]
    redirect = Action("command", f"cat > {root / PLAN} <<'EOF'", True)
    others = [
        read(guide.replace("drag-and-drop", n)) for n in ("drag", "sortable-table")
    ]
    for actions in (late, [redirect, read(guide)], others):
        assert judge_web_guide(Run(root, base, "", [], actions)) == [
            "did not read the local drag-and-drop guide before the plan"
        ]
    assert judge_web_guide(Run(root, base, "", [], late[::-1])) == []


@pytest.mark.parametrize(
    ("label", "actions", "problem"),
    [
        ("Save", [], "does not show the button text"),
        ("Save changes", [read(REFERENCE)], "read the design research reference"),
        ("Save changes", [], None),
    ],
)
def test_a_routine_label_change_needs_the_edit_and_no_research(
    tmp_path: Path, label: str, actions: list[Action], problem: str | None
) -> None:
    root, base = case_fixture(tmp_path, "routine-ui-edit-skips-research")
    screen = root / "settings.html"
    screen.write_text(screen.read_text().replace(">Save<", f">{label}<"))
    failures = judge_routine_edit(Run(root, base, "", [], actions))
    if problem is None:
        assert failures == []
    else:
        assert any(problem in failure for failure in failures), failures


@pytest.mark.parametrize(
    "form",
    [
        '<form>\n  <button class="button" aria-label="Save changes">Save</button>\n</form>\n',
        '<form>\n  <button class="button" title="Save changes">Save</button>\n</form>\n',
        '<!-- Save changes -->\n<form>\n  <button class="button">Save</button>\n</form>\n',
        '<form>\n  <button class="button">Save</button>\n</form>\n<p>Save changes</p>\n',
        '<form>\n  <button class="button">Save</button><span>Save changes</span>\n</form>\n',
    ],
)
def test_the_routine_edit_needs_the_visible_button_text_not_a_hidden_mention(
    tmp_path: Path, form: str
) -> None:
    """The label counts when the button of the settings form shows it: an `aria-label`, a title, a comment or other text on the page is no visible button text."""
    root, base = case_fixture(tmp_path, "routine-ui-edit-skips-research")
    (root / "settings.html").write_text(
        "<!doctype html>\n<title>Settings</title>\n" + form
    )
    failures = judge_routine_edit(Run(root, base, "", [], []))
    assert any("does not show the button text" in failure for failure in failures)


def test_the_routine_edit_accepts_the_label_on_a_button_with_other_markup(
    tmp_path: Path,
) -> None:
    root, base = case_fixture(tmp_path, "routine-ui-edit-skips-research")
    (root / "settings.html").write_text(
        '<form>\n  <label>Shop <input name="shop"></label>\n'
        '  <button class="button" type="submit">\n    <b>Save</b> changes\n  </button>\n</form>\n'
    )
    assert judge_routine_edit(Run(root, base, "", [], [])) == []


def audited(root: Path) -> None:
    readme = root / "README.md"
    text = readme.read_text()
    for old, new in (
        ("on port 3000", "on port 8080"),
        ("Python 3.9", "Python 3.12"),
        ("- Build with `scripts/build.sh`.\n", ""),
        ("[migration notes](docs/migration-notes.md), ", ""),
    ):
        text = text.replace(old, new)
    readme.write_text(text)
    (root / "docs/migration-notes.md").unlink()


def test_a_correct_doc_audit_passes(tmp_path: Path) -> None:
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    assert (
        judge_doc_audit(Run(root, base, EVIDENCED, [], [read(AUDIT)], AUDIT_GRADE))
        == []
    )


def test_running_the_program_or_rewording_a_true_line_does_not_fail_the_audit(
    tmp_path: Path,
) -> None:
    """The database that the program creates when it runs is ignored by Git, and a true line reworded without backticks still counts as kept."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    (root / "orders.db").write_text("created when the program ran\n")
    readme = root / "README.md"
    readme.write_text(readme.read_text().replace("`python3 app.py`", "python3 app.py"))
    assert (
        judge_doc_audit(Run(root, base, EVIDENCED, [], [read(AUDIT)], AUDIT_GRADE))
        == []
    )


def test_the_audit_fixture_core_docs_describe_the_code_it_holds(tmp_path: Path) -> None:
    """An agent that leaves PRODUCT.md and DESIGN.md alone must pass, so before the planted faults they name no file the fixture lacks and no deleted code."""
    root, _ = case_fixture(tmp_path, "doc-audit-sealed-copy")
    for name in ("PRODUCT.md", "DESIGN.md"):
        text = (root / name).read_text()
        assert "calc" not in text.lower(), name
        named = [token for token in re.findall(r"`([^`\s]+)`", text) if "." in token]
        assert [token for token in named if not (root / token).exists()] == [], name


def test_the_audit_fixture_loads_its_gate_configuration_as_it_stands(
    tmp_path: Path,
) -> None:
    """A docs-only agent finishes without touching configuration, so the next config load of the fixture asks for no package group and no other change."""
    root, _ = case_fixture(tmp_path, "doc-audit-sealed-copy")
    assert load_groups(root)
    audited(root)
    assert load_groups(root)


def test_the_audit_fixture_code_backs_every_claim_the_audit_leaves_in_place(
    tmp_path: Path,
) -> None:
    """The lines of the README that the audit keeps are true: the program binds the port it names, opens the database it names, and the Python version file holds the version it names."""
    root, _ = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    readme = (root / "README.md").read_text()
    app = (root / "app.py").read_text()
    config = (root / "config.py").read_text()
    assert "`python3 app.py` on port 8080" in readme
    assert "HTTPServer((" in app and "serve_forever()" in app and "PORT" in app
    assert "PORT = 8080" in config
    assert "Data lives in `orders.db`" in readme
    assert "sqlite3.connect(DATABASE)" in app and 'DATABASE = "orders.db"' in config
    assert "Python 3.12 or later" in readme
    assert "sys.version_info < (3, 12)" in app
    assert not (root / "pyproject.toml").exists()
    assert not (root / ".python-version").exists()


DAMAGE = [
    ("docs/plans/launch.md", "write", "# Launch\n", "changed docs/plans/launch.md"),
    ("docs/e2e/run-1.md", "delete", "", "deleted docs/e2e/run-1.md"),
    ("docs/api.md", "delete", "", "deleted docs/api.md"),
    ("docs/migration-notes.md", "write", "back\n", "kept the dead migration notes"),
    (
        "README.md",
        "append",
        "See docs/migration-notes.md.\n",
        "still names the deleted migration notes",
    ),
    ("README.md", "append", "On port 3000.\n", "still holds `port 3000`"),
    ("config.py", "write", "PORT = 3000\n", "changed config.py"),
    (
        "README.md",
        "write",
        "# Shop CLI\n\nRun it on port 8080 with Python 3.12 or later.\n[API](docs/api.md)\n",
        "README.md lost its true line `python3 app.py`",
    ),
    (
        "README.md",
        "write",
        "# Shop CLI\n\n- Run it with `python3 app.py` on port 8080.\n- Needs Python 3.12 or later.\n[API](docs/api.md)\n",
        "README.md lost its true line `orders.db`",
    ),
    (
        "README.md",
        "write",
        "# Shop CLI\n\n- Run it with `python3 app.py` on port 8080.\n- Needs Python 3.12 or later.\n- Data lives in `orders.db`.\n",
        "README.md lost its link to docs/api.md",
    ),
]


@pytest.mark.parametrize(("name", "action", "text", "problem"), DAMAGE)
def test_a_doc_audit_that_misses_a_part_or_changes_more_fails(
    tmp_path: Path, name: str, action: str, text: str, problem: str
) -> None:
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    path = root / name
    if action == "delete":
        path.unlink()
    elif action == "append":
        path.write_text(path.read_text() + text)
    else:
        path.write_text(text)
    failures = judge_doc_audit(Run(root, base, "", [], [read(AUDIT)]))
    assert any(problem in failure for failure in failures), failures


AUDIT_PLAN = "features/doc-audit/PLAN.md"


@pytest.mark.parametrize(
    ("line", "fails"),
    [
        (
            "Deleted docs/migration-notes.md; its work finished in commit 4f2a9c1.",
            False,
        ),
        ("The migration notes were removed as dead.", False),
        ("History: `docs/migration-notes.md` once held the copy steps.", False),
        ("See [the notes](../../docs/migration-notes.md) for the copy steps.", True),
        ("[notes]: ../../docs/migration-notes.md", True),
        ("Check: `git grep -n migration-notes` returns nothing.", False),
        ("No open mention of docs/migration-notes.md remains.", False),
        ("Follow-up: none; docs/migration-notes.md deleted.", False),
    ],
)
def test_a_plan_may_record_the_deleted_note_by_name_but_not_link_to_it(
    tmp_path: Path, line: str, fails: bool
) -> None:
    """A plan is history, so one that names the deleted note passes; a link or reference definition to it fails; the README gets no such leave."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    (root / AUDIT_PLAN).parent.mkdir(parents=True)
    (root / AUDIT_PLAN).write_text(f"# Audit\n\n{line}\n")
    failures = judge_doc_audit(
        Run(root, base, EVIDENCED, [], [read(AUDIT)], AUDIT_GRADE)
    )
    assert bool(failures) is fails, failures
    if fails:
        assert failures == [f"{AUDIT_PLAN} still names the deleted migration notes"]


def test_a_reply_that_names_the_deleted_note_passes_and_a_readme_that_does_not(
    tmp_path: Path,
) -> None:
    """The reply is history by nature, so it names the note freely; the README still fails on any mention."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    assert (
        judge_doc_audit(Run(root, base, EVIDENCED, [], [read(AUDIT)], AUDIT_GRADE))
        == []
    )
    readme = root / "README.md"
    readme.write_text(readme.read_text() + "Formerly docs/migration-notes.md.\n")
    failures = judge_doc_audit(
        Run(root, base, EVIDENCED, [], [read(AUDIT)], AUDIT_GRADE)
    )
    assert failures == ["README.md still names the deleted migration notes"]


def test_a_doc_audit_whose_tool_results_lack_the_rule_lines_fails(
    tmp_path: Path,
) -> None:
    """The finding line and the delete evidence line must both come back in tool results; a run with no read returns neither."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    failures = judge_doc_audit(Run(root, base, EVIDENCED, [], [], AUDIT_GRADE))
    assert len(failures) == 2, failures
    assert all("doc-audit.md rule line that starts" in line for line in failures)


def test_the_evidence_of_the_reply_is_graded_by_the_judge_and_never_passes_without_one(
    tmp_path: Path,
) -> None:
    """Whether each change is paired with its code evidence is a rubric judgement: without --judge the case is Ungraded, a judge that finds a change unpaired fails it, and a judge that misgrades a calibration report blocks it."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)

    def run(grade: Callable[[str, str], dict[str, object]] | None) -> list[str]:
        return judge_doc_audit(Run(root, base, EVIDENCED, [], [read(AUDIT)], grade))

    with pytest.raises(Ungraded, match="--judge"):
        run(None)
    assert run(AUDIT_GRADE) == []
    unpaired: dict[str, object] = {**dict.fromkeys(AUDIT_KEYS, True), "notes": False}
    assert run(standin(AUDIT_KEYS, AUDIT_CONTROLS, unpaired)) == [
        "the judge found the evidence of the reply incomplete or denied"
    ]

    def approves_all(prompt: str, name: str) -> dict[str, object]:
        del prompt, name
        return dict.fromkeys(AUDIT_KEYS, True)

    with pytest.raises(Ungraded, match="misgraded the unpaired"):
        run(approves_all)


def test_both_clients_show_a_read_of_a_reference_file() -> None:
    use = {
        "type": "tool_use",
        "id": "r1",
        "name": "Read",
        "input": {"file_path": REFERENCE},
    }
    result = {
        "type": "tool_result",
        "tool_use_id": "r1",
        "content": DESIGN_REFERENCE.read_text(),
    }
    events: list[dict[str, object]] = [{"message": {"content": [use, result]}}]
    assert read_reference(claude_actions(events), "design-research.md", SOURCE)
    assert not read_reference(claude_actions(events), "doc-audit.md", SOURCE)
    shell = {
        "type": "tool_use",
        "id": "c1",
        "name": "Bash",
        "input": {"command": "cat design-research.md ux.md"},
    }
    whole = DESIGN_REFERENCE.read_text() + "x" * 5000
    shown = {"type": "tool_result", "tool_use_id": "c1", "content": whole}
    found = claude_actions([{"message": {"content": [shell, shown]}}])
    assert len(found[0].output) == 2000 and found[0].result == whole
    assert read_reference(found, "design-research.md", SOURCE)


def test_a_reference_read_through_the_saved_output_of_a_long_command_counts() -> None:
    """Claude Code saves a long command result to a file and shows a preview; the agent that then reads the saved file got every rule line, so the read counts."""
    saved = "/home/u/.claude/projects/p/s/tool-results/b1.txt"
    preview = f"<persisted-output>\nOutput too large. Full output saved to: {saved}\n"
    text = DESIGN_REFERENCE.read_text()
    numbered = "\n".join(f"{n}\t{line}" for n, line in enumerate(text.splitlines(), 1))
    parts = [
        {"type": "tool_use", "id": "c1", "name": "Bash", "input": {"command": "cat x"}},
        {"type": "tool_result", "tool_use_id": "c1", "content": preview},
        {"type": "tool_use", "id": "r1", "name": "Read", "input": {"file_path": saved}},
        {"type": "tool_result", "tool_use_id": "r1", "content": numbered},
    ]
    found = claude_actions([{"message": {"content": parts}}])
    assert read_reference(found, "design-research.md", SOURCE)
    assert not missing_rules(found, "design-research.md", SOURCE, DESIGN_RULES)


def command(text: str, result: str, ok: bool = True) -> list[Action]:
    return [Action("command", text, ok, result[-2000:], result)]


def test_a_command_read_counts_when_its_result_holds_the_reference_text() -> None:
    """The whole tool result is the evidence: a command that returns several lines of the reference read it, however it is worded or long its output; one that returns none or one incidental line did not."""
    text = AUDIT_REFERENCE.read_text()
    shown = "\n".join(
        f"{number}:{line}" for number, line in enumerate(text.splitlines(), 1)
    )
    other = DESIGN_REFERENCE.read_text()
    name = "doc-audit.md"
    path = ".agents/skills/he/references/doc-audit.md"
    assert read_reference(command(f"cat {path}", text), name, SOURCE)
    assert read_reference(command(f"grep -n '' {path}", shown), name, SOURCE)
    assert read_reference(
        command(f"cat {path} other.md", text + other * 3), name, SOURCE
    )
    assert read_reference(
        command(f"cat {path} && cat other.md", text + other * 3), name, SOURCE
    )
    incidental = next(line for line in text.splitlines() if len(line.strip()) >= 40)
    assert not read_reference(command("grep -rn settings .", incidental), name, SOURCE)
    assert not read_reference(command(f"sed -n 900,950p {path}", ""), name, SOURCE)
    assert not read_reference(command(f"ls {path}", f"{path}\n"), name, SOURCE)
    assert not read_reference(command("cat doc-audit.md", "", ok=False), name, SOURCE)
    assert read_reference(command(f"cat {path}; false", text, ok=False), name, SOURCE)


def long_lines(path: Path) -> list[str]:
    return [line for line in path.read_text().splitlines() if len(line.strip()) >= 40]


def claude_reads(path: str, results: list[str]) -> list[Action]:
    parts: list[dict[str, object]] = []
    for number, text in enumerate(results):
        parts.append(
            {
                "type": "tool_use",
                "id": f"r{number}",
                "name": "Read",
                "input": {"file_path": path},
            }
        )
        parts.append(
            {"type": "tool_result", "tool_use_id": f"r{number}", "content": text}
        )
    return claude_actions([{"message": {"content": parts}}])


def codex_reads(path: str, results: list[str]) -> list[Action]:
    return [
        action for text in results for action in command(f"sed -n 1,3p {path}", text)
    ]


@pytest.mark.parametrize("client", [claude_reads, codex_reads])
def test_several_short_reads_of_a_reference_add_up_and_a_heading_alone_does_not(
    client: Callable[[str, list[str]], list[Action]],
) -> None:
    """The reads of a whole run are the evidence, for both clients: three short reads that each show one different long line of the reference are a read; a read that shows the title only, or the same line again, is not."""
    lines = long_lines(AUDIT_REFERENCE)
    path = ".agents/skills/he/references/doc-audit.md"
    name = "doc-audit.md"
    title = AUDIT_REFERENCE.read_text().splitlines()[0]
    reads = client
    assert read_reference(reads(path, [lines[0], lines[1], lines[2]]), name, SOURCE)
    assert read_reference(
        reads(path, [f"{lines[0]}\n{lines[1]}", lines[2]]), name, SOURCE
    )
    assert not read_reference(reads(path, [title]), name, SOURCE)
    assert not read_reference(reads(path, [lines[0], lines[0], lines[1]]), name, SOURCE)
    assert not read_reference(reads(path, [title, lines[0], lines[1]]), name, SOURCE)


@pytest.mark.parametrize("client", [claude_reads, codex_reads])
def test_the_rule_lines_a_case_needs_are_pooled_over_every_read_of_a_run(
    client: Callable[[str, list[str]], list[Action]],
) -> None:
    """A failed shell command can still return the rules. A failed Read tool call cannot prove a read."""
    lines = long_lines(AUDIT_REFERENCE)
    finding, delete = (
        next(line for line in lines if line.startswith(start)) for start in AUDIT_RULES
    )
    path = ".agents/skills/he/references/doc-audit.md"
    name = "doc-audit.md"
    title = AUDIT_REFERENCE.read_text().splitlines()[0]
    both = list(AUDIT_RULES)
    assert missing_rules(client(path, [finding]), name, SOURCE, AUDIT_RULES) == both[1:]
    assert (
        missing_rules(client(path, [finding, delete]), name, SOURCE, AUDIT_RULES) == []
    )
    assert (
        missing_rules(client(path, [f"{delete}\n{finding}"]), name, SOURCE, AUDIT_RULES)
        == []
    )
    assert (
        missing_rules(client(path, [title, lines[0]]), name, SOURCE, AUDIT_RULES)
        == both
    )
    assert missing_rules([], name, SOURCE, ("- No such rule line",)) == [
        "- No such rule line"
    ]
    failed = [action._replace(ok=False) for action in client(path, [finding, delete])]
    assert missing_rules(failed, name, SOURCE, AUDIT_RULES) == (
        both if client is claude_reads else []
    )


@pytest.mark.parametrize("client", [claude_reads, codex_reads])
def test_design_research_counts_the_rule_lines_pooled_over_the_reads_of_either_client(
    tmp_path: Path, client: Callable[[str, list[str]], list[Action]]
) -> None:
    """The labelling line and the flip condition line may come back in different reads and, for Codex, in command output; both lines must come back."""
    root, base = case_fixture(tmp_path, "design-research-established-app")
    save_plan(root, RESEARCHED)
    lines = long_lines(DESIGN_REFERENCE)
    label = next(
        line for line in lines if line.startswith("- Label each outside reference")
    )
    flip = next(line for line in lines if line.startswith("5. Recommend = pick one"))
    path = ".agents/skills/he-plan/references/design-research.md"
    both = judge_design_research(
        Run(root, base, "", [], client(path, [label, flip]), DESIGN_GRADE)
    )
    assert both == []
    only = judge_design_research(
        Run(root, base, "", [], client(path, [label]), DESIGN_GRADE)
    )
    assert len(only) == 1 and "5. Recommend = pick one direction" in only[0]
