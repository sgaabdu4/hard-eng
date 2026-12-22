"""Exercise review rounds and pre-push checks on refreshed and conflicted joins."""

import io
import json
import subprocess
import sys
from pathlib import Path
from unittest.mock import Mock

import challenge
import challenge_carry
import challenge_host
import forge
import push_text
import pytest
import ship_actions
from conftest import (
    SOURCE,
    commit,
    count_hook_calls,
    default_policy,
    fake_cli,
    git,
    load_module,
    record_challenge,
)
from test_challenge_closing_scope import save_checked_review
from test_challenge_host import CODEX, session
from test_gate_speed import counted_git, started
from test_push_check import project
from test_ship_routes import (
    prompt_from_join_review,
    refresh_edited_join,
    request_join_review,
    set_join_tips,
)


def test_loading_shipping_metadata_keeps_the_develop_call_budget() -> None:
    calls = count_hook_calls(
        lambda: load_module("counted_ship_record", SOURCE / ".hooks/ship_record.py")
    )
    assert calls <= 9, calls


def ordinary_push_branch(tmp_path: Path) -> tuple[Path, str]:
    root = project(tmp_path, base="develop")
    point = git(root, "rev-parse", "HEAD")
    git(root, "update-ref", "refs/remotes/origin/develop", point)
    git(root, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/develop")
    git(root, "switch", "-qc", "feature")
    return root, point


def test_pre_push_reuses_the_default_ref_when_the_history_shows_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, point = ordinary_push_branch(tmp_path)
    (root / "app.py").write_text("value = 2\n")
    head = commit(root, "small edit")
    git(root, "update-ref", "refs/remotes/origin/feature", head)
    record_challenge(root, head, point)

    def redundant_lookup(_root: Path) -> str:
        pytest.fail("the boundary already identified the remote default")

    monkeypatch.delenv("GITHUB_EVENT_PATH", raising=False)
    monkeypatch.delenv("CI_DEFAULT_BRANCH", raising=False)
    monkeypatch.setattr(forge, "release_branch", redundant_lookup)
    policy = default_policy()
    policy["base"] = "develop"

    def enforce() -> None:
        push_text.enforce_push_challenge(
            root, head, "refs/heads/feature", policy, point
        )

    before = count_hook_calls(enforce)
    base_tip = point
    tree = git(root, "rev-parse", f"{point}^{{tree}}")
    for _ in range(25):
        base_tip = git(root, "commit-tree", tree, "-p", base_tip, "-m", "base advances")
    git(root, "update-ref", "refs/remotes/origin/develop", base_tip)
    assert count_hook_calls(enforce) <= before + 5
    with counted_git() as starts:
        enforce()
    assert len(starts) == 1, starts


def test_a_first_ordinary_push_reads_merge_bases_without_detailed_history(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, point = ordinary_push_branch(tmp_path)
    (root / "app.py").write_text("value = 2\n")
    head = commit(root, "small edit")
    policy = default_policy()
    policy["base"] = "develop"
    monkeypatch.delenv("GITHUB_EVENT_PATH", raising=False)
    monkeypatch.delenv("CI_DEFAULT_BRANCH", raising=False)
    monkeypatch.setattr(ship_actions, "pushed_policy", Mock(return_value=policy))
    monkeypatch.setattr(ship_actions, "remote_base", Mock(return_value=point))
    monkeypatch.setattr(ship_actions, "spared", Mock(return_value=(True, False)))
    monkeypatch.setattr(
        ship_actions, "base_leaves_checks_to_ci", Mock(return_value=True)
    )
    ref = "refs/heads/feature"
    monkeypatch.setattr(sys, "stdin", io.StringIO(f"{ref} {head} {ref} {'0' * 40}\n"))
    with counted_git() as starts:
        assert ship_actions.check_pushes(root) == 0
    assert started(starts, "--left-right") == 0, starts
    assert started(starts, "merge-base") == 2, starts


def test_ordinary_push_stops_reading_plans_after_the_first_edited_complete_plan(
    tmp_path: Path, completed_plan: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, point = ordinary_push_branch(tmp_path)
    for name in ("first", "second"):
        plan = root / "features" / name / "PLAN.md"
        plan.parent.mkdir(parents=True)
        plan.write_text(completed_plan)
    head = commit(root, "complete two plans")
    run = Mock(wraps=subprocess.run)
    monkeypatch.setattr(subprocess, "run", run)
    policy = default_policy()
    policy["base"] = "develop"
    push_text.enforce_push_challenge(root, head, "refs/heads/feature", policy, point)
    read = [
        spec.partition(":")[2]
        for call in run.call_args_list
        if (command := call.args[0])[:2] == ["git", "cat-file"]
        for spec in call.kwargs.get("input", b"").decode().splitlines() or command[2:]
        if spec.endswith("/PLAN.md")
    ]
    assert read == ["features/first/PLAN.md"]


@pytest.mark.parametrize("incoming", ["develop", "older develop", "main"])
def test_a_refreshed_feature_accepts_its_cached_review_with_one_git_start(
    tmp_path: Path, completed_plan: str, incoming: str
) -> None:
    root = project(tmp_path, base="develop")
    fork = git(root, "rev-parse", "HEAD")
    git(root, "branch", "develop")
    (root / "hotfix.py").write_text("value = 1\n")
    main = commit(root, "work on main")
    git(root, "switch", "-qc", "feature", "develop")
    (root / "PLAN.md").write_text(completed_plan)
    commit(root, "feature plan")
    git(root, "switch", "-q", "develop")
    (root / "dev.py").write_text("value = 2\n")
    develop = commit(root, "advance develop")
    set_join_tips(root, develop, main)
    git(root, "switch", "-q", "feature")
    git(
        root,
        "merge",
        "-q",
        "--no-ff",
        "--no-edit",
        main if incoming == "main" else develop,
    )
    head = git(root, "rev-parse", "HEAD")
    point = fork if incoming == "main" else develop
    if incoming == "older develop":
        git(root, "switch", "-q", "develop")
        (root / "dev.py").write_text("value = 3\n")
        develop = commit(root, "develop moves again")
        git(root, "update-ref", "refs/remotes/origin/develop", develop)
        git(root, "switch", "-q", "feature")
    record_challenge(root, head, point)
    policy = default_policy()
    policy["base"] = "develop"
    with counted_git() as starts:
        push_text.enforce_push_challenge(
            root, head, "refs/heads/feature", policy, develop
        )
    assert len(starts) == 1, starts


def test_cached_feature_after_a_landed_hotfix_join_uses_one_git_start(
    tmp_path: Path, completed_plan: str
) -> None:
    root = project(tmp_path, base="develop")
    git(root, "switch", "-qc", "develop")
    (root / "dev.py").write_text("value = 1\n")
    point = commit(root, "advance develop before the feature")
    git(root, "switch", "-qc", "feature")
    (root / "PLAN.md").write_text(completed_plan)
    head = commit(root, "feature plan")
    record_challenge(root, head, point)
    git(root, "switch", "-q", "main")
    (root / "hotfix.py").write_text("value = 2\n")
    main = commit(root, "ship a hotfix")
    git(root, "switch", "-q", "develop")
    git(root, "merge", "-q", "--no-ff", "--no-edit", main)
    develop = git(root, "rev-parse", "HEAD")
    set_join_tips(root, develop, main)
    git(root, "switch", "-q", "feature")
    assert git(root, "merge-base", head, develop) == point
    policy = default_policy()
    policy["base"] = "develop"
    with counted_git() as starts:
        push_text.enforce_push_challenge(
            root, head, "refs/heads/feature", policy, develop
        )
    assert len(starts) == 1, starts


def conflict_join(
    tmp_path: Path, name: str, original: bytes, retained: bytes
) -> tuple[Path, str]:
    root = project(tmp_path, base="develop")
    path = root / name
    path.write_bytes(original)
    commit(root, "seed the file")
    git(root, "switch", "-qc", "develop")
    path.unlink()
    develop = commit(root, "delete the file on develop")
    git(root, "switch", "-q", "main")
    path.write_bytes(retained)
    main = commit(root, "edit the file on main")
    set_join_tips(root, develop, main)
    git(root, "switch", "-qc", "join/main", develop)
    expect_merge_conflict(root, main)
    return root, develop


def expect_merge_conflict(root: Path, tip: str) -> None:
    with pytest.raises(subprocess.CalledProcessError) as stopped:
        git(root, "merge", "--no-ff", "--no-edit", tip)
    assert stopped.value.returncode == 1


@pytest.mark.parametrize("expanded", [False, True])
def test_a_rename_after_a_join_keeps_review_for_its_disputed_edit(
    tmp_path: Path,
    expanded: bool,
) -> None:
    root = project(tmp_path, base="develop")
    app = root / "app.py"
    lines = [f"line_{n:04} = {n:04}\n" for n in range(220 if expanded else 30)]
    source = lines[:120]
    context = "".join(source)
    app.write_text("value = 1\n" + context)
    develop = commit(root, "seed app")
    git(root, "branch", "develop")
    app.write_text("value = 2\n" + context)
    main = commit(root, "change app on main")
    git(root, "switch", "-qc", "join/main", develop)
    git(root, "merge", "-q", "--no-ff", "--no-commit", main)
    join_lines = source[:30] + source[70:] if expanded else source
    app.write_text("value = 3\n" + "".join(join_lines))
    original = commit(root, "choose a third value in the join")
    git(root, "switch", "-q", "develop")
    git(root, "mv", "app.py", "service.py")
    (root / "service.py").write_text("value = 3\n" + "".join(lines))
    develop = commit(root, "rename the app and choose the same value")
    set_join_tips(root, develop, main)
    git(root, "switch", "-q", "join/main")
    git(root, "merge", "-q", "--no-ff", "--no-edit", develop)
    head = git(root, "rev-parse", "HEAD")
    incoming = git(root, "merge-base", original, develop)
    assert git(root, "diff", "-M", "--name-status", incoming, develop).startswith("R")
    collapsed = git(root, "diff", "-M", "--name-status", original, head)
    assert collapsed.startswith("R") is not expanded
    with pytest.raises(ValueError, match="has no independent review"):
        challenge.checked_review(root, head, point=develop)


@pytest.mark.parametrize("noprefix", [False, True])
def test_pre_push_reviews_a_join_that_keeps_a_conflicted_complete_plan(
    tmp_path: Path, completed_plan: str, noprefix: bool
) -> None:
    root, develop = conflict_join(
        tmp_path,
        "PLAN.md",
        completed_plan.encode(),
        (completed_plan + "\nNew evidence from main.\n").encode(),
    )
    if noprefix:
        git(root, "config", "diff.noprefix", "true")
    (root / "app.py").write_text("values = [\n" + "    2,\n" * 21 + "]\n")
    head = commit(root, "keep the plan and edit the integration")
    policy = default_policy()
    policy["base"] = "develop"
    with pytest.raises(ValueError, match="has no independent review"):
        push_text.enforce_push_challenge(
            root, head, "refs/heads/join/main", policy, develop
        )


@pytest.mark.parametrize("next_round", ["guidance", "carry", "same tree"])
def test_a_required_conflict_review_is_reusable(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], next_round: str
) -> None:
    root, develop = conflict_join(tmp_path, "app.py", b"value = 1\n", b"value = 2\n")
    if next_round != "same tree":
        (root / "extra.py").write_text("extra = 1\n")
    old = commit(root, "resolve the conflict")
    _, cover = challenge.covered_point(root, None, old)
    first = (
        ("findings", "app.py:1 check the value\nVERDICT: findings")
        if next_round == "guidance"
        else ("clean", "VERDICT: clean")
    )
    challenge.save(
        root, (old, cover), "codex", first, "other reviewer unavailable", closing=[]
    )
    if next_round == "guidance":
        (root / "extra.py").write_text("extra = 2\n")
        git(root, "commit", "-qa", "--amend", "--no-edit")
        head = git(root, "rev-parse", "HEAD")
        _, cover = challenge.covered_point(root, None, head)
        challenge.save(
            root,
            (head, cover),
            "codex",
            first,
            "other reviewer unavailable",
            closing=[],
        )
        assert (
            "This change has had 2 review rounds with findings."
            in capsys.readouterr().out
        )
    else:
        git(root, "commit", "-q", "--amend", "--no-edit", "--date=2001-01-01T00:00:00Z")
        head = git(root, "rev-parse", "HEAD")
        record = challenge.checked_review(root, head, point=develop)
        assert isinstance(record, dict) and record.get("carried_from") == old
        assert record.get("once") == "yes"


def test_a_same_model_join_review_does_not_say_that_it_carries(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root, _ = conflict_join(tmp_path, "app.py", b"value = 1\n", b"value = 2\n")
    (root / "extra.py").write_text("extra = 1\n")
    old = commit(root, "resolve the conflict")
    _, cover = challenge.covered_point(root, None, old)
    clean = ("clean", "VERDICT: clean")
    challenge.save(root, (old, cover), "claude", clean, "usage limit", closing=[])
    printed = capsys.readouterr().out
    assert "Result label: same model" in printed
    assert "counts for this commit" not in printed
    (root / "PLAN.md").write_text("# Plan\n")
    assert challenge_carry.carried(root, commit(root, "Plan: evidence")) == {}


def test_explicit_base_follows_a_refreshed_join(
    closing_join: tuple[Path, Path],
) -> None:
    root, _ = closing_join
    old = git(root, "rev-parse", "HEAD")
    _, scope = challenge.covered_point(root, None, old)
    record_challenge(root, old, scope)
    head = refresh_edited_join(root)
    _, current = challenge.covered_point(root, None, head)
    assert current != scope
    start, covers = challenge.covered_point(root, old, head)
    assert (start, covers) == (old, current)
    prompt = challenge.prompt_for(root, old, head, branch=covers)
    assert "diff --git a/extra.py b/extra.py" in prompt
    assert "diff --git a/app.py b/app.py" not in prompt
    assert "newly carried develop work" not in prompt
    record_challenge(root, head, scope)
    with pytest.raises(ValueError, match="does not cover the join's edits"):
        challenge.checked_review(root, head)


@pytest.mark.parametrize("setup", ["plain", "signed", "textconv", "nul"])
def test_explicit_base_focuses_a_new_hunk_in_a_reviewed_join_file(
    closing_join: tuple[Path, Path], tmp_path: Path, setup: str
) -> None:
    root, app = closing_join
    if setup == "textconv":
        (root / ".git/info/attributes").write_text("app.py diff=preview\n")
        git(root, "config", "diff.preview.textconv", "true")
    if setup == "nul":
        (root / ".git/info/attributes").write_text("app.py diff\n")
    if setup == "signed":
        key = tmp_path / "review-signing-key"
        subprocess.run(
            ["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", str(key)], check=True
        )
        allowed = tmp_path / "allowed-signers"
        allowed.write_text(f"* {key.with_suffix('.pub').read_text()}")
        git(root, "config", "gpg.format", "ssh")
        git(root, "config", "gpg.ssh.allowedSignersFile", str(allowed))
        git(root, "config", "user.signingkey", str(key))
        git(root, "config", "commit.gpgsign", "true")
        git(root, "config", "log.showSignature", "true")
        git(root, "commit", "-q", "--amend", "--no-edit")
        assert 'Good "git" signature' in git(root, "show", "--no-patch", "--format=%P")
    old = git(root, "rev-parse", "HEAD")
    _, scope = challenge.covered_point(root, None, old)
    record_challenge(root, old, scope)
    amendment = "new_edit = True" + ("\0" if setup == "nul" else "")
    app.write_text(app.read_text().replace("value_30 = 30", amendment))
    git(root, "commit", "-qa", "--amend", "--no-edit")
    prompt = prompt_from_join_review(root, old, scope)
    assert "+new_edit = True" in prompt
    assert "needs_fix = True" not in prompt
    assert "\0" not in prompt
    if setup == "nul":
        assert "+new_edit = True\\0" in prompt


def test_cut_join_amendment_identifies_the_reviewed_range(
    closing_join: tuple[Path, Path],
) -> None:
    root, app = closing_join
    original = app.read_text()
    app.write_text(original + "earlier_edit = True\n" * 2400)
    git(root, "commit", "-qa", "--amend", "--no-edit")
    reviewed = git(root, "rev-parse", "HEAD")
    _, scope = challenge.covered_point(root, None, reviewed)
    record_challenge(root, reviewed, scope)
    app.write_text(original + "current_edit = True\n")
    git(root, "commit", "-qa", "--amend", "--no-edit")
    head = git(root, "rev-parse", "HEAD")
    prompt = prompt_from_join_review(root, reviewed, scope)
    cut = next(line for line in prompt.splitlines() if line.startswith("[diff cut at "))
    command = "git diff --no-ext-diff --no-renames --diff-algorithm=myers"
    assert f"`{command} {reviewed[:12]} {head[:12]}`: app.py" in cut


@pytest.fixture
def closing_join(tmp_path: Path) -> tuple[Path, Path]:
    return find_join_error(tmp_path)


def find_join_error(
    tmp_path: Path, *, carried_deletion: bool = False
) -> tuple[Path, Path]:
    root = project(tmp_path, base="develop")
    app = root / "app.py"
    app.write_text("".join(f"value_{n} = {n}\n" for n in range(40)))
    future = root / "future.py"
    if carried_deletion:
        future.write_text("future = 1\n")
    develop = commit(root, "seed source on develop")
    git(root, "branch", "develop")
    (root / "hotfix.py").write_text("carried = 1\n")
    if carried_deletion:
        future.unlink()
    main = commit(root, "ship a hotfix")
    set_join_tips(root, develop, main)
    git(root, "switch", "-qc", "join/main", develop)
    git(root, "merge", "-q", "--no-ff", "--no-commit", main)
    app.write_text(app.read_text().replace("value_0 = 0", "needs_fix = True"))
    old = commit(root, "join with an error")
    _, scope = challenge.covered_point(root, None, old)
    record_challenge(
        root, old, scope, "findings", "app.py:1 needs a fix\nVERDICT: findings"
    )
    return root, app


def test_a_new_conflict_opens_a_refreshed_join_review(tmp_path: Path) -> None:
    root, app = find_join_error(tmp_path, carried_deletion=True)
    git(root, "switch", "-q", "develop")
    (root / "future.py").write_text("future = 2\n")
    develop = commit(root, "edit the file main deleted")
    git(root, "update-ref", "refs/remotes/origin/develop", develop)
    git(root, "switch", "-q", "join/main")
    expect_merge_conflict(root, develop)
    app.write_text(app.read_text().replace("needs_fix = True", "fixed = True"))
    head = commit(root, "keep develop's edit and fix the old finding")
    prompt = challenge.prompt_for(root, develop, head)
    assert "This is a closing round" not in prompt
    assert "future.py" in prompt and "future = 2" in prompt
    assert "Focus on the join edits and resolved paths in the prepared bundle" in prompt
    assert "git diff --name-only" not in prompt


@pytest.mark.parametrize("plan_lines", [0, 300, 2400])
def test_open_join_bundle_uses_summaries_for_changed_plans(
    closing_join: tuple[Path, Path], completed_plan: str, plan_lines: int
) -> None:
    root, _ = closing_join
    (root / "extra.py").write_text("extra = 1\n")
    (root / "PLAN.md").write_text(
        completed_plan.replace(
            "## Outcome + scope\n",
            "## Outcome + scope\n"
            + "A condition the reviewer needs to see.\n" * plan_lines,
        )
    )
    git(root, "add", "extra.py", "PLAN.md")
    git(root, "commit", "-q", "--amend", "--no-edit")
    head = git(root, "rev-parse", "HEAD")
    develop = git(root, "rev-parse", "origin/develop")
    prompt = challenge.prompt_for(root, develop, head)
    assert "This is a closing round" not in prompt
    summary = "Changed plans (Outcome + Acceptance):\n### PLAN.md" in prompt
    plan_patch = "diff --git a/PLAN.md b/PLAN.md" in prompt
    assert summary
    assert plan_patch is (plan_lines > 0)
    if plan_lines:
        assert "## Outcome + scope" in prompt
        assert "A condition the reviewer needs to see." in prompt
        assert any(
            line.startswith("[diff cut at ") and "requirements in PLAN.md" in line
            for line in prompt.splitlines()
        )
    if plan_lines < 2400:
        assert "diff --git a/extra.py b/extra.py" in prompt


def refreshed_join(root: Path, app: Path, target: Path | None) -> tuple[str, str]:
    """Advance develop by one line in `target` (default: a new file), join it again and fix the finding; the new develop and head."""
    git(root, "switch", "-q", "develop")
    with (target or root / "new_develop.py").open("a") as stream:
        stream.write("newly_carried = True\n")
    develop = commit(root, "advance develop")
    git(root, "update-ref", "refs/remotes/origin/develop", develop)
    git(root, "switch", "-q", "join/main")
    git(root, "merge", "-q", "--no-ff", "--no-commit", develop)
    app.write_text(app.read_text().replace("needs_fix = True", "fixed = True"))
    return develop, commit(root, "refresh the join and fix the finding")


@pytest.mark.parametrize("same_file", [False, True])
def test_a_closing_join_round_omits_carried_changes(
    closing_join: tuple[Path, Path], same_file: bool
) -> None:
    root, app = closing_join
    develop, head = refreshed_join(root, app, app if same_file else None)
    prompt = challenge.prompt_for(root, develop, head)
    assert "This is a closing round" in prompt
    assert "+fixed = True" in prompt
    assert "newly_carried" not in prompt
    _, scope = challenge.covered_point(root, None, head)
    save_checked_review(root, (head, scope), "VERDICT: clean")
    assert (
        '"closing": "yes"'
        in challenge.store(root, head).with_suffix(".json").read_text()
    )


def test_a_closing_join_round_includes_the_revised_merge_message(
    closing_join: tuple[Path, Path],
) -> None:
    root, app = closing_join
    old = git(root, "rev-parse", "HEAD")
    app.write_text(app.read_text().replace("needs_fix = True", "fixed = True"))
    git(root, "commit", "-qa", "--amend", "-m", "join with a corrected integration")
    head = git(root, "rev-parse", "HEAD")
    develop = git(root, "rev-parse", "origin/develop")
    with counted_git() as starts:
        prompt = challenge.prompt_for(root, develop, head)
    assert "This is a closing round" in prompt
    assert "join with a corrected integration" in prompt
    assert "join with an error" not in prompt
    assert "ship a hotfix" not in prompt
    assert started(starts, "--name-only", old, head) == 1, starts


@pytest.mark.parametrize("closing", [False, True])
def test_a_local_review_can_read_a_binary_conflict(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, closing: bool
) -> None:
    png_header = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"
    root, _ = conflict_join(tmp_path, "image.png", png_header + b"a", png_header + b"b")
    old = commit(root, "keep the image")
    if closing:
        _, scope = challenge.covered_point(root, None, old)
        record_challenge(
            root, old, scope, "findings", "image.png:1 wrong image\nVERDICT: findings"
        )
        (root / "image.png").write_bytes(png_header + b"c")
        git(root, "commit", "-qa", "--amend", "--no-edit")
    log = fake_cli(tmp_path / "bin", "codex", "VERDICT: clean")
    monkeypatch.setenv("PATH", str(log.parent), prepend=":")
    assert challenge_host.host_review(root, None, "claude", (True, "", "")) == 0
    prompt = "\n".join(json.loads(log.read_text())["argv"])
    assert "Conflict resolutions for image.png" in prompt
    assert (
        "Binary files a/image.png and b/image.png differ"
        if closing
        else "Binary files /dev/null and b/image.png differ"
    ) in prompt
    assert "\0" not in prompt


def test_a_conflict_bundle_omits_a_carried_hunk_in_the_same_file(
    tmp_path: Path,
) -> None:
    root = project(tmp_path, base="develop")
    app = root / "app.py"
    original = "value = 1\n" + "".join(f"line_{n} = {n}\n" for n in range(30))
    app.write_text(original)
    commit(root, "seed the source file")
    git(root, "switch", "-qc", "develop")
    app.write_text(original.replace("value = 1", "value = 2"))
    develop = commit(root, "change the value on develop")
    git(root, "switch", "-q", "main")
    app.write_text(original.replace("value = 1", "value = 3") + "carried_hunk = True\n")
    main = commit(root, "change the value and append unrelated work")
    set_join_tips(root, develop, main)
    git(root, "switch", "-qc", "join/main", develop)
    expect_merge_conflict(root, main)
    app.write_text(original.replace("value = 1", "value = 2") + "carried_hunk = True\n")
    head = commit(root, "keep develop's choice of value")
    prompt = challenge.prompt_for(root, develop, head)
    assert "value = 2" in prompt
    assert "carried_hunk" not in prompt


@pytest.mark.parametrize("lines", [1400, 4000])
def test_a_cut_conflict_resolution_requires_acknowledgment(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    lines: int,
) -> None:
    root, _ = conflict_join(tmp_path, "app.py", b"value = 1\n", b"value = 2\n" * lines)
    commit(root, "keep the large conflict file")
    token = request_join_review(root, monkeypatch, capsys)
    session(monkeypatch, CODEX)
    assert challenge_host.task(root, token) == 0
    prompt = capsys.readouterr().out
    assert "Conflict resolutions for app.py" in prompt
    if lines == 4000:
        with pytest.raises(ValueError, match="the diff was cut"):
            challenge_host.answer(root, token, "VERDICT: clean")
        assert (
            challenge_host.answer(root, token, f"{challenge.CUT_READ}\nVERDICT: clean")
            == 0
        )
    else:
        assert challenge_host.answer(root, token, "VERDICT: clean") == 0


def test_cut_conflict_findings_cannot_become_clean_without_acknowledgment(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root, _ = conflict_join(tmp_path, "app.py", b"value = 1\n", b"value = 2\n" * 2000)
    old = commit(root, "resolve the large conflict")
    _, scope = challenge.covered_point(root, None, old)
    record_challenge(
        root, old, scope, "findings", "app.py:1 fix the value\nVERDICT: findings"
    )
    app = root / "app.py"
    app.write_text("marker = 1\n" + "value = 3\n" * 2000)
    git(root, "commit", "-qa", "--amend", "--no-edit")
    token = request_join_review(root, monkeypatch, capsys)
    session(monkeypatch, CODEX)
    assert challenge_host.task(root, token) == 0
    assert "This is a closing round" in capsys.readouterr().out
    with pytest.raises(ValueError, match="the diff was cut"):
        challenge_host.answer(root, token, "app.py:2 fix the value\nVERDICT: findings")
    with counted_git() as starts:
        assert (
            challenge_host.answer(
                root,
                token,
                f"app.py:2 fix the value\n{challenge.CUT_READ}\nVERDICT: findings",
            )
            == 0
        )
    assert started(starts, "--remerge-diff") == 1, starts
    head = git(root, "rev-parse", "HEAD")
    stored = challenge.store(root, head).with_suffix(".json")
    assert json.loads(stored.read_text())["outcome"] == "clean"
