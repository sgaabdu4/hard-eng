"""One run answers every child-step search from one index."""

from collections import Counter
from pathlib import Path

import plans
import pytest
from plan_parent import close_problem, steps
from project_files import keeping
from test_plan_parent import write


def plan_name(folder: str) -> str:
    return f"features/{folder}/PLAN.md"


def up(folder: str) -> str:
    return f"Parent: {plan_name(folder)}\n"


def brief_plan(
    root: Path, folder: str, lines: str = "", status: str = "Complete"
) -> None:
    write(root, plan_name(folder), f"# P\n\nStatus: {status}\n{lines}## Outcome\n")


def found(root: Path, asked: str, skipped: str = "") -> list[str] | str:
    invalid = frozenset(root / plan_name(folder) for folder in skipped.split())
    try:
        answer = steps(root, root / plan_name(asked), invalid)
    except ValueError as error:
        return str(error)
    return [step.parent.relative_to(root / "features").as_posix() for step in answer]


def closing(root: Path, folder: str) -> str | None:
    try:
        close_problem(root, root / plan_name(folder))
    except ValueError as error:
        return str(error)
    return None


def plan_reads(monkeypatch: pytest.MonkeyPatch) -> Counter[Path]:
    reads: Counter[Path] = Counter()
    read_text = Path.read_text

    def counted(path: Path, encoding: str | None = None) -> str:
        if path.name == "PLAN.md":
            reads[path] += 1
        return read_text(path, encoding)

    monkeypatch.setattr(Path, "read_text", counted)
    return reads


ONE_LINE = "plan needs one 'Parent:' line at most"
NO_PATH = "'Parent:' needs the parent plan's path"
TREE = {"a": "", "a/s": up("a")}
STEP_ROWS: dict[str, tuple[dict[str, str], str, str, list[str] | str]] = {
    "no plan": ({}, "a", "", []),
    "one plan": ({"a": ""}, "a", "", []),
    "no step": ({"a": "", "b": ""}, "a", "", []),
    "several in order": (
        TREE | {"a/z": up("a"), "a/b": up("a")},
        "a",
        "",
        ["a/b", "a/s", "a/z"],
    ),
    "nested": (TREE | {"a/s/t": up("a")}, "a", "", ["a/s", "a/s/t"]),
    "nearer parent": (TREE | {"a/s/t": up("a/s")}, "a", "", ["a/s"]),
    "below a step": (TREE | {"a/s/t": up("a/s")}, "a/s", "", ["a/s/t"]),
    "beside": ({"a": "", "a-2": up("a")}, "a", "", []),
    "itself": ({"a": up("a")}, "a", "", []),
    "names no plan": ({"a": "", "a/s": up("gone")}, "a", "", []),
    "names two": ({"a": "", "a/s": up("a").strip() + ", b\n"}, "a", "", []),
    "two lines": ({"a": "", "a/s": up("a") * 2}, "a", "", ONE_LINE),
    "empty line": ({"a": "", "a/s": "Parent:\n"}, "a", "", NO_PATH),
    "letter case": ({"a": "", "a/s": "Parent: Features/A/plan.md\n"}, "a", "", ["a/s"]),
    "invalid": (TREE | {"a/t": up("a")}, "a", "a/s", ["a/t"]),
    "bad invalid": ({"a": "", "a/s": "Parent:\n"}, "a", "a/s", []),
    "bad outside": ({"a": "", "b/s": "Parent:\n"}, "a", "", []),
    "first bad": ({"a": "", "a/s": up("a") * 2, "a/t": "Parent:\n"}, "a", "", ONE_LINE),
    "other first": (
        {"a": "", "a/s": "Parent:\n", "a/t": up("a") * 2},
        "a",
        "",
        NO_PATH,
    ),
    "same short name": (
        {"a/e": "", "a/e/s": up("a/e"), "b/e": "", "b/e/s": up("b/e")},
        "b/e",
        "",
        ["b/e/s"],
    ),
}


@pytest.mark.parametrize(
    ("plans_on_disk", "asked", "skipped", "expected"),
    STEP_ROWS.values(),
    ids=STEP_ROWS,
)
def test_the_child_steps_match_the_base_rule(
    repository: Path,
    plans_on_disk: dict[str, str],
    asked: str,
    skipped: str,
    expected: list[str] | str,
) -> None:
    for folder, lines in plans_on_disk.items():
        brief_plan(repository, folder, lines)
    with keeping("listings"):
        assert found(repository, asked, skipped) == expected
        assert found(repository, asked, skipped) == expected
    assert found(repository, asked, skipped) == expected


@pytest.mark.parametrize("step", ["Draft", "Ready", "Complete"])
@pytest.mark.parametrize("parent", ["Draft", "Ready", "Complete"])
def test_a_parent_closes_by_the_status_of_its_step(
    repository: Path, parent: str, step: str
) -> None:
    brief_plan(repository, "a", status=parent)
    brief_plan(repository, "a/s", up("a"), status=step)
    refused = parent == "Complete" and step != "Complete"
    expected = (
        f"step {plan_name('a/s')} is {step}; a parent closes after every step "
        "is Complete"
    )
    with keeping("listings"):
        assert closing(repository, "a") == (expected if refused else None)
        assert found(repository, "a") == ["a/s"]


def test_a_plan_changed_between_two_runs_gives_the_new_result(
    repository: Path,
) -> None:
    brief_plan(repository, "a")
    brief_plan(repository, "a/s", up("a"))
    with keeping("listings"):
        assert closing(repository, "a") is None
    brief_plan(repository, "a/s", up("a"), status="Draft")
    with keeping("listings"):
        assert "is Draft" in str(closing(repository, "a"))
    brief_plan(repository, "a/s")
    with keeping("listings"):
        assert found(repository, "a") == []
    brief_plan(repository, "a/s", up("a"))
    assert found(repository, "a") == ["a/s"]
    brief_plan(repository, "a/s")
    assert found(repository, "a") == []


def test_the_child_step_search_reads_each_plan_text_one_time(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    parents = [f"e{number}" for number in range(50)]
    for name in parents:
        brief_plan(repository, name)
        brief_plan(repository, f"{name}/s", up(name))
        brief_plan(repository, f"{name}/t", up(name))
    reads = plan_reads(monkeypatch)
    with keeping("listings"):
        assert [closing(repository, name) for name in parents] == [None] * 50
    assert (len(reads), max(reads.values())) == (150, 1)


def test_more_searches_in_one_run_list_and_open_no_more_plans(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    brief_plan(repository, "e")
    brief_plan(repository, "e/s", up("e"))
    brief_plan(repository, "e/t", up("e"))
    leaves = [f"leaf-{number}" for number in range(57)]
    for name in leaves:
        brief_plan(repository, name)
    reads = plan_reads(monkeypatch)
    listings: list[Path] = []
    plan_files = plans.plan_files

    def listed(root: Path) -> list[Path]:
        listings.append(root)
        return plan_files(root)

    monkeypatch.setattr(plans, "plan_files", listed)

    def cost(asked: list[str]) -> tuple[int, int]:
        reads.clear()
        listings.clear()
        with keeping("listings"):
            answers = [found(repository, name) for name in asked]
        assert answers[0] == ["e/s", "e/t"]
        return len(listings), reads.total()

    few = ["e", *leaves[:19]]
    many = [*few, "e", *leaves[19:38], "e", *leaves[38:]]
    assert (len(few), len(many)) == (20, 60)
    assert cost(many) == cost(few)
