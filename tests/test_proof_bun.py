"""A Bun proof is kept only for a closed set of `node_modules` folders and entries, which the lock names (#1634)."""

import json
import os
import shutil
import subprocess
from collections.abc import Callable
from functools import partial
from itertools import product
from pathlib import Path
from typing import cast

import project_files
import pytest
from conftest import commit
from gate_config import Gate, Group, listed_names
from test_plan_order import write
from test_proof_kept import Case

BUN = shutil.which("bun")
MEMBERS = ("app", "libs/shared")
ZOD = "node_modules/.bun/zod@1.0.0/node_modules/zod"
GATES = {"root gate": ".", "member gate": "app"}


def _lock(case: Case, *members: str, named_only: str = "") -> None:
    """A lock at the root of the checkout; `named_only` stands in its workspaces and not in its packages."""
    spaces = {name: {"name": Path(name).name} for name in ("", *members)}
    packages: dict[str, object] = {
        "zod": ["zod@1.0.0", "", {}, f"sha512-{'A' * 86}=="],
        **{Path(m).name: [f"{Path(m).name}@workspace:{m}"] for m in members},
    }
    if named_only:
        spaces[named_only] = {"name": Path(named_only).name}
    text = {"lockfileVersion": 2, "workspaces": spaces, "packages": packages}
    write(case.repo, "bun.lock", json.dumps(text))


@pytest.fixture
def case(repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Case:
    """A checkout with two workspaces, a store at its root, and one folder between a workspace and the root."""
    made = Case(repository, "javascript", monkeypatch, tmp_path / "tools")
    (repository / "app/bun.lock").unlink()
    shutil.rmtree(repository / "app/node_modules")
    with (repository / ".gitignore").open("a") as ignored:
        ignored.write("dist/\n")
    write(
        repository, "package.json", '{"private": true, "workspaces": ["app", "libs/*"]}'
    )
    write(repository, "app/package.json", '{"name": "app"}')
    write(repository, "libs/shared/package.json", '{"name": "shared"}')
    write(repository, "libs/shared/lib/index.ts", "export const a = 1\n")
    write(repository.parent, "outside/package.json", '{"name": "dep"}')
    _lock(made, *MEMBERS)
    commit(repository, "workspaces")
    (repository / ZOD).mkdir(parents=True)
    return made


Change = Callable[[Case], object]


def _place(case: Case, name: str, entry: str) -> Path:
    path = case.repo / name / "node_modules" / entry
    path.parent.mkdir(parents=True, exist_ok=True)
    return path


def _linked(name: str, entry: str, target: str, case: Case) -> None:
    path = _place(case, name, entry)
    path.symlink_to(os.path.relpath(case.repo / target, path.parent))


def _folder(name: str, entry: str, case: Case) -> None:
    _place(case, name, entry).mkdir()


def _plain(name: str, entry: str, case: Case) -> None:
    _place(case, name, entry).write_text("one\n")


def _modules(name: str, target: str, case: Case) -> None:
    """The `node_modules` folder itself is a link to a folder with one real package."""
    path = case.repo / name / "node_modules"
    if path.exists():
        shutil.rmtree(path)
    (case.repo / target / "dep").mkdir(parents=True)
    path.symlink_to(case.repo / target)


PLACES = {
    "the root": ".",
    "the gate's member": "app",
    "a sibling member": "libs/shared",
    "a folder between": "libs",
}
ENTRIES: dict[str, tuple[Callable[[str, str, Case], None], bool]] = {
    "a real folder": (_folder, True),
    "a link to the root store": (lambda n, e, c: _linked(n, e, ZOD, c), True),
    "a link to a member": (lambda n, e, c: _linked(n, e, "libs/shared", c), True),
    "a link to outside": (lambda n, e, c: _linked(n, e, "../outside", c), False),
    "a plain file": (_plain, False),
}
FOLDERS = {"outside": "../other", "inside": "vendor/modules"}
STATES: dict[str, tuple[str, Change, bool]] = {}
for (_gate, _at), (_where, _name) in product(GATES.items(), PLACES.items()):
    for (_kind, (_make, _good)), _scope in product(ENTRIES.items(), ("", "@x/")):
        STATES[f"{_gate}, {_where}, {_scope}{_kind}"] = (
            _at,
            partial(_make, _name, f"{_scope}dep"),
            _good and _name != "libs",
        )
    for _side, _target in FOLDERS.items():
        STATES[f"{_gate}, {_where}, a link to {_side}"] = (
            _at,
            partial(_modules, _name, _target),
            False,
        )


@pytest.mark.parametrize("name", STATES)
def test_only_a_closed_set_of_folders_and_entries_keeps_the_result(
    case: Case, name: str
) -> None:
    case.folder, change, kept = STATES[name]
    change(case)
    assert [case.check(), case.check()] == [True, not kept]


def _link(path: str, target: str) -> Change:
    def change(case: Case) -> None:
        made = case.repo / path
        made.parent.mkdir(parents=True, exist_ok=True)
        made.symlink_to(os.path.relpath(case.repo / target, made.parent))

    return change


def _made(path: str) -> Change:
    return lambda case: (case.repo / path).mkdir(parents=True)


def _then(*steps: Change) -> Change:
    return lambda case: [step(case) for step in steps]


def _member(path: str) -> Change:
    """One more workspace of the lock, which stands in this folder of the checkout when it has a manifest."""
    return lambda case: _lock(case, *MEMBERS, path)


def _project(case: Case) -> None:
    """A second Bun project below the root, with its own lock and one workspace."""
    packages = {"part": ["part@workspace:part"]}
    spaces = {"": {"name": "site"}, "part": {"name": "part"}}
    text = {"lockfileVersion": 2, "workspaces": spaces, "packages": packages}
    write(case.repo, "site/bun.lock", json.dumps(text))
    for folder in ("site", "site/part"):
        write(case.repo, f"{folder}/package.json", "{}")
    commit(case.repo, "site")
    _folder("site/part", "dep", case)
    _folder("site", "dep", case)


def _apart(entries: bool) -> Change:
    """The lock stands in the gate's folder and names a package next to it, below a folder that no lock names."""

    def change(case: Case) -> None:
        (case.repo / "bun.lock").unlink()
        shutil.rmtree(case.repo / "node_modules")
        packages = {"shared": ["shared@workspace:../libs/shared"]}
        text = {"workspaces": {"": {"name": "app"}}, "packages": packages}
        write(case.repo, "app/bun.lock", json.dumps(text))
        case.folder = "app"
        if entries:
            _folder("libs", "dep", case)

    return change


def _commit(case: Case) -> None:
    commit(case.repo, "more")


MANIFEST: Change = lambda case: write(case.repo, "libs/more/package.json", "{}")
NEAR: dict[str, tuple[Change, bool]] = {
    "a store folder": (_made("node_modules/.bun/a@1.0.0/node_modules/a"), True),
    "a store folder that is a link": (
        _link("node_modules/.bun/a@1.0.0", "../outside"),
        False,
    ),
    "a store that is a link": (
        lambda case: (
            (case.repo / "node_modules/.bun").rename(case.repo.parent / "store"),
            _link("node_modules/.bun", "../store")(case),
        ),
        False,
    ),
    "a store that is a link to inside": (
        lambda case: (
            (case.repo / "node_modules/.bun").rename(case.repo / "node_modules/.kept"),
            _link("node_modules/.bun", "node_modules/.kept")(case),
        ),
        False,
    ),
    "a store that is a link to a package folder": (
        lambda case: (
            (case.repo / "node_modules/.bun").rename(case.repo / "node_modules/kept"),
            _link("node_modules/.bun", "node_modules/kept")(case),
        ),
        False,
    ),
    "a folder of programs": (
        _then(_made("app/node_modules/.bin"), _link("app/node_modules/.bin/z", ZOD)),
        True,
    ),
    "a program of a member's own package": (
        _then(
            _made("app/node_modules/dep"),
            _link("app/node_modules/.bin/z", "app/node_modules/dep"),
        ),
        True,
    ),
    "a link to a package of a sibling member": (
        _then(
            _made("libs/shared/node_modules/dep"),
            _link("app/node_modules/dep", "libs/shared/node_modules/dep"),
        ),
        True,
    ),
    "a link to a dot folder next to the store": (
        _then(
            _made("node_modules/.cache/dep"),
            _link("app/node_modules/dep", "node_modules/.cache/dep"),
        ),
        False,
    ),
    "a folder of programs that is a link": (
        _link("app/node_modules/.bin", "../outside"),
        False,
    ),
    "a package in a package": (_made("app/node_modules/dep/node_modules/in"), True),
    "a linked folder in a package": (
        _then(
            _made("app/node_modules/dep"),
            _link("app/node_modules/dep/node_modules", "../outside"),
        ),
        False,
    ),
    "a linked scope": (_link("app/node_modules/@x", "../outside"), False),
    "a linked `node_modules` with no target": (
        _link("libs/shared/node_modules", "../nothing"),
        False,
    ),
    "a `node_modules` that is a file": (
        lambda case: write(case.repo, "libs/shared/node_modules", "one\n"),
        False,
    ),
    **{
        f"packages below {name}": (_made(f"{folder}/node_modules/dep"), False)
        for name, folder in (
            ("the test's folder", "app/tests"),
            ("a folder of a sibling member", "libs/shared/lib"),
            ("a folder of the root", "tools/lib"),
        )
    },
    "a second project with its own lock": (_project, True),
    "a second project with a link to outside": (
        _then(_project, _link("site/node_modules/ext", "../outside")),
        False,
    ),
    "a second project with packages below it": (
        _then(_project, _made("site/lib/node_modules/dep")),
        False,
    ),
    "a second project with a binary lock": (
        _then(_project, lambda case: write(case.repo, "site/bun.lockb", "x")),
        False,
    ),
    "a linked folder below the root with no target": (
        _then(_made("tools/lib"), _link("tools/lib/node_modules", "../nothing")),
        False,
    ),
    "a package next to the lock": (_apart(False), True),
    "a package next to the lock, below other packages": (_apart(True), False),
    "a link to a folder of a member": (
        _link("app/node_modules/dep", "libs/shared/lib"),
        True,
    ),
    "a link to a file of a member": (
        _link("app/node_modules/dep", "libs/shared/lib/index.ts"),
        True,
    ),
    "a link to a dot folder of a member": (
        _then(_made("libs/shared/.x"), _link("app/node_modules/dep", "libs/shared/.x")),
        False,
    ),
    "a link to a folder that no workspace holds": (
        _then(_made("docs"), _link("app/node_modules/dep", "docs")),
        False,
    ),
    "one more workspace": (
        _then(MANIFEST, _member("libs/more"), _commit),
        True,
    ),
    "a workspace that is missing": (_member("libs/more"), False),
    "a workspace that is gone": (
        _then(
            MANIFEST,
            _member("libs/more"),
            _commit,
            lambda case: shutil.rmtree(case.repo / "libs/more"),
        ),
        False,
    ),
    "a workspace that is a file": (
        _then(lambda case: write(case.repo, "libs/more", "x"), _member("libs/more")),
        False,
    ),
    "a workspace outside": (_member("../outside"), False),
    "a workspace behind a link": (
        _then(
            lambda case: write(case.repo, "real/more/package.json", "{}"),
            _link("way", "real"),
            _member("way/more"),
            _commit,
        ),
        False,
    ),
    "a workspace with built code": (
        lambda case: write(case.repo, "libs/shared/dist/index.js", "one\n"),
        False,
    ),
    "a workspace with built code that only the workspaces name": (
        _then(
            MANIFEST,
            lambda case: _lock(case, *MEMBERS, named_only="libs/more"),
            _commit,
            lambda case: write(case.repo, "libs/more/dist/index.js", "one\n"),
        ),
        False,
    ),
}


@pytest.mark.parametrize("name", NEAR)
@pytest.mark.parametrize("at", GATES)
def test_a_near_form_of_an_install_keeps_the_result_only_when_the_key_names_it(
    case: Case, at: str, name: str
) -> None:
    case.folder = GATES[at]
    change, kept = NEAR[name]
    change(case)
    assert [case.check(), case.check()] == [True, not kept]


@pytest.mark.parametrize("entry", ["dep", ".made"])
@pytest.mark.parametrize("place", ["app", "libs/shared", "site"])
@pytest.mark.parametrize("at", GATES)
def test_an_install_in_each_workspace_and_project_runs_the_proof_again(
    case: Case, at: str, place: str, entry: str
) -> None:
    case.folder = GATES[at]
    if place == "site":
        _project(case)
        shutil.rmtree(case.repo / "site/node_modules")
    _folder(place, entry, case)
    assert [case.check(), case.check()] == [True, False]
    os.utime(case.repo / place / "node_modules" / entry, (1, 1))
    assert [case.check(), case.check()] == [True, False]


def test_a_package_that_moves_to_another_workspace_runs_the_proof_again(
    case: Case,
) -> None:
    _folder("app", "dep", case)
    (case.repo / "libs/shared/node_modules").mkdir()
    assert [case.check(), case.check()] == [True, False]
    (case.repo / "app/node_modules/dep").rename(
        case.repo / "libs/shared/node_modules/dep"
    )
    assert case.check()


@pytest.mark.parametrize("place", ["app", "libs/shared"])
@pytest.mark.parametrize("at", GATES)
def test_a_link_to_outside_in_a_real_install_keeps_no_result(
    case: Case, at: str, place: str
) -> None:
    """The real `bun install` writes the lock and one `node_modules` in each member that has a dependency; without Bun, the same folders are made by hand."""
    case.folder = GATES[at]
    write(case.repo, "libs/core/package.json", '{"name": "core"}')
    for member, dependency in (("app", "shared"), ("libs/shared", "core")):
        manifest = {
            "name": Path(member).name,
            "dependencies": {dependency: "workspace:*"},
        }
        write(case.repo, f"{member}/package.json", json.dumps(manifest))
    if BUN:
        shutil.rmtree(case.repo / "node_modules")
        (case.repo / "bun.lock").unlink()
        command = [BUN, "install", "--linker", "isolated"]
        subprocess.run(command, cwd=case.repo, check=True, capture_output=True)
    else:
        _lock(case, *MEMBERS, "libs/core")
        _linked("app", "shared", "libs/shared", case)
        _linked("libs/shared", "core", "libs/core", case)
    commit(case.repo, "install")
    assert (case.repo / "app/node_modules/shared").is_symlink()
    assert (case.repo / "libs/shared/node_modules/core").is_symlink()
    assert [case.check(), case.check()] == [True, False]
    _linked(place, "ext", "../outside", case)
    assert [case.check(), case.check()] == [True, True]


@pytest.mark.parametrize("members", [1, 5, 20])
def test_the_gates_of_one_lock_read_its_folders_once(
    case: Case, monkeypatch: pytest.MonkeyPatch, members: int
) -> None:
    import proof_owner

    names = [f"many/m{number}" for number in range(members)]
    for name in names:
        write(case.repo, f"{name}/package.json", "{}")
        _linked(name, "zod", ZOD, case)
    _lock(case, *names)
    commit(case.repo, "many")
    listed_names(case.repo)
    reads: list[str] = []
    scan = os.scandir

    def scandir(path: str | os.PathLike[str]) -> object:
        reads.append(os.fspath(path))
        return scan(path)

    monkeypatch.setattr(os, "scandir", scandir)
    gate = cast(Gate, {"name": "t", "role": "tests", "command": ["bun", "test"]})
    counts: list[int] = []
    with project_files.keeping("references"):
        for path in (".", names[0]):
            group = {"path": path, "language": "javascript", "checks": [gate]}
            proof_owner._held_packages(case.repo, cast(Group, group), gate, "")
            counts.append(len(reads))
    assert counts[0] == counts[1]
    assert sum(f"/{names[0]}/node_modules" in read for read in reads) == 1
