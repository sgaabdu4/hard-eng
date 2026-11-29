"""Tests for GitLab PreToolUse merge guard and real `glab` CLI flag parity."""

from __future__ import annotations

import shutil
import subprocess
from pathlib import Path

import gitlab_merge
import polling
import ship_record


def _git(cwd: Path, *args: str) -> str:
    return subprocess.check_output(["git", *args], cwd=cwd, text=True).strip()


def _decision(command: str, cwd: Path) -> dict[str, object] | None:
    return polling.decision(
        {
            "tool_name": "Bash",
            "tool_input": {"command": command},
            "cwd": str(cwd),
        }
    )


def test_gitlab_merge_guard_blocks_bypasses_and_allows_recorded_merges(
    tmp_path: Path,
) -> None:
    repo = tmp_path / "repo"
    repo.mkdir()
    _git(repo, "init", "-b", "main")
    _git(repo, "remote", "add", "origin", "https://gitlab.com/acme/app.git")
    _git(repo, "config", "user.name", "Test")
    _git(repo, "config", "user.email", "test@example.com")
    (repo / "a.txt").write_text("ok\n")
    _git(repo, "add", ".")
    _git(repo, "commit", "-m", "init")
    head = _git(repo, "rev-parse", "HEAD")

    # Read-only glab commands always pass.
    for allowed in (
        "glab mr view 42 --output json",
        "glab mr list --state opened",
        "glab ci status",
        "glab api projects/:fullpath/merge_requests/42",
        "glab alias list",
        "glab mr create --title 'Fix' --description 'Body' --auto-merge=false",
    ):
        assert _decision(allowed, repo) is None, allowed

    # Bypasses without a passed ship record are refused.
    for blocked in (
        "glab mr merge 42",
        "glab mr accept 42",
        "glab mr merge 42 --auto-merge=false --sha " + head,
        "glab mr create --title 'Fix' --auto-merge",
        "glab mr new --title 'Fix' --auto-merge=true",
        "glab mr update 42 --auto-merge",
        "glab api -X PUT projects/:fullpath/merge_requests/42/merge",
        "glab api graphql -f query='mutation { mergeRequestAccept(input: {}) { errors } }'",
        "glab api -X POST projects/:fullpath/merge_requests/42/merge --input body.json",
        "glab alias set m 'mr merge'",
        "bash -c 'glab mr merge 42'",
        "env glab mr merge 42",
        "echo 'glab mr merge 42' | sh",
    ):
        result = _decision(blocked, repo)
        assert result is not None, f"Should have blocked: {blocked}"

    # Recorded non-rebase merge passes ONLY with --auto-merge=false, matching --sha, and matching method.
    ship_record.record_ship(repo, 42, head, "squash")
    assert (
        _decision(
            f"glab mr merge 42 --auto-merge=false --yes --squash --sha {head}", repo
        )
        is None
    )
    assert (
        _decision(
            f"glab mr merge https://gitlab.com/acme/app/-/merge_requests/42 --auto-merge=false -s --sha {head}",
            repo,
        )
        is None
    )
    # Missing --auto-merge=false, --skip-ci, wrong sha, wrong method, or combined -rs are refused.
    for refused in (
        f"glab mr merge 42 --squash --sha {head}",
        f"glab mr merge 42 --auto-merge=true --squash --sha {head}",
        f"glab mr merge 42 --auto-merge=false --squash --skip-ci --sha {head}",
        f"glab mr merge 42 --auto-merge=false --squash -m 'Done [ci skip]' --sha {head}",
        f"glab mr merge 42 --auto-merge=false --squash --squash-message='[skip ci]' --sha {head}",
        f"glab mr merge 42 --auto-merge=false --sha {head}",
        f"glab mr merge 42 --auto-merge=false -rs --sha {head}",
        f"glab mr merge 42 --auto-merge=false --rebase=true --sha {head}",
        f"glab mr merge 42 --auto-merge=false --when-pipeline-succeeds --squash --sha {head}",
        f"glab mr merge 42 --auto-merge=false --squash --repo other/project --sha {head}",
        f"glab mr merge 42 --auto-merge=false --squash -R other/project --sha {head}",
        f"glab mr merge https://gitlab.com/other/project/-/merge_requests/42 --auto-merge=false --squash --sha {head}",
        "glab mr merge 42 --auto-merge=false --squash --sha " + ("0" * 40),
        'glab mr note 5 -m "/merge"',
        'glab mr update 5 -d "/merge"',
        'glab mr create --fill -d "/merge" --yes',
        "git push -o merge_request.create -o merge_request.merge_when_pipeline_succeeds origin HEAD",
        "git push -o merge_request.auto_merge origin HEAD",
        "glab api graphql -fquery='mutation { mergeRequestAccept(input: {}) { errors } }'",
        "glab api graphql -Fquery='mutation { mergeRequestAccept(input: {}) { errors } }'",
        "glab api projects/1/merge_requests/5/notes -fbody=/merge",
        "glab api -X POST projects/1/merge_trains/merge_requests/5",
        "glab api -X PUT projects/1/merge_requests/5/%6Derge",
    ):
        assert _decision(refused, repo) is not None, f"Should have refused: {refused}"

    # Plain git push -o merge_request.create (without auto-merge) stays allowed.
    assert _decision("git push -o merge_request.create origin HEAD", repo) is None
    # With a merge-method record, --squash=true is refused while matching --repo passes.
    ship_record.record_ship(repo, 44, head, "merge")
    assert (
        _decision(
            f"glab mr merge 44 --auto-merge=false --squash=true --sha {head}", repo
        )
        is not None
    )
    assert (
        _decision(
            f"glab mr merge 44 --auto-merge=false --repo acme/app --sha {head}", repo
        )
        is None
    )

    # PR-only plan record (case-insensitive) refuses typed glab mr merge; subdir uses repo root; GitHub skips.
    ship_record.record_ship(repo, 45, head, "merge", delivery_target="pr")
    assert (
        _decision(f"glab mr merge 45 --auto-merge=false --sha {head}", repo) is not None
    )
    corp = tmp_path / "corp-sub"
    corp.mkdir()
    _git(corp, "init", "-b", "main")
    _git(corp, "remote", "add", "origin", "https://code.example.test/team/app.git")
    (corp / "hard-eng.gates.json").write_text('{"shipping": {"forge": "gitlab"}}\n')
    sub = corp / "src"
    sub.mkdir()
    assert _decision("glab mr merge 42", sub) is not None
    gh_repo = tmp_path / "gh-repo"
    gh_repo.mkdir()
    _git(gh_repo, "init", "-b", "main")
    _git(gh_repo, "remote", "add", "origin", "https://github.com/acme/app.git")
    assert _decision("glab mr merge 42", gh_repo) is None

    # Typed rebase merge is always refused even with a passed rebase record.
    ship_record.record_ship(repo, 43, head, "rebase")
    assert (
        _decision(f"glab mr merge 43 --auto-merge=false --sha {head}", repo) is not None
    )
    assert (
        _decision(f"glab mr merge 43 --auto-merge=false --rebase --sha {head}", repo)
        is not None
    )


def _find_glab() -> list[str] | None:
    installs = sorted(
        (Path.home() / ".local/share/mise/installs/glab").glob("*/bin/glab")
    )
    if installs:
        return [str(installs[-1])]
    if path := shutil.which("glab"):
        check = subprocess.run(
            [path, "--version"], capture_output=True, text=True, check=False
        )
        if check.returncode == 0:
            return [path]
    return None


def test_real_glab_cli_flag_and_subcommand_parity() -> None:
    expected_merge_flags = (
        "--auto-merge",
        "--sha",
        "--squash",
        "--rebase",
        "--skip-ci",
        "--yes",
        "--repo",
    )
    expected_api_flags = (
        "--hostname",
        "--paginate",
        "--output",
        "--method",
        "--field",
        "--raw-field",
        "--form",
        "--input",
        "--include",
        "--silent",
    )
    assert "--auto-merge" in gitlab_merge.VALUE_FLAGS_MR
    assert "--sha" in gitlab_merge.VALUE_FLAGS_MR
    assert "--form" in gitlab_merge.GLAB_API_WRITES

    glab_cmd = _find_glab()
    if glab_cmd is None:
        return
    merge_help = subprocess.check_output(
        [*glab_cmd, "mr", "merge", "--help"], text=True
    )
    for flag in expected_merge_flags:
        assert flag in merge_help
    assert "glab mr accept" in merge_help

    create_help = subprocess.check_output(
        [*glab_cmd, "mr", "create", "--help"], text=True
    )
    for flag in (
        "--source-branch",
        "--target-branch",
        "--title",
        "--description",
        "--push",
        "--yes",
        "--auto-merge",
        "--repo",
    ):
        assert flag in create_help

    api_help = subprocess.check_output([*glab_cmd, "api", "--help"], text=True)
    for flag in expected_api_flags:
        assert flag in api_help
