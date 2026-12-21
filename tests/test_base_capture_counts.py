"""A clean capture at a commit of the branch counts as the capture of the base app when the update route holds."""

import json
import subprocess
from collections.abc import Callable
from pathlib import Path
from typing import cast
from unittest.mock import Mock, patch

import capture_fresh
import pytest
import ui_measure
from conftest import commit, git
from release_history import SOURCE_FILE
from test_capture_freshness import (
    WIDTHS,
    after_problem,
    captured_then,
    change,
    ui_repo,
    write_capture,
)
from test_format_only_ui import BASE_APP, FORMATTED_APP

TAKING = ".hooks/browser.py"
SETUP = ".hooks/tool_setup.py"
DEBT = "hard-eng.debt.json"
UPDATE = {
    TAKING: "x = 2\n",
}
SCREEN = {"src/App.tsx": "export const App = () => <p>New</p>\n"}
TOOL_SETTINGS = (
    ".gitleaks.toml",
    ".importlinter",
    ".pre-commit-config.yaml",
    ".dart-decimaterc.json",
    ".github/hard-eng.yml",
    ".github/mcp.json",
    ".agents/mcp_config.json",
    "fallow.json",
    "fallow.jsonc",
    ".fallowrc.json",
    ".fallowrc.jsonc",
    "fallow.toml",
    ".fallow.toml",
    "knip.json",
    "knip.jsonc",
)
PAGE_SETUP = (
    ".gitattributes",
    "tsconfig.json",
    "tsconfig.app.json",
    "package.json",
    "environments/staging.json",
    "scripts/local-stack.sh",
)


def head_of(root: Path) -> str:
    return git(root, "rev-parse", "HEAD").strip()


def at(root: Path, target: str) -> None:
    git(root, "switch", "-q", "--detach", target)


def save(root: Path, files: dict[str, str], message: str = "work") -> str:
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    commit(root, message)
    return head_of(root)


def update(root: Path, files: dict[str, str] | None = None) -> str:
    return save(root, files or UPDATE, "Update Hard Eng to 0123456789ab")


def take(
    root: Path,
    name: str,
    findings: dict[int, list[dict[str, object]]] | None = None,
    views: dict[int, dict[str, object]] | None = None,
    route: str = "/account",
    *,
    old_tool: bool = False,
    shared: str = "",
) -> None:
    """Capture each width of the checked-out commit with the real record writer; an old tool leaves the `engine` field out."""
    folder = root / ".hard-eng/browser"
    folder.mkdir(parents=True, exist_ok=True)
    for width in WIDTHS:
        image = folder / f"{name}-{width}.png"
        image.write_bytes(f"{shared or name}-{width}".encode())
        view = (views or {}).get(width)
        path = ui_measure.write_record(
            root,
            image,
            width,
            (findings or {}).get(width, []),
            route,
            measured={"view": view} if view else None,
        )
        if old_tool:
            data = json.loads(path.read_text())
            data.pop("engine", None)
            path.write_text(json.dumps(data))


def read(root: Path, name: str, width: int = WIDTHS[0]) -> dict[str, object]:
    return json.loads((root / f".hard-eng/browser/{name}-{width}.json").read_text())


def counts(root: Path, record: dict[str, object], base: str, head: str) -> bool:
    check = getattr(capture_fresh, "base_capture_counts", None)
    return bool(check and check(root, record, base, head))


def newest_update(root: Path, base: str, head: str) -> tuple[str, str]:
    found = getattr(capture_fresh, "update_commit", None)
    return found(root, base, head) if found else ("", "")


def update_branch(tmp_path: Path) -> tuple[Path, str, str, str]:
    """The base, the update commit (capture tool files and neutral files only), then one commit that changes a screen file."""
    root = ui_repo(tmp_path)
    base = head_of(root)
    first = update(root)
    return root, base, first, save(root, SCREEN)


def test_a_capture_at_the_update_commit_counts_as_a_base_capture(
    tmp_path: Path,
) -> None:
    root, base, first, head = update_branch(tmp_path)
    at(root, first)
    take(root, "after-base")
    at(root, head)
    record = read(root, "after-base")
    assert not capture_fresh.capture_current(root, record, base)
    assert counts(root, record, base, head)


@pytest.mark.parametrize(
    "name",
    [".hooks/ui_load_frames.py", ".hooks/ui_requests.py", ".hooks/ui_faults.py"],
)
def test_a_change_to_a_loading_file_voids_a_capture_until_the_next_one(
    tmp_path: Path, name: str
) -> None:
    root, _ = captured_then(tmp_path, {name: "x = 2\n"})
    problem = after_problem(root)
    assert problem is not None and name in problem
    write_capture(root)
    change(root, {"PLAN.md": "# neutral\n"})
    assert after_problem(root) is None
    change(root, {name: "x = 3\n"})
    problem = after_problem(root)
    assert problem is not None and name in problem


def test_a_capture_at_the_exact_base_of_a_repair_branch_still_counts(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = update(root)
    take(root, "after-base")
    head = save(root, SCREEN)
    assert counts(root, read(root, "after-base"), base, head)


def test_a_capture_at_a_commit_that_also_changed_a_screen_file_does_not_count(
    tmp_path: Path,
    release_revisions: tuple[str, str],
) -> None:
    root = ui_repo(tmp_path)
    old, new = release_revisions
    base = save(root, {SOURCE_FILE: revision_file(old)})
    both = update(root, {**UPDATE, **SCREEN, SOURCE_FILE: revision_file(new)})
    take(root, "after-base")
    head = change(root, {"src/api.ts": "export const api = 2;\n"})
    assert both != head
    assert "src/App.tsx" in capture_fresh.update_path_problem(root, base, both)
    assert not counts(root, read(root, "after-base"), base, head)


def test_a_copied_record_of_a_commit_with_a_screen_change_does_not_count(
    tmp_path: Path,
    release_revisions: tuple[str, str],
) -> None:
    root = ui_repo(tmp_path)
    base, first, head = screen_before_update(root, release_revisions)
    at(root, first)
    take(root, "after-base")
    record = {**read(root, "after-base"), "app_commit": base, "parent": base}
    assert not counts(root, record, base, head)
    assert "src/App.tsx" in capture_fresh.update_path_problem(root, base, first)


def screen_before_update(
    root: Path, revisions: tuple[str, str]
) -> tuple[str, str, str]:
    old, new = revisions
    base = save(root, {SOURCE_FILE: revision_file(old)})
    save(root, SCREEN)
    first = update(root, {**UPDATE, SOURCE_FILE: revision_file(new)})
    return base, first, change(root, {"PLAN.md": "# a\n"})


def test_a_screen_before_update_prevents_the_update_route(
    tmp_path: Path, release_revisions: tuple[str, str]
) -> None:
    root = ui_repo(tmp_path)
    base, first, head = screen_before_update(root, release_revisions)
    at(root, first)
    take(root, "after-base")
    at(root, head)
    assert not counts(root, read(root, "after-base"), base, head)
    assert "src/App.tsx" in newest_update(root, base, head)[1]


def merge_brings_the_tool_change(root: Path) -> tuple[str, str, str, bool]:
    base = head_of(root)
    main = git(root, "branch", "--show-current").strip()
    git(root, "switch", "-q", "-c", "side", base)
    save(root, UPDATE, "Update Hard Eng to 0123456789ab")
    git(root, "switch", "-q", main)
    save(root, {"PLAN.md": "# main\n"})
    git(root, "merge", "-q", "--no-ff", "-m", "merge", "side")
    merged = head_of(root)
    return base, merged, save(root, SCREEN), False


def a_rebase_onto_a_changed_screen(root: Path) -> tuple[str, str, str, bool]:
    old = head_of(root)
    branch = git(root, "branch", "--show-current")
    first = update(root)
    save(root, SCREEN)
    git(root, "switch", "-q", "-c", "moved", old)
    moved = save(root, {"src/api.ts": "export const api = 3;\n"})
    git(root, "rebase", "--onto", moved, old, branch)
    return moved, first, head_of(root), False


def off_the_line_of_the_head(root: Path) -> tuple[str, str, str, bool]:
    base = head_of(root)
    main = git(root, "branch", "--show-current").strip()
    git(root, "switch", "-q", "-c", "other", base)
    other = update(root)
    git(root, "switch", "-q", main)
    update(root, {TAKING: "x = 3\n"})
    return base, other, head_of(root), False


def a_neutral_commit_before_the_update(root: Path) -> tuple[str, str, str, bool]:
    base = head_of(root)
    save(root, {DEBT: "{}\n"})
    first = update(root)
    return base, first, save(root, SCREEN), True


def two_updates(root: Path) -> tuple[str, str, str, bool]:
    base = head_of(root)
    update(root)
    second = update(root, {TAKING: "x = 3\n"})
    return base, second, save(root, SCREEN), True


@pytest.mark.parametrize(
    "build",
    [
        merge_brings_the_tool_change,
        a_rebase_onto_a_changed_screen,
        off_the_line_of_the_head,
        a_neutral_commit_before_the_update,
        two_updates,
    ],
)
def test_the_history_near_misses_of_rules_1_and_2(
    tmp_path: Path, build: Callable[[Path], tuple[str, str, str, bool]]
) -> None:
    root = ui_repo(tmp_path)
    base, taken, head, expected = build(root)
    at(root, taken)
    take(root, "after-base")
    at(root, head)
    assert counts(root, read(root, "after-base"), base, head) is expected


def test_a_dirty_record_does_not_count(tmp_path: Path) -> None:
    root, base, first, head = update_branch(tmp_path)
    at(root, first)
    take(root, "after-base")
    at(root, head)
    assert not counts(root, {**read(root, "after-base"), "dirty": True}, base, head)


@pytest.mark.parametrize(
    ("tool", "name"),
    [
        (TAKING, "content/terms.md"),
        (TAKING, "src/theme.test.css"),
        (SETUP, "content/terms.md"),
    ],
)
def test_project_content_is_not_an_update_path(
    tmp_path: Path, release_revisions: tuple[str, str], tool: str, name: str
) -> None:
    root = ui_repo(tmp_path)
    old, new = release_revisions
    base = save(root, {SOURCE_FILE: revision_file(old)})
    head = update(
        root,
        {tool: "x = 2\n", name: "changed content\n", SOURCE_FILE: revision_file(new)},
    )
    take(root, "after-base")
    assert not counts(root, read(root, "after-base"), base, head)
    assert (
        f"{name} is neither installed by the update nor format-only"
        in newest_update(root, base, head)[1]
    )


def test_a_base_without_a_source_file_keeps_the_base_capture_steps(
    tmp_path: Path, release_revisions: tuple[str, str]
) -> None:
    from ui_regress import old_finder

    root = ui_repo(tmp_path)
    assert not (root / SOURCE_FILE).exists()
    base = head_of(root)
    update(root, {**UPDATE, SOURCE_FILE: revision_file(release_revisions[1])})
    head = save(root, SCREEN)
    take(root, "after", {390: [{"rule": "type-scale", "count": 9}]})
    why = old_finder(root, root, lambda: base, head)(read(root, "after")) or ""
    assert why == (
        "The base records no Hard Eng revision, so no update route exists. "
        "fix the screen and capture it again. When the base has the same findings, "
        "take its capture so they count as old: Commit your work, check out the base "
        f"with `git switch --detach {base[:12]}`, serve it with the same data and signed-in role, "
        "run `python3 .hooks/hard-eng.py browser capture '<url>/account' --session <fresh-name> --name after-base`, "
        "with `--state <file>` when the page needs a sign-in, then switch back to the branch and serve it again. "
        "If the base's Hard Eng is older than the branch's, rebase the branch on the base branch first"
    )


@pytest.mark.parametrize("missing", ["revisions", "trees"])
def test_unreadable_release_gives_a_retry_step(
    tmp_path: Path, release_revisions: tuple[str, str], missing: str
) -> None:
    from ui_regress import old_finder

    root = ui_repo(tmp_path)
    old, new = release_revisions
    base = save(root, {SOURCE_FILE: revision_file(old)})
    first = update(
        root, {**UPDATE, SOURCE_FILE: revision_file(new if missing == "trees" else "")}
    )
    head = save(root, SCREEN)
    take(root, "after", {390: [{"rule": "type-scale", "count": 9}]})
    failed = subprocess.CalledProcessError(
        128, ["git", "checkout", "--quiet", "--detach", new]
    )
    with patch("update.shared_sources", side_effect=failed):
        why = old_finder(root, root, lambda: base, head)(read(root, "after")) or ""
    assert first[:12] in why and missing in why
    assert "first commit" not in why and "run the check again" in why
    assert ("network" if missing == "trees" else SOURCE_FILE) in why
    at(root, first)
    if missing == "revisions":
        first = save(root, {SOURCE_FILE: revision_file(new)})
    assert newest_update(root, base, first) == (first, "")


def test_a_setup_edit_is_named_without_calling_it_a_screen_file(
    tmp_path: Path, release_revisions: tuple[str, str]
) -> None:
    root = ui_repo(tmp_path)
    old, new = release_revisions
    base = save(root, {SOURCE_FILE: revision_file(old)})
    first = update(
        root, {**UPDATE, SOURCE_FILE: revision_file(new), ".gitignore": "extra\n"}
    )
    found, reason = newest_update(root, base, first)
    assert not found and ".gitignore" in reason
    assert "screen file" not in reason and "release" in reason


def test_advice_can_use_an_update_before_a_merge(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    base = head_of(root)
    first = update(root, {TAKING: "x = 2\n"})
    branch = git(root, "branch", "--show-current").strip()
    git(root, "switch", "-q", "-c", "side", base)
    save(root, SCREEN)
    git(root, "switch", "-q", branch)
    git(root, "merge", "-q", "--no-ff", "side")
    assert newest_update(root, base, head_of(root)) == (first, "")


def browser_setup() -> str:
    import tool_setup

    return Path(tool_setup.__file__).read_text()


def test_advice_can_use_an_update_before_a_later_setup_edit(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    setup = browser_setup()
    base = save(root, {SETUP: setup})
    first = update(root, {TAKING: "x = 2\n"})
    save(root, SCREEN)
    head = save(root, {SETUP: setup + "\n"})
    assert newest_update(root, base, head) == (first, "")


def test_advice_names_the_tool_edit_after_the_app_change(
    tmp_path: Path, release_revisions: tuple[str, str]
) -> None:
    root = ui_repo(tmp_path)
    old, new = release_revisions
    base = save(root, {SOURCE_FILE: revision_file(old)})
    update(root, {**UPDATE, SOURCE_FILE: revision_file(new)})
    save(root, SCREEN)
    later_tool = ".hooks/ui_measure.py"
    head = save(root, {later_tool: "x = 3\n"})
    found, reason = newest_update(root, base, head)
    assert not found and later_tool in reason and head[:12] in reason
    assert "src/App.tsx" in reason


def test_a_later_tool_change_refuses_the_capture_at_the_first_commit(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = head_of(root)
    first = update(root)
    second = update(root, {TAKING: "x = 3\n"})
    head = save(root, SCREEN)
    at(root, first)
    take(root, "after-base")
    at(root, head)
    assert not counts(root, read(root, "after-base"), base, head)
    assert newest_update(root, base, head) == (second, "")


def test_changed_engine_pins_refuse_the_capture_and_name_the_newer_commit(
    tmp_path: Path,
) -> None:
    from ui_regress import old_finder

    root = ui_repo(tmp_path)
    base = head_of(root)
    first = update(root, {**UPDATE, SETUP: browser_setup()})
    second = save(root, {SETUP: browser_setup() + "\n"})
    head = save(root, SCREEN)
    at(root, first)
    take(root, "after-base")
    at(root, head)
    record = read(root, "after-base")
    assert counts(root, record, base, head)
    engine = cast(dict[str, object], record["engine"])
    assert not counts(
        root, {**record, "engine": {**engine, "shell": "old"}}, base, head
    )
    without = {key: value for key, value in record.items() if key != "engine"}
    assert not counts(root, without, base, head)
    take(root, "after", {390: [{"rule": "type-scale", "count": 9}]})
    (root / ".hard-eng/browser/after-base-390.json").write_text(json.dumps(without))
    found = old_finder(root, root, lambda: base, head)(read(root, "after")) or ""
    assert f"git switch --detach {second[:12]}" in found and "rebase" not in found


def test_a_capture_at_the_update_commit_never_stands_for_the_head(
    tmp_path: Path,
) -> None:
    root, _, first, head = update_branch(tmp_path)
    at(root, first)
    take(root, "after-base")
    at(root, head)
    assert not capture_fresh.capture_current(root, read(root, "after-base"), head)


def local_releases(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> tuple[str, str]:
    from agent_hooks import CODEX_RULES_FILE
    from conftest import init

    source = tmp_path / "release"
    init(source)
    old = save(source, {".agents/skills/sample/SKILL.md": "# Sample\n"})
    new = save(
        source, {".hooks/release_hook.py": "x = 2\n", ".agents/models.json": "{}\n"}
    )

    def sources(revision: str, previous: str) -> tuple[Path, Path]:
        assert (revision, previous) == (new, old)
        for name, commit_id in (("earlier", previous), ("later", revision)):
            target = tmp_path / name
            if not target.exists():
                git(source, "worktree", "add", "--detach", str(target), commit_id)
        return tmp_path / "later", tmp_path / "earlier"

    monkeypatch.setattr("update.shared_sources", sources)
    monkeypatch.setattr("update.verified_revision", Mock(return_value=True))
    planned = {
        SOURCE_FILE: revision_file(new),
        CODEX_RULES_FILE: "content\n",
        ".agents/models.json": "{}\n",
    }
    monkeypatch.setattr("ci_setup.base_plan", Mock(return_value=(planned, {})))
    return old, new


release_revisions = pytest.fixture(local_releases)


def revision_file(revision: str) -> str:
    return json.dumps({"revision": revision}) + "\n"


def update_with_formatted_files(
    tmp_path: Path, revisions: tuple[str, str], *, changed: bool
) -> tuple[Path, str, str]:
    from tool_setup import package_spec, provision_batch

    root = ui_repo(tmp_path)
    old, new = revisions
    configs = json.loads((root / "hard-eng.gates.json").read_text())
    configs["shared"] = []
    configs["packages"] = [
        {"path": ".", "checks": [{"name": "format", "command": ["biome", "ci", "src"]}]}
    ]
    union = BASE_APP.partition("export")[0] + "export type { Tone };\n"
    files = {f"src/page{index}.tsx": BASE_APP for index in range(3)} | {
        f"src/tone{index}.ts": union for index in range(3)
    }
    base = save(
        root,
        {
            **files,
            SOURCE_FILE: revision_file(old),
            "biome.json": "{}\n",
            "hard-eng.gates.json": json.dumps(configs),
        },
    )
    provision_batch([package_spec("biome")], 30, offline=True)
    subprocess.run(
        ["biome", "format", "--write", "--", *files],
        cwd=root,
        capture_output=True,
        check=True,
    )
    assert (root / "src/page0.tsx").read_text() == FORMATTED_APP
    assert (
        (root / "src/tone0.ts").read_text().startswith('type Tone = "calm" | "loud";')
    )
    extra = (
        {"src/page0.tsx": FORMATTED_APP.replace("Old {tone}", "New {tone}")}
        if changed
        else {}
    )
    head = update(
        root,
        {**extra, TAKING: "x = 2\n", DEBT: "{}\n", SOURCE_FILE: revision_file(new)},
    )
    return root, base, head


def test_an_update_commit_of_the_real_installed_shape_counts(
    tmp_path: Path, release_revisions: tuple[str, str]
) -> None:
    root, base, head = update_with_formatted_files(
        tmp_path, release_revisions, changed=False
    )
    take(root, "after-base")
    assert counts(root, read(root, "after-base"), base, head)


def test_the_real_shape_with_one_real_change_does_not_count(
    tmp_path: Path, release_revisions: tuple[str, str]
) -> None:
    root, base, head = update_with_formatted_files(
        tmp_path, release_revisions, changed=True
    )
    take(root, "after-base")
    assert not counts(root, read(root, "after-base"), base, head)
    assert "src/page0.tsx" in newest_update(root, base, head)[1]


@pytest.mark.parametrize("listed", [True, False])
def test_an_update_counts_only_paths_listed_in_the_release(
    tmp_path: Path, release_revisions: tuple[str, str], listed: bool
) -> None:
    from agent_hooks import CODEX_RULES_FILE

    root = ui_repo(tmp_path)
    old, new = release_revisions
    base = save(root, {SOURCE_FILE: revision_file(old)})
    name = CODEX_RULES_FILE if listed else ".hooks/app_content.py"
    head = update(
        root, {TAKING: "x = 2\n", SOURCE_FILE: revision_file(new), name: "content\n"}
    )
    take(root, "after-base")
    assert counts(root, read(root, "after-base"), base, head) is listed
    if not listed:
        assert name in newest_update(root, base, head)[1]


@pytest.mark.parametrize("listed", [True, False])
def test_only_the_scaffold_lists_the_model_settings(
    tmp_path: Path,
    release_revisions: tuple[str, str],
    listed: bool,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = ui_repo(tmp_path)
    old, new = release_revisions
    base = save(root, {SOURCE_FILE: revision_file(old)})
    head = update(
        root, {**UPDATE, SOURCE_FILE: revision_file(new), ".agents/models.json": "{}\n"}
    )
    take(root, "after-base")
    if not listed:
        monkeypatch.setattr("update.scaffold_files", Mock(return_value=set()))
    assert counts(root, read(root, "after-base"), base, head) is listed


def test_only_the_release_content_counts_at_an_installed_path(
    tmp_path: Path, release_revisions: tuple[str, str]
) -> None:
    root = ui_repo(tmp_path)
    old, new = release_revisions
    base = save(root, {SOURCE_FILE: revision_file(old)})
    name = ".agents/models.json"
    first = update(root, {**UPDATE, SOURCE_FILE: revision_file(new), name: "edited\n"})
    take(root, "edited")
    head = save(root, {name: "{}\n"})
    assert not counts(root, read(root, "edited"), base, head)
    take(root, "installed")
    assert counts(root, read(root, "installed"), base, head)
    assert name in newest_update(root, base, first)[1]


def test_only_the_setup_edit_at_the_capture_commit_counts(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_scaffold_replay import start_script_update

    source, root, _ = release
    path = source / TAKING
    path.write_text(path.read_text() + "\n")
    root, base, changed = start_script_update(release, monkeypatch)
    name = "scripts/local-stack.sh"
    assert name in changed
    first = head_of(root)
    head = save(root, {name: "echo changed\n"})
    assert newest_update(root, base, head) == (first, "")
    assert not counts(root, {"commit": head, "dirty": False}, base, head)


@pytest.mark.parametrize("name", TOOL_SETTINGS + PAGE_SETUP)
def test_a_setup_file_that_can_change_a_page_refuses_the_carried_capture(
    tmp_path: Path, name: str
) -> None:
    root, _ = captured_then(tmp_path, {name: "changed\n"})
    problem = after_problem(root)
    assert problem is not None and name in problem


def test_a_head_capture_counts_when_the_diff_only_has_update_paths(
    tmp_path: Path,
) -> None:
    from ui_regress import old_finder

    root = ui_repo(tmp_path)
    base = head_of(root)
    head = update(root, {**UPDATE, DEBT: "{}\n"})
    take(root, "after", {390: [{"rule": "type-scale", "count": 9}]})
    record = read(root, "after")
    assert counts(root, record, base, head)
    finder = old_finder(root, root, lambda: base, head)
    assert finder(record) is not None
    take(root, "after-base", {390: [{"rule": "type-scale", "count": 9}]})
    assert finder(record) is None


@pytest.mark.parametrize("nearer", ["none", "old_engine", "app", "app_then_tool"])
def test_exact_base_screen_comparison_skips_release_and_formatter(
    tmp_path: Path, release_revisions: tuple[str, str], nearer: str
) -> None:
    import ci_setup
    import local_ui_proof
    import ui_regress
    import update as updater
    from test_ui_regress_app_commit import OLD, WHOLE, every

    root = ui_repo(tmp_path)
    old, new = release_revisions
    base = save(root, {SOURCE_FILE: revision_file(old)})
    take(root, "after-base", OLD, every(WHOLE))
    update(root, {**UPDATE, SOURCE_FILE: revision_file(new)})
    if nearer == "old_engine":
        take(root, "update", OLD, every(WHOLE), old_tool=True)
        save(root, {SETUP: "x = 3\n"})
    if nearer.startswith("app"):
        save(root, {"src/App.tsx": "export const App = () => <p>Draft</p>\n"})
        if nearer == "app_then_tool":
            update(root, {TAKING: "x = 4\n"})
        take(root, "draft", OLD, every(WHOLE))
    head = save(root, SCREEN)
    take(root, "after", OLD, every(WHOLE))
    with (
        patch("ci_setup.base_plan", wraps=ci_setup.base_plan) as plan,
        patch.object(updater, "shared_sources", wraps=updater.shared_sources) as fetch,
        patch.object(
            local_ui_proof, "format_only_names", wraps=local_ui_proof.format_only_names
        ) as fmt,
    ):
        assert (
            ui_regress.regress_problem(
                root, root, [(["after"], [])], {}, lambda: base, head
            )
            is None
        )
    assert (fetch.call_count, fmt.call_count, plan.call_count) == (0, 0, 0)
