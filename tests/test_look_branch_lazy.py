"""A look run whose records all belong to the head asks git nothing about its branch and does not load the module that asks."""

import collections
import json
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

import pytest
from conftest import commit, git
from test_look_branch_reads import project_with_records

RECORD_FOLDER = "git rev-parse --path-format=absolute --git-common-dir"


def project_with_head_record(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, str, str]:
    """A feature branch with one clean look record of its head, and the head and the commit before it."""
    import look

    project, images = project_with_records(tmp_path / "p", monkeypatch, 0)
    assert look.look_command(project, ["--host", "claude", *map(str, images)]) == 0
    head = git(project, "rev-parse", "HEAD").strip()
    return project, head, git(project, "rev-parse", "HEAD~1").strip()


def without_branch_module(
    monkeypatch: pytest.MonkeyPatch, work: Callable[[], object]
) -> tuple[object, collections.Counter[str], bool]:
    """The result of `work`, the git starts it made, and whether it loaded `look_branch`."""
    monkeypatch.delitem(sys.modules, "look_branch", raising=False)
    starts: collections.Counter[str] = collections.Counter()
    real: Callable[..., object] = subprocess.Popen

    def counting(args: object, *rest: object, **keywords: object) -> object:
        starts[" ".join(map(str, args)) if isinstance(args, list) else ""] += 1
        return real(args, *rest, **keywords)

    monkeypatch.setattr(subprocess, "Popen", counting)
    result = work()
    monkeypatch.setattr(subprocess, "Popen", real)
    return result, starts, "look_branch" in sys.modules


def test_the_passes_of_the_head_are_counted_without_asking_git(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_passes

    project, head, point = project_with_head_record(tmp_path, monkeypatch)
    result, starts, loaded = without_branch_module(
        monkeypatch, lambda: look_passes.counted(project, head, point, [head, head])
    )
    assert result == 2
    assert set(starts) <= {RECORD_FOLDER}
    assert not loaded


def test_the_records_of_the_head_are_listed_without_asking_git(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_records

    project, head, _ = project_with_head_record(tmp_path, monkeypatch)
    result, starts, loaded = without_branch_module(
        monkeypatch, lambda: list(look_records.branch_records(project, head))
    )
    assert isinstance(result, list)
    assert len(result) == 1
    assert set(starts) <= {RECORD_FOLDER}
    assert not loaded


def test_the_pictures_read_by_the_head_are_listed_without_asking_git(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_ends
    import look_records

    project, head, point = project_with_head_record(tmp_path, monkeypatch)

    def read() -> list[list[dict[str, object]]]:
        records = [record for _, record in look_records.branch_records(project, head)]
        entries, _ = look_ends.read_entries(project, head, point, records)
        return entries

    _, starts, loaded = without_branch_module(monkeypatch, read)
    assert set(starts) <= {RECORD_FOLDER}
    assert not loaded


def test_no_capture_commits_are_judged_without_asking_git(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ship_evidence

    project, head, _ = project_with_head_record(tmp_path, monkeypatch)
    result, starts, loaded = without_branch_module(
        monkeypatch,
        lambda: ship_evidence.later_base_commits(project, head, "main", head, set()),
    )
    assert result == ([], [])
    assert set(starts) <= {RECORD_FOLDER}
    assert not loaded


def test_no_clean_capture_is_asked_about_without_asking_git(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_ends

    project, _, point = project_with_head_record(tmp_path, monkeypatch)
    result, starts, loaded = without_branch_module(
        monkeypatch, lambda: look_ends.clean_captures(project, point, [], point)
    )
    assert result == []
    assert not starts
    assert not loaded


def test_look_branch_loads_challenge_tree_only_when_equal_tree_asks_git(
    branch: Path,
) -> None:
    older = git(branch, "rev-parse", "HEAD")
    (branch / "extra.py").write_text("value = 2\n")
    head = commit(branch, "next")
    script = (
        "import json, sys\n"
        "from pathlib import Path\n"
        "sys.path.insert(0, sys.argv[1])\n"
        "import look_branch\n"
        "held = look_branch.branch_commits(Path(sys.argv[2]), [sys.argv[3]], sys.argv[4])\n"
        "print(json.dumps([sorted(held), 'challenge_tree' in sys.modules]))\n"
    )
    hooks = Path(__file__).resolve().parent.parent / ".hooks"
    done = subprocess.run(
        [sys.executable, "-I", "-c", script, str(hooks), str(branch), older, head],
        capture_output=True,
        text=True,
        check=True,
    )
    assert json.loads(done.stdout) == [[older], False]


def test_look_ends_does_not_load_look_on_import() -> None:
    script = (
        "import sys\n"
        "sys.path.insert(0, sys.argv[1])\n"
        "import look_ends\n"
        "print('look' in sys.modules)\n"
    )
    hooks = Path(__file__).resolve().parent.parent / ".hooks"
    done = subprocess.run(
        [sys.executable, "-I", "-c", script, str(hooks)],
        capture_output=True,
        text=True,
        check=True,
    )
    assert done.stdout.strip() == "False"


def measured(work: Callable[[], object], monkeypatch: pytest.MonkeyPatch) -> int:
    from unittest.mock import Mock

    starts = Mock(wraps=subprocess.Popen)
    with monkeypatch.context() as patch:
        patch.setattr(subprocess, "Popen", starts)
        work()
    return starts.call_count


def base_capture_work(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, cached: bool = False
) -> int:
    """The cost of judging the head's findings against a base capture taken at the base commit."""
    from project_files import keeping
    from test_base_capture_counts import at, take, update_branch
    from test_ui_regress_app_commit import OLD, old_finder_of

    tmp_path.mkdir(parents=True)
    root, base, _, head = update_branch(tmp_path)
    at(root, base)
    take(root, "after-base", OLD)
    at(root, head)
    take(root, "after", OLD)

    def judge() -> None:
        assert old_finder_of(root, base, head) == [None, None, None]

    with keeping(*(["records"] if cached else [])):
        return measured(judge, monkeypatch)


@pytest.mark.parametrize("cached", [False, True])
def test_a_pull_request_whose_base_captures_pass_makes_no_new_git_call(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, cached: bool
) -> None:
    base_capture_work(tmp_path / "warm", monkeypatch)
    starts = base_capture_work(tmp_path / "measured", monkeypatch, cached)
    assert starts == 0


@pytest.mark.parametrize("before_plan", [False, True])
def test_three_widths_share_the_ancestry_check(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, before_plan: bool
) -> None:
    from project_files import keeping
    from test_base_capture_counts import SCREEN, head_of, save, take, ui_repo
    from test_ui_regress import WHOLE
    from test_ui_regress_app_commit import OLD, every, old_finder_of

    root = ui_repo(tmp_path)
    base = head_of(root)
    if before_plan:
        take(root, "after-base", OLD, every(WHOLE))
    plan = save(root, {"features/x/PLAN.md": "# Plan\n"})
    if before_plan:
        base = plan
    else:
        take(root, "after-base", OLD, every(WHOLE))
    head = save(root, SCREEN)
    take(root, "after", OLD, every(WHOLE))

    def judge() -> None:
        lines = old_finder_of(root, base, head)
        if before_plan:
            assert lines == [None, None, None]
        else:
            assert all("check out the base" in (line or "") for line in lines)

    with keeping("records", "run", "references"):
        starts = measured(judge, monkeypatch)
    assert starts <= (3 if before_plan else 1)


def test_an_app_capture_without_an_update_uses_only_the_batch_diff(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from project_files import keeping
    from test_base_capture_counts import SCREEN, head_of, save, take, ui_repo
    from test_ui_regress import WHOLE
    from test_ui_regress_app_commit import every
    from ui_regress import regress_problem

    root = ui_repo(tmp_path)
    base = head_of(root)
    take(root, "after-base", {}, every(WHOLE))
    save(root, {"src/App.tsx": "export const App = () => <p>Draft</p>\n"})
    take(root, "draft", {}, every(WHOLE))
    head = save(root, SCREEN)
    take(root, "after", {}, every(WHOLE))

    def judge() -> None:
        assert (
            regress_problem(root, root, [(["after"], [])], {}, lambda: base, head)
            is None
        )

    with keeping("records", "run", "references"):
        assert measured(judge, monkeypatch) == 1


@pytest.mark.parametrize("dirty", [True, None])
def test_an_ineligible_head_record_needs_no_distance_check(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, dirty: bool | None
) -> None:
    from test_base_capture_counts import SCREEN, head_of, save, take, ui_repo
    from test_ui_regress import WHOLE
    from test_ui_regress_app_commit import every
    from ui_regress import regress_problem

    root = ui_repo(tmp_path)
    base = head_of(root)
    take(root, "after-base", {}, every(WHOLE))
    head = save(root, SCREEN)
    take(root, "draft", {}, every(WHOLE))
    for path in (root / ".hard-eng/browser").glob("draft-*.json"):
        data = json.loads(path.read_text())
        if dirty is None:
            del data["dirty"]
        else:
            data["dirty"] = dirty
        path.write_text(json.dumps(data))
    take(root, "after", {}, every(WHOLE))

    def judge() -> None:
        assert (
            regress_problem(root, root, [(["after"], [])], {}, lambda: base, head)
            is None
        )

    assert measured(judge, monkeypatch) == int(dirty is None)


@pytest.mark.parametrize("where", ["base", "head", "between"])
def test_before_recovery_reuses_the_branch_diff(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, where: str
) -> None:
    from test_base_capture_counts import SCREEN, head_of, save, take, ui_repo
    from test_ui_quality import UNCHANGED_UX
    from test_ui_regress_app_commit import OLD
    from ui_unchanged import unchanged_problem

    root = ui_repo(tmp_path)
    base = head_of(root)
    if where != "base":
        save(root, SCREEN)
    take(root, "before", shared="same")
    if where == "between":
        save(root, {"features/a/PLAN.md": "# New plan\n"})
    head = head_of(root)
    take(root, "after", OLD, shared="same")

    def judge() -> None:
        why = unchanged_problem(root, UNCHANGED_UX, head, base)
        assert (
            why and ("has findings" if where == "base" else "must be a Before") in why
        )

    assert measured(judge, monkeypatch) == int(where != "base")


def test_other_routes_share_the_branch_history(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from look_ends import untouched
    from project_files import keeping
    from test_base_capture_counts import head_of, read, save, take, ui_repo

    root = ui_repo(tmp_path)
    base = head_of(root)
    save(root, {"scripts/local-stack.sh": "echo 1\n"})
    take(root, "one", route="/other", shared="same")
    head = save(root, {"content/terms.md": "Terms\n"})
    take(root, "two", route="/other", shared="same")
    take(root, "after", shared="same")
    pictures = [read(root, name) for name in ("one", "two")]
    after = read(root, "after")

    def judge() -> None:
        assert not untouched(str(after["sha256"]), pictures, after, (root, base, head))

    with keeping("records", "run", "references"):
        assert measured(judge, monkeypatch) == 1
