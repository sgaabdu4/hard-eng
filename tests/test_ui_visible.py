"""Which changes count as visible, with the whole file (ship) and with a patch only (CI)."""

from pathlib import Path

import pytest
from ui_proof import Change, is_visible

GENERICS = [
    "+const byAmount = <T extends { paise: number }>(",
    "+async <TSuccess extends string | undefined>({",
    '+export const rows = "<VOUCHER code=\\"x\\">"',
    "-const a: Map<string, number> = new Map()",
]
MARKUP = [
    "-<button @click=${this.no}>Decline</button>",
    "+return html`<p>Hello</p>`",
]


@pytest.mark.parametrize("line", GENERICS)
def test_typescript_generics_and_xml_strings_are_not_screen_markup(line: str) -> None:
    assert not is_visible(Change("src/api.ts", line))


@pytest.mark.parametrize("line", MARKUP)
def test_a_markup_template_in_script_is_screen_markup(line: str) -> None:
    assert is_visible(Change("src/card.ts", line))


@pytest.mark.parametrize(
    ("path", "line"),
    [
        ("app/lib/ui/card.dart", "+    color: Colors.red,"),
        ("Sources/Card.swift", "-  Text(title)\n+  Text(name)"),
    ],
    ids=["dart-addition", "swift-view-body"],
)
def test_a_patch_only_check_counts_a_native_change_as_visible(
    path: str, line: str
) -> None:
    assert is_visible(Change(path, line))


SWIFT_VISIBLE_SAMPLES = {
    "swiftui-app": "import SwiftUI\n@main struct DemoApp: App { var body: some Scene { WindowGroup {} } }\n",
    "swiftui-scene": "import SwiftUI\nstruct MainScene: Scene { var body: some Scene { WindowGroup {} } }\n",
    "swiftui-modifier": "import SwiftUI\nstruct CardStyle: ViewModifier { func body(content: Content) -> some View { content } }\n",
    "swiftui-generic-view": "import SwiftUI\nstruct Card<Content: View>: View { var body: some View { EmptyView() } }\n",
    "swiftui-view-builder": "import SwiftUI\nextension Card { @ViewBuilder var header: some View { EmptyView() } }\n",
    "appkit-stack-view": "import AppKit\nfinal class ToolbarView: NSStackView { override func layout() {} }\n",
    "appkit-box": "import AppKit\nfinal class CardBox: NSBox { override func draw(_ dirtyRect: NSRect) {} }\n",
    "appkit-button": "import AppKit\nfinal class PillButton: NSButton {}\n",
    "appkit-panel": "import AppKit\nfinal class FloatingPanel: NSPanel {}\n",
    "appkit-window": "import AppKit\nfinal class MainWindow: NSWindow {}\n",
    "appkit-window-controller": "import AppKit\nfinal class SettingsWindowController: NSWindowController {}\n",
    "appkit-menu-controller": (
        "import AppKit\n"
        "final class MenuController: NSObject {\n"
        "  func buildMenu() -> NSMenu {\n"
        "    let menu = NSMenu()\n"
        '    menu.addItem(NSMenuItem(title: "Quit", action: nil, keyEquivalent: "q"))\n'
        "    return menu\n"
        "  }\n"
        "}\n"
    ),
    "appkit-alert-controller": (
        "import AppKit\n"
        "final class ConfirmHelper: NSObject {\n"
        "  func ask() { let alert = NSAlert(); alert.runModal() }\n"
        "}\n"
    ),
    "appkit-status-item": (
        "import AppKit\n"
        "final class TrayController: NSObject {\n"
        "  private var item: NSStatusItem?\n"
        "}\n"
    ),
    "uikit-table-cell": "import UIKit\nfinal class RowCell: UITableViewCell {}\n",
    "uikit-button": "import UIKit\nfinal class PrimaryButton: UIButton {}\n",
    "uikit-collection-cell": "import UIKit\nfinal class GridCell: UICollectionViewCell {}\n",
    "uikit-nav-controller": "import UIKit\nfinal class AppNav: UINavigationController {}\n",
    "uikit-tab-controller": "import UIKit\nfinal class MainTabs: UITabBarController {}\n",
    "uikit-window": "import UIKit\nfinal class OverlayWindow: UIWindow {}\n",
    "uikit-alert-controller": (
        "import UIKit\n"
        "final class AlertPresenter: NSObject {\n"
        '  func make() -> UIAlertController { UIAlertController(title: "Hi", message: nil, preferredStyle: .alert) }\n'
        "}\n"
    ),
    "swift-interp-with-menu": (
        "import Foundation\n"
        'let greeting = "Hello \\(user ?? "Guest")"\n'
        "let menu = NSMenu()\n"
    ),
    "swift-interp-inside-string": ('let desc = "Menu: \\(NSMenu())"\n'),
}

SWIFT_NONVISUAL_SAMPLES = {
    "foundation-model": "import Foundation\nstruct User: Codable { let id: Int; let name: String }\n",
    "foundation-nsobject": "import Foundation\nfinal class SyncManager: NSObject { func sync() {} }\n",
    "appkit-pasteboard-only": "import AppKit\nstruct Clipboard { func read() -> String? { NSPasteboard.general.string(forType: .string) } }\n",
    "comment-mentioning-nswindow": "import Foundation\n// Later displayed in NSWindow\nstruct Record { let count: Int }\n",
    "diagnostic-log-nsmenu": (
        'import Foundation\nfunc reconnect() { logger.info("NSMenu reconnected") }\n'
    ),
    "multiline-string-nsmenu": (
        "import Foundation\n"
        'let note = """\n  NSMenu reconnected\n  NSWindow closed\n"""\n'
    ),
    "raw-string-nsalert": 'import Foundation\nlet note = #"NSAlert shown"#\n',
}

DART_VISIBLE_SAMPLES = {
    "custom-painter": (
        "import 'package:flutter/rendering.dart';\n"
        "class SparklinePainter extends CustomPainter {\n"
        "  @override void paint(Canvas canvas, Size size) {}\n"
        "  @override bool shouldRepaint(covariant CustomPainter oldDelegate) => false;\n"
        "}\n"
    ),
    "render-object": (
        "import 'package:flutter/rendering.dart';\n"
        "class CustomLayout extends RenderObject {}\n"
    ),
    "render-box": (
        "import 'package:flutter/rendering.dart';\n"
        "class MeasuredBox extends RenderBox {}\n"
    ),
    "state-generic": (
        "part of 'card.dart';\n"
        "class _CardState extends State<Card> {\n"
        "  @override void initState() { super.initState(); }\n"
        "}\n"
    ),
    "consumer-widget": "class Card extends ConsumerWidget { const Card({super.key}); }\n",
    "consumer-stateful-widget": "class Card extends ConsumerStatefulWidget { const Card({super.key}); }\n",
    "hook-widget": "class Card extends HookWidget { const Card({super.key}); }\n",
    "hook-consumer-widget": "class Card extends HookConsumerWidget { const Card({super.key}); }\n",
}

DART_NONVISUAL_SAMPLES = {
    "pure-logic": "int sum(int a, int b) => a + b;\n",
    "non-flutter-state": "class LoginState extends State {}\n",
    "comment-mentioning-widget": "// Widget note\nint sum(int a, int b) => a + b;\n",
    "string-mentioning-widget": "const tag = 'Widget rebuilt';\nint sum(int a, int b) => a + b;\n",
}


@pytest.mark.parametrize(
    "source", SWIFT_VISIBLE_SAMPLES.values(), ids=SWIFT_VISIBLE_SAMPLES
)
def test_swift_appkit_uikit_and_swiftui_files_are_visible(source: str) -> None:
    assert is_visible(Change("Sources/App/Screen.swift", "+let updated = true", source))


@pytest.mark.parametrize(
    "source", SWIFT_NONVISUAL_SAMPLES.values(), ids=SWIFT_NONVISUAL_SAMPLES
)
def test_swift_nonvisual_models_and_helpers_stay_nonvisual(source: str) -> None:
    assert not is_visible(
        Change("Sources/App/Model.swift", "+let updated = true", source)
    )


@pytest.mark.parametrize(
    "path", ["Resources/MainMenu.xib", "Resources/Main.storyboard"]
)
def test_interface_builder_files_are_visible(path: str) -> None:
    assert is_visible(Change(path, "+<view id='1'/>", "<view id='1'/>\n"))


@pytest.mark.parametrize(
    "source", DART_VISIBLE_SAMPLES.values(), ids=DART_VISIBLE_SAMPLES
)
def test_flutter_painters_render_objects_state_and_widgets_are_visible(
    source: str,
) -> None:
    assert is_visible(Change("app/lib/ui/part.dart", "+final v = 1;", source))


@pytest.mark.parametrize(
    "source", DART_NONVISUAL_SAMPLES.values(), ids=DART_NONVISUAL_SAMPLES
)
def test_dart_nonvisual_logic_and_comments_stay_nonvisual(source: str) -> None:
    assert not is_visible(Change("app/lib/logic.dart", "+final v = 1;", source))


def test_multiline_block_comment_interior_edit_in_appkit_view_is_not_visible() -> None:
    source = (
        "import AppKit\n"
        "\n"
        "/*\n"
        "  New interior doc line without leading star\n"
        "*/\n"
        "final class ToolbarView: NSStackView {\n"
        "  func setup() {}\n"
        "}\n"
    )
    comment_patch = (
        "@@ -3,3 +3,3 @@\n"
        " /*\n"
        "-  Old interior doc line without leading star\n"
        "+  New interior doc line without leading star\n"
        " */\n"
    )
    assert not is_visible(
        Change("Sources/App/ToolbarView.swift", comment_patch, source)
    )

    uncommented = (
        "import AppKit\n"
        "\n"
        "final class ToolbarView: NSStackView {\n"
        "  func setup() { addSubview(NSButton()) }\n"
        "}\n"
    )
    uncomment_patch = (
        "@@ -3,5 +3,3 @@\n"
        " final class ToolbarView: NSStackView {\n"
        "-/*\n"
        "   func setup() { addSubview(NSButton()) }\n"
        "-*/\n"
        " }\n"
    )
    assert is_visible(
        Change("Sources/App/ToolbarView.swift", uncomment_patch, uncommented)
    )

    code_patch = (
        "@@ -6,3 +6,3 @@\n"
        " final class ToolbarView: NSStackView {\n"
        "-  func old() {}\n"
        "+  func setup() {}\n"
        " }\n"
    )
    assert is_visible(Change("Sources/App/ToolbarView.swift", code_patch, source))


def test_removing_last_swift_ui_symbol_remains_visible_in_ui_proof_and_pr_text(
    tmp_path: Path,
) -> None:
    import pr_text
    from test_ui_quality import NO_UX

    new_source = (
        "import Foundation\n"
        "\n"
        "final class ConfirmHelper: NSObject {\n"
        "  func ask() {}\n"
        "}\n"
    )
    remove_alert_patch = (
        "@@ -1,5 +1,5 @@\n"
        "-import AppKit\n"
        "+import Foundation\n"
        " \n"
        " final class ConfirmHelper: NSObject {\n"
        "-  func ask() { let alert = NSAlert(); alert.runModal() }\n"
        "+  func ask() {}\n"
        " }\n"
    )
    assert is_visible(
        Change("Sources/App/ConfirmHelper.swift", remove_alert_patch, new_source)
    )
    assert is_visible(
        Change(
            "Sources/App/ConfirmHelper.swift",
            "-  let alert = NSAlert()",
            new_source,
        )
    )

    plan_text = f"## ux_reference\n{NO_UX}\n"
    contents = {
        "Sources/App/ConfirmHelper.swift": new_source,
        "features/x/PLAN.md": plan_text,
    }
    problems = pr_text._ui_form_problems(
        [
            {
                "filename": "Sources/App/ConfirmHelper.swift",
                "status": "modified",
                "patch": remove_alert_patch,
            },
            {"filename": "features/x/PLAN.md", "status": "modified"},
        ],
        "UI appearance: unchanged — removed unused helper.",
        ["Sources/**"],
        contents.__getitem__,
        root=tmp_path,
    )
    assert any("ux_reference says N/A" in item for item in problems)

    log_removed = "import Foundation\nfunc reconnect() {}\n"
    log_patch = (
        "@@ -1,2 +1,2 @@\n"
        " import Foundation\n"
        '-func reconnect() { logger.info("NSMenu reconnected") }\n'
        "+func reconnect() {}\n"
    )
    assert not is_visible(Change("Sources/App/LogHelper.swift", log_patch, log_removed))


def test_multiline_string_indentation_edit_in_swiftui_view_remains_visible() -> None:
    source = (
        "import SwiftUI\n"
        "struct HelpView: View {\n"
        "  var body: some View {\n"
        '    Text(verbatim: """\n'
        "      Line one\n"
        "      Indented line\n"
        '      """)\n'
        "  }\n"
        "}\n"
    )
    indent_patch = (
        "@@ -5,3 +5,3 @@\n"
        "       Line one\n"
        "-        Indented line\n"
        "+      Indented line\n"
        '       """)\n'
    )
    assert is_visible(Change("Sources/App/HelpView.swift", indent_patch, source))

    blank_line_source = (
        "import SwiftUI\n"
        "struct HelpView: View {\n"
        "  var body: some View {\n"
        '    Text(verbatim: """\n'
        "      Line one\n"
        "\n"
        "      Line two\n"
        '      """)\n'
        "  }\n"
        "}\n"
    )
    blank_line_patch = (
        '@@ -5,3 +5,4 @@\n       Line one\n+\n       Line two\n       """)\n'
    )
    assert is_visible(
        Change("Sources/App/HelpView.swift", blank_line_patch, blank_line_source)
    )

    inline_comment_source = (
        "import AppKit\n"
        "final class ToolbarView: NSStackView {\n"
        "  /* much longer comment */ let count = 1\n"
        "}\n"
    )
    inline_comment_patch = (
        "@@ -2,3 +2,3 @@\n"
        " final class ToolbarView: NSStackView {\n"
        "-  /* a */ let count = 1\n"
        "+  /* much longer comment */ let count = 1\n"
        " }\n"
    )
    assert not is_visible(
        Change(
            "Sources/App/ToolbarView.swift", inline_comment_patch, inline_comment_source
        )
    )

    return_newline_source = (
        "import SwiftUI\n"
        "struct HelpView: View {\n"
        "  var body: some View {\n"
        '    return Text("Hi")\n'
        "  }\n"
        "}\n"
    )
    return_newline_patch = (
        "@@ -3,4 +3,3 @@\n"
        "   var body: some View {\n"
        "-    return\n"
        '-    Text("Hi")\n'
        '+    return Text("Hi")\n'
        "   }\n"
    )
    assert is_visible(
        Change(
            "Sources/App/HelpView.swift", return_newline_patch, return_newline_source
        )
    )


def test_xcode_asset_catalog_and_apple_resources_stay_native_while_web_files_fail_closed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import json

    import local_ui_proof
    import ui_proof
    from conftest import commit, git, init
    from test_local_ui_proof import clear_ci
    from test_ui_native_set import APPKIT_TOOLBAR
    from test_ui_quality import (
        REAL_UX,
        file_change,
        native_ready,
        ready,
        ship_setup,
        write_look,
    )

    ship_dir = tmp_path / "ship"
    ship_dir.mkdir()
    fixture, fake = ship_setup(
        ship_dir,
        monkeypatch,
        files=[
            file_change("Sources/App/ToolbarView.swift", "+  let updated = true"),
            file_change(
                "Sources/App/Assets.xcassets/Accent.colorset/Contents.json",
                '-"alpha": "1.0"\n+"alpha": "0.9"',
            ),
            file_change(
                "Sources/App/Info.plist",
                "-<string>1</string>\n+<string>2</string>",
            ),
            file_change(
                "Sources/App/Localizable.xcstrings",
                '-"Old"\n+"New"',
            ),
            file_change(
                "Sources/App/en.lproj/Localizable.strings",
                '-"a" = "Old";\n+"a" = "New";',
            ),
            {"filename": "Sources/App/logo.pdf"},
        ],
        committed={
            "Sources/App/ToolbarView.swift": APPKIT_TOOLBAR,
            "Sources/App/Assets.xcassets/Accent.colorset/Contents.json": '{"info":{}}\n',
            "Sources/App/Info.plist": "<plist></plist>\n",
            "Sources/App/Localizable.xcstrings": "{}\n",
            "Sources/App/en.lproj/Localizable.strings": '"a" = "New";\n',
        },
        packages=[{"path": ".", "language": "swift", "checks": []}],
    )
    native_ready(fixture, fake, monkeypatch)
    ready(fixture.root, fixture)

    for web_path in (
        "Sources/App/Assets.xcassets/page.html",
        "Sources/App/en.lproj/help.css",
        "src/locales/en.json",
        "src/heading.ts",
        "src/app.mjs",
        "src/style.sass",
    ):
        assert not ui_proof.is_native(
            ["Sources/App/ToolbarView.swift", web_path], fixture.root
        ), web_path

    clear_ci(monkeypatch)
    local_root = tmp_path / "local-xcassets"
    init(local_root)
    (local_root / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "version": 1,
                "packages": [{"path": ".", "language": "swift", "checks": []}],
                "shared": [],
                "shipping": {
                    "base": "main",
                    "checks": ["hard-eng"],
                    "ui_paths": ["Sources/**"],
                    "ci_seconds": 180,
                    "pre_push_seconds": 180,
                    "delivery": [],
                },
            }
        )
    )
    (local_root / "Sources/App/Assets.xcassets/Accent.colorset").mkdir(parents=True)
    (local_root / "Sources/App/ToolbarView.swift").write_text(APPKIT_TOOLBAR)
    (
        local_root / "Sources/App/Assets.xcassets/Accent.colorset/Contents.json"
    ).write_text('{"alpha": "1.0"}\n')
    (local_root / "PLAN.md").write_text(
        f"# App\n\nStatus: Complete\n\n## ux_reference\n{REAL_UX}\n"
    )
    commit(local_root, "base")
    git(local_root, "branch", "-f", "main", "HEAD")
    git(
        local_root,
        "update-ref",
        "refs/remotes/origin/main",
        git(local_root, "rev-parse", "main"),
    )
    (local_root / "Sources/App/ToolbarView.swift").write_text(
        APPKIT_TOOLBAR + "// touch\nfinal class Extra: NSBox {}\n"
    )
    (
        local_root / "Sources/App/Assets.xcassets/Accent.colorset/Contents.json"
    ).write_text('{"alpha": "0.9"}\n')
    commit(local_root, "edit appkit view and xcassets")
    write_look(local_root, git(local_root, "rev-parse", "HEAD").strip(), b"appkit-shot")
    assert local_ui_proof.local_ui_proof_problem(local_root, "origin/main") is None


def test_root_swift_package_allows_untouched_offline_help_css_but_blocks_edited_css_or_vapor(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import shipping
    from test_ui_native_set import APPKIT_TOOLBAR
    from test_ui_quality import NO_UX, file_change, native_ready, ready, ship_setup

    for name in ("untouched-help-css", "edited-help-css", "vapor-package"):
        (tmp_path / name).mkdir()

    ok_fixture, ok_fake = ship_setup(
        tmp_path / "untouched-help-css",
        monkeypatch,
        files=[file_change("Sources/App/ToolbarView.swift", "+  let updated = true")],
        committed={
            "Sources/App/ToolbarView.swift": APPKIT_TOOLBAR,
            "Resources/Help/help.css": "body { font-family: -apple-system; }\n",
            "Resources/Help/index.html": "<html><body>Help</body></html>\n",
        },
        packages=[{"path": ".", "language": "swift", "checks": []}],
    )
    native_ready(ok_fixture, ok_fake, monkeypatch)
    ready(ok_fixture.root, ok_fixture)

    css_fixture, css_fake = ship_setup(
        tmp_path / "edited-help-css",
        monkeypatch,
        files=[
            file_change("Sources/App/ToolbarView.swift", "+  let updated = true"),
            file_change("Sources/Help/help.css", "-body{}\n+body{color:#111}"),
        ],
        committed={
            "Sources/App/ToolbarView.swift": APPKIT_TOOLBAR,
            "Sources/Help/help.css": "body{color:#111}\n",
        },
        packages=[{"path": ".", "language": "swift", "checks": []}],
    )
    native_ready(css_fixture, css_fake, monkeypatch)
    with pytest.raises(shipping.ShippingError, match="matches no measured capture"):
        ready(css_fixture.root, css_fixture)

    vapor_fixture, vapor_fake = ship_setup(
        tmp_path / "vapor-package",
        monkeypatch,
        ux=NO_UX,
        files=[file_change("Sources/App/routes.swift", "+func routes() {}")],
        committed={
            "Package.swift": '.package(url: "https://github.com/vapor/vapor.git", from: "4.0.0")\n',
            "Sources/App/routes.swift": "func routes() {}\n",
        },
        packages=[{"path": ".", "language": "swift", "checks": []}],
    )
    native_ready(vapor_fixture, vapor_fake, monkeypatch)
    with pytest.raises(shipping.ShippingError, match="matches no measured capture"):
        ready(vapor_fixture.root, vapor_fixture)


def test_swift_public_site_css_fails_closed_while_bundled_resources_and_carried_look_stay_native(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import json

    import look
    import native_ui
    import shipping
    import ui_proof
    from conftest import commit, git
    from test_shipping import _UI_BODY, _UNDO, _check
    from test_ui_native_set import APPKIT_TOOLBAR, _write_carried_look
    from test_ui_quality import (
        NO_UX,
        file_change,
        native_ready,
        ready,
        serve_attachments,
        ship_setup,
        write_look,
    )

    for folder in ("public-css-server", "bundled-help-in-sources", "carried-help-css"):
        (tmp_path / folder).mkdir()

    server_fixture, server_fake = ship_setup(
        tmp_path / "public-css-server",
        monkeypatch,
        ux=NO_UX,
        files=[file_change("Sources/App/HomePage.swift", '+let html = "<h1>Hi</h1>"')],
        committed={
            "Sources/App/HomePage.swift": 'let html = "<h1>Hi</h1>"\n',
            "Public/site.css": "body { color: #111; }\n",
        },
        packages=[{"path": ".", "language": "swift", "checks": []}],
    )
    gates = json.loads((server_fixture.root / "hard-eng.gates.json").read_text())
    gates["shipping"]["ui_paths"] = ["Sources/**", "Public/**"]
    (server_fixture.root / "hard-eng.gates.json").write_text(json.dumps(gates))
    commit(server_fixture.root, "add public ui_paths")
    server_head = git(server_fixture.root, "rev-parse", "HEAD").strip()
    server_head_obj = server_fake.pulls[0]["head"]
    assert isinstance(server_head_obj, dict)
    server_fake.pulls[0]["head"] = {**server_head_obj, "sha": server_head}
    server_fake.check_payload = [
        {"total_count": 1, "check_runs": [_check(server_head)]}
    ]
    after_srv = b"server-shot"
    srv_record = write_look(server_fixture.root, server_head, after_srv)
    server_fake.pulls[0]["body"] = f"{_UI_BODY}\n{look.block_text(srv_record)}\n{_UNDO}"
    serve_attachments(monkeypatch, after_srv)
    with pytest.raises(shipping.ShippingError, match="matches no measured capture"):
        ready(server_fixture.root, server_fixture)

    help_fixture, help_fake = ship_setup(
        tmp_path / "bundled-help-in-sources",
        monkeypatch,
        files=[file_change("Sources/App/ToolbarView.swift", "+  let updated = true")],
        committed={
            "Sources/App/ToolbarView.swift": APPKIT_TOOLBAR,
            "Sources/App/Resources/Help/index.html": "<html><body>Help</body></html>\n",
            "Sources/App/Resources/Help/style.css": "body { font-size: 13px; }\n",
        },
        packages=[{"path": ".", "language": "swift", "checks": []}],
    )
    native_ready(help_fixture, help_fake, monkeypatch)
    ready(help_fixture.root, help_fixture)
    for resource in (
        "Sources/App/Resources/Help/index.html",
        "Sources/App/Resources/Help/style.css",
    ):
        assert not ui_proof.is_native(
            ["Sources/App/ToolbarView.swift", resource],
            help_fixture.root,
        )

    carried_fixture, _ = ship_setup(
        tmp_path / "carried-help-css",
        monkeypatch,
        files=[file_change("Sources/App/ToolbarView.swift", "+  let updated = true")],
        committed={
            "Sources/App/ToolbarView.swift": APPKIT_TOOLBAR,
            "Sources/App/Resources/Help/style.css": "body { font-size: 13px; }\n",
        },
        packages=[{"path": ".", "language": "swift", "checks": []}],
    )
    root = carried_fixture.root
    after = b"appkit-toolbar-shot"
    old_record = write_look(root, carried_fixture.head, after)
    (root / "Tests").mkdir()
    (root / "Tests/ToolbarTests.swift").write_text("func testToolbar() {}\n")
    commit(root, "add unit test")
    later_head = git(root, "rev-parse", "HEAD").strip()
    carried = _write_carried_look(
        root, tmp_path / "carried-help-css", old_record, later_head, after
    )
    serve_attachments(monkeypatch, after)
    assert not native_ui.backing_record_is_web(
        root,
        later_head,
        ["Sources/App/ToolbarView.swift"],
        {ui_proof.sha256(after)},
        lambda _: True,
    )
    assert (
        ui_proof.ship_problem(
            root,
            later_head,
            f"{_UI_BODY}\n{look.block_text(carried)}\n{_UNDO}",
            [file_change("Sources/App/ToolbarView.swift", "+  let updated = true")],
            ["Sources/**"],
            (root / "PLAN.md").read_text(),
            ["https://github.com/user-attachments/assets/new-image"],
            "main",
            count_reads=False,
        )
        is None
    )


def test_swift_regex_literal_spacing_remains_visible_while_trailing_comment_stays_nonvisual() -> (
    None
):
    regex_source = (
        "import AppKit\n"
        "final class ZoneView: NSStackView {\n"
        "  let zone = #/North America/#\n"
        "}\n"
    )
    regex_patch = (
        "@@ -2,3 +2,3 @@\n"
        " final class ZoneView: NSStackView {\n"
        "-  let zone = #/North  America/#\n"
        "+  let zone = #/North America/#\n"
        " }\n"
    )
    assert is_visible(Change("Sources/App/ZoneView.swift", regex_patch, regex_source))

    comment_source = (
        "import AppKit\n"
        "final class ZoneView: NSStackView {\n"
        "  let zone = #/North  America/# // updated note\n"
        "}\n"
    )
    comment_patch = (
        "@@ -2,3 +2,3 @@\n"
        " final class ZoneView: NSStackView {\n"
        "-  let zone = #/North  America/# // old\n"
        "+  let zone = #/North  America/# // updated note\n"
        " }\n"
    )
    assert not is_visible(
        Change("Sources/App/ZoneView.swift", comment_patch, comment_source)
    )


def test_dart_interpolation_comment_edit_is_nonvisual_while_code_or_raw_string_stays_visible() -> (
    None
):
    comment_source = (
        "import 'package:flutter/widgets.dart';\n"
        "Widget clock(DateTime time) {\n"
        "  return Text('${formatHours(time /* UTC */)}');\n"
        "}\n"
    )
    comment_patch = (
        "@@ -2,3 +2,3 @@\n"
        " Widget clock(DateTime time) {\n"
        "-  return Text('${formatHours(time /* PST */)}');\n"
        "+  return Text('${formatHours(time /* UTC */)}');\n"
        " }\n"
    )
    assert not is_visible(Change("app/lib/clock.dart", comment_patch, comment_source))

    code_patch = (
        "@@ -2,3 +2,3 @@\n"
        " Widget clock(DateTime time) {\n"
        "-  return Text('${formatMins(time /* UTC */)}');\n"
        "+  return Text('${formatHours(time /* UTC */)}');\n"
        " }\n"
    )
    assert is_visible(Change("app/lib/clock.dart", code_patch, comment_source))

    raw_source = (
        "import 'package:flutter/widgets.dart';\n"
        "Widget rawClock() => Text(r'${/* UTC */}');\n"
    )
    raw_patch = (
        "@@ -1,2 +1,2 @@\n"
        " import 'package:flutter/widgets.dart';\n"
        "-Widget rawClock() => Text(r'${/* PST */}');\n"
        "+Widget rawClock() => Text(r'${/* UTC */}');\n"
    )
    assert is_visible(Change("app/lib/clock.dart", raw_patch, raw_source))


def _assert_swift_server_fails_closed(
    case_dir: Path,
    monkeypatch: pytest.MonkeyPatch,
    source_path: str,
    patch: str,
    committed: dict[str, str],
) -> None:
    import shipping
    from test_ui_quality import NO_UX, file_change, native_ready, ready, ship_setup

    case_dir.mkdir()
    fixture, fake = ship_setup(
        case_dir,
        monkeypatch,
        ux=NO_UX,
        files=[file_change(source_path, patch)],
        committed=committed,
        packages=[{"path": ".", "language": "swift", "checks": []}],
    )
    native_ready(fixture, fake, monkeypatch)
    with pytest.raises(shipping.ShippingError, match="matches no measured capture"):
        ready(fixture.root, fixture)


def test_swift_resources_public_and_web_subdirs_fail_closed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import json

    import ui_proof

    _assert_swift_server_fails_closed(
        tmp_path / "server-resources-public",
        monkeypatch,
        "Sources/Server/App.swift",
        '+let html = "<p>Hi</p>"',
        {
            "Sources/Server/App.swift": 'let html = "<p>Hi</p>"\n',
            "Sources/Server/Resources/Public/index.html": "<html><body>Hi</body></html>\n",
            "Sources/Server/Resources/Public/site.css": "body { margin: 0; }\n",
        },
    )

    for subdir, filename, expected_native in (
        ("Public", "index.html", False),
        ("Public", "site.css", False),
        ("Views", "home.html", False),
        ("Web", "index.html", True),
    ):
        case = tmp_path / f"res-{subdir.lower()}-{filename.replace('.', '-')}"
        (case / f"Sources/Server/Resources/{subdir}").mkdir(parents=True)
        (case / f"Sources/Server/Resources/{subdir}/{filename}").write_text("x\n")
        (case / "hard-eng.gates.json").write_text(
            json.dumps(
                {
                    "packages": [{"path": ".", "language": "swift", "checks": []}],
                    "shipping": {"ui_paths": ["Sources/**"]},
                }
            )
        )
        assert (
            ui_proof.is_native(["Sources/Server/App.swift"], case) is expected_native
        ), (
            subdir,
            filename,
        )


def test_swift_package_named_leaf_stays_native_while_leaf_dependency_fails_closed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ui_proof
    from test_ui_native_set import APPKIT_TOOLBAR
    from test_ui_quality import file_change, native_ready, ready, ship_setup

    app_dir = tmp_path / "leaf-native-app"
    app_dir.mkdir()
    fixture, fake = ship_setup(
        app_dir,
        monkeypatch,
        files=[file_change("Sources/Leaf/ToolbarView.swift", "+  let updated = true")],
        committed={
            "Package.swift": (
                "// swift-tools-version: 5.9\n"
                'let appName = "Leaf"\n'
                "let package = Package(name: appName, products: [.executable(name: appName, targets: [appName])], "
                'targets: [.executableTarget(name: appName, path: "./Sources/Leaf"), '
                '.testTarget(name: "LeafTests", dependencies: ["Leaf"])])\n'
            ),
            "Sources/Leaf/ToolbarView.swift": APPKIT_TOOLBAR,
        },
        packages=[{"path": ".", "language": "swift", "checks": []}],
    )
    native_ready(fixture, fake, monkeypatch)
    ready(fixture.root, fixture)

    ssh_dir = tmp_path / "appkit-swiftnio-ssh"
    ssh_dir.mkdir()
    ssh_fixture, ssh_fake = ship_setup(
        ssh_dir,
        monkeypatch,
        files=[file_change("Sources/SSH/ToolbarView.swift", "+  let updated = true")],
        committed={
            "Package.swift": (
                "// swift-tools-version: 5.9\n"
                'let package = Package(name: "SSHClient", dependencies: ['
                '.package(url: "https://github.com/apple/swift-nio.git", from: "2.0.0")], '
                'targets: [.executableTarget(name: "SSH", dependencies: ['
                '.product(name: "NIOCore", package: "swift-nio"), '
                '.product(name: "NIOPosix", package: "swift-nio")]), '
                '.testTarget(name: "SSHTests", dependencies: ["SSH", '
                '.product(name: "NIOHTTP1", package: "swift-nio")])])\n'
            ),
            "Sources/SSH/ToolbarView.swift": APPKIT_TOOLBAR,
        },
        packages=[{"path": ".", "language": "swift", "checks": []}],
    )
    native_ready(ssh_fixture, ssh_fake, monkeypatch)
    ready(ssh_fixture.root, ssh_fixture)
    assert ui_proof.is_native(
        ["Sources/SSH/Helper.swift"], ssh_fixture.root, verify_native=True
    )

    for manifest in (
        'let d = [.product(name: "Leaf", package: "leaf")]\n',
        'let d = [.product(name: "HummingbirdCore", package: "hummingbird")]\n',
        'let vaporPkg = "vapor"\nlet d = [.product(name: "Vapor", package: vaporPkg)]\n',
        '.package(url: "https://github.com/vapor/leaf.git", from: "4.0.0")\n',
        'let vaporURL = "https://github.com/vapor/vapor.git"\n.package(url: vaporURL, from: "4.0.0")\n',
        'let vaporPath = "../Vapor"\n.package(path: vaporPath)\n',
        '.package(path: "../Vapor")\n',
    ):
        (fixture.root / "Package.swift").write_text(manifest)
        assert not ui_proof.is_native(
            ["Sources/Leaf/ToolbarView.swift"], fixture.root
        ), manifest


def test_empty_visible_swift_server_with_static_resource_html_or_const_vapor_fails_closed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ui_proof

    for folder, committed in (
        (
            "static-html-no-nio",
            {
                "Sources/Server/Handler.swift": 'let title = "Home"\n',
                "Resources/Static/index.html": "<html><title>Home</title></html>\n",
            },
        ),
        (
            "vapor-const-url",
            {
                "Package.swift": (
                    'let vaporURL = "https://github.com/vapor/vapor.git"\n'
                    'let vaporPkg = "vapor"\n'
                    "let package = Package(dependencies: [.package(url: vaporURL)], "
                    'targets: [.executableTarget(name: "Server", dependencies: [.product(name: "Vapor", package: vaporPkg)])])\n'
                ),
                "Sources/Server/Handler.swift": 'let title = "Home"\n',
            },
        ),
        (
            "vapor-parent-path",
            {
                "Package.swift": (
                    'let vaporPath = "../Vapor"\n'
                    "let package = Package(dependencies: [.package(path: vaporPath)])\n"
                ),
                "Sources/Server/Handler.swift": 'let title = "Home"\n',
            },
        ),
        (
            "niohttp1-server",
            {
                "Package.swift": (
                    'let package = Package(targets: [.executableTarget(name: "Server", '
                    'dependencies: [.product(name: "NIOHTTP1", package: "swift-nio")])])\n'
                ),
                "Sources/Server/Handler.swift": 'let title = "Home"\n',
            },
        ),
    ):
        _assert_swift_server_fails_closed(
            tmp_path / folder,
            monkeypatch,
            "Sources/Server/Handler.swift",
            '+let title = "New"',
            committed,
        )

    assert not ui_proof.is_native(
        ["Sources/Server/Handler.swift"],
        tmp_path / "static-html-no-nio",
        verify_native=True,
    )


def test_mixed_appkit_and_production_niohttp1_pr_fails_closed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import shipping
    import ui_proof
    from test_ui_native_set import APPKIT_TOOLBAR
    from test_ui_quality import file_change, native_ready, ready, ship_setup

    fixture, fake = ship_setup(
        tmp_path,
        monkeypatch,
        files=[
            file_change("Sources/App/ToolbarView.swift", "+  let updated = true"),
            file_change("Sources/Server/Handler.swift", '+let html = "<p>New</p>"'),
        ],
        committed={
            "Package.swift": (
                'let package = Package(targets: [.executableTarget(name: "Server", '
                'dependencies: [.product(name: "NIOHTTP1", package: "swift-nio")])])\n'
            ),
            "Sources/App/ToolbarView.swift": APPKIT_TOOLBAR,
            "Sources/Server/Handler.swift": 'let html = "<p>New</p>"\n',
        },
        packages=[{"path": ".", "language": "swift", "checks": []}],
    )
    assert not ui_proof.is_native(["Sources/App/ToolbarView.swift"], fixture.root)
    native_ready(fixture, fake, monkeypatch)
    with pytest.raises(shipping.ShippingError, match="matches no measured capture"):
        ready(fixture.root, fixture)


def test_jsx_glob_text_space_removal_remains_visible() -> None:
    source = "export const Help = () => <p>src/**/index.ts</p>;\n"
    patch = (
        "@@ -1 +1 @@\n"
        "-export const Help = () => <p>src/**/ index.ts</p>;\n"
        "+export const Help = () => <p>src/**/index.ts</p>;\n"
    )
    assert is_visible(Change("src/Help.tsx", patch, source))
