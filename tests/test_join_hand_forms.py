"""Joins that people write by hand in usual styles: a safe one is accepted, its near miss is refused, and each printed edit gives a file that the host can run."""

import re
from pathlib import Path

import pytest
import yaml
from join_forms import (
    CHECK,
    FILE,
    GITHUB,
    GITLAB,
    LINE,
    MERGE_REQUEST,
    POLICY,
    SAFE_GITHUB,
    SAFE_GITLAB,
    github_text,
    gitlab_text,
    refusals,
)

RESULT = "needs.checks.result"
VALUE = f"${{{{ {RESULT} }}}}"
OTHER = "${{ needs.parts.result }}"
BAD = f"{RESULT} != 'success'"
ALL_BAD = " || ".join(
    f"contains(needs.*.result, '{result}')"
    for result in ("failure", "cancelled", "skipped")
)
NEEDS = "  needs: [parts, checks]\n"
MERGE = f"  script:\n    - {CHECK} --shard merge\n"


def guard(run: str, condition: str = "", **env: str) -> str:
    step: dict[str, object] = {"run": run}
    if condition:
        step["if"] = condition
    if env:
        step["env"] = env
    text = github_text(SAFE_GITHUB._replace(guard="one-line"))
    assert text.count(LINE) == 1
    return text.replace(
        LINE,
        f"      - {yaml.safe_dump(step, default_flow_style=True, width=9999).strip()}\n",
    )


@pytest.mark.parametrize(
    "text",
    [
        guard("exit 1", f"{BAD} || needs.parts.result != 'success'"),
        guard("exit 1", f"${{{{ needs.parts.result != 'success' || {BAD} }}}}"),
        guard("exit 1", ALL_BAD),
        guard("exit 1", f"${{{{ {ALL_BAD.replace(', ', ',')} }}}}"),
        guard('echo "::error::the checks didn\'t pass"\nexit 1\n', BAD),
        guard(f'echo "checks: {VALUE}"; exit 1', BAD),
        guard('echo "checks: $R"\nexit 1\n', BAD, R=VALUE),
        guard(f'[ "{VALUE}" = success ]'),
        guard(f'[[ "{VALUE}" == "success" ]]'),
        guard(f'test "{VALUE}" = success && test "{OTHER}" = success'),
        guard('test "$R" = success', R=VALUE),
        guard("[ \"$T\" = 'success' ] && [ \"${R}\" = 'success' ]", R=VALUE, T=OTHER),
        guard('if [ "$R" != success ]; then\n  exit 1\nfi\n', R=VALUE),
        guard(f'if [[ "{VALUE}" != "success" ]]; then echo bad; exit 1; fi'),
        guard(
            f'if [ "{OTHER}" != success ] || [ "{VALUE}" != success ]\nthen\n  echo bad\n  exit 1\nfi\necho good\n'
        ),
    ],
)
def test_a_safe_guard_in_a_usual_style_is_accepted(tmp_path: Path, text: str) -> None:
    for entry in (FILE, POLICY):
        assert refusals(tmp_path, GITHUB, text, entry) == []


@pytest.mark.parametrize(
    "text",
    [
        guard("exit 1", f"{BAD} && needs.parts.result != 'success'"),
        guard("exit 1", f"!(false || {BAD} || false)"),
        guard("exit 1", f"needs[false || {BAD} || false]"),
        guard("exit 1", ALL_BAD.rpartition(" || ")[0]),
        guard("exit 1", ALL_BAD.replace("skipped", "success")),
        guard("exit 1", BAD.replace("checks", "parts")),
        guard("echo bad", BAD),
        guard("echo bad # ; exit 1", BAD),
        guard("echo bad \\\nexit 1\n", BAD),
        guard("cat <<X\nexit 1\n", BAD),
        guard("echo <<X\nexit 1\n", BAD),
        guard("echo bad; exit 1 || true", BAD),
        guard("exit 0; exit 1", BAD),
        guard('echo "${{ github.head_ref }}"; exit 1', BAD),
        guard(f'test "{VALUE} = success"'),
        guard(f'test "{VALUE}" != failure'),
        guard(f'test "{VALUE}" = success || true'),
        guard(f'test "{VALUE}" = success && true || true'),
        guard(f'test "{VALUE}" = success; true'),
        guard(f'test "{VALUE}" = success && test 1 = 1\ntrue\n'),
        guard(f'echo "a && test "{VALUE}" = success && b"'),
        guard('test "$R" = success', R=OTHER),
        guard('test "$R" = success', S=VALUE),
        guard(
            f'if [ "{VALUE}" != success ] && [ "{OTHER}" != success ]; then exit 1; fi'
        ),
        guard(f'if [ "{VALUE}" = success ]; then exit 1; fi'),
        guard(f'if "{VALUE}" != success; then exit 1; fi'),
        guard(f'if [ "{VALUE}" != success ]]; then exit 1; fi'),
        guard(f'if [ "{VALUE}" != success ]; then echo bad; fi'),
        guard(f'if [ "{VALUE}" != success ]; then echo "a; exit 1; fi; "; fi'),
        guard(f'exit 0\nif [ "{VALUE}" != success ]; then exit 1; fi'),
    ],
)
def test_a_near_miss_of_a_usual_guard_is_refused(tmp_path: Path, text: str) -> None:
    said = refusals(tmp_path, GITHUB, text, FILE)
    assert len(said) == 1
    assert said[0].endswith(
        "of the same run: add this as the first step of job `join`: `- {if: needs.checks.result != 'success', run: exit 1}`"
    )


CHANGES = "  changes:\n    runs-on: x\n    if: github.event_name == 'pull_request'\n    steps:\n      - run: echo built\n"


def after_changes(text: str) -> str:
    return text.replace("  checks:\n", f"{CHANGES}  checks:\n    needs: changes\n", 1)


def test_a_rest_job_that_a_skipped_job_can_skip_is_safe_with_a_guard(
    tmp_path: Path,
) -> None:
    """The result of the rest job is then `skipped`, and the guard fails the join."""
    assert (
        refusals(tmp_path, GITHUB, after_changes(github_text(SAFE_GITHUB)), FILE) == []
    )
    said = refusals(
        tmp_path,
        GITHUB,
        after_changes(github_text(SAFE_GITHUB._replace(guard="absent"))),
        FILE,
    )
    assert len(said) == 1
    assert "needs.checks.result != 'success'" in said[0]
    assert "add a job" not in said[0]


def gitlab_join(body: str, needs: str = NEEDS) -> str:
    text = gitlab_text(SAFE_GITLAB)
    assert text.count(NEEDS + MERGE) == 1
    return text.replace(NEEDS + MERGE, needs + body + MERGE)


def rules(*lines: str) -> str:
    return "  rules:\n" + "".join(f"    {line}\n" for line in lines)


MR = f"- if: '{MERGE_REQUEST}'"
NOT_NAMED = "  needs: [parts]\n"
RULE_NAMES = "  needs: [parts, checks]"


@pytest.mark.parametrize(
    "text",
    [
        gitlab_join(rules(MR, "- when: always")),
        gitlab_join(rules(MR, "  when: on_success", "- when: always")),
        gitlab_join("  when: always\n" + rules(MR, "  when: on_success")),
        gitlab_join(rules(MR, RULE_NAMES), NOT_NAMED),
        gitlab_join(rules(MR, "- needs: [parts]")),
    ],
    ids=[
        "a-later-rule-for-other-pipelines",
        "a-later-rule-after-on-success",
        "the-rule-replaces-the-condition-of-the-job",
        "the-rule-names-the-rest-job",
        "a-later-rule-with-other-needs",
    ],
)
def test_only_the_rule_of_a_merge_request_decides(tmp_path: Path, text: str) -> None:
    """GitLab takes the first rule that matches, and its values replace those of the job."""
    for entry in (FILE, POLICY):
        assert refusals(tmp_path, GITLAB, text, entry) == []


SUCCESS = "so that it does not run when job `checks` fails"
RULE_NEEDS = "remove `needs` from each merge request rule of job `join`, because it replaces the `needs` of the job and does not name job `checks`"


@pytest.mark.parametrize(
    ("body", "needs", "edits", "fixed"),
    [
        (
            "  when: always\n" + rules(MR),
            NEEDS,
            f"set `when: on_success` in job `join`, {SUCCESS}",
            ("  when: on_success\n" + rules(MR), NEEDS),
        ),
        (
            rules(MR, "  when: always"),
            NEEDS,
            f"set `when: on_success` in each merge request rule of job `join`, {SUCCESS}",
            (rules(MR, "  when: on_success"), NEEDS),
        ),
        (rules(MR, "  needs: [parts]"), NEEDS, RULE_NEEDS, (rules(MR), NEEDS)),
        (
            rules(MR, "  needs: [parts]"),
            NOT_NAMED,
            f"(1) set `needs: [parts, checks]` in job `join`, (2) {RULE_NEEDS}",
            (rules(MR), NEEDS),
        ),
    ],
    ids=["job-always", "rule-always", "rule-needs", "rule-and-job-needs"],
)
def test_the_rule_of_a_merge_request_can_make_the_join_unsafe(
    tmp_path: Path, body: str, needs: str, edits: str, fixed: tuple[str, str]
) -> None:
    said = refusals(tmp_path, GITLAB, gitlab_join(body, needs), FILE)
    assert len(said) == 1
    assert said[0].endswith(f": {edits}")
    assert refusals(tmp_path, GITLAB, gitlab_join(*fixed), FILE) == []


CIRCLE = ", because jobs that wait for each other in a circle never start"


@pytest.mark.parametrize("between", [False, True])
@pytest.mark.parametrize("name", [GITHUB, GITLAB])
def test_the_edits_never_leave_two_jobs_that_wait_for_each_other(
    tmp_path: Path, name: str, *, between: bool
) -> None:
    github = name == GITHUB
    text = (
        github_text(SAFE_GITHUB._replace(wait="none"))
        if github
        else gitlab_text(SAFE_GITLAB._replace(wait="none"))
    )
    pad = "  " if github else ""
    waits = f"{pad}  needs: [join]\n"
    middle = ""
    if between:
        middle = f"{pad}middle:\n" + (
            f"    runs-on: x\n{waits}    steps:\n      - run: echo built\n"
            if github
            else f"  stage: verify\n{waits}  script: [echo built]\n"
        )
    first = f"{pad}  needs: [middle]\n" if between else waits
    old = f"{pad}checks:\n"
    assert text.count(old) == 1
    text = text.replace(old, f"{middle}{old}{first}")
    said = refusals(tmp_path, name, text, FILE)
    holder = "middle" if between else "checks"
    assert len(said) == 1
    assert "(1) set `needs: [parts, checks]` in job `join`, " in said[0]
    assert said[0].endswith(f") remove `join` from `needs` of job `{holder}`{CIRCLE}")
    head, _, join = text.rpartition(f"{pad}join:\n")
    join, count = re.subn(r"needs: .*", "needs: [parts, checks]", join)
    assert count == 1
    fixed = f"{head.replace(waits, '')}{pad}join:\n{join}"
    assert refusals(tmp_path, name, fixed, FILE) == []


def test_a_gitlab_join_before_the_stage_of_the_rest_job_moves(tmp_path: Path) -> None:
    text = gitlab_text(SAFE_GITLAB._replace(wait="none")).replace(
        "stages: [verify, merge]\nchecks:\n  stage: verify\n",
        "stages: [verify, merge, lint]\nchecks:\n  stage: lint\n",
    )
    assert "lint" in text
    said = refusals(tmp_path, GITLAB, text, FILE)
    assert len(said) == 1
    assert said[0].endswith(
        "(1) set `needs: [parts, checks]` in job `join`, (2) set `stage: lint` in job `join`, because a job cannot name a job of a later stage in `needs`"
    )
    fixed = text.replace("  stage: merge\n", "  stage: lint\n").replace(
        NOT_NAMED, NEEDS
    )
    assert refusals(tmp_path, GITLAB, fixed, FILE) == []
