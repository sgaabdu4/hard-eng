"""A capture of an earlier clean commit counts at the head when no file that can change the screen changed between the two trees."""

import ast
import builtins
import json
import os
import subprocess
import sys
import threading
from collections.abc import Callable, Iterator, Mapping, Sequence
from pathlib import Path
from types import FrameType, ModuleType
from unittest.mock import Mock, patch

import capture_fresh
import local_ui_proof
import look
import pytest
import ui_measure
import ui_proof
from conftest import SOURCE, commit, git, init
from test_browser import session
from test_local_ui_proof import (
    clear_ci,
    pre_push_snapshot,
    web_change_repo,
    write_clean_browser,
)
from test_look import good_answer, install_agent, look_project, run_look
from test_look_carry import capture_reads
from test_push_text_checks import push_check
from test_ui_quality import (
    REAL_UX,
    UNCHANGED_UX,
    full_ship,
    look_record,
    ready,
    write_look,
)
from tool_setup import TOOL_OWNER
from ui_capture import shared_session

project = pytest.fixture(look_project)

IMAGE = b"after-390"
WIDTHS = (390, 768, 1280)
TREE = {
    "src/App.tsx": "export const App = () => <p>Old</p>;\n",
    "src/api.ts": "export const api = 1;\n",
    "DESIGN.md": "# Design\n",
    "UI-LIBRARY.md": "# Library\n",
    "package.json": '{"name": "app"}\n',
    "tsconfig.json": "{}\n",
    "bun.lock": "lock 1\n",
    "vite.config.ts": "export default {};\n",
    "README.md": "# App\n",
    "PLAN.md": "# Plan\n",
    ".gitignore": ".hard-eng/\n",
    "biome.json": "{}\n",
    ".hooks/look.py": "x = 1\n",
    ".hooks/browser.py": "x = 1\n",
    ".hooks/ui_measure.py": "x = 1\n",
    ".hooks/ui_shape.py": "x = 1\n",
    ".hooks/ui_spacing.py": "x = 1\n",
    ".hooks/ui_alignment.py": "x = 1\n",
    ".hooks/ui_motion.py": "x = 1\n",
    ".hooks/ui_sprawl.py": "x = 1\n",
    ".hooks/ui_tokens.py": "x = 1\n",
    ".hooks/ui_scale.py": "x = 1\n",
    ".hooks/tool_setup.py": "x = 1\n",
    "features/a/PLAN.md": "# A\n",
    "tests/test_app.py": "def test_a() -> None: ...\n",
    "tests/fixtures/data.json": "{}\n",
    "src/components/Button.test.tsx": "export {};\n",
}


def gates(patterns: list[str]) -> str:
    return json.dumps({"version": 1, "shipping": {"ui_paths": patterns}}) + "\n"


def ui_repo(tmp_path: Path, patterns: list[str] | None = None) -> Path:
    root = tmp_path / "repo"
    init(root)
    (root / ".git/info/exclude").write_text(".hard-eng/\n")
    files = {**TREE, "hard-eng.gates.json": gates(patterns or ["src/**"])}
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    commit(root, "base")
    return root


def write_capture(
    root: Path,
    name: str = "after",
    findings: list[dict[str, object]] | None = None,
    *,
    dirty: bool = False,
    commit_id: str | None = None,
    image: Callable[[int], bytes] = lambda width: f"after-{width}".encode(),
) -> None:
    folder = root / ".hard-eng/browser"
    folder.mkdir(parents=True, exist_ok=True)
    for width in WIDTHS:
        path = folder / f"{name}-{width}.png"
        path.write_bytes(image(width))
        record = ui_measure.write_record(root, path, width, findings or [], "/account")
        data = json.loads(record.read_text())
        data["dirty"] = dirty
        if commit_id:
            data["commit"] = commit_id
        record.write_text(json.dumps(data))


def change(root: Path, files: dict[str, str | None]) -> str:
    for name, text in files.items():
        path = root / name
        if text is None:
            git(root, "rm", "-q", "-f", name)
            continue
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    return commit(root, "change")


def after_problem(root: Path) -> str | None:
    head = git(root, "rev-parse", "HEAD")
    return ui_proof.measured_problem(root, head, [IMAGE], ["/account"])


def captured_then(tmp_path: Path, files: dict[str, str | None]) -> tuple[Path, str]:
    root = ui_repo(tmp_path)
    write_capture(root)
    change(root, files)
    return root, git(root, "rev-parse", "HEAD")


@pytest.mark.parametrize(
    ("files", "dirty"),
    [
        ({"tests/test_report.py": "def test_r() -> None: ...\n"}, False),
        ({"features/b/PLAN.md": "# B\n", "features/a/shot.png": "png"}, False),
        ({"tests/test_app.py": "def test_c() -> None: ...\n"}, False),
        ({"src/widgets/Card.tsx": "export {};\n"}, True),
        ({"docs/report/template.html": "<p>report</p>\n"}, False),
        ({"README.md": "# App changed\n"}, False),
    ],
)
def test_only_a_file_that_can_change_the_screen_marks_a_capture_dirty(
    tmp_path: Path, files: dict[str, str], dirty: bool
) -> None:
    root = ui_repo(tmp_path)
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    assert ui_measure.checkout_state(root)["dirty"] is dirty


def test_a_capture_carries_across_a_commit_that_changes_only_plan_and_test_files(
    tmp_path: Path,
) -> None:
    root, _ = captured_then(
        tmp_path,
        {
            "features/a/PLAN.md": "# A changed\n",
            "features/a/shot.png": "not a real image",
            "PLAN.md": "# Plan changed\n",
            "tests/test_app.py": "def test_b() -> None: ...\n",
        },
    )
    assert after_problem(root) is None


def test_a_capture_carries_across_a_hard_eng_update_that_changes_no_taking_file(
    tmp_path: Path,
) -> None:
    root, _ = captured_then(
        tmp_path,
        {
            ".hooks/look.py": "x = 2\n",
            "hard-eng.gates.json": gates(["src/**"]).replace("{", "{ ", 1),
            ".gitignore": ".hard-eng/\n.scratch/\n",
            "biome.json": '{ "root": true }\n',
            ".agents/skills/he/SKILL.md": "# skill\n",
        },
    )
    assert after_problem(root) is None


def test_a_capture_carries_across_a_test_file_beside_a_component(
    tmp_path: Path,
) -> None:
    root, _ = captured_then(
        tmp_path, {"src/components/Button.test.tsx": "export const x = 1;\n"}
    )
    assert after_problem(root) is None


def test_a_rebase_onto_a_base_with_only_neutral_changes_keeps_both_captures(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    old_base = git(root, "rev-parse", "HEAD")
    write_capture(root, "before", image=lambda width: f"same-{width}".encode())
    topic = change(root, {"tests/test_app.py": "def test_c() -> None: ...\n"})
    write_capture(root, "after", image=lambda width: f"same-{width}".encode())
    git(root, "switch", "-q", "-c", "rebased", old_base)
    base = change(root, {"PLAN.md": "# moved base\n"})
    git(root, "cherry-pick", topic)
    head = git(root, "rev-parse", "HEAD")
    assert head != topic
    assert ui_proof.unchanged_problem(root, UNCHANGED_UX, head, base) is None


def test_a_replayed_commit_keeps_its_capture_when_the_base_changed_only_a_plan(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    topic = change(root, {"tests/test_app.py": "def test_k() -> None: ...\n"})
    write_capture(root)
    git(root, "switch", "-q", "-c", "rebased", base)
    change(root, {"PLAN.md": "# moved base\n"})
    git(root, "cherry-pick", topic)
    assert git(root, "rev-parse", "HEAD") != topic
    assert after_problem(root) is None


def test_a_symlinked_plan_does_not_make_a_changed_image_neutral(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    (root / "features/c").mkdir(parents=True)
    (root / "features/c/PLAN.md").symlink_to("../a/PLAN.md")
    commit(root, "a linked plan")
    write_capture(root)
    change(root, {"features/c/shot.png": "changed"})
    problem = after_problem(root)
    assert problem is not None and "features/c/shot.png" in problem


def test_a_capture_of_a_commit_whose_ui_change_the_head_lacks_refuses(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    change(root, {"src/App.tsx": "export const App = () => <p>New</p>;\n"})
    write_capture(root)
    git(root, "switch", "-q", "-c", "other", base)
    change(root, {"PLAN.md": "# neutral\n"})
    problem = after_problem(root)
    assert problem is not None and "src/App.tsx" in problem


def test_a_changed_submodule_pin_refuses_even_when_git_ignores_submodules(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    git(root, "config", "diff.ignoreSubmodules", "all")
    git(root, "update-index", "--add", "--cacheinfo", f"160000,{'1' * 40},widgets")
    git(root, "commit", "-qm", "pin")
    write_capture(root)
    git(root, "update-index", "--cacheinfo", f"160000,{'2' * 40},widgets")
    git(root, "commit", "-qm", "new pin")
    problem = after_problem(root)
    assert problem is not None and "widgets" in problem


def test_a_plan_capture_needs_a_committed_plan_in_its_folder(tmp_path: Path) -> None:
    root, _ = captured_then(tmp_path, {"features/b/shot.png": "changed"})
    (root / "features/b/PLAN.md").write_text("# B\n")
    problem = after_problem(root)
    assert problem is not None and "features/b/shot.png" in problem


@pytest.mark.parametrize(
    "files",
    [
        {"src/App.tsx": "export const App = () => <p>New</p>;\n"},
        {"src/App.tsx": None, "lib/App.tsx": "export const App = 1;\n"},
    ],
    ids=["edit", "rename out of ui_paths"],
)
def test_a_ui_file_change_refuses_the_carried_capture(
    tmp_path: Path, files: dict[str, str | None]
) -> None:
    root, _ = captured_then(tmp_path, files)
    problem = after_problem(root)
    assert problem is not None
    assert "not taken at the head" in problem
    assert "src/App.tsx" in problem


@pytest.mark.parametrize("name", ["DESIGN.md", "UI-LIBRARY.md"])
def test_a_design_file_change_refuses_the_carried_capture(
    tmp_path: Path, name: str
) -> None:
    root, _ = captured_then(tmp_path, {name: "# changed\n"})
    problem = after_problem(root)
    assert problem is not None and name in problem


@pytest.mark.parametrize(
    "name", ["README.md", "docs/guide.md", "packages/api/README.md"]
)
def test_a_markdown_file_outside_every_ui_paths_root_keeps_the_capture_current(
    tmp_path: Path, name: str
) -> None:
    root = ui_repo(tmp_path, ["src/**/*.tsx", "packages/web/*"])
    write_capture(root)
    change(root, {name: "# changed\n"})
    assert after_problem(root) is None


@pytest.mark.parametrize(
    "name",
    [
        "src/notes.md",
        "packages/web/docs/a.md",
        "docs/page.mdx",
        "packages/web/DESIGN.md",
    ],
)
def test_a_markdown_file_inside_a_ui_paths_root_or_a_design_document_makes_the_capture_stale(
    tmp_path: Path, name: str
) -> None:
    root = ui_repo(tmp_path, ["src/**/*.tsx", "packages/web/*"])
    write_capture(root)
    change(root, {name: "# changed\n"})
    problem = after_problem(root)
    assert problem is not None and name in problem


@pytest.mark.parametrize(
    "name",
    [
        "package.json",
        "tsconfig.json",
        "bun.lock",
        "vite.config.ts",
        "src/api.ts",
    ],
)
def test_a_build_input_change_refuses_the_carried_capture(
    tmp_path: Path, name: str
) -> None:
    root, _ = captured_then(tmp_path, {name: "changed\n"})
    problem = after_problem(root)
    assert problem is not None and name in problem


def test_a_dirty_capture_never_carries(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    write_capture(root, dirty=True)
    change(root, {"tests/test_app.py": "def test_d() -> None: ...\n"})
    problem = after_problem(root)
    assert problem is not None and "not taken at the head" in problem


@pytest.mark.parametrize("name", [".hooks/browser.py", ".hooks/ui_measure.py"])
def test_a_taking_hook_change_refuses_the_carried_capture(
    tmp_path: Path, name: str
) -> None:
    root, _ = captured_then(tmp_path, {name: "x = 2\n"})
    problem = after_problem(root)
    assert problem is not None and name in problem


@pytest.mark.parametrize(
    "name",
    [
        ".hooks/ui_shape.py",
        ".hooks/ui_spacing.py",
        ".hooks/ui_alignment.py",
        ".hooks/ui_motion.py",
        ".hooks/ui_sprawl.py",
        ".hooks/ui_scale.py",
        ".hooks/browser_engine.py",
        ".hooks/ui_tells.py",
        ".hooks/secret_text.py",
    ],
)
def test_a_change_to_the_shape_script_voids_a_capture(
    tmp_path: Path, name: str
) -> None:
    root, _ = captured_then(tmp_path, {name: "x = 2\n"})
    problem = after_problem(root)
    assert problem is not None and name in problem


def test_a_bun_reach_change_keeps_the_carried_capture(tmp_path: Path) -> None:
    root, _ = captured_then(tmp_path, {".hooks/bun_reach.py": "x = 2\n"})
    assert after_problem(root) is None


def test_a_change_to_the_check_time_token_code_keeps_the_carried_capture(
    tmp_path: Path,
) -> None:
    assert ".hooks/ui_tokens.py" not in capture_fresh.TAKING_FILES
    root, _ = captured_then(tmp_path, {".hooks/ui_tokens.py": "x = 2\n"})
    assert after_problem(root) is None


IMAGE_NEUTRAL_HOOK_FILES = {".hooks/bun_reach.py", ".hooks/process_group.py"}
ENGINE_PIN_HOOK_FILES = {".hooks/tool_setup.py"}
CHECKOUT_STATE_HOOK_FILES = {
    ".hooks/capture_fresh.py",
    ".hooks/plans.py",
    ".hooks/update.py",
}


def reached_hook_files(run: Callable[[], object]) -> set[str]:
    hooks = (SOURCE / ".hooks").resolve()
    found: set[str] = set()

    real_import = builtins.__import__

    def note(filename: str | None) -> None:
        path = Path(filename).resolve() if filename else None
        if path and path.parent == hooks:
            found.add(f".hooks/{path.name}")

    def watch(frame: FrameType, event: str, _arg: object) -> None:
        if event == "call" and frame.f_code.co_name != "<module>":
            note(frame.f_code.co_filename)

    def importing(
        name: str,
        globals: Mapping[str, object] | None = None,
        locals: Mapping[str, object] | None = None,
        fromlist: Sequence[str] = (),
        level: int = 0,
    ) -> ModuleType:
        module = real_import(name, globals, locals, fromlist, level)
        note(getattr(sys.modules.get(name), "__file__", None))
        return module

    before = sys.getprofile()
    sys.setprofile(watch)
    try:
        with patch.object(builtins, "__import__", importing):
            run()
    finally:
        sys.setprofile(before)
    return found


def tool_setup_reached_names() -> set[str]:
    """The names from other hook modules that the tool setup functions of a capture use, by the source of the file, so an install-only path counts too."""
    tree = ast.parse((SOURCE / ".hooks/tool_setup.py").read_text())
    others = {
        alias.asname or alias.name
        for node in ast.walk(tree)
        if isinstance(node, ast.ImportFrom)
        and node.module
        and (SOURCE / ".hooks" / f"{node.module}.py").is_file()
        for alias in node.names
    }
    functions = {n.name: n for n in tree.body if isinstance(n, ast.FunctionDef)}
    seen: set[str] = set()
    todo = ["provision_batch", "shared_tool_folder"]
    used: set[str] = set()
    while todo:
        name = todo.pop()
        if name in seen or name not in functions:
            continue
        seen.add(name)
        for node in ast.walk(functions[name]):
            if isinstance(node, ast.Name):
                todo.append(node.id)
                if node.id in others:
                    used.add(node.id)
    return used


def capture_threads() -> int:
    """Threads other than the page server's handlers, which the shared browser's open connections keep alive."""
    return sum(
        "process_request_thread" not in thread.name for thread in threading.enumerate()
    )


def test_the_taking_files_are_the_hook_files_that_run_in_a_capture(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    (tmp_path / "pages/shot.html").write_text(
        "<!doctype html><html lang=en><title>Page</title><style>button{min-width:44px;min-height:44px}button:active{opacity:.8}</style><body><section><div style='display:flex'><h2>Notes</h2><button aria-expanded=true aria-label=Collapse>v</button></div><div><p>Hello</p></div></section></body>"
    )
    init(tmp_path / "work")
    root = tmp_path / "work"
    (root / ".gitignore").write_text(".hard-eng/\n")
    commit(root, "base")
    threads = capture_threads()

    def capture_with_a_query() -> None:
        with shared_session(browser) as shared:
            arguments = ["capture", f"{site}/shot.html?ref=1", "--session", shared]
            assert browser.browser_command(root, [*arguments, "--name", "shot"]) == 0

    reached = reached_hook_files(capture_with_a_query)
    assert capture_threads() == threads
    extras = IMAGE_NEUTRAL_HOOK_FILES | ENGINE_PIN_HOOK_FILES
    extras.add(".hooks/project_files.py")
    expected = set(capture_fresh.TAKING_FILES) | extras | {".hooks/capture_fresh.py"}
    assert reached == expected
    setup_names = {"bun_node", "link_bun_outside_mise", "native_browser_within"}
    setup_names.update(("shared_tool_folder", "persistent_tool_folder"))
    assert tool_setup_reached_names() == setup_names
    assert not extras & capture_fresh.TAKING_FILES
    assert not CHECKOUT_STATE_HOOK_FILES & capture_fresh.TAKING_FILES


def test_the_dirty_flag_of_a_capture_reaches_only_the_screen_neutral_rule(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    (root / "README.md").write_text("# App changed\n")
    reached = reached_hook_files(lambda: ui_measure.checkout_state(root))
    assert reached == {".hooks/ui_measure.py", *CHECKOUT_STATE_HOOK_FILES}


@pytest.mark.parametrize(
    "name", ["tests/fixtures/data.json", "tests/fixtures/stub/handler.ts"]
)
def test_a_fixture_in_a_test_folder_refuses_the_carried_capture(
    tmp_path: Path, name: str
) -> None:
    root, _ = captured_then(tmp_path, {name: '{"changed": true}\n'})
    problem = after_problem(root)
    assert problem is not None and name in problem


@pytest.mark.parametrize("name", ["features/a/PLAN.md", ".hooks/look.py"])
def test_a_neutral_path_under_ui_paths_refuses_the_carried_capture(
    tmp_path: Path, name: str
) -> None:
    root = ui_repo(tmp_path, ["src/**", "features/**", ".hooks/look.py"])
    write_capture(root)
    change(root, {name: "changed\n"})
    problem = after_problem(root)
    assert problem is not None and name in problem


def test_an_unknown_capture_commit_refuses(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    write_capture(root, commit_id="a" * 40)
    change(root, {"tests/test_app.py": "def test_e() -> None: ...\n"})
    assert after_problem(root) is not None


@pytest.mark.parametrize("commit_id", ["--output=outside.txt", "HEAD", "abc", "A" * 40])
def test_a_capture_commit_that_is_not_a_full_id_makes_no_git_diff(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, commit_id: str
) -> None:
    root = ui_repo(tmp_path)
    write_capture(root, commit_id=commit_id)
    head = change(root, {"tests/test_app.py": "def test_f() -> None: ...\n"})
    trace = tmp_path / "git-trace.txt"
    monkeypatch.setenv("GIT_TRACE", str(trace))
    assert ui_proof.measured_problem(root, head, [IMAGE], ["/account"]) is not None
    assert " diff" not in (trace.read_text() if trace.exists() else "")
    assert not (root / "outside.txt").exists()


def test_a_carried_set_with_a_finding_refuses_beside_a_clean_head_set(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    write_capture(root, "a-first", [{"rule": "tap-size", "at": "btn"}])
    change(root, {"tests/test_app.py": "def test_g() -> None: ...\n"})
    write_capture(root, "b-later")
    problem = after_problem(root)
    assert problem is not None and "tap-size" in problem


def test_look_keeps_a_carried_capture_and_starts_no_reviewer(
    tmp_path: Path, project: Path
) -> None:
    from test_look_proof_kinds import captures

    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "ignore")
    images = captures(project)
    log = install_agent(tmp_path, "claude", 3, good_answer(3))
    assert run_look(project, "codex", images)["outcome"] == "clean"
    assert run_look(project, "codex", images)["outcome"] == "clean"
    log.unlink()
    (project / "tests").mkdir()
    (project / "tests/test_x.py").write_text("def test_x() -> None: ...\n")
    commit(project, "a test")
    record = run_look(project, "codex", images)
    assert record["outcome"] == "clean"
    assert not log.exists()


def test_ship_and_the_local_check_give_the_same_answer_for_a_carried_capture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path)
    after = write_capture_for(root)
    write_look(root, git(root, "rev-parse", "HEAD"), after)
    (root / "tests").mkdir()
    (root / "tests/test_app.py").write_text("def test_h() -> None: ...\n")
    head = commit(root, "a test")
    write_look(root, head, after)
    assert ui_proof.measured_problem(root, head, [after], ["/account"]) is None
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None
    (root / "src/App.tsx").write_text("export const App = () => <p>Newer</p>;\n")
    head = commit(root, "a ui change")
    write_look(root, head, after)
    shipped = ui_proof.measured_problem(root, head, [after], ["/account"])
    local = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert shipped is not None and "not taken at the head" in shipped
    assert local is not None and "browser capture" in local


def write_capture_for(root: Path) -> bytes:
    from test_local_ui_proof import write_clean_browser

    return write_clean_browser(root, route="/account")


def test_the_pre_push_snapshot_carries_a_capture_of_an_earlier_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    owner = web_change_repo(tmp_path / "owner")
    first = git(owner, "rev-parse", "HEAD")
    after = write_capture_for(owner)
    write_look(owner, first, after)
    (owner / "tests").mkdir()
    (owner / "tests/test_app.py").write_text("def test_i() -> None: ...\n")
    head = commit(owner, "a test")
    write_look(owner, head, after)
    with pre_push_snapshot(owner, head, tmp_path / "snap") as snapshot:
        monkeypatch.setenv(
            TOOL_OWNER, f"{snapshot.resolve()}{os.pathsep}{owner.resolve()}"
        )
        assert local_ui_proof.local_ui_proof_problem(snapshot, "origin/main") is None


def test_a_capture_of_the_head_makes_no_git_call(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = ui_repo(tmp_path)
    write_capture(root)
    head = git(root, "rev-parse", "HEAD")
    trace = tmp_path / "git-trace.txt"
    monkeypatch.setenv("GIT_TRACE", str(trace))
    assert ui_proof.measured_problem(root, head, [IMAGE], ["/account"]) is None
    assert not trace.exists() or trace.read_text() == ""


def test_the_rule_text_and_the_refusal_message_name_the_earlier_commit_rule(
    tmp_path: Path,
) -> None:
    text = (SOURCE / ".agents/skills/he-ship/references/checks.md").read_text()
    assert "an earlier commit" in text
    root, _ = captured_then(tmp_path, {"src/App.tsx": "changed\n"})
    problem = after_problem(root)
    assert problem is not None and "earlier commit" in problem


def test_a_real_capture_carries_across_a_test_commit_and_not_across_a_ui_commit(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path / "work", ux=REAL_UX)
    page = tmp_path / "pages/account"
    page.mkdir(parents=True)
    (page / "index.html").write_text(
        "<!doctype html><html lang=en><title>Account</title><body><p>Hello</p></body>"
    )
    git(root, "switch", "--quiet", "--detach", "origin/main")
    taken = ["capture", f"{site}/account/", "--session", session()]
    assert browser.browser_command(root, [*taken, "--name", "after-base"]) == 0
    git(root, "switch", "--quiet", "-")
    assert browser.browser_command(root, [*taken, "--name", "after"]) == 0
    image = (root / ".hard-eng/browser/after-390.png").read_bytes()
    write_look(root, git(root, "rev-parse", "HEAD"), image)
    (root / "tests").mkdir()
    (root / "tests/test_app.py").write_text("def test_j() -> None: ...\n")
    head = commit(root, "a test")
    write_look(root, head, image)
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None
    assert ui_proof.measured_problem(root, head, [image], ["/account"]) is None
    (root / "src/App.tsx").write_text("export const App = () => <p>Newer</p>;\n")
    head = commit(root, "a ui change")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "browser capture" in problem
    shipped = ui_proof.measured_problem(root, head, [image], ["/account"])
    assert shipped is not None and "src/App.tsx" in shipped


def test_each_changed_file_of_a_pair_of_commits_is_judged_once_for_all_its_captures(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = ui_repo(tmp_path)
    write_capture(root, "first")
    write_capture(root, "second")
    head = change(root, {"README.md": "# App, with usage\n", "tests/test_page.py": ""})
    judged = judgements(monkeypatch)
    records = [record for _, record in ui_proof.browser_record_files(root)]
    assert len(records) == 6
    assert all(capture_fresh.capture_current(root, record, head) for record in records)
    assert sorted(judged) == ["README.md", "tests/test_page.py"]


def judgements(monkeypatch: pytest.MonkeyPatch) -> list[str]:
    """Each changed file that capture_fresh judges, in order."""
    judged: list[str] = []
    real = capture_fresh.screen_neutral

    def counted(name: str, patterns: list[str], folders: set[Path]) -> bool:
        judged.append(name)
        return real(name, patterns, folders)

    monkeypatch.setattr(capture_fresh, "screen_neutral", counted)
    return judged


def other_records(root: Path) -> list[Path]:
    """Capture sets of other images, half at the parent commit and half at commits git does not know, and three look records of the parent whose images each need a carry check; returns every record file."""
    earlier = git(root, "rev-parse", "HEAD~1").strip()
    folder = root / ".hard-eng/browser"
    model = json.loads(next(folder.glob("*.json")).read_text())
    for index in range(10):
        commit_id = earlier if index % 2 else f"{index:040x}"
        for width in WIDTHS:
            name = f"old{index}-{width}"
            digest = f"{index:032x}{width:032x}"
            (folder / f"{name}.json").write_text(
                json.dumps(
                    model
                    | {"image": f"{name}.png", "sha256": digest, "commit": commit_id}
                )
            )
    for index in range(3):
        digests = [f"{index:032x}{width:032x}" for width in WIDTHS]
        images = [
            {"name": f"image-{n}.png", "sha256": d, "read": True, "inputs": "old"}
            for n, d in enumerate(digests, 1)
        ]
        path = look.record_path(root, earlier, digests)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(look_record(earlier, b"") | {"images": images}))
    looks = look.record_path(root, earlier, []).parent
    return [*folder.glob("*.json"), *looks.glob("*.json")]


def counted_records(
    root: Path, monkeypatch: pytest.MonkeyPatch
) -> tuple[list[Path], dict[str, int]]:
    """The files of `other_records`, and the count of each read of a record file from now on."""
    files = other_records(root)
    return files, capture_reads(monkeypatch, sorted({path.parent for path in files}))


def test_a_ready_check_reads_each_record_file_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, _, _ = full_ship(tmp_path, monkeypatch)
    files, reads = counted_records(fixture.root, monkeypatch)
    judged = judgements(monkeypatch)
    ready(fixture.root, fixture)
    assert reads == dict.fromkeys(map(str, files), 1)
    assert judged and len(judged) == len(set(judged))


def looked_branch(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A branch with a screen change, its clean captures and its look record."""
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design="# Design\n\n## Overview\nNavy primary.\n")
    head = git(root, "rev-parse", "HEAD").strip()
    after = write_clean_browser(root, route="/account")
    write_look(root, head, after, design_doc=look.design_hash(root))
    return root


def test_the_pre_push_check_reads_each_record_file_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import gate_runner

    root = looked_branch(tmp_path, monkeypatch)
    files, reads = counted_records(root, monkeypatch)
    judged = judgements(monkeypatch)
    assert push_check(gate_runner, root, monkeypatch) == 0
    assert reads == dict.fromkeys(map(str, files), 1)
    assert judged and len(judged) == len(set(judged))


def complete_check(root: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    import gate_runner

    monkeypatch.setattr(gate_runner, "ROOT", root)
    monkeypatch.setattr("gate_config.load_groups", Mock(return_value=[]))
    for step in ("provision_tools", "judge_settings", "run_gates"):
        monkeypatch.setattr(gate_runner, step, Mock(return_value=False))
    assert gate_runner.check(base="main", plan_stage="Complete", verify_plan=False) == 0


def challenge_start(root: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    import challenge_host

    monkeypatch.setattr(challenge_host, "challenge", Mock(return_value=0))
    assert challenge_host.host_review(root, "main", None, (True, "", "")) == 0


def ship_status_command(root: Path, _monkeypatch: pytest.MonkeyPatch) -> None:
    import ship_status

    assert ship_status.status(root) == 0


def push_refusal(root: Path, _monkeypatch: pytest.MonkeyPatch) -> None:
    import ship_actions

    head = git(root, "rev-parse", "HEAD").strip()
    ship_actions.with_look_problem(root, head, "main", ValueError("no review"))


@pytest.mark.parametrize(
    "command", [complete_check, challenge_start, ship_status_command, push_refusal]
)
def test_each_command_that_checks_ui_evidence_reads_each_record_file_once(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    command: Callable[[Path, pytest.MonkeyPatch], None],
) -> None:
    root = looked_branch(tmp_path, monkeypatch)
    files, reads = counted_records(root, monkeypatch)
    command(root, monkeypatch)
    assert reads == dict.fromkeys(map(str, files), 1)


def test_a_ready_check_checks_each_carried_look_record_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_records

    fixture, _, _ = full_ship(tmp_path, monkeypatch)
    other_records(fixture.root)
    checked: list[str] = []
    real = look_records.carried_record

    def counted(
        root: Path,
        head: str,
        record: dict[str, object],
        evidence: Path | None = None,
        design_rev: str = "",
    ) -> dict[str, object] | None:
        checked.append(json.dumps(record["images"]))
        return real(root, head, record, evidence, design_rev)

    monkeypatch.setattr(look_records, "carried_record", counted)
    ready(fixture.root, fixture)
    assert checked and len(checked) == len(set(checked))


def test_a_commit_that_git_does_not_know_is_asked_once_in_a_check(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from project_files import keeping

    root = ui_repo(tmp_path)
    write_capture(root, "first", commit_id="f" * 40)
    write_capture(root, "second", commit_id="f" * 40)
    head = git(root, "rev-parse", "HEAD")
    records = [record for _, record in ui_proof.browser_record_files(root)]
    asked: list[list[str]] = []
    real_run = subprocess.run

    def spy(
        command: list[str], *, cwd: Path, capture_output: bool, text: bool, check: bool
    ) -> subprocess.CompletedProcess[str]:
        asked.append(command)
        return real_run(
            command, cwd=cwd, capture_output=capture_output, text=text, check=check
        )

    monkeypatch.setattr(subprocess, "run", spy)
    with keeping("records"):
        assert not any(capture_fresh.capture_current(root, r, head) for r in records)
    assert len(records) == 6
    assert [command[:2] for command in asked] == [["git", "diff"]]


def test_a_ready_check_reads_the_design_documents_of_a_commit_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, _, _ = full_ship(tmp_path, monkeypatch)
    other_records(fixture.root)
    asked: list[tuple[str, str]] = []
    body, known = look._design_body, look.known

    def counted_body(root: Path, name: str, revision: str) -> str:
        asked.append((name, revision))
        return body(root, name, revision)

    def counted_known(root: Path, commit: str) -> bool:
        asked.append(("commit", commit))
        return known(root, commit)

    monkeypatch.setattr(look, "_design_body", counted_body)
    monkeypatch.setattr(look, "known", counted_known)
    ready(fixture.root, fixture)
    assert asked and len(asked) == len(set(asked))


def test_a_ready_check_lists_the_capture_folder_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, _, _ = full_ship(tmp_path, monkeypatch)
    other_records(fixture.root)
    folder = fixture.root / ".hard-eng/browser"
    listed: list[str] = []
    real = Path.glob

    def counted(
        path: Path, pattern: str, *, case_sensitive: bool | None = None
    ) -> Iterator[Path]:
        if path == folder:
            listed.append(pattern)
        return real(path, pattern, case_sensitive=case_sensitive)

    monkeypatch.setattr(Path, "glob", counted)
    ready(fixture.root, fixture)
    assert listed == ["*.json"]


def test_a_merge_reads_each_record_file_once_for_its_two_ui_checks(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ship_actions
    import shipping
    import test_shipping
    from test_merged_ui_route import mark_merged

    plan = test_shipping._plan
    monkeypatch.setattr(test_shipping, "_plan", lambda target="PR": plan("Merge"))
    fixture, fake, _ = full_ship(tmp_path, monkeypatch)
    files, reads = counted_records(fixture.root, monkeypatch)
    sent: list[tuple[str, ...]] = []

    def gh(root: Path, *arguments: str) -> str:
        if arguments[:2] != ("pr", "merge"):
            return shipping.gh(root, *arguments)
        sent.append(arguments)
        mark_merged(
            monkeypatch, fake, fixture.head, fixture.head, str(fake.pulls[0]["body"])
        )
        return "Merged"

    monkeypatch.setattr(ship_actions, "gh", gh)
    url = test_shipping._PR_URL
    assert ship_actions.run(fixture.root, "PLAN.md", url, "merge", None, "rebase") == 0
    assert len(sent) == 1
    assert reads == dict.fromkeys(map(str, files), 1)


def test_look_prepare_reads_each_record_file_once_before_and_once_after_its_captures(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import browser
    from test_local_ui_proof import three_route_plans
    from test_look_prepare import fake_browser, fake_reviewer

    clear_ci(monkeypatch)
    root = three_route_plans(tmp_path / "work")
    write_clean_browser(root, route="/account")
    fake_reviewer(tmp_path, monkeypatch, 9)
    fake_browser(tmp_path, monkeypatch)
    _, reads = counted_records(root, monkeypatch)
    marks: list[dict[str, int]] = []

    def marked[T](run: Callable[..., T]) -> Callable[..., T]:
        def counted(*args: object) -> T:
            marks.append(dict(reads))
            value = run(*args)
            marks.append(dict(reads))
            return value

        return counted

    monkeypatch.setattr(browser, "capture", marked(browser.capture))
    monkeypatch.setattr(look, "run_first_reviewer", marked(look.run_first_reviewer))
    command = ["prepare", "--url", "http://127.0.0.1:9/", "--host", "claude"]
    assert look.look_main(root, [*command, "--route", "/c/[id]=/c/abc"]) == 0
    before, captured, asked = marks[0], marks[-3], marks[-2]
    assert set(before.values()) == {1}
    assert {asked[name] - captured.get(name, 0) for name in asked} == {1}
