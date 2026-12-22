"""A regression proof is kept only for lock entries and installs of a closed list (#1634)."""

import json
import os
import shutil
import subprocess
from collections.abc import Callable
from functools import partial
from pathlib import Path
from typing import cast

import project_files
import pytest
import regression_commands
from conftest import commit
from gate_config import Gate, Group, listed_names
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


def _moved(path: str, target: str) -> Change:
    """This folder of the install stands at another place, with a link to it."""

    def change(case: Case) -> None:
        reached = case.repo / target
        reached.parent.mkdir(parents=True, exist_ok=True)
        (case.repo / path).rename(reached)
        (case.repo / path).symlink_to(reached)

    return change


def _entry_link(name: str, target: str) -> Change:
    def change(case: Case) -> None:
        write(case.repo.parent, "outside/six.py", "one\n")
        (case.repo / SITE / name).symlink_to((case.repo / target).resolve())

    return change


def _hosted(linked: bool) -> Change:
    """The hosted package of the lock in a real package cache, as a folder or as a link to one."""

    def change(case: Case) -> None:
        cache = case.repo.parent / "cache/hosted/pub.dev"
        made = cache / ("kept" if linked else "path-1.0.0")
        made.mkdir(parents=True)
        if linked:
            (cache / "path-1.0.0").symlink_to(made)
        uri = (cache / "path-1.0.0").as_uri()
        write(case.repo, RECORDS, dart_records(path=uri))

    return change


VENV = "app/.venv"
INSTALLS: dict[str, tuple[str, Change, bool]] = {
    **{
        f"Python, {name} is a link to {side}": (
            "python",
            _moved(path, f"{place}/{Path(path).name}"),
            False,
        )
        for name, path in (
            ("the environment", VENV),
            ("the folder of the version", str(Path(SITE).parent)),
            ("the folder of packages", SITE),
        )
        for side, place in (("outside", "../other"), ("inside", "vendor"))
    },
    **{
        f"Python, a named environment is a {name}": (
            "python",
            lambda case, step=step, place=place: (
                step(case),
                case.command.__setitem__(
                    slice(None),
                    [
                        "sh",
                        "-c",
                        f"UV_PROJECT_ENVIRONMENT={place.format(case.repo)} uv run pytest",
                    ],
                ),
            )[0],
            kept,
        )
        for name, step, place, kept in (
            ("folder", KINDS["registry, pinned"]["python"], ".venv", True),
            ("link", _moved(VENV, "../other/.venv"), ".venv", False),
            ("link to inside", _moved(VENV, "vendor/.venv"), ".venv", False),
            (
                "link by its full path",
                _moved(VENV, "../other/.venv"),
                "{}/app/.venv",
                False,
            ),
        )
    },
    "Python, a package is a link to outside": (
        "python",
        _entry_link("six", "../outside"),
        False,
    ),
    "Python, a module is a link to outside": (
        "python",
        _entry_link("six.py", "../outside/six.py"),
        False,
    ),
    "Python, a package is a link to a folder of the checkout": (
        "python",
        _entry_link("six", "shared"),
        False,
    ),
    "Python, a package is a link in the environment": (
        "python",
        _entry_link("six", f"{SITE}/six-1.dist-info"),
        True,
    ),
    "Dart, the records are a link to outside": (
        "dart",
        _moved("app/.dart_tool", "../other/.dart_tool"),
        False,
    ),
    "Dart, the records are a link to inside": (
        "dart",
        _moved("app/.dart_tool", "shared/.dart_tool"),
        False,
    ),
    "Dart, a hosted package is a folder": ("dart", _hosted(False), True),
    "Dart, a hosted package is a link": ("dart", _hosted(True), False),
}


@pytest.mark.parametrize("name", INSTALLS)
def test_a_linked_folder_of_installed_packages_keeps_no_result(
    case: Callable[[str], Case], name: str
) -> None:
    language, change, kept = INSTALLS[name]
    project = case(language)
    _packages(project)
    change(project)
    assert [project.check(), project.check()] == [True, not kept]


@pytest.mark.parametrize("language", LOCKS)
def test_a_checkout_behind_a_link_keeps_the_result(
    case: Callable[[str], Case], language: str
) -> None:
    project = case(language)
    linked = project.repo.parent / "way"
    linked.symlink_to(project.repo)
    project.repo = linked
    assert [project.check(), project.check()] == [True, False]
    if language == "python":
        _moved(VENV, "../other/.venv")(project)
        assert [project.check(), project.check()] == [True, True]


def _script(path: Path, text: str) -> None:
    write(path.parent, path.name, text)
    path.chmod(0o755)


VERSION_FILE = "bin/cache/flutter.version.json"
OLD, NEW = "a" * 40, "b" * 40


class Sdk:
    """A Flutter SDK outside the checkout, and a project whose lock and records name its packages."""

    def __init__(self, case: Case) -> None:
        self.case, self.root = case, case.repo.parent / "flutter"
        self.facts: dict[str, object] = {}
        self.at(OLD)
        self.version(frameworkVersion="3.50.2", frameworkRevision=OLD)
        self.project()
        self.name = "dart"
        for name in ("dart", "flutter"):
            _script(self.root / "bin" / name, "#!/bin/sh\n")
            self.starts(name, self.root / "bin" / name)

    def starts(self, name: str, reached: Path) -> None:
        """The tool of this name on `PATH` is a link to this file."""
        (self.case.tools / name).unlink(missing_ok=True)
        (self.case.tools / name).symlink_to(reached)

    def script(self, text: str) -> None:
        """The tool that the test command names is a script with this text."""
        (self.case.tools / self.name).unlink()
        _script(self.case.tools / self.name, text)

    def runs(self, name: str) -> None:
        self.name = name
        self.case.command = [name, "test"]

    @property
    def program(self) -> Path:
        return self.root / "bin" / self.name

    def at(self, head: str) -> None:
        write(self.root, ".git/HEAD", f"{head}\n")

    def version(self, **facts: object) -> None:
        self.facts |= facts
        write(self.root, VERSION_FILE, json.dumps(self.facts))

    def project(
        self,
        description: object = "flutter",
        folder: str = "packages/dep",
        place: str = "",
        **record: object,
    ) -> None:
        place = place or self.root.as_uri()
        engine = f"{place}/bin/cache/pkg/sky_engine"
        records = json.loads(dart_records(dep=f"{place}/{folder}", sky_engine=engine))
        records |= {"flutterRoot": place, **record}
        entry = dart_entry("sdk", description)
        write(self.case.repo, LOCKS["dart"], dart_lock(dep=entry, sky_engine=entry))
        write(self.case.repo, RECORDS, json.dumps(records))


SdkChange = Callable[[Sdk], object]


def _branch(sdk: Sdk) -> None:
    sdk.at("ref: refs/heads/stable")
    write(sdk.root, ".git/refs/heads/stable", f"{OLD}\n")


def _packed(sdk: Sdk) -> None:
    sdk.at("ref: refs/heads/stable")
    write(
        sdk.root, ".git/packed-refs", f"{NEW} refs/heads/x\n{OLD} refs/heads/stable\n"
    )


def _work_tree(sdk: Sdk) -> None:
    (sdk.root / ".git").rename(sdk.root.parent / "sdk-git")
    write(sdk.root, ".git", "gitdir: ../sdk-git\n")


def _upgrade(sdk: Sdk) -> None:
    sdk.at(NEW)
    sdk.version(frameworkRevision=NEW)


@pytest.fixture
def sdk(case: Callable[[str], Case]) -> Sdk:
    return Sdk(case("dart"))


SDK_KEPT: dict[str, SdkChange] = {
    "at a commit": lambda _sdk: None,
    "on a branch": _branch,
    "on a packed branch": _packed,
    "in a work tree": _work_tree,
}


@pytest.mark.parametrize("name", SDK_KEPT)
def test_a_flutter_sdk_package_keeps_the_result(sdk: Sdk, name: str) -> None:
    SDK_KEPT[name](sdk)
    assert [sdk.case.check(), sdk.case.check()] == [True, False]


SDK_CHANGED: dict[str, SdkChange] = {
    "version": lambda sdk: sdk.version(frameworkVersion="3.50.3"),
    "revision": _upgrade,
}


@pytest.mark.parametrize("name", SDK_CHANGED)
def test_another_flutter_sdk_runs_the_proof_again(sdk: Sdk, name: str) -> None:
    assert [sdk.case.check(), sdk.case.check()] == [True, False]
    SDK_CHANGED[name](sdk)
    assert [sdk.case.check(), sdk.case.check()] == [True, False]


SDK_UNNAMED: dict[str, SdkChange] = {
    "missing root": lambda sdk: shutil.rmtree(sdk.root),
    "root that the records do not name": lambda sdk: sdk.project(flutterRoot=None),
    "root that is no file address": lambda sdk: sdk.project(place=str(sdk.root)),
    "missing version file": lambda sdk: (sdk.root / VERSION_FILE).unlink(),
    "unreadable version file": lambda sdk: write(sdk.root, VERSION_FILE, "{"),
    "empty version": lambda sdk: sdk.version(frameworkVersion=""),
    "missing version": lambda sdk: sdk.version(frameworkVersion=None),
    "empty revision": lambda sdk: (sdk.version(frameworkRevision=""), sdk.at("")),
    "missing revision": lambda sdk: sdk.version(frameworkRevision=None),
    "checkout that moved": lambda sdk: sdk.at(NEW),
    "no Git folder": lambda sdk: shutil.rmtree(sdk.root / ".git"),
    "branch with no commit": lambda sdk: sdk.at("ref: refs/heads/gone"),
    "unknown SDK name": lambda sdk: sdk.project("fuchsia"),
    "unknown description": lambda sdk: sdk.project({"sdk": "flutter"}),
    "package in another folder": lambda sdk: sdk.project(folder="dev/dep"),
}


@pytest.mark.parametrize("name", SDK_UNNAMED)
def test_an_unnamed_flutter_sdk_keeps_no_result(sdk: Sdk, name: str) -> None:
    write(sdk.root, ".git/packed-refs", f"{OLD} refs/heads/stable\n")
    SDK_UNNAMED[name](sdk)
    assert [sdk.case.check(), sdk.case.check()] == [True, True]


def _exec(sdk: Sdk, form: str = '{} "$@"', first: str = "#!/bin/sh\n") -> None:
    sdk.script(f"{first}exec {form.format(sdk.program)}\n")


def _first(*folders: str) -> SdkChange:
    """The gate's own command puts these folders before the rest of `PATH`."""

    def change(sdk: Sdk) -> None:
        put = ":".join(folder.format(sdk=sdk.root) for folder in folders)
        sdk.case.command = ["sh", "-c", f"PATH={put}:$PATH {sdk.name} test"]

    return change


def _tool_folder(folder: str) -> SdkChange:
    def change(sdk: Sdk) -> None:
        (sdk.case.repo / folder).mkdir(parents=True)
        (sdk.case.repo / folder / sdk.name).symlink_to(sdk.program)

    return change


def _two(*steps: SdkChange) -> SdkChange:
    return lambda sdk: [step(sdk) for step in steps]


def _through_link(sdk: Sdk) -> None:
    (sdk.root.parent / "stable").symlink_to(sdk.root)
    stable = sdk.root.parent / "stable/bin" / sdk.name
    sdk.script(f'#!/bin/sh\nexec {stable} "$@"\n')


def _record_through_link(sdk: Sdk) -> None:
    (sdk.root.parent / "stable").symlink_to(sdk.root)
    sdk.project(place=(sdk.root.parent / "stable").as_uri())


def _link_to_link(sdk: Sdk) -> None:
    middle = sdk.root.parent / "middle"
    middle.symlink_to(sdk.program)
    sdk.starts(sdk.name, middle)


def _other_sdk(sdk: Sdk) -> Path:
    other = sdk.root.parent / "other/bin" / sdk.name
    _script(other, "#!/bin/sh\n")
    return other


def _linked_script(sdk: Sdk) -> None:
    _script(sdk.root.parent / "script", f'#!/bin/sh\nexec {sdk.program} "$@"\n')
    sdk.starts(sdk.name, sdk.root.parent / "script")


def _folder(sdk: Sdk) -> None:
    (sdk.case.tools / sdk.name).unlink()
    (sdk.case.tools / sdk.name).mkdir()
    sdk.case.patch.setenv("PATH", f"{sdk.case.tools}{os.pathsep}/usr/bin")


def _not_found(sdk: Sdk) -> None:
    (sdk.case.tools / sdk.name).unlink()
    sdk.case.patch.setenv("PATH", f"{sdk.case.tools}{os.pathsep}/usr/bin")


def _earlier(folder: bool, sdk: Sdk) -> None:
    """A folder of `PATH` before the SDK holds this name, but nothing that can start."""
    early = sdk.root.parent / "early"
    write(early, f"{sdk.name}/x" if folder else sdk.name, "#!/bin/sh\n")
    sdk.case.patch.setenv("PATH", f"{early}{os.pathsep}{os.environ['PATH']}")


FIRST = ("#!/bin/sh", "#!/bin/bash", "#!/usr/bin/env sh", "#!/usr/bin/env bash")
SAME: dict[str, SdkChange] = {
    "the SDK's own file": _first("{sdk}/bin"),
    "a link": lambda _sdk: None,
    "a link to a link": _link_to_link,
    "a record that names a link": _record_through_link,
    **{
        f"a script, {first or 'no first line'}": partial(_exec, first=first)
        for first in (*(f"{line}\n" for line in FIRST), "")
    },
    "a script with a quoted path": partial(_exec, form='"{}" "$@"'),
    "a script with empty lines": partial(_exec, first="#!/bin/sh\n\n"),
    "a script that names a link": _through_link,
    "a PATH of the check that holds the checkout": lambda sdk: sdk.case.patch.setenv(
        "PATH", f"{sdk.case.repo}/bin{os.pathsep}{os.environ['PATH']}"
    ),
    "a folder of that name before it": partial(_earlier, True),
    "a file that cannot start before it": partial(_earlier, False),
}
OTHER: dict[str, SdkChange] = {
    "a file of another SDK": lambda sdk: sdk.starts(sdk.name, _other_sdk(sdk)),
    "another SDK that the gate puts first": lambda sdk: (
        _other_sdk(sdk),
        _first("{sdk}/../other/bin")(sdk),
    ),
    "the other tool of the SDK": lambda sdk: sdk.starts(
        sdk.name, sdk.root / "bin" / {"dart": "flutter", "flutter": "dart"}[sdk.name]
    ),
    "a script with one command more": partial(_exec, first="#!/bin/sh\nset -e\n"),
    "a script with a command after": lambda sdk: sdk.script(
        f'#!/bin/sh\nexec {sdk.program} "$@"\necho done\n'
    ),
    "a script with a comment": partial(_exec, first="#!/bin/sh\n# mine\n"),
    "a script with another first line": partial(_exec, first="#!/bin/zsh\n"),
    "a script with no exec": lambda sdk: sdk.script(f'#!/bin/sh\n{sdk.program} "$@"\n'),
    **{
        f"a script with {name} in the path": lambda sdk, part=part: sdk.script(
            f'#!/bin/sh\nexec "{sdk.root.parent}/{part}/../flutter/bin/{sdk.name}" "$@"\n'
        )
        for name, part in (("a variable", "$X"), ("a command", "`x`"))
    },
    "a script with another root": lambda sdk: sdk.script(
        f'#!/bin/sh\nexec {_other_sdk(sdk)} "$@"\n'
    ),
    "a script with the other tool": lambda sdk: sdk.script(
        f'#!/bin/sh\nexec {sdk.root}/bin/{"dart" if sdk.name == "flutter" else "flutter"} "$@"\n'
    ),
    "a script with an argument": partial(_exec, form='{} --quiet "$@"'),
    "a script with bare arguments": partial(_exec, form="{} $@"),
    "a link to a script": _linked_script,
    "a folder": _folder,
    "no program": _not_found,
    "a folder of PATH that is not absolute": lambda sdk: sdk.case.patch.setenv(
        "PATH", f"tools{os.pathsep}{os.environ['PATH']}"
    ),
    "a way out of the checkout that the gate puts first": _first(
        "$PWD/../../flutter/bin"
    ),
    "a folder of the checkout that is on PATH too": _two(
        _tool_folder("app/tool"),
        lambda sdk: sdk.case.patch.setenv(
            "PATH", f"{sdk.case.repo}/app/tool{os.pathsep}{os.environ['PATH']}"
        ),
        _first("$PWD/tool"),
    ),
    "a folder of the checkout that the gate puts first": _two(
        _tool_folder("app/tool"), _first("$PWD/tool")
    ),
}
STARTED = {
    f"{tool}, {name}": (tool, change, kept)
    for tool in ("flutter", "dart")
    for rows, kept in ((SAME, True), (OTHER, False))
    for name, change in rows.items()
}


@pytest.mark.parametrize("name", STARTED)
def test_only_the_sdk_of_the_record_as_the_started_program_keeps_the_result(
    sdk: Sdk, name: str
) -> None:
    tool, change, kept = STARTED[name]
    sdk.runs(tool)
    change(sdk)
    assert [sdk.case.check(), sdk.case.check()] == [True, not kept]


@pytest.mark.parametrize("tool", ["flutter", "dart"])
def test_the_run_starts_the_path_that_the_key_read(
    sdk: Sdk, monkeypatch: pytest.MonkeyPatch, tool: str
) -> None:
    """The gate's command puts the SDK first on `PATH`; the key and the pre-fix run take the program from the one command builder."""
    import proof_owner

    sdk.runs(tool)
    _first("{sdk}/bin")(sdk)
    root, tree = sdk.case.repo, sdk.case.repo.parent / "tree"
    write(tree, sdk.case.test, "void main() {}\n")
    gate = cast(Gate, {"name": "t", "role": "tests", "command": sdk.case.command})
    group = cast(Group, {"path": "app", "language": "dart", "checks": [gate]})
    asked = (group, gate, sdk.case.test, "tax", "tax")
    built = regression_commands.build_run(root, tree, *asked)
    assert built is not None
    read: list[str] = []
    named = proof_owner._program

    def program(command: str) -> list[object]:
        read.append(command)
        return named(command)

    monkeypatch.setattr(proof_owner, "_program", program)
    assert sdk.case.check()
    assert {built[0][0], *read} == {str(sdk.program)}


PLAIN: dict[str, tuple[str, bool]] = {
    "any script": ("dart test", True),
    "PATH with no such program": ("PATH=/nowhere dart test", False),
    "PATH with a folder that is not absolute": ("PATH=x:$PATH dart test", False),
    "PATH with a folder of the checkout": ("PATH=$PWD:$PATH dart test", False),
}


@pytest.mark.parametrize("name", PLAIN)
def test_a_project_with_no_sdk_package_names_the_program_that_it_starts(
    case: Callable[[str], Case], name: str
) -> None:
    project = case("dart")
    command, kept = PLAIN[name]
    project.command = ["sh", "-c", command]
    assert [project.check(), project.check()] == [True, not kept]


@pytest.mark.parametrize("tool", ["flutter", "dart"])
def test_a_program_that_is_not_found_keeps_its_name(sdk: Sdk, tool: str) -> None:
    sdk.runs(tool)
    _not_found(sdk)
    gate = cast(Gate, {"name": "t", "role": "tests", "command": sdk.case.command})
    group = cast(Group, {"path": "app", "language": "dart", "checks": [gate]})
    built = regression_commands.build_run(
        sdk.case.repo, sdk.case.repo, group, gate, sdk.case.test, "tax", "tax"
    )
    assert built is not None
    assert built[0][0] == tool


def test_a_check_reads_the_flutter_sdk_once(
    sdk: Sdk, monkeypatch: pytest.MonkeyPatch
) -> None:
    import proof_owner

    root, read, reads = sdk.case.repo, Path.read_text, list[str]()
    listed_names(root)

    def reading(path: Path, *args: str, **keywords: str) -> str:
        if path.is_relative_to(sdk.root):
            reads.append(path.relative_to(sdk.root).as_posix())
        return read(path, *args, **keywords)

    monkeypatch.setattr(Path, "read_text", reading)
    with project_files.keeping("references"):
        for name in ("unit", "slow"):
            gate = cast(
                Gate, {"name": name, "role": "tests", "command": ["dart", "test"]}
            )
            group = {"path": "app", "language": "dart", "checks": [gate]}
            proof_owner._held_packages(root, cast(Group, group), gate, "")
    assert reads == [VERSION_FILE, ".git/HEAD"]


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
