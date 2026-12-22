"""A regression proof is kept only for lock entries and installs of a closed list (#1634)."""

import json
import shutil
import subprocess
from collections.abc import Callable
from functools import partial
from pathlib import Path

import pytest
from conftest import commit
from test_plan_order import write
from test_proof_kept import (
    LOCKS,
    RECORDS,
    SITE,
    Case,
    Change,
    _file,
    bun_lock,
    dart_entry,
    dart_lock,
    dart_records,
    uv_lock,
)

TOOLS = {name: shutil.which(name) for name in ("bun", "dart")}


@pytest.fixture
def case(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> Callable[[str], Case]:
    return lambda language: Case(repository, language, monkeypatch, tmp_path / "tools")


def _bun(case: Case, spec: str, target: str, *rest: object) -> None:
    write(case.repo, LOCKS["javascript"], bun_lock([f"dep@{spec}", *rest]))
    (case.repo / "app/node_modules/dep").symlink_to(target)


def _dart(case: Case, source: str, description: object, uri: str) -> None:
    lock = dart_lock(dep=dart_entry(source, description))
    write(case.repo, LOCKS["dart"], lock)
    write(case.repo, RECORDS, dart_records(dep=uri))


def _python(case: Case, source: str, folder: Path) -> None:
    write(case.repo, LOCKS["python"], uv_lock(f"source = {source}"))
    data = {"url": folder.as_uri(), "dir_info": {"editable": True}}
    write(case.repo, f"{SITE}/dep-1.dist-info/direct_url.json", json.dumps(data))
    write(case.repo, f"{SITE}/dep-1.dist-info/RECORD", "dep.pth,,\n")
    write(case.repo, f"{SITE}/dep.pth", f"{folder}\n")


def _path_entry(language: str, folder: str, absolute: bool, case: Case) -> None:
    """A path package of the lock at `folder`, which is relative to the package folder, installed as the tool installs it."""
    full = case.repo / "app" / folder
    path = str(full.resolve()) if absolute else folder
    if language == "javascript":
        _bun(case, f"workspace:{path}", str(full))
    elif language == "dart":
        uri = full.as_uri() if absolute else f"../{folder}"
        _dart(case, "path", {"path": path, "relative": not absolute}, uri)
    else:
        _python(case, f'{{ editable = "{path}" }}', full)


def _path(folder: str, absolute: bool = False) -> dict[str, Change]:
    return {name: partial(_path_entry, name, folder, absolute) for name in LOCKS}


def _lock(data: bytes | None) -> dict[str, Change]:
    def change(name: str, case: Case) -> None:
        (case.repo / LOCKS[name]).unlink()
        if data is not None:
            binary = "app/bun.lockb" if name == "javascript" else LOCKS[name]
            (case.repo / binary).write_bytes(data)

    return {name: partial(change, name) for name in LOCKS}


GIT = {"url": "https://x/dep.git", "ref": "main", "resolved-ref": "a" * 40, "path": "."}
KINDS: dict[str, dict[str, Change]] = {
    "registry, pinned": {name: lambda _case: None for name in LOCKS},
    "path inside, covered": _path("../shared"),
    "path inside, not covered": _path("../ignored"),
    "path outside by ..": _path("../../outside"),
    "path outside by a link": _path("../linked"),
    "absolute path": _path("../shared", absolute=True),
    "git": {
        "python": _file(
            LOCKS["python"], uv_lock('source = { git = "https://x/dep.git#aaaa" }')
        ),
        "javascript": _file(
            LOCKS["javascript"],
            bun_lock(["dep@github:x/dep#aaaa", {}, "x-dep", f"sha512-{'A' * 86}=="]),
        ),
        "dart": lambda case: _dart(case, "git", GIT, "file:///cache/git/dep-aaaa/"),
    },
    "unknown form": {
        "python": _file(LOCKS["python"], uv_lock('source = { other = "dep" }')),
        "javascript": _file(LOCKS["javascript"], bun_lock(["dep@other:dep", {}])),
        "dart": lambda case: _dart(case, "other", "dep", "../../shared"),
    },
    "binary lock": _lock(b"\x00\xffbinary"),
    "no lock": _lock(None),
}
REUSED = ("registry, pinned", "path inside, covered")
ENTRIES = {
    f"{language}, {kind}": (language, change, kind in REUSED)
    for kind, row in KINDS.items()
    for language, change in row.items()
}


def _packages(case: Case) -> None:
    outside = case.repo.parent / "outside"
    with (case.repo / ".gitignore").open("a") as ignored:
        ignored.write("ignored/\ndist/\n")
    for folder in (case.repo / "shared", case.repo / "ignored", outside):
        for name in ("package.json", "pubspec.yaml", "pyproject.toml", "lib/dep.dart"):
            write(folder, name, "{}\n")
    (case.repo / "linked").symlink_to(outside)
    commit(case.repo, "packages")


@pytest.mark.parametrize("name", ENTRIES)
def test_only_a_closed_lock_entry_keeps_the_result(
    case: Callable[[str], Case], name: str
) -> None:
    language, change, reused = ENTRIES[name]
    project = case(language)
    _packages(project)
    change(project)
    assert [project.check(), project.check()] == [True, not reused]


def _with(first: Change, *rest: Change) -> Change:
    def change(case: Case) -> None:
        for step in (first, *rest):
            step(case)

    return change


def _live_link(folder: str) -> Change:
    def change(case: Case) -> None:
        store = case.repo / "app/node_modules" / folder
        store.mkdir(parents=True)
        (store / "dep").symlink_to(case.repo / "shared")

    return change


def _dart_path(source: str, relative: bool, uri: str, case: Case) -> None:
    _dart(case, source, {"path": "../shared", "relative": relative}, uri)


WHEEL = f"wheels = [{{ url = 'x', hash = 'sha256:{'0' * 64}' }}]"
REGISTRY = "source = { registry = 'https://pypi.org/simple' }"
SHARED_PATH = KINDS["path inside, covered"]
DISAGREE: dict[str, tuple[str, Change]] = {
    "Dart SDK package": (
        "dart",
        lambda case: _dart(case, "sdk", "flutter", "file:///flutter/packages/dep"),
    ),
    "Dart record that leaves the lock": (
        "dart",
        _file(RECORDS, dart_records(path="../../../outside")),
    ),
    "Dart record that the lock does not name": (
        "dart",
        _file(RECORDS, dart_records(dep="../../../outside")),
    ),
    "Dart package with no record": (
        "dart",
        _with(SHARED_PATH["dart"], _file(RECORDS, dart_records())),
    ),
    "hosted Dart package with no hash": ("dart", _file(LOCKS["dart"], dart_lock(""))),
    "Bun copy of a folder": (
        "javascript",
        _file(LOCKS["javascript"], bun_lock(["dep@file:../shared", {}])),
    ),
    "Bun entry with no hash": (
        "javascript",
        _file(LOCKS["javascript"], bun_lock(["dep@1.0.0", "", {}, ""])),
    ),
    "Bun link that the lock does not name": (
        "javascript",
        lambda case: (case.repo / "app/node_modules/dep").symlink_to(
            case.repo / "shared"
        ),
    ),
    **{
        f"live Bun link in {folder}": (
            "javascript",
            _with(SHARED_PATH["javascript"], _live_link(folder)),
        )
        for folder in (
            *(".bun/zod@1.0.0/node_modules", ".bun/node_modules"),
            *(".bin", "zod/node_modules"),
        )
    },
    "built code of a Bun path package": (
        "javascript",
        _with(SHARED_PATH["javascript"], _file("shared/dist/index.js")),
    ),
    "built code of a Python path package": (
        "python",
        _with(SHARED_PATH["python"], _file("shared/dist/dep.py")),
    ),
    "Python copy of a folder": (
        "python",
        _file(LOCKS["python"], uv_lock('source = { directory = "../shared" }')),
    ),
    "Python link that the lock does not name": (
        "python",
        _with(SHARED_PATH["python"], _file(LOCKS["python"], uv_lock())),
    ),
    "Python package with no hash": (
        "python",
        _file(LOCKS["python"], uv_lock('source = { registry = "../wheels" }')),
    ),
    "import line of no package": ("python", _file(f"{SITE}/x.pth", "import other\n")),
    **{
        f"Python {name}": ("python", _file(LOCKS["python"], uv_lock(source)))
        for name, source in (
            ("git package with hashes", f"source = {{ git = 'x' }}\n{WHEEL}"),
            ("package with a weak hash", f"{REGISTRY}\n{WHEEL.replace('sha', 'md')}"),
        )
    },
    "Python package with no version": (
        "python",
        _file(LOCKS["python"], uv_lock().replace('version = "1"', 'version = ""')),
    ),
    "installed copy of a folder": (
        "python",
        _with(
            SHARED_PATH["python"],
            lambda case: write(
                case.repo,
                f"{SITE}/dep-1.dist-info/direct_url.json",
                json.dumps({"url": str(case.repo / "shared"), "dir_info": {}}),
            ),
        ),
    ),
    "no installed Python package": (
        "python",
        lambda case: shutil.rmtree(case.repo / f"{SITE}/six-1.dist-info"),
    ),
    "no folder of Python packages": (
        "python",
        lambda case: shutil.rmtree(case.repo / SITE),
    ),
    "binary Bun lock next to the text": ("javascript", _file("app/bun.lockb")),
    "unknown part of a Bun lock": (
        "javascript",
        _file(
            LOCKS["javascript"],
            bun_lock().replace('"workspaces"', '"a": 1, "workspaces"'),
        ),
    ),
    "Bun entry with one part more": (
        "javascript",
        _file(
            LOCKS["javascript"],
            bun_lock(["dep@1.0.0", "", {}, f"sha512-{'A' * 86}==", "more"]),
        ),
    ),
    "Bun packages of no lock": (
        "javascript",
        lambda case: (case.repo / "node_modules/x").mkdir(parents=True),
    ),
    "Bun folder that no lock names": (
        "javascript",
        lambda case: (
            shutil.rmtree(case.repo / "app/node_modules"),
            (case.repo / LOCKS["javascript"]).rename(case.repo / "bun.lock"),
        )[0],
    ),
    "hosted Dart package with no version": (
        "dart",
        _with(
            _file(LOCKS["dart"], dart_lock().replace('"1.0.0"', '"any"')),
            _file(RECORDS, dart_records(path="file:///c/hosted/pub.dev/path-any")),
        ),
    ),
    **{
        f"Dart path package, {name}": (
            "dart",
            partial(_dart_path, source, relative, uri),
        )
        for name, source, relative, uri in (
            ("of another source", "other", True, "../../shared"),
            ("not relative", "path", False, "../../shared"),
            ("installed from another folder", "path", True, "../"),
        )
    },
}


@pytest.mark.parametrize("name", DISAGREE)
def test_an_install_that_the_lock_does_not_name_keeps_no_result(
    case: Callable[[str], Case], name: str
) -> None:
    language, change = DISAGREE[name]
    project = case(language)
    _packages(project)
    change(project)
    assert [project.check(), project.check()] == [True, True]


@pytest.mark.parametrize("language", TOOLS)
def test_a_package_outside_that_the_real_tool_installs_keeps_no_result(
    case: Callable[[str], Case], language: str
) -> None:
    """`dart pub get` writes the relative path of the package, and Bun writes a lock that is not text."""
    project = case("dart" if language == "dart" else "javascript")
    _packages(project)
    app, tool = project.repo / "app", TOOLS[language]
    spec = "name: {}\nenvironment:\n  sdk: ^3.5.0\n"
    write(app.parent.parent, "outside/pubspec.yaml", spec.format("dep"))
    own = spec.format("app") + "dependencies:\n  dep:\n    path: ../../outside\n"
    write(app, "pubspec.yaml", own)
    write(app.parent.parent, "outside/package.json", '{"name": "dep"}')
    write(app, "package.json", '{"dependencies": {"dep": "file:../../outside"}}')
    write(app, "bunfig.toml", "[install]\nsaveTextLockfile = false\n")
    KINDS["path outside by .." if language == "dart" else "binary lock"][
        project.language
    ](project)
    if tool:
        shutil.rmtree(app / "node_modules")
        arguments = ["pub", "get", "--offline"] if language == "dart" else ["install"]
        subprocess.run([tool, *arguments], cwd=app, check=True, capture_output=True)
    assert [project.check(), project.check()] == [True, True]
