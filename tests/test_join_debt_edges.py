"""#1286 edge-case regressions: uncounted shrink overlap, multi-schedule overlap, stale-branch foreign marks, debt-free scaffold switch-offs, and pre-push work."""

import json
import os
import subprocess
import sys
from pathlib import Path
from unittest import mock

import debt
import debt_change
import debt_update
import gate_runner
import pytest
import ship_record
import tool_setup
import whole_project
from conftest import commit, copy_product_docs, default_policy, git
from gate_config import Gate
from test_debt_hop import pins, rule_blocks, todos
from test_debt_schedule import NEW, install, project, recorded, schedules, updated
from test_join_debt import (
    GROUPS,
    TWO_LINT,
    amend_debt,
    ci_env,
    finish_join_merge,
    init_clean_fork,
    merge_commit,
    setup_join_repo,
    synthetic_ci_merge,
    update_origin,
    write_gates,
)

__all__ = ["project"]

OSV: Gate = {
    "name": "vulnerabilities",
    "role": "vulnerabilities",
    "command": [
        "osv-scanner",
        "scan",
        "source",
        "--lockfile=uv.lock",
        "--all-packages",
        "--format=json",
        "--output-file=coverage/osv.json",
    ],
    "report": {"type": "osv", "path": "coverage/osv.json"},
}
OSV_REPORT = json.dumps(
    {
        "results": [
            {
                "source": {"path": "uv.lock", "type": "lockfile"},
                "packages": [
                    {
                        "package": {
                            "name": "pkg-a",
                            "version": "1.0.0",
                            "ecosystem": "PyPI",
                        },
                        "vulnerabilities": [{"id": "GHSA-0001"}],
                    },
                    {
                        "package": {
                            "name": "pkg-b",
                            "version": "1.0.0",
                            "ecosystem": "PyPI",
                        },
                        "vulnerabilities": [{"id": "GHSA-0002"}],
                    },
                ],
            }
        ]
    }
)
OSV_CLEAN = json.dumps(
    {
        "results": [
            {
                "source": {"path": "uv.lock", "type": "lockfile"},
                "packages": [
                    {
                        "package": {
                            "name": "pkg-a",
                            "version": "2.0.0",
                            "ecosystem": "PyPI",
                        }
                    },
                    {
                        "package": {
                            "name": "pkg-b",
                            "version": "2.0.0",
                            "ecosystem": "PyPI",
                        }
                    },
                ],
            }
        ]
    }
)
LOCK_OLD = (
    'version = 1\n\n[[package]]\nname = "pkg-a"\nversion = "1.0.0"\n'
    'source = { registry = "https://pypi.org/simple" }\n\n'
    '[[package]]\nname = "pkg-b"\nversion = "1.0.0"\n'
    'source = { registry = "https://pypi.org/simple" }\n'
)
LOCK_NEW = (
    'version = 1\n\n[[package]]\nname = "pkg-a"\nversion = "2.0.0"\n'
    'source = { registry = "https://pypi.org/simple" }\n\n'
    '[[package]]\nname = "pkg-b"\nversion = "2.0.0"\n'
    'source = { registry = "https://pypi.org/simple" }\n'
)


def _install_fake_osv(
    project: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir(exist_ok=True)
    scanner = bin_dir / "osv-scanner"
    scanner.write_text(
        f"#!{sys.executable}\n"
        "import pathlib, sys\n"
        "lock = next(a.split('=', 1)[1] for a in sys.argv[1:] if a.startswith('--lockfile='))\n"
        "out = pathlib.Path(next(a.split('=', 1)[1] for a in sys.argv[1:] if a.startswith('--output-file=')))\n"
        "out.parent.mkdir(parents=True, exist_ok=True)\n"
        f"bad_report = {OSV_REPORT!r}\n"
        f"clean_report = {OSV_CLEAN!r}\n"
        "bad = '1.0.0' in pathlib.Path(lock).read_text()\n"
        "out.write_text(bad_report if bad else clean_report)\n"
        "sys.exit(1 if bad else 0)\n"
    )
    scanner.chmod(0o755)
    monkeypatch.setenv("PATH", f"{bin_dir}{os.pathsep}{os.environ.get('PATH', '')}")
    monkeypatch.setattr(gate_runner, "ROOT", project)
    monkeypatch.setattr(tool_setup, "ensure_python_runtime", mock.Mock())
    monkeypatch.setattr(gate_runner, "provision_tools", mock.Mock())


def _write_osv_gates(root: Path, base_branch: str) -> None:
    gates: dict[str, object] = {
        "version": 1,
        "shared": [OSV],
        "packages": [],
        "shipping": {**default_policy(), "base": base_branch},
    }
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))


def _lint_lines(prefix: str, count: int) -> str:
    return "".join(f"{prefix}{i}.py:1:1: F1 bad\n" for i in range(count))


def _osv_pin(root: Path, version: str) -> None:
    (root / ".hooks/tool_setup.py").write_text(
        f'TOOL_VERSIONS: dict[str, str] = {{"osv-scanner": "{version}"}}\n'
    )


def _adopt_osv_update(project: Path, branch: str) -> None:
    install(project, NEW)
    _osv_pin(project, "2.0")
    commit(project, f"{branch} adopts update")
    assert gate_runner.adopt(update=True) == 0
    assert schedules(project) == [(15, 0)]
    head = amend_debt(project)
    debt.require_shrink(project, f"origin/{branch}", full=True)
    update_origin(project, branch, head)


def test_independent_dep_bump_shrink_preserves_original_overlap_cap(
    project: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Uncounted dependency-bump OSV fixes still count the original overlap once in the joined schedule."""
    _install_fake_osv(project, tmp_path, monkeypatch)
    copy_product_docs(project)
    todos(project, 10)
    (project / ".hooks").mkdir(exist_ok=True)
    (project / ".gitignore").write_text("coverage/\n")
    (project / "uv.lock").write_text(LOCK_OLD)
    _osv_pin(project, "1.0")
    _write_osv_gates(project, "main")
    commit(project, "shared fork without debt")

    git(project, "switch", "-qc", "develop")
    _write_osv_gates(project, "develop")
    (project / "src/dev_only.py").write_text("dev0 = 0  # TODO dev\n")
    update_origin(project, "develop", commit(project, "develop file before update"))
    _adopt_osv_update(project, "develop")

    (project / "uv.lock").write_text(LOCK_NEW)
    commit(project, "develop dep bump clears two shared OSV findings")
    assert debt_change.dependency_bump(project, "origin/develop")
    assert gate_runner.adopt() == 0
    assert schedules(project) == [(15, 0)]
    debt.require_shrink(project, "origin/develop", full=True)
    update_origin(project, "develop", amend_debt(project))

    git(project, "switch", "-q", "main")
    (project / "src/main_only.py").write_text("main0 = 0  # TODO m0\n")
    update_origin(project, "main", commit(project, "main file before update"))
    _adopt_osv_update(project, "main")
    git(project, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")

    git(project, "switch", "-qc", "chore/join-dep", "origin/develop")
    merged = subprocess.run(
        ["git", "merge", "-q", "--no-ff", "--no-edit", "origin/main"],
        cwd=project,
        capture_output=True,
        check=False,
    )
    assert gate_runner.adopt() == 0
    assert schedules(project) == [(15, 0), (1, 0)]
    head = finish_join_merge(project, merged.returncode != 0)
    debt.require_shrink(project, "origin/develop", full=True)

    update_origin(project, "develop", head)
    git(project, "switch", "-qc", "feature/after-dep-join", "origin/develop")
    (project / "next.py").write_text("value = 1\n")
    commit(project, "feature without shrinking")
    with pytest.raises(ValueError, match="at most 13 lines"):
        debt.require_shrink(project, "origin/develop", full=True)


def _setup_multi_schedule_repo(project: Path) -> tuple[str, str]:
    dev_only, shared = _lint_lines("dev_", 20), _lint_lines("shared_", 20)
    init_clean_fork(project, "main")

    git(project, "switch", "-qc", "develop")
    write_gates(project, "develop")
    update_origin(project, "develop", commit(project, "develop policy"))
    install(project, NEW)
    pins(project, "2.0", "1.0")
    commit(project, "develop first update with branch-only debt")
    assert (
        debt.record(project, GROUPS, {"./lint"}, {"./lint": dev_only}, update=True) == 0
    )
    update_origin(project, "develop", amend_debt(project))

    (project / "fix1.py").write_text("x = 1\n")
    commit(project, "develop counts one PR on branch-only schedule")
    dev_18 = _lint_lines("dev_", 18)
    assert debt.record(project, GROUPS, {"./lint"}, {"./lint": dev_18}) == 0
    update_origin(project, "develop", amend_debt(project))

    install(project, "c" * 40)
    pins(project, "3.0", "1.0")
    commit(project, "develop second update records shared findings")
    assert (
        debt.record(
            project, GROUPS, {"./lint"}, {"./lint": dev_18 + shared}, update=True
        )
        == 0
    )
    assert schedules(project) == [(20, 1), (20, 0)]
    update_origin(project, "develop", amend_debt(project))
    return dev_18, shared


def test_independent_multi_schedule_trims_the_schedule_that_recorded_overlap(
    project: Path,
) -> None:
    """Overlap is subtracted from the matching schedule by per-schedule prs, not the oldest branch-only schedule."""
    dev_18, shared = _setup_multi_schedule_repo(project)
    git(project, "switch", "-q", "main")
    install(project, "c" * 40)
    pins(project, "3.0", "1.0")
    commit(project, "main adopts shared findings")
    assert (
        debt.record(project, GROUPS, {"./lint"}, {"./lint": shared}, update=True) == 0
    )
    update_origin(project, "main", amend_debt(project))
    for step, count in ((1, 18), (2, 16)):
        (project / f"mfix{step}.py").write_text(f"m = {step}\n")
        commit(project, f"main counts PR {step}")
        assert (
            debt.record(
                project, GROUPS, {"./lint"}, {"./lint": _lint_lines("shared_", count)}
            )
            == 0
        )
        update_origin(project, "main", amend_debt(project))
    assert schedules(project) == [(20, 2)]
    git(project, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")

    git(project, "switch", "-qc", "chore/join-multi", "origin/develop")
    merged = subprocess.run(
        ["git", "merge", "-q", "--no-ff", "--no-edit", "origin/main"],
        cwd=project,
        capture_output=True,
        check=False,
    )
    merged_lint = dev_18 + _lint_lines("shared_", 16)
    assert debt.record(project, GROUPS, {"./lint"}, {"./lint": merged_lint}) == 0
    assert schedules(project) == [(20, 2), (20, 1)]
    head = finish_join_merge(project, merged.returncode != 0)
    debt.require_shrink(project, "origin/develop", full=True)

    update_origin(project, "develop", head)
    git(project, "switch", "-qc", "feature/after-multi", "origin/develop")
    (project / "next.py").write_text("n = 1\n")
    commit(project, "feature without shrinking")
    with pytest.raises(ValueError, match="at most 30 lines"):
        debt.require_shrink(project, "origin/develop", full=True)


def _setup_marked_develop_with_stale_feature(project: Path) -> tuple[str, str]:
    setup_join_repo(project, develop_todos=10)
    merge_commit(project, "sync-debt")
    git(project, "switch", "-q", "develop")
    git(project, "merge", "-q", "--ff-only", "sync-debt")
    before_mark = update_origin(project, "develop")

    git(project, "switch", "-qc", "feature/stale", before_mark)
    (project / "src/many.py").write_text("value0 = 0\n")
    (project / "app/blog/[slug]/page2.py").write_text("value0 = 0\n")
    commit(project, "stale feature fixes all debt findings")
    assert debt.record(project, GROUPS, set(), {}) == 0
    assert not (project / debt.DEBT_FILE).exists()
    stale_head = amend_debt(project)
    debt.require_shrink(project, before_mark, full=True)
    assert rule_blocks(project, before_mark) == []

    git(project, "switch", "-q", "main")
    write_gates(project, "main")
    update_origin(project, "main", commit(project, "main policy"))
    updated(project, "c" * 40)
    update_origin(project, "main", commit(project, "main waiting mark"))

    git(project, "switch", "-q", "develop")
    merged_mark = subprocess.run(
        ["git", "merge", "-q", "--no-ff", "--no-edit", "origin/main"],
        cwd=project,
        capture_output=True,
        check=False,
    )
    git(project, "checkout", "origin/main", "--", debt.DEBT_FILE)
    git(project, "checkout", "origin/develop", "--", "hard-eng.gates.json")
    git(project, "add", debt.DEBT_FILE, "hard-eng.gates.json")
    git(
        project,
        "commit",
        "-q",
        *([] if merged_mark.returncode != 0 else ["--amend"]),
        "--no-edit",
    )
    return update_origin(project, "develop"), stale_head


def _merge_dropping_debt(
    project: Path, branch: str, develop_marked: str, target_commit: str
) -> None:
    git(project, "switch", "-qc", branch, develop_marked)
    merged = subprocess.run(
        ["git", "merge", "-q", "--no-ff", "--no-edit", target_commit],
        cwd=project,
        capture_output=True,
        check=False,
    )
    (project / "src/many.py").write_text("value0 = 0\n")
    (project / "app/blog/[slug]/page2.py").write_text("value0 = 0\n")
    git(project, "rm", "-qf", "--", debt.DEBT_FILE)
    git(project, "checkout", develop_marked, "--", "hard-eng.gates.json")
    git(
        project, "add", "src/many.py", "app/blog/[slug]/page2.py", "hard-eng.gates.json"
    )
    git(
        project,
        "commit",
        "-q",
        *([] if merged.returncode != 0 else ["--amend"]),
        "--no-edit",
    )


def test_stale_feature_branch_merge_cannot_clear_foreign_waiting_mark(
    project: Path, tmp_path: Path
) -> None:
    """Stale pre-mark conflicts and unpushed local main adoptions cannot clear develop's foreign mark, while a landed direct join stays valid after main moves ahead."""
    develop_marked, stale_head = _setup_marked_develop_with_stale_feature(project)

    git(project, "switch", "-qc", "feature/merge-stale", develop_marked)
    merged = subprocess.run(
        ["git", "merge", "-q", "--no-ff", "--no-edit", stale_head],
        cwd=project,
        capture_output=True,
        check=False,
    )
    assert merged.returncode != 0
    git(project, "rm", "-qf", "--", debt.DEBT_FILE)
    git(project, "commit", "-q", "--no-edit")
    assert rule_blocks(project, develop_marked) == []
    with pytest.raises(ValueError, match="waits for a PR into main"):
        debt.require_shrink(project, develop_marked, full=True)

    git(project, "switch", "-q", "main")
    assert debt.record(project, GROUPS, {"./lint"}, {"./lint": TWO_LINT}) == 0
    local_main_cleared = commit(project, "local main adopts mark unpushed")

    _merge_dropping_debt(
        project,
        "chore/merge-unpushed-with-origin-marked",
        develop_marked,
        local_main_cleared,
    )
    assert rule_blocks(project, develop_marked) == []
    with pytest.raises(ValueError, match="waits for a PR into main"):
        debt.require_shrink(project, develop_marked, full=True)

    git(project, "update-ref", "-d", "refs/remotes/origin/main")
    git(project, "update-ref", "-d", "refs/remotes/origin/develop")
    _merge_dropping_debt(
        project, "chore/merge-unpushed-main", develop_marked, local_main_cleared
    )
    assert rule_blocks(project, develop_marked) == []
    with pytest.raises(ValueError, match="waits for a PR into main"):
        debt.require_shrink(project, develop_marked, full=True)
    update_origin(project, "develop", develop_marked)

    update_origin(project, "main", local_main_cleared)
    synthetic_ci_merge(project, develop_marked, local_main_cleared)
    landed_clear = git(project, "rev-parse", "HEAD")
    git(project, "switch", "-q", "main")
    updated(project, "d" * 40)
    update_origin(project, "main", commit(project, "later main waiting mark"))
    git(project, "switch", "-q", "--detach", landed_clear)
    with mock.patch.dict(
        os.environ, ci_env(tmp_path, "github", push=True), clear=False
    ):
        debt.require_shrink(project, develop_marked, full=True)


def test_debt_free_scaffold_join_refuses_switch_off_and_adopt_keeps_unheaded_setup(
    project: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """Scaffold-only joins with no debt on either parent still refuse HE-NO-SWITCH-OFF, and ordinary adopt does not miscount unheaded setup notes."""
    fork = init_clean_fork(project, "develop", "clean debt-free fork")
    git(project, "branch", "-f", "develop", fork)

    git(project, "switch", "-q", "develop")
    (project / "src/off.py").write_text("import os  # no" + "qa: F401\n")
    develop = update_origin(
        project, "develop", commit(project, "develop has switch-off")
    )

    git(project, "switch", "-q", "main")
    install(project, NEW)
    pins(project, "2.0", "1.0")
    main = update_origin(project, "main", commit(project, "main scaffold-only update"))
    git(project, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")

    synthetic_ci_merge(project, develop, main)
    scans = 0
    real_kinds = whole_project.whole_kinds

    def spy_kinds(
        root: Path, changed: set[str] | None = None
    ) -> list[tuple[str, list[str]]]:
        nonlocal scans
        scans += 1
        return real_kinds(root, changed)

    with (
        mock.patch.dict(os.environ, ci_env(tmp_path, "github"), clear=False),
        mock.patch.object(whole_project, "whole_kinds", side_effect=spy_kinds),
        pytest.raises(ValueError, match=r"rule HE-NO-SWITCH-OFF.*can never record"),
    ):
        debt_update.judge_update(project, develop, (GROUPS, GROUPS), (set(), {}))
    assert scans == 1

    def ui_setup(*_: object, **__: object) -> list[tuple[str, list[str]]]:
        return [("", ["UI files found at src/App.tsx; add them to ui_paths."])]

    monkeypatch.setattr(whole_project, "whole_kinds", ui_setup)
    capsys.readouterr()
    assert debt.record(project, [], set(), {}) == 0
    assert "Did not record" not in capsys.readouterr().out


def test_ordinary_second_push_and_debt_holding_feature_skip_extra_probes(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Second feature push reuses shipping branch history and a non-waiting debt feature skips merged_record."""
    setup_join_repo(project, develop_todos=10)
    merge_commit(project, "sync-debt")
    git(project, "switch", "-q", "develop")
    git(project, "merge", "-q", "--ff-only", "sync-debt")
    develop_debt = update_origin(project, "develop")

    git(project, "switch", "-qc", "feature/with-debt", develop_debt)
    todos(project, 8)
    commit(project, "shrink debt on feature")
    assert debt.record(project, GROUPS, {"./lint"}, {"./lint": TWO_LINT}) == 0
    amend_debt(project)
    import plans
    from project_files import keeping

    debt_shows: list[str] = []
    real_git_output = plans._git_output

    def spy_git_output(root: Path, *args: str) -> str:
        if args[:1] == ("show",) and len(args) > 1 and args[1].endswith(debt.DEBT_FILE):
            debt_shows.append(args[1])
        return real_git_output(root, *args)

    with (
        keeping("references"),
        mock.patch.object(plans, "_git_output", side_effect=spy_git_output),
        mock.patch.object(debt_change, "merged_record", side_effect=AssertionError),
    ):
        debt.require_shrink(project, develop_debt, full=True)
        assert rule_blocks(project, develop_debt) == []
    assert len(debt_shows) == 1

    git(project, "switch", "-qc", "clean-base", develop_debt)
    (project / "src/many.py").write_text("value0 = 0\n")
    (project / "app/blog/[slug]/page2.py").write_text("value0 = 0\n")
    commit(project, "fix all debt")
    assert debt.record(project, GROUPS, set(), {}) == 0
    clean_base = update_origin(project, "develop", commit(project, "debt-free base"))

    git(project, "switch", "-qc", "feature/second-push", clean_base)
    (project / "p1.py").write_text("p1 = 1\n")
    commit(project, "first push commit")
    git(project, "switch", "-q", "develop")
    (project / "dev_mid.py").write_text("d = 1\n")
    dev_mid = update_origin(project, "develop", commit(project, "develop advances"))
    git(project, "switch", "-q", "feature/second-push")
    git(project, "merge", "-q", "--no-ff", "--no-edit", dev_mid)
    first_push = git(project, "rev-parse", "HEAD")
    (project / "p2.py").write_text("p2 = 2\n")
    commit(project, "second push linear commit")

    seen_points: list[str] = []
    real_history = ship_record.branch_history

    def spy_history(root: Path, point: str) -> list[str] | None:
        seen_points.append(point)
        return real_history(root, point)

    monkeypatch.setattr(ship_record, "branch_history", spy_history)
    monkeypatch.setattr(
        debt_change, "merged_record", mock.Mock(side_effect=AssertionError)
    )
    monkeypatch.setattr(
        debt_change, "join_source", mock.Mock(side_effect=AssertionError)
    )
    debt.require_shrink(project, first_push, full=True)
    assert seen_points == [dev_mid]


def test_unresolvable_base_and_non_git_dir_do_not_crash_debt_checks(
    project: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """An all-zeros or missing base and non-git tmp_path checkouts (as in test_check_controls.py under PR CI env vars) never crash git."""
    git(project, "switch", "-qc", "side")
    (project / "side.py").write_text("side = 1\n")
    side = commit(project, "side work")
    git(project, "switch", "-q", "main")
    (project / "base.py").write_text("base = 1\n")
    commit(project, "base work")
    git(project, "merge", "-q", "--no-ff", "--no-edit", side)

    assert debt_change.received_record(project, "0" * 40) is None
    assert debt.shrink_problems(project, "0" * 40, full=True) == []
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    monkeypatch.setenv("GITHUB_EVENT_NAME", "push")
    assert debt.shrink_problems(project, "0" * 40, full=True) == []
    assert debt.shrink_problems(project, "missing-ref", full=True) == []

    plain = tmp_path / "plain"
    plain.mkdir()
    unborn = tmp_path / "unborn"
    unborn.mkdir()
    git(unborn, "init", "-q")
    for folder in (plain, unborn):
        monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
        monkeypatch.delenv("GITHUB_EVENT_NAME", raising=False)
        monkeypatch.delenv("CI_MERGE_REQUEST_EVENT_TYPE", raising=False)
        assert debt.shrink_problems(folder, "HEAD", full=True) == []
        monkeypatch.setenv("GITHUB_ACTIONS", "true")
        monkeypatch.setenv("GITHUB_EVENT_NAME", "pull_request")
        assert debt.shrink_problems(folder, "0" * 40, full=True) == []
        monkeypatch.setenv("GITHUB_EVENT_NAME", "push")
        assert debt.shrink_problems(folder, "0" * 40, full=True) == []
        monkeypatch.delenv("GITHUB_ACTIONS")
        monkeypatch.delenv("GITHUB_EVENT_NAME")
        monkeypatch.setenv("CI_MERGE_REQUEST_EVENT_TYPE", "merged_result")
        assert debt.shrink_problems(folder, "HEAD", full=True) == []


def test_commits_on_default_branch_never_match_join_or_bypass_debt_rules(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Single-branch repos and commits/CI runs targeting `main` itself never match `join_tip` or waive HE-DEBT-SHRINK-ONLY."""
    init_clean_fork(project, "main")
    install(project)
    base = update_origin(project, "main")
    git(project, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")
    updated(project)
    (project / "extra.py").write_text("extra = 1\n")
    recorded(project, 2, 2, 0)
    update_origin(project, "main", commit(project, "tampered update on main"))
    assert ship_record.join_tip(project, "HEAD", base) is None
    with pytest.raises(ValueError, match="holds the Hard Eng update alone"):
        debt.require_shrink(project, base, full=True)

    write_gates(project, "develop")
    dev = update_origin(project, "develop", commit(project, "switch to two-branch"))
    git(project, "branch", "-f", "develop", dev)
    (project / "m1.py").write_text("m1 = 1\n")
    m1 = update_origin(project, "main", commit(project, "main commit 1"))
    (project / "m2.py").write_text("m2 = 2\n")
    m2 = update_origin(project, "main", commit(project, "main commit 2"))
    assert ship_record.join_tip(project, "HEAD", m1) is None

    git(project, "checkout", "-q", "--detach", m2)
    assert ship_record.join_tip(project, "HEAD", m1) is None
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    monkeypatch.setenv("GITHUB_EVENT_NAME", "push")
    monkeypatch.setenv("GITHUB_REF_NAME", "main")
    assert ship_record.join_tip(project, "HEAD", dev) is None
    monkeypatch.setenv("GITHUB_EVENT_NAME", "pull_request")
    monkeypatch.setenv("GITHUB_BASE_REF", "main")
    assert ship_record.join_tip(project, m2, dev) is None
    monkeypatch.delenv("GITHUB_ACTIONS")
    monkeypatch.delenv("GITHUB_EVENT_NAME")
    monkeypatch.delenv("GITHUB_REF_NAME")
    monkeypatch.delenv("GITHUB_BASE_REF")
    git(project, "switch", "-qc", "sync/main", m2)
    assert ship_record.join_tip(project, "HEAD", dev) == m2


def _adopt_and_land_develop(
    project: Path, expected: list[tuple[int, int]], *, conflicted: bool = False
) -> None:
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == expected
    head = finish_join_merge(project, conflicted) if conflicted else amend_debt(project)
    debt.require_shrink(project, "origin/develop", full=True)
    git(project, "switch", "-q", "develop")
    git(project, "merge", "-q", "--ff-only", head)
    update_origin(project, "develop")


def _adopt_parent_update(
    project: Path, branch: str, base: str, expected: list[tuple[int, int]]
) -> str:
    install(project, NEW)
    commit(project, f"{branch} adopts update")
    assert debt.record(project, [], set(), {}, update=True) == 0
    assert schedules(project) == expected
    head = amend_debt(project)
    debt.require_shrink(project, base, full=True)
    return update_origin(project, branch, head)


def _land_main_fix(
    project: Path, rel: str, text: str, base: str, expected: list[tuple[int, int]]
) -> str:
    git(project, "switch", "-q", "main")
    (project / rel).write_text(text)
    commit(project, f"main fix in {rel}")
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == expected
    head = amend_debt(project)
    debt.require_shrink(project, base, full=True)
    return update_origin(project, "main", head)


def test_independent_overlap_does_not_age_unrelated_main_findings(
    project: Path,
) -> None:
    """Aging develop's shared 10 findings to prs=2 keeps main's 20 unrelated findings at prs=0 across repeated syncs."""
    init_clean_fork(project, "main")
    todos(project, 10)
    commit(project, "shared 10 findings without debt")

    git(project, "switch", "-qc", "develop")
    write_gates(project, "develop")
    dev_fork = update_origin(project, "develop", commit(project, "develop fork"))
    _adopt_parent_update(project, "develop", dev_fork, [(10, 0)])

    for remaining, expected_prs in ((9, 1), (8, 2)):
        git(project, "switch", "-qc", f"dev-pr-{expected_prs}", "origin/develop")
        todos(project, remaining)
        commit(project, f"develop fix {expected_prs}")
        _adopt_and_land_develop(project, [(10, expected_prs)])

    git(project, "switch", "-q", "main")
    (project / "src/main_extra.py").write_text(
        "".join(f"extra{i} = {i}  # TODO main\n" for i in range(20))
    )
    main_fork = update_origin(project, "main", commit(project, "main pre-update debt"))
    git(project, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")
    main_v1 = _adopt_parent_update(project, "main", main_fork, [(30, 0)])

    git(project, "switch", "-qc", "sync/first", "origin/develop")
    merged = subprocess.run(
        ["git", "merge", "-q", "--no-ff", "--no-edit", main_v1],
        cwd=project,
        capture_output=True,
        check=False,
    )
    assert merged.returncode != 0
    _adopt_and_land_develop(project, [(10, 2), (20, 0)], conflicted=True)

    git(project, "switch", "-qc", "feature/after-sync", "origin/develop")
    todos(project, 7)
    (project / "src/main_extra.py").write_text(
        "".join(f"extra{i} = {i}  # TODO main\n" for i in range(18))
    )
    commit(project, "fix 3 findings keeping 25")
    _adopt_and_land_develop(project, [(10, 3), (20, 1)])

    main_v2 = _land_main_fix(
        project,
        "src/main_extra.py",
        "".join(f"extra{i} = {i}  # TODO main\n" for i in range(17)),
        main_v1,
        [(30, 1)],
    )

    git(project, "switch", "-qc", "sync/second", "origin/develop")
    merged2 = subprocess.run(
        ["git", "merge", "-q", "--no-ff", "--no-edit", main_v2],
        cwd=project,
        capture_output=True,
        check=False,
    )
    assert merged2.returncode != 0
    git(project, "checkout", main_v2, "--", "src/main_extra.py")
    git(project, "add", "src/main_extra.py")
    _adopt_and_land_develop(project, [(10, 3), (20, 1)], conflicted=True)


def test_disjoint_independent_schedules_keep_identity_across_second_sync(
    project: Path,
) -> None:
    """Disjoint independent develop (10) and main (20) updates keep [(10, 0), (20, 1)] on sync 2, capping the next PR at 25."""
    init_clean_fork(project, "main")

    git(project, "switch", "-qc", "develop")
    write_gates(project, "develop")
    (project / "src/dev_ten.py").write_text(
        "".join(f"dev{i} = {i}  # TODO dev\n" for i in range(10))
    )
    dev_fork = update_origin(project, "develop", commit(project, "develop 10 findings"))
    _adopt_parent_update(project, "develop", dev_fork, [(10, 0)])

    git(project, "switch", "-q", "main")
    (project / "src/main_twenty.py").write_text(
        "".join(f"m{i} = {i}  # TODO main\n" for i in range(20))
    )
    main_fork = update_origin(project, "main", commit(project, "main 20 findings"))
    git(project, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")
    main_v1 = _adopt_parent_update(project, "main", main_fork, [(20, 0)])

    git(project, "switch", "-qc", "sync/disjoint-1", "origin/develop")
    merged1 = subprocess.run(
        ["git", "merge", "-q", "--no-ff", "--no-edit", main_v1],
        cwd=project,
        capture_output=True,
        check=False,
    )
    assert merged1.returncode != 0
    _adopt_and_land_develop(project, [(20, 0), (10, 0)], conflicted=True)

    git(project, "switch", "-q", "main")
    (project / "src/main_twenty.py").write_text(
        "".join(f"m{i} = {i}  # TODO main\n" for i in range(18))
    )
    commit(project, "main fixes 2 findings")
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == [(20, 1)]
    main_v2 = amend_debt(project)
    debt.require_shrink(project, main_v1, full=True)
    update_origin(project, "main", main_v2)

    git(project, "switch", "-qc", "sync/disjoint-2", "origin/develop")
    merged2 = subprocess.run(
        ["git", "merge", "-q", "--no-ff", "--no-edit", main_v2],
        cwd=project,
        capture_output=True,
        check=False,
    )
    _adopt_and_land_develop(
        project, [(20, 1), (10, 0)], conflicted=merged2.returncode != 0
    )

    git(project, "switch", "-qc", "feature/after-disjoint-2", "origin/develop")
    (project / "src/extra.py").write_text("x = 1\n")
    commit(project, "feature without shrinking")
    with pytest.raises(ValueError, match="at most 25 lines"):
        debt.require_shrink(project, "origin/develop", full=True)


def test_trimmed_first_batch_keeps_identity_across_second_sync(
    project: Path,
) -> None:
    """Two develop batches (20, 20) plus an overlapping main batch (30) keep [(30, 1), (10, 0), (20, 0)] on sync 2, capping the next PR at 51."""
    init_clean_fork(project, "main")
    (project / "src/shared_ten.py").write_text(
        "".join(f"s{i} = {i}  # TODO shared\n" for i in range(10))
    )
    commit(project, "10 shared findings")

    git(project, "switch", "-qc", "develop")
    write_gates(project, "develop")
    (project / "src/dev_a.py").write_text(
        "".join(f"a{i} = {i}  # TODO a\n" for i in range(10))
    )
    dev_fork = update_origin(project, "develop", commit(project, "develop batch 1"))
    dev_v1 = _adopt_parent_update(project, "develop", dev_fork, [(20, 0)])

    (project / "src/dev_b.py").write_text(
        "".join(f"b{i} = {i}  # TODO b\n" for i in range(20))
    )
    dev_b = update_origin(project, "develop", commit(project, "develop batch 2 pre"))
    install(project, "c" * 40)
    commit(project, "develop adopts batch 2")
    assert debt.record(project, [], set(), {}, update=True) == 0
    assert schedules(project) == [(20, 0), (20, 0)]
    dev_v2 = amend_debt(project)
    debt.require_shrink(project, dev_b, full=True)
    update_origin(project, "develop", dev_v2)

    git(project, "switch", "-q", "main")
    (project / "src/main_extra.py").write_text(
        "".join(f"m{i} = {i}  # TODO m\n" for i in range(20))
    )
    main_fork = update_origin(project, "main", commit(project, "main 20 extra"))
    git(project, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")
    main_v1 = _adopt_parent_update(project, "main", main_fork, [(30, 0)])

    git(project, "switch", "-qc", "sync/trim-1", dev_v2)
    merged1 = subprocess.run(
        ["git", "merge", "-q", "--no-ff", "--no-edit", main_v1],
        cwd=project,
        capture_output=True,
        check=False,
    )
    assert merged1.returncode != 0
    git(project, "checkout", dev_v2, "--", debt_change.SOURCE_FILE)
    git(project, "add", debt_change.SOURCE_FILE)
    _adopt_and_land_develop(project, [(30, 0), (10, 0), (20, 0)], conflicted=True)

    main_v2 = _land_main_fix(
        project,
        "src/main_extra.py",
        "".join(f"m{i} = {i}  # TODO m\n" for i in range(17)),
        main_v1,
        [(30, 1)],
    )

    git(project, "switch", "-qc", "sync/trim-2", "origin/develop")
    merged2 = subprocess.run(
        ["git", "merge", "-q", "--no-ff", "--no-edit", main_v2],
        cwd=project,
        capture_output=True,
        check=False,
    )
    _adopt_and_land_develop(
        project, [(30, 1), (10, 0), (20, 0)], conflicted=merged2.returncode != 0
    )

    git(project, "switch", "-qc", "feature/after-trim-2", "origin/develop")
    (project / "src/extra.py").write_text("x = 1\n")
    commit(project, "feature without shrinking")
    with pytest.raises(ValueError, match="at most 51 lines"):
        debt.require_shrink(project, "origin/develop", full=True)
    assert dev_v1 != dev_v2


def test_landed_direct_join_passes_when_develop_was_ancestor_of_main(
    project: Path, tmp_path: Path
) -> None:
    """A landed direct-PR push passes when develop stayed an ancestor of main and origin/develop already moved to the merge."""
    init_clean_fork(project, "develop")
    todos(project, 10)
    (project / "package.json").write_text('{"dependencies": {"pkg-a": "1.0.0"}}\n')
    commit(project, "shared release base")
    develop_before = update_origin(project, "develop")
    git(project, "branch", "-f", "develop", develop_before)

    git(project, "switch", "-q", "main")
    install(project, NEW)
    commit(project, "main scaffold update")
    assert debt.record(project, [], set(), {}, update=True) == 0
    amend_debt(project)
    (project / "package.json").write_text('{"dependencies": {"pkg-a": "2.0.0"}}\n')
    main_tip = update_origin(project, "main", commit(project, "main dep bump"))
    git(project, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")

    synthetic_ci_merge(project, develop_before, main_tip)
    landed_merge = git(project, "rev-parse", "HEAD")
    update_origin(project, "develop", landed_merge)
    env = {**ci_env(tmp_path, "github", push=True), "GITHUB_REF_NAME": "develop"}
    with mock.patch.dict(os.environ, env, clear=False):
        assert debt_change.direct_join(project, develop_before)
        debt.require_shrink(project, develop_before, full=True)
