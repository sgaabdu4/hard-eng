"""A plan with a visible change names the shared part of each control before any code is built."""

import hashlib
import json
import unicodedata
from pathlib import Path
from unittest.mock import Mock

import pytest
from conftest import commit, git, init
from plans import validate_plan

MOCKUP = b"mockup-image-bytes"
NEW_PART = (
    "Search box — new `src/ui/SearchField.tsx` — mockup ![Mockup](design/search.png)"
)


def with_controls(visual_plan: str, line: str | None) -> str:
    text = "" if line is None else f"Controls: {line}\n"
    return visual_plan.replace(
        "Controls: None — the fixture changes only wording.\n", text
    )


@pytest.fixture
def project(tmp_path: Path) -> Path:
    root = tmp_path / "project"
    init(root)
    (root / "src/ui").mkdir(parents=True)
    (root / "src/ui/PasswordField.tsx").write_text("export {};\n")
    (root / "design").mkdir()
    (root / "design/search.png").write_bytes(MOCKUP)
    (root / "README.md").write_text("project\n")
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"shipping": {"ui_paths": ["src/**"]}})
    )
    (root / "src/ui/Card.test.tsx").write_text("export {};\n")
    (root / "src/ui/Untracked.tsx").write_text("export {};\n")
    (root / ".gitignore").write_text("src/ui/Untracked.tsx\n")
    commit(root, "parts")
    return root


def refusal(project: Path, visual_plan: str, line: str | None) -> str:
    path = project / "PLAN.md"
    path.write_text(with_controls(visual_plan, line))
    with pytest.raises(ValueError) as error:
        validate_plan(path)
    return str(error.value)


@pytest.mark.parametrize(
    ("line", "words"),
    [
        (None, "Controls"),
        ("Password box — reuses `src/ui/Missing.tsx`", "src/ui/Missing.tsx"),
        ("Search box — new `src/ui/SearchField.tsx`", "mockup"),
        ("Password box", "reuses"),
        ("Password box — reuses `README.md`", "ui_paths"),
        ("Password box — reuses `.`", "one file"),
        ("Password box — reuses `src/ui`", "one file"),
        ("Password box — reuses `src/ui/Card.test.tsx`", "test file"),
        (
            "Search box — new `src/ui/SearchField.tsx` — mockup ![M](https://example.test/m.png)",
            "image file in the repository",
        ),
        (NEW_PART, "no `look` record"),
    ],
    ids=[
        "missing",
        "path-not-found",
        "new-without-mockup",
        "no-part",
        "outside-ui-paths",
        "dot",
        "folder",
        "test-file",
        "mockup-url",
        "mockup-not-looked-at",
    ],
)
def test_a_visible_plan_needs_a_real_shared_part_for_each_control(
    project: Path, visual_plan: str, line: str | None, words: str
) -> None:
    assert words in refusal(project, visual_plan, line)


def record_look(project: Path) -> None:
    folder = project / ".git/hard-eng/look"
    folder.mkdir(parents=True)
    digest = hashlib.sha256(MOCKUP).hexdigest()
    (folder / "abc.json").write_text(
        json.dumps({"images": [{"sha256": digest, "read": True}]})
    )


@pytest.mark.parametrize(
    "line",
    [
        "Password box — reuses `src/ui/PasswordField.tsx`",
        f"Password box — reuses `src/ui/PasswordField.tsx`; {NEW_PART}",
        "None — only the wording of a heading changes",
    ],
    ids=["reuse", "reuse-and-new", "none"],
)
def test_reused_new_and_no_controls_are_accepted(
    project: Path, visual_plan: str, line: str
) -> None:
    record_look(project)
    path = project / "PLAN.md"
    path.write_text(with_controls(visual_plan, line))
    assert validate_plan(path) == "Complete"


def test_the_full_gate_refuses_a_reused_part_that_git_does_not_track(
    project: Path,
) -> None:
    from plan_controls import tracked_problem

    line = "Controls: Password box — reuses `src/ui/Untracked.tsx`\n"
    assert "not a tracked file" in str(tracked_problem(line, project))
    kept = "Controls: Password box — reuses `src/ui/PasswordField.tsx`\n"
    assert tracked_problem(kept, project) is None
    assert tracked_problem("no controls here\n", project) is None


def committed_plan(project: Path, visual_plan: str) -> None:
    (project / "PLAN.md").write_text(with_controls(visual_plan, NEW_PART))
    commit(project, "plan with a new part")


def plan_in_push_snapshot(project: Path) -> str:
    """The plan check as pre-push runs it: in a fresh worktree of the pushing checkout."""
    from ship_actions import snapshot, snapshot_environment

    with snapshot(project, "HEAD", snapshot_environment(project), False) as checkout:
        return validate_plan(checkout / "PLAN.md")


def test_a_look_record_of_the_pushing_checkout_counts_in_the_push_snapshot(
    project: Path, visual_plan: str
) -> None:
    committed_plan(project, visual_plan)
    record_look(project)
    assert plan_in_push_snapshot(project) == "Complete"


def test_a_mockup_nobody_looked_at_is_still_refused_in_the_push_snapshot(
    project: Path, visual_plan: str
) -> None:
    committed_plan(project, visual_plan)
    with pytest.raises(ValueError, match="no `look` record"):
        plan_in_push_snapshot(project)


def test_a_look_record_of_a_linked_worktree_counts_in_the_push_snapshot(
    project: Path, visual_plan: str
) -> None:
    committed_plan(project, visual_plan)
    linked = project.parent / "linked"
    git(project, "worktree", "add", "-q", "--detach", str(linked))
    folder = linked / git(linked, "rev-parse", "--git-path", "hard-eng/look").strip()
    folder.mkdir(parents=True)
    digest = hashlib.sha256(MOCKUP).hexdigest()
    (folder / "abc.json").write_text(
        json.dumps({"images": [{"sha256": digest, "read": True}]})
    )
    assert plan_in_push_snapshot(project) == "Complete"


def test_a_mockup_outside_the_repository_is_refused_even_with_a_look_record(
    project: Path, visual_plan: str
) -> None:
    outside = project.parent / "outside.png"
    outside.write_bytes(MOCKUP)
    record_look(project)
    line = f"Search box — new `src/ui/SearchField.tsx` — mockup ![M]({outside})"
    assert "a path from the repository root" in refusal(project, visual_plan, line)


def _setup_ignored_controls(project: Path) -> tuple[Path, Path]:
    (project / ".gitignore").write_text(
        "src/ui/Untracked.tsx\n"
        "src/ui/IgnoredTarget.tsx\n"
        "design/ignored.png\n"
        "design/latest.png\n"
        "design/cur_link\n"
        "design/renders/\n"
        "ignored-dir/\n"
        "design/forced.png\n"
    )
    (project / "design/ignored.png").write_bytes(MOCKUP)
    (project / "design/latest.png").symlink_to("search.png")
    (project / "design/tracked").mkdir()
    (project / "design/tracked/search.png").write_bytes(MOCKUP)
    (project / "design/cur_link").symlink_to("tracked")
    (project / "design/renders").mkdir()
    (project / "design/renders/search.png").write_bytes(MOCKUP)
    (project / "design/current").symlink_to("renders")
    (project / "ignored-dir").mkdir()
    (project / "ignored-dir/mock.png").write_bytes(MOCKUP)
    (project / "design/link.png").symlink_to("ignored.png")
    (project / "design/forced.png").write_bytes(MOCKUP)
    (project / "design/CaseMatch.png").write_bytes(MOCKUP)
    (project / "design/Cafe\u0301.png").write_bytes(MOCKUP)
    (project / "src/ui/IgnoredTarget.tsx").write_text("export {};\n")
    (project / "src/ui/TrackedIgnoredLink.tsx").symlink_to("IgnoredTarget.tsx")
    outside = project.parent / "External.tsx"
    outside.write_text("export {};\n")
    (project / "src/ui/External.tsx").symlink_to(outside)
    git(project, "add", "-f", "design/forced.png")
    commit(project, "ignore fixtures and force-track one")
    (project / "design/untracked.png").write_bytes(MOCKUP)
    record_look(project)
    alias = project.parent / "alias"
    alias.symlink_to(project)
    return project / "design/latest.png", alias / "design/cur_link/search.png"


@pytest.mark.parametrize("with_listing", [False, True], ids=["standalone", "listed"])
def test_local_plan_check_refuses_a_gitignored_controls_path(
    project: Path, visual_plan: str, with_listing: bool
) -> None:
    import generated_marks
    import plan_controls

    latest, aliased_dir_link = _setup_ignored_controls(project)
    if with_listing:
        generated_marks.listed_with_blobs(project)
    ignored_lines = [
        "Search box — new `src/ui/SearchField.tsx` — mockup ![M](design/ignored.png)",
        "Search box — new `src/ui/SearchField.tsx` — mockup ![M](ignored-dir/mock.png)",
        "Search box — new `src/ui/SearchField.tsx` — mockup ![M](design/link.png)",
        "Search box — new `src/ui/SearchField.tsx` — mockup ![M](design/current/search.png)",
        f"Search box — new `src/ui/SearchField.tsx` — mockup ![M]({latest})",
        f"Search box — new `src/ui/SearchField.tsx` — mockup ![M]({aliased_dir_link})",
        "Password box — reuses `src/ui/Untracked.tsx`",
        "Password box — reuses `src/ui/TrackedIgnoredLink.tsx`",
    ]
    for line in ignored_lines:
        assert "ignored by Git" in refusal(project, visual_plan, line), line
    accepted_lines = [
        "Search box — new `src/ui/SearchField.tsx` — mockup ![M](design/untracked.png)",
        "Search box — new `src/ui/SearchField.tsx` — mockup ![M](design/forced.png)",
        "Password box — reuses `src/ui/External.tsx`",
    ]
    if (project / "design/casematch.png").is_file():
        accepted_lines.append(
            "Search box — new `src/ui/SearchField.tsx` — mockup ![M](design/casematch.png)"
        )
    decomposed = unicodedata.normalize("NFD", "design/Café.png")
    if (project / decomposed).is_file():
        accepted_lines.append(
            f"Search box — new `src/ui/SearchField.tsx` — mockup ![M]({decomposed})"
        )
    for accepted in accepted_lines:
        plan = project / "PLAN.md"
        plan.write_text(with_controls(visual_plan, accepted))
        assert validate_plan(plan) == "Complete"
    if with_listing:
        held = generated_marks.held_listing(project)
        assert held is not None
        if (project / "design/casematch.png").is_file():
            assert not plan_controls.is_ignored("design/casematch.png", project, held)
        if (project / decomposed).is_file():
            assert not plan_controls.is_ignored(decomposed, project, held)
    if not with_listing:
        (project / "PLAN.md").write_text(with_controls(visual_plan, ignored_lines[0]))
        commit(project, "plan naming ignored mockup")
        with pytest.raises(ValueError, match="image file in the repository"):
            plan_in_push_snapshot(project)
        (project / "PLAN.md").write_text(
            with_controls(
                visual_plan,
                "Search box — new `src/ui/SearchField.tsx` — mockup ![M](design/forced.png)",
            )
        )
        commit(project, "plan naming force-tracked mockup")
        assert plan_in_push_snapshot(project) == "Complete"


def _check_ship_plan_target(
    project: Path,
    visual_plan: str,
    spy: Mock,
    held_spy: Mock,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import plan_controls
    import ship_scope

    plan = project / "PLAN.md"
    spy.reset_mock()
    held_spy.reset_mock()
    look_spy = Mock(wraps=plan_controls.looked_hashes)
    monkeypatch.setattr(plan_controls, "looked_hashes", look_spy)
    plan.write_text(
        with_controls(
            visual_plan,
            f"Password box — reuses `src/ui/PasswordField.tsx`; {NEW_PART}",
        )
        + "\nDelivery target: Merge\n"
    )
    assert ship_scope.plan_target(project, plan)[1] == "Merge"
    assert look_spy.call_count == 1
    assert held_spy.call_count == 1
    assert [
        call.args[0][-1]
        for call in spy.call_args_list
        if "check-ignore" in call.args[0]
    ] == ["design/search.png"]
    held_spy.reset_mock()
    spy.reset_mock()
    plan.write_text(
        with_controls(visual_plan, "Password box — reuses `src/ui/PasswordField.tsx`")
        + "\nDelivery target: Merge\n"
    )
    assert ship_scope.plan_target(project, plan)[1] == "Merge"
    assert held_spy.call_count == 0
    assert not [
        call.args[0] for call in spy.call_args_list if "check-ignore" in call.args[0]
    ]
    plan.write_text(
        with_controls(visual_plan, "Password box — reuses `src/ui/Untracked.tsx`")
        + "\nDelivery target: Merge\n"
    )
    with pytest.raises(ValueError, match="not a tracked file"):
        ship_scope.plan_target(project, plan)
    plan.write_text(
        with_controls(
            visual_plan, "Password box — reuses `src/ui/TrackedIgnoredLink.tsx`"
        )
        + "\nDelivery target: Merge\n"
    )
    with pytest.raises(ValueError, match="ignored by Git"):
        ship_scope.plan_target(project, plan)


def test_controls_ignore_check_uses_the_held_listing_without_running_git(
    project: Path, visual_plan: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    import subprocess

    import generated_marks
    import plan_controls

    (project / ".gitignore").write_text(
        "src/ui/Untracked.tsx\nsrc/ui/IgnoredTarget.tsx\n"
    )
    (project / "src/ui/IgnoredTarget.tsx").write_text("export {};\n")
    (project / "src/ui/TrackedIgnoredLink.tsx").symlink_to("IgnoredTarget.tsx")
    commit(project, "tracked reuse symlink to ignored target")
    (project / "design/untracked.png").write_bytes(MOCKUP)
    record_look(project)
    generated_marks.listed_with_blobs(project)
    spy = Mock(wraps=subprocess.run)
    monkeypatch.setattr(subprocess, "run", spy)
    monkeypatch.setattr(
        generated_marks,
        "listed_paths",
        Mock(side_effect=AssertionError("must not rebuild full listing set")),
    )
    path_walk_spy = Mock(wraps=plan_controls.relative_paths)
    monkeypatch.setattr(plan_controls, "relative_paths", path_walk_spy)
    plan = project / "PLAN.md"
    plan.write_text(
        with_controls(visual_plan, "Password box — reuses `src/ui/PasswordField.tsx`")
    )
    assert validate_plan(plan) == "Complete"
    assert spy.call_args_list == []
    for fast_mockup in (
        "./design/search.png",
        f"{project.resolve()}/design/search.png",
    ):
        plan.write_text(
            with_controls(
                visual_plan,
                f"Search box — new `src/ui/SearchField.tsx` — mockup ![M]({fast_mockup})",
            )
        )
        assert validate_plan(plan) == "Complete"
    assert path_walk_spy.call_args_list == []
    assert not [
        call.args[0] for call in spy.call_args_list if "check-ignore" in call.args[0]
    ]
    spy.reset_mock()
    assert "ignored by Git" in refusal(
        project, visual_plan, "Password box — reuses `src/ui/Untracked.tsx`"
    )
    assert spy.call_args_list == []
    for mockup in ("design/search.png", "design/untracked.png"):
        spy.reset_mock()
        plan.write_text(
            with_controls(
                visual_plan,
                f"Search box — new `src/ui/SearchField.tsx` — mockup ![M]({mockup})",
            )
        )
        assert validate_plan(plan) == "Complete"
        assert not [
            call.args[0]
            for call in spy.call_args_list
            if "check-ignore" in call.args[0]
        ]
    generated_marks.reset()
    held_spy = Mock(wraps=generated_marks.held_listing)
    monkeypatch.setattr(generated_marks, "held_listing", held_spy)
    plan.write_text(
        with_controls(
            visual_plan,
            f"Password box — reuses `src/ui/PasswordField.tsx`; {NEW_PART}",
        )
    )
    assert validate_plan(plan) == "Complete"
    assert held_spy.call_count == 1
    _check_ship_plan_target(project, visual_plan, spy, held_spy, monkeypatch)
    monkeypatch.setenv("HARD_ENG_ONE_COMMIT", str(project.resolve()))
    spy.reset_mock()
    plan.write_text(
        with_controls(
            visual_plan,
            f"Password box — reuses `src/ui/PasswordField.tsx`; {NEW_PART}",
        )
    )
    assert validate_plan(plan) == "Complete"
    assert not [
        call.args[0] for call in spy.call_args_list if "check-ignore" in call.args[0]
    ]
