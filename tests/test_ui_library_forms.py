"""HE-UI-SOURCE (#1737): which class and function forms are a library part, and which stay out as a stated limit."""

import pytest
from ui_library import library_parts, part_findings

DART = "extends StatelessWidget {}\n"
BODY = "(label: String) {\n    Text(label)\n}\n"
PDF = "import 'package:pdf/widgets.dart' as pw;\n"
MATERIAL = "import 'package:flutter/widgets.dart' as w;\n"


@pytest.mark.parametrize(
    ("name", "text"),
    [
        ("lib/ui/a.dart", f"final class Ring {DART}"),
        ("lib/ui/a.dart", f"base class Ring {DART}"),
        ("lib/ui/a.dart", f"interface class Ring {DART}"),
        ("lib/ui/a.dart", f"class Ring<T extends Comparable<T>> {DART}"),
        ("lib/ui/a.dart", f"class Ring<K, V extends Map<K, List<V>>> {DART}"),
        ("lib/ui/a.dart", f"class Ring<T extends List<Map<int, List<int>>>> {DART}"),
        ("lib/ui/a.dart", f"final class Ring<\n  T extends List<int>\n> {DART}"),
        ("lib/ui/a.dart", f"{MATERIAL}class Ring extends w.StatelessWidget {{}}\n"),
        ("lib/ui/a.dart", f"{PDF}{MATERIAL}class Ring extends w.StatefulWidget {{}}\n"),
        ("ui/A.kt", f"@Composable\nfun <T : Comparable<T>> Ring{BODY}"),
        ("ui/A.kt", f"@Composable\nfun Map<Int, List<Int>>.Ring{BODY}"),
        ("ui/A.kt", "@Composable\nexpect fun Ring(label: String)\n"),
        ("ui/A.kt", "@Composable\ninternal expect fun Ring(label: String)\n"),
    ],
)
def test_a_form_that_is_a_part_is_listed(name: str, text: str) -> None:
    assert library_parts(name, text) == ["Ring"]


@pytest.mark.parametrize(
    ("name", "text"),
    [
        ("lib/ui/a.dart", f"class Ring {DART}"),
        ("lib/ui/a.dart", f"class Ring<T> {DART}"),
        ("lib/ui/a.dart", "class Ring<K, V>\n    extends ConsumerWidget {}\n"),
        (
            "lib/ui/a.dart",
            f"import 'package:pdf/widgets.dart';\nclass Ring {DART}",
        ),
        ("ui/A.kt", f"@Composable\nfun Ring{BODY}"),
        ("ui/A.kt", f"@Composable\npublic inline fun <T> Ring{BODY}"),
        ("ui/A.kt", f"@Composable\nfun RowScope.Ring{BODY}"),
        ("ui/A.swift", "public struct Ring<T: Box<Cell<Int>>>: View {\n}\n"),
        ("ui/A.swift", "struct Ring: SwiftUI.View {\n}\n"),
    ],
)
def test_each_form_that_was_a_part_is_still_one(name: str, text: str) -> None:
    assert library_parts(name, text) == ["Ring"]


@pytest.mark.parametrize(
    ("name", "text"),
    [
        ("lib/ui/a.dart", f"abstract class Ring {DART}"),
        ("lib/ui/a.dart", f"abstract final class Ring {DART}"),
        ("lib/ui/a.dart", f"sealed class Ring {DART}"),
        ("lib/ui/a.dart", f"final class _Ring {DART}"),
        ("lib/ui/a.dart", "final class Ring extends BaseRing {}\n"),
        ("lib/ui/a.dart", "class Ring = StatelessWidget with Glow;\n"),
        ("lib/ui/a.dart", "Widget Ring() => const Text('a');\n"),
        ("lib/ui/a.dart", f"{PDF}class Ring extends pw.StatelessWidget {{}}\n"),
        ("ui/A.kt", f"@Composable\nprivate fun Ring{BODY}"),
        ("ui/A.kt", f"@Composable\nactual fun Ring{BODY}"),
        ("ui/A.kt", f"@Composable\noverride fun Ring{BODY}"),
        ("ui/A.kt", "object Rings {\n    @Composable\n    fun Ring() {}\n}\n"),
        ("ui/A.kt", "val Ring = @Composable { Text(1) }\n"),
        ("ui/A.kt", "class Ring(context: Context) : View(context)\n"),
        ("ui/A.swift", "private struct Ring: View {\n}\n"),
        ("ui/A.swift", "fileprivate struct Ring: View {\n}\n"),
        ("ui/A.swift", "struct Ring:\n    View {\n}\n"),
        ("ui/A.swift", "extension Ring: View {\n}\n"),
        ("ui/A.swift", "struct Ring: UIViewRepresentable {\n}\n"),
        ("ui/A.swift", "final class Ring: UIView {\n}\n"),
        ("ui/A.swift", "struct Ring: ViewModifier {\n}\n"),
        ("ui/A.swift", "enum Rings {\n    struct Ring: View {\n    }\n}\n"),
    ],
)
def test_a_form_that_is_a_limit_is_not_listed(name: str, text: str) -> None:
    assert library_parts(name, text) == []


def test_an_expect_part_and_its_bodies_are_one_part() -> None:
    """The bodies of one `expect` part give no duplicate name, and no second page frame: the body that uses the frame is in another file."""
    note = "@Composable\n{0} fun NoticePage(){1}\n"
    files = {
        "common/ui/AppPage.kt": "@Composable\nfun AppPage() {\n    Text(1)\n}\n",
        "common/ui/NoticePage.kt": note.format("expect", ""),
        "android/ui/NoticePage.kt": note.format("actual", " {\n    AppPage()\n}"),
        "ios/ui/NoticePage.kt": note.format("actual", " {\n    AppPage()\n}"),
    }
    assert [part for n, t in files.items() for part in library_parts(n, t)] == [
        "AppPage",
        "NoticePage",
    ]
    assert part_findings(files) == []


def test_a_second_part_of_one_name_in_a_new_form_is_named() -> None:
    found = part_findings(
        {
            "lib/ui/a.dart": f"class Ring {DART}",
            "lib/ui/b.dart": f"final class Ring {DART}",
        }
    )
    assert found == [
        "UI library: 2 library files hold a part named Ring (lib/ui/a.dart, lib/ui/b.dart). Merge them into one part or rename one"
    ]
