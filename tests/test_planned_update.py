"""A dependency update whose lock gains or loses entries needs a plan; with that plan it still owes no old debt fix."""

import sys
from pathlib import Path
from unittest.mock import Mock

import debt
import debt_change
import dependency_versions
import plans
import pytest
import ship_scope
from change_size import dependency_bump_needs_no_plan, size_verdict
from conftest import commit, git, init
from shipping import ShippingError
from test_debt_schedule import adopted, project, schedules

__all__ = ["project"]

LOCK = "package-lock.json"
ENTRIES = "app 1.0.0\nleft-pad 1.0.0\n  dep 1.0.0\nleaf 1.0.0\n"
GAINS = ENTRIES + "twig 1.0.0\n"
LOSES = ENTRIES.replace("leaf 1.0.0\n", "")
BOTH = ENTRIES.replace("leaf", "twig")
RANGE_FORM = ENTRIES.replace("  dep 1.0.0", "  dep ^1.0.0")
PLAN = "features/bump/PLAN.md"
OPEN_PLAN = "features/open/PLAN.md"
DONE_PLAN = "features/done/PLAN.md"
READY = "# Plan\n\nStatus: Ready\n"
OTHER = "# Other work\n\nStatus: Ready\n\nIt adds a screen.\n"
SOURCE = "src/app.py"


def manifest(version: str, more: str = "") -> str:
    return f'{{{more}"dependencies": {{"left-pad": "{version}"}}}}\n'


def pyproject(version: str) -> str:
    return f'[project]\nname = "app"\ndependencies = ["httpx=={version}"]\n'


def mcp(version: str) -> str:
    return (
        '{"mcpServers": {"marionette": {"command": "dart", '
        f'"args": ["run", "marionette_mcp@{version}"]}}}}}}\n'
    )


BASE = {
    "package.json": manifest("1.0.0"),
    LOCK: ENTRIES,
    "pyproject.toml": pyproject("1.0.0"),
    "uv.lock": ENTRIES,
    ".mcp.json": mcp("1.0.0"),
    ".github/package-lock.json": ENTRIES,
    "AGENTS.md": "# Rules\n",
    SOURCE: "VALUE = 1\n",
}
HELD_PLANS = {OPEN_PLAN: OTHER, DONE_PLAN: OTHER.replace("Ready", "Complete")}
BUMPED = {"package.json": manifest("1.0.1"), PLAN: READY}


def write(root: Path, files: dict[str, str | None]) -> None:
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if text is None:
            path.unlink()
        else:
            path.write_text(text)


def changed(
    tmp_path: Path,
    files: dict[str, str | None],
    held: dict[str, str] | None = None,
) -> tuple[Path, str]:
    root = tmp_path / "repo"
    init(root)
    write(root, {**BASE, **(held or {})})
    base = commit(root, "base").strip()
    write(root, files)
    return root, base


@pytest.mark.parametrize("lock", [GAINS, LOSES, BOTH], ids=["gains", "loses", "both"])
@pytest.mark.parametrize("planned", [False, True], ids=["no plan", "plan"])
def test_a_lock_that_gains_or_loses_entries_still_needs_a_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, lock: str, planned: bool
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    files: dict[str, str | None] = {"package.json": manifest("1.0.1"), LOCK: lock}
    if planned:
        files[PLAN] = READY
    root, base = changed(tmp_path, files)
    assert not dependency_bump_needs_no_plan(root, base, set(files))
    if not planned:
        with pytest.raises(ValueError, match="applicable PLAN.md"):
            plans.validate_plans(root, base=base)


EXEMPT: dict[str, dict[str, str | None]] = {
    "gains an entry": {**BUMPED, LOCK: GAINS},
    "loses an entry": {**BUMPED, LOCK: LOSES},
    "gains and loses": {**BUMPED, LOCK: BOTH},
    "changed range form": {**BUMPED, LOCK: RANGE_FORM},
    "lock of any content": {**BUMPED, LOCK: "{{{ not a lock\n"},
    "uv": {"pyproject.toml": pyproject("1.0.1"), "uv.lock": GAINS, PLAN: READY},
    "root note and debt file": {
        **BUMPED,
        LOCK: GAINS,
        "README.md": "# Renamed\n",
        "hard-eng.debt.json": "{}\n",
    },
    "added lock": {**BUMPED, "yarn.lock": ENTRIES},
    "removed lock": {**BUMPED, LOCK: None},
    "no plan": {"package.json": manifest("1.0.1"), LOCK: GAINS},
    "plan of this change at the root": {
        "package.json": manifest("1.0.1"),
        LOCK: GAINS,
        "PLAN.md": READY,
    },
    "own plan at its final state": {
        "package.json": manifest("1.0.1"),
        LOCK: GAINS,
        PLAN: READY.replace("Ready", "Complete"),
    },
    "lock by lines alone, no plan": {LOCK: ENTRIES.replace("1.0.0", "1.0.1")},
}
OWES: dict[str, dict[str, str | None]] = {
    "lock alone beside a plan": {LOCK: GAINS, PLAN: READY},
    "lock by lines alone beside a plan": {
        LOCK: ENTRIES.replace("1.0.0", "1.0.1"),
        PLAN: READY,
    },
    "plan alone": {PLAN: READY},
    "manifest with more than versions": {
        **BUMPED,
        "package.json": manifest("1.0.1", '"scripts": {"x": "y"}, '),
        LOCK: GAINS,
    },
    "source file": {**BUMPED, LOCK: GAINS, SOURCE: "VALUE = 2\n"},
    "rule file": {**BUMPED, LOCK: GAINS, "AGENTS.md": "# Other rules\n"},
    "other document": {**BUMPED, LOCK: GAINS, "docs/guide.md": "# Guide\n"},
    "lock under a protected folder": {**BUMPED, ".github/package-lock.json": GAINS},
    "MCP file": {**BUMPED, LOCK: GAINS, ".mcp.json": mcp("1.0.1")},
    "new manifest": {**BUMPED, "tools/package.json": manifest("1.0.0")},
    "file with only the name of a plan": {
        **BUMPED,
        LOCK: GAINS,
        "features/notes/PLAN.md": "# Notes\n",
    },
    "plan name outside the plan folders": {
        **BUMPED,
        LOCK: GAINS,
        "docs/PLAN.md": READY,
    },
    "finished plan of other work": {
        **BUMPED,
        LOCK: GAINS,
        DONE_PLAN: OTHER.replace("Ready", "Complete") + "A new line.\n",
    },
    "open plan of other work, layout only": {
        **BUMPED,
        LOCK: GAINS,
        OPEN_PLAN: OTHER.replace("\n\nIt adds", "\n\n\nIt adds"),
    },
    "removed plan of other work": {**BUMPED, LOCK: GAINS, OPEN_PLAN: None},
    "open plan that the base holds": {
        "package.json": manifest("1.0.1"),
        LOCK: GAINS,
        OPEN_PLAN: OTHER + "It also moves a version.\n",
    },
    "lock name under the skill folder": {
        **BUMPED,
        ".agents/skill-sources/uv.lock": GAINS,
    },
}


@pytest.mark.parametrize("name", [*EXEMPT, *OWES])
def test_the_debt_rule_takes_only_the_planned_update_form(
    tmp_path: Path, name: str
) -> None:
    root, base = changed(tmp_path, {**EXEMPT, **OWES}[name], HELD_PLANS)
    assert debt_change.dependency_bump(root, base, planned=True) is (name in EXEMPT)


def owes_no_tenth(project: Path, main: str) -> None:
    """The committed update owes nothing; other work beside it does."""
    debt.require_shrink(project, main)
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == [(2, 0)]
    write(project, {"module.py": "value = 1\n"})
    commit(project, "other work beside the update")
    with pytest.raises(ValueError, match="does not count this PR"):
        debt.require_shrink(project, main)


@pytest.mark.parametrize("lock", [GAINS, LOSES, BOTH], ids=["gains", "loses", "both"])
def test_an_update_with_its_plan_owes_no_tenth(project: Path, lock: str) -> None:
    write(project, {"package.json": manifest("1.0.0"), LOCK: ENTRIES})
    adopted(project)
    main = commit(project, "Update Hard Eng")
    git(project, "switch", "-qc", "bump")
    write(project, {**BUMPED, LOCK: lock})
    commit(project, "bump with its plan")
    owes_no_tenth(project, main)


UNREAD = {"deno.json": "{}\n", "setup.cfg": "[metadata]\n"}
VERSION_ONLY = "needs a plan unless only dependency versions change"
KEPT = ". A pull request with only a plan, version updates and lock files owes no debt fixes"
SCRIPTS = manifest("1.0.0", '"scripts": {"x": "y"}, ')
PAIR: dict[str, str | None] = {"package.json": manifest("1.0.1"), "bun.lock": GAINS}


def branched(
    tmp_path: Path,
    files: dict[str, str | None],
    plans_held: dict[str, str] | None = None,
) -> Path:
    """A feature branch that holds the change, not yet committed."""
    root = tmp_path / "repo"
    init(root)
    locks = {"pnpm-lock.yaml": ENTRIES, "bun.lock": ENTRIES, **UNREAD}
    write(root, {**BASE, **locks, **(plans_held or {})})
    commit(root, "base")
    git(root, "switch", "-qc", "update")
    write(root, files)
    return root


REFUSALS: dict[str, tuple[dict[str, str | None], str]] = {
    "uv pair": (
        {"pyproject.toml": pyproject("1.0.1"), "uv.lock": GAINS},
        f"it changes pyproject.toml, which {VERSION_ONLY}{KEPT}",
    ),
    "pnpm pair": (
        {"package.json": manifest("1.0.1"), "pnpm-lock.yaml": GAINS},
        f"it changes package.json, which {VERSION_ONLY}{KEPT}",
    ),
    "bun pair": (
        {"package.json": manifest("1.0.1"), "bun.lock": GAINS},
        f"it changes bun.lock, which {VERSION_ONLY}{KEPT}",
    ),
    "manifest alone": (
        {"package.json": SCRIPTS},
        f"it changes package.json, which {VERSION_ONLY}",
    ),
    "lock alone": ({"uv.lock": GAINS}, f"it changes uv.lock, which {VERSION_ONLY}"),
    "MCP file and lock": (
        {".mcp.json": mcp("1.0.1"), "uv.lock": GAINS},
        f"it changes uv.lock, which {VERSION_ONLY}",
    ),
    "unread deno manifest and lock": (
        {"deno.json": "{ }\n", "bun.lock": GAINS},
        f"it changes bun.lock, which {VERSION_ONLY}",
    ),
    "unread setup manifest and lock": (
        {"setup.cfg": "[options]\n", "uv.lock": GAINS},
        f"it changes uv.lock, which {VERSION_ONLY}",
    ),
    "pair beside a source file": (
        {"package.json": manifest("1.0.1"), "bun.lock": GAINS, SOURCE: "V = 2\n"},
        f"it changes bun.lock, which {VERSION_ONLY}",
    ),
}


@pytest.mark.parametrize(("files", "reason"), REFUSALS.values(), ids=REFUSALS)
def test_the_refusal_names_the_planned_update(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    files: dict[str, str | None],
    reason: str,
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root = branched(tmp_path, files)
    with pytest.raises(ValueError, match="applicable PLAN.md"):
        plans.validate_plans(root)
    printed = capsys.readouterr().out
    assert f"Size: big, because {reason}; a plan is needed." in printed
    assert max(len(sentence.split()) for sentence in printed.split(". ")) <= 20


@pytest.mark.parametrize(
    "other",
    [{SOURCE: "VALUE = 2\n"}, {"docs/guide.md": "# Guide\n"}],
    ids=["source file", "guide"],
)
def test_a_refusal_for_a_change_with_another_path_loads_no_version_rule(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, other: dict[str, str | None]
) -> None:
    """`develop` loads nothing for such a change; neither does the printed step."""
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root = branched(tmp_path, {**PAIR, **other})
    monkeypatch.delitem(sys.modules, "dependency_versions")
    with pytest.raises(ValueError, match="applicable PLAN.md"):
        plans.validate_plans(root)
    assert "dependency_versions" not in sys.modules


def test_one_update_passes_the_plan_check_and_owes_no_debt_cut(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, completed_plan: str
) -> None:
    """The printed step passes: a full plan beside the update, and nothing more."""
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    files: dict[str, str | None] = {
        "package.json": manifest("1.0.1"),
        LOCK: GAINS,
        PLAN: completed_plan,
    }
    root, base = changed(tmp_path, files)
    assert plans.validate_plans(root, base=base) == "Complete"
    assert debt_change.dependency_bump(root, base, planned=True)


def test_a_change_with_another_path_starts_no_process(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Every path is judged before any content, so no lock or manifest is read."""
    root, base = changed(tmp_path, {**BUMPED, LOCK: GAINS, SOURCE: "VALUE = 2\n"})
    read = Mock(side_effect=AssertionError)
    monkeypatch.setattr(dependency_versions, "versions_only", read)
    monkeypatch.setattr(dependency_versions, "update_versions_only", read)
    assert not debt_change.dependency_bump(root, base, planned=True)
    read.assert_not_called()


NO_PLAN = {"lock gains an entry": GAINS, "lock of any content": "{{{ not a lock\n"}


@pytest.mark.parametrize("lock", NO_PLAN.values(), ids=NO_PLAN)
def test_ship_still_needs_a_plan_for_a_changed_lock(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, lock: str
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root = branched(tmp_path, {"package.json": manifest("1.0.1"), LOCK: lock})
    commit(root, "bump")
    reason = f"it changes {LOCK}, which {VERSION_ONLY}{KEPT}"
    assert ship_scope.ship_size(root) == (False, reason)
    with pytest.raises(ShippingError, match="a big change needs a plan"):
        ship_scope.delivery_scope(root, None, [], True)


@pytest.mark.parametrize("lock", NO_PLAN.values(), ids=NO_PLAN)
def test_the_plan_check_still_needs_a_plan_for_the_same_change(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, lock: str
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    files: dict[str, str | None] = {"package.json": manifest("1.0.1"), LOCK: lock}
    root, base = changed(tmp_path, files)
    assert not dependency_bump_needs_no_plan(root, base, set(files))
    with pytest.raises(ValueError, match="applicable PLAN.md"):
        plans.validate_plans(root, base=base)


WALKED: dict[str, dict[str, str | None]] = {
    **EXEMPT,
    **OWES,
    **{name: files for name, (files, _) in REFUSALS.items()},
    **{
        f"{name}, no plan": {"package.json": manifest("1.0.1"), LOCK: lock}
        for name, lock in NO_PLAN.items()
    },
}
DEVELOP_REFUSED = (False, False, False)
DEVELOP_PASSED = {
    "lock by lines alone, no plan": (True, True, False),
    "plan alone": (True, False, True),
}


@pytest.mark.parametrize("name", WALKED)
def test_every_caller_outside_the_debt_rule_answers_as_develop(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name: str
) -> None:
    """What `develop` answered for `ship`, for the plan check and for the size."""
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    files = WALKED[name]
    root = branched(tmp_path, files, HELD_PLANS)
    base = git(root, "rev-parse", "HEAD").strip()
    commit(root, "change")
    answers = (
        ship_scope.ship_size(root)[0],
        dependency_bump_needs_no_plan(root, base, set(files)),
        size_verdict(root)[0],
    )
    assert answers == DEVELOP_PASSED.get(name, DEVELOP_REFUSED)


STEP_CASES: dict[str, dict[str, str | None]] = {
    **WALKED,
    "guide beside the update": {**PAIR, "docs/guide.md": "# Guide\n"},
    "root note beside the update": {**PAIR, "README.md": "# Renamed\n"},
    "more than versions, no plan": {"package.json": SCRIPTS, "bun.lock": GAINS},
}
PRINTED = {
    "gains an entry",
    "loses an entry",
    "gains and loses",
    "changed range form",
    "lock of any content",
    "uv",
    "root note and debt file",
    "no plan",
    "plan of this change at the root",
    "own plan at its final state",
    "uv pair",
    "pnpm pair",
    "bun pair",
    "lock gains an entry, no plan",
    "lock of any content, no plan",
    "root note beside the update",
}


@pytest.mark.parametrize("name", STEP_CASES)
def test_the_step_is_printed_only_where_the_debt_rule_takes_the_change(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name: str
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    files = STEP_CASES[name]
    root = branched(tmp_path, files, HELD_PLANS)
    base = git(root, "rev-parse", "HEAD").strip()
    assert (KEPT in size_verdict(root)[1]) is (name in PRINTED)
    if name in PRINTED:
        if not any(plans.is_plan_path(Path(path)) for path in files):
            write(root, {PLAN: READY})
        assert debt_change.dependency_bump(root, base, planned=True)


def test_a_verdict_on_a_commit_prints_no_step(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The step is judged on the files of the working tree, so a commit gets none."""
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root = branched(tmp_path, PAIR)
    base = git(root, "rev-parse", "HEAD").strip()
    commit(root, "change")
    assert KEPT not in size_verdict(root, revision="HEAD", tree=base)[1]
