"""HE-UI-SOURCE (#1035): Swift views and Kotlin composables are library parts, judged per language like web and Dart parts."""

from pathlib import Path

import pytest
from conftest import init
from ui_library import expected_index, index_findings, index_text

SWIFT = "ios/Sources/UI/"
KOTLIN = "android/app/src/main/ui/"
SWIFT_LIBRARY = [f"{SWIFT}**"]
KOTLIN_LIBRARY = [f"{KOTLIN}**"]


def swift_view(name: str, body: str = 'Text("x")', before: str = "") -> str:
    return (
        f"import SwiftUI\n\n{before}struct {name}: View {{\n"
        f"    var body: some View {{\n        {body}\n    }}\n}}\n"
    )


def kotlin_view(name: str, body: str = 'Text("x")', before: str = "") -> str:
    return (
        "package app.ui\n\nimport androidx.compose.runtime.Composable\n\n"
        f"@Composable\n{before}fun {name}() {{\n    {body}\n}}\n"
    )


@pytest.fixture(scope="module")
def repo(tmp_path_factory: pytest.TempPathFactory) -> Path:
    root = tmp_path_factory.mktemp("native") / "repo"
    init(root)
    return root


def pass_lines(root: Path, files: dict[str, str], starts: str) -> list[str]:
    from ui_whole import ui_findings_whole

    library = sorted({name.rsplit("/", 1)[0] + "/*" for name in files})
    return [
        line
        for line in ui_findings_whole(root, files, ["**"], library)
        if line.startswith(starts)
    ]


def test_two_native_files_that_hold_one_part_name_give_one_finding_that_names_both(
    repo: Path,
) -> None:
    """HE-UI-SOURCE (#1035): one part name in two Swift files, or in two Kotlin files, gives one finding that names both files."""
    for case, files in (
        (
            "swift",
            {
                f"{SWIFT}atoms/Badge.swift": swift_view("Badge"),
                f"{SWIFT}molecules/Badge.swift": swift_view("Badge", "EmptyView()"),
            },
        ),
        (
            "kotlin",
            {
                f"{KOTLIN}atoms/Badge.kt": kotlin_view("Badge"),
                f"{KOTLIN}molecules/Badge.kt": kotlin_view("Badge", "Spacer()"),
            },
        ),
    ):
        found = pass_lines(repo, files, "UI library")
        assert len(found) == 1, (case, found)
        assert "hold a part named Badge" in found[0], (case, found)
        assert all(name in found[0] for name in files), (case, found)


def test_two_native_frames_that_do_not_render_each_other_give_one_role_finding(
    repo: Path,
) -> None:
    """HE-UI-SOURCE (#1035): two Swift or two Kotlin parts that hold one role and neither renders the other give one role finding that names the language; a name in a comment or a string is no render."""
    swift_named_only = swift_view(
        "WidePage", 'Text("AppPage(")', "// wraps AppPage { child } later\n"
    )
    kotlin_named_only = kotlin_view(
        "WidePage", 'Text("AppPage(")', "// wraps AppPage { child } later\n"
    )
    example = 'Text("""\nAppPage(title: "x")\n""")'
    member = "Text(AppPage.title(for: 1))"
    for case, language, files, parts in (
        (
            "swift",
            "Swift",
            {
                f"{SWIFT}AppPage.swift": swift_view("AppPage"),
                f"{SWIFT}WidePage.swift": swift_view("WidePage"),
            },
            ("AppPage", "WidePage"),
        ),
        (
            "swift multiline example",
            "Swift",
            {
                f"{SWIFT}AppPage.swift": swift_view("AppPage"),
                f"{SWIFT}WidePage.swift": swift_view("WidePage", example),
            },
            ("AppPage", "WidePage"),
        ),
        (
            "swift member call",
            "Swift",
            {
                f"{SWIFT}AppPage.swift": swift_view("AppPage"),
                f"{SWIFT}WidePage.swift": swift_view("WidePage", member),
            },
            ("AppPage", "WidePage"),
        ),
        (
            "kotlin multiline example",
            "Kotlin",
            {
                f"{KOTLIN}AppPage.kt": kotlin_view("AppPage"),
                f"{KOTLIN}WidePage.kt": kotlin_view("WidePage", example),
            },
            ("AppPage", "WidePage"),
        ),
        (
            "kotlin member call",
            "Kotlin",
            {
                f"{KOTLIN}AppPage.kt": kotlin_view("AppPage"),
                f"{KOTLIN}WidePage.kt": kotlin_view("WidePage", member),
            },
            ("AppPage", "WidePage"),
        ),
        (
            "swift named only",
            "Swift",
            {
                f"{SWIFT}AppPage.swift": swift_view("AppPage"),
                f"{SWIFT}WidePage.swift": swift_named_only,
            },
            ("AppPage", "WidePage"),
        ),
        (
            "kotlin",
            "Kotlin",
            {
                f"{KOTLIN}AppPage.kt": kotlin_view("AppPage"),
                f"{KOTLIN}WidePage.kt": kotlin_view("WidePage"),
            },
            ("AppPage", "WidePage"),
        ),
        (
            "kotlin named only",
            "Kotlin",
            {
                f"{KOTLIN}AppPage.kt": kotlin_view("AppPage"),
                f"{KOTLIN}WidePage.kt": kotlin_named_only,
            },
            ("AppPage", "WidePage"),
        ),
    ):
        found = pass_lines(repo, files, "page frame")
        assert len(found) == 1, (case, found)
        assert f"2 {language} library parts" in found[0], (case, found)
        assert all(part in found[0] for part in parts), (case, found)


def test_a_native_page_that_renders_the_frame_gives_no_role_finding(
    repo: Path,
) -> None:
    """HE-UI-SOURCE (#1035): a Swift view built on the frame by a constructor call or a trailing closure, and a Kotlin composable built on it by a call or a trailing lambda, is a page built on the frame, not a second frame; a chain of pages gives none."""
    cases: dict[str, dict[str, str]] = {}
    qualified = 'DesignSystem.AppPage { Text("x") }'
    for body in (
        'AppPage(title: "x")',
        'AppPage { Text("x") }',
        "AppPage<Int>()",
        qualified,
    ):
        cases[f"swift {body}"] = {
            f"{SWIFT}AppPage.swift": swift_view("AppPage"),
            f"{SWIFT}NoticePage.swift": swift_view("NoticePage", body),
        }
    for body in ('AppPage(title = "x")', 'AppPage { Text("x") }', qualified):
        cases[f"kotlin {body}"] = {
            f"{KOTLIN}AppPage.kt": kotlin_view("AppPage"),
            f"{KOTLIN}NoticePage.kt": kotlin_view("NoticePage", body),
        }
    cases["swift chain"] = {
        f"{SWIFT}AppPage.swift": swift_view("AppPage"),
        f"{SWIFT}NoticePage.swift": swift_view("NoticePage", "AppPage { Text(1) }"),
        f"{SWIFT}LoadingPage.swift": swift_view("LoadingPage", "NoticePage()"),
    }
    cases["kotlin one file"] = {
        f"{KOTLIN}Pages.kt": kotlin_view("AppPage")
        + "\n@Composable\nfun NoticePage() {\n    AppPage { Text(1) }\n}\n"
    }
    for case, files in cases.items():
        assert pass_lines(repo, files, "page frame") == [], case


def test_the_index_lists_each_swift_view_and_kotlin_composable() -> None:
    """HE-UI-SOURCE (#1035): UI-LIBRARY.md has a row for each Swift view and each Kotlin composable that the library holds, and a missing row is a finding."""
    for case, library, files, parts in (
        (
            "swift",
            SWIFT_LIBRARY,
            {
                f"{SWIFT}AppPage.swift": swift_view("AppPage"),
                f"{SWIFT}Badge.swift": swift_view("Badge")
                + "\npublic struct Chip<T>: Hashable, View {\n    var body: some View { EmptyView() }\n}\n",
            },
            ["AppPage", "Badge", "Chip"],
        ),
        (
            "kotlin",
            KOTLIN_LIBRARY,
            {
                f"{KOTLIN}AppPage.kt": kotlin_view("AppPage"),
                f"{KOTLIN}Badge.kt": kotlin_view("Badge")
                + "\n@Composable internal fun <T> Chip(item: T) {\n    Text(1)\n}\n",
            },
            ["AppPage", "Badge", "Chip"],
        ),
    ):
        assert expected_index(files, library) == {library[0]: parts}, case
        filled = index_text(files, library, {}).replace(" — \n", " — a part\n")
        assert all(f"- `{part}` — a part\n" in filled for part in parts), (case, filled)
        assert index_findings(files | {"UI-LIBRARY.md": filled}, library) == [], case
        missing = filled.replace("- `Badge` — a part\n", "")
        assert index_findings(files | {"UI-LIBRARY.md": missing}, library) == [
            "UI-LIBRARY.md: Badge is missing from UI-LIBRARY.md"
        ], case


def test_attributes_on_the_declaration_line_do_not_hide_a_part() -> None:
    """HE-UI-SOURCE (#1035): a Swift view with attributes before `struct` on its line, and a Kotlin composable with a second annotation that holds a nested call, are still library parts."""
    swift = (
        "import SwiftUI\n\n@MainActor struct Isolated: View {\n    var body: some View { EmptyView() }\n}\n"
        "\n@available(iOS 16, *) public struct Gated: View {\n    var body: some View { EmptyView() }\n}\n"
    )
    kotlin = (
        '@Composable\n@Deprecated("Use NewCard", ReplaceWith("NewCard()"))\nfun OldCard() {\n}\n'
        '\n@Composable @Deprecated("Use B", ReplaceWith("B()")) fun OldBadge() {\n}\n'
    )
    for case, library, files, parts in (
        ("swift", SWIFT_LIBRARY, {f"{SWIFT}Views.swift": swift}, ["Gated", "Isolated"]),
        (
            "kotlin",
            KOTLIN_LIBRARY,
            {f"{KOTLIN}Cards.kt": kotlin},
            ["OldBadge", "OldCard"],
        ),
    ):
        assert expected_index(files, library) == {library[0]: parts}, case


def test_swift_and_kotlin_are_judged_apart(repo: Path) -> None:
    """HE-UI-SOURCE (#1035): an iOS view and an Android composable can never be one part, so a role held once in each gives no role finding, and one name in both gives no name finding."""
    files = {
        f"{SWIFT}AppPage.swift": swift_view("AppPage"),
        f"{SWIFT}Card.swift": swift_view("Card"),
        f"{KOTLIN}WidePage.kt": kotlin_view("WidePage"),
        f"{KOTLIN}Card.kt": kotlin_view("Card"),
    }
    assert pass_lines(repo, files, "page frame") == []
    assert pass_lines(repo, files, "card") == []
    assert pass_lines(repo, files, "UI library") == []


def test_private_views_previews_and_names_in_comments_are_not_parts() -> None:
    """HE-UI-SOURCE (#1035): a private or file-private view, a private composable, a preview, a type that is no view and a name in a comment or a string are no library parts, so none gives an index row or a name finding."""
    swift = (
        swift_view("Shown")
        + "\nprivate struct Hidden: View {\n    var body: some View { EmptyView() }\n}\n"
        + "\nfileprivate struct AlsoHidden: View {\n    var body: some View { EmptyView() }\n}\n"
        + "\nstruct Style: ViewModifier {\n    func body(content: Content) -> some View { content }\n}\n"
        + "\nstruct Model: Codable {\n    var id: Int\n}\n"
        + "\nstruct CardItem<Content>: Identifiable where Content: View {\n    var id: Int\n}\n"
        + "\nstruct Row<Content: View>: Identifiable {\n    var id: Int\n}\n"
        + "\nextension Shown {\n    struct Nested: View {\n        var body: some View { EmptyView() }\n    }\n}\n"
        + '\n// struct Ghost: View {\n/* struct Phantom: View { */\nlet note = "struct Spirit: View {"\n'
    )
    kotlin = (
        kotlin_view("Shown")
        + "\n@Composable\nprivate fun Hidden() {\n    Text(1)\n}\n"
        + "\n@Composable\nfun lowerCase() {\n    Text(1)\n}\n"
        + "\n@Preview\n@Composable\nfun ShownPreview() {\n    Shown()\n}\n"
        + '\n@Preview(\n    name = "wide",\n    showBackground = true,\n)\n@Composable\nfun WidePreview() {\n    Shown()\n}\n'
        + "\n@Composable\n@Preview\nfun OtherPreview() {\n    Shown()\n}\n"
        + "\nfun Plain() {\n    println(1)\n}\n"
        + '\n// @Composable fun Ghost() {\n/* @Composable fun Phantom() { */\nval note = "@Composable fun Spirit() {"\n'
    )
    for case, library, files in (
        ("swift", SWIFT_LIBRARY, {f"{SWIFT}Shown.swift": swift}),
        ("kotlin", KOTLIN_LIBRARY, {f"{KOTLIN}Shown.kt": kotlin}),
    ):
        assert expected_index(files, library) == {library[0]: ["Shown"]}, case


def test_a_composable_with_a_receiver_scope_is_a_part() -> None:
    from ui_library import library_parts

    text = "@Composable\nfun RowScope.ActionButton(onClick: () -> Unit) {\n    Text(1)\n}\n"
    assert library_parts(f"{KOTLIN}ActionButton.kt", text) == ["ActionButton"]
