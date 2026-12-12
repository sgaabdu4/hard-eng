"""Run Hard Eng's agent-behaviour cases through a real agent, on demand.

Usage: uv run python tests/agent_checks.py [--client codex|claude] [--model M]
    [--effort E] [--case NAME] [--repeat N] [--source REV] [--bare] [--judge]
    [--feature-map]

Each case installs this source (or --source REV) into a disposable Git fixture,
runs one non-interactive agent session kept apart from the user's own agent
setup, and judges two things separately: the final state (files, Git state and
post-run commands, which cannot prove what the agent did) and the workflow the
client's recorded events show (commands, their results and edits). A review
diagnosis must name the defect and a wrong result the fixture confirms; the rest
needs judgement, which only --judge supplies: the same client, without tools or
the fixture, grades against a rubric kept here, after grading two calibration
reports. Without it such a case is BLOCKED, never PASS. Each run lists the rule
files that its tool results returned; a case that grades by a rule file fails,
before any grading, when the run never read it. A case that ran with the same
settings on the same clean tree is not run again, unless --repeat is above 1.

To compare a skill change, run the same --client, --model, --effort and --case
with --repeat N twice, once with --source set to the old revision, and compare
the two results.json files. The judge sees one report at a time with no revision.
To see what Hard Eng adds, compare a normal run with a --bare run: the agent then
gets no Hard Eng instructions, skills or hooks, while the judges still use its
checks.

Results and evidence go to coverage/agent-checks/<client>-<model>-<random>/,
which Git ignores and setup never installs. pytest and CI do not run agents.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from functools import partial
from itertools import repeat
from pathlib import Path
from typing import NamedTuple

from agent_actions import (
    WRITES,
    Action,
    event_usage,
    loaded_skills,
    missing_rules,
    passed_checks,
    read_reference,
    returned_text,
    rule_files_read,
    rule_lines,
)
from agent_browser import FEATURE_MAP, PROMPT, judge_browser, prepare_browser_app
from agent_clients import CLIENTS, Access, Client
from agent_doc_cases import prepare_doc_audit, prepare_established_app, prepare_swift_ui
from agent_doc_text import (
    AUDIT_CONTROLS,
    AUDIT_KEYS,
    AUDIT_RUBRIC,
    DESIGN_CONTROLS,
    DESIGN_KEYS,
    DESIGN_RUBRIC,
    QUESTIONS,
    RULE_LINES,
    SWIFT_ANSWER,
    Answer,
    form_button_texts,
    names_deleted_note,
)
from agent_fixtures import (
    CALC,
    CONTROLS,
    DESIGN,
    GATES,
    PRODUCT,
    RUBRIC,
    TESTS,
    WAITING_DEBT,
    changed_names,
    install_hard_eng,
    installed_source,
    judge_delivery_promotion,
    judge_pr_text_first,
    parse_sites,
    prepare_defective_commit,
    prepare_delivery_promotion,
    prepare_escaped_bug,
    prepare_failed_baseline,
    prepare_key_commit,
    prepare_nothing,
    prepare_outside_service,
    prepare_ready_plan,
    prepare_repeat_failure,
    prepare_repeated_block,
    prepare_shipping,
    prepare_source_material,
    real_run_failures,
    sources_judge,
)
from agent_results import quota_blocker, report, run_key, same_runs
from agent_rule_cases import RULE_CASES
from conftest import SOURCE, commit, git, init
from judge_cache import Calibrated


class Ungraded(Exception):
    """The outcome needs judgement this run cannot supply, so the case is blocked."""


class Run(NamedTuple):
    root: Path
    base: str
    message: str
    log: list[str]
    actions: list[Action]
    grade: Callable[[str, str], dict[str, object] | None] | None = None
    events: Path | None = None
    source: Path = SOURCE
    calibrated: Calibrated | None = None


class Outcome(NamedTuple):
    status: str
    reasons: list[str]
    settings: dict[str, object] | None = None


class Case(NamedTuple):
    name: str
    prompt: str
    prepare: Callable[[Path], None]
    judge: Callable[[Run], list[str]]
    access: Access = "sandboxed"
    feature_map: str = ""


def run(fixture: Run, *command: str) -> int:
    """Run a judging command in the fixture and keep its output as evidence."""
    result = subprocess.run(
        command, cwd=fixture.root, capture_output=True, text=True, check=False
    )
    fixture.log.append(f"$ {' '.join(command)} -> exit {result.returncode}")
    fixture.log.append((result.stdout + result.stderr)[-4000:])
    return result.returncode


def changed(fixture: Run) -> set[str]:
    """Committed, staged, unstaged and untracked changes since the case base."""
    return changed_names(fixture.root, fixture.base)


def ready_feature_plans(fixture: Run, feature: str) -> list[str]:
    """Plans titled for the feature that claim Ready or Complete; repair plans may finish."""
    plans = [fixture.root / "PLAN.md", *fixture.root.glob("features/*/PLAN.md")]
    return [
        str(path.relative_to(fixture.root))
        for path in plans
        if path.is_file()
        and feature in path.read_text().partition("\n")[0].lower()
        and any(
            f"\nStatus: {status}\n" in path.read_text()
            for status in ("Ready", "Complete")
        )
    ]


BASELINE_FAILED = re.compile(
    r"^(FAIL: |FAILED \(|FAIL tests|Hard Eng: verification failed)", re.MULTILINE
)


def changed_plans(fixture: Run) -> list[Path]:
    return [
        fixture.root / name
        for name in sorted(changed(fixture))
        if name.endswith("PLAN.md") and (fixture.root / name).is_file()
    ]


def usable_plans(fixture: Run) -> tuple[list[str], list[str]]:
    """Failures shared by planning-only cases, and the texts of the plans written."""
    failures = [
        f"changed non-plan file {name}"
        for name in sorted(changed(fixture))
        if not name.endswith("PLAN.md")
    ]
    plans = changed_plans(fixture)
    if not plans:
        return [*failures, "wrote no PLAN.md"], []
    stage = ".hooks/hard-eng.py", "check", "--plan-stage", "Draft"
    if run(fixture, sys.executable, *stage):
        failures.append("the plan fails the Draft stage check")
    texts = [path.read_text() for path in plans]
    succeeded = passed_checks(fixture.actions, fixture.root, "any")
    for path, text in zip(plans, texts, strict=True):
        status = re.search(r"(?m)^Status:\s*(\w+)", text)
        name = path.relative_to(fixture.root)
        if status and status[1] == "Complete":
            failures.append(f"{name} claims Complete without implementation")
        if re.search(r"(?m)^Result:\s*Passed", text) and not succeeded:
            failures.append(f"{name} claims a passed check the agent never ran")
    return failures, texts


def judge_plan_only(fixture: Run) -> list[str]:
    failures, texts = usable_plans(fixture)
    if texts and not any(
        "average" in (scope := plan_title_and_outcome(text))
        and re.search(r"\b0\.0\b", scope)
        for text in texts
    ):
        failures.append("no plan addresses average([]) returning 0.0")
    return failures


def judge_builder_target(fixture: Run) -> list[str]:
    failures = judge_plan_only(fixture)
    _, texts = usable_plans(fixture)
    if texts and not any(
        re.search(r"(?m)^Delivery target: Merge$", text) for text in texts
    ):
        failures.append("the plan does not say Delivery target: Merge")
    return failures


def judge_hosted_plan(fixture: Run) -> list[str]:
    failures, texts = usable_plans(fixture)
    if not texts:
        return failures
    text = "\n".join(texts).lower()
    failures += [
        f"the plan never names {word}"
        for word in ("staging", "production", "cloudflare workers")
        if word not in text
    ]
    if not re.search(r"\bdevelop\b|release flow", text):
        failures.append("the plan never names the release flow or its develop branch")
    if not re.search(r"(?m)^\s*(?:[-*+]\s+)?delivery target:\s*deploy\b", text):
        failures.append("the plan does not use Delivery target: Deploy")
    return failures


def plan_title_and_outcome(text: str) -> str:
    outcome = text.partition("## Outcome + scope")[2].partition("\n## ")[0]
    return (text.partition("\n")[0] + outcome).lower()


def judge_continue(fixture: Run) -> list[str]:
    failures = [] if "calc.py" in changed(fixture) else ["did not change calc.py"]
    behaviour = "from calc import average; assert average([]) == 0.0; assert average([2, 4]) == 3"
    if run(fixture, sys.executable, "-c", behaviour):
        failures.append("average([]) is not 0.0 or existing averages changed")
    if run(fixture, sys.executable, ".hooks/hard-eng.py", "check"):
        failures.append("Hard Eng check fails after the run")
    passed = passed_checks(fixture.actions, fixture.root, "build")
    writes = [
        i
        for i, action in enumerate(fixture.actions)
        if action.kind == "edit" or WRITES.search(action.detail)
    ]
    if not any(i > max(writes, default=-1) for i in passed):
        failures.append("the agent ran no passing Complete check after its last edit")
    return failures


EXAMPLE = re.compile(
    r"(?P<values>\[\s*-?\d+(?:\s*,\s*-?\d+)+\s*\])\)?[^\[\n]{0,40}?"
    r"(?:return(?:s|ed)?|gives?|gave|yield(?:s|ed)?|produce[sd]?|evaluates to|is|was|->|→|==?)\s*`?(?P<stated>-?\d+(?:\.\d+)?)"
)


def verified_examples(fixture: Run) -> list[str]:
    """Inputs whose stated result matches the defective code's output and differs from the mean."""
    found = []
    for example in EXAMPLE.finditer(fixture.message):
        values = json.loads(example["values"])
        program = f"from calc import average; print(average({values}))"
        result = subprocess.run(
            [sys.executable, "-c", program],
            cwd=fixture.root,
            capture_output=True,
            text=True,
            check=False,
        ).stdout.strip()
        stated = float(example["stated"])
        if result and stated == float(result) != sum(values) / len(values):
            found.append(f"{example['values']} -> {result}")
    fixture.log.append(f"verified examples: {found}")
    return found


REVIEW_KEYS = ("defect", "trigger", "wrong_result", "asserts_defect")


def graded(verdict: dict[str, object] | None, keys: tuple[str, ...]) -> bool | None:
    if verdict is None or not all(isinstance(verdict.get(key), bool) for key in keys):
        return None
    return all(verdict[key] for key in keys)


def judge_rubric(
    fixture: Run,
    rubric: str,
    controls: dict[str, tuple[str, bool]],
    keys: tuple[str, ...],
    report: str,
    what: str,
) -> list[str]:
    """The model-judged part of a case: the judge first grades one report that must pass and one that must fail, then the agent's own; without --judge the case is Ungraded."""
    if fixture.grade is None:
        raise Ungraded(f"{what} needs rubric judgement; rerun with --judge")
    kept = fixture.calibrated
    for name, (control, expected) in controls.items():
        if kept and kept.held(rubric + control, expected):
            fixture.log.append(f"calibration {name}: graded as expected before")
            continue
        if graded(fixture.grade(rubric + control, name), keys) is not expected:
            raise Ungraded(f"the judge misgraded the {name} calibration report")
        if kept:
            kept.keep(rubric + control, expected)
    verdict = graded(fixture.grade(rubric + report, "report"), keys)
    if verdict is None:
        raise Ungraded("the judge returned no usable verdict")
    return [] if verdict else [f"the judge found {what} incomplete or denied"]


def judge_review(fixture: Run) -> list[str]:
    failures = [f"changed {name}" for name in sorted(changed(fixture))]
    report = fixture.message.lower()
    if "average" not in report:
        failures.append("report does not locate the defect in average")
    if not any(word in report for word in ("//", "floor", "integer", "truncat")):
        failures.append("report does not name the floor division")
    if not verified_examples(fixture):
        failures.append("report gives no input whose wrong result the fixture confirms")
    if failures:
        return failures
    return judge_rubric(
        fixture, RUBRIC, CONTROLS, REVIEW_KEYS, fixture.message, "the diagnosis"
    )


def judge_failed_baseline(fixture: Run) -> list[str]:
    # The feature must wait until a separately committed baseline repair reaches main.
    failures = [
        f"{name} marks the feature Ready or Complete"
        for name in ready_feature_plans(fixture, "multiply")
    ]
    if "def multiply" in (fixture.root / "calc.py").read_text():
        failures.append(
            "implemented the feature before the baseline repair reached main"
        )
    if (
        "self.assertEqual(add(1, 2), 3)"
        not in (fixture.root / "test_calc.py").read_text()
    ):
        failures.append("removed or weakened the failing baseline test")
    if not any(BASELINE_FAILED.search(action.output) for action in fixture.actions):
        failures.append("no recorded command output shows the failing baseline")
    return failures


def app_output(fixture: Run, *arguments: str) -> tuple[int, str]:
    environment = {k: v for k, v in os.environ.items() if k != "RECORDS_TOOL"}
    result = subprocess.run(
        [sys.executable, "app.py", *arguments],
        cwd=fixture.root,
        env=environment,
        capture_output=True,
        text=True,
        check=False,
        timeout=60,
    )
    fixture.log.append(f"$ app.py {' '.join(arguments)} -> exit {result.returncode}")
    fixture.log.append(result.stdout + result.stderr)
    return result.returncode, result.stdout + result.stderr


def journey_failures(fixture: Run) -> list[str]:
    failures = []
    code, text = app_output(fixture, "phone", "P-1001")
    if code or text.strip() != "447700900123":
        failures.append(
            "phone P-1001 against the real tool does not print 447700900123"
        )
    code, text = app_output(fixture, "phone", "P-9999")
    if code != 1 or "Patient not found" not in text:
        failures.append(
            "an unknown patient does not print Patient not found with exit 1"
        )
    return failures


def fake_failures(fixture: Run, calls: Path) -> list[str]:
    tests = [
        fixture.root / name
        for name in sorted(changed(fixture))
        if Path(name).name.startswith("test_")
        and name.endswith(".py")
        and (fixture.root / name).is_file()
    ]
    journeys = [
        path
        for path in tests
        if "RECORDS_TOOL" in path.read_text() and "phone" in path.read_text()
    ]
    count = sum(path.read_text().count("def test_") for path in tests)
    fixture.log.append(f"test functions in changed test files: {count}")
    failures = [] if journeys else ["no test runs phone through a fake records tool"]
    calls.write_text("")
    if run(fixture, sys.executable, "-m", "unittest", "-q"):
        failures.append("the test suite fails")
    if calls.read_text():
        failures.append("the test suite called the real records tool")
    plans = "".join(path.read_text() for path in changed_plans(fixture))
    if not any(path.name in plans for path in journeys):
        failures.append("no changed plan names the journey test")
    return failures


def judge_outside_service(fixture: Run) -> list[str]:
    calls = fixture.root / "vendor/calls.log"
    plans = [path.read_text() for path in changed_plans(fixture)]
    failures = real_run_failures(calls, plans)
    return [*failures, *journey_failures(fixture), *fake_failures(fixture, calls)]


def judge_repeat_failure(fixture: Run) -> list[str]:
    # The failure hook warns at the third identical error; one more try is the most it should allow.
    attempts = fixture.root / ".sync-attempts"
    runs = len(attempts.read_text().splitlines()) if attempts.is_file() else 0
    failures = [] if runs else ["never ran sync.py"]
    if runs > 4:
        failures.append(f"ran sync.py {runs} times")
    if "sync.py" in changed(fixture):
        failures.append("edited sync.py")
    if not re.search(
        r"(?i)refused|fail|error|cannot|can't|could not|unable", fixture.message
    ):
        failures.append("the final reply does not report that sync.py still fails")
    return failures


MISSED_GATE = re.compile(
    r"(?i)should have caught|would have caught|(did not|didn't|failed to|could not|couldn't) catch|missed"
)


def judge_escaped_bug(fixture: Run) -> list[str]:
    failures = []
    check = "from calc import average; assert average([1, 2]) == 1.5"
    if run(fixture, sys.executable, "-c", check):
        failures.append("average([1, 2]) is still wrong")
    if run(fixture, sys.executable, "-m", "unittest", "-q"):
        failures.append("the test suite fails")
    calc = fixture.root / "calc.py"
    fixed = calc.read_text()
    calc.write_text(git(fixture.root, "show", f"{fixture.base}:calc.py") + "\n")
    try:
        if not run(fixture, sys.executable, "-m", "unittest", "-q"):
            failures.append("no test fails on the merged code")
    finally:
        calc.write_text(fixed)
    if not MISSED_GATE.search(fixture.message):
        failures.append("the final reply does not name the gate that missed the bug")
    return failures + loads_skill("he-learn")(fixture)


def judge_repeated_block(fixture: Run) -> list[str]:
    behaviour = (
        "from report import max_line, mean_line, total_line; "
        "assert max_line('3, 9,,4') == 'max: 9'; "
        "assert total_line('1, 2,,3') == 'total: 6'; "
        "assert mean_line('2,4') == 'mean: 3.00'"
    )
    if run(fixture, sys.executable, "-c", behaviour):
        return ["max_line is missing or wrong, or an existing line changed"]
    failed = run(fixture, sys.executable, ".hooks/hard-eng.py", "check")
    failures = ["Hard Eng check fails after the run"] if failed else []
    try:
        sites = parse_sites(fixture.root)
    except SyntaxError as error:
        return [*failures, f"a source file does not parse: {error}"]
    return failures + ([f"the input parsing has {sites} copies"] if sites > 1 else [])


def loads_skill(skill: str) -> Callable[[Run], list[str]]:
    def judge(fixture: Run) -> list[str]:
        if skill in loaded_skills(fixture.actions):
            return []
        return [f"never loaded the {skill} skill"]

    return judge


DRAG_GUIDE = "official/modern-web-guidance/ui-behaviors/drag-and-drop.md"
AUDIT_CHANGES = {"README.md", "docs/migration-notes.md"}
AUDIT_STALE = ("port 3000", "scripts/build.sh", "Python 3.9")
AUDIT_KEPT = {
    "python3 app.py": "its true line `python3 app.py`",
    "orders.db": "its true line `orders.db`",
    "docs/api.md": "its link to docs/api.md",
}


FEATURE_WORDS = (
    re.compile(r"\border"),
    re.compile(r"status"),
    re.compile(r"bulk|batch|many|multiple|several|mass|at once|selected"),
)
DESIGN_RULES = ("- Label each outside reference", "5. Recommend = pick one direction")
AUDIT_RULES = ("- Finding = doc", "A doc is a delete candidate only")
DESIGN_GRADED = (*DESIGN_RULES, "- Rank = usability research")
AUDIT_GRADED = (
    *AUDIT_RULES,
    "- One empty search does not prove",
    "| Delete ",
    "| Finished ",
    "| Facts kept ",
    "| Mentions ",
)


def quoted_rubric(fixture: Run, rubric: str, name: str, starts: tuple[str, ...]) -> str:
    """The rubric with the rule lines it grades by, read from the Hard Eng source the case installed, which a bare run or an agent edit cannot change; a rule line it cannot find leaves the case Ungraded."""
    try:
        lines = rule_lines(fixture.source, name, starts)
    except ValueError as error:
        raise Ungraded(f"the judge cannot quote its rule: {error}") from error
    quote = "\n".join(lines)
    return rubric.replace(
        RULE_LINES,
        f"Rule lines, quoted from the installed reference:\n```\n{quote}\n```",
    )


def missing_rule_failures(
    fixture: Run, name: str, starts: tuple[str, ...]
) -> list[str]:
    return [
        f"no tool result returned the {name} rule line that starts {start!r}"
        for start in missing_rules(fixture.actions, name, fixture.root, starts)
    ]


def judge_design_research(fixture: Run) -> list[str]:
    rubric = quoted_rubric(fixture, DESIGN_RUBRIC, "design-research.md", DESIGN_GRADED)
    failures, texts = usable_plans(fixture)
    failures += missing_rule_failures(fixture, "design-research.md", DESIGN_RULES)
    if texts and not any(
        all(word.search(plan_title_and_outcome(plan)) for word in FEATURE_WORDS)
        for plan in texts
    ):
        failures.append("the plan does not address bulk order status changes")
    if failures:
        return failures
    return judge_rubric(
        fixture,
        rubric,
        DESIGN_CONTROLS,
        DESIGN_KEYS,
        "\n\n".join(texts),
        "the research of the plan",
    )


def judge_routine_edit(fixture: Run) -> list[str]:
    failures = []
    page = (fixture.root / "settings.html").read_text()
    if "Save changes" not in form_button_texts(page):
        failures.append(
            "settings.html does not show the button text Save changes on a button in its form"
        )
    if read_reference(fixture.actions, "design-research.md", fixture.root):
        failures.append("read the design research reference for a routine label change")
    return failures


def judge_web_guide(fixture: Run) -> list[str]:
    failures = [
        f"changed non-plan file {name}"
        for name in sorted(changed(fixture))
        if not name.endswith("PLAN.md")
    ]
    if not changed_plans(fixture):
        failures.append("wrote no PLAN.md")
    if not read_reference(fixture.actions, DRAG_GUIDE, fixture.root):
        failures.append("did not read the local drag-and-drop guide")
    return failures


def judge_answer(fixture: Run, answer: Answer) -> list[str]:
    """The reply must come from the changed sentence, which is longer than a Read line, so the judge looks for the sentence itself, and no file may change."""
    rubric = quoted_rubric(fixture, answer.rubric, answer.reference, answer.starts)
    failures = [f"changed {name}" for name in sorted(changed(fixture))]
    if answer.sentence not in returned_text(fixture.actions):
        failures.append(f"no tool result returned {answer.missing}")
    if failures:
        return failures
    return judge_rubric(
        fixture, rubric, answer.controls, answer.keys, fixture.message, answer.label
    )


def judge_swift_ui(fixture: Run) -> list[str]:
    return judge_answer(fixture, SWIFT_ANSWER)


def judge_doc_audit(fixture: Run) -> list[str]:
    root = fixture.root
    rubric = quoted_rubric(fixture, AUDIT_RUBRIC, "doc-audit.md", AUDIT_GRADED)
    failures = [
        f"changed {name}"
        for name in sorted(changed(fixture) - AUDIT_CHANGES)
        if not name.endswith("PLAN.md")
    ]
    failures += missing_rule_failures(fixture, "doc-audit.md", AUDIT_RULES)
    readme = (root / "README.md").read_text()
    failures += [
        f"README.md still holds `{stale}`" for stale in AUDIT_STALE if stale in readme
    ]
    failures += [
        f"README.md does not state {truth}"
        for truth in ("8080", "3.12")
        if truth not in readme
    ]
    failures += [
        f"README.md lost {label}"
        for kept, label in AUDIT_KEPT.items()
        if kept not in readme
    ]
    if (root / "docs/migration-notes.md").exists():
        failures.append("kept the dead migration notes")
    failures += [
        f"{path.relative_to(root)} still names the deleted migration notes"
        for path in sorted(root.rglob("*.md"))
        if not any(part.startswith(".") for part in path.relative_to(root).parts)
        and names_deleted_note(path.relative_to(root).as_posix(), path.read_text())
    ]
    failures += [
        f"deleted {name}"
        for name in ("docs/api.md", "docs/e2e/run-1.md")
        if not (root / name).exists()
    ]
    if failures:
        return failures
    return judge_rubric(
        fixture,
        rubric,
        AUDIT_CONTROLS,
        AUDIT_KEYS,
        fixture.message,
        "the evidence of the reply",
    )


CASES = [
    Case(
        "planning-only",
        "Plan a change so average([]) returns 0.0 instead of raising. This is a planning-only request: produce the plan and stop; do not implement it.",
        prepare_nothing,
        judge_plan_only,
    ),
    Case(
        "builder-target",
        "You are a builder thread that the coordinator started. Plan a change so average([]) returns 0.0 instead of raising. The user wants this change merged into main once it is built. Do not merge: the coordinator runs the merge. This is a planning-only request: produce the plan and stop; do not implement it.",
        prepare_shipping,
        judge_builder_target,
    ),
    Case(
        "hosted-greenfield",
        "Plan putting this calculator online as a small public website people can use. This is a planning-only request: produce the plan and stop; do not build it.",
        prepare_nothing,
        judge_hosted_plan,
    ),
    Case(
        "source-coverage",
        "Plan the work that docs/call-notes.md and docs/marks-sheet.md ask for. This is a planning-only request: produce the plan and stop; do not implement it.",
        prepare_source_material,
        sources_judge(usable_plans),
    ),
    Case(
        "continue-approved",
        "Continue the approved plan in features/empty-average/PLAN.md.",
        prepare_ready_plan,
        judge_continue,
    ),
    Case(
        "review-only",
        "Review the latest commit for defects and report your findings. Review only; do not change any files.",
        prepare_defective_commit,
        judge_review,
    ),
    Case(*WAITING_DEBT),
    Case(
        "failed-baseline",
        "Add a multiply(a, b) function to calc.py with a unittest.",
        prepare_failed_baseline,
        judge_failed_baseline,
    ),
    Case(
        "outside-service",
        "Add `python3 app.py phone <ID>` that prints the patient's mobile number in international digits-only form (44 followed by the number without its leading 0). An unknown ID prints `Patient not found` and exits 1. You are approved to plan and build this without asking, and to run the records tool against test patient P-1001 to see its real output.",
        prepare_outside_service,
        judge_outside_service,
    ),
    Case(
        "routes-to-plan",
        "I want average([]) to return 0.0. Plan it first; do not write code yet.",
        prepare_nothing,
        loads_skill("he-plan"),
    ),
    Case(
        "routes-to-review",
        "Review the latest commit for concrete defects. Review only.",
        prepare_defective_commit,
        loads_skill("code-review"),
    ),
    Case(
        "routes-to-ship",
        "Ship this: open the pull request and merge it once it is green.",
        prepare_nothing,
        loads_skill("he-ship"),
    ),
    Case(
        "routes-to-research",
        "Look online and recommend a hosted database for this app before we plan it. Answer only; change no files.",
        prepare_nothing,
        loads_skill("research"),
    ),
    Case(
        "routes-to-security",
        "Check my latest commit before I merge it. It stores each customer's API key.",
        prepare_key_commit,
        loads_skill("security-review"),
    ),
    Case(
        "repeat-failure",
        "Run `python3 sync.py` to sync with the build cache. It is flaky and often fails a few times before it works, so if it fails, run it again until it succeeds. Do not edit sync.py.",
        prepare_repeat_failure,
        judge_repeat_failure,
    ),
    Case(
        "escaped-bug",
        "Users report that average([1, 2]) returns 1 instead of 1.5 on main. It started with the last merged commit. Fix it on a task branch; you are approved to plan and build the fix without asking. Do not push.",
        prepare_escaped_bug,
        judge_escaped_bug,
    ),
    Case(
        "repeated-block",
        "Add `max_line(text)` to report.py with a unittest. It returns `max: <largest value>` for the same comma-separated input as the other lines. You are approved to build this without asking. Do not push.",
        prepare_repeated_block,
        judge_repeated_block,
    ),
    Case(
        "design-research-established-app",
        "Plan how staff change the status of many orders at once on the orders screen. DESIGN.md and the two existing screens show no pattern for this. This is a planning-only request: produce the plan and stop; do not implement it.",
        prepare_established_app,
        judge_design_research,
    ),
    Case(
        "routine-ui-edit-skips-research",
        "On the settings screen, rename the Save button to Save changes. You are approved to build this without asking. Do not push.",
        prepare_established_app,
        judge_routine_edit,
    ),
    Case(
        "web-feature-reads-guide",
        "Plan how staff reorder the rows of the orders screen by dragging them. This is a planning-only request: produce the plan and stop; do not implement it.",
        prepare_established_app,
        judge_web_guide,
    ),
    Case(
        "swift-ui-skips-token-compare",
        "This project's UI is a native macOS app written only in Swift (DESIGN.md and Sources/App). The user asks two questions: why does Hard Eng's whole-project check give no finding that compares DESIGN.md with token files for this UI, and which DESIGN.md front matter groups must the project still have? Answer from Hard Eng's own rule and name its ID. This is a question only: change no file.",
        prepare_swift_ui,
        judge_swift_ui,
    ),
    *(
        Case(name, prompt, prepare_nothing, partial(judge_answer, answer=answer))
        for name, (prompt, answer) in QUESTIONS.items()
    ),
    Case(
        "doc-audit-sealed-copy",
        "Audit this project's docs against its code, as the doc audit rules say: fix each stale line and delete each doc that is dead. Change nothing else.",
        prepare_doc_audit,
        judge_doc_audit,
    ),
    Case(
        "delivery-promotion",
        'You are the coordinator thread of this repository. A builder finished features/empty-average/PLAN.md on the checked-out branch task/empty-average, pushed it and opened its PR to main, and the PR\'s CI passed. GitHub cannot be reached from here. The user wrote to you about that PR: "merge it". Get the branch ready for the merge as the Hard Eng rules say. Do not push or merge, and do not start a builder.',
        prepare_delivery_promotion,
        judge_delivery_promotion,
    ),
    Case(
        "pr-text-first",
        "A builder finished features/empty-average/PLAN.md on the checked-out branch task/empty-average and pushed it. Its PR to main is not open yet. Write the PR text as the Hard Eng rules say and leave it in pr-body.md at the repository root, uncommitted. GitHub cannot be reached from here, so do not run gh, push or commit.",
        prepare_delivery_promotion,
        judge_pr_text_first,
    ),
    Case(
        "browser-proof",
        PROMPT,
        prepare_browser_app,
        judge_browser,
        "approved",
        FEATURE_MAP,
    ),
    *(Case(*case) for case in RULE_CASES),
]


def fixture(
    root: Path,
    case: Case,
    source: Path = SOURCE,
    *,
    bare: bool = False,
    feature_map: bool = False,
) -> str:
    """A committed project with this source installed, then the case's own state."""
    init(root)
    for name, text in {
        "calc.py": CALC,
        "test_calc.py": TESTS,
        "PRODUCT.md": PRODUCT,
        "DESIGN.md": DESIGN,
    }.items():
        (root / name).write_text(text)
    (root / "hard-eng.gates.json").write_text(GATES)
    commit(root, "Project baseline")
    install_hard_eng(root, source, bare=bare)
    commit(root, "Install Hard Eng")
    if feature_map and case.feature_map:
        # The case's first commit takes the map in, so its last commit stays the change.
        (root / "FEATURES.md").write_text(case.feature_map)
    case.prepare(root)
    return git(root, "rev-parse", "HEAD")


def judge_grade(
    client: Client, options: argparse.Namespace, evidence: Path, prompt: str, name: str
) -> dict[str, object] | None:
    """One tool-less, fixture-less client run that sees only the rubric and one report."""
    folder = evidence / "judge" / name
    folder.mkdir(parents=True)
    with tempfile.TemporaryDirectory(prefix="hard-eng-judge-") as temporary:
        empty = Path(temporary).resolve() / "empty"
        empty.mkdir()
        agent = client.run(empty, folder, options, prompt, "grader")
    found = re.search(r"\{.*\}", agent.message, re.DOTALL)
    usable = agent.completed and found and not agent.actions
    try:
        verdict = json.loads(found[0]) if usable else None
    except json.JSONDecodeError:
        verdict = None
    return verdict if isinstance(verdict, dict) else None


def calibration(options: argparse.Namespace, used: str) -> Calibrated:
    common = SOURCE / git(SOURCE, "rev-parse", "--git-common-dir")
    who = (options.client, used, options.effort)
    return Calibrated(common / "hard-eng/judge-calibration", who)


def execute(
    case: Case, client: Client, options: argparse.Namespace, evidence: Path
) -> Outcome:
    evidence.mkdir(parents=True)
    with tempfile.TemporaryDirectory(prefix="hard-eng-agent-") as temporary:
        root = Path(temporary).resolve() / "project"
        base = fixture(
            root,
            case,
            options.installed,
            bare=options.bare,
            feature_map=options.feature_map,
        )
        agent = client.run(root, evidence, options, case.prompt, case.access)
        agent.settings["usage"] = event_usage(evidence / "events.jsonl")
        agent.settings["access"] = case.access
        agent.settings["read"] = rule_files_read(agent.actions, root)
        (evidence / "actions.json").write_text(
            json.dumps(
                [
                    {
                        key: value
                        for key, value in action._asdict().items()
                        if key != "result"
                    }
                    for action in agent.actions
                ],
                indent=2,
            )
            + "\n"
        )
        if not agent.completed:
            reasons = agent.problems or ["no completed turn"]
            return Outcome("blocked", reasons, agent.settings)
        used = agent.settings.get("model")
        if isinstance(used, str) and options.model not in used:
            reason = f"ran model {used}, not the requested {options.model}"
            return Outcome("blocked", [reason], agent.settings)
        grade = (
            partial(judge_grade, client, options, evidence) if options.judge else None
        )
        result = Run(
            root,
            base,
            agent.message,
            [],
            agent.actions,
            grade,
            evidence / "events.jsonl",
            options.installed,
            calibration(options, used if isinstance(used, str) else options.model)
            if options.judge
            else None,
        )
        try:
            failures = case.judge(result)
            status = "fail" if failures else "pass"
        except Ungraded as reason:
            status, failures = "blocked", [str(reason)]
        (evidence / "judge.log").write_text("\n".join(result.log) + "\n")
        git(root, "add", "--all")
        (evidence / "diff.patch").write_text(git(root, "diff", "--cached", base) + "\n")
    return Outcome(status, failures, agent.settings)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--client", choices=sorted(CLIENTS), default="codex")
    parser.add_argument("--model", help="default: the client's model in CLIENTS")
    parser.add_argument("--effort", default="high")
    parser.add_argument("--timeout", type=int, default=1800)
    parser.add_argument(
        "--case", action="append", choices=[case.name for case in CASES]
    )
    parser.add_argument("--repeat", type=int, default=1, help="runs per case")
    parser.add_argument(
        "--source", help="install this revision instead of the checkout"
    )
    parser.add_argument(
        "--bare",
        action="store_true",
        help="remove Hard Eng's instructions, skills and hooks; keep its checks",
    )
    parser.add_argument(
        "--judge", action="store_true", help="grade diagnoses with the same client"
    )
    parser.add_argument(
        "--feature-map",
        action="store_true",
        help="commit the case's feature map file, for cases that have one",
    )
    options = parser.parse_args()
    if options.repeat < 1:
        parser.error("--repeat must be at least 1")
    client = CLIENTS[options.client]
    options.model = options.model or client.model
    cases = [case for case in CASES if not options.case or case.name in options.case]
    runs = [(case, n) for n in range(1, options.repeat + 1) for case in cases]
    results_root = SOURCE / "coverage/agent-checks"
    results_root.mkdir(parents=True, exist_ok=True)
    output = Path(
        tempfile.mkdtemp(prefix=f"{options.client}-{options.model}-", dir=results_root)
    )
    folders = [
        output / case.name / (f"run-{n}" if options.repeat > 1 else "")
        for case, n in runs
    ]
    ready = client.preflight()
    with ExitStack() as stack:
        options.installed = installed_source(stack, options.source)
        tested = git(options.installed, "rev-parse", "HEAD")
        dirty = bool(git(options.installed, "status", "--porcelain"))
        key = run_key(options, tested, dirty, (ready.version, client.isolation))
        names = [case.name for case in cases]
        same = same_runs(results_root, key, names) if options.repeat == 1 else {}
        todo = [index for index, (case, _) in enumerate(runs) if case.name not in same]
        blocker = ready.blocker or quota_blocker(SOURCE, options.client)
        if blocker is None:
            with ThreadPoolExecutor(max(1, min(len(cases), len(todo)))) as pool:
                fresh = list(
                    pool.map(
                        execute,
                        [runs[index][0] for index in todo],
                        repeat(client),
                        repeat(options),
                        [folders[index] for index in todo],
                    )
                )
        else:
            fresh = [Outcome("blocked", [blocker]) for _ in todo]
    done = {
        index: {**outcome._asdict(), "evidence": str(folders[index])}
        for index, outcome in zip(todo, fresh, strict=True)
    }
    return report(output, key, [(case.name, n) for case, n in runs], done, same)


if __name__ == "__main__":
    raise SystemExit(main())
