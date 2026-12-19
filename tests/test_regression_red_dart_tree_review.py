import json
import subprocess
from collections.abc import Callable
from pathlib import Path

import dart_test_report
import pytest
import regression_dart_tree
import regression_red
from conftest import commit, git
from test_plan_order import write
from test_regression_red_dart_tree import (
    BUILDER_PUBSPEC,
    BUILDS_LIKE_BUILD_RUNNER,
    GATE,
    GROUP,
    L10N,
    L10N_YAML,
    MAKES_FILTERED,
    PARTS,
    _failing_run,
    _items,
    _library,
    _pass_with_copies,
    _project,
    _starts_needing,
    _steps,
)

NO_BUILD_RUNNER = '{"packages": []}\n'


def _log_text(log: Path) -> str:
    return log.read_text() if log.is_file() else ""


def _dart_starts(log: Path) -> list[str]:
    return [line for line in _log_text(log).splitlines() if line.startswith("dart ")]


def test_an_output_of_a_nested_example_package_is_not_made_for_the_plugin(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    mocks = "app/example/test/x_test.mocks.dart"
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        files={
            "app/example/pubspec.yaml": "name: example\n",
            "app/example/test/x_test.dart": "import 'x_test.mocks.dart';\n",
        },
        outputs=(mocks,),
    )
    write(repository, "app/.dart_tool/package_config.json", NO_BUILD_RUNNER)
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert _dart_starts(log) == []


def test_a_part_line_inside_a_test_string_refuses_no_target(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sample = "const sample = '''\npart 'example.g.dart';\n''';\n"
    tree, _, _ = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        files={"app/test/gen_test.dart": sample},
    )
    write(repository, "app/.dart_tool/package_config.json", NO_BUILD_RUNNER)
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None


@pytest.mark.parametrize(
    "fixture",
    ["app/test/fixtures/x.arb", "app/lib/l10n/archive/old.arb"],
    ids=["test-fixture", "arb-dir-subfolder"],
)
def test_an_arb_fixture_outside_the_arb_folder_starts_no_gen_l10n(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, fixture: str
) -> None:
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        files={fixture: '{"a": "1"}\n'},
        fix={fixture: '{"a": "2"}\n'},
    )
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert "flutter gen-l10n" not in _log_text(log)
    assert all((tree / rel).is_file() for rel in L10N)


def test_an_untracked_arb_file_in_the_arb_folder_makes_gen_l10n_run(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, _, log = _project(repository, tmp_path, monkeypatch, differ=False)
    write(repository, "app/lib/l10n/app_fr.arb", '{"hi": "Salut"}\n')
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert "flutter gen-l10n" in _log_text(log)


TEMPLATE_SETTINGS = [
    "template-arb-file: source/app_en.arb",
    '"template-arb-file": source/app_en.arb',
    'template-arb-file: "source/app_en.arb"',
    '"template-arb-file": "source/app_en.arb"',
]
TEMPLATE = "app/lib/l10n/source/app_en.arb"


def _template_tools(
    repository: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    setting: str,
    fix: dict[str, str | None],
) -> tuple[Path, str]:
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        files={"app/l10n.yaml": f"{L10N_YAML}{setting}\n", TEMPLATE: '{"hi": "Hi"}\n'},
        fix=fix,
    )
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    return tree, _log_text(log)


@pytest.mark.parametrize("setting", TEMPLATE_SETTINGS)
def test_a_changed_template_arb_file_in_a_subfolder_makes_gen_l10n_run(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, setting: str
) -> None:
    fix: dict[str, str | None] = {TEMPLATE: '{"hi": "Hello"}\n'}
    _, tools = _template_tools(repository, tmp_path, monkeypatch, setting, fix)
    assert "flutter gen-l10n" in tools


@pytest.mark.parametrize("setting", TEMPLATE_SETTINGS)
def test_an_asset_only_fix_with_a_template_in_a_subfolder_starts_no_gen_l10n(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, setting: str
) -> None:
    fix: dict[str, str | None] = {"app/assets/logo.txt": "2\n"}
    tree, tools = _template_tools(repository, tmp_path, monkeypatch, setting, fix)
    assert "flutter gen-l10n" not in tools
    assert all((tree / rel).is_file() for rel in L10N)


def test_a_fix_that_first_enables_gen_l10n_starts_no_gen_l10n_in_the_tree(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        l10n=False,
        fix={"app/l10n.yaml": L10N_YAML, "app/lib/l10n/app_en.arb": '{"hi": "Hi"}\n'},
    )
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert "flutter gen-l10n" not in _log_text(log)
    assert not any((tree / rel).exists() for rel in L10N)


def _only_l10n_copied(
    repository: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    l10n: bool = True,
) -> tuple[Path, str]:
    fix: dict[str, str | None] = {
        "app/lib/model.dart": "part 'model.g.dart';\nint m = 2;\n",
        "app/lib/cart.dart": "part 'cart.freezed.dart';\nint tax = 2;\n",
    }
    tree, pre_fix, _ = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        fix=fix,
        dart=MAKES_FILTERED,
        l10n=l10n,
    )
    return tree, pre_fix


def test_a_pass_with_only_copied_localization_files_names_them(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    made = _only_l10n_copied(repository, tmp_path, monkeypatch)
    _pass_with_copies(repository, tmp_path, monkeypatch, made, list(L10N))


def test_a_start_failure_with_only_copied_localization_files_names_them(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, pre_fix = _only_l10n_copied(repository, tmp_path, monkeypatch)
    git(repository, "worktree", "remove", "--force", str(tree))
    error = "lib/a.dart:1:8: Error: Type 'AppLocalizations' not found."
    _failing_run(monkeypatch, tmp_path, error + "\n")
    names = ", ".join(f"`{rel}`" for rel in L10N)
    refusal = (
        f"`app/test/a_test.dart::a` could not start on the pre-fix tree at "
        f"`{pre_fix[:12]}` (exit 1): {error} That tree holds generated files copied "
        "from the checkout while its Dart sources differ, so they may be stale: "
        f"{names}"
    )
    assert regression_red._run_group(repository, pre_fix, _items(pre_fix), 60.0) == [
        refusal
    ]


def test_an_output_that_its_same_name_file_only_exports_gets_a_full_build(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    strings = "app/lib/i18n/strings.g.dart"
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        dart=BUILDS_LIKE_BUILD_RUNNER,
        files={"app/lib/i18n/strings.dart": "export 'strings.g.dart';\n"},
        outputs=(strings,),
    )
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert (tree / strings).is_file()
    assert len(_dart_starts(log)) == 1
    assert "--build-filter" not in _dart_starts(log)[0]


def test_a_missing_template_arb_file_gives_the_gen_l10n_reason() -> None:
    reason = (
        "The 'template-arb-file', LocalFile: '/t/app/lib/l10n/app_missing.arb', "
        "does not exist."
    )
    output = (
        "Because l10n.yaml exists, the options defined there will be used instead.\n"
        "To use the command line arguments, delete the l10n.yaml file in the Flutter "
        f"project.\n\n\n{reason}\n"
    )
    assert dart_test_report.start_error(output) == reason


LOCALES = tuple(
    f"app/lib/l10n/app_localizations_{code}.g.dart" for code in ("de", "es", "fr")
)


@pytest.mark.parametrize(
    "case", ["no-copies", "l10n-copies", "asset-only", "ignored-input"], ids=str
)
def test_a_dart_test_command_that_cannot_launch_could_not_start(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, case: str
) -> None:
    named: dict[str, list[str]] = {
        "no-copies": [],
        "l10n-copies": list(L10N),
        "ignored-input": [*L10N, *PARTS, OPTIONS],
    }
    copied = named.get(case, [*L10N, *LOCALES, *PARTS])
    inputs = case == "ignored-input"
    if case in {"asset-only", "ignored-input"}:
        tree, pre_fix, _ = _project(
            repository,
            tmp_path,
            monkeypatch,
            differ=False,
            files={"app/.gitignore": "lib/options.dart\n"} if inputs else None,
            fix={"app/assets/logo.txt": "2\n"},
            outputs=() if inputs else LOCALES,
        )
        if inputs:
            write(repository, OPTIONS, _library(OPTIONS))
    else:
        tree, pre_fix = _only_l10n_copied(
            repository, tmp_path, monkeypatch, l10n=case == "l10n-copies"
        )
    for rel in L10N if case == "no-copies" else ():
        (repository / rel).unlink()
    git(repository, "worktree", "remove", "--force", str(tree))
    missing = tmp_path / "sdk/bin/flutter"

    def _run(*_args: object, **_kw: object) -> tuple[list[str], dict[str, str], Path]:
        return ([str(missing), "test"], {}, tmp_path)

    monkeypatch.setattr(regression_red, "build_run", _run)
    reason = f"[Errno 2] No such file or directory: '{missing}'"
    target = "`app/test/a_test.dart::a`"
    refusal = f"{target} could not start on the pre-fix tree at `{pre_fix[:12]}`: "
    [problem] = regression_red._run_group(repository, pre_fix, _items(pre_fix), 60.0)
    head, _, names = problem.partition(
        " That tree holds generated files copied from the checkout: "
    )
    assert head == refusal + reason
    assert sorted(name.strip("`") for name in names.split(", ") if name) == sorted(
        copied
    )


def test_an_ios_tree_of_a_flutter_app_gets_no_package_graph(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, tree = tmp_path / "root", tmp_path / "tree"
    write(root, "app/pubspec.yaml", "name: app\n")
    write(root, "app/ios/Flutter/Generated.xcconfig", "")
    write(root, "app/.dart_tool/package_config.json", '{"configVersion": 2}\n')
    write(root, "app/.dart_tool/package_graph.json", '{"packages": []}\n')
    (tree / "app/ios").mkdir(parents=True)

    def _group(cmd: list[str], **_kw: object) -> subprocess.CompletedProcess[str]:
        return subprocess.CompletedProcess(cmd, 0, "", "")

    monkeypatch.setattr(regression_red, "run_in_group", _group)
    regression_red._prepare_flutter_ios(
        root, tree, root / "app/ios", tree / "app/ios", 60.0
    )
    config = json.loads((tree / "app/.dart_tool/package_config.json").read_text())
    assert config == {"configVersion": 2}
    assert not (tree / "app/.dart_tool/package_graph.json").exists()


VERSION = "app/lib/src/version.dart"


def _asset_graph(written: str) -> str:
    step = ["primaryInput", 1, "phaseNumber", 0]
    result: list[object] = ["inArtifactTree", False, "outputs", [0], "inputs", []]
    result += ["errors", []]
    state = ["sources", [1], "buildStepResults", [step, result]]
    state += ["postProcessResults", []]
    return json.dumps(
        {"version": 48, "ids": [written, "app|$package$"], "buildState": state}
    )


def test_a_one_dot_output_that_the_asset_graph_lists_gets_a_full_build(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    other = "app/lib/firebase_options.dart"
    made = 'case "$*" in *--build-filter*) ;; *) echo "// made" > lib/src/version.dart;; esac'
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        files={"app/.gitignore": "lib/src/version.dart\nlib/firebase_options.dart\n"},
        outputs=(VERSION,),
        dart=f"mkdir -p lib/src\n{made}",
    )
    write(repository, other, _library(other))
    asset_graph = "app/.dart_tool/build/asset_graph.json"
    write(repository, asset_graph, _asset_graph("app|lib/src/version.dart"))
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert (tree / VERSION).read_text() == "// made\n"
    assert _log_text(tree / other) == _library(other)
    assert len(_dart_starts(log)) == 1
    assert "--build-filter" not in _dart_starts(log)[0]


OPTIONS = "app/lib/options.dart"


def _input_tree(
    repository: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    rel: str,
    dart: str = "",
    fix: dict[str, str | None] | None = None,
    text: str = "",
    pubspec: str = "name: app\n",
) -> tuple[Path, Path]:
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        files={
            "app/.gitignore": f"{rel.removeprefix('app/')}\n",
            "app/pubspec.yaml": pubspec,
        },
        fix=fix,
        dart=dart,
    )
    write(repository, rel, text or _library(rel))
    return tree, log


def test_an_ignored_dart_input_in_a_package_without_build_runner_is_copied(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, log = _input_tree(repository, tmp_path, monkeypatch, OPTIONS)
    write(repository, "app/.dart_tool/package_config.json", NO_BUILD_RUNNER)
    copies: tuple[list[str], list[str]] = ([], [])
    assert (
        regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0, copies) is None
    )
    assert _log_text(tree / OPTIONS) == _library(OPTIONS)
    assert _dart_starts(log) == []
    assert OPTIONS in copies[0]


def test_an_ignored_dart_input_that_the_build_record_does_not_list_is_copied(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, log = _input_tree(repository, tmp_path, monkeypatch, OPTIONS)
    asset_graph = "app/.dart_tool/build/asset_graph.json"
    write(repository, asset_graph, _asset_graph("app|lib/src/version.dart"))
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert _log_text(tree / OPTIONS) == _library(OPTIONS)
    assert _dart_starts(log) == []


@pytest.mark.parametrize("record", ["not json\n", '{"version": 48}\n'])
def test_an_unreadable_build_record_counts_as_no_record(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, record: str
) -> None:
    tree, log = _input_tree(
        repository, tmp_path, monkeypatch, OPTIONS, pubspec=BUILDER_PUBSPEC
    )
    write(repository, "app/.dart_tool/build/asset_graph.json", record)
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert not (tree / OPTIONS).exists()
    assert _dart_starts(log) == []


def test_a_one_dot_file_that_the_full_build_writes_is_not_copied(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    made = 'case "$*" in *--build-filter*) ;; *) echo "// made" > lib/src/version.dart;; esac'
    dart = f"mkdir -p lib/src\n{made}"
    tree, log = _input_tree(
        repository, tmp_path, monkeypatch, VERSION, dart, pubspec=BUILDER_PUBSPEC
    )
    pre_fix = git(tree, "rev-parse", "HEAD")
    git(repository, "worktree", "remove", "--force", str(tree))
    _starts_needing(monkeypatch, log, "lib/src/version.dart")
    assert regression_red._run_group(repository, pre_fix, _items(pre_fix), 60.0) == []
    assert _steps(log) == ["start missing", "dart", "start // made"]


def test_a_two_dot_input_that_the_full_build_leaves_missing_is_copied(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    local = "app/lib/options.local.dart"
    tree, log = _input_tree(repository, tmp_path, monkeypatch, local)
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert _log_text(tree / local) == _library(local)
    assert len(_dart_starts(log)) == 1
    assert "--build-filter" not in _dart_starts(log)[0]


def test_an_ignored_part_that_the_fix_names_is_not_copied(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fix: dict[str, str | None] = {"app/lib/host.dart": "part 'options.dart';\n"}
    part = "part of 'host.dart';\nconst value = 2;\n"
    tree, _ = _input_tree(
        repository, tmp_path, monkeypatch, OPTIONS, fix=fix, text=part
    )
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert not (tree / OPTIONS).exists()


@pytest.mark.parametrize(
    ("pubspec", "copied"),
    [
        ("name: app\nflutter:\n  generate: true\n", False),
        ("name: app\nflutter: {generate: true}\n", False),
        ("name: app\nother:\n  generate: true\n", True),
        ("name: app\nflutter:\n  uses-material-design: true\n", True),
    ],
)
def test_a_default_gen_l10n_name_is_copied_only_without_flutter_generate(
    repository: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    pubspec: str,
    copied: bool,
) -> None:
    output = "app/lib/l10n/app_localizations.dart"
    tree, _, _ = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        l10n=False,
        files={
            "app/pubspec.yaml": pubspec,
            "app/lib/l10n/app_en.arb": '{"hi": "Hi"}\n',
            "app/.gitignore": "lib/l10n/app_localizations*.dart\n",
        },
        fix={"app/lib/l10n/app_en.arb": '{"hi": "Hello"}\n'},
    )
    write(repository, output, _library(output))
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert (tree / output).exists() is copied


def test_a_name_that_cannot_be_a_default_gen_l10n_output_looks_for_no_pubspec(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import generated_marks

    write(tmp_path, "app/pubspec.yaml", "name: app\nflutter:\n  generate: true\n")
    looked: list[str] = []
    for method in ("is_file", "exists", "read_text"):
        real = getattr(Path, method)

        def spy(
            self: Path, *args: object, real: Callable[..., object] = real
        ) -> object:
            looked.append(self.name)
            return real(self, *args)

        monkeypatch.setattr(Path, method, spy)
    assert not generated_marks.default_localization_output(tmp_path, OPTIONS)
    assert looked == []
    output = "app/lib/l10n/app_localizations.dart"
    assert generated_marks.default_localization_output(tmp_path, output)
    assert "pubspec.yaml" in looked


def test_an_ignored_dart_file_whose_name_starts_with_a_dot_is_copied(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    hidden = "app/lib/.env.dart"
    tree, log = _input_tree(repository, tmp_path, monkeypatch, hidden)
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert _log_text(tree / hidden) == _library(hidden)
    assert _dart_starts(log) == []


def test_a_tracked_one_dot_output_that_build_runner_deletes_is_put_back(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=True,
        files={VERSION: "// kept at the pre-fix commit\n"},
        dart="rm -f lib/src/version.dart",
    )
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert len(_dart_starts(log)) == 1
    assert (tree / VERSION).read_text() == "// kept at the pre-fix commit\n"


def test_a_one_dot_file_under_a_dot_folder_reads_no_asset_graph(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        outputs=("app/.dart_tool/build/entrypoint/build.dart",),
    )
    read: list[object] = []

    def _spy(*args: object) -> set[str]:
        read.append(args)
        return set()

    monkeypatch.setattr(regression_dart_tree, "_written", _spy)
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert read == []
    assert _dart_starts(log) == []


def test_the_dart_tree_counts_its_process_starts(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    runs: list[str] = []
    real_files = regression_dart_tree._git_files

    def _files(checkout: Path, *args: str) -> list[str]:
        runs.append("git")
        return real_files(checkout, *args)

    def _group(cmd: list[str], **_kw: object) -> subprocess.CompletedProcess[str]:
        runs.append(Path(cmd[0]).name)
        return subprocess.CompletedProcess(cmd, 0, "", "")

    tree, pre_fix, _ = _project(repository, tmp_path, monkeypatch, differ=False)
    monkeypatch.setattr(regression_dart_tree, "_git_files", _files)
    monkeypatch.setattr(regression_dart_tree, "run_in_group", _group)
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert runs == ["git"] * 2
    git(repository, "worktree", "remove", "--force", str(tree))
    write(repository, "app/lib/cart.dart", "part 'cart.freezed.dart';\nint tax = 2;\n")
    write(repository, "app/lib/l10n/app_en.arb", '{"hi": "Hello"}\n')
    commit(repository, "fix")
    git(repository, "worktree", "add", "--detach", "--quiet", str(tree), pre_fix)
    runs.clear()
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert runs == ["git"] * 2 + ["flutter", "dart"]
