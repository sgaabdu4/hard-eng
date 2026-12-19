import json
import os
import shutil
import sys
from pathlib import Path
from typing import cast

import dart_test_report
import pytest
import regression_red
import regression_reports
from conftest import commit, git
from gate_config import Gate, Group
from test_plan_order import write

GROUP = cast(Group, {"path": "app", "language": "dart", "checks": []})
GATE = cast(Gate, {"name": "tests", "role": "tests", "command": ["flutter", "test"]})
L10N = (
    "app/lib/l10n/app_localizations.g.dart",
    "app/lib/l10n/app_localizations_en.g.dart",
)
PARTS = ("app/lib/model.g.dart", "app/lib/cart.freezed.dart")
L10N_YAML = "output-localization-file: app_localizations.g.dart\n"
CONFIG = {
    "configVersion": 2,
    "packages": [
        {
            "name": "build_runner",
            "rootUri": "file:///pub/build_runner-2.17.2",
            "packageUri": "lib/",
        }
    ],
}
LOADER = [
    {"type": "testStart", "test": {"id": 1, "name": "loading /t/test/a_test.dart"}},
    {
        "type": "error",
        "testID": 1,
        "error": 'Failed to load "/t/test/a_test.dart":\nlib/a.dart:1:8: '
        "Error: Error when reading 'lib/l10n/app_localizations.g.dart': "
        "No such file or directory",
    },
    {
        "type": "testDone",
        "testID": 1,
        "result": "error",
        "hidden": False,
        "skipped": False,
    },
    {"type": "done", "success": False},
]
PASSED = "".join(
    json.dumps(event) + "\n"
    for event in (
        {"type": "testStart", "test": {"id": 2, "name": "a", "line": 3}},
        {"type": "testDone", "testID": 2, "result": "success", "hidden": False},
    )
)


def _gen(rel: str) -> str:
    return f"part of 'src.dart';\n// {rel}\n"


def _project(
    root: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    differ: bool,
    dart: str = "",
    files: dict[str, str] | None = None,
    fix: dict[str, str | None] | None = None,
    outputs: tuple[str, ...] = (),
    l10n: bool = True,
    flutter: str = "",
) -> tuple[Path, str, Path]:
    write(
        root, ".gitignore", "**.g.dart\n**.freezed.dart\n**.mocks.dart\n.dart_tool/\n"
    )
    write(root, "app/pubspec.yaml", "name: app\n")
    if l10n:
        write(root, "app/l10n.yaml", L10N_YAML)
        write(root, "app/lib/l10n/app_en.arb", '{"hi": "Hi"}\n')
    write(root, "app/lib/model.dart", "part 'model.g.dart';\n")
    write(root, "app/lib/cart.dart", "part 'cart.freezed.dart';\nint tax = 1;\n")
    for rel, text in (files or {}).items():
        write(root, rel, text)
    pre_fix = commit(root, "pre-fix")
    changes: dict[str, str | None] = {
        **(
            {
                "app/lib/cart.dart": "part 'cart.freezed.dart';\nint tax = 2;\n",
                "app/lib/l10n/app_en.arb": '{"hi": "Hello"}\n',
            }
            if differ
            else {}
        ),
        **(fix or {}),
    }
    for rel, text in changes.items():
        if text is None:
            (root / rel).unlink()
        else:
            write(root, rel, text)
    if changes:
        commit(root, "fix")
    write(root, "app/.dart_tool/package_config.json", json.dumps(CONFIG))
    for rel in (*PARTS, *L10N, "app/.dart_tool/build/generated/app/lib/x.g.dart"):
        write(root, rel, _gen(rel))
    for rel in outputs:
        write(root, rel, _gen(rel))
    tree = tmp_path / "tree"
    git(root, "worktree", "add", "--detach", "--quiet", str(tree), pre_fix)
    log = tmp_path / "tools.log"
    for name, body in (("dart", dart), ("flutter", flutter)):
        write(
            tmp_path,
            f"bin/{name}",
            f'#!/bin/sh\necho "{name} $*" >> {log}\npwd >> {log}\n'
            f"if [ -e lib/model.g.dart ]; then echo early >> {log}; fi\n{body}\n",
        )
        (tmp_path / "bin" / name).chmod(0o755)
    monkeypatch.setenv("PATH", f"{tmp_path / 'bin'}{os.pathsep}{os.environ['PATH']}")
    return tree, pre_fix, log


def test_the_pre_fix_tree_gets_the_dart_package_graph(tmp_path: Path) -> None:
    root, tree = tmp_path / "root", tmp_path / "tree"
    write(root, "app/.dart_tool/package_config.json", '{"configVersion": 2}\n')
    write(root, "app/.dart_tool/package_graph.json", '{"packages": []}\n')
    (tree / "app").mkdir(parents=True)
    regression_red.prepare_deps(root, tree, GROUP, GATE, 60.0)
    graph = tree / "app/.dart_tool/package_graph.json"
    assert graph.read_text() == '{"packages": []}\n'
    (root / "app/.dart_tool/package_graph.json").unlink()
    shutil.rmtree(tree / "app/.dart_tool")
    regression_red.prepare_deps(root, tree, GROUP, GATE, 60.0)
    assert (tree / "app/.dart_tool/package_config.json").is_file()
    assert not graph.exists()


def test_the_pre_fix_tree_copies_generated_dart_files_whose_source_matches(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, _, log = _project(repository, tmp_path, monkeypatch, differ=False)
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    for rel in (*PARTS, *L10N):
        assert (tree / rel).read_text() == _gen(rel)
    assert not (tree / "app/.dart_tool/build").exists()
    assert not log.exists()


def test_the_pre_fix_tree_makes_generated_dart_files_whose_source_differs(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    l10n_made = (
        "mkdir -p lib/l10n; for f in app_localizations.g.dart "
        'app_localizations_en.g.dart; do echo "// l10n made" > "lib/l10n/$f"; done'
    )
    seen = tmp_path / "tools.log"
    sees = f"if [ -e lib/l10n/app_localizations.g.dart ]; then echo seen >> {seen}; fi"
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=True,
        flutter=l10n_made,
        dart=f"{sees}\n{MAKES_FILTERED}",
    )
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    app = (tree / "app").resolve()
    assert log.read_text().splitlines() == [
        "flutter gen-l10n",
        str(app),
        (
            f"dart --packages={app}/.dart_tool/package_config.json "
            "/pub/build_runner-2.17.2/bin/build_runner.dart build "
            "--build-filter=lib/cart.freezed.dart"
        ),
        str(app),
        "seen",
    ]
    assert (tree / "app/lib/model.g.dart").read_text() == _gen("app/lib/model.g.dart")
    assert (tree / "app/lib/cart.freezed.dart").read_text() == "// made\n"
    assert [(tree / rel).read_text() for rel in L10N] == ["// l10n made\n"] * 2


OPTIONS = "app/lib/options.dart"


def _library(rel: str) -> str:
    return f"// {rel}\nconst value = 1;\n"


BUILDER_PUBSPEC = "name: app\ndev_dependencies:\n  build_runner: ^2.17.2\n"


def _starts_needing(monkeypatch: pytest.MonkeyPatch, log: Path, rel: str) -> None:
    """Each start logs `start` and the first line of `rel` in its package; it cannot start while `rel` is missing, and fails by assertion once it is there."""
    refusal = "".join(json.dumps(event) + "\n" for event in LOADER).replace(
        "lib/l10n/app_localizations.g.dart", rel
    )
    script = (
        "import os, sys\n"
        f"seen = open({rel!r}).readline().strip() if os.path.exists({rel!r}) else ''\n"
        f"open({str(log)!r}, 'a').write(f'start {{seen or \"missing\"}}\\n')\n"
        f"sys.stdout.write({FAILED!r} if seen else {refusal!r})\nsys.exit(1)\n"
    )

    def _run(
        _root: Path, tree: Path, group: Group, *_args: object, **_kw: object
    ) -> tuple[list[str], dict[str, str], Path]:
        return ([sys.executable, "-c", script], {}, tree / group["path"])

    monkeypatch.setattr(regression_red, "build_run", _run)


def _steps(log: Path) -> list[str]:
    lines = log.read_text().splitlines() if log.is_file() else []
    return [
        line.split()[0] if line.startswith("dart ") else line
        for line in lines
        if line.startswith(("start", "dart "))
    ]


def test_the_pre_fix_tree_copies_an_ignored_dart_input_after_one_full_build(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    held = f"if [ -e lib/options.dart ]; then echo held >> {tmp_path / 'tools.log'}; fi"
    tree, pre_fix, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        files={
            "app/.gitignore": "lib/options.dart\n",
            "app/pubspec.yaml": BUILDER_PUBSPEC,
        },
        dart=held,
    )
    write(repository, OPTIONS, _library(OPTIONS))
    git(repository, "worktree", "remove", "--force", str(tree))
    _starts_needing(monkeypatch, log, "lib/options.dart")
    assert regression_red._run_group(repository, pre_fix, _items(pre_fix), 60.0) == []
    assert _steps(log) == ["start missing", "dart", f"start // {OPTIONS}"]
    assert "--build-filter" not in log.read_text()
    assert "held" not in log.read_text()


def test_a_failed_dart_generator_refuses_each_test_of_its_package(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    failing = (
        "cat <<'OUT'\n  compiling builders/aot\n  18s compiling builders/aot\n"
        "  0s source_gen:combining_builder on 2 inputs; lib/legacy.dart\n"
        "E json_serializable (lazy) on lib/legacy.dart:\n"
        "  Could not generate `fromJson` code for `value`.\n"
        "  To support the type `Opaque` you can:\n  * Use `JsonConverter`\n"
        "  0s source_gen:combining_builder on 2 inputs: 1 output, 1 no-op\n"
        "  Failed to build with build_runner/aot in 19s; wrote 3 outputs.\nOUT\nexit 1"
    )
    tree, pre_fix, log = _project(
        repository, tmp_path, monkeypatch, differ=True, dart=failing
    )
    git(repository, "worktree", "remove", "--force", str(tree))
    ran: list[object] = []

    def _no_run(*args: object, **_kw: object) -> None:
        ran.append(args)

    monkeypatch.setattr(regression_red, "build_run", _no_run)
    items = [
        regression_red.Target(
            f"app/test/{n}_test.dart", n, n, frozenset(), pre_fix, GROUP, GATE
        )
        for n in ("a", "b")
    ]
    problems = regression_red._run_group(repository, pre_fix, items, 60.0)
    assert problems == [
        f"`app/test/{n}_test.dart::{n}` could not start on the pre-fix tree at "
        f"`{pre_fix[:12]}`: build_runner failed (exit 1): E json_serializable "
        "(lazy) on lib/legacy.dart: Could not generate `fromJson` code for `value`."
        for n in ("a", "b")
    ]
    assert ran == []
    assert sum(line.startswith("dart ") for line in log.read_text().splitlines()) == 1
    shutil.rmtree(tmp_path / "tree", ignore_errors=True)
    write(tmp_path, "bin/dart", "#!/bin/sh\nexec sleep 30\n")
    stopped = tmp_path / "stopped"
    git(repository, "worktree", "add", "--detach", "--quiet", str(stopped), pre_fix)
    assert regression_red.prepare_deps(repository, stopped, GROUP, GATE, 1.0) == (
        "build_runner did not finish within 1 s"
    )
    write(repository, "app/.dart_tool/package_config.json", '{"packages": []}\n')
    assert regression_red.prepare_deps(repository, stopped, GROUP, GATE, 60.0) == (
        "`app/.dart_tool/package_config.json` has no build_runner"
    )
    write(
        tmp_path,
        "bin/flutter",
        "#!/bin/sh\ncat <<'OUT'\nBecause l10n.yaml exists, the options defined "
        "there will be used instead.\nTo use the command line arguments, delete the "
        "l10n.yaml file in the Flutter project.\n\n\nThe arb file "
        "/t/app/lib/l10n/app_en.arb has the following formatting issue: \n"
        "FormatException: Control character in string (at line 3, character 25)\n"
        '  "total": "Total {count\n                        ^\n\nOUT\nexit 1\n',
    )
    assert regression_red.prepare_deps(repository, stopped, GROUP, GATE, 60.0) == (
        "flutter gen-l10n failed (exit 1): FormatException: Control character in "
        "string (at line 3, character 25)"
    )


def test_a_dart_run_that_cannot_start_names_the_tool_error() -> None:
    graph = (
        'Flutter failed to read file at "/t/.dart_tool/package_graph.json". '
        "The file or directory could not be found."
    )
    output = (
        f"{graph}\nPathNotFoundException: Cannot open file, path = "
        "'/t/.dart_tool/package_graph.json' (OS Error: No such file or directory, "
        "errno = 2)\nThis can sometimes happen if the file was deleted or moved while "
        'the tool was running. Try running "flutter clean" and try again.\n'
    )
    assert regression_reports.judge_outcome(
        "dart", 1, output, "test/a_test.dart", "a", "deadbeef1234"
    ) == (
        "`test/a_test.dart::a` could not start on the pre-fix tree at "
        f"`deadbeef1234` (exit 1): {graph}"
    )


REJECTED = "Could not generate `fromJson` code for `value`."
MISSING_L10N = "'lib/l10n/app_localizations.g.dart': No such file or directory"


def _rejected(source: str) -> str:
    return (
        "  compiling builders/aot\n  18s compiling builders/aot\n"
        f"  0s source_gen:combining_builder on 2 inputs; {source}\n"
        f"E json_serializable (lazy) on {source}:\n"
        "  Could not generate `fromJson` code for `value`.\n"
        "  To support the type `Opaque` you can:\n  * Use `JsonConverter`\n"
        "  0s source_gen:combining_builder on 2 inputs: 1 output, 1 no-op\n"
        "  Failed to build with build_runner/aot in 19s; wrote 3 outputs.\n"
    )


ARB_ERROR = (
    "Because l10n.yaml exists, the options defined there will be used instead.\n"
    "To use the command line arguments, delete the l10n.yaml file in the Flutter "
    "project.\n\n\nThe arb file /t/error_app/lib/l10n/app_en.arb has the following "
    "formatting issue: \nFormatException: Control character in string (at line 3, "
    'character 25)\n  "total": "Total {count\n                        ^\n'
)
GRAPH_ERROR = (
    'Flutter failed to read file at "/t/error_app/.dart_tool/package_graph.json". '
    "The file or directory could not be found."
)
LOAD_ERROR = json.dumps(
    {
        "type": "error",
        "testID": 1,
        "error": 'Failed to load "/t/error_app/test/a_test.dart":\nlib/a.dart:1:8: '
        "Error: Error when reading 'lib/l10n/app_localizations.g.dart': "
        "No such file or directory",
    }
)


@pytest.mark.parametrize(
    ("output", "first"),
    [
        (
            _rejected(source),
            f"E json_serializable (lazy) on {source}: {REJECTED}",
        )
        for source in ("lib/failure.dart", "lib/core/error/legacy.dart")
    ]
    + [
        (
            ARB_ERROR,
            "FormatException: Control character in string (at line 3, character 25)",
        ),
        (f"{GRAPH_ERROR}\nPathNotFoundException: Cannot open file\n", GRAPH_ERROR),
        (
            LOAD_ERROR,
            f"lib/a.dart:1:8: Error: Error when reading {MISSING_L10N}",
        ),
    ],
    ids=["fail-file", "error-folder", "gen-l10n", "package-graph", "load-event"],
)
def test_a_path_that_holds_error_or_fail_does_not_hide_the_error_line(
    output: str, first: str
) -> None:
    assert dart_test_report.start_error(output) == first


def test_a_tree_with_copies_that_cannot_start_names_the_copies() -> None:
    error = "lib/model.g.dart:25:55: Error: Member not found: 'c'."
    copies = ("lib/model.g.dart", "lib/model.freezed.dart")
    assert regression_reports.judge_outcome(
        "dart", 1, error + "\n", "test/a_test.dart", "a", "deadbeef1234", copies
    ) == (
        "`test/a_test.dart::a` could not start on the pre-fix tree at "
        f"`deadbeef1234` (exit 1): {error} That tree holds generated files copied "
        "from the checkout while its Dart sources differ, so they may be stale: "
        "`lib/model.g.dart`, `lib/model.freezed.dart`"
    )


def _failing_run(monkeypatch: pytest.MonkeyPatch, tmp_path: Path, output: str) -> None:
    script = f"import sys; sys.stdout.write({output!r}); sys.exit(1)"

    def _run(*_args: object, **_kw: object) -> tuple[list[str], dict[str, str], Path]:
        return ([sys.executable, "-c", script], {}, tmp_path)

    monkeypatch.setattr(regression_red, "build_run", _run)


@pytest.mark.parametrize(
    "loader",
    ["".join(json.dumps(event) + "\n" for event in LOADER), json.dumps(LOADER) + "\n"],
    ids=["one-event-a-line", "event-array"],
)
def test_a_dart_load_error_event_is_refused_with_its_error_line(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, loader: str
) -> None:
    _failing_run(monkeypatch, tmp_path, loader)
    item = regression_red.Target(
        "test/a_test.dart", "a", "a", frozenset(), "deadbeef1234", GROUP, GATE
    )
    assert regression_red._run_one_target(tmp_path, tmp_path, item, 30.0) == (
        "`test/a_test.dart::a` could not start on the pre-fix tree at "
        "`deadbeef1234` (exit 1): lib/a.dart:1:8: Error: Error when reading "
        "'lib/l10n/app_localizations.g.dart': No such file or directory"
    )


def test_a_dart_test_that_passes_is_refused_as_a_pass() -> None:
    assert regression_reports.judge_outcome(
        "dart", 0, PASSED, "test/a_test.dart", "a", "deadbeef1234"
    ) == (
        "`test/a_test.dart::a` passes on the code before the fix at "
        "`deadbeef1234`; it does not reproduce the bug."
    )


def _passing_run(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, ran: list[object]
) -> None:
    script = f"import sys; sys.stdout.write({PASSED!r})"

    def _run(*args: object, **_kw: object) -> tuple[list[str], dict[str, str], Path]:
        ran.append(args)
        return ([sys.executable, "-c", script], {}, tmp_path)

    monkeypatch.setattr(regression_red, "build_run", _run)


def _pass_with_copies(
    repository: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    made: tuple[Path, str],
    copies: list[str],
) -> list[object]:
    tree, pre_fix = made
    git(repository, "worktree", "remove", "--force", str(tree))
    ran: list[object] = []
    _passing_run(monkeypatch, tmp_path, ran)
    assert regression_red._run_group(repository, pre_fix, _items(pre_fix), 60.0) == [
        (
            f"`app/test/a_test.dart::a` passes on the pre-fix tree at "
            f"`{pre_fix[:12]}`, but that tree holds generated files copied from the "
            "checkout while its Dart sources differ, so they may hold fixed code: "
            + ", ".join(f"`{rel}`" for rel in copies)
        )
    ]
    return ran


def _items(pre_fix: str) -> list[regression_red.Target]:
    return [
        regression_red.Target(
            "app/test/a_test.dart", "a", "a", frozenset(), pre_fix, GROUP, GATE
        )
    ]


def _filters(log: Path) -> list[str]:
    return [
        word
        for line in log.read_text().splitlines()
        if line.startswith("dart ")
        for word in line.split()
        if word.startswith("--build-filter=")
    ]


def test_an_output_that_may_hold_fixed_code_is_made_not_copied(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = {
        "app/lib/model.dart": "import 'package:app/status.dart';\npart 'model.g.dart';\n",
        "app/lib/status.dart": "int status = 1;\n",
        "app/test/cart_test.dart": "import 'cart_test.mocks.dart';\n",
    }
    mocks = "app/test/cart_test.mocks.dart"
    fix: dict[str, str | None] = {"app/lib/status.dart": "int status = 2;\n"}
    tree, _, log = _project(
        repository, tmp_path, monkeypatch, differ=False, files=files, fix=fix
    )
    write(repository, mocks, f"// {mocks}\n")
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert _filters(log) == [
        "--build-filter=lib/model.g.dart",
        "--build-filter=test/cart_test.mocks.dart",
    ]
    assert (tree / "app/lib/cart.freezed.dart").read_text() == _gen(
        "app/lib/cart.freezed.dart"
    )
    assert not (tree / "app/lib/model.g.dart").exists()
    assert not (tree / mocks).exists()
    git(repository, "worktree", "remove", "--force", str(tree))
    log.unlink()
    write(repository, "app/build.yaml", "targets: {}\n")
    commit(repository, "builder options")
    git(repository, "worktree", "add", "--detach", "--quiet", str(tree), "HEAD~2")
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert _filters(log) == [
        "--build-filter=lib/cart.freezed.dart",
        "--build-filter=lib/model.g.dart",
        "--build-filter=test/cart_test.mocks.dart",
    ]


@pytest.mark.parametrize(
    ("changed", "text"),
    [
        ("app/lib/kind.dart", "enum Kind { a, b, c }\n"),
        ("app/lib/io_kind.dart", "enum Kind { a, c }\n"),
        ("app/lib/status_part.dart", "part of 'status.dart';\nint shown = 2;\n"),
    ],
    ids=["export", "conditional export", "part"],
)
def test_an_output_whose_source_reaches_a_differing_file_is_made_not_copied(
    repository: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    changed: str,
    text: str,
) -> None:
    files = {
        "app/lib/model.dart": "import 'package:app/status.dart';\npart 'model.g.dart';\n",
        "app/lib/status.dart": (
            "export 'kind.dart' if (dart.library.io) 'io_kind.dart';\n"
            "part 'status_part.dart';\n"
        ),
        "app/lib/status_part.dart": "part of 'status.dart';\nint shown = 1;\n",
        "app/lib/kind.dart": "enum Kind { a, b }\n",
        "app/lib/io_kind.dart": "enum Kind { a }\n",
    }
    fix: dict[str, str | None] = {changed: text}
    tree, _, log = _project(
        repository, tmp_path, monkeypatch, differ=False, files=files, fix=fix
    )
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert not (tree / "app/lib/model.g.dart").exists()
    assert _filters(log) == ["--build-filter=lib/model.g.dart"]
    assert (tree / "app/lib/cart.freezed.dart").read_text() == _gen(
        "app/lib/cart.freezed.dart"
    )


def test_a_pass_with_copied_outputs_does_not_blame_the_test(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, pre_fix, _ = _project(repository, tmp_path, monkeypatch, differ=True)
    ran = _pass_with_copies(
        repository, tmp_path, monkeypatch, (tree, pre_fix), ["app/lib/model.g.dart"]
    )
    assert len(ran) == 1


@pytest.mark.parametrize(
    ("differ", "outputs"),
    [(True, ()), (False, ("app/lib/i18n/strings.g.dart",))],
    ids=["part-differs", "no-same-name-source-only"],
)
def test_a_tracked_output_that_build_runner_deletes_is_put_back(
    repository: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    differ: bool,
    outputs: tuple[str, ...],
) -> None:
    kept = "app/test/kept.gr.dart"
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=differ,
        files={kept: "// kept at the pre-fix commit\n"},
        dart="rm -f test/kept.gr.dart",
        outputs=outputs,
    )
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert log.is_file()
    assert sum(line.startswith("dart ") for line in log.read_text().splitlines()) == 1
    assert (tree / kept).read_text() == "// kept at the pre-fix commit\n"


def test_a_workspace_member_whose_build_runner_fails_could_not_start(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, pre_fix, _ = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=True,
        dart="echo 'Bad state: Failed to find package_config.json.'\nexit 255",
    )
    git(repository, "worktree", "remove", "--force", str(tree))
    shutil.rmtree(repository / "app/.dart_tool")
    write(repository, ".dart_tool/package_config.json", json.dumps(CONFIG))
    ran: list[object] = []
    _passing_run(monkeypatch, tmp_path, ran)
    assert regression_red._run_group(repository, pre_fix, _items(pre_fix), 60.0) == [
        (
            f"`app/test/a_test.dart::a` could not start on the pre-fix tree at "
            f"`{pre_fix[:12]}`: build_runner failed (exit 255): "
            "Bad state: Failed to find package_config.json."
        )
    ]
    assert ran == []


def test_a_part_that_only_the_tree_names_is_made(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fix: dict[str, str | None] = {
        "app/lib/old.dart": None,
        "app/lib/new.dart": "part 'new.g.dart';\n",
    }
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        files={"app/lib/old.dart": "part 'old.g.dart';\n"},
        fix=fix,
        outputs=("app/lib/new.g.dart",),
    )
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert _filters(log) == ["--build-filter=lib/old.g.dart"]
    assert not (tree / "app/lib/new.g.dart").exists()


MAKES_FILTERED = (
    'for a in "$@"; do case "$a" in --build-filter=*) f="${a#--build-filter=}"; '
    'mkdir -p "$(dirname "$f")"; echo "// made" > "$f";; esac; done'
)
FAILED = "".join(
    json.dumps(event) + "\n"
    for event in (
        {"type": "testStart", "test": {"id": 2, "name": "cart", "line": 3}},
        {"type": "testDone", "testID": 2, "result": "failure", "hidden": False},
    )
)


def test_a_new_test_file_gets_its_ignored_mocks_and_reaches_a_red_verdict(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    mocks = "app/test/cart_test.mocks.dart"
    fix: dict[str, str | None] = {
        "app/test/cart_test.dart": "import 'cart_test.mocks.dart';\n",
        "app/lib/extra.dart": "int extra = 1;\n",
    }
    tree, pre_fix, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        fix=fix,
        dart=MAKES_FILTERED,
        outputs=(mocks, "app/lib/extra.g.dart"),
    )
    git(repository, "worktree", "remove", "--force", str(tree))

    def _run(
        _root: Path, tree: Path, *_args: object, **_kw: object
    ) -> tuple[list[str], dict[str, str], Path]:
        made = (tree / mocks).as_posix()
        script = (
            f"import pathlib, sys\nif pathlib.Path({made!r}).is_file():\n"
            f"    sys.stdout.write({FAILED!r})\nelse:\n"
            '    print("test/cart_test.dart:1:8: Error: Error when reading '
            "'test/cart_test.mocks.dart': No such file or directory\")\nsys.exit(1)\n"
        )
        return ([sys.executable, "-c", script], {}, tmp_path)

    monkeypatch.setattr(regression_red, "build_run", _run)
    item = regression_red.Target(
        "app/test/cart_test.dart", "cart", "cart", frozenset(), pre_fix, GROUP, GATE
    )
    assert regression_red._run_group(repository, pre_fix, [item], 60.0) == []
    assert _filters(log) == ["--build-filter=test/cart_test.mocks.dart"]


def test_an_output_that_the_test_overlay_brings_is_put_back_after_build_runner(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    kept = "app/test/kept_test.mocks.dart"
    tree, pre_fix, _ = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=True,
        dart="rm -f test/kept_test.mocks.dart",
    )
    git(repository, "worktree", "remove", "--force", str(tree))
    write(repository, kept, "// kept at the fix\n")
    git(repository, "add", "-f", kept)
    git(repository, "commit", "-qm", "tracked mocks")
    seen: list[str] = []

    def _run(
        _root: Path, tree: Path, *_args: object, **_kw: object
    ) -> tuple[list[str], dict[str, str], Path]:
        seen.append((tree / kept).read_text() if (tree / kept).is_file() else "")
        return (
            [sys.executable, "-c", f"import sys; sys.stdout.write({FAILED!r})"],
            {},
            tmp_path,
        )

    monkeypatch.setattr(regression_red, "build_run", _run)
    assert regression_red._run_group(repository, pre_fix, _items(pre_fix), 60.0) == []
    assert seen == ["// kept at the fix\n"]


AGGREGATE = ("app/lib/i18n/strings.g.dart", "app/lib/i18n/strings_en.g.dart")
BUILDS_LIKE_BUILD_RUNNER = (
    'full=yes; for a in "$@"; do case "$a" in --build-filter=*) full=no; '
    'f="${a#--build-filter=}"; case "$f" in lib/i18n/*) ;; *) '
    'mkdir -p "$(dirname "$f")"; echo "// made" > "$f";; esac;; esac; done; '
    'if [ "$full" = yes ]; then mkdir -p lib/i18n; for f in i18n/strings.g.dart '
    'i18n/strings_en.g.dart cart.freezed.dart; do echo "// made" > "lib/$f"; '
    "done; fi"
)


def _aggregate_made(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, *, differ: bool
) -> tuple[Path, str, Path]:
    tree, pre_fix, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=differ,
        dart=BUILDS_LIKE_BUILD_RUNNER,
        outputs=AGGREGATE,
    )
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert [rel for rel in AGGREGATE if (tree / rel).is_file()] == list(AGGREGATE)
    assert _filters(log) == []
    assert sum(line.startswith("dart ") for line in log.read_text().splitlines()) == 1
    return tree, pre_fix, log


def test_an_output_with_no_same_name_source_makes_one_full_build_of_its_package(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, _, _ = _aggregate_made(repository, tmp_path, monkeypatch, differ=True)
    assert (tree / "app/lib/cart.freezed.dart").read_text() == "// made\n"


def test_an_output_with_no_same_name_source_alone_is_made_and_refused_only_on_a_generator_error(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, pre_fix, log = _aggregate_made(
        repository, tmp_path, monkeypatch, differ=False
    )
    source = "lib/i18n/strings.i18n.json"
    failed = f"build_runner failed (exit 1): E json_serializable (lazy) on {source}"
    for body, limit, problem in (
        ("exit 0", 60.0, None),
        ("exec sleep 30", 1.0, "build_runner did not finish within 1 s"),
        (
            f"cat <<'OUT'\n{_rejected(source)}OUT\nexit 1",
            60.0,
            f"{failed}: {REJECTED}",
        ),
    ):
        git(repository, "worktree", "remove", "--force", str(tree))
        git(repository, "worktree", "add", "--detach", "--quiet", str(tree), pre_fix)
        write(tmp_path, "bin/dart", f"#!/bin/sh\n{body}\n")
        assert regression_red.prepare_deps(repository, tree, GROUP, GATE, limit) == (
            problem
        )
        assert not (tree / AGGREGATE[0]).exists()
    git(repository, "worktree", "remove", "--force", str(tree))
    git(repository, "worktree", "add", "--detach", "--quiet", str(tree), pre_fix)
    write(repository, "app/.dart_tool/package_config.json", '{"packages": []}\n')
    write(tmp_path, "bin/dart", f'#!/bin/sh\necho "dart $*" >> {log}\nexit 1\n')
    log.write_text("")
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert log.read_text() == ""
