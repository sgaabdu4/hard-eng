"""A repair row, a moved test and a commit ID on a Regression row: each verdict and replay follows the closed tables of its plan."""

import json
from pathlib import Path

import pytest
import regression_red
from conftest import commit, git
from plan_order import order_problem
from plan_order_full import full_order_problem
from project_files import keeping
from test_plan_order import FIX, PLAN, REGRESSION, TEST, fix_plan, write
from test_plan_order_gitlab_release import ORIGIN, gitlab_request
from test_plan_order_join import default_tip, develop_beside, join
from test_plan_order_release import (
    BASE_REPOSITORY,
    SHIPPING,
    ci_target,
    last_release,
)
from test_regression_red import _ordered_red, _python_group, _write_py_report

TAX = "def test_tax():\n    assert True\n"
TWO = "\n\ndef test_two():\n    assert True\n"
SECOND = REGRESSION.replace("test_tax", "test_two")
OLD, NEW = "tests/test_a.py", "tests/test_b.py"
FEE = "src/fee.py"
CALC, CALC_TEST = "src/calc.py", "tests/test_calc.py"

Step = dict[str, str]


def steps(root: Path, *made: Step) -> list[str]:
    """One commit for each step, which writes the named files."""
    shas = []
    for number, files in enumerate(made):
        for name, text in files.items():
            write(root, name, text)
        shas.append(commit(root, f"step {number}"))
    return shas


def verdicts(
    root: Path, base: str, monkeypatch: pytest.MonkeyPatch
) -> tuple[str, str, list[tuple[str, str]]]:
    """The refusal of the full check and of the push check, and each replayed test with its fix commit."""
    found: list[str] = []
    replays: list[tuple[str, str]] = []
    for push in ("", "refs/heads/fix/tax"):
        monkeypatch.setenv("HARD_ENG_PUSH_REF", push)
        with keeping("references"):
            try:
                order_problem(root, base)
                found.append("")
            except ValueError as error:
                found.append(str(error))
            if not push:
                replays = [
                    (c.node, c.fix_sha)
                    for c in regression_red.regression_candidates(root, base)
                ]
    monkeypatch.delenv("HARD_ENG_PUSH_REF")
    return found[0], found[1], replays


def refusal(name: str, added: str, fixed: str, path: str = TEST) -> str:
    return (
        f"{PLAN}: regression first — `{path}::{name}` was added in commit "
        f"{added[:12]}, with or after the fix in commit {fixed[:12]}; commit the "
        "failing test first: rebuild the branch so that this commit comes first, "
        "then push it again"
    )


def first_round(root: Path) -> tuple[str, list[str]]:
    """A base, then the plan, the red test and the fix of the first fault."""
    base = steps(root, {FIX: "TOTAL = 0\n"})[0]
    return base, steps(root, {PLAN: fix_plan()}, {TEST: TAX}, {FIX: "TOTAL = 1\n"})


@pytest.mark.parametrize("row_with_test", [True, False])
def test_a_repair_row_is_judged_against_the_first_change_after_its_test(
    repository: Path, monkeypatch: pytest.MonkeyPatch, row_with_test: bool
) -> None:
    base, made = first_round(repository)
    rows = {PLAN: fix_plan(f"{REGRESSION}\n{SECOND}")}
    test = {TEST: TAX + TWO}
    red = [{**rows, **test}] if row_with_test else [test, rows]
    repair = steps(repository, *red, {FIX: "TOTAL = 2\n"}, {FIX: "TOTAL = 3\n"})[-2]
    assert verdicts(repository, base, monkeypatch) == (
        "",
        "",
        [("test_tax", made[2]), ("test_two", repair)],
    )


def test_a_repair_row_for_a_new_case_of_an_old_test_is_judged_by_its_case(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    cases = "import pytest\n\n\n@pytest.mark.parametrize('x', [{}])\ndef test_tax(x):\n    assert x\n"
    old = REGRESSION.replace("test_tax", "test_tax[1]")
    new = REGRESSION.replace("test_tax", "test_tax[2]")
    base = steps(repository, {FIX: "TOTAL = 0\n"})[0]
    made = steps(
        repository,
        {PLAN: fix_plan(old)},
        {TEST: cases.format("1")},
        {FIX: "TOTAL = 1\n"},
        {PLAN: fix_plan(f"{old}\n{new}"), TEST: cases.format("1, 2")},
        {FIX: "TOTAL = 2\n"},
    )
    assert verdicts(repository, base, monkeypatch) == (
        "",
        "",
        [("test_tax[1]", made[2]), ("test_tax[2]", made[4])],
    )


@pytest.mark.parametrize(
    "case",
    ["no later change", "row first", "ticked", "edited", "at the base", "added again"],
)
def test_a_late_row_that_is_no_repair_is_refused_as_before(
    repository: Path, monkeypatch: pytest.MonkeyPatch, case: str
) -> None:
    both = fix_plan(f"{REGRESSION}\n{SECOND}")
    late_row = case == "no later change"
    start = {FIX: "TOTAL = 0\n"}
    if case == "at the base":
        start[PLAN] = both
    base = steps(repository, start)[0]
    first = fix_plan() if late_row else both
    text = {
        "ticked": both.replace(SECOND, SECOND.replace("[ ]", "[x]")),
        "edited": both.replace(SECOND, SECOND.replace("skips tax", "skips a fee")),
    }.get(case, both) + "\nLast words.\n"
    before = [{PLAN: first + "\nFirst words.\n"}, {TEST: TAX}]
    if case == "added again":
        before += [{PLAN: fix_plan()}]
    made = steps(
        repository, *before, {FIX: "TOTAL = 1\n"}, {PLAN: text, TEST: TAX + TWO}
    )
    if not late_row:
        steps(repository, {FIX: "TOTAL = 2\n"})
    full, push, _ = verdicts(repository, base, monkeypatch)
    said = refusal("test_two", made[-1], made[-2])
    assert (full, push) == (said, said)


def test_a_pin_row_added_after_the_refactor_is_still_refused(
    repository: Path,
) -> None:
    pin = SECOND.replace("Regression:", "Pin:")
    base, made = first_round(repository)
    late = steps(
        repository,
        {PLAN: fix_plan(f"{REGRESSION}\n{pin}"), TEST: TAX + TWO},
        {FIX: "TOTAL = 2\n"},
    )
    with pytest.raises(ValueError, match="pin first") as refused:
        order_problem(repository, base)
    assert f"commit {late[0][:12]}, with or after the refactor" in str(refused.value)
    assert made[2][:12] in str(refused.value)


@pytest.mark.parametrize("fixed_first", [True, False])
def test_the_replay_refuses_a_fix_that_came_before_its_repair_row(
    repository: Path, fixed_first: bool
) -> None:
    calc = "src/calc.py"
    row = f"- [ ] Regression: the total; `{calc}` → `tests/test_calc.py::"
    test = "from src.calc import total\n\n\ndef test_one():\n    assert total(1) == 2\n"
    more = "\n\ndef test_zero():\n    assert total(0) == 1\n"
    one = "def total(x):\n    return x + 1 if x else 0\n"
    both = "def total(x):\n    return x + 1\n"
    gates = json.dumps({"packages": [_python_group()], "shared": []})
    base = steps(
        repository,
        {calc: "def total(x):\n    return x\n", "hard-eng.gates.json": gates},
    )[0]
    red = {
        PLAN: fix_plan(f"{row}test_one`\n{row}test_zero`"),
        "tests/test_calc.py": test + more,
    }
    made = steps(
        repository,
        {PLAN: fix_plan(f"{row}test_one`")},
        {"tests/test_calc.py": test},
        {calc: both if fixed_first else one},
        red,
        {calc: both + "\n# touched\n"},
    )
    _write_py_report(repository, "tests/test_calc.py", ["test_one", "test_zero"])
    passes = (
        f"`tests/test_calc.py::test_zero` passes on the code before the fix at "
        f"`{made[3][:12]}`; it does not reproduce the bug."
    )
    found = _ordered_red(repository, base, [_python_group()])
    assert found == ([passes] if fixed_first else [])


def moved_row(path: str, name: str = "test_tax", box: str = "x") -> str:
    row = REGRESSION.replace(f"{TEST}::test_tax", f"{path}::{name}")
    return row.replace("[ ]", f"[{box}]")


JS_OLD = 'test("adds", () => {\n  expect(1).toBe(1);\n});\n\ntest("other", () => {});\n'
JS_NEW = 'import x from "x";\n\ndescribe("sums", () => {\n  test("adds", () => {\n    expect(1).toBe(1);\n  });\n});\n'
PAIRS = {
    "python": (OLD, NEW, "test_tax", TAX, f"import os\n\n\n{TAX}"),
    "javascript": ("tests/a.test.ts", "tests/b.test.ts", "adds", JS_OLD, JS_NEW),
}


@pytest.mark.parametrize("order", ["alone", "then a fix", "after a fix"])
@pytest.mark.parametrize("language", list(PAIRS))
def test_a_moved_test_is_no_new_test(
    repository: Path, monkeypatch: pytest.MonkeyPatch, language: str, order: str
) -> None:
    old, new, name, before, after = PAIRS[language]
    base = steps(
        repository,
        {FIX: "TOTAL = 0\n", old: before, PLAN: fix_plan(moved_row(old, name))},
    )[0]
    move = {old: "\n", new: after, PLAN: fix_plan(moved_row(new, name))}
    fix = {FIX: "TOTAL = 1\n"}
    steps(
        repository,
        *{"alone": [move], "then a fix": [move, fix], "after a fix": [fix, move]}[
            order
        ],
    )
    assert verdicts(repository, base, monkeypatch) == ("", "", [])


NOT_MOVED = {
    "body changed": (OLD, NEW, TAX, TAX.replace("True", "1 == 1"), OLD),
    "decorator changed": (OLD, NEW, TAX, f"@mark\n{TAX}", OLD),
    "old path did not hold it": (OLD, NEW, "\n", TAX, OLD),
    "old plan names another path": (OLD, NEW, TAX, TAX, ""),
    "javascript body changed": (
        "tests/a.test.ts",
        "tests/b.test.ts",
        JS_OLD,
        JS_NEW.replace("toBe(1)", "toBe(2)"),
        "tests/a.test.ts",
    ),
    "language not compared": (
        "tests/ATests.swift",
        "tests/BTests.swift",
        "func adds() {}\n",
        "func adds() {}\n",
        "tests/ATests.swift",
    ),
}


@pytest.mark.parametrize("case", list(NOT_MOVED))
def test_a_test_that_did_not_only_move_is_a_new_test(
    repository: Path, monkeypatch: pytest.MonkeyPatch, case: str
) -> None:
    old, new, before, after, named = NOT_MOVED[case]
    name = "test_tax" if old.endswith(".py") else "adds"
    row = moved_row(named, name) if named else moved_row(OLD, "test_other")
    base = steps(repository, {FIX: "TOTAL = 0\n", old: before, PLAN: fix_plan(row)})[0]
    move = {old: "\n", new: after, PLAN: fix_plan(moved_row(new, name))}
    fixed = steps(repository, move, {FIX: "TOTAL = 1\n"})[1]
    assert verdicts(repository, base, monkeypatch) == ("", "", [(name, fixed)])


@pytest.mark.parametrize("fix_first", [True, False])
@pytest.mark.parametrize(
    "case",
    [
        "the plan did not name it",
        "the plan named it in no Regression row",
        "the old file did not hold it",
        "the body changed",
        "the old file keeps it",
        "the plan still names the old path",
        "the row names another fixed file",
    ],
)
def test_a_test_that_misses_one_fact_of_a_move_is_a_new_test(
    repository: Path, monkeypatch: pytest.MonkeyPatch, case: str, fix_first: bool
) -> None:
    old, new = moved_row(OLD), moved_row(NEW)
    logic = old.replace("Regression:", "Logic:")
    start = {FIX: "TOTAL = 0\n", FEE: "FEE = 0\n", OLD: TAX, PLAN: fix_plan(old)}
    move = {OLD: "\n", NEW: TAX, PLAN: fix_plan(new)}
    changed: dict[str, tuple[Step, Step]] = {
        "the plan did not name it": ({PLAN: fix_plan(moved_row(OLD, "test_z"))}, {}),
        "the plan named it in no Regression row": ({PLAN: fix_plan(logic)}, {}),
        "the old file did not hold it": ({OLD: "\n"}, {}),
        "the body changed": ({}, {NEW: TAX.replace("True", "1 == 1")}),
        "the old file keeps it": ({}, {OLD: TAX}),
        "the plan still names the old path": ({}, {PLAN: fix_plan(f"{new}\n{logic}")}),
        "the row names another fixed file": (
            {},
            {PLAN: fix_plan(new.replace(f"`{FIX}`", f"`{FIX}` and `{FEE}`"))},
        ),
    }
    before, after = changed[case]
    base = steps(repository, start | before)[0]
    fix = {FIX: "TOTAL = 1\n"}
    order = [fix, move | after] if fix_first else [move | after, fix]
    first, second = steps(repository, *order)
    said = refusal("test_tax", second, first, NEW)
    assert verdicts(repository, base, monkeypatch) == (
        (said, said, []) if fix_first else ("", "", [("test_tax", second)])
    )


def test_a_javascript_test_that_the_old_file_keeps_is_a_new_test(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    old, new, name, before, after = PAIRS["javascript"]
    base = steps(
        repository,
        {FIX: "TOTAL = 0\n", old: before, PLAN: fix_plan(moved_row(old, name))},
    )[0]
    copied = {new: after, PLAN: fix_plan(moved_row(new, name))}
    fixed, late = steps(repository, {FIX: "TOTAL = 1\n"}, copied)
    said = refusal(name, late, fixed, new)
    assert verdicts(repository, base, monkeypatch) == (said, said, [])


def test_a_copy_of_a_test_for_another_file_is_a_new_test(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    body = "\n\ndef test_tax():\n    assert total(0) == 1\n"
    old, new = moved_row(OLD), moved_row(NEW).replace(FIX, FEE)
    base = steps(
        repository,
        {
            FIX: "TOTAL = 0\n",
            FEE: "FEE = 0\n",
            OLD: f"from src.app import total{body}",
            PLAN: fix_plan(old),
        },
    )[0]
    fixed, copied = steps(
        repository,
        {FEE: "FEE = 1\n"},
        {PLAN: fix_plan(f"{old}\n{new}"), NEW: f"from src.fee import total{body}"},
    )
    said = refusal("test_tax", copied, fixed, NEW)
    assert verdicts(repository, base, monkeypatch) == (said, said, [])


def calc_start(root: Path) -> str:
    """A release that holds the unfixed file and a test gate."""
    gates = json.loads(SHIPPING) | {"packages": [_python_group()], "shared": []}
    return steps(
        root,
        {
            "hard-eng.gates.json": json.dumps(gates),
            CALC: "def total(x):\n    return x\n",
        },
    )[0]


def calc_requests(root: Path) -> list[str]:
    """Three requests, each squashed or in order; the second holds a test, its row and its fix in one commit, and the third changes the same file."""
    row = f"- [ ] Regression: the total; `{CALC}` → `{CALC_TEST}::"
    test = "from src.calc import total\n\n\ndef test_one():\n    assert total(1) == 2\n"
    more = "\n\ndef test_zero():\n    assert total(0) == 1\n"
    fixed = "def total(x):\n    return x + 1\n"
    made = steps(
        root,
        {PLAN: fix_plan(f"{row}test_one`")},
        {CALC_TEST: test},
        {CALC: "def total(x):\n    return x + 1 if x else 0\n"},
        {
            PLAN: fix_plan(f"{row}test_one`\n{row}test_zero`"),
            CALC_TEST: test + more,
            CALC: fixed,
        },
        {CALC: f"{fixed}\n# later request\n"},
    )
    _write_py_report(root, CALC_TEST, ["test_one", "test_zero"])
    return made


def release_of(root: Path, monkeypatch: pytest.MonkeyPatch, forge: str) -> str:
    """The last release on `forge`, and a release request of its shipping base."""
    last_release(root, BASE_REPOSITORY if forge == "github" else ORIGIN)
    main = calc_start(root)
    git(root, "update-ref", "refs/remotes/origin/main", main)
    if forge == "github":
        ci_target(monkeypatch)
    else:
        gitlab_request(monkeypatch)
    return main


@pytest.mark.parametrize("forge", ["github", "gitlab"])
def test_a_release_request_makes_no_repair_of_a_landed_row(
    repository: Path, monkeypatch: pytest.MonkeyPatch, forge: str
) -> None:
    main = release_of(repository, monkeypatch, forge)
    made = calc_requests(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", made[-1])
    assert verdicts(repository, main, monkeypatch) == ("", "", [("test_one", made[2])])
    assert _ordered_red(repository, main, [_python_group()]) == []


def test_a_join_makes_no_repair_of_a_landed_row(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    calc_start(repository)
    default, develop = develop_beside(repository)
    default_tip(repository, calc_requests(repository)[-1])
    join(repository, default, develop)
    assert verdicts(repository, develop, monkeypatch) == ("", "", [])
    assert _ordered_red(repository, develop, [_python_group()]) == []


@pytest.mark.parametrize("where", ["github", "gitlab", "join"])
def test_an_own_repair_row_after_landed_work_is_still_a_repair(
    repository: Path, monkeypatch: pytest.MonkeyPatch, where: str
) -> None:
    landed = ({PLAN: fix_plan()}, {TEST: TAX}, {FIX: "TOTAL = 1\n"})
    if where == "join":
        steps(repository, {FIX: "TOTAL = 0\n"})
        default, base = develop_beside(repository)
        made = steps(repository, *landed)
        default_tip(repository, made[-1])
        join(repository, default, base)
    else:
        base = release_of(repository, monkeypatch, where)
        made = steps(repository, *landed)
        git(repository, "update-ref", "refs/remotes/origin/develop", made[-1])
    repair = steps(
        repository,
        {FIX: "TOTAL = 2\n"},
        {PLAN: fix_plan(f"{REGRESSION}\n{SECOND}"), TEST: TAX + TWO},
        {FIX: "TOTAL = 3\n"},
    )[-1]
    replays = [("test_tax", made[2]), ("test_two", repair)]
    assert verdicts(repository, base, monkeypatch) == (
        "",
        "",
        replays[1:] if where == "join" else replays,
    )


@pytest.mark.parametrize("where", ["github", "gitlab", "join"])
def test_a_moved_test_that_landed_keeps_its_replay(
    repository: Path, monkeypatch: pytest.MonkeyPatch, where: str
) -> None:
    held = {FIX: "TOTAL = 0\n", OLD: TAX, PLAN: fix_plan(moved_row(OLD))}
    default = ""
    if where == "join":
        steps(repository, held)
        default, base = develop_beside(repository)
    else:
        release_of(repository, monkeypatch, where)
        base = steps(repository, held)[0]
        git(repository, "update-ref", "refs/remotes/origin/main", base)
    move = {OLD: "\n", NEW: TAX, PLAN: fix_plan(moved_row(NEW))}
    fixed = steps(repository, move, {FIX: "TOTAL = 1\n"})[1]
    if where == "join":
        default_tip(repository, fixed)
        join(repository, default, base)
    else:
        git(repository, "update-ref", "refs/remotes/origin/develop", fixed)
    assert verdicts(repository, base, monkeypatch) == ("", "", [("test_tax", fixed)])


HEX = {
    "3a9b1c2": False,
    "3A9B1C2": False,
    "a" * 40: False,
    "3a9b1c": True,
    "a" * 41: True,
    "3a9b1c2.py": True,
    "src/3a9b1c2": True,
    "3a9b1cg": True,
}


@pytest.mark.parametrize("held", ["no", "on disk", "deleted by the branch"])
def test_a_commit_id_on_a_regression_row_is_no_file(
    repository: Path, held: str
) -> None:
    words = " ".join(f"`{word}`" for word in HEX)
    base = steps(
        repository, {FIX: "TOTAL = 0\n", **{w: "x\n" for w in HEX if held != "no"}}
    )[0]
    steps(repository, {PLAN: fix_plan(f"{REGRESSION} {words}")}, {TEST: TAX})
    if held == "deleted by the branch":
        git(repository, "rm", "-q", "--", *HEX)
        commit(repository, "remove the files")
    steps(repository, {FIX: "TOTAL = 1\n"})
    with keeping("references"):
        full_order_problem(repository, base)
        found = regression_red.regression_candidates(repository, base)
    kept = {word for word, is_file in HEX.items() if is_file or held != "no"}
    assert [c.files for c in found] == [frozenset({FIX} | kept)]
