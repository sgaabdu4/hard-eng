"""A look run asks git a fixed number of questions about its branch, however many look records the project holds."""

import collections
import hashlib
import json
import subprocess
from collections.abc import Callable
from pathlib import Path

import pytest
from conftest import commit, git
from test_look import (
    good_answer,
    install_agent,
    judged_rule_names,
    look_project,
    make_images,
)
from test_look_carry import findings_answer
from test_look_full_read import branch_with_policy, retake, write_policy


def project_with_records(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    records: int,
    decisions: tuple[str, ...] = (),
) -> tuple[Path, list[Path]]:
    """A feature branch with one clean look record, then `records` copies of it, one for each earlier commit of the base branch, each holding these Decision entries."""
    import look

    tmp_path.mkdir()
    project = look_project(tmp_path, monkeypatch)
    git(project, "branch", "-M", "main")
    for number in range(records):
        git(project, "commit", "-q", "--allow-empty", "-m", f"base {number}")
    git(project, "update-ref", "refs/remotes/origin/main", "main")
    (project / ".gitignore").write_text(".hard-eng/\n")
    write_policy(project)
    git(project, "switch", "-qc", "feature")
    commit(project, "inputs")
    images = make_images(project, 3)
    install_agent(tmp_path, "claude", 3, good_answer(3))
    assert look.look_command(project, ["--host", "claude", *map(str, images)]) == 0
    head = git(project, "rev-parse", "HEAD").strip()
    hashes = [hashlib.sha256(image.read_bytes()).hexdigest() for image in images]
    source = look.record_path(project, head, hashes)
    template = json.loads(source.read_text())
    owners = git(project, "rev-list", f"--max-count={records}", "main").split()
    for owner in owners:
        copy = {**template, "head": owner, "decisions": list(decisions)}
        copy["images"] = [{**item, "passes": [owner]} for item in template["images"]]
        look.record_path(project, owner, hashes).write_text(json.dumps(copy))
    source.unlink()
    return project, images


def git_starts(
    project: Path, images: list[Path], monkeypatch: pytest.MonkeyPatch
) -> collections.Counter[str]:
    import look

    starts: collections.Counter[str] = collections.Counter()
    real: Callable[..., object] = subprocess.Popen

    def counting(args: object, *rest: object, **keywords: object) -> object:
        words = [str(word) for word in args] if isinstance(args, list) else []
        if words[:1] == ["git"]:
            starts[" ".join(words[1:3])] += 1
        return real(args, *rest, **keywords)

    monkeypatch.setattr(subprocess, "Popen", counting)
    look.look_command(project, ["--host", "claude", "--all", *map(str, images)])
    monkeypatch.setattr(subprocess, "Popen", real)
    return starts


def test_a_look_run_starts_git_a_fixed_number_of_times_however_many_records_there_are(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    few = git_starts(
        *project_with_records(tmp_path / "few", monkeypatch, 6), monkeypatch
    )
    many = git_starts(
        *project_with_records(tmp_path / "many", monkeypatch, 40), monkeypatch
    )
    assert many["merge-base --is-ancestor"] == few["merge-base --is-ancestor"]
    assert sum(many.values()) == sum(few.values())


DECIDED = (
    'features/leads/PLAN.md:12 Decision: `the card` stays — the owner said "keep the card" 2026-12-01',
)


def test_records_of_the_base_that_hold_decision_lines_start_git_no_more_often(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    few = git_starts(
        *project_with_records(tmp_path / "few", monkeypatch, 6, DECIDED), monkeypatch
    )
    many = git_starts(
        *project_with_records(tmp_path / "many", monkeypatch, 40, DECIDED),
        monkeypatch,
    )
    assert sum(many.values()) == sum(few.values())


DETACHED = (
    "look: HEAD is detached, so an earlier read counts only through a commit that HEAD holds "
    "or a commit with the same tree; check out the branch before you rewrite its history, "
    "or the rewrite drops those reads."
)


@pytest.mark.parametrize("detached", [False, True], ids=["branch", "detached"])
def test_a_look_on_a_detached_head_warns_once_that_a_rewrite_drops_earlier_reads(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    detached: bool,
) -> None:
    import look
    import look_branch

    project = look_project(tmp_path, monkeypatch)
    base = branch_with_policy(project)
    if detached:
        git(project, "checkout", "-q", "--detach")
    images = make_images(project, 1)
    answer = findings_answer(1, judged_rule_names()[0], "The title is cut.")
    outputs: list[int] = []
    reused = read_at = ""
    for step in ("look", "fold", "again"):
        if step == "fold":
            (project / "notes.txt").write_text("a fix\n")
            commit(project, "a fix")
            git(project, "reset", "-q", "--soft", base)
            git(project, "commit", "-q", "-m", "one folded commit")
        if step != "again":
            retake(project, images)
            install_agent(tmp_path, "claude", 1, answer)
        assert look.look_command(project, ["--host", "claude", str(images[0])]) == 1
        reused = capsys.readouterr().out
        outputs.append(reused.count(DETACHED))
        if step == "look":
            read_at = git(project, "rev-parse", "HEAD").strip()
    head = git(project, "rev-parse", "HEAD").strip()
    assert ("already has a findings verdict" in reused) is detached
    assert outputs == ([1, 1, 1] if detached else [0, 0, 0])
    kept = look_branch.branch_commits(project, [read_at], head, base)
    assert kept == (set() if detached else {read_at})
