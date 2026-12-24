"""#1825: an update records what it can of a coverage reader that its failing tests gate blocks, the update PR check derives the same, and both say which gate was blocked."""

import json
import sys
from collections import Counter
from pathlib import Path
from types import ModuleType
from typing import override

import debt
import fallow_settings
import pytest
import resolved_settings
import update
from conftest import commit, gate, git
from debt import Record
from gate_config import DEBT_FILE, SOURCE_FILE, Gate, Group
from run_recap import Failures
from test_basic_mode import no_provisioning
from test_debt_schedule import made_up_release
from test_debt_update import answers
from test_fallow_preview import FALLOW
from test_gate_speed import packages
from update_runner import UPDATE_BRANCH

KEY = "web/fallow"
TESTS = gate("tests", "", role="tests")
DEAD = ["src/First.ts:N unused_types First", "src/Second.ts:N unused_types Second"]
COMPLEX = (
    "src/tangle.ts:N complexity tangle (exceeded cyclomatic; "
    "cyclomatic N, coverage_source istanbul)"
)
BY_HAND = "src/Added.ts:N unused_types Added"
CHANGED_FLAG = {"b": "--quiet", "c": "--no-cache"}
TESTS_LINE = (
    "HE-DEBT-SHRINK-ONLY: web/tests changed in this release and fails in a way "
    "hard-eng.debt.json cannot record; fix it on this branch"
)
ONLY_FREE = (
    "web/fallow was blocked because web/tests failed. Only its findings that need no "
    "coverage count. Its new complexity findings are missing from hard-eng.debt.json."
)
KEPT_LINES = (
    "web/fallow was blocked because web/tests failed. Its new findings are missing "
    "from hard-eng.debt.json. Its recorded lines stay."
)
MISSING = (
    "web/fallow was blocked because web/tests failed. Its findings are missing from "
    "hard-eng.debt.json."
)
NAMED_CAUSE = (
    "HE-DEBT-SHRINK-ONLY: the update's hard-eng.debt.json differs from this scan only "
    "in web/fallow, which could not be scanned in full because web/tests failed. Fix "
    "web/tests first"
)
NO_RECORD = (
    "HE-DEBT-SHRINK-ONLY: the update has no hard-eng.debt.json and lacks 2 lines this "
    "scan finds. `python3 .hooks/hard-eng.py adopt --update` records nothing while "
    "web/tests fails; fix web/tests, then run it on this branch"
)


def fallow_report(dead: list[str], source: str | None) -> str:
    """Dead code, and with a coverage `source` one function over the cyclomatic limit."""
    found = [{"path": f"src/{n}.ts", "export_name": n, "line": 3} for n in dead]
    tangle = {"path": "src/tangle.ts", "line": 5, "name": "tangle", "cyclomatic": 30}
    measured = {**tangle, "exceeded": "cyclomatic", "coverage_source": source}
    return json.dumps(
        {
            "kind": "combined",
            "check": {
                "total_issues": len(found),
                "summary": {"total_issues": len(found)},
                "unused_types": found,
            },
            "dupes": {"clone_groups": [], "stats": {}},
            "health": {"findings": [measured] if source else []},
        }
    )


def package(path: str, checks: list[object], *needs: str) -> dict[str, object]:
    return {"path": path, "depends_on": list(needs), "checks": checks}


class Project:
    """An installed project whose tests gate fails while `broken` exists, with a Fallow gate that reads its coverage."""

    def __init__(
        self,
        runner: ModuleType,
        root: Path,
        monkeypatch: pytest.MonkeyPatch,
        held: list[str] | None = None,
    ) -> None:
        self.runner, self.root, self.monkeypatch = runner, root, monkeypatch
        self.broken, self.complex = root / "broken", root / "complex"
        self.fake_tools()
        git(root, "config", "user.name", "Fixture")
        git(root, "config", "user.email", "fixture@example.invalid")
        (root / ".hooks").mkdir(exist_ok=True)
        (root / ".hooks/tool_setup.py").write_text(
            "TOOL_VERSIONS: dict[str, str] = {}\n"
        )
        (root / ".gitignore").write_text("coverage/\nbroken\ncomplex\n")
        self.broken.touch()
        self.gates(FALLOW["command"])
        (root / SOURCE_FILE).write_text(json.dumps({"revision": "a" * 40}))
        if held:
            record = Record({KEY: Counter(held)}, {}, [(len(held), 0)])
            (root / DEBT_FILE).write_text(record.text())
        commit(root, "installed")
        git(root, "branch", "-M", "main")

    def fake_tools(self) -> None:
        real_command = self.runner.prepare_command
        real_run = self.runner.run_limited_gate

        def prepare(group: Group, ran: Gate, *arguments: object) -> list[str]:
            if not ran["name"].startswith("fallow"):
                return real_command(group, ran, *arguments)
            coverage = "estimated" if "preview" in ran["name"] else "istanbul"
            source = coverage if self.complex.exists() else None
            report = fallow_report(["First", "Second"], source)
            return [sys.executable, "-c", f"print({report!r});raise SystemExit(1)"]

        def run(group: Group, ran: Gate, *arguments: object, **named: object) -> bool:
            if ran["name"] != "tests":
                return real_run(group, ran, *arguments, **named)
            return self.broken.exists()

        patch = self.monkeypatch.setattr
        patch(self.runner, "prepare_command", prepare)
        patch(self.runner, "run_limited_gate", run)
        patch(self.runner, "judge_settings", no_provisioning)
        patch(self.runner, "provision_tools", no_provisioning)
        patch(resolved_settings, "judge_before_run", no_provisioning)
        patch(update, "verified_revision", answers(True))
        patch(update, "check_scaffold_update", answers(False))
        for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
            self.monkeypatch.delenv(name, raising=False)

    def gates(self, command: list[str]) -> None:
        report = {**FALLOW["report"], "stdout": True}
        fallow = {**FALLOW, "command": command, "report": report}
        packages(
            self.root,
            self.monkeypatch,
            *self.groups(fallow, {**FALLOW, "report": report}),
        )

    def groups(self, fallow: object, same: object) -> list[dict[str, object]]:
        """`same`: the Fallow gate of a package whose gates the release leaves as they are."""
        del same
        return [package("web", [TESTS, fallow])]

    def update(self, revision: str) -> str:
        """An update branch whose release changed the Fallow gate, with the waiting mark."""
        base = git(self.root, "rev-parse", "main")
        git(self.root, "switch", "-qC", UPDATE_BRANCH, "main")
        before = debt.load_record(self.root) or Record({}, {}, [])
        mark = Record(before.gates, before.rules, before.schedules, "main")
        (self.root / DEBT_FILE).write_text(mark.text())
        (self.root / SOURCE_FILE).write_text(json.dumps({"revision": revision * 40}))
        self.gates([*FALLOW["command"], CHANGED_FLAG[revision]])
        commit(self.root, "Update Hard Eng to the next release")
        made_up_release(self.monkeypatch, frozenset({"hard-eng.gates.json"}))
        return base

    def adopt(self) -> list[str]:
        debt.OUTPUTS.clear()
        assert self.runner.adopt(update=True) == 0
        record = debt.load_record(self.root)
        assert record is not None
        return sorted(record.gates.get(KEY, {}))

    def amend(self) -> None:
        git(self.root, "add", "-A", "--", DEBT_FILE)
        git(self.root, "commit", "-q", "--amend", "--no-edit", "--allow-empty")

    def recorded(self) -> str:
        """An update whose record holds the preview's lines; the base it is judged from."""
        base = self.update("b")
        assert self.adopt() == DEAD
        self.amend()
        return base

    def recorded_in_full(self) -> str:
        """An update recorded with a complexity finding while the tests passed; they fail from now on."""
        self.complex.touch()
        self.broken.unlink()
        base = self.update("b")
        assert self.adopt() == sorted([*DEAD, COMPLEX])
        self.amend()
        self.broken.touch()
        return base

    def check(self, base: str) -> int:
        debt.OUTPUTS.clear()
        return self.runner.check(base=base, verify_plan=False)

    def refusal(self, base: str) -> str:
        with pytest.raises(Failures) as refused:
            self.check(base)
        return str(refused.value)


class OtherReader(Project):
    """A second package, checked with the first one, whose own Fallow gate the release does not change."""

    @override
    def groups(self, fallow: object, same: object) -> list[dict[str, object]]:
        return [*super().groups(fallow, same), package("lib", [TESTS, same], "web")]


class NeedsLib(Project):
    """The failing tests gate belongs to a package that the update does not reach, so the check runs the Fallow gate without it."""

    @override
    def groups(self, fallow: object, same: object) -> list[dict[str, object]]:
        return [package("lib", [TESTS]), package("web", [fallow], "lib")]


def test_an_update_record_with_a_failing_tests_gate_is_the_one_its_check_derives(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = Project(runner, tmp_path, monkeypatch)
    base = project.recorded()
    assert project.refusal(base) == TESTS_LINE


@pytest.mark.parametrize(
    ("updating", "preview", "line"),
    [(True, True, ONLY_FREE), (True, False, KEPT_LINES), (False, True, MISSING)],
    ids=["update", "update-with-no-preview", "not-an-update"],
)
def test_the_recording_step_names_each_blocked_gate(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    updating: bool,
    preview: bool,
    line: str,
) -> None:
    project = Project(runner, tmp_path, monkeypatch, held=[DEAD[0]])
    if updating:
        project.update("b")
    else:
        git(tmp_path, "switch", "-qc", "work")
    if not preview:
        monkeypatch.setattr(fallow_settings, "names_coverage", answers(True))
    capsys.readouterr()
    debt.OUTPUTS.clear()
    assert runner.adopt(update=updating) == 0
    assert line in capsys.readouterr().out.splitlines()


def test_the_check_names_the_failed_tests_gate_where_adopt_would_change_nothing(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = Project(runner, tmp_path, monkeypatch)
    base = project.recorded_in_full()
    refused = project.refusal(base)
    assert refused.splitlines() == [TESTS_LINE, NAMED_CAUSE]
    assert "adopt --update" not in refused
    assert project.adopt() == sorted([*DEAD, COMPLEX])


def test_a_record_that_lacks_the_preview_lines_gets_them_from_the_printed_command(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = Project(runner, tmp_path, monkeypatch, held=[COMPLEX])
    base = project.update("b")
    lacking = Record({KEY: Counter([COMPLEX])}, {}, [(1, 0)])
    (tmp_path / DEBT_FILE).write_text(lacking.text())
    project.amend()
    refused = project.refusal(base)
    assert (
        "lacks 2 it finds; run `python3 .hooks/hard-eng.py adopt --update`" in refused
    )
    assert project.adopt() == sorted([*DEAD, COMPLEX])
    project.amend()
    assert project.refusal(base) == TESTS_LINE


def test_a_check_that_the_release_already_proved_derives_the_same_lines(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = Project(runner, tmp_path, monkeypatch)
    base = project.recorded()
    debt.OUTPUTS.clear()
    with pytest.raises(Failures) as refused:
        runner.adopt(judged=base)
    assert str(refused.value) == TESTS_LINE


def test_a_later_update_with_passing_tests_records_the_full_gate(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = Project(runner, tmp_path, monkeypatch)
    project.complex.touch()
    project.update("b")
    assert project.adopt() == DEAD
    project.amend()
    git(tmp_path, "switch", "-q", "main")
    git(tmp_path, "merge", "-q", "--ff-only", UPDATE_BRANCH)
    project.broken.unlink()
    project.update("c")
    assert project.adopt() == sorted([*DEAD, COMPLEX])


@pytest.mark.parametrize(
    ("added", "words"),
    [(BY_HAND, "holds 1 line a fresh scan does not find"), (COMPLEX, NAMED_CAUSE)],
    ids=["dead-code", "complexity"],
)
def test_a_failing_tests_gate_adds_no_line_that_a_passing_run_would_not(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    added: str,
    words: str,
) -> None:
    project = Project(runner, tmp_path, monkeypatch)
    base = project.update("b")
    failing = project.adopt()
    project.broken.unlink()
    assert set(failing) <= set(project.adopt())
    project.broken.touch()
    record = debt.load_record(tmp_path)
    assert record is not None
    record.gates[KEY][added] = 1
    record.schedules = [(record.lines(), 0)]
    (tmp_path / DEBT_FILE).write_text(record.text())
    project.amend()
    assert words in project.refusal(base)


def test_a_reader_with_no_preview_keeps_its_recorded_lines(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = Project(runner, tmp_path, monkeypatch, held=[DEAD[0]])
    monkeypatch.setattr(fallow_settings, "names_coverage", answers(True))
    base = project.update("b")
    assert project.adopt() == [DEAD[0]]
    project.amend()
    assert project.refusal(base) == TESTS_LINE


def test_the_check_names_no_command_where_an_update_with_no_record_cannot_adopt(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    project = Project(runner, tmp_path, monkeypatch)
    base = project.update("b")
    (tmp_path / DEBT_FILE).unlink()
    project.amend()
    assert project.refusal(base).splitlines() == [TESTS_LINE, NO_RECORD]
    debt.OUTPUTS.clear()
    assert runner.adopt(update=True) == 1
    refused = "These checks must pass before adoption; fix them first: web/tests"
    assert refused in capsys.readouterr().out.splitlines()
    assert not (tmp_path / DEBT_FILE).exists()
    project.broken.unlink()
    assert project.adopt() == DEAD


def test_a_blocked_gate_that_the_release_did_not_change_brings_no_command_back(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = OtherReader(runner, tmp_path, monkeypatch)
    held = Record({"lib/fallow": Counter([DEAD[0]])}, {}, [(1, 0)])
    (tmp_path / DEBT_FILE).write_text(held.text())
    commit(tmp_path, "recorded")
    base = project.recorded_in_full()
    recorded = (tmp_path / DEBT_FILE).read_text()
    assert project.refusal(base).splitlines() == [TESTS_LINE, NAMED_CAUSE]
    project.adopt()
    assert (tmp_path / DEBT_FILE).read_text() == recorded


@pytest.mark.parametrize("preview", [True, False], ids=["preview", "no-preview"])
def test_a_check_that_does_not_run_the_failing_tests_gate_derives_the_same_lines(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    preview: bool,
) -> None:
    project = NeedsLib(runner, tmp_path, monkeypatch, held=[DEAD[0]])
    project.complex.touch()
    if not preview:
        monkeypatch.setattr(fallow_settings, "names_coverage", answers(True))
    base = project.update("b")
    assert project.adopt() == (DEAD if preview else [DEAD[0]])
    project.amend()
    assert project.refusal(base) == TESTS_LINE.replace("web/tests", "lib/tests")
