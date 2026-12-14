"""Which change may add or carry the debt record: an install or update, alone or beside other work, a dependency bump, and the first record that a release PR brings."""

import builtins
import json
import shutil
import subprocess
from pathlib import Path
from unittest import mock

import change_size
import ci_setup
import debt
import debt_change
import debt_rules
import debt_update
import env_config
import pytest
import update
import update_pr
from conftest import add_origin, commit, default_policy, git
from gate_config import Gate, Group
from release_history import StaleRelease
from test_debt_schedule import (
    COPIES,
    MARKER,
    NEW,
    OLD,
    adopted,
    install,
    marked,
    project,
    recorded,
    schedules,
    updated,
    worked,
)
from test_debt_update import answers
from test_updates import select_release

__all__ = ["project"]

LINT: Group = {
    "path": ".",
    "checks": [{"name": "lint", "role": "lint", "command": ["ruff"]}],
}
FOUND = {"./lint": "a.py:1:1: F1 bad\n"}
ALONE = "holds the Hard Eng update alone"


def test_an_ordinary_change_cannot_add_the_debt_file(project: Path) -> None:
    base = git(project, "rev-parse", "HEAD")
    recorded(project, 2, 2, 0)
    with pytest.raises(ValueError, match="only the change that installs or updates"):
        debt.require_shrink(project, base)


def test_the_default_branch_at_an_ordinary_merge_still_refuses_a_first_record(
    project: Path,
) -> None:
    git(project, "switch", "-qc", "work")
    (project / "a.py").write_text("x = 1\n")
    commit(project, "ordinary work")
    git(project, "switch", "-q", "main")
    git(project, "merge", "-q", "--no-ff", "--no-edit", "work")
    ran = mock.Mock()
    with pytest.raises(ValueError, match="only the change that installs or updates"):
        debt.settled_run(project, ran)
    ran.assert_not_called()


@pytest.mark.parametrize("note", [False, True])
def test_a_dependency_bump_keeps_each_schedule_and_owes_no_tenth(
    project: Path, note: bool
) -> None:
    manifest = project / "package.json"
    manifest.write_text('{"dependencies": {"left-pad": "1.0.0"}}\n')
    adopted(project)
    main = commit(project, "Update Hard Eng")
    git(project, "switch", "-qc", "bump")
    manifest.write_text('{"dependencies": {"left-pad": "1.0.1"}}\n')
    if note:
        (project / "README.md").write_text("# Renamed\n")
    commit(project, "bump left-pad")
    debt.require_shrink(project, main)
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == [(2, 0)]
    debt.require_shrink(project, main)
    kept = (project / debt.DEBT_FILE).read_text()
    grown = json.loads(kept)
    grown["rules"][MARKER]["ghost.py:N holds a TODO marker"] = 1
    (project / debt.DEBT_FILE).write_text(json.dumps(grown))
    with pytest.raises(ValueError, match="grew for rule HE-COMMENT-LINES"):
        debt.require_shrink(project, main)
    (project / debt.DEBT_FILE).write_text(kept)
    manifest.write_text(
        '{"scripts": {"x": "y"}, "dependencies": {"left-pad": "1.0.1"}}\n'
    )
    commit(project, "a script beside the bump")
    with pytest.raises(ValueError, match="at most 1 lines"):
        debt.require_shrink(project, main)


@pytest.mark.parametrize("mark", [False, True])
def test_a_new_record_beside_other_commits_is_refused(
    project: Path, capsys: pytest.CaptureFixture[str], mark: bool
) -> None:
    git(project, "switch", "-qc", "work")
    if mark:
        updated(project)
    else:
        install(project, NEW)
    commit(project, "Update Hard Eng")
    before = (project / debt.DEBT_FILE).read_text() if mark else None
    (project / "a.py").write_text("x = 1\n")
    commit(project, "a change with a new lint finding")
    lint: Gate = {"name": "lint", "role": "lint", "command": ["ruff"]}
    group: Group = {"path": ".", "checks": [lint]}
    output = {"./lint": "a.py:1:1: F1 bad\n"}
    assert debt.record(project, [group], {"./lint"}, output) == 1
    assert "holds the Hard Eng update alone" in capsys.readouterr().out
    path = project / debt.DEBT_FILE
    assert (path.read_text() if path.exists() else None) == before


def test_a_release_pr_that_brings_the_first_record_to_main_passes(
    project: Path,
) -> None:
    (project / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "version": 1,
                "shared": [],
                "packages": [],
                "shipping": {**default_policy(), "base": "integration"},
            }
        )
    )
    main = commit(project, "shipping policy targeting integration")
    git(project, "switch", "-qc", "integration")
    install(project, NEW)
    worked(project, 10, [(10, 0)], "update")
    git(project, "update-ref", "refs/remotes/origin/integration", "HEAD")
    worked(project, 9, [(10, 1)], "pr1")
    with pytest.raises(ValueError, match=ALONE):
        debt.require_shrink(project, main)
    git(project, "update-ref", "refs/remotes/origin/integration", "HEAD")
    debt.require_shrink(project, main)
    for bad in ([(10, 2)], [(10, 1), (10, 0)], [(10, 0)], [(20, 1)]):
        worked(project, 9, bad, f"bad-{bad[0][0]}-{bad[0][1]}-{len(bad)}")
        with pytest.raises(ValueError, match=ALONE):
            debt.require_shrink(project, main)
    git(project, "reset", "--hard", "-q", "refs/remotes/origin/integration")
    worked(project, 10, [(10, 1)], "too-many")
    git(project, "update-ref", "refs/remotes/origin/integration", "HEAD")
    with pytest.raises(ValueError, match="at most 9 lines; it holds 10"):
        debt.require_shrink(project, main)


@pytest.mark.parametrize("mark", [False, True])
@pytest.mark.parametrize("side", ["adopt", "check"])
def test_a_first_record_beside_other_work_is_refused_by_adopt_update_and_the_check(
    project: Path, capsys: pytest.CaptureFixture[str], side: str, mark: bool
) -> None:
    main = git(project, "rev-parse", "HEAD")
    git(project, "switch", "-qc", "work")
    (project / "a.py").write_text("x = 1\n")
    commit(project, "a change with a new lint finding")
    if mark:
        updated(project)
    else:
        install(project, NEW)
    commit(project, "Update Hard Eng")
    path = project / debt.DEBT_FILE
    if side == "adopt":
        before = path.read_text() if mark else None
        assert debt.record(project, [LINT], {"./lint"}, FOUND, update=True) == 1
        assert ALONE in capsys.readouterr().out
        assert (path.read_text() if path.exists() else None) == before
    else:
        if not mark:
            recorded(project, 2, 2, 0)
            commit(project, "a first record beside the work")
        for full in (False, True):
            with pytest.raises(ValueError, match=ALONE):
                debt.require_shrink(project, main, full=full)


@pytest.mark.parametrize("mark", [False, True])
def test_a_first_scan_beside_other_work_that_finds_nothing_passes_adopt_update_and_the_check(
    project: Path, mark: bool
) -> None:
    main = git(project, "rev-parse", "HEAD")
    git(project, "switch", "-qc", "hard-eng/update")
    (project / "app/blog/[slug]/page2.py").write_text("value = 1\n")
    commit(project, "a fix beside the update that leaves no old finding")
    if mark:
        updated(project)
    else:
        install(project, NEW)
    commit(project, "Update Hard Eng")
    assert debt.record(project, [LINT], set(), {}, update=True) == 0
    assert not (project / debt.DEBT_FILE).exists()
    if mark:
        git(project, "add", "-A", debt.DEBT_FILE)
        git(project, "commit", "-qm", "Record the old findings")
    for full in (False, True):
        debt.require_shrink(project, main, full=full)


def test_a_sole_update_whose_gate_rewrote_a_tracked_file_records_and_passes(
    project: Path,
) -> None:
    main = git(project, "rev-parse", "HEAD")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    commit(project, "Update Hard Eng")
    page = project / "app/blog/[slug]/page2.py"
    page.write_text(page.read_text() + "\n")
    assert debt.record(project, [LINT], {"./lint"}, FOUND, update=True) == 0
    git(project, "add", debt.DEBT_FILE)
    git(project, "commit", "-qm", "Record the old findings")
    assert git(project, "status", "--porcelain").strip().endswith("page2.py")
    for full in (False, True):
        debt.require_shrink(project, main, full=full)


@pytest.mark.parametrize("edit", ["dependency", "workflow", "setup"])
def test_only_the_files_the_verified_update_wrote_read_as_the_update_alone(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, edit: str
) -> None:
    source, target, _ = release
    base = git(target, "rev-parse", "HEAD")
    select_release(source, monkeypatch)
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", answers(True))
    package = target / "package.json"
    manifest = json.loads(package.read_text())
    if edit == "workflow":
        flow = target / ".github/workflows/deploy.yml"
        flow.write_text("on: push\njobs: {}\n")
    else:
        manifest["dependencies"] = {"left-pad": "1.0.1"}
        package.write_text(json.dumps(manifest))
    if edit == "setup":
        written = ci_setup.setup_written

        def setup_wrote(
            root: Path, point: str, names: set[str], sources: tuple[Path, Path]
        ) -> set[str]:
            return written(root, point, names, sources) | (names & {"package.json"})

        monkeypatch.setattr(ci_setup, "setup_written", setup_wrote)
    commit(target, f"a {edit} edit on the update branch")
    if edit == "setup":
        debt.require_shrink(target, base)
    else:
        with pytest.raises(ValueError, match=ALONE):
            debt.require_shrink(target, base)


@pytest.mark.parametrize("handed", [True, False])
def test_an_update_scan_that_cannot_reach_github_records_only_with_the_parents_answer(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
    handed: bool,
) -> None:
    source, target, _ = release
    marked(target, "src/old.py", 2)
    commit(target, "old work")
    add_origin(target)
    git(target, "fetch", "-q", "origin")
    git(target, "switch", "-qc", "hard-eng/update")
    select_release(source, monkeypatch)
    update.update(target)
    for name in ("https_proxy", "HTTPS_PROXY"):
        monkeypatch.setenv(name, "http://127.0.0.1:9")
    for name in ("no_proxy", "NO_PROXY"):
        monkeypatch.delenv(name, raising=False)
    path = target / debt.DEBT_FILE
    before = path.read_text() if path.exists() else None
    if handed:
        assert update_pr.scan_update(target, "hard-eng/update", 600)
        record = debt.parse(json.loads(path.read_text()))
        assert (record.pending, record.schedules) == ("", [(2, 0)])
        assert ALONE not in capfd.readouterr().err
        return
    done = subprocess.run(
        ["python3", ".hooks/hard-eng.py", "adopt", "--update"],
        cwd=target,
        capture_output=True,
        text=True,
        check=False,
    )
    assert done.returncode != 0
    assert "could not prove which files its update wrote" in done.stderr
    assert (path.read_text() if path.exists() else None) == before


@pytest.mark.parametrize("cause", ["order", "network"])
def test_an_unproven_update_names_its_own_step(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
    cause: str,
) -> None:
    source, target, _ = release
    base = git(target, "rev-parse", "HEAD")
    select_release(source, monkeypatch)
    update.update(target)
    error = (
        StaleRelease("Recorded Hard Eng release a is not older than b")
        if cause == "order"
        else OSError("GitHub did not answer")
    )

    def unproven(*_: object, **__: object) -> set[str]:
        raise error

    monkeypatch.setattr(update, "update_wrote", unproven)
    if cause == "network":
        with pytest.raises(ValueError, match="when GitHub answers"):
            debt.sole_update(target, base)
        return
    assert not debt.sole_update(target, base)
    told = capfd.readouterr().err
    assert "is not older than" in told
    assert "when GitHub answers" not in told


def test_a_first_install_with_its_record_passes_the_check(repository: Path) -> None:
    base = git(repository, "rev-parse", "HEAD")
    install(repository)
    recorded(repository, 3, 3, 0)
    commit(repository, "Install Hard Eng")
    debt.require_shrink(repository, base)


def test_a_first_install_beside_its_performance_suite_passes_the_check(
    repository: Path,
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    install(repository)
    suite = repository / "tests/performance/test_speed.py"
    suite.parent.mkdir(parents=True)
    suite.write_text("def test_speed() -> None:\n    assert sum(range(3)) == 3\n")
    recorded(repository, 3, 3, 0)
    commit(repository, "Install Hard Eng")
    debt.require_shrink(repository, base)


def test_adopt_counts_a_bump_beside_a_new_file_it_has_not_staged(project: Path) -> None:
    manifest = project / "package.json"
    manifest.write_text('{"dependencies": {"left-pad": "1.0.0"}}\n')
    adopted(project)
    commit(project, "Update Hard Eng")
    git(project, "switch", "-qc", "bump")
    manifest.write_text('{"dependencies": {"left-pad": "1.0.1"}}\n')
    (project / "module.py").write_text("value = 1\n")
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == [(2, 1)]


def test_a_local_run_takes_the_pr_head_without_asking_git(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import debt_change
    import plans

    monkeypatch.delenv("CI_MERGE_REQUEST_EVENT_TYPE", raising=False)
    monkeypatch.setattr(plans, "_git_output", mock.Mock(side_effect=AssertionError))
    assert debt_change.pr_head(repository) == "HEAD"


def test_an_edit_to_one_copy_of_three_names_the_copy_and_only_its_old_line_as_fixed(
    project: Path,
) -> None:
    import debt_rules

    rules = {"HE-UI-SOURCE": {COPIES.format("..."): 3}}
    (project / debt.DEBT_FILE).write_text(
        json.dumps({"version": 1, "gates": {}, "rules": rules})
    )
    hit = COPIES.format("src/a.css:3, src/b.css:4, src/c.css:5")
    kinds: list[tuple[str, list[str]]] = [
        ("HE-UI-SOURCE: screens compose library parts", [hit])
    ]
    left = debt_rules.recorded_rules(
        project, kinds, {"src/c.css": [(5, "edited")]}, None, None
    )
    assert left[0] == (kinds[0][0], [hit])
    assert left[1][0].startswith("HE-DEBT-SHRINK-ONLY: 1 recorded rule lines are fixed")


def test_the_update_proof_reads_no_commit_history_when_the_release_moved(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = git(project, "rev-parse", "HEAD")
    install(project, NEW)
    monkeypatch.setattr(
        update, "commit_subjects", mock.Mock(side_effect=AssertionError)
    )
    assert update.update_since(project, base) == (NEW, OLD)


def _setup_deploy_predebt(project: Path) -> None:
    (project / ".gitignore").write_text(".env\n.env.*\n!.env.example\n")
    (project / "codemagic.yaml").write_text("workflows:\n  release: {}\n")
    (project / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "version": 1,
                "shipping": default_policy(),
                "shared": [LINT["checks"][0]],
                "packages": [],
            }
        )
    )


def _predebt_env_update(project: Path) -> tuple[str, str, str, str]:
    _setup_deploy_predebt(project)
    (project / ".hooks/tool_setup.py").write_text(
        "TOOL_VERSIONS: dict[str, str] = {}\n"
    )
    main = commit(project, "deploy config before debt")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    commit(project, "Update Hard Eng")
    _write_env_plan(project)
    prod_text = (project / "environments/production.json").read_text()
    env_tip = commit(
        project, "Add clean environment configs and plan for HE-ENV-CONFIG"
    )
    assert env_config.env_config_findings(project) == []
    assert debt.record(project, [LINT], {"./lint"}, FOUND, update=True) == 0
    git(project, "add", debt.DEBT_FILE)
    recorded_tip = commit(project, "Record first debt with clean env configs")
    return main, env_tip, recorded_tip, prod_text


def _assert_first_record_refusals(
    project: Path,
    main: str,
    saved: str,
    clean_prod: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    prod_file = project / "environments/production.json"
    prod_file.write_text('{"sentry": {"dsn": "", "environment": "production"}}\n')
    findings = env_config.env_config_findings(project)
    assert findings and any(
        debt_rules.never_recorded("HE-ENV-CONFIG", hit) for hit in findings
    )
    assert debt_rules.never_recorded(
        "HE-ENV-CONFIG",
        "environments/production.json:1 stores a secret value at apiKey",
    )
    assert debt_change.beside_other_work(
        project, main, None, True, debt.parse(json.loads(saved))
    )
    with pytest.raises(ValueError, match=ALONE):
        debt.require_shrink(project, main)
    forged_dirty = {**json.loads(saved), "schedules": [{"total": 100, "prs": 1}]}
    (project / debt.DEBT_FILE).write_text(json.dumps(forged_dirty))
    with pytest.raises(ValueError, match="starts with one schedule"):
        debt.require_shrink(project, main)
    assert debt.judged_update(project, main) is True
    (project / debt.DEBT_FILE).write_text(saved)
    prod_file.write_text(clean_prod)
    with monkeypatch.context() as patched:
        patched.setattr(
            env_config,
            "env_config_findings",
            mock.Mock(side_effect=AssertionError("quick check ran whole env scan")),
        )
        debt.require_shrink(project, main, full=False)
    with monkeypatch.context() as patched:
        patched.setenv("GITHUB_ACTIONS", "true")
        (project / debt.DEBT_FILE).write_text(debt.Record({}, {}, [], "main").text())
        _, refused = debt.checked_rules(project, main, False, False, None)
        assert any(ALONE in msg for msg in refused)
        patched.setattr(
            debt_update, "changed_gate_keys", mock.Mock(return_value={"./lint"})
        )
        with pytest.raises(ValueError, match="no old finding of ./lint"):
            debt_update.judge_update(project, main, ([], []), (set(), {}))


def _assert_non_env_companion_refused(
    project: Path,
    main: str,
    env_tip: str,
    recorded_tip: str,
    capsys: pytest.CaptureFixture[str],
) -> None:
    git(project, "reset", "--hard", "-q", recorded_tip)
    (project / "lib").mkdir()
    (project / "lib/app.dart").write_text("void main() {}\n")
    commit(project, "smuggle code edit beside first record")
    assert debt.record(project, [LINT], {"./lint"}, FOUND, update=True) == 1
    assert ALONE in capsys.readouterr().out
    with pytest.raises(ValueError, match=ALONE):
        debt.require_shrink(project, main)
    git(project, "reset", "--hard", "-q", env_tip)
    (project / "hard-eng.gates.json").write_text(
        json.dumps({"version": 1, "shared": [], "packages": []})
    )
    commit(project, "hand-edit gates beside first record")
    assert debt.record(project, [LINT], {"./lint"}, FOUND, update=True) == 1
    assert ALONE in capsys.readouterr().out
    git(project, "reset", "--hard", "-q", f"{env_tip}~1")
    (project / "environments").mkdir(exist_ok=True)
    (project / "environments/env.schema.json").write_text('{"type": "object"}\n')
    commit(project, "schema-only edit beside first record")
    assert debt.record(project, [LINT], {"./lint"}, FOUND, update=True) == 1
    assert ALONE in capsys.readouterr().out
    git(project, "reset", "--hard", "-q", env_tip)
    (project / "environments/env.schema.json").write_text('{"type": "object"}\n')
    forged_start: dict[str, object] = {
        "version": 1,
        "schedules": [{"total": 100, "prs": 0}],
        "gates": {},
        "rules": {MARKER: {f"fake{i}.py:N holds a TODO marker": 1 for i in range(100)}},
    }
    (project / debt.DEBT_FILE).write_text(json.dumps(forged_start))
    commit(project, "env + schema + forged 100-line start")
    forged_schema: dict[str, object] = {
        "version": 1,
        "schedules": [{"total": 100, "prs": 1}],
        "gates": {},
        "rules": {MARKER: {f"fake{i}.py:N holds a TODO marker": 1 for i in range(4)}},
    }
    (project / debt.DEBT_FILE).write_text(json.dumps(forged_schema))
    commit(project, "env + schema + forged counted record")
    assert debt.judged_update(project, main) is False
    for extra in (None, "lib/smuggle.dart"):
        if extra is not None:
            (project / extra).parent.mkdir(exist_ok=True)
            (project / extra).write_text("void main() {}\n")
            commit(project, "smuggle code + forged 2-commit history")
        with pytest.raises(ValueError, match=ALONE):
            debt.require_shrink(project, main)
        with (
            mock.patch.object(debt_change, "committed_base", return_value=""),
            pytest.raises(ValueError, match=ALONE),
        ):
            debt.require_shrink(project, main)
    git(project, "reset", "--hard", "-q", f"{env_tip}~1")
    plan = project / "features/plan-only/PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_text("# Plan only\n\nStatus: Complete\n")
    commit(project, "plan-only edit beside first record")
    assert debt.record(project, [LINT], {"./lint"}, FOUND, update=True) == 1
    assert ALONE in capsys.readouterr().out


def _install_candidate_hooks(project: Path) -> None:
    source = Path(__file__).resolve().parents[1] / ".hooks"
    target = project / ".hooks"
    target.mkdir(exist_ok=True)
    for item in source.glob("*.py"):
        shutil.copy2(item, target / item.name)


def _write_env_plan(
    project: Path,
    local_text: str = '{"sentry": {"dsn": null, "environment": "local"}}\n',
    prod_text: str = '{"sentry": {"dsn": "https://abc123@o1.ingest.sentry.io/42", "environment": "production"}}\n',
) -> None:
    envs = project / "environments"
    envs.mkdir(exist_ok=True)
    (envs / "local.json").write_text(local_text)
    (envs / "production.json").write_text(prod_text)
    plan = project / "features/env-fix/PLAN.md"
    plan.parent.mkdir(parents=True, exist_ok=True)
    plan.write_text("# Env fix\n\nStatus: Complete\n")


def test_update_pr_retry_refreshes_stale_env_debt_after_companion_fix(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _setup_deploy_predebt(project)
    (project / ".gitignore").write_text("build/\n")
    repo_root = Path(__file__).resolve().parents[1]
    for doc in ("PRODUCT.md", "DESIGN.md"):
        shutil.copyfile(repo_root / doc, project / doc)
    commit(project, "deploy config before debt")
    add_origin(project)
    git(project, "fetch", "-q", "origin")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    _install_candidate_hooks(project)
    gi_hit = (
        ".gitignore:N does not ignore .env.local and .env.*.local (root and nested); "
        "add `.env.local` and `.env.*.local` to .gitignore"
    )
    stale: dict[str, object] = {
        "version": 1,
        "schedules": [{"total": 3, "prs": 0}],
        "gates": {},
        "rules": {
            MARKER: {"app/blog/[slug]/pageN.py:N holds a TODO marker": 2},
            "HE-ENV-CONFIG": {
                gi_hit: 1,
                "environments/production.json:N is missing; create non-secret config": 1,
            },
        },
    }
    (project / debt.DEBT_FILE).write_text(json.dumps(stale))
    commit(project, "Update Hard Eng")
    _write_env_plan(project)
    commit(project, "Fix environment configs")
    git(project, "switch", "-q", "main")
    seen: list[Path] = []
    refreshed: dict[str, object] = {
        "version": 1,
        "schedules": [{"total": 3, "prs": 0}],
        "gates": {},
        "rules": {
            MARKER: {"app/blog/[slug]/pageN.py:N holds a TODO marker": 2},
            "HE-ENV-CONFIG": {gi_hit: 1},
        },
    }

    def fake_scan(tree: Path, _branch: str, _timeout: float) -> bool:
        seen.append(tree)
        (tree / debt.DEBT_FILE).write_text(json.dumps(refreshed))
        return True

    import update_runner

    old_local = mock.Mock(return_value=True)
    monkeypatch.setattr(debt_update, "stale_env_record", old_local)
    monkeypatch.setattr(update_pr, "scan_update", fake_scan)
    monkeypatch.setattr(
        update_runner,
        "update_base",
        mock.Mock(side_effect=AssertionError("re-resolved update_base")),
    )
    monkeypatch.setattr(
        update_pr, "replaceable_remote", mock.Mock(return_value=("", False))
    )
    assert update_pr.push_lease(project, "main", True) == ("", False)
    assert len(seen) == 1 and old_local.call_count == 0
    assert json.loads(
        git(project, "show", "refs/heads/hard-eng/update:hard-eng.debt.json")
    )["rules"]["HE-ENV-CONFIG"] == {gi_hit: 1}
    assert update_pr.push_lease(project, "main", True) == ("", False)
    assert len(seen) == 1 and old_local.call_count == 0
    assert update_pr.record_waiting(project, stale=True) is True
    assert len(seen) == 2
    _assert_stale_tip_edges(project, stale, gi_hit, monkeypatch)


def _assert_stale_tip_edges(
    project: Path,
    stale: dict[str, object],
    gi_hit: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    completed = subprocess.CompletedProcess(
        ["python"], 0, stdout=f"{debt_update.STALE_MARK}\n", stderr="Installed pyyaml\n"
    )
    with monkeypatch.context() as patched:
        patched.setattr(
            debt_update.subprocess, "run", mock.Mock(return_value=completed)
        )
        assert debt_update.load_tip(
            project, (project, "refs/heads/hard-eng/update", "main")
        ) == (None, True)
    git(project, "switch", "-q", "hard-eng/update")
    obsolete: dict[str, object] = {
        "version": 1,
        "schedules": [{"total": 2, "prs": 0}],
        "gates": {},
        "rules": {
            "HE-ENV-CONFIG": {
                gi_hit: 1,
                "src/client.ts:N hard-codes apiUrl from environments/production.json; read it from the config owner": 1,
            }
        },
    }
    (project / debt.DEBT_FILE).write_text(json.dumps(obsolete))
    commit(project, "obsolete non-blocking env entry after apiUrl fixed")
    git(project, "switch", "-q", "main")
    assert update_pr.tip_refusal(project, "main")[2] is True
    git(project, "switch", "-q", "hard-eng/update")
    (project / ".hooks/debt_update.py").write_text(
        "def stale_env_record(*_a):\n    raise AssertionError('ran on base with debt')\n"
    )
    commit(project, "guard stale_env_record against existing-debt base")
    git(project, "switch", "-q", "main")
    (project / debt.DEBT_FILE).write_text(json.dumps(stale))
    base_with_debt = commit(project, "base already holds debt record")
    git(project, "update-ref", "refs/remotes/origin/main", base_with_debt)
    refusal, _, is_stale = update_pr.tip_refusal(project, "main")
    assert refusal is None and is_stale is False


def test_first_record_check_caches_diff_and_env_scan_under_keeping_references(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plans
    import whole_project
    from project_files import keeping

    main, _, _, _ = _predebt_env_update(project)
    diff_calls = 0
    real_git = plans._git_output

    def count_diff(root: Path, *args: str) -> str:
        nonlocal diff_calls
        if args[:3] == ("diff", "--name-only", "--no-renames"):
            diff_calls += 1
        return real_git(root, *args)

    load_spy = mock.Mock(wraps=debt.load_record)
    env_spy = mock.Mock(wraps=env_config.validate_env_files)
    list_spy = mock.Mock(wraps=whole_project.listed_names)
    text_spy = mock.Mock(wraps=whole_project.text_files)
    monkeypatch.setattr(plans, "_git_output", count_diff)
    monkeypatch.setattr(debt, "load_record", load_spy)
    monkeypatch.setattr(env_config, "validate_env_files", env_spy)
    monkeypatch.setattr(whole_project, "listed_names", list_spy)
    monkeypatch.setattr(whole_project, "text_files", text_spy)
    with keeping("references"):
        assert debt.judged_update(project, main) is True
        _, refused = debt.checked_rules(project, main, False, False, None)
        assert refused == []
        assert debt.sole_update(project, main) is False
    assert diff_calls == 1
    assert load_spy.call_count == 1
    assert env_spy.call_count == 1
    assert list_spy.call_count == 1
    assert text_spy.call_count == 1


def test_first_record_update_allows_only_clean_env_json_fixes(
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    main, env_tip, recorded_tip, clean_prod = _predebt_env_update(project)
    capsys.readouterr()
    assert change_size.size_verdict(project, point=main)[0] is False
    for full in (False, True):
        debt.require_shrink(project, main, full=full)
    assert debt.judged_update(project, main) is True
    assert (
        debt_update.judge_update(project, main, ([LINT], [LINT]), ({"./lint"}, FOUND))
        == 0
    )
    saved = (project / debt.DEBT_FILE).read_text()
    forged = {**json.loads(saved), "schedules": [{"total": 100, "prs": 1}]}
    (project / debt.DEBT_FILE).write_text(json.dumps(forged))
    with pytest.raises(ValueError, match="starts with one schedule"):
        debt.require_shrink(project, main)
    padded = json.loads(saved)
    padded["rules"][MARKER]["fake.py:N holds a TODO marker"] = 1
    (project / debt.DEBT_FILE).write_text(json.dumps(padded))
    with pytest.raises(ValueError, match="holds 1 line a fresh scan does not find"):
        debt_update.judge_update(project, main, ([LINT], [LINT]), ({"./lint"}, FOUND))
    env_rule = json.loads(saved)
    env_rule["rules"]["HE-ENV-CONFIG"] = {"environments/production.json:N bad": 1}
    env_rule["schedules"] = [{"total": 4, "prs": 0}]
    (project / debt.DEBT_FILE).write_text(json.dumps(env_rule))
    assert debt_change.beside_other_work(
        project, main, None, True, debt.parse(env_rule)
    )
    with pytest.raises(ValueError, match=ALONE):
        debt.require_shrink(project, main)
    (project / debt.DEBT_FILE).write_text(saved)
    _assert_first_record_refusals(project, main, saved, clean_prod, monkeypatch)
    _assert_non_env_companion_refused(project, main, env_tip, recorded_tip, capsys)


def _brownfield_appwrite_base(project: Path, *, appwrite: bool = True) -> None:
    (project / ".gitignore").write_text("build/\n")
    if appwrite:
        (project / "appwrite.config.json").write_text(
            json.dumps(
                {"projectId": "proj-1", "functions": [{"path": "functions/api"}]}
            )
            + "\n"
        )
    (project / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "version": 1,
                "shipping": default_policy(),
                "shared": [LINT["checks"][0]],
                "packages": [],
            }
        )
    )
    (project / ".hooks/tool_setup.py").write_text(
        "TOOL_VERSIONS: dict[str, str] = {}\n"
    )


def _assert_companion_refused(
    project: Path, main: str, capsys: pytest.CaptureFixture[str]
) -> None:
    assert debt.record(project, [LINT], {"./lint"}, FOUND, update=True) == 1
    assert ALONE in capsys.readouterr().out
    rules = debt_rules.rule_lines(project, main)
    forged = debt.Record({"./lint": debt.Counter({"a.py:N:N: F1 bad": 1})}, rules, [])
    forged.schedules = [(forged.lines(), 0)]
    (project / debt.DEBT_FILE).write_text(forged.text())
    with pytest.raises(ValueError, match=ALONE):
        debt.require_shrink(project, main, full=True)


def test_companion_env_fix_allows_untouched_base_env_debt(project: Path) -> None:
    _brownfield_appwrite_base(project)
    (project / "functions/api/lib").mkdir(parents=True)
    (project / "functions/api/lib/main.dart").write_text(
        "import 'dart:io';\nString x() => Platform.environment['API_URL'] ?? '';\n"
    )
    (project / "README.md").write_text("# App\n")
    (project / ".github/workflows").mkdir(parents=True)
    (project / ".github/workflows/ci.yml").write_text(
        "name: CI\non: [push]\njobs:\n  test:\n    runs-on: ubuntu-latest\n"
        "    steps:\n      - run: echo ok\n"
    )
    main = commit(project, "brownfield base with untouched env-config debt")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    commit(project, "Update Hard Eng")
    local_clean = '{"sentry": {"dsn": null, "environment": "local"}, "flag": 1}\n'
    prod_clean = (
        '{"sentry": {"dsn": "https://abc123@o1.ingest.sentry.io/42", '
        '"environment": "production"}, "flag": 2}\n'
    )
    _write_env_plan(project, local_clean, prod_clean)
    commit(project, "Add clean environment configs and plan")
    live = env_config.env_config_findings(project)
    assert live and any(hit.startswith(".gitignore:") for hit in live)
    assert not any(
        hit.startswith(("environments/", "environments:", "hard-eng.gates.json:"))
        or debt_rules.never_recorded("HE-ENV-CONFIG", hit)
        for hit in live
    )
    assert debt.record(project, [LINT], {"./lint"}, FOUND, update=True) == 0
    git(project, "add", debt.DEBT_FILE)
    commit(project, "Record first debt keeping untouched-base HE-ENV-CONFIG lines")
    saved = (project / debt.DEBT_FILE).read_text()
    assert len(json.loads(saved)["rules"]["HE-ENV-CONFIG"]) >= 4
    add_origin(project)
    git(project, "fetch", "-q", "origin")
    assert (
        debt_update.stale_env_record(
            project, project, "hard-eng/update", debt.parse(json.loads(saved)), "main"
        )
        is False
    )
    for full in (False, True):
        debt.require_shrink(project, main, full=full)
    assert (
        debt_update.judge_update(project, main, ([LINT], [LINT]), ({"./lint"}, FOUND))
        == 0
    )
    _assert_blocking_env_refusals(project, main, saved, prod_clean)


def _assert_blocking_env_refusals(
    project: Path, main: str, saved: str, prod_clean: str
) -> None:
    prod_file = project / "environments/production.json"
    prod_file.write_text(prod_clean.replace('"flag": 2', '"flag": "x"'))
    assert any(
        hit.startswith("environments:")
        for hit in env_config.env_config_findings(project)
    )
    with pytest.raises(ValueError, match=ALONE):
        debt.require_shrink(project, main, full=True)
    prod_file.write_text(prod_clean)
    for bad_hit in (
        "environments:N is a symlink; keep environment configs as regular files",
        "environments/production.json:N leaves placeholder value at api.url",
        "hard-eng.gates.json: shipping.environments must be a list",
        f"appwrite.config.json:N {env_config.DEPLOYS} production",
    ):
        broken = json.loads(saved)
        broken["rules"]["HE-ENV-CONFIG"][bad_hit] = 1
        broken["schedules"] = [{"total": broken["schedules"][0]["total"] + 1, "prs": 0}]
        (project / debt.DEBT_FILE).write_text(json.dumps(broken))
        with pytest.raises(ValueError, match=ALONE):
            debt.require_shrink(project, main, full=False)
    (project / debt.DEBT_FILE).write_text(saved)
    bad_gates = json.loads((project / "hard-eng.gates.json").read_text())
    bad_gates["shipping"]["environments"] = "production"
    (project / "hard-eng.gates.json").write_text(json.dumps(bad_gates))
    with pytest.raises(ValueError, match=ALONE):
        debt.require_shrink(project, main, full=True)


def test_companion_env_fix_refuses_new_hardcoded_source_finding(
    project: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import env_config_scan

    _brownfield_appwrite_base(project)
    (project / "src").mkdir()
    (project / "src/client.ts").write_text(
        'export const APIS = ["https://legacy.example.com", "https://failover.example.com"];\n'
    )
    (project / "src/config.ts").write_text("export const A = process.env.A;\n")
    (project / "src/env.ts").write_text("export const B = process.env.B;\n")
    (project / ".env.staging").write_text("PUBLIC_FLAG=1\n")
    (project / ".env.legacy").write_text("PUBLIC_LEGACY=1\n")
    (project / ".env.qa").write_text("PUBLIC_QA=1\n")
    envs = project / "environments"
    envs.mkdir()
    (envs / "local.json").write_text(
        '{"sentry": {"dsn": null, "environment": "local"}, "apiUrl": "http://localhost:3000"}\n'
    )
    (envs / "production.json").write_text('{"apiUrl": "https://legacy.example.com"}\n')
    (envs / "legacy.json").write_bytes(b'{"note": "caf\xe9"}\n')
    main = commit(project, "brownfield base with pre-existing env debt")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    commit(project, "Update Hard Eng")
    dsn = (
        '{"dsn": "https://abc123@o1.ingest.sentry.io/42", "environment": "production"}'
    )
    (envs / "production.json").write_text(
        f'{{"sentry": {dsn}, "apiUrl": "https://legacy.example.com"}}\n'
    )
    (envs / "legacy.json").write_text(
        '{"sentry": {"dsn": "https://abc123@o1.ingest.sentry.io/43", "environment": "legacy"}, '
        '"apiUrl": "https://old-legacy.example.com"}\n'
    )
    plan = project / "features/env-fix/PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_text("# Env fix\n\nStatus: Complete\n")
    dsn_tip = commit(project, "Add Sentry DSNs keeping existing apiUrl and legacy env")
    live_dsn = env_config.env_config_findings(project)
    assert any("src/client.ts:1 hard-codes apiUrl" in hit for hit in live_dsn)
    assert any("multiple config files" in hit for hit in live_dsn)
    assert any(".env.staging:1 stores environment config" in hit for hit in live_dsn)
    assert any(".env.legacy:1 stores environment config" in hit for hit in live_dsn)
    assert debt.record(project, [LINT], {"./lint"}, FOUND, update=True) == 0
    gen_spy = mock.Mock(wraps=env_config_scan.generated_sources)
    monkeypatch.setattr(env_config_scan, "generated_sources", gen_spy)
    debt.require_shrink(project, main, full=True)
    assert gen_spy.call_count == 1
    (envs / "production.json").write_text(
        f'{{"sentry": {dsn}, "apiUrl": "https://failover.example.com"}}\n'
    )
    commit(project, "Switch apiUrl to failover literal on same line 1")
    _assert_companion_refused(project, main, capsys)
    git(project, "reset", "--hard", "-q", dsn_tip)
    (envs / "qa.json").write_text(
        '{"sentry": {"dsn": "https://def456@o1.ingest.sentry.io/99", "environment": "qa"}, '
        '"apiUrl": "https://qa.example.com"}\n'
    )
    commit(project, "Add qa.json with valid DSN activating tracked .env.qa")
    qa_live = env_config.env_config_findings(project)
    assert not any(debt_rules.env_blocking_finding(hit) for hit in qa_live)
    assert any(".env.qa:1 stores environment config" in hit for hit in qa_live)
    assert debt.record(project, [LINT], {"./lint"}, FOUND, update=True) == 1
    assert ALONE in capsys.readouterr().out


@pytest.mark.parametrize("clean_gi", [True, False])
def test_companion_env_fix_refuses_inactive_base_activation(
    project: Path, capsys: pytest.CaptureFixture[str], clean_gi: bool
) -> None:
    _brownfield_appwrite_base(project, appwrite=False)
    if clean_gi:
        (project / ".gitignore").write_text(".env\n.env.*\n!.env.example\n")
    else:
        (project / "src").mkdir()
        (project / "src/a.ts").write_text("export const X = process.env.X;\n")
    main = commit(project, "inactive base with no deploy or env files")
    assert env_config.env_config_findings(project) == []
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    commit(project, "Update Hard Eng")
    _write_env_plan(project)
    commit(project, "Activate HE-ENV-CONFIG for the first time beside update")
    _assert_companion_refused(project, main, capsys)


def test_quick_check_skips_debt_update_import_without_env_debt(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, _, _, _ = _predebt_env_update(project)
    spy = mock.Mock(wraps=builtins.__import__)
    monkeypatch.setattr(builtins, "__import__", spy)
    debt.require_shrink(project, main, full=False)
    imported = {call.args[0] for call in spy.call_args_list if call.args}
    assert not ({"debt_update", "debt_rules"} & imported)
