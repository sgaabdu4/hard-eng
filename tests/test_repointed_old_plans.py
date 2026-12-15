"""An old Complete plan that only repoints test names, or only changes its layout, is no plan of the change."""

import dataclasses
import json
import re
from pathlib import Path

import gitlab_ship
import pr_text
import push_text
import pytest
import shipping
from change_size import judged_stage, unedited_plans
from conftest import commit, git, init
from gate_config import JsonValue
from local_ui_proof import _active_plan_texts
from plan_texts import changed_plan_texts, declined_in
from ship_scope import plan_in
from test_pr_text import _UNCHANGED, _VALID, _event, _look_block, _project
from test_shipping import _SUMMARY, _UI_BODY, FakeGitHub, _fixture, _patch_gh, _pull
from test_ui_quality import NO_UX, REAL_UX, UNCHANGED_UX, VISIBLE_FILE

NAME = "features/old/PLAN.md"
ACTIVE_NAME = "features/new/PLAN.md"
ROW = "- [x] Observe the configured command exit → N/A — fixture plan has no product test."
TESTS = "def test_old():\n    pass\n\ndef test_kept():\n    pass\n"
OLD_REF = "`web/__tests__/OldComponent.test.tsx::old test name`"
NEW_REF = "`web/__tests__/NewComponent.test.tsx::new test name`"
_GL_BODY = (
    _SUMMARY + "Before: ![b](/uploads/11111111111111111111111111111111/before.png)\n"
    "After: ![a](/uploads/22222222222222222222222222222222/after.png)\n"
)
_MODIFIED_PLAN_FILES: list[dict[str, object]] = [
    VISIBLE_FILE,
    {"filename": ACTIVE_NAME, "status": "added"},
    {"filename": NAME, "status": "modified"},
]


def repository(tmp_path: Path, completed_plan: str) -> tuple[Path, str, str]:
    root = tmp_path / "project"
    init(root)
    (root / "README.md").write_text("base\n")
    (root / "tests").mkdir()
    (root / "tests/test_one.py").write_text(TESTS)
    old = completed_plan.replace(
        ROW,
        "- [x] Observe the configured command exit → `tests/test_one.py::test_old`.",
    )
    (root / NAME).parent.mkdir(parents=True)
    (root / NAME).write_text(old)
    return root, old, commit(root, "base")


def test_a_repointed_or_reformatted_old_complete_plan_is_no_active_plan(
    tmp_path: Path, completed_plan: str
) -> None:
    """The repointed plan passes today's rules, so it was judged as a plan of the change; a layout change was already skipped."""
    root, old, base = repository(tmp_path, completed_plan)
    (root / NAME).write_text(old.replace("test_old", "test_kept"))
    assert unedited_plans(root, base, {NAME}) == {NAME}
    assert _active_plan_texts(root, base, {NAME}) == {}
    (root / NAME).write_text(old.replace("\n## ", "\n\n## "))
    assert _active_plan_texts(root, base, {NAME}) == {}


def test_a_colon_row_without_an_arrow_repoints_as_unchanged(
    completed_plan: str,
) -> None:
    """A checkbox row that names its test after a colon, with no `→`, repoints like an arrow row; a name in the prose before the colon or after the proof repoints too (#987), and the other words stay strict."""
    from plan_tests import plan_text_unchanged

    colon = completed_plan.replace(
        ROW,
        "- [x] Observe the configured command exit: `tests/test_one.py::test_old`.",
    )
    assert plan_text_unchanged(colon, colon.replace("test_old", "test_kept")) is True
    edited = colon.replace("command exit:", "command result:")
    assert plan_text_unchanged(colon, edited) is False
    prose = colon.replace("exit: `", "exit of `tests/test_one.py::test_kept`: `")
    assert plan_text_unchanged(prose, prose.replace("test_kept", "test_gone")) is True
    assert plan_text_unchanged(prose, prose.replace("exit of", "result of")) is False
    later = colon.replace(
        "test_old`.", "test_old`. The job must run `tests/test_one.py::test_kept`."
    )
    assert plan_text_unchanged(later, later.replace("test_old", "test_new")) is True
    assert plan_text_unchanged(later, later.replace("test_kept", "test_gone")) is True
    assert plan_text_unchanged(later, later.replace("must run", "may run")) is False


BACKTICK_ROW = (
    "- [x] Old credentials fail after deletion. "
    "`pkg/test/delete_test.dart::Auth is deleted last`"
)
TWO_REF_ROW = (
    "- [x] Both stores drop the user. `pkg/test/store_test.dart::drops the row` "
    "and `pkg/test/cache_test.dart::drops the entry`."
)


def test_a_backtick_row_without_an_arrow_or_colon_repoints_as_unchanged(
    completed_plan: str,
) -> None:
    """#987: a row that names its tests in backticks after a sentence, with no `→` and no colon, repoints like an arrow row; its words stay strict, and only a Complete plan is read this way."""
    from plan_tests import plan_text_unchanged

    one = completed_plan.replace(ROW, BACKTICK_ROW)
    repointed = one.replace("Auth is deleted last", "Auth goes last")
    assert plan_text_unchanged(one, repointed) is True
    assert (
        plan_text_unchanged(one, one.replace("Old credentials", "Credentials")) is False
    )
    two = completed_plan.replace(ROW, TWO_REF_ROW)
    both = two.replace("drops the row", "removes the row").replace(
        "drops the entry", "removes the entry"
    )
    assert plan_text_unchanged(two, both) is True
    assert plan_text_unchanged(two, both.replace("Both stores", "All stores")) is False
    dropped = two.replace(" and `pkg/test/cache_test.dart::drops the entry`", "")
    assert plan_text_unchanged(two, dropped) is False
    assert plan_text_unchanged(two, two.replace("` and `", "` or `")) is False
    for stage in ("Draft", "Ready"):
        early = one.replace("Status: Complete", f"Status: {stage}")
        assert (
            plan_text_unchanged(early, early.replace("deleted last", "gone")) is False
        )


def test_repointing_an_old_plan_with_a_legacy_delivery_target_gives_the_untouched_result(
    tmp_path: Path, completed_plan: str
) -> None:
    """An old plan whose `Delivery target:` line predates today's values fails only the shipping rule; a repoint must not make it a plan of the change, and a word edit still must."""
    root, old, _ = repository(tmp_path, completed_plan)
    legacy = old + "\nDelivery target: Local commit only.\n"
    (root / NAME).write_text(legacy)
    base = commit(root, "legacy delivery target")
    mine = root / "features/mine/PLAN.md"
    mine.parent.mkdir(parents=True)
    mine.write_text(completed_plan)
    untouched = judged_stage(root, base, None)

    repointed = legacy.replace("test_old", "test_kept")
    (root / NAME).write_text(repointed)
    assert judged_stage(root, base, None) == untouched

    (root / NAME).write_text(
        repointed.replace("Verify fixture command exits", "Verify the exit")
    )
    with pytest.raises(ValueError, match="Delivery target"):
        judged_stage(root, base, None)


def test_a_really_edited_old_complete_plan_is_still_an_active_plan(
    tmp_path: Path, completed_plan: str
) -> None:
    root, old, base = repository(tmp_path, completed_plan)
    edited = old.replace("test_old", "test_kept").replace(
        "Verify fixture command exits", "Verify the fixture command and its exit"
    )
    (root / NAME).write_text(edited)
    assert unedited_plans(root, base, {NAME}) == set()
    assert _active_plan_texts(root, base, {NAME}) == {NAME: edited}


def files_of(*items: tuple[str, str]) -> list[dict[str, JsonValue]]:
    return [{"filename": name, "status": status} for name, status in items]


def test_a_pr_that_only_repoints_or_reformats_an_old_plan_needs_no_plan_flag(
    tmp_path: Path, completed_plan: str
) -> None:
    """`ship --stage delivered` named such a plan as the PR's plan; it asks for --plan only for a plan the PR added or edited."""
    root, old, base = repository(tmp_path, completed_plan)
    (root / NAME).write_text(old.replace("test_old", "test_kept"))
    repointed = commit(root, "repoint")
    changed = files_of((NAME, "modified"))
    assert plan_in(root, base, repointed, changed) is None
    (root / NAME).write_text(old.replace("\n## ", "\n\n## "))
    reformatted = commit(root, "format")
    assert plan_in(root, base, reformatted, changed) is None


def test_a_pr_that_adds_or_edits_a_plan_still_names_it(
    tmp_path: Path, completed_plan: str
) -> None:
    root, old, base = repository(tmp_path, completed_plan)
    (root / NAME).write_text(old.replace("Verify fixture", "Verify a changed fixture"))
    edited = commit(root, "edit")
    assert plan_in(root, base, edited, files_of((NAME, "modified"))) == NAME
    assert plan_in(root, base, edited, files_of((NAME, "added"))) == NAME
    assert plan_in(root, base, "0" * 40, files_of((NAME, "modified"))) == NAME


def test_a_pr_that_adds_one_plan_and_edits_another_names_the_added_plan(
    tmp_path: Path, completed_plan: str
) -> None:
    root, old, base = repository(tmp_path, completed_plan)
    (root / NAME).write_text(old.replace("Verify fixture", "Verify a changed fixture"))
    (root / ACTIVE_NAME).parent.mkdir(parents=True)
    (root / ACTIVE_NAME).write_text(completed_plan)
    head = commit(root, "add one plan and edit another")
    both = files_of((NAME, "modified"), (ACTIVE_NAME, "added"))
    assert plan_in(root, base, head, both) == ACTIVE_NAME
    assert plan_in(root, base, head, files_of((NAME, "modified"))) == NAME
    two = files_of((NAME, "added"), (ACTIVE_NAME, "added"))
    assert plan_in(root, base, head, two) == NAME


def test_a_pr_that_archives_a_plan_and_rewrites_it_in_place_names_the_rewritten_plan(
    tmp_path: Path, completed_plan: str
) -> None:
    root, old, base = repository(tmp_path, completed_plan)
    archive = "features/archive/PLAN.md"
    (root / archive).parent.mkdir(parents=True)
    (root / archive).write_text(old)
    (root / NAME).write_text(completed_plan)
    head = commit(root, "archive the old plan and write the next one in its place")
    files = files_of((archive, "added"), (NAME, "modified"))
    assert plan_in(root, base, head, files) == NAME
    (root / archive).write_text(old.replace("test_old", "test_kept"))
    repointed = commit(root, "repoint a test of the archived plan")
    assert plan_in(root, base, repointed, files) == NAME


def test_plan_in_does_not_fetch_added_plans_when_two_plans_are_added(
    tmp_path: Path, completed_plan: str
) -> None:
    root, _, base = repository(tmp_path, completed_plan)
    remote_calls: list[tuple[str, str]] = []

    def record(ref: str, name: str) -> str | None:
        remote_calls.append((ref, name))
        return None

    two = files_of((NAME, "added"), (ACTIVE_NAME, "added"))
    assert plan_in(root, base, "e" * 40, two, record) == NAME
    assert remote_calls == []
    copied = files_of((NAME, "copied"), (ACTIVE_NAME, "copied"))
    assert plan_in(root, base, "e" * 40, copied, record) == NAME
    assert remote_calls == []


def _historical_ui_plans(completed_plan: str) -> tuple[str, str, str]:
    old_base = completed_plan.replace(
        ROW, f"- [x] Observe src/ screen helper → {OLD_REF}."
    )
    old_repointed = old_base.replace(OLD_REF, NEW_REF)
    active_ui = completed_plan.replace(NO_UX, REAL_UX).replace(
        ROW, "- [x] Observe src/App.tsx render → `tests/test_one.py::test_kept`."
    )
    return old_base, old_repointed, active_ui


def _pr_body_with_look() -> str:
    return f"{_UI_BODY}\n{_look_block()}\n{_VALID}"


def _remote_pr_check(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    body: str,
    files: list[dict[str, object]],
    *,
    head_files: dict[str, str],
    base_files: dict[str, str] | None = None,
    base_sha: str | None = "a" * 40,
) -> tuple[Path, FakeGitHub]:
    tmp_path.mkdir(parents=True, exist_ok=True)
    root = _project(tmp_path, ui_paths=["src/**"])
    pull_dir = tmp_path / "pull"
    pull_dir.mkdir()
    pull_data = _pull(_fixture(pull_dir), body=body)
    if isinstance(pull_data["base"], dict):
        pull_data["base"]["sha"] = base_sha
    fake = FakeGitHub(pull_data, [], files)
    fake.codeowners.update(head_files)
    fake.base_files.update(base_files or {})
    _patch_gh(monkeypatch, fake)
    return root, fake


def test_pr_text_remote_excludes_repointed_historical_complete_plan_beside_active_ui_plan(
    tmp_path: Path, completed_plan: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    """GitHub #796: remote pr-text, CI event_problem, and ship ready_problem ignore a test-ref-only historical Complete plan."""
    old_base, old_repointed, active_ui = _historical_ui_plans(completed_plan)
    body = _pr_body_with_look()
    root, fake = _remote_pr_check(
        tmp_path / "mod",
        monkeypatch,
        body,
        _MODIFIED_PLAN_FILES,
        head_files={ACTIVE_NAME: active_ui, NAME: old_repointed},
        base_files={NAME: old_base},
    )
    assert pr_text.pr_text_command(root, "1") == 0
    base_reads = [
        call[-1]
        for call in fake.calls
        if "/contents/" in call[-1] and "ref=" + "a" * 40 in call[-1]
    ]
    assert base_reads == [f"repos/acme/widget/contents/{NAME}?ref={'a' * 40}"]

    event_path = Path(_event(tmp_path / "mod", body))
    payload = json.loads(event_path.read_text())
    payload["pull_request"]["base"]["sha"] = "a" * 40
    event_path.write_text(json.dumps(payload))
    assert pr_text.event_problem(str(event_path), root) is None

    pull = shipping._pull(root, "acme", "widget", 1)
    assert pr_text.ready_problem(pull, root, 1) is None

    renamed_name = "features/moved/PLAN.md"
    renamed_files: list[dict[str, object]] = [
        VISIBLE_FILE,
        {"filename": ACTIVE_NAME, "status": "added"},
        {"filename": renamed_name, "previous_filename": NAME, "status": "renamed"},
    ]
    root_ren, _ = _remote_pr_check(
        tmp_path / "ren",
        monkeypatch,
        body,
        renamed_files,
        head_files={ACTIVE_NAME: active_ui, renamed_name: old_repointed},
        base_files={NAME: old_base},
    )
    assert pr_text.pr_text_command(root_ren, "1") == 0


def test_pr_text_local_body_file_excludes_repointed_historical_complete_plan_and_keeps_strict_guards(
    tmp_path: Path, completed_plan: str, capsys: pytest.CaptureFixture[str]
) -> None:
    """Local pr-text --body-file matches local_ui_proof on repointed old plans and enforces strict guards."""
    old_base, old_repointed, active_ui = _historical_ui_plans(completed_plan)
    repo_parent = tmp_path / "repo"
    repo_parent.mkdir()
    root = _project(repo_parent, ui_paths=["src/**"])
    (root / "src").mkdir()
    (root / "src/App.tsx").write_text("export const App = () => <p>Old</p>;\n")
    (root / NAME).parent.mkdir(parents=True)
    (root / NAME).write_text(old_base)
    ready_name = "features/ready/PLAN.md"
    ready_plan = old_base.replace("Status: Complete", "Status: Ready")
    (root / ready_name).parent.mkdir(parents=True)
    (root / ready_name).write_text(ready_plan)
    commit(root, "base")
    git(root, "branch", "-f", "main", "HEAD")
    git(root, "update-ref", "refs/remotes/origin/main", git(root, "rev-parse", "main"))

    (root / "src/App.tsx").write_text("export const App = () => <p>New</p>;\n")
    (root / NAME).write_text(old_repointed)
    (root / ACTIVE_NAME).parent.mkdir(parents=True)
    (root / ACTIVE_NAME).write_text(active_ui)
    body = tmp_path / "body.md"
    body.write_text(_pr_body_with_look())
    assert pr_text.pr_text_command(root, body_file=str(body), base="main") == 0

    (root / NAME).write_text(old_repointed.replace("Verify fixture", "Changed fixture"))
    assert pr_text.pr_text_command(root, body_file=str(body), base="main") == 1
    assert "ux_reference says N/A" in capsys.readouterr().err

    (root / NAME).write_text(old_repointed)
    (root / ready_name).write_text(ready_plan.replace("\n## ", "\n\n## "))
    assert pr_text.pr_text_command(root, body_file=str(body), base="main") == 1
    assert "ux_reference says N/A" in capsys.readouterr().err
    (root / ready_name).write_text(ready_plan)

    added_na = root / "features/added-na/PLAN.md"
    added_na.parent.mkdir(parents=True)
    added_na.write_text(old_base)
    assert pr_text.pr_text_command(root, body_file=str(body), base="main") == 1
    assert "ux_reference says N/A" in capsys.readouterr().err
    added_na.unlink()

    (root / ACTIVE_NAME).unlink()
    unchanged_old = old_base.replace(NO_UX, UNCHANGED_UX)
    (root / NAME).write_text(unchanged_old)
    commit(root, "seed unchanged historical plan on branch base")
    git(root, "branch", "-f", "main", "HEAD")
    git(root, "update-ref", "refs/remotes/origin/main", git(root, "rev-parse", "main"))
    (root / "src/App.tsx").write_text("export const App = () => <p>Third</p>;\n")
    (root / NAME).write_text(unchanged_old.replace(OLD_REF, NEW_REF))
    body.write_text(_UNCHANGED + _VALID)
    assert pr_text.pr_text_command(root, body_file=str(body), base="main") == 1
    assert "UI appearance: unchanged" in capsys.readouterr().err


def test_a_sibling_pr_checks_the_shipping_base_as_well_as_its_explicit_base(
    tmp_path: Path, completed_plan: str
) -> None:
    old, repointed, _ = _historical_ui_plans(completed_plan)
    root = _project(tmp_path, ui_paths=["src/**"])
    (root / "src").mkdir()
    (root / "src/App.tsx").write_text("export const App = () => <p>Old</p>;\n")
    previous = commit(root, "Earlier shipping tip")
    (root / NAME).parent.mkdir(parents=True)
    (root / NAME).write_text(old)
    explicit = commit(root, "Completed plan on local main")
    git(root, "branch", "-f", "main", explicit)
    git(root, "update-ref", "refs/remotes/origin/main", previous)
    sibling = tmp_path / "sibling"
    git(root, "worktree", "add", "-qb", "sibling", str(sibling))
    (sibling / "src/App.tsx").write_text("export const App = () => <p>New</p>;\n")
    (sibling / NAME).write_text(repointed)

    problems = pr_text.local_body_problems(
        sibling, _pr_body_with_look(), "main", None, guarded=True
    )
    assert any("ux_reference says N/A" in problem for problem in problems)


def test_pr_text_remote_strict_guards_catch_edited_added_non_complete_missing_base_and_no_active_plan(
    tmp_path: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """Every negative boundary stays refused on remote pr-text."""
    old_base, old_repointed, active_ui = _historical_ui_plans(completed_plan)
    body = _pr_body_with_look()
    cases: list[
        tuple[
            str,
            str,
            list[dict[str, object]],
            dict[str, str],
            dict[str, str],
            str | None,
            str,
        ]
    ] = [
        (
            "prose-edit",
            body,
            [
                VISIBLE_FILE,
                {"filename": ACTIVE_NAME, "status": "added"},
                {"filename": NAME, "status": "modified"},
            ],
            {
                ACTIVE_NAME: active_ui,
                NAME: old_repointed.replace("Verify fixture", "Edited fixture"),
            },
            {NAME: old_base},
            "a" * 40,
            "ux_reference says N/A",
        ),
        (
            "ready-to-complete",
            body,
            [
                VISIBLE_FILE,
                {"filename": ACTIVE_NAME, "status": "added"},
                {"filename": NAME, "status": "modified"},
            ],
            {ACTIVE_NAME: active_ui, NAME: old_repointed},
            {NAME: old_base.replace("Status: Complete", "Status: Ready")},
            "a" * 40,
            "ux_reference says N/A",
        ),
        (
            "non-complete-reformat",
            body,
            [
                VISIBLE_FILE,
                {"filename": ACTIVE_NAME, "status": "added"},
                {"filename": NAME, "status": "modified"},
            ],
            {
                ACTIVE_NAME: active_ui,
                NAME: old_base.replace("Status: Complete", "Status: Ready").replace(
                    "\n## ", "\n\n## "
                ),
            },
            {NAME: old_base.replace("Status: Complete", "Status: Ready")},
            "a" * 40,
            "ux_reference says N/A",
        ),
        (
            "added-na-complete",
            body,
            [
                VISIBLE_FILE,
                {"filename": ACTIVE_NAME, "status": "added"},
                {"filename": NAME, "status": "added"},
            ],
            {ACTIVE_NAME: active_ui, NAME: old_repointed},
            {NAME: old_base},
            "a" * 40,
            "ux_reference says N/A",
        ),
        (
            "non-plan-renamed-to-plan",
            body,
            [
                VISIBLE_FILE,
                {"filename": ACTIVE_NAME, "status": "added"},
                {
                    "filename": NAME,
                    "previous_filename": "docs/notes.md",
                    "status": "renamed",
                },
            ],
            {ACTIVE_NAME: active_ui, NAME: old_repointed},
            {"docs/notes.md": old_base},
            "a" * 40,
            "ux_reference says N/A",
        ),
        (
            "missing-base-sha",
            body,
            [
                VISIBLE_FILE,
                {"filename": ACTIVE_NAME, "status": "added"},
                {"filename": NAME, "status": "modified"},
            ],
            {ACTIVE_NAME: active_ui, NAME: old_repointed},
            {NAME: old_base},
            None,
            "ux_reference says N/A",
        ),
        (
            "unreadable-base-blob",
            body,
            [
                VISIBLE_FILE,
                {"filename": ACTIVE_NAME, "status": "added"},
                {"filename": NAME, "status": "modified"},
            ],
            {ACTIVE_NAME: active_ui, NAME: old_repointed},
            {},
            "a" * 40,
            "ux_reference says N/A",
        ),
        (
            "only-historical-unchanged-plan-no-active",
            _UNCHANGED + _VALID,
            [VISIBLE_FILE, {"filename": NAME, "status": "modified"}],
            {NAME: old_repointed.replace(NO_UX, UNCHANGED_UX)},
            {NAME: old_base.replace(NO_UX, UNCHANGED_UX)},
            "a" * 40,
            "UI appearance: unchanged",
        ),
    ]
    for label, case_body, files, head_files, base_files, base_sha, expected in cases:
        root, _ = _remote_pr_check(
            tmp_path / label,
            monkeypatch,
            case_body,
            files,
            head_files=head_files,
            base_files=base_files,
            base_sha=base_sha,
        )
        assert pr_text.pr_text_command(root, "1") == 1, label
        assert expected in capsys.readouterr().err, label


def test_gitlab_mr_text_excludes_repointed_historical_complete_plan_and_enforces_strict_guards(
    tmp_path: Path, completed_plan: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    old_base, old_repointed, active_ui = _historical_ui_plans(completed_plan)
    gl_parent = tmp_path / "gl"
    gl_parent.mkdir()
    root = _project(gl_parent, ui_paths=["src/**"])
    body = f"{_GL_BODY}\n{_look_block()}\n{_VALID}"
    head_sha, base_sha = "b" * 40, "a" * 40
    pull = shipping._PullRequest(
        state="open",
        draft=False,
        head_ref="feat/ui",
        head_sha=head_sha,
        head_repository="acme/app",
        base_ref="main",
        base_repository="acme/app",
        body=body,
        mergeable=True,
        mergeable_state="clean",
        merged=False,
        merged_at=None,
        merge_commit_sha=None,
        commits=1,
        rebaseable=True,
        base_sha=base_sha,
    )
    files: list[dict[str, JsonValue]] = [
        {"filename": "src/App.tsx", "status": "modified", "patch": "+<p>New</p>"},
        {"filename": ACTIVE_NAME, "status": "added"},
        {"filename": NAME, "status": "modified"},
    ]
    blobs: dict[tuple[str, str], str] = {
        (ACTIVE_NAME, head_sha): active_ui,
        (NAME, head_sha): old_repointed,
        (NAME, base_sha): old_base,
    }

    def _changed(
        _root: Path, _host: str, _project: str, _iid: int
    ) -> list[dict[str, JsonValue]]:
        return files

    def _raw(_root: Path, _host: str, _project: str, path: str, ref: str) -> str:
        if (path, ref) not in blobs:
            raise shipping.ShippingError("404")
        return blobs[(path, ref)]

    monkeypatch.setattr(gitlab_ship, "gitlab_changed_files", _changed)
    monkeypatch.setattr(gitlab_ship, "gitlab_raw_file", _raw)
    assert (
        gitlab_ship.gitlab_mr_text_problem(pull, root, "gitlab.com", "acme/app", 9)
        is None
    )

    blobs[(NAME, head_sha)] = old_repointed.replace("Verify fixture", "Edited fixture")
    edited_err = gitlab_ship.gitlab_mr_text_problem(
        pull, root, "gitlab.com", "acme/app", 9
    )
    assert edited_err is not None and "ux_reference says N/A" in edited_err

    blobs[(NAME, head_sha)] = old_repointed
    no_base = dataclasses.replace(pull, base_sha=None)
    no_base_err = gitlab_ship.gitlab_mr_text_problem(
        no_base, root, "gitlab.com", "acme/app", 9
    )
    assert no_base_err is not None and "ux_reference says N/A" in no_base_err


def test_push_challenge_and_declined_findings_ignore_repointed_historical_complete_plan(
    tmp_path: Path, completed_plan: str
) -> None:
    """Same-cause fix in challenge.py: repointed historical Complete plans do not trigger push challenge or leak old declines."""
    old_base = (
        completed_plan.replace(ROW, f"- [x] Observe command exit → {OLD_REF}.")
        + "\n- Review declined: app.py:1 old finding :: old reason\n"
    )
    root = tmp_path / "repo"
    init(root)
    (root / "app.py").write_text("value = 1\n")
    (root / NAME).parent.mkdir(parents=True)
    (root / NAME).write_text(old_base)
    base = commit(root, "base").strip()
    git(root, "branch", "-M", "main")
    git(root, "switch", "-qc", "feature")

    (root / "extra.py").write_text("value = 2\n")
    (root / ACTIVE_NAME).parent.mkdir(parents=True)
    (root / ACTIVE_NAME).write_text(
        completed_plan.replace("Status: Complete", "Status: Ready")
    )
    (root / NAME).write_text(old_base.replace(OLD_REF, NEW_REF))
    repointed_rev = commit(root, "repoint old plan beside Ready plan").strip()

    policy: shipping.ShippingPolicy = {
        "base": "main",
        "checks": ["build"],
        "ui_paths": [],
        "ui_library": [],
        "ci_seconds": 180,
        "pre_push_seconds": 180,
        "pre_push_checks": "local",
        "pre_push_mutation_seconds": 0,
        "delivery": [],
    }
    push_text.enforce_push_challenge(
        root, repointed_rev, "refs/heads/feature", policy, base
    )
    assert declined_in(changed_plan_texts(root, base, repointed_rev)) == []

    (root / NAME).write_text(
        old_base.replace(OLD_REF, NEW_REF).replace("Verify fixture", "Changed fixture")
    )
    edited_rev = commit(root, "actually edit historical Complete plan").strip()
    with pytest.raises(ValueError, match="has no independent review"):
        push_text.enforce_push_challenge(
            root, edited_rev, "refs/heads/feature", policy, base
        )

    (root / NAME).unlink()
    moved = root / "features/moved/PLAN.md"
    moved.parent.mkdir(parents=True)
    moved.write_text(old_base.replace(OLD_REF, NEW_REF))
    renamed_rev = commit(root, "rename and repoint historical Complete plan").strip()
    push_text.enforce_push_challenge(
        root, renamed_rev, "refs/heads/feature", policy, base
    )
    assert declined_in(changed_plan_texts(root, base, renamed_rev)) == []

    moved.write_text(
        old_base.replace(OLD_REF, NEW_REF).replace("Verify fixture", "Changed fixture")
    )
    renamed_edited_rev = commit(
        root, "rename and edit historical Complete plan"
    ).strip()
    with pytest.raises(ValueError, match="has no independent review"):
        push_text.enforce_push_challenge(
            root, renamed_edited_rev, "refs/heads/feature", policy, base
        )


def test_pr_text_remote_reads_historical_plan_from_merge_base_when_base_tip_diverged(
    tmp_path: Path, completed_plan: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    """When the target branch edits an old plan after the branch point, remote pr-text compares against merge_base_commit."""
    old_base, old_repointed, active_ui = _historical_ui_plans(completed_plan)
    merge_base_sha = "m" * 40
    base_tip_sha = "a" * 40
    root, fake = _remote_pr_check(
        tmp_path / "diverged",
        monkeypatch,
        _pr_body_with_look(),
        _MODIFIED_PLAN_FILES,
        head_files={ACTIVE_NAME: active_ui, NAME: old_repointed},
        base_files={NAME: old_base.replace("# Fixture", "# Retitled fixture")},
        base_sha=base_tip_sha,
    )
    fake.comparison = {"behind_by": 1, "merge_base_commit": {"sha": merge_base_sha}}
    fake.ref_files[(NAME, merge_base_sha)] = old_base
    assert pr_text.pr_text_command(root, "1") == 0
    compare_calls = [call[-1] for call in fake.calls if "/compare/" in call[-1]]
    assert len(compare_calls) == 1


def test_pr_text_remote_fails_closed_when_compare_cannot_resolve_merge_base(
    tmp_path: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """When GitHub /compare/ times out or lacks merge_base_commit, keep the plan in the check (fail closed)."""
    _, old_repointed, active_ui = _historical_ui_plans(completed_plan)
    edited_plan = old_repointed.replace("Verify fixture", "Concurrently edited fixture")
    body = _pr_body_with_look()
    root, fake = _remote_pr_check(
        tmp_path / "missing-mb",
        monkeypatch,
        body,
        _MODIFIED_PLAN_FILES,
        head_files={ACTIVE_NAME: active_ui, NAME: edited_plan},
        base_files={NAME: edited_plan},
    )
    fake.comparison = {"behind_by": 0}
    assert pr_text.pr_text_command(root, "1") == 1
    assert "ux_reference says N/A" in capsys.readouterr().err

    root_to, fake_to = _remote_pr_check(
        tmp_path / "timeout",
        monkeypatch,
        body,
        _MODIFIED_PLAN_FILES,
        head_files={ACTIVE_NAME: active_ui, NAME: edited_plan},
        base_files={NAME: edited_plan},
    )
    real_call = fake_to.__call__

    def _timeout(repo: Path, *args: str) -> str:
        if args and "/compare/" in args[-1]:
            raise shipping.ShippingError("timeout")
        return real_call(repo, *args)

    monkeypatch.setattr(shipping, "gh", _timeout)
    assert pr_text.pr_text_command(root_to, "1") == 1
    assert "ux_reference says N/A" in capsys.readouterr().err


STRICT_WORD_ROWS = [
    (
        (
            "- [x] Run `tests/smoke.py::test_auth` in src/ smoke job "
            "→ `tests/ci.py::test_old` (passes on Linux)."
        ),
        "smoke job",
    ),
    (
        (
            "- [x] Ruff settings fail → `tests/test_strict.py::test_ruff_old`; "
            "gate flags for `tests/smoke.py::test_auth` → "
            "`tests/test_setup.py::test_gate_old` (proved by `tests/test_setup.py::test_ok`)."
        ),
        "gate flags",
    ),
    (
        (
            "- [x] Ruff settings fail → `tests/test_strict.py::test_ruff_old`; "
            "smoke job runs `tests/smoke.py::test_auth`; "
            "gate flags → `tests/test_setup.py::test_gate_old`."
        ),
        "smoke job runs",
    ),
    (
        (
            "- [x] Check both → `tests/a.py::test_one` and `tests/b.py::test_two`; "
            "`tests/smoke.py::test_auth` runs in smoke → `tests/c.py::test_three`."
        ),
        "runs in smoke",
    ),
    (
        (
            "- [x] Unknown commit refuses → `tests/a.py::test_one` refuses; "
            "`tests/b.py::test_two` still refuses, unchanged."
        ),
        "still refuses",
    ),
    (
        (
            "- [x] Rule A → `tests/a.py::test_one`. "
            "Proposal B → new `tests/b.py::test_two`."
        ),
        "Proposal B",
    ),
    ("- [x] Run `tests/smoke.py::test_auth` in src/ smoke job.", "smoke job"),
    (
        (
            "- [x] Saved files keep their mode: `tests/a.py::test_mode`; "
            "a second save stays blocked: `tests/b.py::test_retry`."
        ),
        "stays blocked",
    ),
    (
        (
            "- [x] Lists return every field. `tests/a.py::test_fields` passes. "
            "The lookup keeps its index: `tests/a.py::test_index`."
        ),
        "keeps its index",
    ),
    (
        "- [x] `tests/a.py::test_menu` passes on its fakes → it failed on 2 cases before.",
        "on its fakes",
    ),
    (
        (
            "- [x] The user turns sync off → E2E "
            "`tests/e2e/a.spec.ts::sync stays off at ${width}px`; "
            "a report opens → `tests/e2e/b.spec.ts::opens a report`."
        ),
        "sync off",
    ),
    (
        (
            "- [x] A failed upload counts as a try (`tests/a.py::test_three_tries`, "
            "and `tests/b.py::test_stop`) → the retries stop."
        ),
        "counts as a try",
    ),
]


@pytest.mark.parametrize(
    ("row", "words"), STRICT_WORD_ROWS, ids=[words for _, words in STRICT_WORD_ROWS]
)
def test_every_test_name_on_a_row_repoints_and_its_words_stay_strict(
    completed_plan: str, row: str, words: str
) -> None:
    """#987: every name that the missing-test check reads may repoint, before or after an arrow, after a colon or in prose; a changed word outside the names is still a change."""
    from plan_tests import plan_text_unchanged

    base = completed_plan.replace(ROW, row)
    for name in re.findall(r"::([^`]+)`", row):
        repointed = base.replace(f"::{name}`", f"::{name} renamed`")
        assert plan_text_unchanged(base, repointed) is True, name
    assert plan_text_unchanged(base, base.replace(words, f"{words} too")) is False


def test_an_edited_old_plan_with_a_name_before_its_arrow_is_still_the_changes_plan(
    tmp_path: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    old_base = completed_plan.replace(ROW, STRICT_WORD_ROWS[0][0])
    edited_before = old_base.replace("smoke job", "nightly job")
    _, _, active_ui = _historical_ui_plans(completed_plan)
    files: list[dict[str, object]] = [
        VISIBLE_FILE,
        {"filename": ACTIVE_NAME, "status": "added"},
        {"filename": NAME, "status": "modified"},
    ]
    root, _ = _remote_pr_check(
        tmp_path / "before-arrow",
        monkeypatch,
        _pr_body_with_look(),
        files,
        head_files={ACTIVE_NAME: active_ui, NAME: edited_before},
        base_files={NAME: old_base},
    )
    assert pr_text.pr_text_command(root, "1") == 1
    assert "ux_reference says N/A" in capsys.readouterr().err
