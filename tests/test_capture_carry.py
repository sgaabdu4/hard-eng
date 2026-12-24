"""A capture counts at a commit only when each file that the page can show has the bytes that the capture showed."""

import json
import os
from collections.abc import Mapping
from pathlib import Path

import capture_fresh
import local_ui_proof
import pytest
import ui_measure
import ui_unchanged
from conftest import commit, git, init
from test_capture_freshness import (
    WIDTHS,
    after_problem,
    change,
    ui_repo,
    write_capture,
)
from test_local_ui_proof import clear_ci, web_change_repo, write_clean_browser
from test_ui_quality import UNCHANGED_UX, write_look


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


def take(root: Path, name: str = "after", same: bytes = b"") -> None:
    """A capture as `browser capture` records it, from the checkout as it is."""
    folder = root / ".hard-eng/browser"
    folder.mkdir(parents=True, exist_ok=True)
    for width in WIDTHS:
        image = folder / f"{name}-{width}.png"
        image.write_bytes(same or f"{name}-{width}".encode())
        ui_measure.write_record(root, image, width, [], "/account")


def edit(root: Path, files: Mapping[str, str | None]) -> None:
    for name, text in files.items():
        path = root / name
        if text is None:
            path.unlink()
            continue
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)


SHOWN = {"src/App.tsx": "export const App = () => <p>New</p>;\n"}


@pytest.mark.parametrize(
    "shown",
    [
        SHOWN,
        {"src/App.tsx": None},
        {**SHOWN, "src/Card.tsx": "export const Card = 1;\n"},
        {**SHOWN, "package.json": '{"name": "new"}\n'},
        {**SHOWN, "shared/theme.ts": "export const theme = 1;\n"},
        {**SHOWN, "PLAN.md": "# Edited plan\n"},
        {**SHOWN, "README.md": "# Shown\n", "tests/test_app.py": "x = 1\n"},
        {"src/a name.tsx": "export const a = 1;\n"},
    ],
    ids=[
        *("edit", "delete", "new file", "app file", "new outside", "plan"),
        *("text and test", "space"),
    ],
)
def test_a_dirty_capture_carries_to_the_commit_of_its_bytes(
    tmp_path: Path, shown: dict[str, str | None]
) -> None:
    root = ui_repo(tmp_path)
    edit(root, shown)
    take(root)
    commit(root, "commit what the capture showed")
    assert after_problem(root) is None


@pytest.mark.parametrize(
    ("shown", "later", "committed", "named"),
    [
        (SHOWN, {"src/App.tsx": "other\n"}, ["."], "src/App.tsx"),
        (
            SHOWN,
            {"src/App.tsx": "export const App = () => <p>Old</p>;\n", "tests/a.py": ""},
            ["."],
            "src/App.tsx",
        ),
        (
            {**SHOWN, "src/api.ts": "export const api = 2;\n"},
            {},
            ["src/App.tsx"],
            "src/api.ts",
        ),
        (
            {**SHOWN, "shared/theme.ts": "export const theme = 1;\n"},
            {},
            ["src/App.tsx"],
            "shared/theme.ts",
        ),
        (SHOWN, {"src/api.ts": "export const api = 2;\n"}, ["."], "src/api.ts"),
        (
            {**SHOWN, "README.md": "# Shown\n"},
            {"README.md": "# App\n"},
            ["."],
            "README.md",
        ),
        (
            {**SHOWN, "src/components/Button.test.tsx": "shown\n"},
            {},
            ["src/App.tsx"],
            "src/components/Button.test.tsx",
        ),
    ],
    ids=[
        *("edited", "reverted", "part committed", "left untracked", "more work"),
        *("unnamed text put back", "unnamed test file not committed"),
    ],
)
def test_a_dirty_capture_does_not_carry_to_other_bytes(
    tmp_path: Path,
    shown: dict[str, str | None],
    later: dict[str, str | None],
    committed: list[str],
    named: str,
) -> None:
    root = ui_repo(tmp_path)
    edit(root, shown)
    take(root)
    edit(root, later)
    git(root, "add", *committed)
    git(root, "commit", "-qm", "commit")
    problem = after_problem(root)
    assert problem is not None and "uncommitted changes" in problem
    assert named in problem


def test_a_dirty_capture_at_the_head_says_that_a_commit_is_enough(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    edit(root, SHOWN)
    take(root)
    problem = after_problem(root) or ""
    assert "commit exactly what it showed, and it counts" in problem
    assert "capture again" not in problem


def test_a_later_edit_of_an_unnamed_test_keeps_the_capture_of_a_dirty_checkout(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, commit_work=False)
    edit(root, {"tests/test_app.py": "x = 1\n"})
    after = write_clean_browser(root, route="/account")
    write_look(root, git(root, "rev-parse", "HEAD"), after)
    edit(root, {"tests/test_app.py": "x = 2\n"})
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None


def test_a_file_name_that_is_no_utf8_text_breaks_no_carry(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    (root / os.fsdecode(b"docs-\xe9.txt")).write_text("text\n")
    commit(root, "a name in another encoding")
    edit(root, SHOWN)
    take(root)
    commit(root, "commit what the capture showed")
    assert after_problem(root) is None


def test_a_dirty_submodule_keeps_the_capture_from_a_carry(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    part = root / "widgets"
    init(part)
    (part / "a.ts").write_text("one\n")
    pin = commit(part, "part")
    (root / ".gitmodules").write_text(
        '[submodule "widgets"]\n\tpath = widgets\n\turl = ./widgets\n\tignore = all\n'
    )
    git(root, "add", ".gitmodules")
    git(root, "update-index", "--add", "--cacheinfo", f"160000,{pin},widgets")
    git(root, "commit", "-qm", "pin")
    (part / "a.ts").write_text("two\n")
    edit(root, SHOWN)
    take(root)
    git(root, "add", "src/App.tsx")
    git(root, "commit", "-qm", "the app file only")
    assert after_problem(root) is not None


def test_a_dirty_capture_is_no_base_capture(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    edit(root, SHOWN)
    take(root)
    base = commit(root, "commit what the capture showed")
    head = change(root, {"tests/test_app.py": "def test_b() -> None: ...\n"})
    record = json.loads((root / ".hard-eng/browser/after-390.json").read_text())
    for ancestor_only in (True, False):
        assert not capture_fresh.base_capture_counts(
            root, record, base, head, require_ancestor=ancestor_only
        )
    assert capture_fresh.capture_current(root, record, head)


def test_an_unchanged_pair_accepts_an_after_capture_that_was_committed(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    take(root, "before", b"same-screen")
    edit(root, SHOWN)
    take(root, "after", b"same-screen")
    head = commit(root, "a change that draws the same")
    assert ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base) is None


def proven(tmp_path: Path) -> tuple[Path, str]:
    """A dirty checkout whose local UI proof passes."""
    root = web_change_repo(tmp_path, commit_work=False)
    after = write_clean_browser(root, route="/account")
    write_look(root, git(root, "rev-parse", "HEAD"), after)
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None
    return root, str(root / "src/App.tsx")


def record_time(root: Path, offset: int) -> int:
    record = root / ".hard-eng/browser/after-390.json"
    return record.stat().st_mtime_ns + offset * 5_000_000_000


def test_a_rewrite_with_the_same_bytes_keeps_the_dirty_capture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root, app = proven(tmp_path)
    Path(app).write_bytes(Path(app).read_bytes())
    later = record_time(root, 1)
    os.utime(app, ns=(later, later))
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None


@pytest.mark.parametrize("committed", [False, True], ids=["dirty", "clean record"])
def test_an_edit_after_the_capture_refuses_it_whatever_the_file_time(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, committed: bool
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, commit_work=committed)
    after = write_clean_browser(root, route="/account")
    write_look(root, git(root, "rev-parse", "HEAD"), after)
    (root / "src/App.tsx").write_text("export const App = () => <p>Later</p>;\n")
    earlier = record_time(root, -1)
    os.utime(root / "src/App.tsx", ns=(earlier, earlier))
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "predates the latest UI edit" in problem
    assert "src/App.tsx" in problem


def proven_beside(tmp_path: Path, name: str, *, tracked: bool) -> tuple[Path, Path]:
    """A proven dirty checkout that also held an edit of `name` when the captures were taken."""
    root = web_change_repo(tmp_path, commit_work=False)
    other = root / name
    other.parent.mkdir(exist_ok=True)
    if tracked:
        other.write_text("first\n")
        git(root, "add", name)
        git(root, "commit", "-qm", "other file", "--", name)
    other.write_text("second\n")
    after = write_clean_browser(root, route="/account")
    write_look(root, git(root, "rev-parse", "HEAD"), after)
    record = json.loads((root / ".hard-eng/browser/after-390.json").read_text())
    assert name in record["dirty_files"]
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None
    return root, other


@pytest.mark.parametrize(
    ("name", "tracked"),
    [("server/api.py", True), ("server/run.log", False)],
    ids=["server file", "untracked log"],
)
def test_an_edit_of_no_screen_file_after_the_capture_passes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name: str, tracked: bool
) -> None:
    clear_ci(monkeypatch)
    root, other = proven_beside(tmp_path, name, tracked=tracked)
    other.write_text("third\n")
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None


def test_a_screen_file_put_back_after_the_capture_refuses_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root, other = proven_beside(tmp_path, "src/theme.css", tracked=True)
    other.write_text("first\n")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "UI edit of src/theme.css" in problem


def recaptured(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> tuple[Path, int]:
    """A proven checkout, then an edit that draws the same picture and a new capture; the returned time is later than the first capture."""
    clear_ci(monkeypatch)
    root, app = proven(tmp_path)
    Path(app).write_text("export const App = () => <p>Same picture</p>;\n")
    later = record_time(root, 1)
    os.utime(app, ns=(later, later))
    write_clean_browser(root, route="/account")
    return root, later


def test_a_look_counts_after_a_new_capture_of_the_same_picture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, later = recaptured(tmp_path, monkeypatch)
    os.utime(root / "src/App.tsx", ns=(later * 2, later * 2))
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None


def test_a_record_without_hashes_is_judged_as_before(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root, app = proven(tmp_path)
    for path in (root / ".hard-eng/browser").glob("*.json"):
        data = json.loads(path.read_text())
        data.pop("dirty_files", None)
        path.write_text(json.dumps(data))
    later = record_time(root, 1)
    os.utime(app, ns=(later, later))
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "predates the latest UI edit" in problem
    commit(root, "ui work")
    record = json.loads((root / ".hard-eng/browser/after-390.json").read_text())
    assert not capture_fresh.capture_current(
        root, record, git(root, "rev-parse", "HEAD")
    )


def test_a_look_needs_a_new_run_when_the_new_capture_has_no_hashes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, later = recaptured(tmp_path, monkeypatch)
    for path in (root / ".hard-eng/browser").glob("*.json"):
        data = json.loads(path.read_text())
        data.pop("dirty_files")
        path.write_text(json.dumps(data))
        os.utime(path, ns=(later * 2, later * 2))
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "Look review: the record predates" in problem


def test_a_dirty_symlink_keeps_the_capture_from_a_carry(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    (root / "src/theme.ts").symlink_to("App.tsx")
    take(root)
    commit(root, "commit the link")
    assert after_problem(root) is not None
