"""The debt record gives no false block and no false step: a stopped scan, a crashed gate, a hotfix and a mixed update."""

import json
from pathlib import Path
from unittest import mock

import debt
import debt_change
import plan_hotfix
import pytest
import update
from conftest import commit, default_policy, git
from gate_config import Gate, Group
from project_files import keeping
from shipping import ShippingPolicy
from test_debt import semgrep_gate
from test_debt_schedule import install, project, schedules
from test_plan_hotfix import (
    FIXED,
    FOLLOW,
    HOTFIX,
    default_tip,
    follow_up,
    hotfix,
    write,
)
from test_updates import select_release

__all__ = ["project"]

STOPPED = "Hard Eng: Semgrep was stopped at its limit"
PROGRESS = "Scanning 3 files tracked by git with 2 Code rules:"
TIMELESS = "and gave no times"
ADOPT = "`python3 .hooks/hard-eng.py adopt`"


def tool(name: str, role: str = "lint") -> Gate:
    return {"name": name, "role": role, "command": ["tool"]}


def package(*gates: Gate, path: str = ".") -> Group:
    return {"path": path, "checks": [*gates]}


def hold(
    root: Path,
    gates: dict[str, dict[str, int]],
    plan: tuple[int, int] | None = None,
) -> None:
    total = sum(sum(lines.values()) for lines in gates.values())
    first, prs = plan or (total, 0)
    kept: dict[str, object] = {
        "version": 1,
        "schedules": [{"total": first, "prs": prs}],
        "gates": gates,
        "rules": {},
    }
    (root / debt.DEBT_FILE).write_text(debt.parse(kept).text())


def adopt(root: Path, group: Group, outputs: dict[str, str]) -> int:
    return debt.record(root, [group], set(outputs), outputs)


@pytest.mark.parametrize(
    "log",
    [
        f"{PROGRESS}\n{STOPPED} {TIMELESS}; it was scanning 3 files\n",
        f"{STOPPED} {TIMELESS} and no file count\n",
    ],
    ids=["status lines", "nothing"],
)
def test_a_semgrep_gate_stopped_at_its_limit_is_not_compared_with_the_record(
    repository: Path, capsys: pytest.CaptureFixture[str], log: str
) -> None:
    security, group = semgrep_gate()
    hold(repository, {"./security": {"no-eval a.ts call(x)": 1}})
    before = (repository / debt.DEBT_FILE).read_bytes()
    assert debt.judge(repository, group, security, True, log) is True
    assert capsys.readouterr().out == ""
    assert (repository / debt.DEBT_FILE).read_bytes() == before


def test_a_finding_that_quotes_the_stop_line_is_still_judged(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    security, group = semgrep_gate()
    hold(repository, {"./security": {"no-eval a.ts call(x)": 1}})
    assert debt.judge(repository, group, security, True, f'a.py: "{STOPPED}"\n') is True
    assert "findings beyond hard-eng.debt.json" in capsys.readouterr().out


RUFF = "F{0} unused import\n --> a.py:{0}:1\n"


def test_adopt_prints_the_whole_output_of_each_gate_beyond_its_record(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    names = ("over", "at", "under", "other")
    group = package(*map(tool, names))
    hold(
        repository,
        {
            "./over": {"FN unused import": 1, "--> a.py:N:N": 1},
            "./at": {"at.py:N x": 1},
            "./under": {"under.py:N x": 1, "under.py:N y": 1},
            "./other": {"other.py:N x": 1},
        },
    )
    outputs = {
        "./over": RUFF.format(1) + RUFF.format(2),
        "./at": "at.py:7 x\n",
        "./under": "under.py:8 x\n",
        "./other": "other.py:3 x\nother.py:4 z\n",
    }
    assert adopt(repository, group, outputs) == 0
    said = capsys.readouterr().out
    for key, held, found in (("./over", 2, 4), ("./other", 1, 2)):
        heading = (
            f"{key}: hard-eng.debt.json holds {held} of its findings and this run "
            f"found {found}. The whole output of this run:\n"
        )
        assert said.count(heading + outputs[key]) == 1
        assert said.count(outputs[key]) == 1
    assert "./at" not in said and "at.py:7" not in said
    assert "./under" not in said and "under.py:8" not in said
    assert "Did not record 3 new findings in ./over, ./other;" in said


@pytest.mark.parametrize(
    ("runs", "shown"),
    [
        ({"./lint": "abcdef"}, {"./lint": 6}),
        ({"./lint": "abcde"}, {}),
        ({"./lint": "ab"}, {}),
        ({"./lint": "abcdef", "./types": "abcdefg"}, {"./lint": 6, "./types": 7}),
        ({"./lint": "az"}, {"./lint": 2}),
    ],
    ids=["over", "at", "under", "two gates", "fewer, but one is new"],
)
def test_adopt_shows_a_gate_by_its_new_lines(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    runs: dict[str, str],
    shown: dict[str, int],
) -> None:
    held = {f"o{letter}.py:N x": 1 for letter in "abcde"}
    hold(repository, {key: held for key in runs})
    outputs = {
        key: "".join(f"o{letter}.py:4 x\n" for letter in letters)
        for key, letters in runs.items()
    }
    group = package(tool("lint"), tool("types", "types"))
    assert adopt(repository, group, outputs) == 0
    said = capsys.readouterr().out
    assert said.count("The whole output of this run:") == len(shown)
    for key, found in shown.items():
        heading = (
            f"{key}: hard-eng.debt.json holds 5 of its findings and this run "
            f"found {found}. The whole output of this run:\n"
        )
        assert said.count(heading + outputs[key]) == 1


def test_adopt_names_the_place_and_rule_of_a_finding_that_only_the_report_holds(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    _, group = semgrep_gate()
    found = {
        "check_id": "no-eval",
        "path": "a.ts",
        "start": {"line": 41, "col": 1},
        "extra": {"lines": "call(x)", "message": "Do not call it", "severity": "ERROR"},
    }
    (repository / "semgrep.json").write_text(json.dumps({"results": [found]}))
    hold(repository, {"./security": {"old": 1}})
    assert adopt(repository, group, {"./security": ""}) == 0
    said = capsys.readouterr().out
    assert "holds 1 of its findings and this run found 1." in said
    assert "a.ts:41" in said and "no-eval" in said


@pytest.mark.parametrize(
    ("scanner", "log", "report"),
    [
        (False, "", None),
        (True, "Traceback: the scanner crashed\n", None),
        (True, "", None),
        (True, "Scan failed\n", "{"),
    ],
    ids=[
        "a build with no output",
        "a scan with no report",
        "a silent scan",
        "a scan with an unreadable report",
    ],
)
def test_a_failed_gate_with_no_readable_finding_is_a_gate_error(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    scanner: bool,
    log: str,
    report: str | None,
) -> None:
    gate = semgrep_gate()[0] if scanner else tool("build", "build")
    if report is not None:
        (repository / "semgrep.json").write_text(report)
    key = f"./{gate['name']}"
    group = package(gate)
    hold(repository, {key: {"a.ts:N old": 2}})
    assert adopt(repository, group, {key: log}) == 0
    said = capsys.readouterr().out
    assert (
        f"Gate error: {key} failed and its findings could not be read in full, so its "
        "recorded lines stay. `check` fails until the gate can run; then run `adopt` again.\n"
    ) in said
    assert "Did not record" not in said
    assert debt.load(repository) == {key: {"a.ts:N old": 2}}
    assert debt.judge(repository, group, gate, True, log) is True
    assert "recorded lines are fixed" not in capsys.readouterr().out


def test_a_gate_that_is_never_recorded_gets_no_gate_error(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    hold(repository, {"./lint": {"a.ts:N old": 1}})
    group = package(tool("lint"), tool("tests", "tests"))
    outputs = {"./lint": "a.ts:1 old\n", "./tests": "FAILED test_a\n"}
    assert adopt(repository, group, outputs) == 0
    said = capsys.readouterr().out
    assert said.startswith("Recorded 1 old findings")
    assert "./tests" not in said


@pytest.mark.parametrize(
    "log",
    [
        "HE-PERFORMANCE-SUITE: no suite here\n",
        "Performance tests must not be skipped\n",
    ],
)
def test_a_performance_run_that_was_not_judged_keeps_its_recorded_lines(
    repository: Path, capsys: pytest.CaptureFixture[str], log: str
) -> None:
    slow = {f"bench{letter} slow: N ms": 1 for letter in "ab"}
    hold(repository, {"./performance": slow})
    group = package(tool("performance", "performance"))
    assert adopt(repository, group, {"./performance": log}) == 0
    assert "Gate error: ./performance failed" in capsys.readouterr().out
    assert debt.load(repository) == {"./performance": slow}
    slow_run = "bencha slow: 7 ms\nbenchb slow: 9 ms\n"
    assert debt.judge(repository, group, group["checks"][0], True, slow_run) is False


def test_a_run_with_a_real_finding_gets_no_gate_error(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    hold(repository, {"./lint": {"a.ts:N old": 1}, "./types": {"b.ts:N old": 1}})
    group = package(tool("lint"), tool("types", "types"))
    outputs = {
        "./lint": "a.ts:9 next-frame-call-javascript\n",
        "./types": "b.ts:4 old\n",
    }
    assert adopt(repository, group, outputs) == 0
    assert "Gate error" not in capsys.readouterr().out
    assert debt.load(repository) == {"./types": {"b.ts:N old": 1}}


@pytest.mark.parametrize("held", [True, False], ids=["old record", "first record"])
def test_an_update_under_another_subject_is_refused_with_the_subject_it_needs(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    held: bool,
) -> None:
    source, target, _ = release
    if held:
        hold(target, {"./lint": TEN})
        commit(target, "record")
    base = git(target, "rev-parse", "HEAD")
    select_release(source, monkeypatch)
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", mock.Mock())
    (target / "package.json").write_text('{"name": "app"}\n')
    hold(target, {"./lint": TEN | {"new.py:N rule-k": 1}})
    need = "give it a subject that starts with `Update Hard Eng to `"

    def refusal() -> str:
        with pytest.raises(ValueError, match="HE-DEBT-SHRINK-ONLY") as refused:
            debt.require_shrink(target, base)
        return str(refused.value)

    git(target, "add", "-A")
    git(target, "commit", "-q", "--amend", "-m", "chore: update Hard Eng to b (#12)")
    assert need in refusal()
    if not held:
        (target / debt.DEBT_FILE).unlink()
        monkeypatch.setattr("plans.default_branch_point", mock.Mock(return_value=base))
        assert debt.record(target, [LINT], {"./lint"}, {"./lint": findings(TEN)}) == 1
        assert need in capsys.readouterr().out
        git(target, "checkout", "-q", "--", debt.DEBT_FILE)
    git(target, "reset", "-q", "--soft", "HEAD~1")
    git(target, "reset", "-q", "--", "package.json")
    git(target, "commit", "-qm", "Update Hard Eng to b")
    commit(target, "a project change beside the update")
    assert need not in refusal()


@pytest.mark.parametrize("mixed", [True, False])
def test_a_mixed_change_asks_for_no_release_in_the_debt_judge(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, mixed: bool
) -> None:
    source, target, _ = release
    base = git(target, "rev-parse", "HEAD")
    select_release(source, monkeypatch)
    update.update(target)
    if mixed:
        git(target, "reset", "-q", "--soft", base)
        (target / "package.json").write_text('{"name": "app"}\n')
        commit(target, "a project change beside the update")
    lookup = mock.Mock(side_effect=OSError("GitHub did not answer"))
    monkeypatch.setattr(update, "verified_revision", lookup)
    if mixed:
        assert debt_change.first_record_kind(target, base) == "other"
        assert lookup.call_count == 0
        return
    with pytest.raises(ValueError, match="when GitHub answers"):
        debt_change.first_record_kind(target, base)
    assert lookup.call_count == 1


TEN = {f"old.py:N rule-{letter}": 1 for letter in "abcdefghij"}
LINT = package(tool("lint"))


def findings(lines: dict[str, int]) -> str:
    return "".join(f"{line}\n".replace(":N", ":7") for line in lines)


def ten_on_main(root: Path) -> str:
    write(root, FIXED, "x = 0\n")
    hold(root, {"./lint": TEN})
    base = commit(root, "record")
    git(root, "switch", "-qc", "work")
    return base


def test_the_debt_lines_name_the_base_commit_and_its_count(
    project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    base = ten_on_main(project)
    write(project, "src/other.py", "y = 1\n")
    commit(project, "work")
    note = (
        f" The base commit {git(project, 'rev-parse', '--short', base)} holds 10 lines."
    )
    assert adopt(project, LINT, {"./lint": findings(TEN)}) == 0
    said = capsys.readouterr().out
    assert f"at most 9 may stay after this PR.{note}\n" in said
    with pytest.raises(ValueError, match="this PR must bring") as refused:
        debt.require_shrink(project, base)
    assert (
        f"it holds 10. Fix 1 more recorded findings, then run {debt.ADOPT}.{note}"
        in str(refused.value)
    )


def moves(root: Path, *steps: tuple[str, str]) -> None:
    for old, new in steps:
        (root / new).parent.mkdir(parents=True, exist_ok=True)
        git(root, "mv", old, new)


def hotfix_change(root: Path, case: str) -> str:
    """The base of a branch that holds the hotfix of `case`."""
    base = ten_on_main(root)
    header = "Hotfix: urgent" if case == "no quote" else ""
    write(root, HOTFIX, hotfix(header) if header else hotfix())
    write(root, FOLLOW, follow_up())
    lines = 260 if case == "over the cap" else 3
    write(root, FIXED, "".join(f"x = {n}\n" for n in range(lines)))
    tip = commit(root, "hotfix")
    if case == "stacked work":
        write(root, "features/stacked/PLAN.md", follow_up("Ready"))
        write(root, "src/b.py", "y = 1\n")
        commit(root, "a feature on the hotfix")
    if case in {"inherited", "edited", "moved", "follow-up"}:
        git(root, "branch", "-f", "main", tip)
        base = tip
        name, text = {
            "inherited": ("src/b.py", "y = 1\n"),
            "edited": (HOTFIX, hotfix() + "\nA later note.\n"),
            "moved": ("features/another-name/PLAN.md", hotfix()),
            "follow-up": (FOLLOW, follow_up("Ready")),
        }[case]
        if case == "moved":
            moves(root, (HOTFIX, name))
            text = text.replace("\n## ", "\nA later note.\n\n## ", 1)
        write(root, name, text)
        commit(root, case)
    return base


def test_a_valid_hotfix_keeps_each_schedule_and_counts_no_pr(project: Path) -> None:
    base = hotfix_change(project, "valid")
    assert adopt(project, LINT, {"./lint": findings(TEN)}) == 0
    assert schedules(project) == [(10, 0)]
    debt.require_shrink(project, base)
    hold(project, {"./lint": TEN | {"new.py:N rule-k": 1}}, (10, 0))
    with pytest.raises(ValueError, match="grew for ./lint"):
        debt.require_shrink(project, base)


@pytest.mark.parametrize(
    "case",
    [
        "over the cap",
        "no quote",
        "stacked work",
        "inherited",
        "edited",
        "moved",
        "follow-up",
    ],
)
def test_each_other_hotfix_branch_counts_as_before(project: Path, case: str) -> None:
    base = hotfix_change(project, case)
    with pytest.raises(ValueError, match="this PR must bring .* at most 9 lines"):
        debt.require_shrink(project, base)
    assert adopt(project, LINT, {"./lint": findings(TEN)}) == 0
    assert schedules(project) == [(10, 1)]


def grown(root: Path, name: str, header: str = "") -> None:
    text = (root / name).read_text()
    if header:
        text = text.replace(plan_hotfix.fields(text, "Hotfix")[0], header)
    notes = "".join(f"\nNote {n} of the later work on this plan.\n" for n in range(90))
    write(root, name, text + notes)


@pytest.mark.parametrize(
    "case",
    ["grown", "low rename limit", "copied", "not committed", "new line", "beside new"],
)
def test_a_landed_hotfix_plan_is_never_new_again(project: Path, case: str) -> None:
    hotfix_change(project, "valid")
    other, moved = "features/other/PLAN.md", "features/another-name/PLAN.md"
    write(project, other, follow_up() + "\nOther.\n")
    base = commit(project, "more plans")
    git(project, "branch", "-f", "main", base)
    if case == "copied":
        write(project, moved, hotfix())
        write(project, FOLLOW, follow_up("Ready"))
        write(project, FIXED, "x = 9\n")
    elif case == "not committed":
        (project / moved).parent.mkdir()
        (project / HOTFIX).rename(project / moved)
        assert adopt(project, LINT, {"./lint": findings(TEN)}) == 0
        assert schedules(project) == [(10, 1)]
    else:
        moves(project, (HOTFIX, moved))
        grown(project, moved, '"a new line" — chat' if case == "new line" else "")
    if case == "low rename limit":
        git(project, "config", "diff.renameLimit", "1")
        moves(project, (other, "features/third/PLAN.md"))
        grown(project, "features/third/PLAN.md")
    if case == "beside new":
        write(project, "features/new/PLAN.md", hotfix('Hotfix: "new" — chat'))
    commit(project, case)
    with pytest.raises(ValueError, match="this PR must bring .* at most 9 lines"):
        debt.require_shrink(project, base)


@pytest.mark.parametrize("shipping", ["develop", "main"])
def test_a_landed_hotfix_brought_into_another_shipping_base_is_counted(
    project: Path, shipping_policy: ShippingPolicy, shipping: str
) -> None:
    gates: dict[str, object] = {
        "packages": [],
        "shared": [],
        "shipping": shipping_policy,
    }
    shipping_policy["base"] = shipping
    write(project, "hard-eng.gates.json", json.dumps(gates))
    commit(project, "gates")
    base = hotfix_change(project, "valid")
    landed = git(project, "rev-parse", "HEAD")
    write(project, "src/more.py", "z = 1\n")
    default_tip(project, commit(project, "later work on the default branch"))
    git(project, "switch", "-qC", "bring", landed)
    if shipping == "main":
        debt.require_shrink(project, base)
        return
    with pytest.raises(ValueError, match="this PR must bring .* at most 9 lines"):
        debt.require_shrink(project, base)


def push_to_main(root: Path, landing: str) -> None:
    git(root, "switch", "-q", "main")
    git(root, "merge", "-q", landing, "work")
    if landing == "--squash":
        commit(root, "hotfix")
    default_tip(root, git(root, "rev-parse", "HEAD"))


@pytest.mark.parametrize("landing", ["--ff-only", "--no-ff", "--squash"])
def test_the_push_run_of_a_landed_hotfix_counts_no_pr(
    project: Path, landing: str
) -> None:
    base = hotfix_change(project, "valid")
    push_to_main(project, landing)
    debt.require_shrink(project, base)


@pytest.mark.parametrize("case", ["over the cap", "no quote", "follow-up"])
def test_the_push_run_of_each_other_change_counts_as_before(
    project: Path, case: str
) -> None:
    base = hotfix_change(project, case)
    push_to_main(project, "--no-ff")
    with pytest.raises(ValueError, match="this PR must bring .* at most 9 lines"):
        debt.require_shrink(project, base)


def test_a_branch_that_only_brings_a_landed_hotfix_is_counted(project: Path) -> None:
    base = hotfix_change(project, "valid")
    default_tip(project, git(project, "rev-parse", "HEAD"))
    write(project, FIXED, "x = 9\n")
    commit(project, "work on the landed hotfix")
    with pytest.raises(ValueError, match="this PR must bring .* at most 9 lines"):
        debt.require_shrink(project, base)


def test_the_debt_rule_reads_the_hotfix_verdict_of_the_plan_check(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = hotfix_change(project, "valid")
    walk = mock.Mock(wraps=plan_hotfix.stacked_start)
    monkeypatch.setattr(plan_hotfix, "stacked_start", walk)
    with keeping("references"):
        plan_hotfix.hotfix_problem(project, base)
        debt.require_shrink(project, base)
    assert walk.call_count == 1


def shipped_from_develop(root: Path, record: bool = True) -> str:
    """The tip of `main` in a project whose pull requests land in `develop`."""
    policy = {**default_policy(), "base": "develop"}
    gates: dict[str, object] = {"packages": [], "shared": [], "shipping": policy}
    write(root, "hard-eng.gates.json", json.dumps(gates))
    write(root, "package.json", '{"dependencies": {"left-pad": "1.0.0"}}\n')
    write(root, FIXED, "x = 0\n")
    if record:
        hold(root, {"./lint": TEN})
    base = commit(root, "app")
    default_tip(root, base)
    for name in ("work", "develop"):
        git(root, "switch", "-qc", name)
    git(root, "update-ref", "refs/remotes/origin/develop", base)
    return base


def change(root: Path, kind: str) -> None:
    if kind == "bump":
        write(root, "package.json", '{"dependencies": {"left-pad": "1.0.1"}}\n')
        return
    name, line = {
        "hotfix": (HOTFIX, plan_hotfix.fields(hotfix(), "Hotfix")[0]),
        "second hotfix": ("features/second/PLAN.md", '"the second" — chat'),
    }[kind]
    named = f"`{FIXED}`, `{debt.DEBT_FILE}`"
    write(root, name, hotfix(f"Hotfix: {line}").replace(f"`{FIXED}`", named))
    write(root, FOLLOW, follow_up())
    write(root, FIXED, f"x = '{kind}'\n")


def develop_pr(root: Path, kind: str, left: dict[str, int] = TEN) -> None:
    """A pull request into `develop` that `adopt` and the check pass, and that counts none."""
    base = git(root, "rev-parse", "origin/develop")
    change(root, kind)
    before = schedules(root)
    assert adopt(root, LINT, {"./lint": findings(left)}) == 0
    assert schedules(root) == before
    commit(root, kind)
    debt.require_shrink(root, base)
    git(root, "update-ref", "refs/remotes/origin/develop", "HEAD")


def first_record_in_develop(root: Path) -> None:
    base = git(root, "rev-parse", "HEAD")
    install(root, "b" * 40)
    hold(root, {"./lint": TEN})
    commit(root, "Update Hard Eng")
    debt.require_shrink(root, base)
    git(root, "update-ref", "refs/remotes/origin/develop", "HEAD")


def ci_run(monkeypatch: pytest.MonkeyPatch, event: str, branch: str) -> None:
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    monkeypatch.setenv("GITHUB_EVENT_NAME", event)
    name = "GITHUB_REF_NAME" if event == "push" else "GITHUB_BASE_REF"
    monkeypatch.setenv(name, branch)


NINE = dict(list(TEN.items())[1:])
RELEASES = {
    "a hotfix that fixes a line, then a bump": (True, ("hotfix", "bump")),
    "two hotfixes": (True, ("hotfix", "second hotfix")),
    "a first record, then a hotfix": (False, ("hotfix",)),
    "a first record, then a bump": (False, ("bump",)),
}


@pytest.mark.parametrize("run", ["local", "pull request", "--no-ff", "--squash"])
@pytest.mark.parametrize(("record", "kinds"), RELEASES.values(), ids=RELEASES)
def test_a_release_that_carries_uncounted_changes_counts_no_pr(
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    record: bool,
    kinds: tuple[str, ...],
    run: str,
) -> None:
    base = shipped_from_develop(project, record)
    if not record:
        first_record_in_develop(project)
    for kind in kinds:
        develop_pr(project, kind, NINE if "bump" in kinds else TEN)
    if run != "local":
        git(project, "switch", "-q", "main")
        write(project, "src/main_only.py", "z = 1\n")
        base = commit(project, "work that only main holds")
        git(project, "merge", "-q", run if run[0] == "-" else "--no-ff", "develop")
        if run == "--squash":
            commit(project, "release")
        event = "pull_request" if run == "pull request" else "push"
        ci_run(monkeypatch, event, "main")
        if event == "push":
            default_tip(project, git(project, "rev-parse", "HEAD"))
    for full in (False, True):
        debt.require_shrink(project, base, full=full)


@pytest.mark.parametrize("landing", ["--no-ff", "--squash"])
def test_the_push_run_of_a_hotfix_that_landed_beside_develop_counts_no_pr(
    project: Path, monkeypatch: pytest.MonkeyPatch, landing: str
) -> None:
    base = shipped_from_develop(project)
    git(project, "switch", "-q", "work")
    change(project, "hotfix")
    commit(project, "hotfix")
    push_to_main(project, landing)
    ci_run(monkeypatch, "push", "main")
    debt.require_shrink(project, base)


def test_a_valid_hotfix_that_raises_a_schedule_is_refused(project: Path) -> None:
    base = hotfix_change(project, "valid")
    hold(project, {"./lint": TEN}, (20, 0))
    with pytest.raises(ValueError, match="this PR must bring .* at most 9 lines"):
        debt.require_shrink(project, base)


def uncounted_in_develop(root: Path) -> str:
    base = shipped_from_develop(root)
    for kind in ("hotfix", "bump"):
        develop_pr(root, kind)
    return base


@pytest.mark.parametrize("moved", ["develop", "main"])
def test_a_release_counts_no_pr_after_a_branch_moved_on(
    project: Path, monkeypatch: pytest.MonkeyPatch, moved: str
) -> None:
    write(project, "src/both.py", "".join(f"v{n} = 1\n" for n in range(20)))
    uncounted_in_develop(project)
    both = (project / "src/both.py").read_text()
    write(project, "src/both.py", both.replace("v0 = 1", "v0 = 2"))
    commit(project, "work in develop")
    git(project, "update-ref", "refs/remotes/origin/develop", "HEAD")
    git(project, "switch", "-q", "main")
    if moved == "main":
        write(project, "src/both.py", both.replace("v19 = 1", "v19 = 2"))
        commit(project, "work in main")
    base = git(project, "rev-parse", "HEAD")
    git(project, "merge", "-q", "--no-ff", "develop")
    ci_run(monkeypatch, "pull_request" if moved == "main" else "push", "main")
    if moved == "develop":
        git(project, "switch", "-q", "develop")
        write(project, "src/both.py", both)
        hold(project, {"./lint": NINE}, (10, 1))
        commit(project, "a counted pull request")
        git(project, "update-ref", "refs/remotes/origin/develop", "HEAD")
        git(project, "switch", "-q", "main")
    debt.require_shrink(project, base)


@pytest.mark.parametrize("run", ["pull request", "--no-ff", "--squash"])
@pytest.mark.parametrize("work", ["new file", "same file", "merge commit", "alone"])
def test_a_release_with_work_of_its_own_is_counted(
    project: Path, monkeypatch: pytest.MonkeyPatch, work: str, run: str
) -> None:
    base = uncounted_in_develop(project)
    if work == "alone":
        git(project, "switch", "-qC", "develop", base)
    if work == "merge commit":
        git(project, "switch", "-qC", "side", "develop~1")
        write(project, "src/side.py", "s = 1\n")
        commit(project, "side")
        git(project, "switch", "-q", "develop")
        git(project, "merge", "-q", "--no-ff", "--no-commit", "side")
    write(project, "package.json" if work == "same file" else "src/own.py", "{}\n")
    commit(project, "work that develop does not hold")
    git(project, "switch", "-q", "main")
    git(project, "merge", "-q", run if run[0] == "-" else "--no-ff", "develop")
    if run == "--squash":
        commit(project, "release")
    ci_run(monkeypatch, "pull_request" if run == "pull request" else "push", "main")
    with pytest.raises(ValueError, match="this PR must bring .* at most 9 lines"):
        debt.require_shrink(project, base)


@pytest.mark.parametrize("event", ["pull_request", "push"])
def test_a_run_for_the_integration_branch_still_counts_its_pr(
    project: Path, monkeypatch: pytest.MonkeyPatch, event: str
) -> None:
    uncounted_in_develop(project)
    base = git(project, "rev-parse", "HEAD")
    write(project, "src/own.py", "y = 1\n")
    commit(project, "plain work")
    git(project, "update-ref", "refs/remotes/origin/develop", "HEAD")
    ci_run(monkeypatch, event, "develop")
    with pytest.raises(ValueError, match="this PR must bring .* at most 9 lines"):
        debt.require_shrink(project, base)


def test_work_that_landed_on_a_default_shipping_base_is_counted_with_no_ci(
    project: Path, shipping_policy: ShippingPolicy
) -> None:
    gates: dict[str, object] = {
        "packages": [],
        "shared": [],
        "shipping": shipping_policy,
    }
    write(project, "hard-eng.gates.json", json.dumps(gates))
    base = ten_on_main(project)
    write(project, "src/own.py", "y = 1\n")
    default_tip(project, commit(project, "plain work"))
    with pytest.raises(ValueError, match="this PR must bring .* at most 9 lines"):
        debt.require_shrink(project, base)


@pytest.mark.parametrize("held", ["in develop", "only here"])
@pytest.mark.parametrize(
    ("lines", "plan", "refusal"),
    [
        (TEN | {"new.py:N rule-k": 1}, (10, 0), "grew for ./lint"),
        (TEN, (20, 0), "this PR must bring .* at most 9 lines"),
    ],
    ids=["a grown line", "a raised schedule"],
)
def test_a_release_with_more_debt_than_its_base_is_refused(
    project: Path,
    held: str,
    lines: dict[str, int],
    plan: tuple[int, int],
    refusal: str,
) -> None:
    base = uncounted_in_develop(project)
    hold(project, {"./lint": lines}, plan)
    commit(project, "more debt")
    if held == "in develop":
        git(project, "update-ref", "refs/remotes/origin/develop", "HEAD")
    with pytest.raises(ValueError, match=refusal):
        debt.require_shrink(project, base)


@pytest.mark.parametrize("case", ["own work", "a line develop fixed", "own record"])
def test_a_first_record_beside_work_that_develop_does_not_hold_is_refused(
    project: Path, case: str
) -> None:
    base = shipped_from_develop(project, record=False)
    if case == "own record":
        write(project, "src/own.py", "y = 1\n")
        commit(project, "plain work")
        install(project, "b" * 40)
        hold(project, {"./lint": TEN})
        commit(project, "Update Hard Eng")
    else:
        first_record_in_develop(project)
        develop_pr(project, "hotfix", NINE)
        if case == "own work":
            write(project, "src/own.py", "y = 1\n")
        else:
            hold(project, {"./lint": TEN})
        commit(project, case)
    with pytest.raises(ValueError, match="holds the Hard Eng update alone"):
        debt.require_shrink(project, base)


@pytest.mark.parametrize("event", ["pull_request", "push"])
def test_a_landed_hotfix_brought_into_develop_by_ci_is_counted(
    project: Path, monkeypatch: pytest.MonkeyPatch, event: str
) -> None:
    base = shipped_from_develop(project)
    git(project, "switch", "-q", "work")
    change(project, "hotfix")
    landed = commit(project, "hotfix")
    write(project, "src/more.py", "z = 1\n")
    default_tip(project, commit(project, "later work on the default branch"))
    git(project, "switch", "-qC", "bring", landed)
    ci_run(monkeypatch, event, "develop")
    with pytest.raises(ValueError, match="this PR must bring .* at most 9 lines"):
        debt.require_shrink(project, base)
