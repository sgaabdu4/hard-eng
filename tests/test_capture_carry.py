"""A capture counts at a commit only when each file that the page can show has the bytes that the capture showed."""

from pathlib import Path

import capture_fresh
import pytest
import ui_measure
from conftest import git
from test_capture_freshness import (
    after_problem,
    change,
    ui_repo,
    write_capture,
)


def captured(tmp_path: Path, files: dict[str, str | None]) -> Path:
    """A repository that holds these files, with a capture of that commit."""
    root = ui_repo(tmp_path)
    change(root, files)
    write_capture(root)
    return root


def refusal(root: Path, files: dict[str, str | None]) -> str:
    change(root, files)
    return after_problem(root) or ""


@pytest.mark.parametrize(
    ("app", "name"),
    [
        ({"src/App.tsx": 'import "./test_theme.css";\n'}, "src/test_theme.css"),
        ({"src/App.tsx": 'import x from "./theme.test";\n'}, "src/theme.test.ts"),
        (
            {
                "src/App.tsx": 'import x from "./test_outer";\n',
                "src/test_outer.ts": 'export * from "./test_inner";\n',
            },
            "src/test_inner.ts",
        ),
        (
            {"index.html": '<script src="/lib/boot.test.js"></script>\n'},
            "lib/boot.test.js",
        ),
    ],
)
def test_a_test_named_file_that_the_app_names_refuses_the_carried_capture(
    tmp_path: Path, app: dict[str, str], name: str
) -> None:
    root = captured(tmp_path, {**app, name: "one\n"})
    assert name in refusal(root, {name: "two\n"})


@pytest.mark.parametrize("name", ["src/test_theme.css", "src/hero.test.scss"])
def test_a_test_named_stylesheet_is_a_screen_file(tmp_path: Path, name: str) -> None:
    root = captured(tmp_path, {name: "p { font-size: 16px }\n"})
    assert name in refusal(root, {name: "p { font-size: 30px }\n"})


@pytest.mark.parametrize(
    ("others", "name"),
    [
        ({}, "src/components/Button.test.tsx"),
        (
            {"src/components/Button.test.tsx": 'import x from "./test_helpers";\n'},
            "src/components/test_helpers.ts",
        ),
        (
            {"src/App.tsx": 'import x from "./latest_theme";\n'},
            "src/test_theme.ts",
        ),
        ({"tests/conftest.py": "import test_app\n"}, "tests/test_app.py"),
        ({}, "src/__snapshots__/App.test.tsx.snap"),
    ],
)
def test_a_test_named_file_that_no_app_file_names_keeps_the_capture(
    tmp_path: Path, others: dict[str, str], name: str
) -> None:
    root = captured(tmp_path, {**others, name: "one\n"})
    assert refusal(root, {name: "two\n"}) == ""


@pytest.mark.parametrize(
    "app",
    [
        {"src/App.tsx": 'import terms from "../content/terms.md";\n'},
        {"lib/pages.ts": 'export const terms = read("content/terms.md");\n'},
        {"src/App.tsx": 'const pages = import.meta.glob("../content/*.md");\n'},
        {"src/App.tsx": 'import.meta.glob("../content/*.{md,mdx}");\n'},
        {"src/App.tsx": 'import.meta.glob("../content/**/*.{mdx, md}");\n'},
        {"src/App.tsx": 'glob("content/*.@(txt|md)");\n'},
    ],
)
def test_a_markdown_file_that_the_app_names_refuses_the_carried_capture(
    tmp_path: Path, app: dict[str, str]
) -> None:
    root = captured(tmp_path, {**app, "content/terms.md": "Old terms\n"})
    assert "content/terms.md" in refusal(root, {"content/terms.md": "New terms\n"})


@pytest.mark.parametrize(
    "others",
    [
        {},
        {"src/App.tsx": 'import terms from "../content/new-terms.md";\n'},
        {"tests/test_docs.py": 'TEXT = open("content/terms.md")\n'},
        {"src/App.test.tsx": 'import terms from "../content/terms.md";\n'},
        {"notes.txt": "content/terms.md\n", "docs/guide.md": "terms.md\n"},
        {"src/App.tsx": 'import.meta.glob("../content/*.{mdx,cmd}");\n'},
    ],
)
def test_a_markdown_file_that_no_app_file_names_keeps_the_capture(
    tmp_path: Path, others: dict[str, str]
) -> None:
    root = captured(tmp_path, {**others, "content/terms.md": "Old terms\n"})
    assert refusal(root, {"content/terms.md": "New terms\n"}) == ""


@pytest.mark.parametrize(
    ("app", "name", "dirty"),
    [
        ('import "./test_theme.css";\n', "src/test_theme.css", True),
        ('import t from "../content/terms.md";\n', "content/terms.md", True),
        ("export const App = 1;\n", "content/terms.md", False),
        ("export const App = 1;\n", "src/App.test.tsx", False),
    ],
)
def test_a_changed_file_that_the_app_names_marks_the_capture_dirty(
    tmp_path: Path, app: str, name: str, dirty: bool
) -> None:
    root = ui_repo(tmp_path)
    change(root, {"src/App.tsx": app, name: "one\n"})
    (root / name).write_text("two\n")
    assert ui_measure.checkout_state(root)["dirty"] is dirty


@pytest.mark.parametrize(
    ("app", "name", "dirty"),
    [
        ('import.meta.glob("../content/*.md");\n', "content/new.md", True),
        ('import t from "../lib/test_new";\n', "lib/test_new.ts", True),
        ("export const App = 1;\n", "content/new.md", False),
        ("export const App = 1;\n", "lib/new.ts", False),
    ],
)
def test_an_untracked_file_that_the_app_loads_marks_the_capture_dirty(
    tmp_path: Path, app: str, name: str, dirty: bool
) -> None:
    root = ui_repo(tmp_path)
    change(root, {"src/App.tsx": app})
    (root / name).parent.mkdir(exist_ok=True)
    (root / name).write_text("one\n")
    assert ui_measure.checkout_state(root)["dirty"] is dirty


def test_many_tests_that_import_one_helper_need_one_search_for_each_level(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tests = {
        f"src/c/Part{n}.test.tsx": 'import x from "../test_utils";\n' for n in range(30)
    }
    root = captured(tmp_path, {**tests, "src/test_utils.tsx": "one\n"})
    searches: list[str] = []
    real = capture_fresh.matching_lines

    def counted(root: Path, rev: str, pattern: str) -> dict[str, list[str]] | None:
        searches.append(pattern)
        return real(root, rev, pattern)

    monkeypatch.setattr(capture_fresh, "matching_lines", counted)
    assert refusal(root, {"src/test_utils.tsx": "two\n"}) == ""
    assert len(searches) == 2


def test_a_change_of_very_many_markdown_files_is_judged(tmp_path: Path) -> None:
    root = captured(tmp_path, {"content/terms.md": "one\n"})
    files = {f"content/{n:05}-{'x' * 60}.md": "one\n" for n in range(2500)}
    assert refusal(root, dict(files)) == ""


def test_a_failed_git_status_marks_the_capture_dirty(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    head = git(root, "rev-parse", "HEAD")
    (root / "src/App.tsx").write_text("changed\n")
    (root / ".git/index").write_bytes(b"broken")
    state = ui_measure.checkout_state(root)
    assert state["commit"] == head
    assert state["dirty"] is True
    assert not capture_fresh.capture_current(root, state, head)
