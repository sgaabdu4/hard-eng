"""A regression proof that passed runs again only when one of its inputs changed (#1634, #1649)."""

import json
import os
import platform
import shutil
import subprocess
import sys
from collections.abc import Callable
from functools import partial
from pathlib import Path
from typing import cast

import gate_cache
import project_files
import pytest
import regression_red
from conftest import commit, git
from gate_config import Gate, Group, listed_names
from plan_order import RegressionCandidate, order_problem
from test_plan_order import PLAN, write
from test_regression_owed import PROVED, _ci_check, _one, _owed
from test_regression_red import _python_group, _setup_calc_fix, _write_py_report

RED = (
    "from src.calc import total\n\ndef test_tax() -> None:\n    assert total(2) == 4\n"
)
FIXED = "def total(x: int) -> int:\n    return x * 2\n"
KEPT = (
    "Hard Eng: regression proofs: 1 proved (1 from an earlier check), 0 failed, 0 owed."
)
FAILED = "Hard Eng: regression proofs: 0 proved, 1 failed, 0 owed."
PATHS = {
    "python": ("app/tests/test_calc.py", "app/calc.py", "def test_tax(): pass\n"),
    "javascript": ("app/tests/calc.test.ts", "app/calc.ts", 'test("tax", () => {})\n'),
    "dart": ("app/test/calc_test.dart", "app/lib/calc.dart", "void main() {}\n"),
    "swift": ("app/Tests/AppTests/CalcTests.swift", "app/calc.swift", "func tax()\n"),
}
COMMANDS = {
    "python": ["uv", "run", "pytest", "--flag=$PROOF_FLAG"],
    "javascript": ["bun", "test", "--flag=$PROOF_FLAG"],
    "dart": ["dart", "test", "--flag=$PROOF_FLAG"],
    "swift": ["swift", "test"],
}
LOCKS = {
    "python": "app/uv.lock",
    "javascript": "app/bun.lock",
    "dart": "app/pubspec.lock",
}
PATCHED = '{"patchedDependencies": {"zod@1.0.0": "fixes/zod.patch"}}'
SITE = "app/.venv/lib/python3.13/site-packages"
RECORDS = "app/.dart_tool/package_config.json"
TOOLS = {name: shutil.which(name) for name in ("bun", "dart")}


def bun_lock(*entries: list[object], sha: str = "A") -> str:
    zod: list[object] = ["zod@1.0.0", "", {"os": "x"}, f"sha512-{sha * 86}=="]
    held = {str(entry[0]).split("@")[0]: entry for entry in (zod, *entries)}
    spaces: dict[str, object] = {"": {"name": "app"}}
    return json.dumps({"lockfileVersion": 2, "workspaces": spaces, "packages": held})


def dart_entry(source: str, description: object) -> dict[str, object]:
    return {"source": source, "description": description, "version": "1.0.0"}


def dart_lock(sha: str = "0", **entries: object) -> str:
    named = {"name": "path", "sha256": sha * 64, "url": "https://pub.dev"}
    return json.dumps({"packages": {"path": dart_entry("hosted", named), **entries}})


def dart_records(generator: str = "3", **uris: str) -> str:
    hosted = "file:///cache/hosted/pub.dev/path-1.0.0"
    found = {"app": "../", "path": hosted, **uris}
    packages = [{"name": name, "rootUri": uri} for name, uri in found.items()]
    return json.dumps({"packages": packages, "generatorVersion": generator})


def uv_lock(*sources: str, sha: str = "0") -> str:
    wheel = f'[{{ url = "https://x/six.whl", hash = "sha256:{sha * 64}" }}]'
    six = f'source = {{ registry = "https://pypi.org/simple" }}\nwheels = {wheel}'
    rows = ['source = { virtual = "." }', six, *sources]
    return "version = 1\n" + "".join(
        f'[[package]]\nname = "p{number}"\nversion = "1"\n{row}\n'
        for number, row in enumerate(rows)
    )


VALID = {"python": uv_lock, "javascript": bun_lock, "dart": dart_lock}


@pytest.fixture
def starts(monkeypatch: pytest.MonkeyPatch) -> list[str]:
    """Each proof tree and each test run that a check starts."""
    seen: list[str] = []
    real_git, real_run = regression_red._git, regression_red.run_in_group

    def git_call(root: Path, *args: str) -> object:
        if args[2:4] == ("worktree", "add"):
            seen.append("tree")
        return real_git(root, *args)

    def run(*args: object, **keywords: object) -> object:
        seen.append("test")
        return cast(Callable[..., object], real_run)(*args, **keywords)

    monkeypatch.setattr(regression_red, "_git", git_call)
    monkeypatch.setattr(regression_red, "run_in_group", run)
    return seen


Check = Callable[[], tuple[bool, list[str]]]


@pytest.fixture
def real_check(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> Callable[..., Check]:
    def make(path: str, body: str = RED) -> Check:
        write(repository, ".gitignore", "__pycache__/\n")
        write(repository, "src/other.py", "A = 1\n")
        write(repository, "uv.lock", uv_lock())
        write(repository, "pyproject.toml", '[project]\nname = "app"\n')
        base, _ = _setup_calc_fix(repository, body, FIXED)
        groups = [_python_group()]
        if path == "local":
            _write_py_report(repository, "tests/test_calc.py", ["test_tax"])

        def local() -> tuple[bool, list[str]]:
            import proof_owner

            listed_names(repository)
            monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check"])
            capsys.readouterr()
            with project_files.keeping("references"):
                assert order_problem(repository, base) is None
                found = proof_owner.check_regressions(
                    repository, base, groups, [], None
                )
            return bool(found), capsys.readouterr().out.splitlines()

        def ci() -> tuple[bool, list[str]]:
            listed_names(repository)
            code, out = _ci_check(repository, base, groups, monkeypatch, capsys)
            return bool(code), [
                line
                for line in out
                if line.startswith(("Hard Eng: regression", "FAIL"))
            ]

        return local if path == "local" else ci

    return make


@pytest.mark.parametrize("path", ["local", "ci"])
def test_a_second_equal_check_starts_nothing(
    real_check: Callable[..., Check], starts: list[str], path: str
) -> None:
    check = real_check(path)
    assert check() == (False, [PROVED])
    first = ["test"] if path == "ci" else []
    assert starts == [*first, "tree", "test"]
    starts.clear()
    failed, out = check()
    assert (failed, starts, len(out)) == (False, [], 1)
    assert out[0].startswith("Hard Eng: regression proofs: 1 proved")


@pytest.mark.parametrize("path", ["local", "ci"])
def test_the_count_line_names_kept_proofs(
    real_check: Callable[..., Check], path: str
) -> None:
    check = real_check(path)
    assert [check()[1], check()[1], check()[1]] == [[PROVED], [KEPT], [KEPT]]


@pytest.mark.parametrize("path", ["local", "ci"])
def test_a_wrong_row_fails_in_each_check(
    real_check: Callable[..., Check], starts: list[str], path: str
) -> None:
    check = real_check(path, RED.replace("total(2) == 4", "total(0) == 0"))
    first = check()
    assert first[0]
    assert "it does not reproduce the bug." in first[1][0]
    assert first[1][-1] == FAILED
    ran = starts.copy()
    assert [check(), check()] == [first, first]
    assert "tree" in ran
    assert starts.count("tree") == 3


class Case:
    """One candidate of one language in a project folder, with the proof run replaced by a counter."""

    def __init__(
        self, repo: Path, language: str, monkeypatch: pytest.MonkeyPatch, tools: Path
    ) -> None:
        self.repo, self.language, self.patch = repo, language, monkeypatch
        self.test, self.source, body = PATHS[language]
        self.tools, self.runs = tools, 0
        self.problems: list[str] = []
        self.during: Callable[[], None] = lambda: None
        self.owes = False
        self.command = COMMANDS[language].copy()
        self.folder = "app"
        self.node = "test_tax"
        self.files = {self.source}
        monkeypatch.setenv("PROOF_FLAG", "1")
        for name in ("bun", "dart", "flutter"):
            self.tool(name, "1")
        monkeypatch.setenv("PATH", f"{tools}{os.pathsep}{os.environ['PATH']}")
        write(
            repo, ".gitignore", ".venv/\n.dart_tool/\n*.g.dart\nnode_modules/\n.env\n"
        )
        for name in ("pyproject.toml", "package.json", "pubspec.yaml", "Package.swift"):
            write(repo, f"app/{name}", PATCHED if name.endswith("json") else "\n")
        write(repo, "app/fixes/zod.patch", "one\n")
        write(repo, "app/lib/l10n/app_en.arb", "{}\n")
        for name, lock in LOCKS.items():
            write(repo, lock, VALID[name]())
        self.python()
        write(repo, RECORDS, dart_records())
        write(repo, "app/lib/model.g.dart", "one\n")
        (repo / "app/node_modules/zod").mkdir(parents=True)
        write(repo, self.source, "old\n")
        write(repo, "app/tests/old_test.py", "old\n")
        write(repo, "notes.md", "one\n")
        commit(repo, "base")
        write(repo, PLAN, "plan\n")
        write(repo, self.test, body)
        write(repo, "app/tests/conftest.py", "\n")
        self.before = commit(repo, "test")
        write(repo, self.source, "new\n")
        self.fix = commit(repo, "fix")

    def tool(self, name: str, version: str) -> None:
        write(self.tools, name, f"#!/bin/sh\necho {version}\n")
        (self.tools / name).chmod(0o755)

    def python(self, version: str = "3.13.1") -> None:
        write(self.repo, "app/.venv/pyvenv.cfg", "version_info = 3.13\n")
        write(self.repo, "app/.venv/bin/python", f"#!/bin/sh\necho {version}\n")
        (self.repo / "app/.venv/bin/python").chmod(0o755)
        write(self.repo, f"{SITE}/six-1.dist-info/RECORD", "six.py,sha256=1,1\n")

    def check(self) -> bool:
        """Whether this check ran the proof."""
        import proof_owner

        gate = cast(Gate, {"name": "tests", "role": "tests", "command": self.command})
        group = {"path": self.folder, "language": self.language, "checks": [gate]}
        cand = RegressionCandidate(
            self.test, "tax", self.node, frozenset(self.files), self.fix
        )
        before = self.runs
        listed_names(self.repo)

        def ran(*_args: object) -> list[str]:
            self.runs += 1
            self.during()
            return self.problems

        self.patch.setattr(regression_red, "_run_group", ran)

        def passed(*args: object, **_keywords: object) -> object:
            return args[4]

        self.patch.setattr(regression_red, "resolve_head_node", passed)
        self.patch.setattr(sys, "argv", ["hard-eng.py", "check"])
        base = git(self.repo, "rev-parse", "HEAD")
        with project_files.keeping("references"):
            project_files.KEPT["references"][
                ("regression_targets", str(self.repo), base)
            ] = [cand]
            proof_owner.check_regressions(
                self.repo, base, [cast(Group, group)], [], None
            )
        return self.runs > before


@pytest.fixture
def case(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> Callable[[str], Case]:
    return lambda language: Case(repository, language, monkeypatch, tmp_path / "tools")


def _other_tree(case: Case) -> None:
    write(case.repo, "notes.md", "two\n")
    git(case.repo, "add", "notes.md")
    tree = git(case.repo, "write-tree")
    parent = git(case.repo, "commit-tree", tree, "-p", case.before, "-m", "x")
    fixed = git(case.repo, "rev-parse", f"{case.fix}^{{tree}}")
    case.fix = git(case.repo, "commit-tree", fixed, "-p", parent, "-m", "fix")


def _test_in_the_fix(case: Case) -> None:
    case.files.add(case.test)


def _set(name: str, value: object) -> Callable[[Case], None]:
    return lambda case: setattr(case, name, value)


def _variable(name: str, case: Case) -> None:
    case.patch.setenv(name, "1")


def _file(name: str, text: str = "two\n") -> Callable[[Case], None]:
    return lambda case: write(case.repo, name, text)


Change = Callable[[Case], None]
SHARED: dict[str, Change] = {
    "hook code": lambda case: case.patch.setitem(
        gate_cache.VERDICTS, gate_cache.HOOKS, "other"
    ),
    "commit before the fix": _other_tree,
    "overlaid file": lambda case: write(case.repo, case.test, "changed\n"),
    "overlaid file mode": lambda case: (case.repo / case.test).chmod(0o755),
    "deleted overlaid file": lambda case: (
        case.repo / "app/tests/old_test.py"
    ).unlink(),
    "target path": lambda case: (
        write(case.repo, f"app/tests/x/{Path(case.test).name}", "x\n"),
        setattr(case, "test", f"app/tests/x/{Path(case.test).name}"),
    )[1],
    "target node": _set("node", "test_other"),
    "target files": lambda case: case.files.add("notes.md"),
    "test inside the fix": _test_in_the_fix,
    "gate command": lambda case: case.command.append("--bail"),
    "settings file": _file("app/pyproject.toml", "[tool.x]\n"),
    "system": lambda case: case.patch.setattr(platform, "system", lambda: "Other"),
    "machine": lambda case: case.patch.setattr(platform, "machine", lambda: "other"),
    "variable that the gate names": lambda case: case.patch.setenv("PROOF_FLAG", "2"),
    **{
        f"variable {name}": partial(_variable, name)
        for name in (
            *("UV_X", "PYTEST_X", "PYTHONX", "BUN_X"),
            *("NODE_X", "DART_X", "FLUTTER_X", "PUB_X"),
        )
    },
}
OWN: dict[str, dict[str, Change]] = {
    "python": {
        "lockfile": _file(LOCKS["python"], uv_lock(sha="1")),
        "installed package": _file(f"{SITE}/six-1.dist-info/RECORD"),
        "new package": _file(f"{SITE}/new-1.dist-info/RECORD"),
        "runtime": lambda case: case.python("3.13.2"),
    },
    "javascript": {
        "lockfile": _file(LOCKS["javascript"], bun_lock(sha="B")),
        "package patch": _file("app/fixes/zod.patch"),
        "package manifest": _file("app/package.json", '{"name": "app"}'),
        "installed version": _file("app/node_modules/zod/package.json", "{}"),
        "runtime": lambda case: case.tool("bun", "2"),
    },
    "dart": {
        "lockfile": _file(LOCKS["dart"], dart_lock("1")),
        "package record": _file(RECORDS, dart_records("4")),
        "build record": _file("app/.dart_tool/build/asset_graph.json"),
        "ignored generated file": _file("app/lib/model.g.dart"),
        "source of a generated file": _file("app/lib/other.dart"),
        "translation": _file("app/lib/l10n/app_en.arb"),
        "runtime": lambda case: case.tool("dart", "2"),
    },
}
CHANGES = {
    f"{language}, {part}": (language, change)
    for language, own in OWN.items()
    for part, change in {**SHARED, **own}.items()
}


@pytest.mark.parametrize("name", CHANGES)
def test_each_changed_input_runs_the_proof_again(
    case: Callable[[str], Case], name: str
) -> None:
    language, change = CHANGES[name]
    project = case(language)
    assert [project.check(), project.check()] == [True, False]
    change(project)
    assert [project.check(), project.check()] == [True, False]


def test_a_changed_package_folder_runs_the_proof_again(
    case: Callable[[str], Case],
) -> None:
    project = case("python")
    write(project.repo, "uv.lock", uv_lock())
    write(project.repo, "pyproject.toml", "\n")
    project.patch.setenv("UV_PROJECT_ENVIRONMENT", str(project.repo / "app/.venv"))
    assert [project.check(), project.check()] == [True, False]
    project.folder = "."
    assert [project.check(), project.check()] == [True, False]


def test_a_variable_of_a_script_in_another_folder_runs_the_proof_again(
    case: Callable[[str], Case],
) -> None:
    project = case("javascript")
    script = {"scripts": {"unit": "bun test --flag=$INNER_FLAG"}}
    write(project.repo, "app/package.json", json.dumps(script))
    project.folder, project.command = ".", ["bun", "--cwd=app", "run", "unit"]
    project.patch.setenv("INNER_FLAG", "1")
    assert [project.check(), project.check()] == [True, False]
    project.patch.setenv("INNER_FLAG", "2")
    assert [project.check(), project.check()] == [True, False]


def _amend_plan(case: Case) -> None:
    write(case.repo, PLAN, "plan, amended\n")
    git(case.repo, "add", PLAN)
    git(case.repo, "commit", "--amend", "--quiet", "--no-edit")


def _commit_other(case: Case) -> None:
    write(case.repo, "notes.md", "two\n")
    commit(case.repo, "notes")


def _other_variable(case: Case) -> None:
    case.patch.setenv("TERM_SESSION_ID", "another terminal")


@pytest.mark.parametrize("language", OWN)
@pytest.mark.parametrize("change", [_amend_plan, _commit_other, _other_variable])
def test_no_changed_input_keeps_the_result(
    case: Callable[[str], Case], language: str, change: Change
) -> None:
    project = case(language)
    assert project.check()
    change(project)
    assert not project.check()


def test_a_plan_amend_starts_no_test_under_ci_ownership(
    repository: Path, real_check: Callable[..., Check], starts: list[str]
) -> None:
    check = real_check("ci")
    check()
    starts.clear()
    write(repository, PLAN, (repository / PLAN).read_text() + "\nMore.\n")
    git(repository, "add", PLAN)
    git(repository, "commit", "--amend", "--quiet", "--no-edit")
    assert (check(), starts) == ((False, [KEPT]), [])


@pytest.mark.parametrize("changed", ["src/other.py", "src/untracked.py"])
def test_a_changed_checkout_runs_the_head_test_and_keeps_the_proof(
    repository: Path, real_check: Callable[..., Check], starts: list[str], changed: str
) -> None:
    check = real_check("ci")
    write(repository, changed, "A = 1\n")
    check()
    starts.clear()
    write(repository, changed, "A = 2\n")
    assert (check(), starts) == ((False, [KEPT]), ["test"])


@pytest.mark.parametrize("text", ["{", '{"format": 1, "key": "foreign"}', "[]"])
def test_a_corrupt_or_foreign_entry_runs_the_proof(
    repository: Path, real_check: Callable[..., Check], starts: list[str], text: str
) -> None:
    check = real_check("ci")
    check()
    kept = [
        path
        for kind in ("proof-*.json", "head-*.json")
        for path in gate_cache.store(repository).glob(kind)
    ]
    assert len(kept) == 2
    for path in kept:
        path.write_text(text)
    starts.clear()
    assert (check(), starts) == ((False, [PROVED]), ["test", "tree", "test"])


def test_only_a_proved_result_is_kept(
    repository: Path,
    case: Callable[[str], Case],
) -> None:
    project = case("python")
    project.problems = ["failed"]
    assert [project.check(), project.check()] == [True, True]
    project.problems = []

    def stop() -> None:
        raise KeyboardInterrupt

    project.during = stop
    with pytest.raises(KeyboardInterrupt):
        project.check()
    project.during = _file(project.test, "edited during the run\n").__get__(project)
    assert project.check()
    write(repository, project.test, PATHS["python"][2])
    project.during = lambda: None
    assert [project.check(), project.check()] == [True, False]


def test_an_install_during_the_run_keeps_no_result(case: Callable[[str], Case]) -> None:
    project = case("javascript")
    project.during = _file("app/node_modules/zod/package.json", "{}").__get__(project)
    assert [project.check(), project.check(), project.check()] == [True, True, False]


def test_an_owed_proof_runs_again(
    repository: Path, real_check: Callable[..., Check], monkeypatch: pytest.MonkeyPatch
) -> None:
    def owes(
        _root: Path, _before: str, items: list[regression_red.Target], _limit: float
    ) -> list[str]:
        for item in items:
            assert item.on_missing is not None
            item.on_missing("gave no result")
        return []

    monkeypatch.setattr(regression_red, "_run_group", owes)
    check = real_check("ci")
    first = check()
    assert "gave no result" in first[1][0]
    assert first[1][1].endswith("0 proved, 0 failed, 1 owed.")
    assert check() == first
    assert not [*gate_cache.store(repository).glob("proof-*.json")]


@pytest.fixture
def counts(monkeypatch: pytest.MonkeyPatch) -> list[list[str]]:
    """The processes that the proofs of each check start."""
    import proof_owner

    found: list[list[str]] = []
    real = cast(Callable[..., object], subprocess.Popen)
    proofs = cast(Callable[..., list[str]], proof_owner.check_regressions)

    def counting(args: list[str], *rest: object, **keywords: object) -> object:
        known = ("rev-parse", "diff", "ls-files", "add", "remove")
        found[-1].append(next((word for word in args if word in known), "test"))
        return real(args, *rest, **keywords)

    def watched(*args: object) -> list[str]:
        found.append([])
        with monkeypatch.context() as patch:
            patch.setattr(subprocess, "Popen", counting)
            return proofs(*args)

    monkeypatch.setattr(proof_owner, "check_regressions", watched)
    return found


@pytest.mark.parametrize("path", ["local", "ci"])
def test_a_check_starts_no_process_for_its_key(
    repository: Path,
    real_check: Callable[..., Check],
    counts: list[list[str]],
    path: str,
) -> None:
    check = real_check(path)
    check()
    check()
    test = repository / "tests/test_calc.py"
    test.write_text(test.read_text() + "\n# changed\n")
    check()
    # Without a store, one check starts the same six, and one more test at the head under CI ownership.
    asks, head = ["diff", "ls-files", "rev-parse"], ["test"] if path == "ci" else []
    run = sorted([*asks, *head, "add", "test", "remove"])
    assert [sorted(started) for started in counts] == [run, asks, run]


def test_a_failing_head_starts_only_its_test(
    repository: Path, real_check: Callable[..., Check], counts: list[list[str]]
) -> None:
    check = real_check("ci")
    check()
    write(repository, "src/calc.py", "def total(x: int) -> int:\n    return 0\n")
    assert [check()[0], check()[0]] == [True, True]
    assert counts[1:] == [["test"], ["test"]]


def _outside_link(case: Case) -> None:
    (case.repo.parent / "zod").mkdir()
    (case.repo / "app/node_modules/zod").rmdir()
    (case.repo / "app/node_modules/zod").symlink_to(case.repo.parent / "zod")


def _outside_editable(case: Case) -> None:
    data = {"url": case.repo.parent.as_uri(), "dir_info": {"editable": True}}
    write(case.repo, f"{SITE}/six-1.dist-info/direct_url.json", json.dumps(data))


def _no_environment(case: Case) -> None:
    (case.repo / "app/.venv").rename(case.repo / "app/gone")


NO_NAME: dict[str, tuple[str, Change]] = {
    "Swift": ("swift", lambda _case: None),
    "no Python environment": (
        "python",
        _no_environment,
    ),
    "system packages": (
        "python",
        _file("app/.venv/pyvenv.cfg", "include-system-site-packages = true\n"),
    ),
    "editable package outside": ("python", _outside_editable),
    "path file outside": ("python", _file(f"{SITE}/x.pth", "/\n")),
    "no Bun lockfile": (
        "javascript",
        lambda case: (case.repo / LOCKS["javascript"]).unlink(),
    ),
    "linked Bun package outside": ("javascript", _outside_link),
    "no Dart lockfile": ("dart", lambda case: (case.repo / LOCKS["dart"]).unlink()),
    "browser": ("dart", lambda case: case.command.append("--platform=chrome")),
    "Poetry": ("python", lambda case: case.command.insert(0, "poetry")),
    "no runtime": (
        "python",
        lambda case: (case.repo / "app/.venv/bin/python").unlink(),
    ),
}


@pytest.mark.parametrize("name", NO_NAME)
def test_an_unnamed_input_keeps_no_result(
    case: Callable[[str], Case], monkeypatch: pytest.MonkeyPatch, name: str
) -> None:
    monkeypatch.delenv("VIRTUAL_ENV", raising=False)
    language, change = NO_NAME[name]
    project = case(language)
    change(project)
    assert [project.check(), project.check()] == [True, True]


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


@pytest.mark.parametrize("blocked", [False, True])
def test_owed_candidates_rank_each_gate_once(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    blocked: bool,
) -> None:
    write(repository, "package.json", '{"scripts": {"test:coverage": "bun test"}}')
    fix = commit(repository, "fix")
    groups = _one("javascript", ["bun", "run", "test:coverage"])
    if blocked:
        groups[0]["checks"].append({**groups[0]["checks"][0], "name": "more"})
    ranked: list[str] = []
    real = regression_red._gate_path_score

    def score(root: Path, group: Group, gate: Gate, rel: object) -> int:
        ranked.append(f"{rel} {gate['name']}")
        return cast(Callable[..., int], real)(root, group, gate, rel)

    monkeypatch.setattr(regression_red, "_gate_path_score", score)
    reads: list[Path] = []
    read = Path.read_text

    def reading(path: Path, *args: str, **keywords: str) -> str:
        if path.name == "package.json":
            reads.append(path)
        return read(path, *args, **keywords)

    monkeypatch.setattr(Path, "read_text", reading)
    files = frozenset({"calc.ts"})
    cands = [
        RegressionCandidate(f"tests/{name}.test.ts", name, name, files, fix)
        for name in ("tax", "rate")
    ]
    failed = ["./more"] if blocked else []
    out = _owed(repository, capsys, monkeypatch, groups, cands, failed)
    assert out[-1] == "Hard Eng: regression proofs: 0 proved, 0 failed, 2 owed."
    gates = ["tests", "more"] if blocked else ["tests"]
    assert ranked == [
        f"tests/{n}.test.ts {gate}" for n in ("tax", "rate") for gate in gates
    ]
    # One read for each score, and one to see that the gate starts Bun.
    assert len(reads) == len(ranked) + 1
