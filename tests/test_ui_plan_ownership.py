"""The CI PR text check judges the screen files by the plan that names them, as the local check does."""

from pathlib import Path

import look
import pytest
from test_ui_quality import (
    _UI_BODY,
    NO_UX,
    REAL_UX,
    VISIBLE_FILE,
    ci_problem,
    sample_record,
)


def two_plan_ci_problem(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, repair_owner: str = ""
) -> str | None:
    from test_pr_text import _VALID

    body = f"{_UI_BODY}\n{look.block_text(sample_record(1))}\n{_VALID}"
    files: list[dict[str, object]] = [
        VISIBLE_FILE,
        {"filename": "features/a/PLAN.md", "status": "modified"},
        {"filename": "features/b/PLAN.md", "status": "modified"},
    ]
    screen_plan = (
        f"## ux_reference\n{REAL_UX}\n\n## Verification\nOwners: src/App.tsx\n"
    )
    repair_plan = f"## ux_reference\n{NO_UX}\n\n## Verification\n{repair_owner}\n"
    return ci_problem(
        tmp_path / "ci",
        monkeypatch,
        body,
        files,
        {"features/a/PLAN.md": screen_plan, "features/b/PLAN.md": repair_plan},
    )


def test_ci_judges_the_screen_files_by_the_plan_that_owns_them(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    assert two_plan_ci_problem(tmp_path, monkeypatch) is None


def test_ci_still_refuses_an_na_plan_that_owns_a_screen_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    problem = two_plan_ci_problem(tmp_path, monkeypatch, "Owners: src/App.tsx")
    assert "ux_reference says N/A" in str(problem)


NA_PLAN = f"## ux_reference\n{NO_UX}\n"


def test_the_refusal_names_the_plan_that_it_judges_and_says_why(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from ui_plan_owner import ONE_PLAN, plans_reference_problem

    owner = str(two_plan_ci_problem(tmp_path, monkeypatch, "Owners: src/App.tsx"))
    assert (
        "ux_reference says N/A in features/b/PLAN.md, which is judged on these "
        "files because it names them on `Owners: src/App.tsx`; write the real reference"
    ) in owner
    only = str(
        plans_reference_problem({"features/a/PLAN.md": NA_PLAN}, ["src/App.tsx"])
    )
    assert (
        "ux_reference says N/A in features/a/PLAN.md, the one plan that this "
        "change judges, so it answers for every changed file of the branch; write"
    ) in only
    plans = {"features/a/PLAN.md": NA_PLAN, "features/b/PLAN.md": NA_PLAN}
    none = str(plans_reference_problem(plans, ["src/App.tsx"]))
    no_owner = (
        " in features/a/PLAN.md (no plan of this change names these files, and "
        "each other plan fails on them too)"
    )
    assert f"ux_reference says N/A{no_owner}; write" in none
    plans["features/b/PLAN.md"] = f"## ux_reference\n{REAL_UX}\n"
    noted = str(plans_reference_problem(plans, ["src/App.tsx"], "", True))
    assert f"ux_reference says N/A{no_owner}; write" in noted
    del plans["features/a/PLAN.md"]
    alone = str(plans_reference_problem(plans, ["src/App.tsx"], "", True))
    assert "`UI appearance: unchanged` on a visible change" in alone
    assert alone.endswith(f"in features/b/PLAN.md, {ONE_PLAN}")


BUTTON = "src/components/Button.tsx"
BACKEND = (
    "## Outcome + scope\n\nThe export job runs nightly. "
    "Non-goals: leave src/components/ unchanged.\n\n"
    f"## ux_reference\n{NO_UX}\n"
)


def test_a_folder_in_plan_prose_owns_no_screen_file() -> None:
    from ui_plan_owner import owner_lines

    assert list(owner_lines(BACKEND, [BUTTON])) == []
    owner = f"{BACKEND}\n## Repository context\n\nOwners: src/components/\n"
    assert list(owner_lines(owner, [BUTTON])) == [BUTTON]


@pytest.mark.parametrize(
    ("scope", "owns"),
    [
        (
            "## Acceptance + steps\n1. [ ] src/components/Button.tsx keeps its label",
            True,
        ),
        (
            "## Acceptance + steps\n  - [x] src/components/Button.tsx keeps its label",
            True,
        ),
        ("1. [ ] Leave src/components/Button.tsx unchanged", False),
        ("```note``` inline\nOwners: src/components/", True),
        (
            "## Acceptance + steps\n- [ ] Keep layout\n\t```\n\t- [ ] src/components/Button.tsx\n\t```",
            False,
        ),
        ("```\nOwners: src/components/\n```", False),
        ("~~~\nOwners: src/components/\n~~~", False),
        ("~~~~markdown\n~~~text\nOwners: src/components/\n~~~\n~~~~", False),
    ],
    ids=[
        "a-numbered-row",
        "an-indented-row",
        "a-checkbox-outside-acceptance",
        "an-inline-triple-backtick-span-before-owners",
        "a-tab-indented-fenced-example-in-acceptance",
        "a-fenced-example",
        "a-tilde-fenced-example",
        "a-fence-inside-a-longer-fence",
    ],
)
def test_acceptance_rows_own_files_and_fenced_examples_do_not(
    scope: str, owns: bool
) -> None:
    from ui_plan_owner import owner_lines

    assert bool(owner_lines(f"{BACKEND}\n{scope}\n", [BUTTON])) is owns


def test_the_refusal_names_the_plan_line_that_owns_the_files() -> None:
    from ui_plan_owner import plans_reference_problem

    plans = {
        "features/a/PLAN.md": f"## ux_reference\n{REAL_UX}\n",
        "features/b/PLAN.md": f"{NA_PLAN}\nOwners: src/components/\n",
    }
    problem = str(plans_reference_problem(plans, [BUTTON]))
    assert "features/b/PLAN.md" in problem
    assert "because it names them on `Owners: src/components/`" in problem
    plans["features/b/PLAN.md"] += "Surface: src/pages/\n"
    both = str(plans_reference_problem(plans, [BUTTON, "src/pages/Home.tsx"]))
    assert "on `Owners: src/components/` and `Surface: src/pages/`" in both


OTHER = "src/screens/other.tsx"


@pytest.mark.parametrize(
    ("written", "owned"),
    [
        ("`src/screens/{one,two}.tsx`", ["src/screens/one.tsx", "src/screens/two.tsx"]),
        ("src/screens/{one, two}.tsx", ["src/screens/one.tsx", "src/screens/two.tsx"]),
        (
            "src/{screens,parts}/{one,two}.tsx",
            ["src/screens/one.tsx", "src/screens/two.tsx"],
        ),
        (
            "(src/screens/{one,two}.tsx).",
            ["src/screens/one.tsx", "src/screens/two.tsx"],
        ),
        ("src/screens/{one,{two}}.tsx", []),
        ("src/screens/{one,two", []),
        ("src/screens/one,two}.tsx", []),
        ("src/screens/{}", []),
        ("src/screens/{one,}.tsx", []),
        ("src/screens/{id}", []),
        ("src/screens/{one two,three}", []),
        ("src/screens/{one,two}/", []),
        ("src/screens/{one, and src/screens/other.tsx", [OTHER]),
    ],
)
def test_a_brace_form_names_its_paths_and_never_its_folder(
    written: str, owned: list[str]
) -> None:
    from ui_plan_owner import owner_lines

    files = ["src/screens/one.tsx", "src/screens/two.tsx", OTHER]
    assert list(owner_lines(f"Owners: {written}\n", files)) == owned


UNREAD = "names no changed file; write each path in full"


@pytest.mark.parametrize(
    ("written", "word"),
    [
        ("src/{screens,parts}", "src/{screens,parts}"),
        ("`src/{screens,parts}`, and more", "src/{screens,parts}"),
        ("(src/{screens,parts}).", "(src/{screens,parts})."),
        ("src/screens/{one,{two}}.tsx", "src/screens/{one,{two}}.tsx"),
        ("src/screens/{one,two", "src/screens/{one,two"),
        ("src/screens/{id}", "src/screens/{id}"),
        ("src/screens/{one,two}", "src/screens/{one,two}"),
        ("src/{screens,parts}/one", "src/{screens,parts}/one"),
        ("{src,lib}/screens", ""),
        ("src/screens/{}", "src/screens/{}"),
        ("src/screens/" + "{a,b}" * 14 + ".tsx", "{a,b}{a,b}"),
        ("src/screens/{two,three}.tsx", ""),
        ("src/screens/{one,two}.tsx and src/screens/{id}", ""),
        ("src/{parts,hooks}", ""),
        ("lib/{a,{b}}.py", ""),
        ("the route /src/screens/{id}", ""),
        ("the object {id} of src/api.py", ""),
    ],
)
def test_a_brace_form_that_cannot_be_read_is_refused_with_a_step(
    written: str, word: str
) -> None:
    from ui_plan_owner import plans_reference_problem

    screen = "src/screens/one.tsx"
    plans = {
        "features/a/PLAN.md": f"{NA_PLAN}\nOwners: {written}\n",
        "features/b/PLAN.md": f"{NA_PLAN}\nOwners: src/api.py\n",
    }
    problem = str(plans_reference_problem(plans, [screen]))
    assert (UNREAD in problem) is bool(word)
    if word:
        assert word in problem and "in features/a/PLAN.md" in problem
    alone = {"features/a/PLAN.md": plans["features/a/PLAN.md"]}
    assert UNREAD not in str(plans_reference_problem(alone, [screen]))


def test_many_brace_groups_in_one_row_are_not_multiplied() -> None:
    from ui_plan_owner import owner_lines

    row = "- [ ] Logic: " + ",".join('{"a":1,"b":2}' for _ in range(40))
    text = f"## Acceptance + steps\n\n{row} in src/screens/one.tsx\n"
    files = ["src/screens/one.tsx", "src/screens/two.tsx"]
    assert list(owner_lines(text, files)) == files[:1]
    many = "Owners: src/screens/one.tsx " + "src/screens/{a,b}{c,d}.tsx " * 40
    assert list(owner_lines(many, files)) == files[:1]
