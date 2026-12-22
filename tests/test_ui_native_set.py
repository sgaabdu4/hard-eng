"""A Flutter localization file is a native change: it needs a native pair, never a browser capture."""

from pathlib import Path

import local_ui_proof
import pytest
import shipping
import ui_proof
from conftest import commit, git
from test_local_ui_proof import clear_ci, flutter_app_root
from test_look_rename_cases import held_first
from test_shipping import FakeGitHub, Fixture
from test_ui_quality import (
    GUIDELINE_TEST,
    NO_UX,
    REAL_UX,
    VISIBLE_FILE,
    file_change,
    flutter_ship,
    native_ready,
    ready,
    ship_setup,
    write_look,
)

ARB_CHANGE = file_change("app/lib/l10n/app_en.arb", '-"title": "Old"\n+"title": "New"')


def test_a_flutter_change_with_a_localization_file_needs_only_the_native_proof(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, fake = flutter_ship(
        tmp_path / "a", monkeypatch, {"card_test.dart": GUIDELINE_TEST}, [ARB_CHANGE]
    )
    native_ready(fixture, fake, monkeypatch)
    ready(fixture.root, fixture)


def test_a_web_change_with_a_localization_file_still_needs_a_browser_capture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, fake = ship_setup(tmp_path, monkeypatch, files=[VISIBLE_FILE, ARB_CHANGE])
    native_ready(fixture, fake, monkeypatch)
    with pytest.raises(shipping.ShippingError, match="matches no measured capture"):
        ready(fixture.root, fixture)


def test_a_localization_file_alone_is_a_native_change() -> None:
    assert ui_proof.is_native(["app/lib/l10n/app_en.arb"])
    assert ui_proof.is_native(["app/lib/ui/card.dart", "app/lib/l10n/app_en.arb"])
    assert not ui_proof.is_native(["src/App.tsx", "app/lib/l10n/app_en.arb"])


def test_the_local_complete_check_takes_a_localization_file_as_native(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = flutter_app_root(tmp_path)
    (root / "app/lib/l10n").mkdir(parents=True)
    (root / "app/test/card_test.dart").write_text(GUIDELINE_TEST)
    (root / "app/lib/l10n/app_en.arb").write_text('{\n  "title": "Old"\n}\n')
    commit(root, "base")
    git(root, "branch", "-f", "main", "HEAD")
    git(root, "update-ref", "refs/remotes/origin/main", git(root, "rev-parse", "main"))
    (root / "app/lib/ui/card.dart").write_text("Widget card() => Text('New');\n")
    (root / "app/lib/l10n/app_en.arb").write_text('{\n  "title": "New"\n}\n')
    (root / "PLAN.md").write_text(
        (root / "PLAN.md").read_text().replace(NO_UX, REAL_UX)
    )
    commit(root, "native change with a localization file")
    head = git(root, "rev-parse", "HEAD").strip()
    write_look(root, head, b"native-shot")
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None


def test_native_assets_are_native_only_when_owned_by_native_packages(
    tmp_path: Path,
) -> None:
    import json

    swift_root = tmp_path / "swift-app"
    swift_root.mkdir()
    (swift_root / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [{"path": ".", "language": "swift", "checks": []}]})
    )
    assert ui_proof.is_native(
        ["Sources/App/Icon.swift", "Resources/example.svg"], swift_root
    )
    assert ui_proof.is_native(["Resources/example.svg"], swift_root)
    assert ui_proof.is_native(["Resources/AppIcon.icns"], swift_root)
    assert not ui_proof.is_native(
        ["Sources/App/Icon.swift", "Sources/App/page.html"], swift_root
    )

    nested_swift = tmp_path / "nested-swift"
    nested_swift.mkdir()
    (nested_swift / "hard-eng.gates.json").write_text(
        json.dumps(
            {"packages": [{"path": "Sources/App", "language": "swift", "checks": []}]}
        )
    )
    assert ui_proof.is_native(["Resources/example.svg"], nested_swift)

    mono = tmp_path / "monorepo"
    mono.mkdir()
    (mono / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [
                    {"path": "web", "language": "javascript", "checks": []},
                    {"path": "app", "language": "dart", "checks": []},
                ]
            }
        )
    )
    assert ui_proof.is_native(["app/lib/card.dart", "app/assets/icon.svg"], mono)
    (mono / "app/web").mkdir(parents=True)
    (mono / "app/web/index.html").write_text("<html></html>\n")
    assert not ui_proof.is_native(["app/web/icons/brand.svg"], mono)
    assert not ui_proof.is_native(
        ["app/lib/card.dart", "app/web/icons/brand.svg"], mono
    )
    assert not ui_proof.is_native(["app/lib/card.dart", "web/public/logo.svg"], mono)
    assert not ui_proof.is_native(["app/lib/card.dart", "shared/logo.svg"], mono)
    assert not ui_proof.is_native(["web/public/logo.svg"], mono)
    assert ui_proof.is_native(["Sources/App/Icon.swift", "Resources/example.svg"])
    assert not ui_proof.is_native(["Resources/example.svg"])


def test_basic_mode_swift_and_cocoa_assets_are_native_only_without_web_ui(
    tmp_path: Path,
) -> None:
    import json

    for order in (
        [{"path": ".", "language": "dart"}, {"path": ".", "language": "javascript"}],
        [{"path": ".", "language": "javascript"}, {"path": ".", "language": "dart"}],
    ):
        shared = tmp_path / f"shared-{order[0]['language']}"
        shared.mkdir()
        (shared / "hard-eng.gates.json").write_text(
            json.dumps({"packages": [{**pkg, "checks": []} for pkg in order]})
        )
        assert not ui_proof.is_native(["public/hero.png"], shared)
        assert not ui_proof.is_native(["lib/card.dart", "web/logo.svg"], shared)

    swiftpm = tmp_path / "swiftpm-basic"
    swiftpm.mkdir()
    (swiftpm / "Package.swift").write_text("// swift-tools-version: 5.9\n")
    (swiftpm / "Sources/App").mkdir(parents=True)
    (swiftpm / "Sources/App/Panel.swift").write_text(
        "import SwiftUI\nstruct Panel: View { var body: some View { EmptyView() } }\n"
    )
    (swiftpm / "Resources/Help").mkdir(parents=True)
    (swiftpm / "Resources/Help/index.html").write_text("<html>Help</html>\n")
    (swiftpm / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [],
                "shipping": {"ui_paths": ["Sources/App/*", "Resources/*.svg"]},
            }
        )
    )
    assert ui_proof.is_native(["Resources/example.svg"], swiftpm)
    assert ui_proof.is_native(["Resources/AppIcon.icns"], swiftpm)
    assert ui_proof.is_native(
        ["Sources/App/Panel.swift", "Resources/example.svg"], swiftpm
    )

    swift_with_site = tmp_path / "swiftpm-site"
    (swift_with_site / "Sources/App").mkdir(parents=True)
    (swift_with_site / "site/images").mkdir(parents=True)
    (swift_with_site / "Package.swift").write_text("// swift-tools-version: 5.9\n")
    (swift_with_site / "Sources/App/Panel.swift").write_text("import SwiftUI\n")
    (swift_with_site / "site/support.html").write_text("<html>Support</html>\n")
    (swift_with_site / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [],
                "shipping": {"ui_paths": ["Sources/App/*", "site/**"]},
            }
        )
    )
    assert not ui_proof.is_native(["site/images/logo.svg"], swift_with_site)

    cocoa_app = tmp_path / "cocoa-app"
    (cocoa_app / "Sources/App").mkdir(parents=True)
    (cocoa_app / "Sources/App/MainController.swift").write_text(
        "import Cocoa\nfinal class MainController: NSViewController {}\n"
    )
    (cocoa_app / "hard-eng.gates.json").write_text(json.dumps({"packages": []}))
    assert ui_proof.is_native(
        ["Sources/App/MainController.swift", "Assets.xcassets/icon.svg"], cocoa_app
    )

    swift_server = tmp_path / "swiftpm-vapor"
    (swift_server / "Resources/Views").mkdir(parents=True)
    (swift_server / "Sources/App").mkdir(parents=True)
    (swift_server / "Package.swift").write_text("// swift-tools-version: 5.9\n")
    (swift_server / "Sources/App/routes.swift").write_text("func routes() {}\n")
    (swift_server / "Resources/Views/home.leaf").write_text("<h1>Hi</h1>\n")
    (swift_server / "hard-eng.gates.json").write_text(json.dumps({"packages": []}))
    assert not ui_proof.is_native(["Public/images/brand.svg"], swift_server)


def test_basic_mode_mixed_and_sibling_packages_fail_closed(tmp_path: Path) -> None:
    import json

    swift_with_py = tmp_path / "swiftpm-python"
    (swift_with_py / "Sources/App").mkdir(parents=True)
    (swift_with_py / "Package.swift").write_text("// swift-tools-version: 5.9\n")
    (swift_with_py / "Sources/App/Icon.swift").write_text(
        "import SwiftUI\nstruct Icon: View { var body: some View { EmptyView() } }\n"
    )
    (swift_with_py / "hard-eng.gates.json").write_text(
        json.dumps(
            {"packages": [{"path": "scripts", "language": "python", "checks": []}]}
        )
    )
    assert ui_proof.is_native(
        ["Sources/App/Icon.swift", "Resources/example.svg"], swift_with_py
    )
    assert ui_proof.is_native(["Resources/example.svg"], swift_with_py)
    assert not ui_proof.is_native(["scripts/chart.svg"], swift_with_py)

    mixed_basic = tmp_path / "mixed-basic"
    (mixed_basic / "Sources/App").mkdir(parents=True)
    (mixed_basic / "Package.swift").write_text("// swift-tools-version: 5.9\n")
    (mixed_basic / "Sources/App/Icon.swift").write_text(
        "import SwiftUI\nstruct Icon: View { var body: some View { EmptyView() } }\n"
    )
    (mixed_basic / "web").mkdir()
    (mixed_basic / "web/index.html").write_text("<html></html>\n")
    (mixed_basic / "hard-eng.gates.json").write_text(json.dumps({"packages": []}))
    assert not ui_proof.is_native(["Resources/example.svg"], mixed_basic)
    assert not ui_proof.is_native(
        ["Sources/App/Icon.swift", "web/logo.svg"], mixed_basic
    )

    xcode = tmp_path / "xcode-only"
    (xcode / "App.xcodeproj").mkdir(parents=True)
    (xcode / "App").mkdir()
    (xcode / "App/AppDelegate.swift").write_text("import UIKit\n")
    (xcode / "hard-eng.gates.json").write_text(json.dumps({"packages": []}))
    assert ui_proof.is_native(["App/Assets.xcassets/logo.png"], xcode)


def test_local_complete_check_treats_swift_with_svg_asset_as_native(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import json

    from conftest import init

    clear_ci(monkeypatch)
    root = tmp_path / "swift-repo"
    init(root)
    (root / "Package.swift").write_text("// swift-tools-version: 5.9\n")
    (root / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "version": 1,
                "packages": [],
                "shared": [],
                "shipping": {
                    "base": "main",
                    "checks": ["hard-eng"],
                    "ui_paths": ["Sources/App/*", "Resources/*"],
                    "ui_library": ["Sources/App/*"],
                    "ci_seconds": 180,
                    "pre_push_seconds": 180,
                    "delivery": [],
                },
            }
        )
    )
    (root / "Sources/App").mkdir(parents=True)
    (root / "Resources").mkdir(parents=True)
    (root / "Sources/App/View.swift").write_text(
        'struct Panel: View { var body: some View { Text("Old") } }\n'
    )
    (root / "PLAN.md").write_text(REAL_UX)
    commit(root, "base")
    git(root, "branch", "-f", "main", "HEAD")
    git(root, "update-ref", "refs/remotes/origin/main", git(root, "rev-parse", "main"))
    (root / "Resources/example.svg").write_text("<svg></svg>\n")
    commit(root, "add svg asset to basic-mode swift app")
    head = git(root, "rev-parse", "HEAD").strip()
    write_look(root, head, b"native-shot")
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None


def test_flutter_web_classification_reads_judged_commit_and_fails_closed(
    tmp_path: Path,
) -> None:
    import json

    from conftest import init

    mobile = tmp_path / "mobile-only-flutter"
    (mobile / "web/icons").mkdir(parents=True)
    (mobile / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [{"path": ".", "language": "dart", "checks": []}]})
    )
    (mobile / "web/privacy.html").write_text("<html>Privacy</html>\n")
    (mobile / "web/icons/brand.svg").write_text("<svg></svg>\n")
    assert not ui_proof.is_native(["web/icons/brand.svg"], mobile)
    assert not ui_proof.is_native(["web/privacy.html"], mobile)

    moved = tmp_path / "moved-flutter-web"
    init(moved)
    (moved / "app/web/icons").mkdir(parents=True)
    (moved / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [{"path": "app", "language": "dart", "checks": []}]})
    )
    (moved / "app/web/index.html").write_text("<html></html>\n")
    (moved / "app/web/icons/brand.svg").write_text("<svg></svg>\n")
    commit(moved, "flutter web icon change under app/")
    pr_head = git(moved, "rev-parse", "HEAD").strip()

    (moved / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [{"path": ".", "language": "dart", "checks": []}]})
    )
    (moved / "app/web/index.html").unlink()
    commit(moved, "later move of flutter package to root")

    assert not ui_proof.is_native(["app/web/icons/brand.svg"], moved, pr_head)
    later_head = git(moved, "rev-parse", "HEAD").strip()
    assert not ui_proof.is_native(
        ["app/web/icons/brand.svg"], moved, (later_head, pr_head)
    )
    assert not ui_proof.is_native(
        ["app/web/icons/brand.svg"], moved, (later_head, pr_head, "a" * 40)
    )
    assert ui_proof.is_native(["app/assets/icon.svg"], moved, (later_head, "a" * 40))
    assert not ui_proof.is_native(["app/assets/icon.svg"], moved, "a" * 40)

    sparse = tmp_path / "sparse-swift"
    init(sparse)
    (sparse / "Sources/App").mkdir(parents=True)
    (sparse / "Resources").mkdir()
    (sparse / "Sources/App/View.swift").write_text("import SwiftUI\n")
    (sparse / "Resources/example.svg").write_text("<svg></svg>\n")
    (sparse / "hard-eng.gates.json").write_text(json.dumps({"packages": []}))
    commit(sparse, "swift app")
    git(sparse, "update-index", "--skip-worktree", "Sources/App/View.swift")
    (sparse / "Sources/App/View.swift").unlink()
    assert ui_proof.is_native(["Resources/example.svg"], sparse)


def _carry_chain_repo(tmp_path: Path) -> tuple[Path, str, str, str, Path]:
    import json

    from conftest import init

    repo = tmp_path / "carry-chain"
    init(repo)
    (repo / "app/web/icons").mkdir(parents=True)
    (repo / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [{"path": "app", "language": "dart", "checks": []}]})
    )
    (repo / "app/web/icons/brand.svg").write_text("<svg></svg>\n")
    commit(repo, "web head")
    old_web = git(repo, "rev-parse", "HEAD").strip()

    (repo / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [{"path": ".", "language": "dart", "checks": []}]})
    )
    commit(repo, "middle native head")
    middle = git(repo, "rev-parse", "HEAD").strip()

    (repo / "notes.txt").write_text("docs\n")
    commit(repo, "latest native head")
    head = git(repo, "rev-parse", "HEAD").strip()
    look_dir = repo / ".git/hard-eng/look"
    look_dir.mkdir(parents=True)
    return repo, old_web, middle, head, look_dir


def test_backing_record_is_web_follows_multi_hop_carry_only_for_attached_images(
    tmp_path: Path,
) -> None:
    import json

    import look_passes
    import native_ui

    repo, old_web, middle, head, look_dir = _carry_chain_repo(tmp_path)
    shot1, shot2 = tmp_path / "shot1.png", tmp_path / "shot2.png"
    base_old: dict[str, object] = {
        "head": old_web,
        "outcome": "clean",
        "images": [{"sha256": "d1", "read": True}],
    }
    mid_record = look_passes.combined([shot1], held_first(base_old), base_old, None)
    mid_record["head"] = middle
    head_record = look_passes.combined(
        [shot1, shot2],
        held_first(mid_record),
        mid_record,
        {"outcome": "clean", "images": [{"sha256": "d2", "read": True}]},
    )
    head_record["head"] = head
    (look_dir / f"{middle}-1.json").write_text(
        json.dumps({"head": middle, "images": [{"sha256": "d1"}]})
    )
    (look_dir / f"{old_web}-other.json").write_text(
        json.dumps({"head": old_web, "images": [{"sha256": "d2"}]})
    )
    (look_dir / f"{head}-1.json").write_text(json.dumps(head_record))

    visible = ["app/web/icons/brand.svg"]
    assert native_ui.backing_record_is_web(repo, head, visible, {"d1"}, lambda _: True)
    assert not native_ui.backing_record_is_web(
        repo, head, visible, {"d2"}, lambda _: True
    )

    native_base: dict[str, object] = {
        "head": middle,
        "outcome": "clean",
        "images": [{"sha256": "d4", "read_at": "T4", "read": True}],
    }
    native_reused = look_passes.combined(
        [shot1], held_first(native_base), native_base, None, repo
    )
    native_reused_head = "d" * 40
    native_reused["head"] = native_reused_head
    (look_dir / f"{middle}-unrelated.json").write_text(
        json.dumps(
            {
                "head": middle,
                "outcome": "clean",
                "images": [
                    {
                        "sha256": "d4",
                        "read_at": "T4",
                        "read": True,
                        "carried_from": old_web,
                        "carried_heads": [old_web],
                    }
                ],
            }
        )
    )
    (look_dir / f"{native_reused_head}-native.json").write_text(
        json.dumps(native_reused)
    )
    assert not native_ui.backing_record_is_web(
        repo, native_reused_head, visible, {"d4"}, lambda _: True
    )


def test_backing_record_is_web_resolves_legacy_carried_from_chains(
    tmp_path: Path,
) -> None:
    import json

    import look_passes
    import native_ui

    repo, old_web, middle, _, look_dir = _carry_chain_repo(tmp_path)
    shot1 = tmp_path / "shot1.png"
    visible = ["app/web/icons/brand.svg"]

    legacy_head = "b" * 40
    (look_dir / f"{middle}-legacy.json").write_text(
        json.dumps(
            {
                "head": middle,
                "outcome": "clean",
                "images": [
                    {
                        "sha256": "d3",
                        "read_at": "T1",
                        "read": True,
                        "carried_from": old_web,
                    }
                ],
            }
        )
    )
    legacy_record: dict[str, object] = {
        "head": legacy_head,
        "outcome": "clean",
        "images": [
            {"sha256": "d3", "read_at": "T1", "read": True, "carried_from": middle}
        ],
    }
    (look_dir / f"{legacy_head}-legacy.json").write_text(json.dumps(legacy_record))
    assert native_ui.backing_record_is_web(
        repo, legacy_head, visible, {"d3"}, lambda _: True
    )
    held = held_first(legacy_record)
    reused = look_passes.combined([shot1], held, legacy_record, None, repo)
    reused_head = "c" * 40
    reused["head"] = reused_head
    (look_dir / f"{middle}-legacy.json").unlink()
    (look_dir / f"{reused_head}-legacy.json").write_text(json.dumps(reused))
    assert native_ui.backing_record_is_web(
        repo, reused_head, visible, {"d3"}, lambda _: True
    )

    (look_dir / f"{middle}-directread.json").write_text(
        json.dumps(
            {
                "head": middle,
                "outcome": "clean",
                "images": [{"sha256": "d4", "read_at": "T4", "read": True}],
            }
        )
    )
    for suffix, outcome, digest, stamp, target in (
        ("direct", "clean", "d4", "T4", "e" * 40),
        ("notdone", "not done", "d5", "T5", "f" * 40),
    ):
        (look_dir / f"{middle}-{suffix}.json").write_text(
            json.dumps(
                {
                    "head": middle,
                    "outcome": outcome,
                    "images": [
                        {
                            "sha256": digest,
                            "read_at": stamp,
                            "read": True,
                            "carried_from": old_web,
                        }
                    ],
                }
            )
        )
        (look_dir / f"{target}-legacy.json").write_text(
            json.dumps(
                {
                    "head": target,
                    "outcome": "clean",
                    "images": [
                        {
                            "sha256": digest,
                            "read_at": stamp,
                            "read": True,
                            "carried_from": middle,
                        }
                    ],
                }
            )
        )
        assert native_ui.backing_record_is_web(
            repo, target, visible, {digest}, lambda _: True
        )


APPKIT_TOOLBAR = (
    "import AppKit\nfinal class ToolbarView: NSStackView {\n  func update() {}\n}\n"
)
APPKIT_MENU_CONTROLLER = (
    "import AppKit\n"
    "final class MenuController: NSObject {\n"
    "  func buildMenu() -> NSMenu {\n"
    "    let menu = NSMenu()\n"
    '    menu.addItem(NSMenuItem(title: "Open", action: nil, keyEquivalent: "o"))\n'
    "    return menu\n"
    "  }\n"
    "}\n"
)
SWIFT_HELPER = "import Foundation\nstruct ToolbarState { let count: Int }\n"


@pytest.mark.parametrize(
    ("name", "source"),
    [
        ("Sources/App/ToolbarView.swift", APPKIT_TOOLBAR),
        ("Sources/App/MenuController.swift", APPKIT_MENU_CONTROLLER),
    ],
    ids=["appkit-stack-view", "appkit-menu-controller"],
)
def test_swift_appkit_pr_passes_ship_ready_with_native_look_and_no_browser_capture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name: str, source: str
) -> None:
    fixture, fake = ship_setup(
        tmp_path,
        monkeypatch,
        files=[file_change(name, "+  let updated = true")],
        committed={name: source},
    )
    native_ready(fixture, fake, monkeypatch)
    ready(fixture.root, fixture)


def test_native_pr_with_empty_visible_set_and_after_images_passes_ship_ready(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import pr_text

    real_ui_problem = pr_text.ui_problem
    for folder in ("basic-appkit", "swift-pkg", "mono-dart-only", "appkit-na-refused"):
        (tmp_path / folder).mkdir()

    def ready_with_real_pr_text(
        folder: str,
        files: list[dict[str, object]],
        committed: dict[str, str],
        packages: list[dict[str, object]] | None = None,
    ) -> tuple[Fixture, FakeGitHub]:
        fixture, fake = ship_setup(
            tmp_path / folder,
            monkeypatch,
            ux=NO_UX,
            files=[*files, {"filename": "PLAN.md", "status": "modified"}],
            committed=committed,
            packages=packages,
        )
        monkeypatch.setattr(pr_text, "ui_problem", real_ui_problem)
        fake.codeowners["PLAN.md"] = (fixture.root / "PLAN.md").read_text()
        fake.codeowners.update(committed)
        native_ready(fixture, fake, monkeypatch)
        return fixture, fake

    basic_fixture, _ = ready_with_real_pr_text(
        "basic-appkit",
        [file_change("Sources/App/ToolbarState.swift", "+let step = 2")],
        {
            "Sources/App/ToolbarView.swift": APPKIT_TOOLBAR,
            "Sources/App/ToolbarState.swift": SWIFT_HELPER,
        },
    )
    ready(basic_fixture.root, basic_fixture)

    pkg_fixture, _ = ready_with_real_pr_text(
        "swift-pkg",
        [file_change("Sources/App/ToolbarState.swift", "+let step = 2")],
        {"Sources/App/ToolbarState.swift": SWIFT_HELPER},
        packages=[{"path": ".", "language": "swift", "checks": []}],
    )
    ready(pkg_fixture.root, pkg_fixture)

    mono_fixture, _ = ready_with_real_pr_text(
        "mono-dart-only",
        [file_change("app/lib/logic.dart", "+int g(int a) => a + 1;")],
        {"app/lib/logic.dart": "int g(int a) => a + 1;\n"},
        packages=[
            {"path": "web", "language": "javascript", "checks": []},
            {"path": "app", "language": "dart", "checks": []},
        ],
    )
    ready(mono_fixture.root, mono_fixture)

    appkit_na, _ = ready_with_real_pr_text(
        "appkit-na-refused",
        [file_change("Sources/App/ToolbarView.swift", "+  let updated = true")],
        {"Sources/App/ToolbarView.swift": APPKIT_TOOLBAR},
    )
    with pytest.raises(shipping.ShippingError, match="ux_reference says N/A"):
        ready(appkit_na.root, appkit_na)


@pytest.mark.parametrize(
    ("label", "files", "committed", "packages"),
    [
        (
            "web-nonvisual-ts",
            [file_change("src/api.ts", "-const a = 1\n+const a = 2")],
            {"src/api.ts": "const a = 2;\n"},
            None,
        ),
        (
            "web-comment-only-tsx",
            [file_change("src/App.tsx", "-// old\n+// new")],
            {"src/App.tsx": "// new\nexport const App = () => <p>Hi</p>;\n"},
            None,
        ),
        (
            "mixed-mono-dart-and-web",
            [
                file_change("app/lib/logic.dart", "+int g(int a) => a + 1;"),
                file_change("src/api.ts", "+const a = 2;"),
            ],
            {
                "app/lib/logic.dart": "int g(int a) => a + 1;\n",
                "src/api.ts": "const a = 2;\n",
            },
            [
                {"path": "src", "language": "javascript", "checks": []},
                {"path": "app", "language": "dart", "checks": []},
            ],
        ),
        (
            "flutter-web-dart",
            [file_change("app/web/helper.dart", "+int g(int a) => a + 1;")],
            {"app/web/helper.dart": "int g(int a) => a + 1;\n"},
            [{"path": "app", "language": "dart", "checks": []}],
        ),
        (
            "flutter-web-svg-comment",
            [file_change("app/web/icons/brand.svg", "-// old\n+// new")],
            {"app/web/icons/brand.svg": "<svg></svg>\n"},
            [{"path": "app", "language": "dart", "checks": []}],
        ),
        (
            "swift-vapor-server",
            [file_change("Sources/App/routes.swift", "+func routes() {}")],
            {
                "Sources/App/routes.swift": "func routes() {}\n",
                "Resources/Views/home.leaf": "<h1>Hi</h1>\n",
            },
            None,
        ),
        (
            "swift-vapor-root-package",
            [file_change("Sources/App/routes.swift", "+func routes() {}")],
            {
                "Sources/App/routes.swift": "func routes() {}\n",
                "Resources/Views/home.leaf": "<h1>Hi</h1>\n",
            },
            [{"path": ".", "language": "swift", "checks": []}],
        ),
        (
            "mixed-basic-swift-and-html",
            [file_change("Sources/App/ToolbarState.swift", "+let step = 2")],
            {
                "Sources/App/ToolbarView.swift": APPKIT_TOOLBAR,
                "Sources/App/ToolbarState.swift": SWIFT_HELPER,
                "src/index.html": "<html></html>\n",
            },
            None,
        ),
    ],
    ids=lambda item: item if isinstance(item, str) else "",
)
def test_empty_visible_fallback_fails_closed_for_web_and_mixed_repos(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    label: str,
    files: list[dict[str, object]],
    committed: dict[str, str],
    packages: list[dict[str, object]] | None,
) -> None:
    (tmp_path / label).mkdir()
    fixture, fake = ship_setup(
        tmp_path / label,
        monkeypatch,
        ux=NO_UX,
        files=files,
        committed=committed,
        packages=packages,
    )
    native_ready(fixture, fake, monkeypatch)
    with pytest.raises(shipping.ShippingError, match="matches no measured capture"):
        ready(fixture.root, fixture)


def test_evidence_problem_fails_closed_with_empty_visible_and_no_changed_ui(
    tmp_path: Path,
) -> None:
    from conftest import init

    repo = tmp_path / "empty-fallback"
    init(repo)
    (repo / "Sources/App").mkdir(parents=True)
    (repo / "Sources/App/ToolbarView.swift").write_text(APPKIT_TOOLBAR)
    commit(repo, "appkit")
    head = git(repo, "rev-parse", "HEAD").strip()
    problem = ui_proof.evidence_problem(repo, head, "", [b"shot"], [])
    assert problem is not None and "matches no measured capture" in problem


def _write_carried_look(
    root: Path,
    tmp_path: Path,
    old_record: dict[str, object],
    new_head: str,
    after: bytes,
) -> dict[str, object]:
    import json

    import look
    import look_passes

    shot = tmp_path / "shot.png"
    shot.write_bytes(after)
    digest = ui_proof.sha256(after)
    held = held_first(old_record)
    carried = look_passes.combined([shot], held, old_record, None, root)
    carried["head"] = new_head
    record_path = look.record_path(root, new_head, [digest])
    record_path.parent.mkdir(parents=True, exist_ok=True)
    record_path.write_text(json.dumps(carried))
    return carried


def test_empty_visible_reused_web_look_record_fails_closed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look
    from test_shipping import _UI_BODY, _UNDO
    from test_ui_quality import serve_attachments

    fixture, _ = ship_setup(
        tmp_path,
        monkeypatch,
        ux=NO_UX,
        files=[file_change("Sources/App/ToolbarState.swift", "+let step = 2")],
        committed={
            "Sources/App/ToolbarView.swift": APPKIT_TOOLBAR,
            "Sources/App/ToolbarState.swift": SWIFT_HELPER,
            "src/index.html": "<html></html>\n",
        },
    )
    root = fixture.root
    after = b"reused-web-shot"
    old_record = write_look(root, fixture.head, after)

    (root / "src/index.html").unlink()
    commit(root, "remove web page")
    native_head = git(root, "rev-parse", "HEAD").strip()
    carried = _write_carried_look(root, tmp_path, old_record, native_head, after)

    serve_attachments(monkeypatch, after)
    assert ui_proof.is_native(
        ["Sources/App/ToolbarState.swift"], root, native_head, verify_native=True
    )
    problem = ui_proof.ship_problem(
        root,
        native_head,
        f"{_UI_BODY}\n{look.block_text(carried)}\n{_UNDO}",
        [file_change("Sources/App/ToolbarState.swift", "+let step = 2")],
        ["src/**", "app/**", "Sources/**"],
        (root / "PLAN.md").read_text(),
        ["https://github.com/user-attachments/assets/new-image"],
        "main",
        count_reads=False,
    )
    assert problem is not None and "matches no measured capture" in problem


def test_local_complete_check_handles_swift_appkit_and_flutter_web_dart(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import json

    from conftest import init

    clear_ci(monkeypatch)
    root = tmp_path / "appkit-local"
    init(root)
    (root / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "version": 1,
                "packages": [],
                "shared": [],
                "shipping": {
                    "base": "main",
                    "checks": ["hard-eng"],
                    "ui_paths": ["Sources/App/*", "Resources/*"],
                    "ci_seconds": 180,
                    "pre_push_seconds": 180,
                    "delivery": [],
                },
            }
        )
    )
    (root / "Sources/App").mkdir(parents=True)
    (root / "Sources/App/ToolbarView.swift").write_text(
        "final class ToolbarView: NSStackView { func old() {} }\n"
    )
    (root / "PLAN.md").write_text("# AppKit\n\nStatus: Draft\n")
    commit(root, "base")
    git(root, "branch", "-f", "main", "HEAD")
    git(root, "update-ref", "refs/remotes/origin/main", git(root, "rev-parse", "main"))

    (root / "Sources/App/ToolbarView.swift").write_text(
        "final class ToolbarView: NSStackView { func updated() {} }\n"
    )
    (root / "PLAN.md").write_text(
        f"# AppKit\n\nStatus: Complete\n\n## ux_reference\n{NO_UX}\n"
    )
    commit(root, "edit appkit stack view")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "ux_reference says N/A" in problem

    (root / "PLAN.md").write_text(
        f"# AppKit\n\nStatus: Complete\n\n## ux_reference\n{REAL_UX}\n"
    )
    commit(root, "add ux reference")
    head = git(root, "rev-parse", "HEAD").strip()
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "Look review" in problem
    write_look(root, head, b"appkit-shot")
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None
    assert ui_proof.is_native(["Resources/icon.svg"], root)

    mono = tmp_path / "flutter-web-dart"
    mono.mkdir()
    (mono / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [{"path": "app", "language": "dart", "checks": []}]})
    )
    assert not ui_proof.is_native(["app/web/lib/foo.dart"], mono)
    assert not ui_proof.is_native(["app/web/lib/foo.dart", "app/assets/icon.svg"], mono)


def test_mixed_appkit_and_web_ts_pr_still_requires_browser_capture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, fake = ship_setup(
        tmp_path,
        monkeypatch,
        files=[
            file_change("Sources/App/ToolbarView.swift", "+  let updated = true"),
            file_change("src/heading.ts", '+export const heading = "Save";'),
        ],
        committed={
            "Sources/App/ToolbarView.swift": APPKIT_TOOLBAR,
            "src/heading.ts": 'export const heading = "Save";\n',
        },
    )
    native_ready(fixture, fake, monkeypatch)
    with pytest.raises(shipping.ShippingError, match="matches no measured capture"):
        ready(fixture.root, fixture)


def test_carried_look_from_mixed_origin_commit_fails_closed_for_dart_pr(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look
    from test_shipping import _UI_BODY, _UNDO
    from test_ui_quality import serve_attachments

    packages: list[dict[str, object]] = [
        {"path": "web", "language": "javascript", "checks": []},
        {"path": "app", "language": "dart", "checks": []},
    ]
    fixture, _ = ship_setup(
        tmp_path,
        monkeypatch,
        ux=NO_UX,
        files=[file_change("app/lib/logic.dart", "+int g(int a) => a + 1;")],
        committed={
            "web/src/Store.tsx": "export const Store = () => <h1>Shop</h1>;\n",
            "app/lib/logic.dart": "int g(int a) => a + 1;\n",
        },
        packages=packages,
    )
    root = fixture.root
    after = b"mixed-origin-shot"
    old_record = write_look(root, fixture.head, after)

    (root / "app/lib/logic.dart").write_text("int g(int a) => a + 2;\n")
    commit(root, "dart logic only edit")
    dart_head = git(root, "rev-parse", "HEAD").strip()
    carried = _write_carried_look(root, tmp_path, old_record, dart_head, after)

    serve_attachments(monkeypatch, after)
    assert ui_proof.is_native(
        ["app/lib/logic.dart"], root, dart_head, verify_native=True
    )
    problem = ui_proof.ship_problem(
        root,
        dart_head,
        f"{_UI_BODY}\n{look.block_text(carried)}\n{_UNDO}",
        [file_change("app/lib/logic.dart", "+int g(int a) => a + 2;")],
        ["src/**", "app/**", "Sources/**"],
        (root / "PLAN.md").read_text(),
        ["https://github.com/user-attachments/assets/new-image"],
        "main",
        count_reads=False,
    )
    assert problem is not None and "matches no measured capture" in problem


def test_basic_mode_swift_checks_package_web_markers(tmp_path: Path) -> None:
    pure = tmp_path / "basic-appkit"
    (pure / "Sources/App").mkdir(parents=True)
    (pure / "Sources/App/ToolbarView.swift").write_text(APPKIT_TOOLBAR)
    (pure / "Package.swift").write_text(
        '// swift-tools-version: 5.9\nlet package = Package(name: "App")\n'
    )
    assert ui_proof.is_native(["Sources/App/ToolbarView.swift"], pure)

    for label, manifest in (
        (
            "basic-niohttp1",
            (
                'let package = Package(targets: [.executableTarget(name: "Server", '
                'dependencies: [.product(name: "NIOHTTP1", package: "swift-nio")])])\n'
            ),
        ),
        (
            "basic-vapor",
            '.package(url: "https://github.com/vapor/vapor.git", from: "4.0.0")\n',
        ),
    ):
        mixed = tmp_path / label
        (mixed / "Sources/App").mkdir(parents=True)
        (mixed / "Sources/App/ToolbarView.swift").write_text(APPKIT_TOOLBAR)
        (mixed / "Package.swift").write_text(manifest)
        assert not ui_proof.is_native(["Sources/App/ToolbarView.swift"], mixed), label
