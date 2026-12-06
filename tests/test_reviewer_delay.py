"""A reviewer that failed on quota, sign-in, connection or time goes later in the order of the next review, and is still tried when the others fail."""

import ast
import json
import stat
import sys
from pathlib import Path
from types import SimpleNamespace

import challenge
import pytest
from conftest import PASSED_AT, commit, fake_cli, git, init
from test_challenge import big, record_of, small
from test_look import (
    assert_fell_back,
    good_answer,
    install_agent,
    look_project,
    make_images,
    run_look,
)

project = pytest.fixture(look_project)


def scripted_cli(
    directory: Path, name: str, order: Path, *results: tuple[int, str, str]
) -> Path:
    """A reviewer program that logs each call to `order` and gives its next (exit code, stdout, stderr), then the last again."""
    directory.mkdir(exist_ok=True)
    script = directory / name
    script.write_text(
        f"#!{sys.executable}\n"
        "import os, sys\n"
        f"order, name, results = {str(order)!r}, {name!r}, {list(results)!r}\n"
        "calls = 0\n"
        "if os.path.exists(order):\n"
        "    calls = open(order).read().split().count(name)\n"
        "open(order, 'a').write(name + '\\n')\n"
        "code, out, err = results[min(calls, len(results) - 1)]\n"
        "sys.stdout.write(out)\n"
        "sys.stderr.write(err)\n"
        "sys.exit(code)\n"
    )
    script.chmod(script.stat().st_mode | stat.S_IEXEC)
    return script


CLEAN = (0, "VERDICT: clean\n", "")
QUOTA = (1, "", "usage limit reached")


def reviews_run(order: Path) -> list[str]:
    return order.read_text().split() if order.exists() else []


def later_reviews(order: Path) -> list[str]:
    return reviews_run(order)[2:]


def quota_round(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *others: tuple[int, str, str],
) -> Path:
    """The first review of a claude session: codex is out of quota and agy completes it; a new commit follows."""
    big(branch)
    order = tmp_path / "order.txt"
    scripted_cli(tmp_path / "bin", "codex", order, QUOTA, *others)
    scripted_cli(tmp_path / "bin", "agy", order, CLEAN)
    monkeypatch.setenv("CLAUDECODE", "1")
    assert challenge.challenge(branch, None, None) == 0
    assert reviews_run(order) == ["codex", "agy"]
    small(branch)
    return order


def delay_file(root: Path) -> Path:
    return challenge.store(root, "none").parent.parent / "reviewer-delays.json"


def test_a_quota_failure_moves_the_next_review_to_another_independent_reviewer_first(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    order = quota_round(branch, tmp_path, monkeypatch)
    assert json.loads(delay_file(branch).read_text())["codex"]["kind"] == "quota"
    assert challenge.challenge(branch, None, None) == 0
    assert later_reviews(order) == ["agy"]
    assert record_of(branch)["reviewer"] == "agy"


@pytest.mark.parametrize("change", ["expired", "program", "profile"])
def test_an_expired_or_changed_reviewer_record_restores_the_configured_order(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, change: str
) -> None:
    clock = SimpleNamespace(seconds=PASSED_AT)

    def read() -> float:
        return clock.seconds

    monkeypatch.setattr(challenge, "time", SimpleNamespace(time=read, monotonic=read))
    order = quota_round(branch, tmp_path, monkeypatch)
    if change == "expired":
        clock.seconds += 601
    if change == "program":
        scripted_cli(tmp_path / "bin", "codex", order, CLEAN, (0, "", "padding"))
    if change == "profile":
        overlay = tmp_path / "xdg/hard-eng/models.json"
        overlay.parent.mkdir(parents=True)
        overlay.write_text(
            json.dumps({"hosts": {"codex": {"reasoning": {"model": "gpt-other"}}}})
        )
    assert challenge.challenge(branch, None, None) == 0
    assert later_reviews(order)[0] == "codex"


def test_a_delayed_reviewer_is_still_tried_when_the_others_fail(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    order = quota_round(branch, tmp_path, monkeypatch, CLEAN)
    scripted_cli(tmp_path / "bin", "agy", order, QUOTA)
    scripted_cli(tmp_path / "bin", "claude", order, CLEAN)
    assert challenge.challenge(branch, None, None) == 0
    assert later_reviews(order) == ["agy", "codex"]
    assert record_of(branch)["reviewer"] == "codex"


def test_the_same_agent_session_stays_last_in_the_reviewer_order(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    order = quota_round(branch, tmp_path, monkeypatch)
    scripted_cli(tmp_path / "bin", "agy", order, (1, "", "agy failed"))
    scripted_cli(tmp_path / "bin", "claude", order, CLEAN)
    assert challenge.challenge(branch, None, None) == 0
    assert later_reviews(order) == ["agy", "codex", "claude"]
    assert record_of(branch)["reviewer"] == "claude"


def test_a_live_reviewer_record_adds_no_git_command_to_a_review(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_push_check import git_starts

    quota_round(branch, tmp_path, monkeypatch)
    seen: list[tuple[str, ...]] = []

    def ordered() -> int:
        seen.append(challenge.reviewers_for(None, branch))
        return 0

    held = git_starts(ordered)
    delay_file(branch).unlink()
    plain = git_starts(ordered)
    assert seen == [("agy", "codex"), ("codex", "agy")]
    assert plain == held


def test_a_first_review_starts_no_more_git_commands_than_before_the_reviewer_record(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_push_check import git_starts

    big(branch)
    fake_cli(tmp_path / "bin", "codex", "VERDICT: clean")
    monkeypatch.setenv("CLAUDECODE", "1")
    assert len(git_starts(lambda: challenge.challenge(branch, None, None))) <= 45


def test_a_missing_screen_reviewer_program_falls_back_to_the_next_reviewer(
    tmp_path: Path, project: Path
) -> None:
    images = make_images(project, 1)
    gone = tmp_path / "bin" / "codex"
    gone.write_text("#!/nonexistent/interpreter\n")
    gone.chmod(gone.stat().st_mode | stat.S_IEXEC)
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "claude", images)
    assert_fell_back(record, log, "not done: codex is not installed")


def test_a_folder_that_moves_to_another_repository_stores_its_records_there(
    tmp_path: Path,
) -> None:
    first, second, shared = tmp_path / "first", tmp_path / "second", tmp_path / "shared"
    for repository in (first, second):
        init(repository)
        (repository / "a.txt").write_text("a")
        commit(repository, "start")
    git(first, "worktree", "add", "-q", str(shared), "-b", "one")
    before = challenge.store(shared, "record")
    git(first, "worktree", "remove", "--force", str(shared))
    git(second, "worktree", "add", "-q", str(shared), "-b", "two")
    after = challenge.store(shared, "record")
    assert before.is_relative_to(first.resolve())
    assert after.is_relative_to(second.resolve())


def imported_modules(path: Path) -> set[str]:
    """Every module that a file imports, at the top or inside a function."""
    found: set[str] = set()
    for node in ast.walk(ast.parse(path.read_text())):
        if isinstance(node, ast.Import):
            found.update(alias.name for alias in node.names)
        elif isinstance(node, ast.ImportFrom) and node.module:
            found.add(node.module)
    return found


def import_graph(names: set[str]) -> tuple[dict[str, set[str]], list[str]]:
    """The imports among some hook modules, and each module that can reach itself through them."""
    hooks = Path(challenge.__file__).parent
    graph = {name: imported_modules(hooks / f"{name}.py") & names for name in names}

    def reaches(start: str, goal: str) -> bool:
        pending, seen = [start], set()
        while pending:
            module = pending.pop()
            if module == goal:
                return True
            if module not in seen:
                seen.add(module)
                pending.extend(graph[module])
        return False

    cycles = [name for name in graph for after in graph[name] if reaches(after, name)]
    return graph, cycles


def test_the_reviewer_order_and_failure_records_have_one_owner_that_imports_no_caller() -> (
    None
):
    graph, cycles = import_graph({"challenge", "look_reviewer", "push_text"})
    assert cycles == []
    assert not (Path(challenge.__file__).parent / "reviewer_delay.py").exists()
    assert "challenge" in graph["look_reviewer"]
    assert "look_reviewer" not in graph["challenge"]
    assert "push_text" not in graph["challenge"]
    assert "push_text" not in graph["look_reviewer"]
