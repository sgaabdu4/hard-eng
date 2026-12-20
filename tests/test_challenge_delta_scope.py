"""A later round's scope and verdict: a must fix with no place always blocks, places count in every wrapper, and the changed lines do not depend on Git settings (#1533)."""

import json
import shlex
import subprocess
from collections.abc import Callable
from pathlib import Path

import challenge
import challenge_tree
import pytest
from comments import changed_lines
from conftest import commit, fake_cli, git
from test_challenge_closing_scope import save_checked_review
from test_challenge_delta import review_now
from test_challenge_delta_round import (
    clean_review_of_shared,
    counted,
    edit,
    first_review_of_a,
    on_main,
    rebased_onto,
    reviewed,
    run,
)
from test_challenge_worth_fixing import first
from test_join_review_workflow import find_join_error, refreshed_join

type Round = Callable[[Path, Path, pytest.MonkeyPatch, bool], tuple[Path, str]]
UNPLACED = "`must fix` The cache is never cleared.\n"
PRINTED_OPTIONS = "--no-ext-diff --no-renames --diff-algorithm=myers"


def first_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, worth: bool
) -> tuple[Path, str]:
    output = UNPLACED + ("src/a.py:1 `worth fixing` a fallback\n" if worth else "")
    first(branch, tmp_path, monkeypatch, output + "VERDICT: findings")
    return branch, "src/a.py:1"


def delta_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, worth: bool
) -> tuple[Path, str]:
    reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 3, "line_3 = 33\n")
    output = UNPLACED + ("src/a.py:3 `worth fixing` a fallback\n" if worth else "")
    run(branch, tmp_path, "fix", output + "VERDICT: findings")
    return branch, "src/a.py:3"


def join_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, worth: bool
) -> tuple[Path, str]:
    root, app = find_join_error(tmp_path)
    _, head = refreshed_join(root, app, None)
    _, scope = challenge.covered_point(root, None, head)
    output = UNPLACED + ("app.py:1 `worth fixing` a fallback\n" if worth else "")
    save_checked_review(root, (head, scope), output + "VERDICT: findings")
    return root, "app.py:1"


@pytest.mark.parametrize(
    "worth", [False, True], ids=["alone", "with-a-declined-worth-point"]
)
@pytest.mark.parametrize(
    "kind", [first_round, delta_round, join_round], ids=["first", "delta", "join"]
)
def test_a_must_fix_with_no_place_keeps_every_kind_of_round_at_findings(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    kind: Round,
    worth: bool,
) -> None:
    root, place = kind(branch, tmp_path, monkeypatch, worth)
    record = json.loads(
        challenge.store(root, challenge.git_text(root, "rev-parse", "HEAD"))
        .with_suffix(".json")
        .read_text()
    )
    assert record["outcome"] == "findings"
    plan = root / "features/decline/PLAN.md"
    plan.parent.mkdir(parents=True, exist_ok=True)
    plan.write_text(
        f"# Decline\n\n- Review declined: {place} a fallback :: not needed\n"
    )
    revision = commit(root, "decline the worth fixing point")
    assert challenge.unanswered_findings(root, record, revision) == [
        challenge.UNPLACED_MUST_FIX
    ]
    _, scope = challenge.covered_point(root, None, revision)
    located = "src/cache.py:8 `must fix` the cache is never cleared\nVERDICT: findings"
    save_checked_review(root, (revision, scope), located)
    rerun = json.loads(challenge.store(root, revision).with_suffix(".json").read_text())
    assert rerun["outcome"] == "findings"
    assert challenge.NOT_COUNTED not in Path(rerun["output"]).read_text()


@pytest.mark.parametrize(
    "cited",
    [
        "src/a.py:4",
        "(src/a.py:4)",
        "[src/a.py:4]",
        "`src/a.py:4`",
        "[the call](src/a.py:4)",
    ],
    ids=["plain", "parentheses", "brackets", "backticks", "link"],
)
def test_a_changed_place_counts_in_every_wrapper_in_a_delta_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, cited: str
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 4, "line_4 = None\n")
    output = (
        f"src/other.py:2 `must fix` now called with None {cited}\nVERDICT: findings"
    )
    run(branch, tmp_path, "fix", output)
    outcome, open_places, _ = counted(branch)
    assert (outcome, open_places) == ("findings", ["src/other.py:2"])


def test_a_route_path_with_groups_reads_whole_in_a_delta_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    route = branch / "app/(shop)/[id]/page.tsx"
    route.parent.mkdir(parents=True)
    route.write_text("export const a = 1\nexport const b = 2\n")
    output = (
        "src/other.py:2 `must fix` the page reads it (app/(shop)/[id]/page.tsx:2)\n"
        "src/other.py:3 `must fix` no route named [id]/page.tsx:2 changed\n"
        "VERDICT: findings"
    )
    run(branch, tmp_path, "a route", output)
    outcome, open_places, text = counted(branch)
    assert (outcome, open_places) == ("findings", ["src/other.py:2"])
    assert f"{challenge.NOT_COUNTED}src/other.py:3" in text


def test_a_join_closing_round_counts_only_the_first_place_as_on_develop(
    tmp_path: Path,
) -> None:
    root, app = find_join_error(tmp_path)
    _, head = refreshed_join(root, app, None)
    _, scope = challenge.covered_point(root, None, head)
    finding = "app.py:2 `must fix` the new call uses the value from app.py:1"
    save_checked_review(root, (head, scope), f"{finding}\nVERDICT: findings")
    record = json.loads(challenge.store(root, head).with_suffix(".json").read_text())
    assert record["outcome"] == "clean"
    assert f"{challenge.NOT_COUNTED}{finding}" in Path(record["output"]).read_text()


CODE = "".join(f"code_{number} = {number}\n" for number in range(1, 13))


def hunt_sets(branch: Path, cover: str) -> tuple[list[str] | None, list[str] | None]:
    """The plain hunt set from the reviewed head and the hunt set after the rebase."""
    last, plain, rebased = (
        git(branch, "rev-parse", name) for name in ("reviewed", "fixed", "rebased")
    )
    return (
        challenge_tree.new_lines(branch, last, plain, None),
        challenge_tree.new_lines(branch, last, rebased, cover),
    )


def settings_case(branch: Path) -> str:
    """A reviewed head, a fix with spaced edits, a deleted line, a blank line and a renamed file, and that fix rebased onto a moved base; the new branch start."""
    (branch / "app.py").write_text(CODE.replace("code_9 = 9\n", "\n"))
    (branch / "other.py").write_text("other = 1\nother_2 = 2\n")
    reviewed = commit(branch, "the change")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(
        branch, (reviewed, point), "codex", ("clean", "VERDICT: clean"), closing=[]
    )
    git(branch, "tag", "reviewed")
    for number, text in ((2, "code_2 = 22\n"), (7, "code_7 = 77\n"), (9, "\n\n")):
        edit(branch, "app.py", number, text)
    lines = (branch / "app.py").read_text().splitlines(keepends=True)
    (branch / "app.py").write_text("".join(lines[:10] + lines[11:]))
    git(branch, "mv", "other.py", "moved.py")
    commit(branch, "the fix")
    git(branch, "tag", "fixed")
    on_main(branch, "base.py", "base = 1\n")
    git(branch, "rebase", "-q", "main")
    git(branch, "tag", "rebased")
    return git(branch, "merge-base", "HEAD", "main")


def script(tmp_path: Path, name: str, body: str) -> str:
    path = tmp_path / name
    path.write_text(f"#!/bin/sh\n{body}\n")
    path.chmod(0o755)
    return str(path)


SETTINGS = {
    "diff.interHunkContext": "4",
    "diff.context": "5",
    "diff.noprefix": "true",
    "diff.mnemonicPrefix": "true",
    "diff.renames": "copies",
    "diff.external": "",
    "diff.algorithm": "patience",
    "diff.suppressBlankEmpty": "true",
    "color.diff": "always",
    "diff.shout.textconv": "",
}


@pytest.mark.parametrize("key", list(SETTINGS))
def test_the_changed_lines_do_not_depend_on_a_git_setting(
    branch: Path, tmp_path: Path, key: str
) -> None:
    cover = settings_case(branch)
    expected = hunt_sets(branch, cover)
    assert all(found for found in expected)
    value = SETTINGS[key]
    if key == "diff.external":
        value = script(tmp_path, "external", "echo external diff")
    if key.endswith(".textconv"):
        value = script(tmp_path, "shout", 'tr a-z A-Z < "$1"')
        (branch / ".git/info/attributes").write_text("*.py diff=shout\n")
    git(branch, "config", key, value)
    assert hunt_sets(branch, cover) == expected


def rebased_fix(branch: Path, old: str, new: str) -> list[str] | None:
    """The hunt set of a reviewed `app.py` that a fix turns from `old` into `new` after a rebase onto a base with a changed review input."""
    (branch / "app.py").write_text(old)
    reviewed = commit(branch, "the change")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(
        branch, (reviewed, point), "codex", ("clean", "VERDICT: clean"), closing=[]
    )
    on_main(branch, ".hooks/challenge_host.py", "host = 1\n")
    git(branch, "rebase", "-q", "main")
    (branch / "app.py").write_text(new)
    head = commit(branch, "the fix")
    cover = git(branch, "merge-base", "HEAD", "main")
    return challenge_tree.new_lines(branch, reviewed, head, cover)


CHECK = "def check(user):\n    if user.admin:\n        log(user)\n"
LATER = "    return False\n\n\ndef later():\n    total = 1\n    return True\n"


def test_a_new_line_equal_to_a_later_reviewed_line_is_found_at_its_place(
    branch: Path,
) -> None:
    found = rebased_fix(branch, CHECK + LATER, CHECK + "    return True\n" + LATER)
    assert found == ["app.py:4"]


@pytest.mark.parametrize(
    ("new", "place"),
    [
        ("x = 1\na = 0\nx = 1\nb = 0\nc = 0\nx = 1\nd = 0\n", 1),
        ("a = 0\nx = 1\nb = 0\nx = 1\nc = 0\nx = 1\nd = 0\n", 4),
        ("a = 0\nx = 1\nb = 0\nc = 0\nx = 1\nd = 0\nx = 1\n", 7),
    ],
    ids=["before", "between", "after"],
)
def test_a_repeated_line_added_among_equal_reviewed_lines_is_found_at_its_place(
    branch: Path, new: str, place: int
) -> None:
    old = "a = 0\nx = 1\nb = 0\nc = 0\nx = 1\nd = 0\n"
    assert rebased_fix(branch, old, new) == [f"app.py:{place}"]


def test_a_block_moved_with_no_text_change_is_hunted_where_it_went_and_beside_where_it_left(
    branch: Path,
) -> None:
    found = rebased_fix(
        branch,
        "a = 0\nb = 0\nc = 0\nd = 0\ne = 0\n",
        "a = 0\nd = 0\ne = 0\nb = 0\nc = 0\n",
    )
    assert found == ["app.py:1", "app.py:2", "app.py:4", "app.py:5"]


def test_a_round_from_a_reviewed_base_that_is_no_ancestor_shows_the_lines_that_count(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    first_review = reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 2, "line_2 = 22\n")
    git(branch, "commit", "-qa", "--amend", "--no-edit")
    review_now(branch, tmp_path, "VERDICT: clean")
    amended = git(branch, "rev-parse", "HEAD")
    edit(branch, "src/a.py", 2, "line_2 = 2\n")
    head = commit(branch, "restore a line of the first commit")
    log = fake_cli(
        tmp_path / "bin",
        "codex",
        "src/a.py:2 `must fix` the restored value is wrong\nVERDICT: findings",
    )
    log.unlink(missing_ok=True)
    assert challenge.challenge(branch, first_review, None) == 0
    prompt = str(json.loads(log.read_text())["argv"][-1])
    assert (
        f"`git diff --no-ext-diff --no-renames --diff-algorithm=myers {amended} {head}`"
        in prompt
    )
    assert "+line_2 = 2" in prompt
    outcome, open_places, _ = counted(branch)
    assert (outcome, open_places) == ("findings", ["src/a.py:2"])


def test_a_changed_plan_line_is_in_the_delta_prompt(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    plan = branch / "features/fix/PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_text("# Fix\n\n- [ ] Logic: the list is never read while empty\n")
    reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 3, "line_3 = 33\n")
    edit(branch, "features/fix/PLAN.md", 3, "- [ ] Logic: the list is read\n")
    prompt = run(branch, tmp_path, "fix and weaken the plan", "VERDICT: clean")
    assert "+- [ ] Logic: the list is read" in prompt


def cut_note(prompt: str) -> str:
    return next(
        line for line in prompt.splitlines() if line.startswith("[diff cut at ")
    )


def test_a_cut_list_of_new_branch_lines_names_each_cut_line_range(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clean_review_of_shared(branch, tmp_path, monkeypatch, "VERDICT: clean")
    rebased_onto(branch, 9, "shared_9 = 90\n")
    for name in ("big.py", "bigger.py"):
        lines = (f"value_{number} = {number:>20}\n" for number in range(1, 1001))
        (branch / name).write_text("".join(lines))
    prompt = run(
        branch, tmp_path, "long new files", f"{challenge.CUT_READ}\nVERDICT: clean"
    )
    note = cut_note(prompt)
    shown = {
        line.split(":")[1]
        for line in prompt.splitlines()
        if line.startswith("bigger.py:")
    }
    assert "big.py: " in note
    assert "bigger.py: " in note
    assert note.split("bigger.py: ")[1].split("]")[0].endswith("-1000")
    assert "1000" not in shown


def test_the_command_of_the_cut_notice_adds_each_counted_line_of_a_moved_file(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    lines = (f"value_{number} = {number:>20}\n" for number in range(1, 1001))
    (branch / "big.py").write_text("".join(lines))
    reviewed(branch, tmp_path, monkeypatch)
    last = git(branch, "rev-parse", "HEAD")
    git(branch, "mv", "big.py", "moved.py")
    edit(branch, "moved.py", 44, "value_44 = 0\n")
    prompt = run(
        branch, tmp_path, "move the file", f"{challenge.CUT_READ}\nVERDICT: clean"
    )
    counted_lines = challenge_tree.new_lines(
        branch, last, git(branch, "rev-parse", "HEAD"), None
    )
    words = shlex.split(cut_note(prompt).split("`")[1])
    shown = subprocess.run(
        [*words[:2], "-U0", *words[2:]],
        cwd=branch,
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    added = {f"moved.py:{number}" for number, _ in changed_lines(shown)[0]["moved.py"]}
    assert "moved.py:44" in (counted_lines or [])
    assert {place for place in counted_lines or [] if "moved.py" in place} <= added


def test_each_printed_diff_option_is_a_counted_option(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 2, "line_2 = 22\n")
    prompt = run(branch, tmp_path, "fix", "VERDICT: clean")
    task = prompt.split("the change since the last review: `")[1].split("`")[0]
    printed = shlex.split(task)[2:-2]
    assert set(printed) <= set(challenge_tree.ZERO_DIFF)
    assert "--no-renames" in printed


def test_a_round_after_a_manifest_and_lock_change_is_a_delta_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (branch / "package.json").write_text(
        '{\n  "name": "app",\n  "version": "1.0.0"\n}\n'
    )
    reviewed(branch, tmp_path, monkeypatch)
    review_now(branch, tmp_path, "VERDICT: clean")
    (branch / "package.json").write_text(
        '{\n  "name": "app",\n  "version": "1.1.0"\n}\n'
    )
    lock = "".join(f'  "pkg-{number}": "{number}.0.0",\n' for number in range(3000))
    (branch / "package-lock.json").write_text("{\n" + lock + '  "end": 1\n}\n')
    output = (
        "src/other.py:2 `must fix` an old read that no change reaches\n"
        "package.json:3 `must fix` the version skips a release\n"
        f"{challenge.CUT_READ}\nVERDICT: findings"
    )
    last = git(branch, "rev-parse", "HEAD")
    prompt = run(branch, tmp_path, "bump the package", output)
    head = git(branch, "rev-parse", "HEAD")
    assert "This is a delta round" in prompt
    assert "package-lock.json" in cut_note(prompt)
    command = f"git diff {PRINTED_OPTIONS}"
    assert f"`{command} {last[:12]} {head[:12]}`: " in cut_note(prompt)
    assert f"the change since the last review: `{command} {last} {head}`" in prompt
    outcome, open_places, text = counted(branch)
    assert (outcome, open_places) == ("findings", ["package.json:3"])
    assert f"{challenge.NOT_COUNTED}src/other.py:2" in text


def test_a_base_only_file_with_an_uncitable_name_keeps_the_delta_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clean_review_of_shared(branch, tmp_path, monkeypatch, "VERDICT: clean")
    on_main(branch, ".hooks/challenge_host.py", "host = 1\n")
    on_main(branch, "docs/Release Notes.md", "# Notes\n")
    git(branch, "rebase", "-q", "main")
    output = "shared.py:3 `must fix` an unchanged branch line\nVERDICT: findings"
    prompt = review_now(branch, tmp_path, output)
    assert "This is a delta round" in prompt
    assert "No branch line is new since that review" in prompt
    assert counted(branch)[0] == "clean"


def hunkless(branch: Path, name: str, kind: str) -> None:
    path = branch / name
    if kind == "mode":
        path.chmod(0o755)
    else:
        path.write_bytes(b"\0\1\2 changed")


@pytest.mark.parametrize(
    ("name", "kind"),
    [("scripts/Build App.sh", "mode"), ("assets/my logo.bin", "binary")],
    ids=["mode-only", "binary"],
)
def test_a_branch_change_with_no_hunk_to_an_uncitable_name_gives_an_open_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name: str, kind: str
) -> None:
    (branch / name).parent.mkdir(parents=True)
    (branch / name).write_bytes(b"\0\1 first" if kind == "binary" else b"echo\n")
    reviewed(branch, tmp_path, monkeypatch)
    hunkless(branch, name, kind)
    prompt = run(branch, tmp_path, "a change with no hunk", "VERDICT: clean")
    assert "This is a delta round" not in prompt


@pytest.mark.parametrize(
    ("name", "kind"),
    [("scripts/Base Tool.sh", "mode"), ("assets/base logo.bin", "binary")],
    ids=["mode-only", "binary"],
)
def test_a_base_only_change_with_no_hunk_keeps_the_delta_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name: str, kind: str
) -> None:
    on_main(branch, name, "echo\n")
    clean_review_of_shared(branch, tmp_path, monkeypatch, "VERDICT: clean")
    git(branch, "checkout", "-q", "main")
    hunkless(branch, name, kind)
    on_main(branch, ".hooks/challenge_host.py", "host = 1\n")
    git(branch, "rebase", "-q", "main")
    prompt = review_now(branch, tmp_path, "VERDICT: clean")
    assert "This is a delta round" in prompt
    assert "No branch line is new since that review" in prompt


def logo_reviewed_and_rebased(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A clean review of a branch that holds `assets/my logo.png`, then a rebase onto a base that changes a review input."""
    (branch / "assets").mkdir()
    (branch / "assets/my logo.png").write_bytes(b"\0\1 logo")
    first_review_of_a(branch, tmp_path, monkeypatch, "VERDICT: clean")
    on_main(branch, ".hooks/challenge_host.py", "host = 1\n")
    git(branch, "rebase", "-q", "main")


def test_a_reviewed_file_with_an_uncitable_name_keeps_the_delta_round_after_a_rebase(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    logo_reviewed_and_rebased(branch, tmp_path, monkeypatch)
    output = "src/a.py:3 `must fix` an unchanged branch line\nVERDICT: findings"
    prompt = review_now(branch, tmp_path, output)
    assert "This is a delta round" in prompt
    assert "No branch line is new since that review" in prompt
    assert counted(branch)[0] == "clean"


def test_a_rebased_branch_that_changes_a_file_with_an_uncitable_name_gets_an_open_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    logo_reviewed_and_rebased(branch, tmp_path, monkeypatch)
    hunkless(branch, "assets/my logo.png", "binary")
    prompt = run(branch, tmp_path, "a new logo", "VERDICT: clean")
    assert "This is a delta round" not in prompt


PLACED = "src/a.py:3 `must fix` the list is read while it is empty\n"


@pytest.mark.parametrize(
    ("output", "saved"),
    [
        ("No `must fix` issues remain.\nVERDICT: clean", "clean"),
        (f"{PLACED}Two must fix findings above.\nVERDICT: findings", "findings"),
        (
            f"{PLACED}  so the reader also needs a must fix guard\nVERDICT: findings",
            "findings",
        ),
    ],
    ids=["clean-summary", "findings-summary", "continuation"],
)
def test_a_line_that_only_mentions_must_fix_keeps_the_delta_round(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    output: str,
    saved: str,
) -> None:
    first_review_of_a(branch, tmp_path, monkeypatch, output)
    outcome, open_places, _ = counted(branch)
    assert (outcome, challenge.UNPLACED_MUST_FIX in open_places) == (saved, False)
    edit(branch, "src/a.py", 4, "line_4 = 44\n")
    prompt = run(branch, tmp_path, "the fix", "VERDICT: clean")
    assert "This is a delta round" in prompt


@pytest.mark.parametrize(
    "point",
    ["must fix The plan lacks a test.", "- **must fix** The plan lacks a test."],
    ids=["line-start", "bullet-and-bold"],
)
def test_a_must_fix_marker_at_the_line_start_with_no_place_gives_an_open_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, point: str
) -> None:
    first_review_of_a(
        branch, tmp_path, monkeypatch, f"{PLACED}{point}\nVERDICT: findings"
    )
    assert counted(branch)[1] == [challenge.UNPLACED_MUST_FIX, "src/a.py:3"]
    edit(branch, "src/a.py", 4, "line_4 = 44\n")
    prompt = run(branch, tmp_path, "the fix", "VERDICT: clean")
    assert "This is a delta round" not in prompt


PLACELESS_FORM = "A fault with no file and line starts its line with `must fix`, then states the fault."
ONLY_THAT_FORM = "Start no other line with those words."


MUST_FIX_MEANS = (
    "`must fix` (it breaks the intended outcome, a project rule or a security boundary)"
)
WORTH_FIXING_MEANS = (
    "`worth fixing` (any other real fault, and a part that is not needed)"
)


def open_and_delta_prompts(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> tuple[str, str]:
    """The prompts of a first open round and of the delta round after one fix."""
    monkeypatch.setenv("CLAUDECODE", "1")
    (branch / "src").mkdir()
    (branch / "src/a.py").write_text("".join(f"line_{n} = {n}\n" for n in range(1, 7)))
    hunt = run(branch, tmp_path, "the change", "VERDICT: clean")
    edit(branch, "src/a.py", 4, "line_4 = 44\n")
    delta = run(branch, tmp_path, "the fix", "VERDICT: clean")
    assert "This is a delta round" in delta
    return hunt, delta


def test_the_open_and_the_delta_round_prompts_state_the_form_of_a_fault_with_no_place(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    hunt, delta = open_and_delta_prompts(branch, tmp_path, monkeypatch)
    assert f"{PLACELESS_FORM} {ONLY_THAT_FORM}" in hunt
    assert f"{PLACELESS_FORM} {ONLY_THAT_FORM}" in delta


def test_a_placed_finding_whose_file_name_holds_no_letter_on_an_unchanged_file_saves_clean(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    first_review_of_a(branch, tmp_path, monkeypatch, "VERDICT: clean")
    edit(branch, "src/a.py", 4, "line_4 = 44\n")
    output = "404:2 must fix The response contains a stale URL.\nVERDICT: findings"
    prompt = run(branch, tmp_path, "the fix", output)
    assert "This is a delta round" in prompt
    assert counted(branch)[0] == "clean"


FIRST_FN = "def first(value):\n    total = value + 1\n    return total\n\n\n"
SECOND_FN = "def second(value):\n    total = value * 2\n    return total\n\n\n"
THIRD_FN = "def third(value):\n    return value\n"


def shown_added(prompt: str) -> set[str]:
    """The head-side places of the added lines in the delta round's shown diff."""
    shown = prompt.split("Diff since last review (")[1].split("\n\n")[0]
    places: set[str] = set()
    number = 0
    for line in shown.splitlines():
        if line.startswith("@@"):
            number = int(line.split("+")[1].split(",")[0].split(" ")[0])
        elif line.startswith("+") and not line.startswith("+++"):
            places.add(f"app.py:{number}")
            number += 1
        elif line.startswith(" "):
            number += 1
    return places


def test_the_shown_delta_diff_adds_only_counted_lines_whatever_the_diff_algorithm(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("CLAUDECODE", "1")
    (branch / "app.py").write_text(FIRST_FN + SECOND_FN + THIRD_FN)
    run(branch, tmp_path, "the change", "VERDICT: clean")
    last = git(branch, "rev-parse", "HEAD")
    git(branch, "config", "diff.algorithm", "patience")
    (branch / "app.py").write_text(SECOND_FN + FIRST_FN + THIRD_FN)
    prompt = run(branch, tmp_path, "swap two functions", "VERDICT: clean")
    head = git(branch, "rev-parse", "HEAD")
    counted = challenge_tree.new_lines(branch, last, head, None) or []
    assert shown_added(prompt)
    assert shown_added(prompt) <= set(counted)
    assert "--diff-algorithm=myers" in prompt


def test_the_counted_and_shown_lines_keep_the_indent_heuristic_when_git_turns_it_off(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("CLAUDECODE", "1")
    (branch / "app.py").write_text("value = 1\n\nif ready:\n")
    run(branch, tmp_path, "the change", "VERDICT: clean")
    last = git(branch, "rev-parse", "HEAD")
    git(branch, "config", "diff.indentHeuristic", "false")
    (branch / "app.py").write_text("value = 1\n\nif ready:\n    start()\nif ready:\n")
    prompt = run(branch, tmp_path, "a second check", "VERDICT: clean")
    head = git(branch, "rev-parse", "HEAD")
    counted = challenge_tree.new_lines(branch, last, head, None)
    assert counted == ["app.py:3", "app.py:4"]
    assert shown_added(prompt) == set(counted)


def test_the_counted_lines_ignore_a_text_conversion_driver_that_moves_lines(
    branch: Path, tmp_path: Path
) -> None:
    (branch / "app.py").write_text("".join(f"value_{n} = {n}\n" for n in range(1, 6)))
    last = commit(branch, "the change")
    edit(branch, "app.py", 3, "value_3 = 30\n")
    head = commit(branch, "the fix")
    plain = challenge_tree.new_lines(branch, last, head, None)
    (branch / ".git/info/attributes").write_text("*.py diff=drop\n")
    git(branch, "config", "diff.drop.textconv", script(tmp_path, "drop", 'sed 1d "$1"'))
    assert challenge_tree.new_lines(branch, last, head, None) == plain == ["app.py:3"]


def test_the_open_delta_and_closing_round_prompts_define_each_weight_once(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    hunt, delta = open_and_delta_prompts(branch, tmp_path, monkeypatch)
    root, app = find_join_error(tmp_path)
    develop, head = refreshed_join(root, app, None)
    closing = challenge.prompt_for(root, develop, head)
    assert "This is a closing round" in closing
    for prompt in (hunt, delta, closing):
        counts = (prompt.count(MUST_FIX_MEANS), prompt.count(WORTH_FIXING_MEANS))
        assert counts == (1, 1)
