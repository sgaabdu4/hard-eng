"""Which changes count as visible, with the whole file (ship) and with a patch only (CI)."""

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
}

SWIFT_NONVISUAL_SAMPLES = {
    "foundation-model": "import Foundation\nstruct User: Codable { let id: Int; let name: String }\n",
    "foundation-nsobject": "import Foundation\nfinal class SyncManager: NSObject { func sync() {} }\n",
    "appkit-pasteboard-only": "import AppKit\nstruct Clipboard { func read() -> String? { NSPasteboard.general.string(forType: .string) } }\n",
    "comment-mentioning-nswindow": "import Foundation\n// Later displayed in NSWindow\nstruct Record { let count: Int }\n",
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
