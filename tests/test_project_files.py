"""A project file that does not parse is named with its format and the parser's own reason."""

import json
import shutil
import subprocess
import sys
import threading
import tomllib
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import project_files
import pytest
import yaml
from conftest import SOURCE, gate, init, product_docs

PARSERS: dict[str, Callable[[str], object]] = {
    "JSON": json.loads,
    "TOML": tomllib.loads,
    "YAML": yaml.safe_load,
}
DART_PUBSPEC = 'name: fixture\nenvironment:\n  sdk: ">=3.0.0 <4.0.0"\n'
PYTHON_PROJECT = (
    '[project]\nname = "x"\nversion = "0.1.0"\nrequires-python = ">=3.12"\n'
)
JAVASCRIPT_MANIFEST = '{"name":"x","scripts":{"test:coverage":"node t.js","test:performance":"node p.js"}}'


def hooks_project(tmp_path: Path, completed_plan: str) -> Path:
    project = tmp_path / "project"
    init(project)
    documents = product_docs()
    for name, text in {"PLAN.md": completed_plan, **documents}.items():
        (project / name).write_text(text)
    shutil.copytree(
        SOURCE / ".hooks",
        project / ".hooks",
        ignore=shutil.ignore_patterns("__pycache__"),
    )
    return project


def entry(project: Path, *arguments: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(project / ".hooks/hard-eng.py"), *arguments],
        cwd=project,
        input="{}",
        capture_output=True,
        text=True,
        check=False,
    )


def reason(kind: str, text: str) -> str:
    with pytest.raises(Exception, match=".") as caught:
        PARSERS[kind](text)
    error = caught.value
    return str(getattr(error, "problem", None) or str(error).splitlines()[0])


def printed(result: subprocess.CompletedProcess[str]) -> str:
    """The one line a failed command prints, with no traceback."""
    assert result.returncode == 1
    assert "Traceback" not in result.stderr
    (line,) = result.stderr.splitlines()
    return line


def install(project: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(SOURCE / "setup.py"), str(project)],
        capture_output=True,
        text=True,
        check=False,
    )


def named(name: str, kind: str, text: str) -> str:
    return f"{name} is not valid {kind}: {reason(kind, text)}"


def gated_project(installer: ModuleType, project: Path, files: dict[str, str]) -> None:
    for name, content in files.items():
        (project / name).parent.mkdir(parents=True, exist_ok=True)
        (project / name).write_text(content)
    config = installer.gate_config(project)
    for package in config["packages"]:
        package["depends_on"] = []
        package["performance_exception"] = "Reviewed fixture: no product workload."
    (project / "hard-eng.gates.json").write_text(json.dumps(config))


def test_a_gates_file_that_does_not_parse_is_named(
    tmp_path: Path, completed_plan: str
) -> None:
    project = hooks_project(tmp_path, completed_plan)
    text = '{\n "packages": []\n "shared": []}'
    (project / "hard-eng.gates.json").write_text(text)
    assert printed(entry(project, "check")) == "Hard Eng: " + named(
        "hard-eng.gates.json", "JSON", text
    )


def test_a_package_manifest_that_does_not_parse_is_named(
    installer: ModuleType, tmp_path: Path, completed_plan: str
) -> None:
    project = hooks_project(tmp_path, completed_plan)
    files = {"bun.lock": "", "uv.lock": ""}
    for package in ("web", "admin"):
        files |= {
            f"{package}/package.json": JAVASCRIPT_MANIFEST,
            f"{package}/bun.lock": "",
            f"{package}/src/app.js": "// fixture\n",
        }
    gated_project(installer, project, files)
    text = '{"name": "x",\n "scripts": {"a": 1 "b": 2}}'
    (project / "admin/package.json").write_text(text)
    assert printed(entry(project, "check")) == "Hard Eng: " + named(
        "admin/package.json", "JSON", text
    )


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ('{"version": 1,\n "gates": {}', None),
        ('["version", 1]', "hard-eng.debt.json must hold version 1"),
    ],
)
def test_a_debt_file_that_does_not_parse_or_holds_a_list_is_named(
    tmp_path: Path, completed_plan: str, text: str, expected: str | None
) -> None:
    project = hooks_project(tmp_path, completed_plan)
    (project / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [], "shared": [gate("ok", "pass", role="custom")]})
    )
    (project / "hard-eng.debt.json").write_text(text)
    line = printed(entry(project, "check"))
    assert line.startswith(
        "Hard Eng: " + (expected or named("hard-eng.debt.json", "JSON", text))
    )


def test_a_pubspec_that_does_not_parse_is_named_without_a_traceback(
    installer: ModuleType, tmp_path: Path, completed_plan: str
) -> None:
    project = hooks_project(tmp_path, completed_plan)
    files = {"pubspec.yaml": DART_PUBSPEC, "lib/app.dart": "// fixture\n"}
    gated_project(installer, project, files | {"bun.lock": "", "uv.lock": ""})
    text = "name: [fixture\n"
    (project / "pubspec.yaml").write_text(text)
    expected = f"pubspec.yaml is not valid YAML: {reason('YAML', text)}"
    assert expected in printed(entry(project, "check"))
    started = entry(project, "session", "claude")
    assert started.returncode == 0
    assert "Traceback" not in started.stderr
    assert expected in json.loads(started.stdout)["systemMessage"]


@pytest.mark.parametrize(
    ("name", "kind", "text"),
    [
        (".claude/settings.json", "JSON", '{"outputStyle": "Plain STE",}'),
        (".codex/config.toml", "TOML", "[features\n"),
        ("l10n.yaml", "YAML", "arb-dir: [lib/l10n\n"),
    ],
)
def test_setup_names_a_project_file_that_does_not_parse(
    tmp_path: Path, name: str, kind: str, text: str
) -> None:
    project = tmp_path / "project"
    subprocess.run(["git", "init", "-q", str(project)], check=True)
    (project / "bun.lock").write_text('{"lockfileVersion": 1}\n')
    if kind == "YAML":
        (project / "pubspec.yaml").write_text(DART_PUBSPEC)
        (project / "lib").mkdir()
        (project / "lib/app.dart").write_text("// fixture\n")
        (project / "uv.lock").touch()
    else:
        (project / "package.json").write_text('{"private":true}')
    (project / name).parent.mkdir(exist_ok=True)
    (project / name).write_text(text)
    assert printed(install(project)).startswith(named(name, kind, text))


def test_a_setup_rerun_names_a_python_project_file_that_does_not_parse(
    installer: ModuleType, tmp_path: Path, completed_plan: str
) -> None:
    project = hooks_project(tmp_path, completed_plan)
    files = {"pyproject.toml": PYTHON_PROJECT, "src/x/__init__.py": ""}
    gated_project(installer, project, files | {"uv.lock": "", "bun.lock": ""})
    text = '[project\nname = "x"\n'
    (project / "pyproject.toml").write_text(text)
    assert printed(install(project)).startswith(named("pyproject.toml", "TOML", text))


def test_background_work_gives_its_answer_or_raises_its_error() -> None:
    def broken() -> int:
        raise OSError("no answer")

    assert project_files.background(lambda: 7, (OSError,))() == 7
    waiting = project_files.background(broken, (OSError,))
    with pytest.raises(OSError, match="no answer"):
        waiting()


def test_a_line_is_told_one_time_while_a_check_keeps_its_listings(
    capsys: pytest.CaptureFixture[str],
) -> None:
    with project_files.keeping("listings"):
        project_files.tell_once("note\nmore\n")
        project_files.tell_once("note\nother\n")
    project_files.tell_once("note\nnote\n")
    assert capsys.readouterr().err == "note\nmore\nother\nnote\nnote\n"


def test_two_threads_asking_for_one_kept_listing_make_it_one_time() -> None:
    both = threading.Event()
    made: list[str] = []

    def make() -> str:
        made.append("listing")
        if len(made) == 2:
            both.set()
        both.wait(0.2)
        return "listing"

    with project_files.keeping("listings"):
        answers = project_files.parallel_map(
            lambda _: project_files.keep("listings", ("files",), make), [1, 2]
        )
    assert answers == ["listing", "listing"]
    assert made == ["listing"]


def test_two_threads_read_one_kept_text_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    path = tmp_path / "record"
    path.write_text("shared")
    read_text = Path.read_text
    ready = threading.Barrier(2)
    repeated = threading.Event()
    reads: list[Path] = []

    def read(file: Path) -> str:
        reads.append(file)
        if len(reads) == 2:
            repeated.set()
        repeated.wait(0.25)
        return read_text(file)

    def load(_: int) -> str:
        ready.wait(timeout=5)
        return project_files.kept_text(path)

    monkeypatch.setattr(Path, "read_text", read)
    with project_files.keeping("records"):
        answers = project_files.parallel_map(load, [1, 2])
    assert answers == ["shared", "shared"]
    assert reads == [path]


def test_refuse_ignored_locks_batches_git_check_ignore_into_one_subprocess(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo = tmp_path / "repo"
    subprocess.run(["git", "init", "-q", str(repo)], check=True)
    (repo / ".gitignore").write_text("pkg-c/uv.lock\n")
    locks = [repo / f"pkg-{c}/uv.lock" for c in ("a", "b", "c")]
    calls: list[list[str]] = []
    orig = project_files.subprocess.run

    def spy(
        cmd: list[str],
        *,
        cwd: Path,
        input: str = "",
        capture_output: bool = True,
        text: bool = True,
        check: bool = False,
    ) -> subprocess.CompletedProcess[str]:
        calls.append(cmd)
        return orig(
            cmd,
            cwd=cwd,
            input=input,
            capture_output=capture_output,
            text=text,
            check=check,
        )

    monkeypatch.setattr(project_files.subprocess, "run", spy)
    with pytest.raises(ValueError, match="pkg-c/uv.lock is ignored by Git"):
        project_files.refuse_ignored_locks(repo, locks, set(), ask_git=True)
    assert len(calls) == 1
    assert "--stdin" in calls[0]


def test_replace_file_is_atomic_mkstemp_and_handles_symlinks(tmp_path: Path) -> None:
    import update

    target = tmp_path / "file.txt"
    target.write_bytes(b"old")
    target.chmod(0o755)
    (tmp_path / "file.txt.hard-eng-pending").mkdir()
    update.replace_file(target, b"new")
    assert target.read_bytes() == b"new"
    assert target.stat().st_mode & 0o777 == 0o755

    real = tmp_path / "real.txt"
    real.write_bytes(b"before")
    link = tmp_path / "link.txt"
    link.symlink_to(real)
    update.replace_file(link, b"through")
    assert link.is_symlink()
    assert real.read_bytes() == b"through"

    project_files.replace_file(link, "replaced", mode=0o644)
    assert not link.is_symlink()
    assert link.read_text() == "replaced"


def test_stale_updates_named_commits_batches_rev_parse_into_one_call(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import stale_updates

    repo = tmp_path / "repo"
    subprocess.run(["git", "init", "-q", str(repo)], check=True)
    calls: list[tuple[str, ...]] = []
    orig = stale_updates.tidy_git

    def spy(cwd: Path, *args: str) -> str:
        calls.append(args)
        return orig(cwd, *args)

    monkeypatch.setattr(stale_updates, "tidy_git", spy)
    tidy = object.__new__(stale_updates.Tidy)
    stale_updates.Tidy.named_commits(
        tidy, repo, ["HEAD", "refs/heads/main", "refs/heads/dev"], []
    )
    assert len(calls) == 1
    assert calls[0].count("--git-path") == 3


@pytest.mark.parametrize(
    "name",
    [
        "src/..py",
        "..py",
        ".py",
        ".hooks/a.py",
        ".hooks/.py",
        "src/...py",
        "src/a..py",
        "src/.py",
        "src/.hidden.py",
        "src/.hidden",
        "src/a.",
        "src/a.py.",
        "src/a.PY",
        "src/a.Ts",
        "src/Makefile",
        "src/a.b.tsx",
        "src.py/Makefile",
        "src.py/a",
        "a.d.ts",
        "run.sh",
        "x.cts",
    ],
)
def test_the_file_size_rule_reads_a_suffix_as_pathlib_does(name: str) -> None:
    """HE-FILE-LENGTH: a name counts as source exactly when pathlib reads one of the source suffixes."""
    assert project_files.sized_source(name) == (
        Path(name).suffix in project_files.SIZED_SUFFIXES
    )
