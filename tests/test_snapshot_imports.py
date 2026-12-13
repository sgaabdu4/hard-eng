import posixpath
import subprocess
import sys
from pathlib import Path, PurePosixPath
from unittest.mock import Mock

import dart_boundaries
import gate_runner
import pytest
import ship_actions
import worktree_cleanup
from conftest import commit, init
from shipping import Shipment, ShippingError, git


def project(root: Path, imported: bool = True, importer_tracked: bool = True) -> str:
    init(root)
    (root / ".gitignore").write_text("lib/firebase_options.dart\nlib/other.dart\n")
    (root / "pubspec.yaml").write_text("name: app\n")
    (root / "lib/screens").mkdir(parents=True)
    (root / "lib/main.dart").write_text(
        "import 'package:app/firebase_options.dart';\nvoid main() {}\n"
        if imported
        else "void main() {}\n"
    )
    (root / "lib/screens/home.dart").write_text(
        "import '../firebase_options.dart' as options;\n" * imported
        + "export 'package:flutter/widgets.dart';\nimport 'dart:io';\n"
    )
    revision = commit(root, "start")
    if not importer_tracked:
        (root / "lib/untracked.dart").write_text("import 'other.dart';\n")
    (root / "lib/firebase_options.dart").write_text("const key = 'secret';\n")
    (root / "lib/other.dart").write_text("const other = 1;\n")
    return revision


def snapshot_of(root: Path, revision: str) -> Path:
    checkout = root.parent / "snapshot"
    git(root, "worktree", "add", "--detach", str(checkout), revision)
    ship_actions.link_local_files(root, checkout)
    return checkout


def test_an_ignored_file_that_tracked_code_imports_is_linked_into_the_snapshot(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    checkout = snapshot_of(root, project(root))
    copied = checkout / "lib/firebase_options.dart"
    assert copied.is_file() and not copied.is_symlink()
    assert copied.read_text() == "const key = 'secret';\n"
    assert copied.resolve().is_relative_to(checkout.resolve())
    assert (checkout / "lib/main.dart").read_text().startswith("import 'package:app/")
    assert not (checkout / "lib/other.dart").exists()
    assert "!! lib/firebase_options.dart" in worktree_cleanup.placed_by_hard_eng(
        root, checkout
    )
    status = git(checkout, "status", "--porcelain", "--ignored=matching")
    assert "!! lib/firebase_options.dart" in status.splitlines()
    assert "??" not in status


def test_a_missing_imported_file_stays_missing_in_the_snapshot(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    revision = project(root)
    (root / "lib/firebase_options.dart").unlink()
    checkout = snapshot_of(root, revision)
    assert not (checkout / "lib/firebase_options.dart").exists()
    assert not (checkout / "lib/firebase_options.dart").is_symlink()


def test_an_ignored_file_that_no_tracked_file_imports_is_not_linked(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    checkout = snapshot_of(root, project(root, imported=False))
    assert not (checkout / "lib/firebase_options.dart").is_symlink()
    assert not (checkout / "lib/firebase_options.dart").exists()


def test_an_ignored_file_that_only_an_untracked_file_imports_is_not_linked(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    checkout = snapshot_of(root, project(root, imported=False, importer_tracked=False))
    assert not (checkout / "lib/other.dart").exists()


def test_the_link_stays_placed_by_hard_eng_after_the_import_is_removed(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    checkout = snapshot_of(root, project(root))
    for name in ("lib/main.dart", "lib/screens/home.dart"):
        (checkout / name).write_text("void main() {}\n")
    assert "!! lib/firebase_options.dart" in worktree_cleanup.placed_by_hard_eng(
        root, checkout
    )


def kept_by_cleanup(root: Path, checkout: Path, revision: str) -> None:
    ship_actions.unchanged_checkout(
        Shipment(
            root=checkout,
            plan=checkout / "PLAN.md",
            pr_url="https://github.com/fixture/project/pull/1",
            repository="fixture/project",
            remote="origin",
            remote_url=str(root),
            branch="main",
            head_sha=revision,
            base="main",
            merged_sha=revision,
            delivery_target="Merge",
        )
    )


def generated_project(root: Path, tracked_beside: bool) -> str:
    init(root)
    (root / ".gitignore").write_text("lib/gen/key.dart\n")
    (root / "pubspec.yaml").write_text("name: app\n")
    (root / "lib/gen").mkdir(parents=True)
    (root / "lib/main.dart").write_text("import 'gen/key.dart';\n")
    if tracked_beside:
        (root / "lib/gen/beside.dart").write_text("const beside = 1;\n")
    revision = commit(root, "start")
    (root / "lib/gen/key.dart").write_text("const key = 'secret';\n")
    return revision


def test_an_ignored_file_alone_in_its_folder_is_linked_with_the_folder_made(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    revision = generated_project(root, tracked_beside=False)
    checkout = snapshot_of(root, revision)
    assert not (root / "lib/gen/beside.dart").exists()
    copied = checkout / "lib/gen/key.dart"
    assert copied.is_file() and not copied.is_symlink()
    assert copied.read_text() == "const key = 'secret';\n"
    status = git(
        checkout, "status", "--porcelain", "--untracked-files=all", "--ignored=matching"
    )
    assert set(status.splitlines()) == worktree_cleanup.placed_by_hard_eng(
        root, checkout
    )
    kept_by_cleanup(root, checkout, revision)


def test_an_ignored_file_is_linked_when_the_commit_removed_its_folder(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    generated_project(root, tracked_beside=True)
    pushed = tmp_path / "pushed"
    git(root, "worktree", "add", "-b", "pushed", str(pushed))
    git(pushed, "rm", "-q", "lib/gen/beside.dart")
    revision = commit(pushed, "remove the tracked file of the folder")
    checkout = snapshot_of(root, revision)
    assert not (checkout / "lib/gen/beside.dart").exists()
    copied = checkout / "lib/gen/key.dart"
    assert copied.is_file() and not copied.is_symlink()
    status = git(
        checkout, "status", "--porcelain", "--untracked-files=all", "--ignored=matching"
    )
    assert set(status.splitlines()) == worktree_cleanup.placed_by_hard_eng(
        root, checkout
    )
    kept_by_cleanup(root, checkout, revision)


def refuse_scan(monkeypatch: pytest.MonkeyPatch) -> None:
    def scan(checkout: Path, candidates: set[str]) -> set[str]:
        raise AssertionError(f"scanned for {sorted(candidates)}")

    monkeypatch.setattr(ship_actions, "imported_files", scan)


@pytest.mark.parametrize(
    ("l10n", "outputs"),
    [
        (
            "arb-dir: lib/l10n\n",
            ["lib/l10n/app_localizations.dart", "lib/l10n/app_localizations_en.dart"],
        ),
        (
            '"output-localization-file": strings.dart\n',
            ["lib/l10n/strings.dart", "lib/l10n/strings_en.dart"],
        ),
        (
            "output-localization-file: strings.dart\n",
            ["lib/l10n/strings.dart", "lib/l10n/strings_en.dart"],
        ),
    ],
)
def test_files_that_a_generator_of_the_project_writes_are_not_linked_and_not_scanned_for(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    l10n: str,
    outputs: list[str],
) -> None:
    root = tmp_path / "project"
    init(root)
    generated = [
        "lib/model.g.dart",
        "lib/model.freezed.dart",
        "test/a.mocks.dart",
        *outputs,
    ]
    (root / ".gitignore").write_text("".join(f"{name}\n" for name in generated))
    (root / "pubspec.yaml").write_text("name: app\n")
    (root / "l10n.yaml").write_text(l10n)
    (root / "lib/l10n").mkdir(parents=True)
    (root / "test").mkdir()
    (root / "lib/model.dart").write_text(
        "part 'model.g.dart';\npart 'model.freezed.dart';\n"
        + "".join(f"import 'l10n/{Path(name).name}';\n" for name in outputs)
    )
    (root / "test/a_test.dart").write_text("import 'a.mocks.dart';\n")
    revision = commit(root, "start")
    for name in generated:
        (root / name).write_text("// generated\n")
    refuse_scan(monkeypatch)
    checkout = snapshot_of(root, revision)
    assert not [
        name
        for name in generated
        if (checkout / name).exists() or (checkout / name).is_symlink()
    ]


def test_the_scan_does_not_run_when_the_commit_already_holds_every_candidate(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "project"
    project(root)
    pushed = tmp_path / "pushed"
    git(root, "worktree", "add", "-b", "pushed", str(pushed))
    (pushed / "lib/firebase_options.dart").write_text("const key = 'tracked';\n")
    (pushed / "lib/other.dart").write_text("const other = 'tracked';\n")
    git(pushed, "add", "-f", "lib/firebase_options.dart", "lib/other.dart")
    revision = commit(pushed, "track both files")
    refuse_scan(monkeypatch)
    checkout = snapshot_of(root, revision)
    assert not (checkout / "lib/firebase_options.dart").is_symlink()
    assert (
        checkout / "lib/firebase_options.dart"
    ).read_text() == "const key = 'tracked';\n"


QUOTINGS = ["app", '"app"', "'app'"]
PLAIN = ("", "app")
IMPORTS = [
    ("lib/a.dart", "import 'b.dart';", "lib/b.dart", *PLAIN),
    ("lib/a.dart", 'export "src/b.dart";', "lib/src/b.dart", *PLAIN),
    ("lib/a.dart", "part 'b.g.dart';", "lib/b.g.dart", *PLAIN),
    ("lib/s/a.dart", "import '../b.dart';", "lib/b.dart", *PLAIN),
    ("lib/a.dart", "import 'dart:io';", None, *PLAIN),
    ("lib/a.dart", "import '../../outside.dart';", None, *PLAIN),
    ("lib/a.dart", "// import 'b.dart';", None, *PLAIN),
    (
        "lib/a.dart",
        "import 'stub.dart'\n    if (dart.library.io) 'b.dart';",
        "lib/b.dart lib/stub.dart",
        *PLAIN,
    ),
    *[
        (importer, directive, expected, "", name)
        for name in QUOTINGS
        for importer, directive, expected in [
            ("lib/a.dart", "import 'package:app/b.dart';", "lib/b.dart"),
            ("lib/a.dart", "import 'package:other/b.dart';", None),
            ("test/a.dart", "import 'package:app/b.dart';", "lib/b.dart"),
        ]
    ],
    ("app/lib/a.dart", "import 'package:app/b.dart';", "app/lib/b.dart", "app", "app"),
    ("app/test/a.dart", "import 'package:app/b.dart';", "app/lib/b.dart", "app", "app"),
]


@pytest.mark.parametrize(
    ("importer", "directive", "expected", "package", "name"), IMPORTS
)
def test_an_import_resolves_the_way_dart_resolves_it(
    tmp_path: Path,
    importer: str,
    directive: str,
    expected: str | None,
    package: str,
    name: str,
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / package).mkdir(exist_ok=True)
    (root / package / "pubspec.yaml").write_text(f"name: {name}\n")
    (root / importer).parent.mkdir(parents=True, exist_ok=True)
    (root / importer).write_text(directive + "\n")
    commit(root, "start")
    ignored = {
        "lib/b.dart",
        "app/lib/b.dart",
        "lib/stub.dart",
        "lib/src/b.dart",
        "lib/b.g.dart",
        "outside.dart",
    }
    found = ship_actions.imported_files(root, ignored)
    assert found == set((expected or "").split())


def test_an_ignored_env_dart_file_is_linked_like_any_env_file(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / ".gitignore").write_text(".env.dart\nlib/.env.local.dart\n")
    (root / "pubspec.yaml").write_text("name: app\n")
    (root / "lib").mkdir()
    (root / "lib/main.dart").write_text("import '../.env.dart';\n")
    revision = commit(root, "start")
    (root / ".env.dart").write_text("const a = 1;\n")
    (root / "lib/.env.local.dart").write_text("const b = 2;\n")
    checkout = snapshot_of(root, revision)
    root_env = checkout / ".env.dart"
    lib_env = checkout / "lib/.env.local.dart"
    assert root_env.is_file() and not root_env.is_symlink()
    assert lib_env.is_file() and not lib_env.is_symlink()
    group: gate_runner.Group = {
        "path": ".",
        "language": "dart",
        "sources": ["lib"],
        "checks": [],
    }
    assert lib_env.resolve() in gate_runner.production_files(checkout.resolve(), group)


@pytest.mark.parametrize("folder", ["lib/l10n", "lib/generated"])
def test_without_pyyaml_a_file_with_the_default_localization_name_counts_as_generated(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, folder: str
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / ".gitignore").write_text(
        f"lib/firebase_options.dart\n{folder}/app_localizations*.dart\n"
    )
    (root / "pubspec.yaml").write_text("name: app\n")
    (root / "l10n.yaml").write_text(f"arb-dir: lib/l10n\noutput-dir: {folder}\n")
    (root / folder).mkdir(parents=True)
    (root / "lib/main.dart").write_text(
        f"import 'firebase_options.dart';\nimport '{folder.removeprefix('lib/')}/app_localizations.dart';\n"
    )
    revision = commit(root, "start")
    (root / "lib/firebase_options.dart").write_text("const a = 1;\n")
    (root / folder / "app_localizations.dart").write_text("// generated\n")
    monkeypatch.setitem(sys.modules, "yaml", None)
    checkout = snapshot_of(root, revision)
    copied = checkout / "lib/firebase_options.dart"
    assert copied.is_file() and not copied.is_symlink()
    assert not (checkout / folder / "app_localizations.dart").exists()


@pytest.mark.parametrize("pyyaml", [True, False])
def test_a_hand_made_file_beside_the_localization_output_is_linked(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, pyyaml: bool
) -> None:
    root = tmp_path / "project"
    init(root)
    generated = ["strings.dart", "strings_en.dart"] if pyyaml else []
    generated += ["lib/l10n/app_localizations_en.dart"] * (not pyyaml)
    hand_made = [
        "lib/customer/strings.dart",
        "lib/customer/app_localizations_controller.dart",
        "lib/l10n/app_localizations_helper.dart",
    ]
    (root / ".gitignore").write_text(
        "".join(f"{name}\n" for name in [*generated, *hand_made])
    )
    (root / "pubspec.yaml").write_text("name: app\n")
    (root / "l10n.yaml").write_text(
        "output-dir: .\noutput-localization-file: strings.dart\n"
        if pyyaml
        else "arb-dir: lib/l10n\n"
    )
    (root / "lib/customer").mkdir(parents=True)
    (root / "lib/l10n").mkdir()
    (root / "lib/main.dart").write_text(
        "".join(
            f"import '{posixpath.relpath(name, 'lib')}';\n"
            for name in [*generated, *hand_made]
        )
    )
    revision = commit(root, "start")
    for name in [*generated, *hand_made]:
        (root / name).write_text("// file\n")
    if not pyyaml:
        monkeypatch.setitem(sys.modules, "yaml", None)
    checkout = snapshot_of(root, revision)
    assert [
        name
        for name in hand_made
        if (checkout / name).is_file() and not (checkout / name).is_symlink()
    ] == hand_made
    assert not [name for name in generated if (checkout / name).exists()]


def test_l10n_yaml_is_read_once_for_all_the_candidates_of_a_package(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "project"
    init(root)
    names = [f"lib/l10n/app_localizations_{code}.dart" for code in ("en", "ar", "fr")]
    (root / ".gitignore").write_text("".join(f"{name}\n" for name in names))
    (root / "pubspec.yaml").write_text("name: app\n")
    (root / "l10n.yaml").write_text("arb-dir: lib/l10n\n")
    (root / "lib/l10n").mkdir(parents=True)
    (root / "lib/main.dart").write_text("void main() {}\n")
    revision = commit(root, "start")
    for name in names:
        (root / name).write_text("// generated\n")
    reads: list[Path] = []
    original = dart_boundaries.localization_main

    def counted(package: Path) -> PurePosixPath | None:
        reads.append(package)
        return original(package)

    monkeypatch.setattr(dart_boundaries, "localization_main", counted)
    snapshot_of(root, revision)
    assert len(reads) == 1


def _write_tree(root: Path, files: dict[str, str]) -> None:
    for rel, body in files.items():
        (root / rel).parent.mkdir(parents=True, exist_ok=True)
        (root / rel).write_text(body)


def test_snapshot_copies_native_firebase_configs_without_overwriting_tracked(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    init(root)
    _write_tree(root, {"tracked/google-services.json": '{"t":1}\n'})
    commit(root, "tracked")
    (root / ".gitignore").write_text("GoogleService-Info.plist\ngoogle-services.json\n")
    revision = commit(root, "ignore")
    _write_tree(
        root,
        {
            "ios/Runner/GoogleService-Info.plist": "<plist/>",
            "android/app/google-services.json": '{"i":1}',
            "existing/GoogleService-Info.plist": "<no/>",
        },
    )
    checkout = root.parent / "snapshot"
    git(root, "worktree", "add", "--detach", str(checkout), revision)
    (checkout / "existing").mkdir()
    (checkout / "existing/GoogleService-Info.plist").symlink_to(checkout / ".gitignore")
    ship_actions.prepare_checkout(root, checkout, {})
    for rel, body in (
        ("ios/Runner/GoogleService-Info.plist", "<plist/>"),
        ("android/app/google-services.json", '{"i":1}'),
    ):
        copied = checkout / rel
        assert copied.is_file() and not copied.is_symlink()
        assert copied.read_text() == body
    assert (checkout / "tracked/google-services.json").read_text() == '{"t":1}\n'
    assert (checkout / "existing/GoogleService-Info.plist").is_symlink()


def test_snapshot_skips_symlinks_escaping_root(tmp_path: Path) -> None:
    outside = tmp_path / "outside"
    _write_tree(
        outside,
        {"s.dart": "leak", "s.plist": "leak", "managed.env": "SECRET=1\n"},
    )
    root = tmp_path / "project"
    init(root)
    _write_tree(
        root,
        {
            ".gitignore": "lib/firebase_options.dart\nGoogleService-Info.plist\n.env.local\n",
            "pubspec.yaml": "name: app\n",
            "lib/main.dart": "import 'firebase_options.dart';\n",
        },
    )
    revision = commit(root, "start")
    (root / "ios/Runner").mkdir(parents=True)
    links = [
        ("lib/firebase_options.dart", outside / "s.dart"),
        ("ios/Runner/GoogleService-Info.plist", outside / "s.plist"),
    ]
    for rel, target in links:
        (root / rel).symlink_to(target)
    (root / ".env.local").symlink_to(outside / "managed.env")
    checkout = snapshot_of(root, revision)
    for rel, _ in links:
        assert not (checkout / rel).exists()
        assert not (checkout / rel).is_symlink()
    env_link = checkout / ".env.local"
    assert env_link.is_symlink()
    assert env_link.resolve() == (outside / "managed.env").resolve()


def test_snapshot_replaces_legacy_dart_symlink_and_preserves_project_hooks(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    outside = tmp_path / "outside"
    _write_tree(
        outside, {"managed.dart": "const ext = 1;\n", "custom.dart": "const c = 1;\n"}
    )
    root = tmp_path / "project"
    init(root)
    _write_tree(
        root,
        {
            ".gitignore": "lib/firebase_options.dart\nlib/.env.dart\n",
            "pubspec.yaml": "name: app\n",
            "lib/main.dart": "import 'package:app/firebase_options.dart';\n",
        },
    )
    rev = commit(root, "start")
    (root / "lib/firebase_options.dart").write_text("const key = 'main';\n")
    (root / "lib/.env.dart").symlink_to(outside / "managed.dart")
    shared = tmp_path / "shared_wt"
    git(root, "worktree", "add", "--detach", str(shared), rev)
    (shared / "lib/firebase_options.dart").symlink_to(
        root / "lib/firebase_options.dart"
    )
    ship_actions.prepare_checkout(root, shared, {})
    assert (shared / "lib/firebase_options.dart").is_symlink()
    hook = root / ".git/hooks/post-checkout"
    hook.write_text(
        "#!/bin/sh\n"
        f"ln -sf '{root.resolve() / 'lib/firebase_options.dart'}' \"$PWD/lib/firebase_options.dart\"\n"
        f"ln -sf '{root.resolve() / 'lib/.env.dart'}' \"$PWD/lib/.env.dart\"\n"
    )
    hook.chmod(0o755)
    group: gate_runner.Group = {
        "path": ".",
        "language": "dart",
        "sources": ["lib"],
        "checks": [],
    }
    with ship_actions.snapshot(root, rev, ship_actions.snapshot_environment(root)) as s:
        dart = s / "lib/firebase_options.dart"
        assert dart.is_file() and not dart.is_symlink()
        assert dart.read_text() == "const key = 'main';\n"
        assert (
            not (s / "lib/.env.dart").exists()
            and not (s / "lib/.env.dart").is_symlink()
        )
        assert dart.resolve() in gate_runner.production_files(s.resolve(), group)
    hook.write_text(
        f"#!/bin/sh\nln -sf '{outside / 'custom.dart'}' \"$PWD/lib/firebase_options.dart\"\n"
    )
    with ship_actions.snapshot(root, rev, ship_actions.snapshot_environment(root)) as s:
        custom = s / "lib/firebase_options.dart"
        assert custom.is_symlink()
        assert custom.resolve() == (outside / "custom.dart").resolve()
    hook.unlink()
    clean = tmp_path / "clean"
    init(clean)
    _write_tree(clean, {"README.md": "hi\n"})
    clean_rev = commit(clean, "start")
    env = ship_actions.snapshot_environment(clean)
    git_spy = Mock(wraps=ship_actions.git)
    monkeypatch.setattr(ship_actions, "git", git_spy)
    with ship_actions.snapshot(clean, clean_rev, env):
        pass
    assert git_spy.call_count == 1


def test_prepare_checkout_initializes_submodule_before_copying_native_config(
    tmp_path: Path,
) -> None:
    sub_origin = tmp_path / "mobile-origin"
    init(sub_origin)
    (sub_origin / "README.md").write_text("sub\n")
    commit(sub_origin, "sub init")
    opt_origin = tmp_path / "optional-origin"
    init(opt_origin)
    (opt_origin / "README.md").write_text("opt\n")
    commit(opt_origin, "opt init")
    root = tmp_path / "project"
    init(root)
    _write_tree(
        root,
        {
            ".gitignore": "GoogleService-Info.plist\n.env\n",
            "mobile/ios/Runner/app.txt": "tracked\n",
            "optional/ios/Runner/app.txt": "tracked\n",
        },
    )
    base_rev = commit(root, "start")
    task = tmp_path / "task"
    git(root, "worktree", "add", "-b", "feature/sub-move", str(task), base_rev)
    git(task, "rm", "-rfq", "mobile", "optional")
    git(
        task,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        str(sub_origin),
        "mobile",
    )
    git(
        task,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        str(opt_origin),
        "optional",
    )
    git(task, "config", "-f", ".gitmodules", "submodule.optional.update", "none")
    rev = commit(task, "move mobile and optional into submodules")
    _write_tree(
        root,
        {
            "mobile/ios/Runner/GoogleService-Info.plist": "<main/>",
            "optional/ios/Runner/GoogleService-Info.plist": "<opt/>",
            "optional/.env": "OPT=1\n",
        },
    )
    prep = tmp_path / "prep"
    git(root, "worktree", "add", "--detach", str(prep), rev)
    env = {
        **ship_actions.snapshot_environment(root),
        "GIT_CONFIG_COUNT": "1",
        "GIT_CONFIG_KEY_0": "protocol.file.allow",
        "GIT_CONFIG_VALUE_0": "always",
    }
    ship_actions.prepare_checkout(root, prep, env)
    assert (prep / "mobile/README.md").read_text() == "sub\n"
    assert not (prep / "mobile/ios/Runner/GoogleService-Info.plist").exists()
    assert list((prep / "optional").iterdir()) == []
    git(
        prep,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "update",
        "--init",
        "--checkout",
        "optional",
    )
    assert (prep / "optional/README.md").read_text() == "opt\n"


def _assert_linked_extra_cases(
    main: Path,
    linked: Path,
    outside: Path,
    rev: str,
    hook: Path,
    group: gate_runner.Group,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    (main / "ios/Runner").mkdir(parents=True)
    (main / "ios/Runner/GoogleService-Info.plist").write_text("<main/>\n")
    (linked / "ios/Runner").mkdir(parents=True)
    (linked / "ios/Runner/GoogleService-Info.plist").symlink_to(
        main.resolve() / "ios/Runner/GoogleService-Info.plist"
    )
    (main / "lib/main_only.dart").write_text("const only = 'main';\n")
    (main / "lib/local_scratch.dart").write_text("const scratch = 'main';\n")
    (main / "lib/.env.local.dart").write_text("const envLocal = 'main';\n")
    (main / "lib/.env.imported.dart").write_text("const envImported = 'main';\n")
    (main / "lib/.env.g.dart").write_text("const envGen = 'main';\n")
    (main / "lib/.env_routes.gr.dart").write_text("const envRoute = 'main';\n")
    hook.write_text(
        "#!/bin/sh\n"
        f"ln -sf '{main.resolve() / 'lib/firebase_options.dart'}' \"$PWD/lib/firebase_options.dart\"\n"
        f"ln -sf '{main.resolve() / 'lib/main_only.dart'}' \"$PWD/lib/main_only.dart\"\n"
        f"ln -sf '{main.resolve() / 'lib/local_scratch.dart'}' \"$PWD/lib/local_scratch.dart\"\n"
        f"ln -sf '{main.resolve() / 'lib/.env.local.dart'}' \"$PWD/lib/.env.local.dart\"\n"
        f"ln -sf '{main.resolve() / 'lib/.env.imported.dart'}' \"$PWD/lib/.env.imported.dart\"\n"
        f"ln -sf '{main.resolve() / 'lib/.env.g.dart'}' \"$PWD/lib/.env.g.dart\"\n"
        f"ln -sf '{main.resolve() / 'lib/.env_routes.gr.dart'}' \"$PWD/lib/.env_routes.gr.dart\"\n"
    )
    hook.chmod(0o755)
    spy = Mock(wraps=ship_actions.worktrees)
    with monkeypatch.context() as patched:
        patched.setattr(ship_actions, "worktrees", spy)
        with ship_actions.snapshot(
            linked, rev, ship_actions.snapshot_environment(linked)
        ) as snap:
            only = snap / "lib/main_only.dart"
            assert only.is_file() and not only.is_symlink()
            assert only.read_text() == "const only = 'main';\n"
            assert only.resolve() in gate_runner.production_files(snap.resolve(), group)
            imported_env = snap / "lib/.env.imported.dart"
            assert imported_env.is_file() and not imported_env.is_symlink()
            assert imported_env.read_text() == "const envImported = 'main';\n"
            for gen_name in ("lib/.env.g.dart", "lib/.env_routes.gr.dart"):
                assert not (snap / gen_name).exists()
                assert not (snap / gen_name).is_symlink()
            scratch = snap / "lib/local_scratch.dart"
            assert not scratch.exists() and not scratch.is_symlink()
            env_dart = snap / "lib/.env.local.dart"
            assert not env_dart.exists() and not env_dart.is_symlink()
            assert not (snap / "ios/Runner/GoogleService-Info.plist").exists()
            assert not (snap / "ios/Runner/GoogleService-Info.plist").is_symlink()
    assert spy.call_count == 1
    _assert_linked_regular_copies(main, linked, outside, rev, hook)


def _assert_linked_regular_copies(
    main: Path, linked: Path, outside: Path, rev: str, hook: Path
) -> None:
    (linked / "lib/firebase_options.dart").unlink()
    (linked / "lib/firebase_options.dart").write_text("const key = 'wt';\n")
    (linked / "ios/Runner/GoogleService-Info.plist").unlink()
    (linked / "ios/Runner/GoogleService-Info.plist").write_text("<wt/>\n")
    (linked / "lib/.env.g.dart").write_text("const envGen = 'main';\n")
    hook.write_text(
        "#!/bin/sh\n"
        f"cp '{main.resolve() / 'lib/firebase_options.dart'}' \"$PWD/lib/firebase_options.dart\"\n"
        f"cp '{main.resolve() / 'lib/local_scratch.dart'}' \"$PWD/lib/local_scratch.dart\"\n"
        f"cp '{main.resolve() / 'lib/.env.local.dart'}' \"$PWD/lib/.env.local.dart\"\n"
        f"cp '{main.resolve() / 'lib/.env.imported.dart'}' \"$PWD/lib/.env.imported.dart\"\n"
        f"cp '{main.resolve() / 'lib/.env.g.dart'}' \"$PWD/lib/.env.g.dart\"\n"
        'mkdir -p "$PWD/ios/Runner"\n'
        f"cp '{main.resolve() / 'ios/Runner/GoogleService-Info.plist'}' \"$PWD/ios/Runner/GoogleService-Info.plist\"\n"
    )
    hook.chmod(0o755)
    with ship_actions.snapshot(
        linked, rev, ship_actions.snapshot_environment(linked)
    ) as snap:
        assert (snap / "lib/firebase_options.dart").read_text() == "const key = 'wt';\n"
        assert (snap / "ios/Runner/GoogleService-Info.plist").read_text() == "<main/>\n"
        assert not (snap / "lib/local_scratch.dart").exists()
        assert not (snap / "lib/.env.local.dart").exists()
        assert not (snap / "lib/.env.g.dart").exists()
        assert (
            snap / "lib/.env.imported.dart"
        ).read_text() == "const envImported = 'main';\n"
    (linked / "lib/.env.g.dart").unlink()
    fresh = main.parent / "post-checkout-fresh"
    git(
        main,
        "-c",
        "core.hooksPath=/dev/null",
        "worktree",
        "add",
        "--detach",
        str(fresh),
        rev,
    )
    try:
        ship_actions.link_local_files(main, fresh)
        assert (fresh / "lib/.env.local.dart").is_file()
        assert not (fresh / "lib/.env.g.dart").exists()
        assert (
            fresh / "lib/.env.imported.dart"
        ).read_text() == "const envImported = 'main';\n"
    finally:
        git(main, "worktree", "remove", "--force", str(fresh))
    hook.write_text(
        "#!/bin/sh\nprintf 'const custom = 1;\\n' > \"$PWD/lib/firebase_options.dart\"\n"
    )
    hook.chmod(0o755)
    with ship_actions.snapshot(
        linked, rev, ship_actions.snapshot_environment(linked)
    ) as snap:
        assert (snap / "lib/firebase_options.dart").read_text() == "const custom = 1;\n"
    (main / "lib/main_only.dart").unlink()
    (main / "lib/main_only.dart").symlink_to(outside / "secret.dart")
    hook.write_text(
        "#!/bin/sh\n"
        f"ln -sf '{main.resolve() / 'lib/main_only.dart'}' \"$PWD/lib/main_only.dart\"\n"
    )
    hook.chmod(0o755)
    with ship_actions.snapshot(
        linked, rev, ship_actions.snapshot_environment(linked)
    ) as snap:
        assert not (snap / "lib/main_only.dart").exists()
        assert not (snap / "lib/main_only.dart").is_symlink()


def test_linked_worktree_snapshot_strips_main_checkout_legacy_dart_symlinks(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    outside = tmp_path / "outside"
    _write_tree(outside, {"secret.dart": "const leak = 1;\n"})
    main = tmp_path / "main"
    init(main)
    _write_tree(
        main,
        {
            ".gitignore": (
                "lib/firebase_options.dart\n"
                "lib/chained.dart\n"
                "lib/main_only.dart\n"
                "lib/local_scratch.dart\n"
                "lib/.env.local.dart\n"
                "lib/.env.imported.dart\n"
                "lib/.env.g.dart\n"
                "lib/.env_routes.gr.dart\n"
                ".dart_tool/\n"
                ".custom-hooks/\n"
                "GoogleService-Info.plist\n"
            ),
            "pubspec.yaml": "name: app\n",
            "test/fixtures/.env.dart": "const fixture = 1;\n",
            "lib/main.dart": (
                "import 'package:app/firebase_options.dart';\n"
                "import 'package:app/chained.dart';\n"
                "import 'package:app/main_only.dart';\n"
                "import 'package:app/.env.imported.dart';\n"
                "import 'package:app/.env.g.dart';\n"
                "import 'package:app/.env_routes.gr.dart';\n"
                "void main() {}\n"
            ),
        },
    )
    rev = commit(main, "start")
    (main / "lib/firebase_options.dart").write_text("const key = 'main';\n")
    (main / "lib/chained.dart").symlink_to(outside / "secret.dart")
    linked = tmp_path / "linked"
    git(main, "worktree", "add", "-b", "feature/wt", str(linked), rev)
    (linked / "lib/firebase_options.dart").write_text("const key = 'wt';\n")
    (linked / "lib/chained.dart").symlink_to(main / "lib/chained.dart")
    hook = main / ".git/hooks/post-checkout"
    hook.write_text(
        "#!/bin/sh\n"
        f"ln -sf '{main.resolve() / 'lib/firebase_options.dart'}' \"$PWD/lib/firebase_options.dart\"\n"
        f"ln -sf '{main.resolve() / 'lib/chained.dart'}' \"$PWD/lib/chained.dart\"\n"
    )
    hook.chmod(0o755)
    group: gate_runner.Group = {
        "path": ".",
        "language": "dart",
        "sources": ["lib"],
        "checks": [],
    }
    with ship_actions.snapshot(
        linked, rev, ship_actions.snapshot_environment(linked)
    ) as snap:
        dart = snap / "lib/firebase_options.dart"
        assert dart.is_file() and not dart.is_symlink()
        assert dart.read_text() == "const key = 'wt';\n"
        assert dart.resolve() in gate_runner.production_files(snap.resolve(), group)
        chained = snap / "lib/chained.dart"
        assert not chained.exists() and not chained.is_symlink()
    (linked / "lib/firebase_options.dart").unlink()
    (linked / "lib/firebase_options.dart").symlink_to(
        main.resolve() / "lib/firebase_options.dart"
    )
    with ship_actions.snapshot(
        linked, rev, ship_actions.snapshot_environment(linked)
    ) as snap:
        dart = snap / "lib/firebase_options.dart"
        assert dart.is_file() and not dart.is_symlink()
        assert dart.read_text() == "const key = 'main';\n"
        assert dart.resolve() in gate_runner.production_files(snap.resolve(), group)
        assert (snap / "test/fixtures/.env.dart").read_text() == "const fixture = 1;\n"
    _assert_linked_extra_cases(main, linked, outside, rev, hook, group, monkeypatch)
    _assert_clean_linked_snapshot_work(tmp_path, linked, rev, hook, monkeypatch)


def _assert_clean_linked_snapshot_work(
    tmp_path: Path,
    linked: Path,
    rev: str,
    hook: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    with monkeypatch.context() as patched:
        for fake in (Mock(return_value=[]), Mock(side_effect=ShippingError("none"))):
            patched.setattr(ship_actions, "worktrees", fake)
            with ship_actions.snapshot(
                linked, rev, ship_actions.snapshot_environment(linked)
            ) as snap:
                assert (snap / "lib/firebase_options.dart").is_file()
    hook.write_text("#!/bin/sh\nexit 0\n")
    hook.chmod(0o755)
    (linked / "ios/Runner/GoogleService-Info.plist").unlink()
    (linked / "lib/chained.dart").unlink()
    (linked / "lib/firebase_options.dart").unlink()
    (linked / "lib/rel_alias.dart").symlink_to("main.dart")
    (linked / "test/fixtures/.env.other.dart").write_text("const other = 1;\n")
    other_rev = commit(linked, "tracked relative dart symlink and extra env fixture")
    git(linked, "reset", "--hard", rev)
    (linked / ".dart_tool").mkdir()
    (linked / ".dart_tool/package_config.json").write_text("{}\n")
    (linked / ".custom-hooks").mkdir()
    (linked / ".custom-hooks/shim").write_text("#!/bin/sh\n")
    (linked / ".custom-hooks/post-checkout").write_text("#!/bin/sh\nexit 0\n")
    (linked / ".custom-hooks/post-checkout").chmod(0o755)
    inc = tmp_path / "worktree-hooks.gitconfig"
    inc.write_text("[core]\n\thooksPath = .custom-hooks\n")
    git(linked, "config", "extensions.worktreeConfig", "true")
    git(linked, "config", "--worktree", "include.path", str(inc))
    env = ship_actions.snapshot_environment(linked)
    git_spy = Mock(wraps=ship_actions.git)
    monkeypatch.setattr(ship_actions, "git", git_spy)
    monkeypatch.setattr(
        ship_actions, "worktrees", Mock(side_effect=AssertionError("called worktrees"))
    )
    with ship_actions.snapshot(linked, other_rev, env) as snap:
        assert (snap / "test/fixtures/.env.dart").read_text() == "const fixture = 1;\n"
        assert (
            snap / "test/fixtures/.env.other.dart"
        ).read_text() == "const other = 1;\n"
        assert (snap / "lib/rel_alias.dart").is_symlink()
        assert (snap / ".custom-hooks/shim").is_file()
    assert git_spy.call_count == 2
    git(linked, "config", "--worktree", "--unset", "include.path")
    monkeypatch.undo()
    before_wts = len(ship_actions.worktrees(linked))
    hook.write_text("#!/bin/sh\nexit 7\n")
    hook.chmod(0o755)
    with (
        pytest.raises(subprocess.CalledProcessError) as exc,
        ship_actions.snapshot(linked, rev, env),
    ):
        pass
    assert exc.value.returncode == 7
    assert len(ship_actions.worktrees(linked)) == before_wts
    hook.write_text("#!/bin/sh\nexit 0\n")
    hook.chmod(0o755)
    sub = tmp_path / "sub"
    init(sub)
    _write_tree(sub, {"lib/target.dart": "const x = 1;\n"})
    (sub / "lib/alias.dart").symlink_to("target.dart")
    commit(sub, "tracked dart symlink in submodule")
    git(
        linked,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        str(sub),
        "vendor/sub",
    )
    sub_rev = commit(linked, "add submodule with dart symlink")
    with ship_actions.snapshot(linked, sub_rev, env) as snap:
        assert (snap / "vendor/sub/lib/alias.dart").is_symlink()
