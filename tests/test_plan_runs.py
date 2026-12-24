"""The run lines of a plan: how each changed call to an outside service ran against the real service."""

import json
import re
import subprocess
import sys
from pathlib import Path
from unittest.mock import Mock

import plans
import pytest
from conftest import SOURCE, commit, git, init, ux_rules_block
from conftest import draft_plan as draft
from conftest import plan_stage as stage
from conftest import ready_plan as ready

NO_SERVICE = "Real service: N/A — the fixture command calls no outside service.\n"
PASSED = (
    "Real service: Passed — records backend: one row was created and updated in "
    "one transaction on the test project, and the reply was read back.\n"
)
PLANNED = "Real service: Required — records backend: one create and update on the test project.\n"
AFTER_DEPLOY = (
    "Real service: Delivery — records backend: the deploy check writes one test row.\n"
)
ANCHOR = "E2E: Passed"


@pytest.fixture
def bare(completed_plan: str) -> str:
    assert NO_SERVICE in completed_plan
    return completed_plan.replace(NO_SERVICE, "")


def with_line(plan: str, line: str) -> str:
    return plan.replace(ANCHOR, line + ANCHOR)


@pytest.mark.parametrize(
    ("line", "status"),
    [
        (PASSED, "Complete"),
        (NO_SERVICE, "Complete"),
        (PLANNED, "Ready"),
        ("Real service: N/A — the change edits a screen mockup only.\n", "Ready"),
        (
            "Real service: N/A — the change edits how a doubled charge is shown; it calls no outside service.\n",
            "Complete",
        ),
        (
            "Real service: Required — records backend: one write, then compare the reply with the fake.\n",
            "Ready",
        ),
        (
            'Real service: N/A — user, chat of 2026-11-14: the bank has no sandbox, so the fake stays the only proof, "skip the bank run, they have no sandbox".\n',
            "Complete",
        ),
        (
            'Real service: N/A — user, chat of 2026-11-14 at 14:05 and 16:30: the bank has no sandbox, so the fake stays the only proof, "skip the bank run".\n',
            "Complete",
        ),
        (
            'Real service: N/A — user, chat: no staging account, "skip the real run, we have no staging account"\n',
            "Complete",
        ),
        (
            "Real service: Passed — payments API: pending payment was created on the test account.\n",
            "Complete",
        ),
        (
            "Real service: Passed — records service: the command ran one time on the test patient; the fake matches the reply.\n",
            "Complete",
        ),
    ],
    ids=[
        "real-run",
        "no-outside-service",
        "planned",
        "mockup-is-not-a-mock",
        "doubled-is-not-a-test-double",
        "planned-run-can-name-the-fake",
        "the-user-skips-the-run",
        "the-place-of-the-decision-holds-clock-times",
        "the-stop-hook-example-line",
        "evidence-can-start-with-the-word-pending",
        "evidence-can-say-that-the-fake-matches",
    ],
)
def test_a_plan_passes_with_its_real_service_run_stated(
    tmp_path: Path, bare: str, line: str, status: str
) -> None:
    """HE-REAL-SERVICE-RUN: a real run, a planned run or a reason that the change calls no outside service passes."""
    plan = with_line(bare, line)
    assert stage(tmp_path, plan if status == "Complete" else ready(plan)) == status


@pytest.mark.parametrize(
    ("line", "status", "error"),
    [
        ("", "Complete", "needs one 'Real service:' field"),
        ("", "Ready", "needs one 'Real service:' field"),
        (
            "Real service: done on staging\n",
            "Complete",
            "Real service needs Required, Passed or N/A",
        ),
        (PLANNED, "Complete", "Real service is still Required"),
        (
            "Real service: Passed — pending\n",
            "Complete",
            "Real service Passed needs what ran",
        ),
        (
            "Real service: Passed — records backend: pending\n",
            "Complete",
            "Real service Passed needs what ran",
        ),
        (
            "Real service: N/A — the tests use the project's fake of the backend.\n",
            "Complete",
            "is not the real service",
        ),
        (
            "Real service: N/A — every call is mocked.\n",
            "Ready",
            "is not the real service",
        ),
        (
            "Real service: N/A — user, the tests use a fake of the backend.\n",
            "Complete",
            "is not the real service",
        ),
        (
            "Real service: N/A — user, chat at 14:05 the tests use a fake of the backend.\n",
            "Complete",
            "is not the real service",
        ),
        (
            "Real service: N/A — a test double covers the backend.\n",
            "Complete",
            "is not the real service",
        ),
        (AFTER_DEPLOY, "Complete", "Real service needs Required, Passed or N/A"),
        (
            "Real service: Passed — all tests passed.\n",
            "Complete",
            "Passed needs the name of the service first",
        ),
        (
            "Real service: Required — a run before the release.\n",
            "Ready",
            "Required needs the name of the service first",
        ),
    ],
    ids=[
        "proof-on-a-fake-and-no-line",
        "no-line-at-ready",
        "no-status",
        "planned-run-at-complete",
        "passed-with-no-evidence",
        "passed-with-a-service-and-no-evidence",
        "fake-as-the-reason",
        "mock-as-the-reason",
        "a-skip-with-no-place-of-the-decision",
        "a-skip-with-a-clock-time-and-no-colon-after-the-place",
        "test-double-as-the-reason",
        "a-run-after-the-deploy-is-too-late",
        "passed-with-no-service-named",
        "planned-with-no-service-named",
    ],
)
def test_a_plan_fails_when_its_real_service_run_is_missing_or_a_fake_is_the_reason(
    tmp_path: Path, bare: str, line: str, status: str, error: str
) -> None:
    plan = with_line(bare, line) + "\nDelivery target: Deploy\nDelivery: Pending\n"
    with pytest.raises(ValueError, match=re.escape(error)) as refusal:
        stage(tmp_path, plan if status == "Complete" else ready(plan))
    assert "With no approved test account, keep Required" in str(refusal.value)


def last_edited_before_the_update(_: Path) -> bool:
    return False


def test_a_complete_plan_from_before_the_real_service_rule_stays_valid(
    tmp_path: Path, bare: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    assert stage(tmp_path, bare, changed=False) == "Complete"
    with pytest.raises(ValueError, match="Real service"):
        stage(tmp_path, bare + "\nReopened for new work.\n")
    monkeypatch.setattr(plans, "touched_since_update", last_edited_before_the_update)
    assert stage(tmp_path, bare) == "Complete"


@pytest.mark.parametrize(
    ("line", "status"),
    [
        (
            "Real service: N/A — user, chat of 2026-11-14: the bank has no sandbox.\n",
            "Complete",
        ),
        (
            "Real service: N/A — user, chat of 2026-11-14: the bank has no sandbox, 'skip it'.\n",
            "Ready",
        ),
    ],
    ids=["no-quote", "single-quotes"],
)
def test_a_user_skip_that_quotes_no_words_of_the_person_fails(
    tmp_path: Path, bare: str, line: str, status: str
) -> None:
    plan = with_line(bare, line)
    with pytest.raises(ValueError, match="quotes none of the person's words"):
        stage(tmp_path, plan if status == "Complete" else ready(plan))


UNQUOTED_E2E = "E2E: N/A — user, chat of 2026-11-14: the journey needs a phone.\n"


def test_a_user_skip_of_the_journey_quotes_the_person_too(
    tmp_path: Path, completed_plan: str
) -> None:
    plan = re.sub(r"(?m)^E2E:.*\n", UNQUOTED_E2E, completed_plan)
    with pytest.raises(
        ValueError, match="plan E2E says that the user decided"
    ) as refusal:
        stage(tmp_path, plan)
    assert "`E2E: Required — <the journey>`, and run the journey" in str(refusal.value)
    assert "<service>" not in str(refusal.value)
    quoted = UNQUOTED_E2E.replace(".\n", ', "skip the phone journey".\n')
    assert stage(tmp_path, re.sub(r"(?m)^E2E:.*\n", quoted, completed_plan)) == (
        "Complete"
    )


def test_an_unchanged_complete_plan_with_an_unquoted_user_skip_stays_valid(
    tmp_path: Path, bare: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    plan = with_line(
        bare, "Real service: N/A — user, chat of 2026-11-14: the bank has no sandbox.\n"
    )
    assert stage(tmp_path, plan, changed=False) == "Complete"
    monkeypatch.setattr(plans, "touched_since_update", last_edited_before_the_update)
    assert stage(tmp_path, plan) == "Complete"


def test_an_unchanged_complete_plan_with_no_e2e_line_is_refused(
    tmp_path: Path, completed_plan: str
) -> None:
    plan = re.sub(r"(?m)^E2E:.*\n", "", completed_plan)
    with pytest.raises(ValueError, match="needs one 'E2E:' field"):
        stage(tmp_path, plan, changed=False)


@pytest.mark.parametrize(
    ("handoff", "blockers", "line", "unfinished"),
    [
        ("Approval", "None", "", True),
        ("Approval", "None", PLANNED, False),
        ("Clarification", "Which test project may the agent write to?", "", False),
    ],
    ids=["approval-no-line", "approval-with-a-planned-run", "question-no-line"],
)
def test_an_approval_handoff_waits_for_the_real_service_line(
    tmp_path: Path, bare: str, handoff: str, blockers: str, line: str, unfinished: bool
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "PLAN.md").write_text(draft(with_line(bare, line), handoff, blockers))
    notice, stuck = plans.planning_feedback(root, {"PLAN.md"})
    assert stuck is unfinished
    assert ("Real service" in notice) is unfinished


def test_validate_plan_reports_all_missing_sections_and_fields_in_one_pass(
    tmp_path: Path, completed_plan: str
) -> None:
    missing_sections = tmp_path / "sections.md"
    missing_sections.write_text("Status: Complete\nTODO: fill\n")
    with pytest.raises(ValueError) as refusal:
        plans.validate_plan(missing_sections)
    message = str(refusal.value)
    for expected in (
        "unfilled template placeholders",
        "plan needs a title",
        "## Outcome + scope",
        "## Verification",
    ):
        assert expected in message

    broken = (
        completed_plan.replace("Blockers: None", "Blockers: open question")
        .replace("Same cause:", "Removed-same-cause:")
        .replace("Single source:", "Removed-single-source:")
        .replace("Retro:", "Removed-retro:")
        .replace("- [x]", "- [ ]", 1)
    )
    broken = re.sub(r"(?m)^E2E:.*\n", "", broken)
    bad_plan = tmp_path / "fields.md"
    bad_plan.write_text(broken)
    with pytest.raises(ValueError) as fields_err:
        plans.validate_plan(bad_plan)
    text = str(fields_err.value)
    for expected in (
        "unresolved Blockers",
        "E2E",
        "Same cause",
        "Single source",
        "Retro",
        "unchecked requirements",
    ):
        assert expected in text


def test_ux_proof_reports_all_missing_fields_in_one_pass() -> None:
    with pytest.raises(ValueError) as refusal:
        plans.ux_proof("Result: Passed\nEvidence: done\n")
    text = str(refusal.value)
    for expected in ("Markdown image", "Surface", "Capture", "Review", "UX Rules"):
        assert expected in text


def test_validate_plan_checks_present_sections_when_another_section_is_misnamed(
    tmp_path: Path, completed_plan: str
) -> None:
    broken = completed_plan.replace(
        "## Risks + recovery", "## Risks and recovery"
    ).replace("Blockers: None", "Blockers: open decision")
    head, tail = broken.rsplit("## Verification", 1)
    broken = head + "## Verification" + tail.replace("Result: Passed", "Result: Failed")
    path = tmp_path / "PLAN.md"
    path.write_text(broken)
    with pytest.raises(ValueError) as refusal:
        plans.validate_plan(path)
    message = str(refusal.value)
    assert "## Risks + recovery" in message
    assert "unresolved Blockers" in message
    assert "plan Result 'Failed'" in message

    draft_bad = (
        completed_plan.replace("Status: Complete", "Status: Draft", 1)
        .replace("## Risks + recovery", "## Risks and recovery")
        .replace("Blockers: None", "Owner: team")
        .replace("Handoff: Approval", "Notes: wip")
    )
    draft_path = tmp_path / "DRAFT.md"
    draft_path.write_text(draft_bad)
    with pytest.raises(ValueError) as draft_refusal:
        plans.validate_plan(draft_path)
    draft_msg = str(draft_refusal.value)
    assert "## Risks + recovery" in draft_msg
    assert "'Handoff:'" in draft_msg
    assert "'Blockers:'" in draft_msg

    bad_handoff = (
        completed_plan.replace("Status: Complete", "Status: Draft", 1)
        .replace("Handoff: Approval", "Handoff: Review")
        .replace("Blockers: None", "Owner: team")
    )
    bad_handoff_path = tmp_path / "DRAFT_HANDOFF.md"
    bad_handoff_path.write_text(bad_handoff)
    with pytest.raises(ValueError) as handoff_refusal:
        plans.validate_plan(bad_handoff_path)
    handoff_msg = str(handoff_refusal.value)
    assert "Handoff must be Clarification or Approval" in handoff_msg
    assert "'Blockers:'" in handoff_msg


def test_edited_plan_rejects_malformed_decline_and_decision_lines(
    tmp_path: Path, completed_plan: str, visual_plan: str
) -> None:
    path = tmp_path / "PLAN.md"

    # Malformed Review declined lines fail on edited active plans.
    for bad in (
        "- Review declined: app.py:1 missing separator\n",
        "Review declined: app.py:1 empty reason ::\n",
        "- Review declined:  :: missing finding\n",
    ):
        path.write_text(completed_plan + "\n" + bad)
        with pytest.raises(ValueError, match="Review declined needs"):
            plans.validate_plan(path, changed=True)

    # Untouched historical Complete plans keep passing even with legacy decline syntax.
    path.write_text(completed_plan + "\nReview declined: legacy without separator\n")
    assert plans.validate_plan(path, changed=False) == "Complete"

    # Valid Review declined lines and fenced examples pass.
    valid_decline = (
        completed_plan
        + "\n- Review declined: app.py:1 edge :: guarded by caller\n"
        + "```markdown\nReview declined: example without separator\n```\n"
    )
    path.write_text(valid_decline)
    assert plans.validate_plan(path, changed=True) == "Complete"

    # Malformed or pending Decision lines in ux_reference fail on edited active plans.
    marker = "## Verification\n"
    for bad_dec in (
        "Decision: keep one action\n",
        "Decision: keep one action —\n",
        "Decision: keep one action — pending owner approval (2026-12-01)\n",
    ):
        path.write_text(visual_plan.replace(marker, f"\n{bad_dec}\n{marker}", 1))
        with pytest.raises(ValueError, match="Decision needs"):
            plans.validate_plan(path, changed=True)

    # Valid Decision line in ux_reference passes.
    valid_dec = visual_plan.replace(
        marker,
        "\nDecision: keep one action — owner: keep it (2026-12-01)\n\n" + marker,
        1,
    )
    path.write_text(valid_dec)
    assert plans.validate_plan(path, changed=True) == "Complete"


LOAD_AFTER_PLAN = """
import sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import plans
plans.validate_plan(Path(sys.argv[2]), changed=True)
print(*(name in sys.modules for name in ("plan_texts", "decision_lines", "plan_tests")))
"""


@pytest.mark.parametrize(
    ("line", "loaded"),
    [
        (
            "Prose names `Review declined:` and `Decision:` lines.\n",
            "False False False",
        ),
        ("- Review declined: app.py:1 edge :: guarded by caller\n", "True False False"),
        (
            "Prose names `Decision:` lines.\n- Review declined: app.py:1 a :: b\n",
            "True False False",
        ),
        (
            "Journeys: A visitor opens the notes page; the journey is new.\n",
            "False False False",
        ),
    ],
)
def test_only_a_real_answer_line_loads_the_answer_line_rules(
    tmp_path: Path, completed_plan: str, line: str, loaded: str
) -> None:
    path = tmp_path / "PLAN.md"
    path.write_text(completed_plan + "\n" + line)
    result = subprocess.run(
        [sys.executable, "-c", LOAD_AFTER_PLAN, str(SOURCE / ".hooks"), str(path)],
        capture_output=True,
        text=True,
        check=True,
    )
    assert result.stdout.strip() == loaded


DEFERRING = [
    (
        (
            "user, review note 4: nothing runs now; after the merge the release job "
            "calls the records service once."
        ),
        "after the merge",
    ),
    (
        (
            "user, review note 5: the build of the merged branch is the real run "
            "against the test project."
        ),
        "is the real run",
    ),
    (
        (
            "user, review note 6: the write goes out in the next Deploy run of "
            "the main branch."
        ),
        "Deploy run",
    ),
    (
        (
            "user, review note 7: the build is the real payments test-mode run "
            "against the test project."
        ),
        "is the real payments test-mode run",
    ),
    ("user, review note 8: skip it and check later.", "later"),
    ("user, review note 9: to be verified on deploy.", "on deploy"),
    (
        "user, review note 10: the owner checks it once it is live.",
        "once it is live",
    ),
]
NOT_DEFERRING = [
    "user, review note 11: only a label moves; no deploy step or table changes.",
    "user, review note 12: no run may write the shared price list.",
    "user, review note 13, kept for each later step: the bank has no sandbox.",
    "user, review note 14: the bank has no sandbox, so the fake stays the only proof.",
    "the change calls no outside service after the merge.",
]


@pytest.mark.parametrize(("reason", "words"), DEFERRING)
def test_a_user_skip_that_waits_for_the_deploy_is_a_deferred_run(
    reason: str, words: str
) -> None:
    """HE-REAL-SERVICE-RUN: ship --stage delivered reads these words and refuses until Passed."""
    import ship_scope

    assert ship_scope.deferred_run(f"Real service: N/A — {reason}\n") == words


@pytest.mark.parametrize("reason", NOT_DEFERRING)
def test_a_user_skip_with_no_later_run_is_not_deferred(reason: str) -> None:
    import ship_scope

    assert ship_scope.deferred_run(f"Real service: N/A — {reason}\n") is None
    assert ship_scope.deferred_run(PASSED) is None


STAGING = {
    "supabase": {"url": "https://staging.example.invalid", "projectRef": "ref"},
    "sentry": {"dsn": None, "environment": ""},
    "siteUrl": "https://staging.example.invalid",
}


def _project_plan(
    tmp_path: Path, bare: str, reason: str, environments: dict[str, object]
) -> Path:
    root = tmp_path / "project"
    init(root)
    (root / "environments").mkdir()
    for name, data in environments.items():
        (root / "environments" / name).write_text(json.dumps(data))
    path = root / "PLAN.md"
    path.write_text(with_line(bare, f"Real service: N/A — {reason}\n"))
    return path


@pytest.mark.parametrize(
    ("reason", "named"),
    [
        (
            'user, this session: the Supabase calls wait for the next release, "skip the Supabase run for now".',
            "Supabase",
        ),
    ],
    ids=["names-the-service"],
)
def test_a_user_skip_is_refused_when_the_project_names_a_test_project_for_it(
    tmp_path: Path, bare: str, reason: str, named: str
) -> None:
    """HE-REAL-SERVICE-RUN: environments/staging.json names a test project for the service, so the full check and ship refuse the skip."""
    import plan_runs
    import ship_scope
    from shipping import ShippingError

    path = _project_plan(tmp_path, bare, reason, {"staging.json": STAGING})
    refusal = f"names {named}, and environments/staging.json"
    with pytest.raises(ValueError, match=f"PLAN.md: Real service N/A — user {refusal}"):
        plan_runs.staging_skip_check(path.parent, {"PLAN.md", "src/app.ts"})
    with pytest.raises(ShippingError, match=refusal):
        ship_scope.plan_target(path.parent, path)


@pytest.mark.parametrize(
    ("reason", "environments"),
    [
        (
            "user, review note 15: the bank has no sandbox.",
            {"staging.json": STAGING},
        ),
        (
            "user, review note 15: Sentry has no test project yet.",
            {"staging.json": STAGING},
        ),
        (
            "user, review note 15: the Supabase project has no copy.",
            {"local.json": STAGING, "production.json": STAGING, "prod.json": STAGING},
        ),
        (
            'user, this session: Sentry has no staging project yet, "skip the Sentry run".',
            {"staging.json": STAGING, "test.json": STAGING},
        ),
    ],
    ids=[
        "service-not-in-the-file",
        "service-with-no-set-value",
        "no-test-environment",
        "file-name-word-only",
    ],
)
def test_a_user_skip_passes_when_no_test_project_names_the_service(
    tmp_path: Path, bare: str, reason: str, environments: dict[str, object]
) -> None:
    import plan_runs

    path = _project_plan(tmp_path, bare, reason, environments)
    plan_runs.staging_skip_check(path.parent, {"PLAN.md"})


def test_the_stop_hook_plan_check_and_an_unchanged_plan_leave_the_test_project_read_out(
    tmp_path: Path, bare: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The quick check behind the Stop hook validates the plan without reading environments/; the full check reads it only for a plan the change holds."""
    import plan_runs

    reason = 'user, this session: no run against the staging project by hand, "no staging run by hand".'
    path = _project_plan(tmp_path, bare, reason, {"staging.json": STAGING})

    def no_read(_root: Path) -> dict[str, str]:
        raise AssertionError("environments/ read")

    monkeypatch.setattr(plan_runs, "staging_names", no_read)
    assert plans.validate_plan(path) == "Complete"
    plan_runs.staging_skip_check(path.parent, {"src/app.ts"})


def test_the_runner_refuses_the_skip_in_the_full_check_and_reads_no_name_in_the_quick_check(
    tmp_path: Path, bare: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-REAL-SERVICE-RUN: `check` refuses the skip of a changed plan; `check --quick`, which the Stop hook runs, leaves environments/ unread."""
    import gate_runner
    import plan_runs

    reason = (
        "user, review note 15: no run against the Supabase staging project by hand."
    )
    path = _project_plan(tmp_path, bare, reason, {"staging.json": STAGING})
    monkeypatch.setattr(gate_runner, "ROOT", path.parent)
    with pytest.raises(ValueError, match="environments/staging.json"):
        gate_runner.changed_file_rules({"PLAN.md"}, quick=False, verify_plan=True)

    def no_read(_root: Path) -> dict[str, str]:
        raise AssertionError("environments/ read")

    monkeypatch.setattr(plan_runs, "staging_names", no_read)
    gate_runner.changed_file_rules({"PLAN.md"}, quick=True, verify_plan=True)


def test_a_before_line_with_two_pictures_is_told_to_keep_one(
    tmp_path: Path, visual_plan: str
) -> None:
    two = visual_plan.replace(
        "Before: ![Before](https://example.test/account-before.png)",
        "Before: ![a](https://example.test/a.png) ![b](https://example.test/b.png)",
    )
    with pytest.raises(ValueError, match="needs exactly one Markdown image"):
        stage(tmp_path, two)


def _cited(root: Path, verdict: str, status: str = "Complete") -> None:
    """A changed plan of the /account screen whose Craft line holds this verdict."""
    block = ux_rules_block(Craft=verdict)
    assert f"- Craft: {verdict}" in block
    (root / "features/task").mkdir(parents=True, exist_ok=True)
    (root / "features/task/PLAN.md").write_text(
        f"# Task\nStatus: {status}\n## ux_reference\n"
        f"Surface: Existing — /account, rendered by src/App.tsx\n{block}\n"
    )


def _judge(root: Path, monkeypatch: pytest.MonkeyPatch, *, quick: bool = False) -> str:
    """What the runner's rules for changed plans refuse; empty when they pass."""
    import gate_runner

    monkeypatch.setattr(gate_runner, "ROOT", root)
    monkeypatch.setattr("source_scan.reply_candidates", Mock(return_value=[]))
    try:
        gate_runner.changed_file_rules(
            {"features/task/PLAN.md"}, quick=quick, verify_plan=True
        )
    except ValueError as error:
        return str(error)
    return ""


def _outside_ci(monkeypatch: pytest.MonkeyPatch) -> None:
    for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI", "HARD_ENG_PUSH_REF"):
        monkeypatch.delenv(name, raising=False)


NO_CAPTURE = (
    "features/task/PLAN.md: UX Rules: Craft cites `{}`, and that file does not exist; "
    "make the capture, or cite the one that you judged"
)


@pytest.mark.parametrize(
    ("verdict", "missing"),
    [
        ("Pass — clean edges in `shots/new.png`", "shots/new.png"),
        ("Pass — `shots/here.png` and `shots/new.webm` agree", "shots/new.webm"),
        ("Pass — clean edges in `shots/here.png`", ""),
        ("Pass — clean edges in `pictures/beside.png`", ""),
        ("Pass — clean edges in `pictures/none.png`", "pictures/none.png"),
        ("Pass — clean edges in shots/new.png", ""),
        ("Pass — clean edges in the last picture", ""),
        ("Pass — each `shots/*.png` is clean", ""),
        ("Pass — the `https://example.test/new.png` picture is clean", ""),
        ("Pass — the `.png` files use `src/App.tsx`", ""),
        ("N/A — no `shots/new.png` for this", ""),
    ],
)
def test_a_pass_line_that_cites_a_missing_capture_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, verdict: str, missing: str
) -> None:
    root = tmp_path / "project"
    init(root)
    _outside_ci(monkeypatch)
    _cited(root, verdict)
    (root / "shots").mkdir()
    (root / "shots/here.png").write_bytes(b"png")
    (root / "features/task/pictures").mkdir()
    (root / "features/task/pictures/beside.png").write_bytes(b"png")
    wanted = NO_CAPTURE.format(missing) if missing else ""
    assert _judge(root, monkeypatch) == wanted


@pytest.mark.parametrize("words", ["the final look run", "the look record."])
def test_a_pass_line_that_cites_a_missing_look_record_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, words: str
) -> None:
    from test_local_ui_proof import web_change_repo, write_clean_browser, write_look

    _outside_ci(monkeypatch)
    root = web_change_repo(tmp_path)
    head = git(root, "rev-parse", "HEAD").strip()
    _cited(root, f"Pass — judged in {words}")
    refusal = (
        "features/task/PLAN.md: UX Rules: Craft cites a look record, and no clean look "
        f"record of this plan's screens backs {head[:12]}; run `python3 "
        ".hooks/hard-eng.py look --plan features/task/PLAN.md <After images>`"
    )
    assert _judge(root, monkeypatch) == refusal
    write_look(root, head, write_clean_browser(root, route="/other"))
    assert _judge(root, monkeypatch) == refusal
    write_look(root, head, write_clean_browser(root, route="/account"))
    assert _judge(root, monkeypatch) == ""
    (root / "src/App.tsx").write_text("export const App = () => <p>new</p>;\n")
    commit(root, "a screen change after the look")
    assert "no clean look record" in _judge(root, monkeypatch)


@pytest.mark.parametrize(
    ("label", "verdict", "cited"),
    [
        ("Craft", "Pass — clean edges in `shots/new.PNG`", True),
        ("No clutter", "Pass — 7 kept, 3 removed (`shots/new.png`, a badge)", False),
        ("Craft", "Pass — the mark of `old-hero.png` is gone", False),
        ("Craft", "Pass — ran `look --plan PLAN.md shots/new.png`", False),
        ("Craft", "Pass — see `shots/new.png:12`", False),
        ("Craft", "Pass — judged in the look run", True),
        ("Craft", "Pass — 3 parts, Judged by the final look record.", True),
        ("Craft", "Pass — clean (judged from the look record)", True),
        ("No clutter", "Pass — judged in the look run, 0 removed", True),
        ("Craft", "Pass — no look record is needed", False),
        ("Craft", "Pass — the look record shows it", False),
        ("Craft", "Pass — judged with the look run", False),
        ("Craft", "Pass — judged in a look run", False),
        ("Craft", "Pass — judged in the very last look run", False),
        ("Craft", "Pass — judged in the look runner", False),
        ("Craft", "Pass — judged in the first look. Run it again", False),
        ("Craft", "Pass — judged at the end", False),
    ],
)
def test_only_the_closed_forms_are_citations(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    label: str,
    verdict: str,
    cited: bool,
) -> None:
    root = tmp_path / "project"
    init(root)
    _outside_ci(monkeypatch)
    (root / "start.txt").write_text("start\n")
    commit(root, "the branch point")
    _cited(root, "Pass — 3 parts")
    plan = root / "features/task/PLAN.md"
    lines = [
        f"- {label}: {verdict}" if line.startswith(f"- {label}: ") else line
        for line in plan.read_text().splitlines()
    ]
    plan.write_text("\n".join(lines) + "\n")
    assert f"- {label}: {verdict}" in lines
    refusal = _judge(root, monkeypatch)
    assert (f"UX Rules: {label} cites " in refusal) is cited
    assert bool(refusal) is cited


def test_a_plan_with_no_route_needs_a_look_record_that_names_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "project"
    init(root)
    _outside_ci(monkeypatch)
    (root / "start.txt").write_text("start\n")
    commit(root, "the branch point")
    _cited(root, "Pass — judged in the look run")
    plan = root / "features/task/PLAN.md"
    plan.write_text(plan.read_text().replace("/account, rendered", "Account, rendered"))
    for owner, refused in (
        ("features/other/PLAN.md", True),
        (None, True),
        ("features/task/PLAN.md", False),
    ):
        record: dict[str, object] = {"outcome": "clean", "plan": owner, "images": []}
        monkeypatch.setattr(
            "look_records.record_files", Mock(return_value=[(plan, record)])
        )
        found = _judge(root, monkeypatch)
        assert ("no clean look record" in found) is refused, owner


def test_only_a_changed_complete_plan_is_judged_outside_ci_and_a_push(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plan_runs

    root = tmp_path / "project"
    init(root)
    _outside_ci(monkeypatch)
    verdict = "Pass — judged in the look run, `shots/new.png`"
    _cited(root, verdict, "Ready")
    assert _judge(root, monkeypatch) == ""
    _cited(root, verdict)
    plan_runs.cited_proof_check(root, {"src/App.tsx"})
    assert _judge(root, monkeypatch, quick=True) == ""
    for name in ("CI", "HARD_ENG_PUSH_REF"):
        with monkeypatch.context() as set_name:
            set_name.setenv(name, "true")
            assert _judge(root, monkeypatch) == "", name
