"""The base-capture refusals and readers use a clean capture at the update commit of the branch, through the pre-push proof."""

import json
import os
import re
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

import capture_fresh
import local_ui_proof
import look
import pytest
import ui_proof
import ui_regress
import ui_unchanged
from conftest import git
from gate_config import SOURCE_FILE
from test_base_capture_counts import (
    SCREEN,
    TAKING,
    UPDATE,
    at,
    browser_setup,
    counts,
    head_of,
    local_releases,
    read,
    revision_file,
    save,
    take,
    update,
)
from test_browser import page, session
from test_capture_freshness import WIDTHS, ui_repo
from test_local_ui_proof import DESIGN, clear_ci, web_change_repo
from test_ui_quality import REAL_UX, UNCHANGED_UX, write_look
from test_ui_regress import CUT, WHOLE

LONG: dict[str, object] = {
    "rule": "long-line",
    "at": "Terms text",
    "chars": 96,
    "measure": 80,
}
SCALE: dict[str, object] = {
    "rule": "type-scale",
    "count": 9,
    "sizes": [10, 11, 12, 13, 14, 15, 16, 18, 20],
}
FRAME: dict[str, object] = {"rule": "frame-moved", "at": "Header frame"}
OLD = {390: [LONG], 768: [LONG], 1280: [SCALE]}
FILES = {TAKING: "x = 2\n"}


def every(view: dict[str, object]) -> dict[int, dict[str, object]]:
    return {width: view for width in WIDTHS}


def proof(root: Path) -> str:
    try:
        local_ui_proof.validate_local_ui_proof(root, "origin/main")
    except ValueError as error:
        return str(error)
    return ""


def branch(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    files: dict[str, str] = FILES,
    *,
    old_base: bool = True,
    ux: str = REAL_UX,
) -> tuple[Path, str, str, str]:
    """A web change whose first commit is the Hard Eng update, with the base's own old-tool captures: no view facts and no `engine` field."""
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, ux=ux, design=DESIGN)
    work, base = head_of(root), git(root, "rev-parse", "origin/main").strip()
    branch_name = git(root, "branch", "--show-current")
    git(root, "reset", "-q", "--hard", base)
    first = update(root, files)
    git(root, "cherry-pick", work)
    head = head_of(root)
    if old_base:
        at(root, base)
        take(root, "after-base", {}, old_tool=True)
        git(root, "switch", "-q", branch_name)
    return root, base, first, head


def look_at(root: Path, head: str) -> None:
    write_look(root, head, b"after-390", design_doc=look.design_hash(root))


def refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, str, str, str, str]:
    root, base, first, head = branch(tmp_path, monkeypatch)
    take(root, "after", OLD, every(WHOLE))
    look_at(root, head)
    return root, base, first, head, proof(root)


def old_finder_of(root: Path, base: str, head: str) -> list[str | None]:
    found = ui_regress.old_finder(root, root, lambda: base, head)
    return [found(read(root, "after", width)) for width in WIDTHS]


def capture_at(
    root: Path,
    commit: str,
    head: str,
    findings: dict[int, list[dict[str, object]]],
    views: dict[int, dict[str, object]] | None = None,
) -> None:
    at(root, commit)
    take(root, "after-base", findings, views)
    at(root, head)


def test_the_pre_push_proof_is_refused_then_passes_with_captures_at_the_update_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _, first, head, text = refused(tmp_path, monkeypatch)
    assert f"`git switch --detach {first[:12]}`" in text
    capture_at(root, first, head, findings=OLD, views=every(WHOLE))
    assert proof(root) == ""


def test_a_finding_the_capture_at_the_update_commit_lacks_still_blocks(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _, first, head, _ = refused(tmp_path, monkeypatch)
    capture_at(
        root, first, head, findings={390: [LONG], 1280: [SCALE]}, views=every(WHOLE)
    )
    found = proof(root)
    assert "fix the screen" in found and "git switch --detach" not in found


def test_the_latest_base_record_alone_decides_whether_findings_are_old(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, base, first, head = branch(tmp_path, monkeypatch, old_base=False)
    at(root, first)
    take(root, "update", {}, every(WHOLE))
    capture_at(root, base, head, {1280: [{**SCALE, "count": 8}]}, every(WHOLE))
    take(root, "after", {1280: [SCALE]}, every(WHOLE))
    look_at(root, head)
    assert "fix the screen" in proof(root)


def test_a_later_markdown_capture_does_not_outrank_the_named_base(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = head_of(root)
    take(root, "after-base", {}, every(WHOLE))
    save(root, {"content/terms.md": "Much longer terms that push the page\n"})
    take(root, "terms", {}, every(CUT))
    head = save(root, SCREEN)
    take(root, "after", {}, every(CUT))
    found = ui_regress.regress_problem(
        root, root, [(["after"], [])], {}, lambda: base, head
    )
    assert found and "makes a changed screen worse" in found


def test_only_the_nearest_of_two_update_captures_decides(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    base = head_of(root)
    update(root)
    take(root, "after-base", OLD, every(WHOLE))
    update(root, {".hooks/tool_setup.py": browser_setup()})
    take(root, "updated", {}, every(WHOLE))
    head = save(root, SCREEN)
    take(root, "after", OLD, every(WHOLE))
    assert all(
        "fix the screen" in (line or "") for line in old_finder_of(root, base, head)
    )


@pytest.mark.parametrize("at_update", [False, True])
def test_old_findings_use_a_clean_commit_only_for_ordinary_captures(
    tmp_path: Path, at_update: bool
) -> None:
    root = ui_repo(tmp_path)
    base = head_of(root)
    if at_update:
        update(root)
    take(root, "after-base", OLD)
    head = save(root, SCREEN)
    take(root, "after", OLD)
    path = root / ".hard-eng/browser/after-base-390.json"
    record = read(root, "after-base")
    del record["dirty"]
    path.write_text(json.dumps(record))
    first, *others = old_finder_of(root, base, head)
    assert others == [None, None]
    if at_update:
        assert first and "fix the screen" in first
    else:
        assert first is None
    for width in (768, 1280):
        (root / f".hard-eng/browser/after-base-{width}.json").unlink()
    assert all(old_finder_of(root, base, head))


def test_a_later_markdown_capture_cannot_clear_old_findings(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    base = head_of(root)
    save(root, {"content/terms.md": "Longer terms\n"})
    take(root, "after-base", OLD, every(WHOLE))
    head = save(root, SCREEN)
    take(root, "after", OLD, every(WHOLE))
    assert (
        ui_regress.regress_problem(
            root, root, [(["after"], [])], {}, lambda: base, head
        )
        is None
    )
    assert all(
        "check out the base" in (why or "") for why in old_finder_of(root, base, head)
    )


def test_the_unchanged_pair_requires_two_records(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    base = head_of(root)
    head = update(root)
    take(root, "after")
    pair = UNCHANGED_UX.replace("before-390", "after-390")
    assert ui_unchanged.unchanged_problem(root, pair, head, base) is not None


def test_a_plain_update_record_does_not_displace_a_matching_position(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = head_of(root)
    findings = {390: [{**LONG, "element_path": "main > p"}]}
    take(root, "after-base", findings)
    update(root)
    take(root, "update")
    head = save(root, SCREEN)
    take(root, "after", findings)
    for name in ("after-base", "after"):
        path = root / f".hard-eng/browser/{name}-390.json"
        path.write_text(json.dumps({**read(root, name), "manual_start": "/account"}))
    assert old_finder_of(root, base, head)[0] is None


def test_positional_refusal_gives_the_update_step_first(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _, first, head = branch(tmp_path, monkeypatch)
    finding = {**LONG, "element_path": "html > body:nth-child(2) > p:nth-child(1)"}
    take(root, "after", {390: [finding]}, every(WHOLE))
    look_at(root, head)
    found = proof(root)
    command = f"git switch --detach {first[:12]}"
    assert command in found
    assert "fix the screen" in found and found.index(command) < found.index(
        "fix the screen"
    )


def test_a_page_made_worse_after_the_update_commit_still_blocks(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _, first, head = branch(tmp_path, monkeypatch)
    take(root, "after", OLD, {**every(WHOLE), 1280: CUT})
    look_at(root, head)
    capture_at(root, first, head, findings=OLD, views=every(WHOLE))
    found = proof(root)
    assert "IMG at 1280 px" in found and "whole at the base" in found


def test_the_refusal_names_the_update_commit_and_prints_no_rebase_advice(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _, _, first, _, text = refused(tmp_path, monkeypatch)
    assert first[:12] in text and "update commit" in text
    assert "rebase" not in text and "<that commit>" not in text


@pytest.mark.parametrize("old_base", [True, False])
def test_missing_screen_evidence_does_not_tell_the_user_to_fix_a_finding(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, old_base: bool
) -> None:
    root, base, first, head = branch(tmp_path, monkeypatch, old_base=old_base)
    take(root, "after", OLD, every(WHOLE))
    found = ui_regress.regress_problem(
        root, root, [(["after"], [])], {}, lambda: base, head
    )
    assert found and ("has no view facts" if old_base else "has no capture") in found
    assert first[:12] in found
    assert "fix the screen" not in found


@pytest.mark.parametrize("old_base", [True, False])
def test_an_old_base_record_gets_the_update_refusal_before_fix_the_screen(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, old_base: bool
) -> None:
    root, base, first, head = branch(tmp_path, monkeypatch, old_base=old_base)
    take(root, "after", OLD)
    found = old_finder_of(root, base, head)[0]
    assert found is not None and "fix the screen" in found
    assert found.index("git switch --detach") < found.index("fix the screen")
    assert f"`git switch --detach {first[:12]}`" in found and "rebase" not in found


def test_a_screen_file_in_the_update_commit_is_named_as_the_reason(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    old, new = local_releases(tmp_path, monkeypatch)
    root = ui_repo(tmp_path)
    base = save(root, {SOURCE_FILE: revision_file(old)})
    first = update(
        root,
        {
            **FILES,
            SOURCE_FILE: revision_file(new),
            "src/theme.ts": "export const gap = 8;\n",
        },
    )
    head = save(root, SCREEN)
    take(root, "after", OLD)
    found = ui_proof.measured_problem(root, head, [b"after-390"], point=base)
    assert found is not None
    assert "src/theme.ts" in found and first[:12] in found and "first commit" in found
    assert "neither installed by the update nor format-only" in found
    assert "git switch --detach" not in found and "rebase" not in found


def test_without_a_tool_change_the_refusal_is_the_text_of_today(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = {".hooks/look.py": "x = 2\n"}
    root, base, _, head = branch(tmp_path, monkeypatch, files, old_base=False)
    take(root, "after", OLD)
    found = old_finder_of(root, base, head)[0]
    assert found is not None
    assert "rebase the branch on the base branch first" in found
    assert "update commit" not in found


BROWSER = "python3 .hooks/hard-eng.py browser capture"


def browser_branch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, ux: str = REAL_UX
) -> tuple[Path, str, str, str]:
    hooks = Path(capture_fresh.__file__).parent
    files = {TAKING: (hooks / "browser.py").read_text() + "\n"}
    result = branch(tmp_path, monkeypatch, files, old_base=ux == REAL_UX, ux=ux)
    root = result[0]
    (root / ".git/info/exclude").write_text(
        ".hard-eng/\n.hooks/hard-eng.py\n.hooks/__pycache__/\n"
    )
    shutil.copyfile(hooks / "hard-eng.py", root / ".hooks/hard-eng.py")
    (tmp_path / "pages/account").mkdir()
    page(
        tmp_path,
        "account/index.html",
        "<main><h1>Account</h1><p>Account details.</p></main>",
    )
    return result


def run_printed(root: Path, command: str, site: str, *, absent: bool = False) -> None:
    env = {
        **os.environ,
        "PYTHONPATH": str(Path(capture_fresh.__file__).parent),
        "PATH": f"{Path(sys.executable).parent}{os.pathsep}{os.environ['PATH']}",
    }
    args = shlex.split(
        command.replace("<url>", site).replace("<fresh-name>", session())
    )
    done = subprocess.run(
        args, cwd=root, env=env, capture_output=True, text=True, check=False
    )
    assert done.returncode == int(absent), done.stdout + done.stderr
    if absent:
        assert "finds no element" in done.stderr


def follow_capture_steps(
    root: Path, site: str, first: str, name: str, *, selector: str = ""
) -> None:
    branch_name = git(root, "branch", "--show-current")
    assert branch_name
    commands = [
        item
        for item in re.findall(r"`([^`]+)`", proof(root))
        if item.startswith(("git switch", f"{BROWSER} <url>", f"{BROWSER} '<url>"))
    ]
    assert len(commands) == 3 and commands[0] == f"git switch --detach {first[:12]}"
    assert f"--name {name}" in commands[1]
    for command in commands:
        run_printed(root, command.replace("<selector>", selector), site)
    assert git(root, "branch", "--show-current") == branch_name


@pytest.mark.usefixtures("browser")
def test_the_printed_steps_take_a_capture_that_counts(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, site: str
) -> None:
    root, base, first, head = browser_branch(tmp_path, monkeypatch)
    take(root, "after", OLD, every(WHOLE))
    look_at(root, head)
    follow_capture_steps(root, site, first, "after-base")
    assert head_of(root) == head and counts(root, read(root, "after-base"), base, head)


@pytest.mark.usefixtures("browser")
def test_the_missing_before_steps_finish_the_unchanged_proof(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, site: str
) -> None:
    root, _, first, head = browser_branch(tmp_path, monkeypatch, UNCHANGED_UX)
    run_printed(
        root, f"{BROWSER} <url>/account/ --session <fresh-name> --name after", site
    )
    follow_capture_steps(root, site, first, "before")
    assert head_of(root) == head
    assert proof(root) == ""


@pytest.mark.usefixtures("browser")
def test_the_before_steps_repeat_the_after_review_rings(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, site: str
) -> None:
    root, _, first, head = browser_branch(tmp_path, monkeypatch, UNCHANGED_UX)
    page(tmp_path, "account/index.html", "<main><h1 id=summary>Account</h1></main>")
    run_printed(
        root,
        f"{BROWSER} <url>/account/ --session <fresh-name> --name after --ring '#summary'",
        site,
    )
    assert read(root, "after")["ring_boxes"]
    follow_capture_steps(root, site, first, "before", selector="#summary")
    assert head_of(root) == head
    assert proof(root) == ""


def measure_opening(root: Path, site: str, width: int, command: str) -> None:
    from test_browser import plain_step

    name = session()
    try:
        plain_step(root, name, "set", "viewport", str(width), "900")
        plain_step(root, name, "open", f"{site}/account/?tab=summary")
        run_printed(root, command.replace("<name>", name), site)
    finally:
        plain_step(root, name, "close")


@pytest.mark.usefixtures("browser")
def test_the_before_steps_repeat_a_manual_opening_at_each_width(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, site: str
) -> None:
    root, _, first, head = browser_branch(tmp_path, monkeypatch, UNCHANGED_UX)
    page(
        tmp_path,
        "account/index.html",
        "<style>.card{border:1px solid #ccc;border-radius:12px;padding:16px}</style>"
        "<script>history.replaceState(null,'','/account/')</script>"
        "<section class=card><h2>Account</h2><div class=card><h3>Details</h3></div></section>",
    )
    measure = "python3 .hooks/hard-eng.py browser measure --session <name> --name"
    for width in WIDTHS:
        measure_opening(root, site, width, f"{measure} after")
        after = read(root, "after", width)
        assert after["manual_start"] == "/account/?tab=summary"
        findings = after["findings"]
        assert isinstance(findings, list) and any(
            item.get("element_path") for item in findings
        )
    refusal = proof(root)
    commands = [
        item
        for item in re.findall(r"`([^`]+)`", refusal)
        if item.startswith(("git switch", "python3 .hooks/hard-eng.py browser"))
    ]
    assert len(commands) == 6 * len(WIDTHS), refusal
    for index, width in enumerate(WIDTHS):
        block = commands[6 * index : 6 * index + 6]
        assert block[0] == f"git switch --detach {first[:12]}"
        assert block[-1] == "git switch -"
        assert block[1].endswith(f"set viewport {width} 900")
        assert block[2].endswith("open '<url>/account/?tab=summary'")
        assert block[3] == f"{measure.replace('<name>', '<fresh-name>')} before"
        name = session()
        for command in block:
            run_printed(root, command.replace("<fresh-name>", name), site)
    assert head_of(root) == head
    assert proof(root) == ""


def test_a_frame_rule_finding_is_old_through_the_capture_at_the_update_commit(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = head_of(root)
    first = update(root, UPDATE)
    head = save(root, {"src/App.tsx": "export const App = () => <p>New</p>;\n"})
    capture_at(root, first, head, findings={390: [FRAME]})
    take(root, "after", {390: [FRAME]})
    found = ui_proof.measured_problem(root, head, [b"after-390"], point=base)
    assert found is None


def test_an_unchanged_screen_takes_a_before_capture_at_the_update_commit(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = head_of(root)
    first = update(root, UPDATE)
    head = save(root, {"src/App.tsx": "export const App = () => <p>New</p>;\n"})
    at(root, first)
    take(root, "before", shared="same")
    at(root, head)
    take(root, "after", shared="same")
    assert ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base) is None
    assert capture_fresh.capture_current(root, read(root, "after"), head)


@pytest.mark.parametrize("after_image", ["same", "different"])
def test_unchanged_cover_rule_refusal_names_the_update_and_before_capture(
    tmp_path: Path, after_image: str
) -> None:
    root = ui_repo(tmp_path)
    base = head_of(root)
    take(root, "before", old_tool=True, shared="same")
    first = update(root)
    head = save(root, {"src/App.tsx": "export const App = () => <p>New</p>;\n"})
    view = {**WHOLE, "coverRule": "current"}
    take(
        root,
        "after",
        {390: [{"rule": "covered-text"}]},
        every(view),
        shared=after_image,
    )
    found = ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base) or ""
    assert found.count(f"git switch --detach {first[:12]}") == 1
    assert found.count("--name before") == 1
    assert "rebase" not in found


def test_a_carried_head_is_checked_against_the_actual_rebased_history(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = head_of(root)
    work = git(root, "branch", "--show-current").strip()
    update(root)
    take(root, "after-base", {390: [SCALE]})
    save(root, {"src/App.tsx": "export const App = () => <p>New</p>;\n"})
    take(root, "after", {390: [SCALE]})
    git(root, "switch", "-q", "-c", "moved", base)
    moved = save(root, {"PLAN.md": "# New target\n"})
    git(root, "rebase", "--onto", moved, base, work)
    assert capture_fresh.capture_current(root, read(root, "after"), head_of(root))
    assert old_finder_of(root, base, head_of(root))[0] is not None


def test_recovery_finds_the_update_on_the_second_parent(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, base, first, work = branch(tmp_path, monkeypatch, old_base=False)
    git(root, "switch", "-q", "-c", "plan", base)
    save(root, {"features/a/PLAN.md": "# Plan\n"})
    git(root, "merge", "-q", "--no-ff", "-m", "merge update", first)
    git(root, "cherry-pick", work)
    head = head_of(root)
    take(root, "after", OLD, every(WHOLE))
    look_at(root, head)
    refusal = proof(root)
    capture_at(root, first, head, OLD, every(WHOLE))
    assert f"git switch --detach {first[:12]}" in refusal
    assert proof(root) == ""


def test_an_unchanged_pair_requires_history_even_without_an_update(
    tmp_path: Path,
) -> None:
    from inspect import signature

    root = ui_repo(tmp_path)
    base = head_of(root)
    take(root, "before", shared="same")
    head = save(root, SCREEN)
    take(root, "after", OLD, shared="same")
    refusal = ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base)
    assert refusal and "has findings that the Before capture did not record" in refusal
    compare = signature(ui_unchanged._unchanged_findings_problem)
    pytest.raises(
        TypeError, compare.bind, read(root, "before"), read(root, "after"), 390
    )
