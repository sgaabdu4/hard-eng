"""Prove the current-files Gitleaks scanner preserves its security boundary."""

import json
import os
import subprocess
import sys
import threading
from pathlib import Path
from types import ModuleType

import gitleaks_scan
import pytest
from conftest import git as git_output
from conftest import gone, spawner
from gate_config import validate_gate
from gitleaks_scan import run_current_files, snapshot_command


def git(repository: Path, *arguments: str) -> None:
    subprocess.run(["git", *arguments], cwd=repository, check=True)


def repository(root: Path) -> Path:
    project = root / "repository"
    git(root, "init", "-q", str(project))
    git(project, "config", "user.name", "Fixture")
    git(project, "config", "user.email", "fixture@example.invalid")
    (project / ".gitignore").write_text("generated/\ntracked-ignored.txt\n")
    (project / "tracked.txt").write_text("committed\n")
    git(project, "add", ".")
    git(project, "commit", "-qm", "baseline")
    return project


def scanner_script(directory: Path) -> Path:
    scanner = directory / "gitleaks"
    scanner.write_text(
        f"#!{sys.executable}\n"
        + """import json
import os
import sys
from pathlib import Path

root = Path.cwd()
contents = {
    path: (root / path).read_text()
    for path in (
        'tracked.txt',
        'tracked-ignored.txt',
        'untracked.txt',
        'deleted.txt',
        'inside-link.txt',
        '.env',
        'skill-alias',
        'skills/submodule/submodule.txt',
        'generated/output.txt',
        '.claude/skills/example/SKILL.md',
    )
    if (root / path).is_file()
}
report = Path(sys.argv[sys.argv.index('--report-path') + 1])
report.parent.mkdir(parents=True, exist_ok=True)
report.write_text(
    '{"version":"2.1.0","runs":[{"results":[],"tool":{"driver":'
    '{"name":"gitleaks","rules":[{"id":"fixture"}]}}}]}'
)
Path(os.environ['GITLEAKS_SCOPE_RESULT']).write_text(
    json.dumps({'contents': contents, 'report': str(report), 'cwd': str(root)})
)
raise SystemExit(int(os.environ.get('GITLEAKS_SCOPE_EXIT', '0')))
"""
    )
    scanner.chmod(0o755)
    return scanner


def scan_command(scanner: Path, monkeypatch: pytest.MonkeyPatch) -> list[str]:
    monkeypatch.setenv("PATH", f"{scanner.parent}{os.pathsep}{os.environ['PATH']}")
    return [
        "gitleaks",
        "dir",
        ".",
        "--report-path",
        "reports/gitleaks.sarif",
    ]


def add_submodule(project: Path, root: Path) -> None:
    source = root / "submodule-source"
    git(root, "init", "-q", str(source))
    git(source, "config", "user.name", "Fixture")
    git(source, "config", "user.email", "fixture@example.invalid")
    (source / "submodule.txt").write_text("committed submodule\n")
    git(source, "add", ".")
    git(source, "commit", "-qm", "submodule baseline")
    git(
        project,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        str(source),
        "skills/submodule",
    )
    git(project, "commit", "-qm", "submodule input")


def test_current_files_include_authored_changes_and_exclude_ignored_output(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = repository(tmp_path)
    add_submodule(project, tmp_path)
    (project / "tracked.txt").write_text("modified\n")
    os.symlink(project / "tracked.txt", project / "inside-link.txt")
    git(project, "add", "inside-link.txt")
    git(project, "commit", "-qm", "inside link input")
    alias = project / "skill-alias"
    alias.symlink_to("skills/submodule/submodule.txt")
    git(project, "add", "skill-alias")
    git(project, "commit", "-qm", "submodule alias input")
    (project / "tracked-ignored.txt").write_text("tracked ignored\n")
    git(project, "add", "-f", "tracked-ignored.txt")
    git(project, "commit", "-qm", "tracked ignored input")
    (project / "untracked.txt").write_text("untracked\n")
    generated = project / "generated/output.txt"
    generated.parent.mkdir()
    generated.write_text("ignored generated output\n")
    (project / "skills/submodule/submodule.txt").write_text("modified submodule\n")
    result = tmp_path / "result.json"
    monkeypatch.setenv("GITLEAKS_SCOPE_RESULT", str(result))

    completed = run_current_files(
        scan_command(scanner_script(tmp_path), monkeypatch),
        project,
        30,
        None,
        sys.stderr,
    )

    assert completed.returncode == 0
    observed = json.loads(result.read_text())
    assert observed["contents"] == {
        "tracked-ignored.txt": "tracked ignored\n",
        "tracked.txt": "modified\n",
        "untracked.txt": "untracked\n",
        "inside-link.txt": "modified\n",
        "skill-alias": "modified submodule\n",
        "skills/submodule/submodule.txt": "modified submodule\n",
    }
    assert Path(observed["report"]) == project / "reports/gitleaks.sarif"
    assert Path(observed["cwd"]) != project


def scanned(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> dict[str, str]:
    result = tmp_path / "result.json"
    monkeypatch.setenv("GITLEAKS_SCOPE_RESULT", str(result))
    completed = run_current_files(
        scan_command(scanner_script(tmp_path), monkeypatch),
        project,
        30,
        None,
        sys.stderr,
    )
    assert completed.returncode == 0
    return json.loads(result.read_text())["contents"]


def test_tracked_link_to_an_ignored_local_secret_is_not_scanned(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = repository(tmp_path)
    (project / ".gitignore").write_text(".env.local\n")
    (project / ".env.local").write_text("TOKEN=local-only-fixture-secret\n")
    (project / ".env").symlink_to(".env.local")
    git(project, "add", ".gitignore", ".env")
    git(project, "commit", "-qm", "local environment link")
    assert scanned(tmp_path, project, monkeypatch) == {"tracked.txt": "committed\n"}


def test_native_secrets_gate_uses_current_files_snapshot(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    (tmp_path / ".gitignore").write_text("generated/\n")
    (tmp_path / "tracked.txt").write_text("tracked\n")
    git(tmp_path, "add", ".")
    git(tmp_path, "commit", "-qm", "baseline")
    (tmp_path / "untracked.txt").write_text("untracked\n")
    generated = tmp_path / "generated/output.txt"
    generated.parent.mkdir()
    generated.write_text("ignored generated output\n")
    result = tmp_path / "result.json"
    monkeypatch.setenv("GITLEAKS_SCOPE_RESULT", str(result))
    gate = {
        "name": "secrets-files",
        "role": "secrets-files",
        "command": scan_command(scanner_script(tmp_path), monkeypatch),
        "report": {"type": "gitleaks", "path": "reports/gitleaks.sarif"},
    }

    assert (
        runner.run_gate({"path": ".", "checks": []}, gate, 30, threading.Lock())
        is False
    )

    observed = json.loads(result.read_text())
    assert observed["contents"]["untracked.txt"] == "untracked\n"
    assert "generated/output.txt" not in observed["contents"]


def test_deployment_gate_scans_current_files_from_the_package_directory(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    (tmp_path / ".gitignore").write_text(".claude/worktrees/\n")
    (tmp_path / "Dockerfile").write_text("FROM scratch\n")
    git(tmp_path, "add", ".")
    git(tmp_path, "commit", "-qm", "baseline")
    (tmp_path / "infra").mkdir()
    (tmp_path / "infra/Dockerfile").write_text("FROM scratch\n")
    worktree = tmp_path / ".claude/worktrees/x"
    worktree.mkdir(parents=True)
    (worktree / "Dockerfile").write_text("FROM scratch\n")
    tools = tmp_path.parent / f"{tmp_path.name}-tools"
    tools.mkdir()
    scanner = tools / "trivy"
    scanner.write_text(
        f"#!{sys.executable}\n"
        + """import json
import os
import sys
from pathlib import Path

target = Path(sys.argv[-1])
targets = sorted(str(path.relative_to(target)) for path in target.rglob('Dockerfile'))
print('time\\tINFO\\t[misconfig] Misconfiguration scanning is enabled', file=sys.stderr)
print(json.dumps({'SchemaVersion': 2, 'ArtifactType': 'filesystem', 'Results': [
    {'Class': 'config', 'Target': name, 'Type': 'dockerfile',
     'MisconfSummary': {'Successes': 1, 'Failures': 0}} for name in targets]}))
Path(os.environ['TRIVY_SCOPE_RESULT']).write_text(os.getcwd())
"""
    )
    scanner.chmod(0o755)
    monkeypatch.setenv("PATH", f"{tools}{os.pathsep}{os.environ['PATH']}")
    result = tools / "cwd"
    monkeypatch.setenv("TRIVY_SCOPE_RESULT", str(result))
    gate = {
        "name": "trivy-config",
        "role": "deployment",
        "command": ["trivy", "config", "--exit-code", "1", "--format", "json", "."],
        "report": {"type": "trivy", "path": "coverage/trivy.json", "stdout": True},
    }

    assert (
        runner.run_gate({"path": ".", "checks": []}, gate, 30, threading.Lock())
        is False
    )

    report = json.loads((tmp_path / "coverage/trivy.json").read_text())
    assert [item["Target"] for item in report["Results"]] == [
        "Dockerfile",
        "infra/Dockerfile",
    ]
    assert Path(result.read_text()).resolve() == tmp_path.resolve()


def test_current_files_requires_an_initialized_gitlink_before_aliases(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = repository(tmp_path)
    add_submodule(project, tmp_path)
    checkout = tmp_path / "checkout"
    git(tmp_path, "clone", "--quiet", str(project), str(checkout))
    result = tmp_path / "result.json"
    monkeypatch.setenv("GITLEAKS_SCOPE_RESULT", str(result))

    with pytest.raises(
        ValueError, match="submodule is uninitialized: skills/submodule"
    ):
        run_current_files(
            scan_command(scanner_script(tmp_path), monkeypatch),
            checkout,
            30,
            None,
            sys.stderr,
        )

    assert not result.exists()


def test_clean_checkout_requires_committed_skill_link_targets(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = repository(tmp_path)
    (project / ".gitignore").write_text(".agents/\nreports/\n")
    skill = project / ".agents/skills/example/SKILL.md"
    skill.parent.mkdir(parents=True)
    skill.write_text("# Required skill\n")
    alias = project / ".claude/skills/example"
    alias.parent.mkdir(parents=True)
    alias.symlink_to("../../.agents/skills/example", target_is_directory=True)
    git(project, "add", ".gitignore", ".claude")
    git(project, "commit", "-qm", "incomplete migration")
    checkout = tmp_path / "checkout"
    git(tmp_path, "clone", "--quiet", str(project), str(checkout))
    result = tmp_path / "result.json"
    monkeypatch.setenv("GITLEAKS_SCOPE_RESULT", str(result))
    command = scan_command(scanner_script(tmp_path), monkeypatch)

    with pytest.raises(ValueError, match="source is missing: .claude/skills/example"):
        run_current_files(command, checkout, 30, None, sys.stderr)
    assert not result.exists()

    git(project, "add", "--force", ".agents/skills/example")
    git(project, "commit", "-qm", "include required skill target")
    git(checkout, "pull", "--ff-only", "--quiet")
    assert run_current_files(command, checkout, 30, None, sys.stderr).returncode == 0
    assert (
        json.loads(result.read_text())["contents"][".claude/skills/example/SKILL.md"]
        == "# Required skill\n"
    )


def test_current_files_reject_external_symbolic_links_before_scanning(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = repository(tmp_path)
    outside = tmp_path / "outside.txt"
    outside.write_text("outside content\n")
    os.symlink(outside, project / "external.txt")
    git(project, "add", "external.txt")
    git(project, "commit", "-qm", "external link")
    result = tmp_path / "result.json"
    monkeypatch.setenv("GITLEAKS_SCOPE_RESULT", str(result))

    with pytest.raises(ValueError, match="escapes the repository"):
        run_current_files(
            scan_command(scanner_script(tmp_path), monkeypatch),
            project,
            30,
            None,
            sys.stderr,
        )

    assert not result.exists()


def test_current_files_rejects_an_in_repository_directory_symlink_cycle(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = repository(tmp_path)
    os.symlink(".", project / "loop")
    git(project, "add", "loop")
    git(project, "commit", "-qm", "directory link cycle")
    result = tmp_path / "result.json"
    monkeypatch.setenv("GITLEAKS_SCOPE_RESULT", str(result))

    with pytest.raises(ValueError, match="directory symlink cycle"):
        run_current_files(
            scan_command(scanner_script(tmp_path), monkeypatch),
            project,
            30,
            None,
            sys.stderr,
        )

    assert not result.exists()


def test_current_files_propagate_inventory_failure(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    folder = tmp_path / "not-a-repository"
    folder.mkdir()

    with pytest.raises(subprocess.CalledProcessError):
        run_current_files(
            scan_command(scanner_script(tmp_path), monkeypatch),
            folder,
            30,
            None,
            sys.stderr,
        )


def test_an_untracked_nested_repository_stops_the_scan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = repository(tmp_path)
    nested = project / "vendor" / "nested"
    nested.mkdir(parents=True)
    git(nested, "init", "-q")
    (nested / "secret.txt").write_text("not scanned\n")
    result = tmp_path / "result.json"
    monkeypatch.setenv("GITLEAKS_SCOPE_RESULT", str(result))

    with pytest.raises(
        ValueError, match="Scan source is not a tracked submodule: vendor/nested"
    ):
        run_current_files(
            scan_command(scanner_script(tmp_path), monkeypatch),
            project,
            30,
            None,
            sys.stderr,
        )

    assert not result.exists()


def test_current_files_preserve_scanner_failure(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = repository(tmp_path)
    result = tmp_path / "result.json"
    monkeypatch.setenv("GITLEAKS_SCOPE_RESULT", str(result))
    monkeypatch.setenv("GITLEAKS_SCOPE_EXIT", "7")

    completed = run_current_files(
        scan_command(scanner_script(tmp_path), monkeypatch),
        project,
        30,
        None,
        sys.stderr,
    )

    assert completed.returncode == 7
    assert result.exists()


def test_current_files_omits_a_normal_unstaged_tracked_deletion(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = repository(tmp_path)
    deleted = project / "deleted.txt"
    deleted.write_text("tracked before deletion\n")
    git(project, "add", "deleted.txt")
    git(project, "commit", "-qm", "tracked deletion input")
    deleted.unlink()
    assert "deleted.txt" not in scanned(tmp_path, project, monkeypatch)


def count_listings(monkeypatch: pytest.MonkeyPatch) -> list[Path]:
    listings: list[Path] = []
    real_run = subprocess.run

    def spy(
        command: list[str], *, cwd: Path, check: bool, capture_output: bool, text: bool
    ) -> subprocess.CompletedProcess[str]:
        if "ls-files" in command and "--stage" not in command:
            listings.append(cwd)
        return real_run(
            command, cwd=cwd, check=check, capture_output=capture_output, text=text
        )

    monkeypatch.setattr(gitleaks_scan.subprocess, "run", spy)
    return listings


def test_a_folder_reached_by_two_links_is_listed_once_and_copied_twice(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = repository(tmp_path)
    (project / "real").mkdir()
    (project / "real/data.txt").write_text("linked content\n")
    os.symlink("real", project / "first-link")
    os.symlink("real", project / "second-link")
    os.symlink("tracked.txt", project / "tracked-link")
    os.symlink("tracked.txt", project / "other-tracked-link")
    git(project, "add", ".")
    git(project, "commit", "-qm", "links")
    (project / "generated").mkdir()
    (project / "generated/secret.txt").write_text("local secret\n")
    os.symlink("generated/secret.txt", project / "ignored-target-link")
    listings = count_listings(monkeypatch)
    copy = tmp_path / "copy"
    gitleaks_scan.copy_scan_tree(project, copy)
    for folder in ("real", "first-link", "second-link"):
        assert (copy / folder / "data.txt").read_text() == "linked content\n"
    assert (copy / "tracked-link").read_text() == "committed\n"
    assert (copy / "other-tracked-link").read_text() == "committed\n"
    assert not (copy / "ignored-target-link").exists()
    assert listings.count(project.resolve()) == 2
    assert listings.count((project / "generated").resolve()) == 1
    assert len(listings) == 3


def copied_files(copy: Path) -> set[str]:
    return {str(path.relative_to(copy)) for path in copy.rglob("*") if path.is_file()}


def test_linked_folders_of_one_repository_share_one_listing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = repository(tmp_path)
    for name in ("one", "two", "three"):
        skill = project / f".agents/skills/{name}"
        skill.mkdir(parents=True)
        (skill / "SKILL.md").write_text(f"{name}\n")
        (skill / "nested").mkdir()
        (skill / "nested/more.txt").write_text(f"{name} more\n")
    git(project, "add", "-f", ".agents")
    (project / ".claude/skills").mkdir(parents=True)
    for name in ("one", "two", "three"):
        os.symlink(f"../../.agents/skills/{name}", project / f".claude/skills/{name}")
    (project / "generated").mkdir()
    (project / "generated/secret.txt").write_text("local secret\n")
    os.symlink("generated", project / "ignored-folder-link")
    git(project, "add", ".claude")
    git(project, "commit", "-qm", "links")
    (project / ".agents/skills/one/untracked.txt").write_text("fresh\n")
    listings = count_listings(monkeypatch)
    copy = tmp_path / "copy"
    gitleaks_scan.copy_scan_tree(project, copy)
    expected = {".gitignore", "tracked.txt"}
    for name in ("one", "two", "three"):
        for base in (".agents/skills", ".claude/skills"):
            expected |= {f"{base}/{name}/SKILL.md", f"{base}/{name}/nested/more.txt"}
    expected |= {
        ".agents/skills/one/untracked.txt",
        ".claude/skills/one/untracked.txt",
    }
    assert copied_files(copy) == expected
    assert listings == [project.resolve()]


def test_a_linked_submodule_keeps_its_own_listing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = repository(tmp_path)
    add_submodule(project, tmp_path)
    os.symlink("skills/submodule", project / "submodule-link")
    (project / "skills/submodule/inner").mkdir()
    (project / "skills/submodule/inner/file.txt").write_text("inner\n")
    os.symlink("inner", project / "skills/submodule/inner-link")
    git(project, "add", "submodule-link")
    git(project, "commit", "-qm", "link to a submodule")
    listings = count_listings(monkeypatch)
    copy = tmp_path / "copy"
    gitleaks_scan.copy_scan_tree(project, copy)
    submodule = (project / "skills/submodule").resolve()
    assert copied_files(copy) == {
        ".gitignore",
        ".gitmodules",
        "tracked.txt",
        "skills/submodule/submodule.txt",
        "skills/submodule/inner/file.txt",
        "skills/submodule/inner-link/file.txt",
        "submodule-link/submodule.txt",
        "submodule-link/inner/file.txt",
        "submodule-link/inner-link/file.txt",
    }
    assert listings.count(project.resolve()) == 1
    assert listings.count(submodule) == 1
    assert len(listings) == 2


def test_current_files_rejects_an_absolute_report_path_through_a_symlink(
    tmp_path: Path,
) -> None:
    project = repository(tmp_path)
    outside = tmp_path / "outside-reports"
    outside.mkdir()
    os.symlink(outside, project / "reports-link")

    with pytest.raises(ValueError, match="escapes the repository"):
        snapshot_command(
            [
                "gitleaks",
                "dir",
                ".",
                "--report-path",
                str(project / "reports-link/leaks.sarif"),
            ],
            project,
        )


@pytest.mark.parametrize(
    "command",
    [
        ["gitleaks", "dir", "/tmp", "--report-path", "reports/gitleaks.sarif"],
        ["gitleaks", "git", ".", "--report-path", "reports/gitleaks.sarif"],
    ],
)
def test_secrets_files_gate_rejects_scan_targets_outside_its_snapshot(
    tmp_path: Path, command: list[str]
) -> None:
    with pytest.raises(ValueError, match="native `gitleaks dir .`"):
        validate_gate(
            {
                "name": "secrets-files",
                "role": "secrets-files",
                "command": command,
                "report": {"type": "gitleaks", "path": "reports/gitleaks.sarif"},
            },
            tmp_path,
            set(),
        )


NARROWING = [
    ["-b", "baseline.json"],
    ["--baseline-path=baseline.json"],
    ["-i", "ignored"],
    ["--gitleaks-ignore-path", "ignored"],
    ["--enable-rule", "generic-api-key"],
    ["--enable-rule=generic-api-key"],
    ["--max-target-megabytes", "1"],
    ["--max-target-megabytes=1"],
    ["-c", "other.toml"],
    ["--config=other.toml"],
    ["-cother.toml"],
    ["--exit-code", "0"],
    ["--exit-code=0"],
    ["--pre-commit"],
    ["--staged"],
    ["--max-decode-depth=0"],
]
SCAN_FORMS = {
    "secrets-files": ["gitleaks", "dir", ".", "--report-path", "r.sarif"],
    "secrets-history": [
        "gitleaks",
        "git",
        ".",
        "--log-opts=--all",
        "--report-path",
        "r.sarif",
    ],
}


@pytest.mark.parametrize("role", SCAN_FORMS)
@pytest.mark.parametrize("flags", NARROWING)
def test_a_secret_scan_that_narrows_or_baselines_fails(
    tmp_path: Path, role: str, flags: list[str]
) -> None:
    """HE-NO-SWITCH-OFF: a baseline, an ignore path, a rule list, a size cap, a foreign config or an exit code of zero hides findings."""
    base = SCAN_FORMS[role]
    report = {"type": "gitleaks", "path": "r.sarif"}

    def checked(command: list[str]) -> None:
        validate_gate(
            {"name": role, "role": role, "command": command, "report": report},
            tmp_path,
            set(),
        )

    checked(base)
    checked([*base, "--config", ".gitleaks.toml"])
    checked([*base, "--redact=100", "--no-banner", "--report-format", "sarif"])
    with pytest.raises(ValueError, match=r"HE-NO-SWITCH-OFF.*secret scan"):
        checked([*base, *flags])


def test_a_history_gate_must_scan_every_commit(tmp_path: Path) -> None:
    """HE-NO-SWITCH-OFF: the history gate runs `gitleaks git .` over `--log-opts=--all`, never a narrower range."""
    report = {"type": "gitleaks", "path": "r.sarif"}
    forms = [
        ["gitleaks", "git", ".", "--report-path", "r.sarif"],
        ["gitleaks", "git", ".", "--log-opts=main..HEAD", "--report-path", "r.sarif"],
        ["gitleaks", "git", "/tmp", "--log-opts=--all", "--report-path", "r.sarif"],
        ["gitleaks", "dir", ".", "--log-opts=--all", "--report-path", "r.sarif"],
    ]
    for command in forms:
        with pytest.raises(ValueError, match="secrets-history requires"):
            validate_gate(
                {
                    "name": "h",
                    "role": "secrets-history",
                    "command": command,
                    "report": report,
                },
                tmp_path,
                set(),
            )


def test_history_scan_covers_only_commits_a_known_base_lacks(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """A based check must not rescan the whole history; an unknown base must."""
    base = git_output(repository, "rev-parse", "HEAD")
    full = ["gitleaks", "git", ".", "--log-opts=--all", "--report-path", "r.sarif"]
    scoped = gitleaks_scan.new_commits_command(full, repository, "HEAD")
    assert scoped == [
        *full[:3],
        f"--log-opts={base}..HEAD",
        *full[4:],
    ]
    assert base[:7] in capsys.readouterr().out
    pushable = [*full[:3], "--log-opts=--remotes --tags HEAD", *full[4:]]
    for unknown in (None, "0" * 40, "missing-reference", "--all"):
        assert gitleaks_scan.new_commits_command(full, repository, unknown) == pushable
    custom = [*full[:3], "--log-opts=main..HEAD"]
    assert gitleaks_scan.new_commits_command(custom, repository, "HEAD") == custom


def scanned_commits(repository: Path) -> list[str]:
    """The commits that a history scan with no known base reads."""
    full = ["gitleaks", "git", ".", "--log-opts=--all"]
    options = gitleaks_scan.new_commits_command(full, repository, None)[3]
    return git_output(
        repository, "log", "--format=%H", *options.removeprefix("--log-opts=").split()
    ).split()


def test_full_history_scan_skips_private_refs_and_keeps_detached_head(
    repository: Path,
) -> None:
    """Tool checkpoint refs hold other tasks' unpushed commits (issue 297)."""
    git_output(repository, "checkout", "-qb", "scratch")
    git_output(repository, "commit", "-q", "--allow-empty", "-m", "checkpoint")
    private = git_output(repository, "rev-parse", "HEAD")
    git_output(repository, "update-ref", "refs/checkpoints/task", private)
    git_output(repository, "checkout", "-q", "--detach", "HEAD~1")
    git_output(repository, "branch", "-qD", "scratch")
    git_output(repository, "commit", "-q", "--allow-empty", "-m", "detached")
    detached = git_output(repository, "rev-parse", "HEAD")
    scanned = scanned_commits(repository)
    assert detached in scanned
    assert private not in scanned


def test_the_history_scan_covers_remote_branches_and_tags(repository: Path) -> None:
    """CI fetches HEAD, the remote branches and every tag, so a commit that only a pushed tag reaches is scanned; a local-only branch is not."""
    git_output(repository, "checkout", "-qb", "scratch")
    git_output(repository, "commit", "-q", "--allow-empty", "-m", "local branch")
    branch_only = git_output(repository, "rev-parse", "HEAD")
    git_output(repository, "checkout", "-q", "--detach", "HEAD~1")
    git_output(repository, "commit", "-q", "--allow-empty", "-m", "tagged")
    git_output(repository, "tag", "local-only")
    tag_only = git_output(repository, "rev-parse", "HEAD")
    git_output(repository, "checkout", "-q", "--detach", "HEAD~1")
    git_output(repository, "commit", "-q", "--allow-empty", "-m", "on a remote")
    remote = git_output(repository, "rev-parse", "HEAD")
    git_output(repository, "update-ref", "refs/remotes/origin/main", remote)
    git_output(repository, "commit", "-q", "--allow-empty", "-m", "head")
    head = git_output(repository, "rev-parse", "HEAD")
    scanned = scanned_commits(repository)
    assert {head, remote} <= set(scanned)
    assert tag_only in scanned
    assert branch_only not in scanned


@pytest.mark.parametrize("visibility", ["PUBLIC", "PRIVATE"])
@pytest.mark.parametrize(
    "project",
    [
        None,
        "rules:\n  unpinned-uses:\n    disable: true\n",
        "rules:\n  self-hosted-runner:\n    disable: false\n",
    ],
)
def test_ci_security_gate_turns_off_only_audits_that_cannot_apply(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    project: str | None,
    visibility: str,
) -> None:
    """Issue 303: outside forks cannot run jobs on a private repository's own runners."""
    import yaml
    from gitleaks_scan import run_gate_command

    (tmp_path / "gh").write_text(f"#!/bin/sh\necho {visibility}\n")
    (tmp_path / "gh").chmod(0o755)
    monkeypatch.setenv("PATH", f"{tmp_path}{os.pathsep}{os.environ['PATH']}")
    if project:
        (tmp_path / ".github").mkdir()
        (tmp_path / ".github/zizmor.yml").write_text(project)
    show = [
        sys.executable,
        "-c",
        "import os; print(open(os.environ['ZIZMOR_CONFIG']).read())",
    ]
    with (tmp_path / "log").open("w+") as log:
        run_gate_command("ci-security", show, tmp_path, 30, log, log)
        log.seek(0)
        rules = yaml.safe_load(log.read())["rules"]
    assert rules["self-repository"] == {"disable": True}
    own = yaml.safe_load(project or "rules: {}")["rules"]
    off = {"disable": True} if visibility == "PRIVATE" else None
    assert rules.get("self-hosted-runner") == own.get("self-hosted-runner", off)
    assert rules.get("unpinned-uses") == own.get("unpinned-uses")


def test_a_timed_out_gate_leaves_no_process_behind(tmp_path: Path) -> None:
    from gitleaks_scan import run_gate_command

    pid_file = tmp_path / "child.pid"
    with (tmp_path / "log").open("w") as log, pytest.raises(subprocess.TimeoutExpired):
        run_gate_command("tests", spawner(pid_file), tmp_path, 2, log, log)
    assert gone(pid_file)


@pytest.mark.parametrize("role", SCAN_FORMS)
def test_the_project_config_passes_in_any_spelling_of_its_path(
    tmp_path: Path, role: str
) -> None:
    """HE-NO-SWITCH-OFF: `./.gitleaks.toml` and `--config=.gitleaks.toml` name the project config; another file does not."""
    base = SCAN_FORMS[role]
    report = {"type": "gitleaks", "path": "r.sarif"}

    def checked(extra: list[str]) -> None:
        validate_gate(
            {"name": role, "role": role, "command": [*base, *extra], "report": report},
            tmp_path,
            set(),
        )

    for extra in (
        ["--config", "./.gitleaks.toml"],
        ["--config=./.gitleaks.toml"],
        ["-c", "./.gitleaks.toml"],
        ["--config", "sub/../.gitleaks.toml"],
    ):
        checked(extra)
    for extra in (
        ["--config", "../.gitleaks.toml"],
        ["--config", "sub/.gitleaks.toml"],
        ["--config", "/tmp/.gitleaks.toml"],
    ):
        with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
            checked(extra)


def test_copy_scan_tree_hardlinks_regular_files_copies_symlinks_and_falls_back_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import errno

    project = repository(tmp_path)
    (project / "second.txt").write_text("second\n")
    (project / "alias.txt").symlink_to("tracked.txt")
    git(project, "add", "second.txt", "alias.txt")
    git(project, "commit", "-qm", "add regular and symlink")

    snap = tmp_path / "snap-same-fs"
    snap.mkdir()
    cache = gitleaks_scan.ScanCache()
    gitleaks_scan.copy_scan_tree(project, snap, cache=cache)
    assert cache.linkable is True
    assert (snap / "tracked.txt").stat().st_ino == (
        project / "tracked.txt"
    ).stat().st_ino
    assert (snap / "second.txt").stat().st_ino == (project / "second.txt").stat().st_ino
    assert not (snap / "alias.txt").is_symlink()
    assert (snap / "alias.txt").stat().st_ino != (project / "tracked.txt").stat().st_ino
    assert (snap / "alias.txt").read_text() == "committed\n"

    attempts = 0

    def cross_fs(_src: object, _dst: object) -> None:
        nonlocal attempts
        attempts += 1
        raise OSError(errno.EXDEV, "Cross-device link")

    monkeypatch.setattr(gitleaks_scan.os, "link", cross_fs)
    snap2 = tmp_path / "snap-cross-fs"
    snap2.mkdir()
    cache2 = gitleaks_scan.ScanCache()
    gitleaks_scan.copy_scan_tree(project, snap2, cache=cache2)
    assert cache2.linkable is False
    assert attempts == 1
    assert (snap2 / "tracked.txt").read_text() == "committed\n"
    assert (snap2 / "second.txt").read_text() == "second\n"
