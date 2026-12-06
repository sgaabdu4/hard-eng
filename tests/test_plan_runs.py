"""The run lines of a plan: how each changed call to an outside service ran against the real service."""

import json
import re
import subprocess
import sys
from pathlib import Path

import plans
import pytest
from conftest import SOURCE, init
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


def test_dependency_bot_plan_exemption_in_ci(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "repo"
    init(root)
    (root / "pyproject.toml").write_text('[project]\nname = "demo"\n')
    (root / "uv.lock").write_text("version = 1\n")
    subprocess.run(["git", "add", "."], cwd=root, check=True)
    subprocess.run(["git", "commit", "-q", "-m", "init"], cwd=root, check=True)
    base = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=root, text=True
    ).strip()
    (root / "uv.lock").write_text("version = 2\n")
    event = tmp_path / "event.json"
    event.write_text(
        json.dumps({"pull_request": {"user": {"login": "dependabot[bot]"}}})
    )

    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    with pytest.raises(ValueError, match="applicable PLAN.md"):
        plans.validate_plans(root, base=base)

    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    monkeypatch.setenv("GITHUB_EVENT_NAME", "pull_request")
    monkeypatch.setenv("GITHUB_EVENT_PATH", str(event))
    assert plans.validate_plans(root, base=base) == "Complete"

    event.write_text(json.dumps({"pull_request": {"user": {"login": "alice"}}}))
    with pytest.raises(ValueError, match="applicable PLAN.md"):
        plans.validate_plans(root, base=base)

    event.write_text(json.dumps({"pull_request": {"user": {"login": "renovate[bot]"}}}))
    (root / "app.py").write_text("x = 1\n")
    with pytest.raises(ValueError, match="applicable PLAN.md"):
        plans.validate_plans(root, base=base)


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
        (
            'user, this session: no run against the staging project by hand, "no staging run by hand".',
            "staging",
        ),
    ],
    ids=["names-the-service", "names-the-test-project"],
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
    ],
    ids=["service-not-in-the-file", "service-with-no-set-value", "no-test-environment"],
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

    reason = "user, review note 15: no run against the staging project by hand."
    path = _project_plan(tmp_path, bare, reason, {"staging.json": STAGING})
    monkeypatch.setattr(gate_runner, "ROOT", path.parent)
    with pytest.raises(ValueError, match="environments/staging.json"):
        gate_runner.changed_file_rules({"PLAN.md"}, quick=False, verify_plan=True)

    def no_read(_root: Path) -> dict[str, str]:
        raise AssertionError("environments/ read")

    monkeypatch.setattr(plan_runs, "staging_names", no_read)
    gate_runner.changed_file_rules({"PLAN.md"}, quick=True, verify_plan=True)
