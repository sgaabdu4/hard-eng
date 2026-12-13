"""A `Hotfix:` plan quotes the person, stays inside the files its steps name and under a size cap, and an open follow-up plan holds its files."""

import re
from pathlib import Path

import pytest
from conftest import commit, git, plan_document
from plan_hotfix import hotfix_problem

HOTFIX = "features/login-fix/PLAN.md"
FOLLOW = "features/login-guard/PLAN.md"
FIXED = "src/login.py"
QUOTE = 'Hotfix: "login is down, fix only that" — chat, 6 Dec'


def write(root: Path, name: str, text: str) -> None:
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(text)


def hotfix(header: str = QUOTE, follow: str = f"Follow-up: {FOLLOW}") -> str:
    text = re.sub(
        r"(?m)^(Status: .*)$", rf"\1\n{header}\n{follow}", plan_document(), count=1
    )
    return text.replace(
        "- [x] Observe the configured command exit → N/A — fixture plan has no product test.",
        f"- [x] `{FIXED}` signs a person in again → N/A — fixture",
    )


def follow_up(status: str = "Draft") -> str:
    return plan_document().replace("Status: Complete", f"Status: {status}")


def hotfix_branch(root: Path, lines: int = 3) -> str:
    write(root, FIXED, "x = 0\n")
    base = commit(root, "app")
    write(root, HOTFIX, hotfix())
    write(root, FOLLOW, follow_up())
    write(root, FIXED, "".join(f"x = {n}\n" for n in range(lines)))
    commit(root, "hotfix")
    return base


def test_a_hotfix_inside_its_named_files_and_cap_passes(repository: Path) -> None:
    hotfix_problem(repository, hotfix_branch(repository))


def test_a_hotfix_that_touches_a_file_no_step_names_fails(repository: Path) -> None:
    base = hotfix_branch(repository)
    write(repository, "src/audit.py", "pipeline = 'full'\n")
    commit(repository, "a full pipeline audit")
    with pytest.raises(
        ValueError, match=f"{HOTFIX}: Hotfix .*src/audit.py.*no step names"
    ):
        hotfix_problem(repository, base)


def test_a_hotfix_over_the_size_cap_fails(repository: Path) -> None:
    base = hotfix_branch(repository, lines=260)
    with pytest.raises(ValueError, match="Hotfix .* more than 200"):
        hotfix_problem(repository, base)


def stack_a_feature(root: Path) -> None:
    write(root, "features/stacked/PLAN.md", follow_up("Ready"))
    write(root, "src/b.py", "".join(f"y = {n}\n" for n in range(200)))
    commit(root, "a feature stacked on the hotfix")


def test_a_feature_stacked_on_a_hotfix_does_not_count_against_it(
    repository: Path,
) -> None:
    base = hotfix_branch(repository, lines=50)
    stack_a_feature(repository)
    hotfix_problem(repository, base)


def test_a_hotfix_over_the_cap_still_fails_under_a_stacked_feature(
    repository: Path,
) -> None:
    base = hotfix_branch(repository, lines=260)
    stack_a_feature(repository)
    with pytest.raises(ValueError, match="Hotfix .* more than 200"):
        hotfix_problem(repository, base)


def test_a_plan_first_commit_with_long_plans_and_no_code_passes(
    repository: Path,
) -> None:
    write(repository, FIXED, "x = 0\n")
    base = commit(repository, "app")
    write(repository, HOTFIX, hotfix())
    write(repository, FOLLOW, follow_up() + "".join(f"Risk {n}.\n" for n in range(250)))
    commit(repository, "plan the hotfix first")
    hotfix_problem(repository, base)


def test_a_hotfix_that_does_not_quote_the_person_fails(repository: Path) -> None:
    write(repository, FIXED, "x = 0\n")
    base = commit(repository, "app")
    write(repository, HOTFIX, hotfix(header="Hotfix: urgent login fix"))
    write(repository, FOLLOW, follow_up())
    with pytest.raises(ValueError, match="Hotfix: needs the person's words in quotes"):
        hotfix_problem(repository, base)


def test_a_hotfix_needs_a_follow_up_line(repository: Path) -> None:
    write(repository, FIXED, "x = 0\n")
    base = commit(repository, "app")
    write(repository, HOTFIX, hotfix(follow=""))
    with pytest.raises(ValueError, match="needs one 'Follow-up:' line"):
        hotfix_problem(repository, base)


def landed_hotfix(root: Path) -> str:
    hotfix_branch(root)
    return git(root, "rev-parse", "HEAD")


def test_an_open_follow_up_holds_the_next_change_to_the_hotfix_files(
    repository: Path,
) -> None:
    base = landed_hotfix(repository)
    write(repository, FIXED, "x = 'more'\n")
    with pytest.raises(ValueError, match=f"{FOLLOW} .* is open.*{FIXED}"):
        hotfix_problem(repository, base)


def test_a_change_to_other_files_passes_while_the_follow_up_is_open(
    repository: Path,
) -> None:
    base = landed_hotfix(repository)
    write(repository, "src/other.py", "y = 1\n")
    hotfix_problem(repository, base)


def test_the_follow_up_itself_may_change_the_hotfix_files(repository: Path) -> None:
    base = landed_hotfix(repository)
    write(repository, FIXED, "x = 'guarded'\n")
    write(repository, FOLLOW, follow_up("Ready"))
    hotfix_problem(repository, base)


def test_the_follow_up_may_edit_the_landed_hotfix_plan_beyond_the_hotfix_cap(
    repository: Path,
) -> None:
    base = landed_hotfix(repository)
    for number in range(8):
        write(repository, f"src/guard{number}.py", "guarded = True\n")
    write(repository, HOTFIX, hotfix().replace("Status: Complete", "Status: Ready"))
    write(repository, FOLLOW, follow_up("Ready"))
    hotfix_problem(repository, base)


def test_a_hotfix_line_added_to_an_existing_plan_gets_the_hotfix_limits(
    repository: Path,
) -> None:
    write(repository, FIXED, "x = 0\n")
    write(repository, HOTFIX, plan_document())
    base = commit(repository, "app and an older plan")
    write(repository, HOTFIX, hotfix())
    write(repository, FOLLOW, follow_up())
    write(repository, "src/audit.py", "pipeline = 'full'\n")
    with pytest.raises(ValueError, match="src/audit.py.*no step names"):
        hotfix_problem(repository, base)


def test_a_landed_follow_up_frees_the_hotfix_files(repository: Path) -> None:
    landed_hotfix(repository)
    write(repository, FOLLOW, follow_up("Complete"))
    commit(repository, "follow-up landed")
    base = git(repository, "rev-parse", "HEAD")
    write(repository, FIXED, "x = 'later'\n")
    hotfix_problem(repository, base)


def test_the_plan_check_refuses_a_small_change_to_the_files_of_an_open_follow_up(
    repository: Path,
) -> None:
    from change_size import judged_stage

    base = landed_hotfix(repository)
    write(repository, FIXED, "x = 'quick tweak'\n")
    with pytest.raises(ValueError, match="is open"):
        judged_stage(repository, base, None, quick=False)


def default_tip(root: Path, tip: str) -> None:
    git(root, "update-ref", "refs/remotes/origin/main", tip)
    git(root, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")


@pytest.mark.parametrize("follow", ["none", "open plan on both branches"])
def test_a_join_that_carries_two_landed_hotfixes_passes(
    repository: Path, follow: str
) -> None:
    write(repository, FIXED, "x = 0\n")
    write(repository, "src/cache.py", "y = 0\n")
    if follow != "none":
        write(repository, FOLLOW, follow_up())
    commit(repository, "app")
    default = git(repository, "rev-parse", "--abbrev-ref", "HEAD")
    git(repository, "switch", "-qc", "develop")
    write(repository, "src/develop.py", "z = 0\n")
    develop = commit(repository, "develop work")
    git(repository, "switch", "-q", default)
    named = f"Follow-up: {FOLLOW}" if follow != "none" else ""
    first = hotfix(follow=named or "Follow-up: None — the fix is the whole change")
    for plan, fixed in (
        (HOTFIX, FIXED),
        ("features/cache-fix/PLAN.md", "src/cache.py"),
    ):
        write(repository, plan, first.replace(FIXED, fixed))
        write(repository, fixed, "".join(f"v = {n}\n" for n in range(120)))
        commit(repository, f"hotfix of {fixed}")
    default_tip(repository, git(repository, "rev-parse", "HEAD"))
    git(repository, "switch", "-qc", "join", develop)
    git(repository, "merge", "-q", "--no-ff", default, "-m", "Join the default branch")
    hotfix_problem(repository, develop)


def test_a_hotfix_into_the_default_branch_is_still_judged_in_full(
    repository: Path,
) -> None:
    base = hotfix_branch(repository, lines=260)
    default_tip(repository, base)
    with pytest.raises(ValueError, match="Hotfix .* more than 200"):
        hotfix_problem(repository, base)


def test_a_follow_up_plan_added_later_does_not_end_the_hotfix(
    repository: Path,
) -> None:
    write(repository, FIXED, "x = 0\n")
    base = commit(repository, "app")
    write(repository, HOTFIX, hotfix())
    commit(repository, "hotfix plan")
    write(repository, FOLLOW, follow_up())
    commit(repository, "its follow-up plan")
    write(repository, FIXED, "".join(f"x = {n}\n" for n in range(260)))
    commit(repository, "the hotfix grows past the cap")
    with pytest.raises(ValueError, match="Hotfix .* more than 200"):
        hotfix_problem(repository, base)


def test_a_hotfix_commit_that_ticks_a_parent_plan_still_counts(
    repository: Path,
) -> None:
    parent = "features/parent/PLAN.md"
    write(repository, FIXED, "x = 0\n")
    write(repository, parent, follow_up("Ready"))
    base = commit(repository, "app and a parent plan")
    write(repository, HOTFIX, hotfix())
    write(repository, FOLLOW, follow_up())
    commit(repository, "hotfix plan")
    write(repository, parent, follow_up("Ready") + "- [x] the hotfix step\n")
    write(repository, FIXED, "".join(f"x = {n}\n" for n in range(260)))
    commit(repository, "the fix, with the parent's row ticked")
    with pytest.raises(ValueError, match="Hotfix .* more than 200"):
        hotfix_problem(repository, base)


def test_a_hotfix_file_with_a_non_ascii_name_counts_under_a_stack(
    repository: Path,
) -> None:
    named = "src/café.py"
    write(repository, named, "x = 0\n")
    base = commit(repository, "app")
    write(repository, HOTFIX, hotfix().replace(FIXED, named))
    write(repository, FOLLOW, follow_up())
    write(repository, named, "".join(f"x = {n}\n" for n in range(260)))
    commit(repository, "hotfix")
    stack_a_feature(repository)
    with pytest.raises(
        ValueError, match="Hotfix — the change has 259 changed lines in 1 files"
    ):
        hotfix_problem(repository, base)
