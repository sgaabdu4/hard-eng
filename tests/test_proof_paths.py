"""A proof is kept only when the install that the key judged is the one that the run uses, from any process folder (#1634)."""

import json
import os
import re
import shutil
import subprocess
from collections.abc import Callable
from itertools import product
from pathlib import Path
from typing import cast

import proof_packages
import pytest
import regression_commands
from gate_config import Gate, Group
from test_plan_order import write
from test_proof_kept import LOCKS, RECORDS, SITE, Case, Change, dart_records
from test_proof_packages import INSTALLS, TOOLS, VENV, _moved, _packages

ENVIRONMENT = "UV_PROJECT_ENVIRONMENT"


@pytest.fixture
def case(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> Callable[[str], Case]:
    """A project whose check starts in a folder with a real environment and package cache of its own."""

    def make(language: str) -> Case:
        project = Case(repository, language, monkeypatch, tmp_path / "tools")
        for name in (ENVIRONMENT, "VIRTUAL_ENV"):
            monkeypatch.delenv(name, raising=False)
        _packages(project)
        write(repository, f"{VENV}/bin/pytest", "#!/bin/sh\n")
        (repository / VENV / "bin/pytest").chmod(0o755)
        decoy = tmp_path / "decoy"
        shutil.copytree(repository / VENV, decoy / ".venv")
        monkeypatch.chdir(decoy)
        return project

    return make


def _shell(text: str) -> Change:
    def change(case: Case) -> None:
        case.command = ["sh", "-c", text.replace("ROOT", str(case.repo))]

    return change


def _command(*words: str) -> Change:
    return lambda case: setattr(case, "command", [*words])


def _process(name: str, value: str) -> Change:
    def change(case: Case) -> None:
        case.command = ["uv", "run", "pytest"]
        case.patch.setenv(name, value.replace("ROOT", str(case.repo)))

    return change


NAMES: dict[str, tuple[Change, bool]] = {
    "no name": (_command("uv", "run", "pytest"), True),
    "absolute": (_shell(f"{ENVIRONMENT}=ROOT/{VENV} uv run pytest"), True),
    "relative": (_shell(f"{ENVIRONMENT}=.venv uv run pytest"), True),
    "relative with a dot": (_shell(f"{ENVIRONMENT}=./.venv uv run pytest"), True),
    "relative from the root": (_shell(f"{ENVIRONMENT}={VENV} uv run pytest"), False),
    "a script variable": (
        _shell(f'E=ROOT/app; {ENVIRONMENT}="$E/.venv" uv run pytest'),
        True,
    ),
    "the script's folder": (_shell(f'{ENVIRONMENT}="$PWD/.venv" uv run pytest'), True),
    "process, absolute": (_process(ENVIRONMENT, f"ROOT/{VENV}"), True),
    "process, relative": (_process(ENVIRONMENT, ".venv"), True),
    "process, a folder variable": (_process(ENVIRONMENT, "$PWD/.venv"), False),
    "process, by a way back": (_process(ENVIRONMENT, "lib/../.venv"), False),
}


def _interpreter(case: Case) -> None:
    """The environment as uv makes it: its Python is a link to an interpreter outside."""
    program = case.repo / VENV / "bin/python"
    program.rename(case.repo.parent / "outside/python3.13")
    program.symlink_to(case.repo.parent / "outside/python3.13")
    program.with_name("python3").symlink_to("python")


def _linked_program(case: Case) -> None:
    program = case.repo / VENV / "bin/pytest"
    program.rename(case.repo.parent / "outside/pytest")
    program.symlink_to(case.repo.parent / "outside/pytest")


STATES: dict[str, tuple[Change, bool]] = {
    "real folders": (lambda case: None, True),
    "a linked interpreter": (_interpreter, True),
    "a linked program": (_linked_program, False),
    "a linked folder of programs": (_moved(f"{VENV}/bin", "../other/bin"), False),
    **{
        name: (change, kept)
        for name, (language, change, kept) in INSTALLS.items()
        if language == "python" and "named" not in name
    },
}
TABLE = {f"{name}; {state}": (name, state) for name, state in product(NAMES, STATES)}


@pytest.mark.parametrize("cell", TABLE)
def test_only_the_real_default_environment_keeps_the_result(
    case: Callable[[str], Case], cell: str
) -> None:
    name, state = TABLE[cell]
    project = case("python")
    (naming, own), (change, real) = NAMES[name], STATES[state]
    change(project)
    naming(project)
    assert [project.check(), project.check()] == [True, not (own and real)]


@pytest.mark.parametrize("name", NAMES)
def test_an_environment_that_becomes_a_link_runs_the_proof_again(
    case: Callable[[str], Case], name: str
) -> None:
    project = case("python")
    naming, own = NAMES[name]
    naming(project)
    assert [project.check(), project.check()] == [True, not own]
    _moved(VENV, "../other/.venv")(project)
    assert [project.check(), project.check()] == [True, True]


@pytest.mark.parametrize("name", [name for name, (_, own) in NAMES.items() if own])
def test_the_run_starts_in_the_environment_that_the_key_judged(
    case: Callable[[str], Case], name: str
) -> None:
    project = case("python")
    NAMES[name][0](project)
    gate = cast(Gate, {"name": "t", "role": "tests", "command": project.command})
    group = cast(Group, {"path": "app", "language": "python", "checks": [gate]})
    root = project.repo
    built = regression_commands.build_run(
        root, root, group, gate, project.test, "tax", "test_tax"
    )
    assert built is not None
    command, env, _ = built
    named = re.findall(rf"{ENVIRONMENT}=(\S+)", " ".join(command))
    assert {env[ENVIRONMENT], *named} == {str(root / VENV)}


SUBS = ("a real folder", "a folder with a linked environment", "a linked folder")


def _sub(kind: str, words: tuple[str, ...]) -> Change:
    """The command names a project folder next to the package."""

    def change(case: Case) -> None:
        shutil.copytree(case.repo / VENV, case.repo / "sub/.venv")
        case.command = [*words]
        if kind != SUBS[0]:
            moved = "sub/.venv" if kind == SUBS[1] else "sub"
            _moved(moved, f"../other/{moved}")(case)

    return change


def _setup(case: Case) -> None:
    write(case.repo, "app/env.sh", f"export {ENVIRONMENT}=/elsewhere\n")
    case.command = ["sh", "-c", ". ./env.sh && uv run pytest"]


FORMS: dict[str, tuple[Change, bool]] = {
    **{
        f"uv run {flags} pytest": (_command("uv", "run", *flags.split(), "pytest"), own)
        for flags, own in {
            "--no-sync": True,
            "--frozen --offline": True,
            "--locked --group dev": True,
            "--extra=test --all-groups": True,
            "python -m": True,
            "--active": False,
            "--isolated": False,
            "--no-project": False,
            "--with six": False,
            "-w six": False,
            "--python 3.12": False,
            "--project .": False,
            "--group ../x": False,
            "other": False,
            "python -m other": False,
            "pytest other": False,
        }.items()
    },
    "uv tool run pytest": (_command("uv", "tool", "run", "pytest"), False),
    "uvx pytest": (_command("uvx", "pytest"), False),
    "pytest": (_command("pytest"), False),
    ".venv/bin/pytest": (_command(".venv/bin/pytest"), False),
    "./.venv/bin/pytest": (_command("./.venv/bin/pytest"), False),
    "VIRTUAL_ENV=.venv pytest": (_shell("VIRTUAL_ENV=.venv pytest"), False),
    "a folder change": (_shell("cd tests && uv run pytest"), False),
    "a script that runs first": (_setup, False),
    **{
        f"variable {name}": (_process(name, "."), False)
        for name in ("UV_PROJECT", "UV_WORKING_DIR", "UV_ISOLATED", "UV_NO_PROJECT")
    },
    **{
        f"{' '.join(words)}, {kind}": (_sub(kind, words), False)
        for kind, words in product(
            SUBS,
            (
                ("uv", "--project", "../sub", "run", "pytest"),
                ("uv", "run", "--project=../sub", "pytest"),
                ("uv", "--directory", "../sub", "run", "pytest"),
                ("sh", "-c", f"{ENVIRONMENT}=.venv uv --project ../sub run pytest"),
                ("sh", "-c", f"{ENVIRONMENT}=.venv uv --directory ../sub run pytest"),
            ),
        )
    },
}


@pytest.mark.parametrize("linked", [False, True], ids=["real", "linked"])
@pytest.mark.parametrize("form", FORMS)
def test_only_a_closed_form_of_the_command_keeps_the_result(
    case: Callable[[str], Case], form: str, linked: bool
) -> None:
    project = case("python")
    change, own = FORMS[form]
    change(project)
    if linked:
        _moved(VENV, "../other/.venv")(project)
    assert [project.check(), project.check()] == [True, linked or not own]


@pytest.mark.parametrize("name", [name for name, (_, own) in NAMES.items() if own])
def test_a_checkout_behind_a_link_keeps_the_result_for_each_name(
    case: Callable[[str], Case], name: str
) -> None:
    project = case("python")
    STATES["Python, a package is a link in the environment"][0](project)
    linked = project.repo.parent / "way"
    linked.symlink_to(project.repo)
    project.repo = linked
    NAMES[name][0](project)
    assert [project.check(), project.check()] == [True, False]


def test_the_link_check_judges_only_an_absolute_path_of_the_checkout(
    case: Callable[[str], Case],
) -> None:
    root = case("python").repo
    covered = proof_packages.Covered(root)
    assert covered.real(root / "app/lib/..") == root / "app"
    for path in (Path("app"), root.parent / "outside", root / "linked/../repo/app"):
        os.chdir(root)
        with pytest.raises(proof_packages.Unnamed):
            covered.real(path)


@pytest.mark.parametrize("language", LOCKS)
def test_a_relative_checkout_path_keeps_no_result(
    case: Callable[[str], Case], language: str
) -> None:
    project = case(language)
    project.repo = Path(os.path.relpath(project.repo))
    assert [project.check(), project.check()] == [True, True]


@pytest.mark.parametrize("language", LOCKS)
def test_a_relative_folder_of_programs_keeps_no_result(
    case: Callable[[str], Case], language: str
) -> None:
    project = case(language)
    project.patch.setenv("PATH", f"{os.environ['PATH']}{os.pathsep}early")
    assert [project.check(), project.check()] == [True, True]


def test_an_editable_package_with_a_relative_address_keeps_no_result(
    case: Callable[[str], Case],
) -> None:
    project = case("python")
    data = {"url": "file:lib", "dir_info": {"editable": True}}
    project.patch.chdir(project.repo / VENV)
    write(project.repo, f"{SITE}/six-1.dist-info/direct_url.json", json.dumps(data))
    assert [project.check(), project.check()] == [True, True]


CACHE = "../cache/hosted/pub.dev/path-1.0.0"
ADDRESSES = {
    "absolute": ("file://{}", True),
    "absolute with one slash": ("file:{}", False),
    "absolute with no scheme": ("{}", False),
    "of a host": ("file://localhost{}", False),
    "relative": (f"../../{CACHE}", False),
    "relative with a dot": (f"./../../{CACHE}", False),
    "a variable": ("$PUB_CACHE/hosted/pub.dev/path-1.0.0", False),
}
HOSTED = ("a folder", "a link to outside", "a link to inside")


@pytest.mark.parametrize("kind", HOSTED)
@pytest.mark.parametrize("name", ADDRESSES)
def test_only_an_absolute_address_of_a_real_hosted_package_keeps_the_result(
    case: Callable[[str], Case], name: str, kind: str
) -> None:
    project = case("dart")
    place = Path(os.path.normpath(project.repo / CACHE))
    place.parent.mkdir(parents=True)
    if kind == HOSTED[0]:
        place.mkdir()
    else:
        side = project.repo.parent if kind == HOSTED[1] else project.repo
        (side / "held").mkdir()
        place.symlink_to(side / "held")
    text, absolute = ADDRESSES[name]
    write(project.repo, RECORDS, dart_records(path=text.format(place)))
    kept = absolute and kind == HOSTED[0]
    assert [project.check(), project.check()] == [True, not kept]


@pytest.mark.parametrize("linked", [False, True], ids=["real", "linked"])
def test_a_relative_package_cache_of_the_real_dart_keeps_no_result(
    case: Callable[[str], Case], linked: bool
) -> None:
    """`dart pub get` writes a relative address for a relative `PUB_CACHE`; without Dart, the same records are written by hand."""
    project = case("dart")
    app, cache = project.repo / "app", project.repo / ".pub-cache"
    spec = "name: {}\nversion: 1.0.0\nenvironment:\n  sdk: ^3.5.0\n"
    held = (
        project.repo.parent / "held" if linked else cache / "hosted/pub.dev/path-1.0.0"
    )
    write(held, "pubspec.yaml", spec.format("path"))
    if linked:
        (cache / "hosted/pub.dev").mkdir(parents=True)
        (cache / "hosted/pub.dev/path-1.0.0").symlink_to(held)
    write(cache, "hosted-hashes/pub.dev/path-1.0.0.sha256", "0" * 64)
    write(app, "pubspec.yaml", spec.format("app") + "dependencies:\n  path: 1.0.0\n")
    if tool := TOOLS["dart"]:
        (project.repo / LOCKS["dart"]).unlink()
        project.patch.setenv("PUB_CACHE", "../.pub-cache")
        command = [tool, "pub", "get", "--offline"]
        subprocess.run(command, cwd=app, check=True, capture_output=True)
    else:
        address = "../../.pub-cache/hosted/pub.dev/path-1.0.0"
        write(project.repo, RECORDS, dart_records(path=address))
    assert '"../../.pub-cache/' in (project.repo / RECORDS).read_text()
    assert [project.check(), project.check()] == [True, True]
