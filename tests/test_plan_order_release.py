"""In CI, a late row of a release range is judged again on only the commits that the base repository's shipping-base ref lacks; a push or PR into that base, a fork, a local run, a missing ref and a branch's own policy change all keep the whole range."""

import json
from pathlib import Path

import pytest
from conftest import commit, default_policy, git
from plan_order import order_problem
from test_plan_order import (
    ASKED,
    FIX,
    PLAN,
    PROPOSED,
    ROW,
    TEST,
    fix_plan,
    plan,
    write,
)

SHIPPING = json.dumps({"shipping": {**default_policy(), "base": "develop"}})
TAX = "def test_tax():\n    assert True\n"
SCREEN = "web/page.tsx"
SCREENS = json.dumps(
    {"shipping": {**default_policy(), "base": "develop", "ui_paths": ["web/**"]}}
)
MORE = f"{ROW}\n- [ ] More → `{TEST}::test_more`"
WORKS = "def test_works():\n    assert True\n"
RULES = ("plan first", "mock first")
BASE_REPOSITORY = "https://github.com/base/example.git"


def verdicts(root: Path, base: str, monkeypatch: pytest.MonkeyPatch) -> list[str]:
    """The order refusal of the full check and of the push check, empty when it passes."""
    found = []
    for push in ("", "refs/heads/fix/tax"):
        monkeypatch.setenv("HARD_ENG_PUSH_REF", push)
        try:
            order_problem(root, base)
            found.append("")
        except ValueError as error:
            found.append(str(error))
    return found


def last_release(root: Path, origin: str, *first: tuple[str, str]) -> str:
    """The last release on `origin`'s main, then any `first` commits."""
    write(root, "hard-eng.gates.json", SHIPPING)
    write(root, FIX, "TOTAL = 0\n")
    main = commit(root, "the last release")
    git(root, "remote", "add", "origin", origin)
    git(root, "update-ref", "refs/remotes/origin/main", main)
    for name, text in first:
        write(root, name, text)
        commit(root, f"before the range: {name}")
    return main


def interleaved(root: Path, *first: tuple[str, str]) -> tuple[str, list[str]]:
    """The last release, any `first` commits, then a range where another PR's change to the fixed file lands between this plan and its test."""
    main = last_release(root, BASE_REPOSITORY, *first)
    made = []
    for name, text in (
        ("features/other/PLAN.md", plan()),
        (PLAN, fix_plan()),
        (FIX, "TOTAL = 0\nOTHER = 1\n"),
        (TEST, TAX),
        (FIX, "TOTAL = 1\nOTHER = 1\n"),
    ):
        write(root, name, text)
        made.append(commit(root, f"interleaved PRs: {name}"))
    return main, made


def landed(
    root: Path, origin: str, rule: str, *, mock: bool = True
) -> tuple[str, list[str]]:
    """The last release, then request A with no plan, then request B whose plan names the test of A, or whose range holds the screen change of A."""
    main = last_release(root, origin, ("hard-eng.gates.json", SCREENS))
    code = (TEST, WORKS) if rule == "plan first" else (SCREEN, "<p>One</p>\n")
    ux = (PROPOSED, ASKED) if mock else ()
    made = []
    for name, text in (code, (PLAN, plan(*ux).replace(ROW, MORE))):
        write(root, name, text)
        made.append(commit(root, f"request into develop: {name}"))
    git(root, "update-ref", "refs/remotes/origin/develop", made[-1])
    return main, made


def covered(root: Path, rule: str) -> None:
    """A commit that the shipping base lacks, whose rows and mock landed before it."""
    if rule == "plan first":
        write(root, TEST, WORKS + "\n\ndef test_more():\n    assert True\n")
    else:
        write(root, SCREEN, "<p>Two</p>\n")
    commit(root, "a covered commit of the release request")


def uncovered(root: Path, rule: str) -> str:
    """A commit that the shipping base lacks, with a new test before its row or a screen change before its mock."""
    own = "features/own/PLAN.md"
    if rule == "plan first":
        write(root, "tests/test_own.py", WORKS)
        made = commit(root, "a test before its row")
        write(root, own, plan().replace(TEST, "tests/test_own.py"))
    else:
        write(root, SCREEN, "<p>Two</p>\n")
        made = commit(root, "a screen change with no mock")
        write(root, own, plan())
    commit(root, "the plan after it")
    return made


def late(root: Path, base: str, monkeypatch: pytest.MonkeyPatch) -> list[bool]:
    found = verdicts(root, base, monkeypatch)
    return [
        "regression first — `tests/test_app.py::test_tax`" in text for text in found
    ]


def ci_target(
    monkeypatch: pytest.MonkeyPatch, event: str = "pull_request", branch: str = "main"
) -> None:
    """A GitHub run of the base repository: a release PR into main unless named otherwise."""
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    monkeypatch.setenv("GITHUB_REPOSITORY", "base/example")
    monkeypatch.setenv("GITHUB_EVENT_NAME", event)
    name = "GITHUB_REF_NAME" if event == "push" else "GITHUB_BASE_REF"
    monkeypatch.setenv(name, branch)


def test_a_release_range_does_not_judge_again_what_the_shipping_base_holds(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, _ = interleaved(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", "HEAD")
    assert late(repository, main, monkeypatch) == [True, True]
    ci_target(monkeypatch)
    assert verdicts(repository, main, monkeypatch) == ["", ""]


def test_a_release_pr_checked_out_as_ci_does_judges_only_what_develop_lacks(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, _ = interleaved(repository)
    develop = git(repository, "rev-parse", "HEAD")
    git(repository, "remote", "set-url", "origin", "https://github.com/base/example")
    git(repository, "update-ref", "refs/remotes/origin/develop", develop)
    git(repository, "switch", "-q", "--detach", main)
    git(repository, "merge", "-q", "--no-ff", "-m", "Merge develop into main", develop)
    git(repository, "update-ref", "refs/remotes/pull/7/merge", "HEAD")
    for name, value in (
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_EVENT_NAME", "pull_request"),
        ("GITHUB_BASE_REF", "main"),
        ("GITHUB_HEAD_REF", "develop"),
        ("GITHUB_REF", "refs/pull/7/merge"),
        ("GITHUB_REPOSITORY", "base/example"),
    ):
        monkeypatch.setenv(name, value)
    assert verdicts(repository, main, monkeypatch) == ["", ""]


def test_a_push_or_pr_to_the_shipping_base_judges_the_whole_range(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, _ = interleaved(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", "HEAD")
    found = []
    for event in ("push", "pull_request"):
        ci_target(monkeypatch, event, "develop")
        found.append(late(repository, main, monkeypatch))
        monkeypatch.delenv("GITHUB_REF_NAME", raising=False)
    assert found == [[True, True], [True, True]]


def test_a_branch_named_like_the_shipping_base_is_judged_by_its_ancestry(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, _ = interleaved(repository)
    git(repository, "switch", "-q", "-C", "develop")
    git(repository, "update-ref", "refs/remotes/fork/develop", "HEAD")
    git(repository, "update-ref", "refs/remotes/origin/develop", main)
    ci_target(monkeypatch)
    assert late(repository, main, monkeypatch) == [True, True]


def test_commits_the_remote_shipping_base_lacks_are_judged(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, made = interleaved(repository)
    git(repository, "switch", "-q", "-C", "develop")
    ci_target(monkeypatch)
    git(repository, "update-ref", "refs/remotes/origin/develop", made[0])
    assert late(repository, main, monkeypatch) == [True, True]
    git(repository, "update-ref", "refs/remotes/origin/develop", made[2])
    assert verdicts(repository, main, monkeypatch) == ["", ""]


def test_a_branch_the_shipping_base_lacks_is_judged_as_before(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(repository, "hard-eng.gates.json", SHIPPING)
    write(repository, FIX, "TOTAL = 0\n")
    git(repository, "remote", "add", "origin", BASE_REPOSITORY)
    git(
        repository,
        "update-ref",
        "refs/remotes/origin/main",
        commit(repository, "start"),
    )
    ci_target(monkeypatch)
    write(repository, "src/develop.py", "z = 0\n")
    bases = {"new plan": commit(repository, "develop moves on")}
    write(repository, PLAN, fix_plan())
    bases["plan on develop"] = commit(repository, "an approved plan on develop")
    found: dict[str, list[bool]] = {}
    for case, base in bases.items():
        git(repository, "update-ref", "refs/remotes/origin/develop", base)
        git(repository, "switch", "-q", "-c", case.replace(" ", "-"), base)
        write(repository, FIX, "TOTAL = 1\n")
        fixed = commit(repository, "fix")
        write(repository, PLAN, fix_plan() + "\nClarification.\n")
        commit(repository, "plan")
        write(repository, TEST, TAX)
        commit(repository, "test after the fix")
        write(repository, FIX, "TOTAL = 1\nMINIMUM = 0\n")
        commit(repository, "another change to the fixed file")
        late = f"with or after the fix in commit {fixed[:12]}"
        found[case] = [late in text for text in verdicts(repository, base, monkeypatch)]
    assert found == {case: [True, True] for case in bases}


def test_a_branch_does_not_pick_the_policy_it_is_judged_by(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, _ = interleaved(repository)
    preview = {"shipping": {**default_policy(), "base": "preview"}}
    write(repository, "hard-eng.gates.json", json.dumps(preview))
    commit(repository, "the branch names its own shipping base")
    git(repository, "update-ref", "refs/remotes/origin/preview", "HEAD")
    git(repository, "update-ref", "refs/remotes/origin/develop", main)
    git(repository, "update-ref", "refs/remotes/origin/fix/tax", "HEAD")
    found = []
    for event, target in (("pull_request", "main"), ("push", "fix/tax")):
        ci_target(monkeypatch, event, target)
        found.append(late(repository, main, monkeypatch))
    assert found == [[True, True], [True, True]]


def test_a_run_whose_origin_is_not_the_base_repository_judges_the_whole_range(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, _ = interleaved(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", "HEAD")
    git(
        repository, "remote", "set-url", "origin", "https://github.com/fork/example.git"
    )
    ci_target(monkeypatch)
    found = [late(repository, main, monkeypatch)]
    for name, value in (
        ("GITLAB_CI", "true"),
        ("CI_MERGE_REQUEST_IID", "7"),
        ("CI_MERGE_REQUEST_TARGET_BRANCH_NAME", "main"),
    ):
        monkeypatch.setenv(name, value)
    git(
        repository, "remote", "set-url", "origin", "https://gitlab.com/base/example.git"
    )
    found.append(late(repository, main, monkeypatch))
    for name in ("GITHUB_ACTIONS", "GITHUB_REPOSITORY", "GITHUB_EVENT_NAME"):
        monkeypatch.delenv(name)
    found.append(late(repository, main, monkeypatch))
    assert found == [[True, True], [True, True], [True, True]]


def test_a_retry_keeps_each_other_rows_check_and_replay(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from project_files import keeping
    from regression_red import regression_candidates

    fee = "- [ ] Regression: the fee; `src/fee.py` → `tests/test_fee.py::test_fee`"
    write(repository, "hard-eng.gates.json", SHIPPING)
    write(repository, FIX, "TOTAL = 0\n")
    write(repository, "src/fee.py", "FEE = 0\n")
    main = commit(repository, "the last release")
    git(repository, "remote", "add", "origin", BASE_REPOSITORY)
    git(repository, "update-ref", "refs/remotes/origin/main", main)
    ci_target(monkeypatch)
    for name, text in (
        (
            PLAN,
            fix_plan().replace(
                "`tests/test_app.py::test_tax`", f"`tests/test_app.py::test_tax`\n{fee}"
            ),
        ),
        (TEST, TAX),
        ("src/fee.py", "FEE = 1\n"),
        ("tests/test_fee.py", "def test_fee():\n    assert True\n"),
    ):
        write(repository, name, text)
        shipped = commit(repository, f"on develop: {name}")
    git(repository, "update-ref", "refs/remotes/origin/develop", shipped)
    write(repository, FIX, "TOTAL = 1\n")
    fresh = commit(repository, "the release's own tax fix")
    with keeping("references"):
        order_problem(repository, main)
        found = [(c.leaf, c.fix_sha) for c in regression_candidates(repository, main)]
    assert found == [("test_tax", fresh)]
    git(repository, "switch", "-q", "-c", "undefined", main)
    write(repository, PLAN, fix_plan())
    commit(repository, "plan")
    write(repository, FIX, "TOTAL = 0\nWAIVER = 1\n")
    git(
        repository,
        "update-ref",
        "refs/remotes/origin/develop",
        commit(repository, "fix"),
    )
    write(repository, TEST, "def test_other():\n    assert True\n")
    write(repository, PLAN, fix_plan() + "\nClarification.\n")
    commit(repository, "a test file without the named test")
    assert "is not defined" in verdicts(repository, main, monkeypatch)[0]


def test_a_filtered_pass_is_kept_only_for_its_target_and_ref(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from change_size import judged_stage

    main, _ = interleaved(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", "HEAD")
    ci_target(monkeypatch)
    judged_stage(repository, main, "Ready", quick=False)
    found = []
    for move in ("a PR into develop", "a deleted shipping ref"):
        if move == "a PR into develop":
            ci_target(monkeypatch, "pull_request", "develop")
        else:
            ci_target(monkeypatch)
            git(repository, "update-ref", "-d", "refs/remotes/origin/develop")
        try:
            judged_stage(repository, main, "Ready", quick=False)
            found.append("")
        except ValueError as error:
            found.append(str(error))
    assert ["regression first" in text for text in found] == [True, True]


def test_a_judge_that_turns_off_kept_passes_with_one_argument_still_runs(
    repository: Path,
) -> None:
    import subprocess
    import sys

    from ship_scope import JUDGE, PLAN_PROBLEM

    main, _ = interleaved(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", main)
    hooks = str(Path(__file__).resolve().parents[1] / ".hooks")
    done = subprocess.run(
        [sys.executable, "-c", JUDGE, hooks, main, "develop"],
        cwd=repository,
        capture_output=True,
        text=True,
        check=False,
    )
    assert (done.returncode, "Traceback" in done.stderr) == (PLAN_PROBLEM, False), (
        done.stderr[-2000:]
    )


def test_a_filtered_replay_list_is_not_kept_for_a_local_full_check(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from branch_cache import remember, state_key
    from plans import plan_files

    from proof_owner import _full_order_candidates

    main, _ = interleaved(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", "HEAD")
    remember(state_key(repository, main, plan_files(repository)))
    ci_target(monkeypatch)
    assert _full_order_candidates(repository, main)[1] is None
    for name in ("GITHUB_ACTIONS", "GITHUB_EVENT_NAME", "GITHUB_BASE_REF"):
        monkeypatch.delenv(name)
    assert "regression first" in str(_full_order_candidates(repository, main)[1])


def test_a_ci_run_with_no_filtered_pass_kept_reads_no_shipping_scope(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ship_record
    from branch_cache import scoped, state_key
    from plans import plan_files

    main, _ = interleaved(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", "HEAD")
    ci_target(monkeypatch)
    read: list[tuple[object, ...]] = []

    def note(*args: object) -> None:
        read.append(args)

    monkeypatch.setattr(ship_record, "shipped_scope", note)
    key = state_key(repository, main, plan_files(repository))
    assert (scoped(repository, key), read) == (None, [])


def test_the_policy_comes_from_the_event_not_the_range_base(
    repository: Path, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    preview = json.dumps({"shipping": {**default_policy(), "base": "preview"}})
    main, made = interleaved(repository, ("hard-eng.gates.json", preview))
    point = git(repository, "rev-parse", made[0] + "^")
    git(repository, "update-ref", "refs/remotes/origin/preview", "HEAD")
    git(repository, "update-ref", "refs/remotes/origin/fix/tax", "HEAD")
    git(repository, "update-ref", "refs/remotes/origin/develop", main)
    event = tmp_path / "event.json"
    event.write_text(json.dumps({"before": main}))
    monkeypatch.setenv("GITHUB_EVENT_PATH", str(event))
    monkeypatch.setenv("CI_MERGE_REQUEST_IID", "7")
    ci_target(monkeypatch, "push", "fix/tax")
    found = [late(repository, point, monkeypatch)]
    monkeypatch.delenv("CI_MERGE_REQUEST_IID")
    git(repository, "update-ref", "-d", "refs/remotes/origin/preview")
    git(repository, "update-ref", "refs/remotes/origin/develop", "HEAD")
    ci_target(monkeypatch)
    found.append(late(repository, point, monkeypatch))
    assert found == [[True, True], [False, False]]


@pytest.mark.parametrize("rule", RULES)
def test_a_release_request_does_not_judge_again_a_landed_test_or_screen(
    repository: Path, monkeypatch: pytest.MonkeyPatch, rule: str
) -> None:
    main, made = landed(repository, BASE_REPOSITORY, rule)
    said = [
        rule in text and made[0][:12] in text
        for text in verdicts(repository, main, monkeypatch)
    ]
    ci_target(monkeypatch)
    found = [verdicts(repository, main, monkeypatch)]
    covered(repository, rule)
    found.append(verdicts(repository, main, monkeypatch))
    assert (said, found) == ([True, True], [["", ""], ["", ""]])


@pytest.mark.parametrize("rule", RULES)
def test_a_release_request_still_judges_a_test_or_screen_that_the_shipping_base_lacks(
    repository: Path, monkeypatch: pytest.MonkeyPatch, rule: str
) -> None:
    main, made = landed(repository, BASE_REPOSITORY, rule)
    ci_target(monkeypatch)
    git(repository, "update-ref", "refs/remotes/origin/develop", main)
    whole = verdicts(repository, main, monkeypatch)
    git(repository, "update-ref", "refs/remotes/origin/develop", made[-1])
    ci_target(monkeypatch, branch="develop")
    task = verdicts(repository, main, monkeypatch)
    assert [made[0][:12] in text for text in whole + task] == [True] * 4


@pytest.mark.parametrize("rule", RULES)
def test_a_landed_fault_does_not_hide_a_late_commit_of_the_release_request(
    repository: Path, monkeypatch: pytest.MonkeyPatch, rule: str
) -> None:
    main, _ = landed(repository, BASE_REPOSITORY, rule, mock=False)
    ci_target(monkeypatch)
    made = uncovered(repository, rule)
    found = verdicts(repository, main, monkeypatch)
    assert [rule in text and made[:12] in text for text in found] == [True, True]
