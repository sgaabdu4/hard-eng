"""Hook work pads a file that only one side holds, so a new rule file in a skill both sides hold is not counted as work, while real work in it still is."""

from pathlib import Path

import pytest
from conftest import commit, init
from test_hook_work import (
    case_repository,
    count_table,
    run_command,
    verdicts,
    write_hooks,
)

import hook_work


def test_the_session_tree_pads_a_file_added_or_removed_in_a_skill_both_hold(
    tmp_path: Path,
) -> None:
    root = tmp_path / "hooks-repository"
    init(root)
    (root / ".agents/skills/he/references").mkdir(parents=True)
    (root / ".agents/skills/he/SKILL.md").write_text("# he\n")
    (root / ".agents/skills/he/references/old.md").write_text("old\n")
    base = write_hooks(root, "base")
    (root / ".agents/skills/he/references/old.md").unlink()
    (root / ".agents/skills/he/references/new.md").write_text("new\n")
    head = commit(root, "head")
    scratch = tmp_path / "scratch"
    scratch.mkdir()
    hook_work.prepare_trees(root, {"base": base, "head": head}, scratch, ["session"])
    assert (
        scratch / "base-tree-hooks/.agents/skills/he/references/new.md"
    ).read_text() == ""
    assert (
        scratch / "head-tree-hooks/.agents/skills/he/references/old.md"
    ).read_text() == ""


LISTING = (
    "[name.endswith('.md') for name in subprocess.run(['git', 'ls-files'], "
    "capture_output=True, text=True).stdout.splitlines()]"
)
READ_NEW = "; open('.agents/skills/he/references/new.md').read()"


def skill_file_repository(
    tmp_path: Path, head_body: str = LISTING
) -> tuple[Path, str, str]:
    """Fake hooks that list the tracked files, on a base with one skill, and a head that adds one rule file to it."""
    root = tmp_path / "hooks-repository"
    init(root)
    (root / ".agents/skills/he").mkdir(parents=True)
    (root / ".agents/skills/he/SKILL.md").write_text("# he\n")
    base = write_hooks(root, "base", LISTING)
    (root / ".agents/skills/he/references").mkdir()
    (root / ".agents/skills/he/references/new.md").write_text("A new rule.\n")
    head = write_hooks(root, "head", head_body)
    return root, base, head


@pytest.mark.parametrize("entry", sorted(hook_work.ENTRIES))
def test_a_rule_file_added_to_a_skill_reads_zero_on_every_count(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], entry: str
) -> None:
    source, base, head = skill_file_repository(tmp_path)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", entry
    )
    table = count_table(lines, entry)
    assert {name: row[1] - row[0] for name, row in table.items()} == dict.fromkeys(
        table, 0
    ), lines


def test_reading_a_new_rule_file_still_counts(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = skill_file_repository(tmp_path, LISTING + READ_NEW)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    base_opens, head_opens = count_table(lines, "session")["file opens"][:2]
    assert head_opens == base_opens + 1, lines
    assert verdicts(lines)["session"][0] == "no", lines


def test_one_more_call_for_each_listed_name_still_reads_no(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    slower = LISTING.replace(
        "name.endswith('.md')", "(name.endswith('.md'), name.startswith('.'))"
    )
    source, base, head = skill_file_repository(tmp_path, slower)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    base_calls, head_calls = count_table(lines, "session")["calls"][:2]
    assert head_calls > base_calls, lines
    assert verdicts(lines)["session"][0] == "no", lines
