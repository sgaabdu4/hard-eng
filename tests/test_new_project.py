"""`setup.sh --new STACK`: official scaffold, Hard Eng starter files, exact pins, one commit."""

import json
import os
import shutil
import subprocess
import tomllib
from collections.abc import Callable, Mapping
from pathlib import Path

import doc_checks
import pytest
from conftest import git
from tool_setup import RELEASE_AGE_SECONDS

import new_project

FIXTURE_BUN = "/fixture/bin/bun"
UPGRADE = [FIXTURE_BUN, "update", "--latest", "--exact"]
WEB_SCAFFOLD_FILES = {
    "vite": {"package.json": "{}", ".oxlintrc.json": ""},
    "nextjs": {"package.json": "{}"},
    "opennext": {"package.json": "{}", "eslint.config.mjs": ""},
}


def fixture_bun_launcher(_root: Path) -> tuple[str, str]:
    return FIXTURE_BUN, "1.4.3"


def test_new_project_refuses_a_repository_that_holds_files(tmp_path: Path) -> None:
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    (tmp_path / "notes.txt").write_text("keep\n")
    with pytest.raises(
        ValueError,
        match=r"or one with only plain README, license and ignore files \(no links\); it holds notes.txt",
    ):
        new_project.create(tmp_path, "vite")
    assert sorted(path.name for path in tmp_path.iterdir()) == [".git", "notes.txt"]


def test_new_project_refuses_a_linked_ignore_file(tmp_path: Path) -> None:
    root, outside = tmp_path / "repository", tmp_path / "shared-ignore"
    subprocess.run(["git", "init", "-q", str(root)], check=True)
    outside.write_text("secret.env\n")
    (root / ".gitignore").symlink_to(outside)
    with pytest.raises(ValueError, match="needs an empty repository"):
        new_project.create(root, "vite")
    assert outside.read_text() == "secret.env\n"
    assert (root / ".gitignore").is_symlink()


def test_new_project_refuses_a_folder_inside_another_repository(
    tmp_path: Path,
) -> None:
    """`git add --all` there would commit the parent repository's unrelated work."""
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    child = tmp_path / "apps/web"
    child.mkdir(parents=True)
    with pytest.raises(ValueError, match="Git repository root"):
        new_project.create(child, "vite")
    assert list(child.iterdir()) == []


def test_vite_starter_replaces_oxlint_and_pins_after_the_scaffold(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    scaffold = {
        "scripts": {"build": "tsc -b && vite build", "lint": "oxlint"},
        "devDependencies": {"oxlint": "^1.81.0", "vite": "^8.3.0"},
    }
    ran: list[list[str]] = []
    (tmp_path / ".gitignore").write_text("bunfig.toml\n")

    def run(
        root: Path, command: list[str], *, env: Mapping[str, str] | None = None
    ) -> None:
        ran.append(command)
        if len(command) > 1 and Path(command[1]).name == "create-vite":
            (tmp_path / "package.json").write_text(json.dumps(scaffold))
            (tmp_path / ".oxlintrc.json").write_text("{}")
        elif command[0] == "git":
            identity = ["-c", "user.name=Fixture", "-c", "user.email=f@example.test"]
            subprocess.run(["git", *identity, *command[1:]], cwd=root, check=True)

    monkeypatch.setattr(new_project, "run", run)
    monkeypatch.setattr(new_project, "bun_launcher", fixture_bun_launcher)
    new_project.create(tmp_path, "vite")
    manifest = json.loads((tmp_path / "package.json").read_text())
    assert "lint" not in manifest["scripts"]
    assert manifest["scripts"]["build"] == "tsc -b && vite build"
    assert {"test:coverage", "test:performance"} <= set(manifest["scripts"])
    assert "lint:boundaries" not in manifest["scripts"]
    assert "oxlint" not in manifest["devDependencies"]
    assert manifest["devDependencies"]["@types/bun"] == "latest"
    assert manifest["devDependencies"]["fallow"] == "latest"
    assert not (tmp_path / ".oxlintrc.json").exists()
    assert (tmp_path / "tests/app.test.tsx").is_file()
    assert UPGRADE in ran
    config = tomllib.loads(git(tmp_path, "show", "HEAD:bunfig.toml"))
    assert config["install"]["minimumReleaseAge"] == RELEASE_AGE_SECONDS
    status = subprocess.run(
        ["git", "status", "--porcelain"],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=True,
    )
    assert status.stdout == ""


def test_flutter_pins_each_any_constraint_to_the_resolved_version() -> None:
    pubspec = (
        "environment:\n  sdk: ^3.13.4\n"
        "dependencies:\n  flutter:\n    sdk: flutter\n  flutter_riverpod: any\n"
        "dev_dependencies:\n  build_runner: any\n"
    )
    lock = {
        "packages": {
            "flutter_riverpod": {"version": "3.4.3"},
            "build_runner": {"version": "2.16.2"},
        }
    }
    pinned = new_project.pinned_pubspec(pubspec, lock)
    assert "  flutter_riverpod: 3.4.3\n" in pinned
    assert "  build_runner: 2.16.2\n" in pinned
    assert "  sdk: ^3.13.4\n" in pinned
    assert ": any" not in pinned


def created(
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    stack: str,
    files: dict[str, str],
    existing: Mapping[str, str | bytes] | None = None,
    inside: Callable[[Path, Mapping[str, str] | None], None] | None = None,
    *,
    launcher: Callable[[Path], tuple[str, str]] = fixture_bun_launcher,
    before_install: Callable[[Path, list[str], Mapping[str, str] | None], None]
    | None = None,
) -> list[list[str]]:
    """Create the stack with a fake scaffold that writes these files; the commands run."""
    subprocess.run(["git", "init", "-q", str(root)], check=True)
    for name, text in (existing or {}).items():
        (root / name).write_bytes(text if isinstance(text, bytes) else text.encode())
    ran: list[list[str]] = []
    monkeypatch.setattr(new_project, "bun_launcher", launcher)

    def run(
        target: Path, command: list[str], *, env: Mapping[str, str] | None = None
    ) -> None:
        ran.append(command)
        if before_install is not None and (
            command[1:2] == ["install"] or command[1:] == UPGRADE[1:]
        ):
            before_install(target, command, env)
        scaffold = new_project.WEB_SCAFFOLDS.get(stack)
        workspace = target
        if scaffold is None:
            if command != new_project.SCAFFOLDS[stack]:
                return
        else:
            name = scaffold[0].rsplit("@", 1)[0]
            if len(command) < 2 or Path(command[1]).name != name:
                return
            workspace = Path(command[1]).parents[2]
        assert target == root
        if inside is not None:
            inside(workspace, env)
        for name, text in files.items():
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text(text)

    monkeypatch.setattr(new_project, "run", run)
    new_project.create(root, stack)
    return ran


@pytest.mark.parametrize("stack", WEB_SCAFFOLD_FILES)
def test_web_scaffold_reads_the_release_age_before_installing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, stack: str
) -> None:
    profile = tmp_path.parent / f"{tmp_path.name}-profile"
    profile.mkdir()
    global_config = profile / ".bunfig.toml"
    original = "[install]\nminimumReleaseAge = 604800\n"
    global_config.write_text(original)
    monkeypatch.setenv("XDG_CONFIG_HOME", str(profile))
    monkeypatch.setenv("npm_config_user_agent", "npm/11.0.0")
    fake_bun = profile / "bun"
    fake_bun.write_text('#!/bin/sh\nprintf "%s\\n" "$@"\n')
    fake_bun.chmod(0o755)

    def launcher(_root: Path) -> tuple[str, str]:
        return str(fake_bun), "1.4.3"

    def bootstrap(
        target: Path, command: list[str], env: Mapping[str, str] | None
    ) -> None:
        assert target == tmp_path
        inherited = env is None
        assert inherited
        config_path = target / "bunfig.toml"
        assert command[0] == str(fake_bun)
        if command[1:] != UPGRADE[1:]:
            workspace = Path(command[2].removeprefix("--cwd="))
            assert workspace != tmp_path and workspace.is_absolute()
            config_path = workspace / "bunfig.toml"
            assert command[3] == f"--config={config_path}"
        config = tomllib.loads(config_path.read_text())
        assert config["install"]["minimumReleaseAge"] == RELEASE_AGE_SECONDS

    def install(workspace: Path, env: Mapping[str, str] | None) -> None:
        assert not (tmp_path / "bunfig.toml").exists()
        config = workspace / "bunfig.toml"
        assert tomllib.loads(config.read_text())["install"]["minimumReleaseAge"] == (
            RELEASE_AGE_SECONDS
        )
        if stack == "nextjs":
            inherited = env is None
            assert inherited
            return
        assert env is not None
        assert env["XDG_CONFIG_HOME"] == str(profile)
        assert env["npm_config_user_agent"] == "bun/1.4.3"
        if stack == "opennext":
            for action in ("install", "add"):
                started = subprocess.check_output(
                    ["bun", action], cwd=tmp_path, env=dict(env), text=True
                )
                assert started.splitlines() == [action, f"--config={config}"]
        else:
            assert env["PATH"] == os.environ["PATH"]

    ran = created(
        tmp_path,
        monkeypatch,
        stack,
        WEB_SCAFFOLD_FILES[stack],
        inside=install,
        launcher=launcher,
        before_install=bootstrap,
    )
    assert ran[0][:2] == [str(fake_bun), "install"]
    scaffold = ran[1]
    if stack == "opennext":
        assert Path(scaffold[0]).name == "bun"
        assert scaffold[1:] == ["--version"]
        scaffold = ran[2]
    assert scaffold[0] == str(fake_bun)
    assert scaffold[2] == "."
    assert global_config.read_text() == original


@pytest.mark.parametrize("reported", ["1.3.0", "1.4.0-canary.1", "1.4.0-1"])
def test_bun_launcher_keeps_the_symlink(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, reported: str
) -> None:
    tools, project = tmp_path / "tools", tmp_path / "project"
    tools.mkdir()
    project.mkdir()
    target = tools / "tool-manager"
    target.write_text(f'#!/bin/sh\nprintf "%s\\n" "{reported}"\n')
    target.chmod(0o755)
    launcher = tools / "bun"
    launcher.symlink_to(target)
    monkeypatch.chdir(tmp_path)
    monkeypatch.setenv("PATH", "../tools")

    actual, version = new_project.bun_launcher(project)
    assert Path(os.path.normpath(actual)) == launcher
    assert version == reported


def test_web_setup_reports_missing_bun(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("PATH", str(tmp_path))
    with pytest.raises(
        FileNotFoundError, match=r"Bun was not found on PATH.*Bun 1\.3\.0 or later"
    ):
        new_project.bun_launcher(tmp_path)


@pytest.mark.parametrize("reported", ["1.2.23", "1.3.0-canary.1", "1.3.0-1"])
def test_web_scaffold_rejects_bun_without_release_age(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, reported: str
) -> None:
    launcher = tmp_path / "bun"
    launcher.write_text(f'#!/bin/sh\nprintf "%s\\n" "{reported}"\n')
    launcher.chmod(0o755)
    monkeypatch.setenv("PATH", str(tmp_path), prepend=os.pathsep)

    def forbid_install(_root: Path, command: list[str]) -> None:
        pytest.fail(f"Started {command[1]} with Bun {reported}")

    monkeypatch.setattr(new_project, "run", forbid_install)
    with pytest.raises(ValueError, match=r"Bun 1\.3\.0 or later"):
        new_project.scaffold_web(tmp_path, new_project.WEB_SCAFFOLDS["nextjs"])


def test_opennext_rejects_a_nonexecutable_bun_shim(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def run(
        _root: Path, command: list[str], *, env: Mapping[str, str] | None = None
    ) -> None:
        if command[1:] == ["--version"]:
            assert Path(command[0]).name == "bun"
            raise PermissionError("execution denied")
        assert command[1] == "install", "Started OpenNext without its Bun shim"

    monkeypatch.setattr(new_project, "run", run)
    monkeypatch.setattr(new_project, "bun_launcher", fixture_bun_launcher)
    with pytest.raises(PermissionError, match="executable temporary directory"):
        new_project.scaffold_web(tmp_path, new_project.WEB_SCAFFOLDS["opennext"])


@pytest.mark.parametrize("stack", ("nextjs", "opennext"))
def test_new_web_project_keeps_the_release_age(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, stack: str
) -> None:
    created(tmp_path, monkeypatch, stack, WEB_SCAFFOLD_FILES[stack])
    config = tomllib.loads((tmp_path / "bunfig.toml").read_text())
    assert config["install"]["minimumReleaseAge"] == RELEASE_AGE_SECONDS


def test_opennext_upgrades_next_like_every_other_package(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A held-back Next.js release would fail the freshness check on day one."""
    manifest = json.dumps({"dependencies": {"next": "16.4.1"}})
    files = {"package.json": manifest, "eslint.config.mjs": "export default [];\n"}
    ran = created(tmp_path, monkeypatch, "opennext", files)
    upgrade = ran.index(UPGRADE)
    assert ran[upgrade + 1] == ["bun", "run", "cf-typegen"]
    assert not (tmp_path / "eslint.config.mjs").exists()


def test_nextjs_moves_the_scaffold_to_the_installed_biome(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Biome 2.6 rejected the scaffold's older config, Markdown and untitled images."""
    image = '<svg viewBox="0 0 1 1"><path/></svg>'
    files = {"package.json": "{}", "biome.json": "{}", "public/next.svg": image}
    ran = created(tmp_path, monkeypatch, "nextjs", files)
    upgrade = ran.index(UPGRADE)
    assert ran[upgrade + 1 : upgrade + 3] == [
        [FIXTURE_BUN, "x", "biome", "migrate", "--write"],
        [FIXTURE_BUN, "x", "biome", "format", "--write", "."],
    ]
    assert (tmp_path / "public/next.svg").read_text() == (
        '<svg viewBox="0 0 1 1"><title>next</title><path/></svg>'
    )


def test_new_project_keeps_a_readme_license_and_ignore_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    existing = {
        "README.md": "# Acme Shop\n",
        "LICENSE": "MIT\n",
        ".gitignore": "node_modules\nsecret.env\n",
    }
    files = {
        "package.json": "{}",
        ".oxlintrc.json": "{}",
        "README.md": "# scaffold\n",
        ".gitignore": "node_modules\ndist\n",
    }
    created(tmp_path, monkeypatch, "vite", files, existing)
    assert (tmp_path / "README.md").read_text() == "# Acme Shop\n"
    assert (tmp_path / "LICENSE").read_text() == "MIT\n"
    assert (tmp_path / ".gitignore").read_text() == "node_modules\ndist\nsecret.env\n"
    assert (tmp_path / "package.json").exists()


def starter_readme() -> str:
    lines = [
        line
        for line, name in doc_checks.starter_data()[0].items()
        if name == "create-vite"
    ]
    return "# scaffold\n" + "".join(f"{line}\n" for line in lines[:3])


def test_a_new_project_made_from_a_starter_keeps_no_starter_readme(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-LIVING-DOCS: the starter README of a new project would fail its first check, so the project keeps none; a README of the user's, or one with no starter lines, stays."""
    files = {"package.json": "{}", ".oxlintrc.json": "", "README.md": starter_readme()}
    created(tmp_path / "bare", monkeypatch, "vite", files)
    assert not (tmp_path / "bare/README.md").exists()
    committed = git(tmp_path / "bare", "ls-files")
    assert "README.md" not in committed.splitlines()
    existing = {"README.md": "# Acme Shop\n"}
    created(tmp_path / "own", monkeypatch, "vite", files, existing)
    assert (tmp_path / "own/README.md").read_text() == "# Acme Shop\n"
    plain = {**files, "README.md": "# scaffold\n"}
    created(tmp_path / "plain", monkeypatch, "vite", plain)
    assert (tmp_path / "plain/README.md").read_text() == "# scaffold\n"


def test_a_project_with_a_readme_of_another_extension_keeps_it_and_no_starter_readme(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-LIVING-DOCS: a project that already has a README file of any extension keeps it, and the README that the starter wrote is removed, so the first check has no starter text."""
    files = {"package.json": "{}", ".oxlintrc.json": "", "README.md": starter_readme()}
    created(tmp_path, monkeypatch, "vite", files, {"README.rst": "Acme Shop\n"})
    assert (tmp_path / "README.rst").read_text() == "Acme Shop\n"
    assert not (tmp_path / "README.md").exists()
    assert "README.md" not in git(tmp_path, "ls-files").splitlines()


def test_kept_files_wait_in_the_git_folder_during_the_scaffold(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    waiting: list[list[str]] = []

    def look(_target: Path, _env: Mapping[str, str] | None) -> None:
        folder = tmp_path / ".git" / new_project.ASIDE
        waiting.append(sorted(path.name for path in folder.iterdir()))

    created(
        tmp_path,
        monkeypatch,
        "vite",
        {"package.json": "{}", ".oxlintrc.json": ""},
        {"README.md": "mine"},
        look,
    )
    assert waiting == [["README.md"]]
    assert not (tmp_path / ".git" / new_project.ASIDE).exists()


def test_an_error_while_putting_files_back_leaves_the_rest_waiting(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    move = shutil.move

    def failing(source: Path, destination: Path) -> object:
        if (
            Path(source).name == "README.md"
            and Path(destination) == tmp_path / "README.md"
        ):
            raise OSError("disk full")
        return move(source, destination)

    existing: dict[str, str | bytes] = {"README.md": "mine", "LICENSE": "MIT\n"}
    files = {"package.json": "{}", ".oxlintrc.json": ""}
    monkeypatch.setattr(shutil, "move", failing)
    with pytest.raises(OSError, match="disk full"):
        created(tmp_path, monkeypatch, "vite", files, existing)
    waiting = tmp_path / ".git" / new_project.ASIDE
    assert (waiting / "README.md").read_text() == "mine"


def test_an_earlier_stopped_run_gets_its_files_back_first(tmp_path: Path) -> None:
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    waiting = tmp_path / ".git" / new_project.ASIDE
    waiting.mkdir()
    (waiting / "README.md").write_text("mine")
    (tmp_path / "scaffold-leftover.txt").write_text("x")
    with pytest.raises(ValueError, match="needs an empty repository"):
        new_project.create(tmp_path, "vite")
    assert (tmp_path / "README.md").read_text() == "mine"
    assert not waiting.exists()


def test_a_stopped_run_never_replaces_a_file_the_repository_now_holds(
    tmp_path: Path,
) -> None:
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    waiting = tmp_path / ".git" / new_project.ASIDE
    waiting.mkdir()
    (waiting / "README.md").write_text("old")
    (waiting / "LICENSE").write_text("MIT\n")
    (tmp_path / "README.md").write_text("new")
    with pytest.raises(ValueError, match=r"README\.md.*remove the other"):
        new_project.create(tmp_path, "vite")
    assert (tmp_path / "README.md").read_text() == "new"
    assert (waiting / "README.md").read_text() == "old"
    assert (tmp_path / "LICENSE").read_text() == "MIT\n"
    assert not (waiting / "LICENSE").exists()


def test_a_kept_ignore_file_with_odd_bytes_keeps_them(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = {"package.json": "{}", ".oxlintrc.json": "", ".gitignore": "dist\n"}
    created(tmp_path, monkeypatch, "vite", files, {".gitignore": b"caf\xe9\n"})
    assert (tmp_path / ".gitignore").read_bytes() == b"dist\ncaf\xe9\n"


def test_nextjs_scaffold_installs_nothing_before_the_age_filter(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    ran = created(tmp_path, monkeypatch, "nextjs", {"package.json": "{}"})
    assert Path(ran[1][1]).name == "create-next-app"
    assert "--skip-install" in ran[1]
    assert ran[2] == UPGRADE


def test_opennext_replaces_the_vulnerable_glob_its_minifier_pins() -> None:
    """@node-minify/core pins glob 10.3.3 (GHSA-5j98-mcp5-4vw2); it only calls globSync."""
    starter = new_project.SOURCE / ".agents/starters/opennext/package.json"
    assert json.loads(starter.read_text())["overrides"]["glob"] == ">=10.5.0"


def test_opennext_replaces_the_vulnerable_undici_miniflare_pins() -> None:
    """Miniflare pins undici 7.29.1 (GHSA-4qv8-2p9j-2685); dotenvx keeps its own undici 6."""
    starter = new_project.SOURCE / ".agents/starters/opennext/package.json"
    overrides = json.loads(starter.read_text())["overrides"]
    assert overrides["miniflare"]["undici"] == "^7.30.1"


def test_opennext_replaces_the_vulnerable_ws_miniflare_pins() -> None:
    """Miniflare pins ws 8.21.0 (GHSA-37g9-w4hg-h9qr); 8.23.0 has the fix."""
    starter = new_project.SOURCE / ".agents/starters/opennext/package.json"
    overrides = json.loads(starter.read_text())["overrides"]
    assert overrides["miniflare"] == {"undici": "^7.30.1", "ws": "^8.23.0"}


def test_opennext_replaces_the_vulnerable_terser_its_minifier_pins() -> None:
    """@node-minify/terser 10.5.0 pins terser 5.46.0 (GHSA-6jpm-p5cq-9q44); 5.51.3 has the fix."""
    starter = new_project.SOURCE / ".agents/starters/opennext/package.json"
    assert json.loads(starter.read_text())["overrides"]["terser"] == "^5.51.3"


def test_python_locks_the_scaffold_and_adds_tested_starter_code(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A new Python project starts with tests and a performance suite, so its first check passes."""
    ran = created(tmp_path, monkeypatch, "python", {"main.py": "print('hi')\n"})
    assert "--no-package" in ran[0]
    assert ran[2] == ["uv", "lock", "--quiet"]
    assert (tmp_path / "tests/test_main.py").is_file()
    assert (tmp_path / "tests/performance/test_greeting_performance.py").is_file()
    assert "def greeting" in (tmp_path / "main.py").read_text()


def test_python_declares_pytest_for_the_types_gate(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    ran = created(tmp_path, monkeypatch, "python", {"main.py": "print('hi')\n"})
    declared = ["uv", "add", "--quiet", "--dev", "--bounds", "exact", "--no-sync"]
    assert ran[1] == [*declared, "pytest"]
    assert ran.index(["uv", "lock", "--quiet"]) > 1


def test_the_python_starter_test_calls_main_directly() -> None:
    starter = new_project.SOURCE / ".agents/starters/python/tests/test_main.py"
    text = starter.read_text()
    assert "main.main()" in text
    assert "runpy" not in text
    assert "run_module" not in text
    assert "__main__" not in text


def test_the_flutter_scaffold_loses_the_template_comment_of_its_runner_tests(
    tmp_path: Path,
) -> None:
    """HE-COMMENT-LINES refuses the 3-line comment that `flutter create` writes into each runner test."""
    template = (
        "import Flutter\nimport Testing\n\nstruct RunnerTests {\n\n  func testExample() {\n"
        "    // If you add code to the Runner application, consider adding tests here.\n"
        "    // See https://developer.apple.com/xcode/swift-testing/ for more information about using\n"
        "    // Swift Testing.\n  }\n\n}\n"
    )
    for platform in ("ios", "macos"):
        path = tmp_path / platform / "RunnerTests/RunnerTests.swift"
        path.parent.mkdir(parents=True)
        path.write_text(template)
    new_project.drop_template_comments(tmp_path)
    for platform in ("ios", "macos"):
        path = tmp_path / platform / "RunnerTests/RunnerTests.swift"
        assert path.read_text() == template.replace(
            "".join(
                line for line in template.splitlines(keepends=True) if "//" in line
            ),
            "",
        )
        assert "//" not in path.read_text()


def test_a_new_vite_project_meets_the_whole_project_ui_rule_once_ui_paths_are_set(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-UI-SOURCE: the scaffold's screen styles hold typed colours; the starter's own screen replaces them, so only the project's own design record is still asked for."""
    import ui_whole
    import whole_project

    files = {
        "package.json": "{}",
        ".oxlintrc.json": "{}",
        "src/App.css": ".counter {\n  color: #aa3bff;\n  padding: 5px 10px;\n}\n",
        "src/index.css": ":root {\n  --text: #6b6375;\n}\nh1 {\n  font-size: 56px;\n}\n",
        "src/assets/react.svg": "<svg/>\n",
        "public/icons.svg": "<svg/>\n",
        "index.html": '<!doctype html>\n<html lang="en">\n  <body>\n    <div id="root"></div>\n'
        '    <script type="module" src="/src/main.tsx"></script>\n  </body>\n</html>\n',
    }
    created(tmp_path, monkeypatch, "vite", files)
    texts = whole_project.text_files(tmp_path, whole_project.listed_names(tmp_path))
    found = ui_whole.ui_findings_whole(tmp_path, texts, ["src/**"], ["src/ui/**"])
    assert found == [
        "UI-LIBRARY.md is missing. Run `python3 .hooks/hard-eng.py ui-library --write`",
        "DESIGN.md is missing; add it with the front matter of the design tokens",
    ]
    for name in ("src/App.css", "src/index.css", "src/assets/react.svg"):
        assert not (tmp_path / name).exists()
    assert "src/ui/button.tsx" in texts


FLUTTER_ENTRY = (
    "<!DOCTYPE html>\n<html>\n<head>\n  <title>app</title>\n</head>\n<body>\n"
    '  <!--\n    You can customize the "flutter_bootstrap.js" script.\n  -->\n'
    '  <script src="flutter_bootstrap.js" async></script>\n</body>\n</html>\n'
)


def test_a_new_flutter_web_entry_shows_the_starter_screen_before_the_code_runs(
    tmp_path: Path,
) -> None:
    """HE-UI-SOURCE early shell: `flutter create` writes a web entry with an empty body; the starter adds its screen and removes it on Flutter's first frame."""
    from ui_whole import shell_entry_findings

    (tmp_path / "web").mkdir()
    (tmp_path / "web/index.html").write_text(FLUTTER_ENTRY)
    assert shell_entry_findings({"web/index.html": FLUTTER_ENTRY}) != []
    new_project.add_early_shell(tmp_path, "flutter")
    text = (tmp_path / "web/index.html").read_text()
    assert shell_entry_findings({"web/index.html": text}) == []
    assert "flutter-first-frame" in text
    assert text.index("data-early-shell") < text.index(new_project.FLUTTER_BOOT)
