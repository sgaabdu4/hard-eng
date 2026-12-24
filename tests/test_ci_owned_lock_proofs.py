"""With suites left to CI, a failed lockfile gate owes only the proofs that need its install."""

import json
from pathlib import Path

import gate_config
import gate_schedule
import process_group
import proof_owner
import pytest
from gate_times import gate_key
from plan_order import RegressionCandidate

TESTS = {"one": "one/tests/test_one.py", "two": "two/tests/test_two.py"}


def candidate(path: str) -> RegressionCandidate:
    return RegressionCandidate(path, "test_x", "test_x", frozenset({"x.py"}), "fix")


def project(root: Path, language: str = "python", depends: bool = False) -> list:
    def command(name: str, role: str) -> dict[str, object]:
        return {"name": f"{role}", "role": role, "command": [name]}

    packages = [
        {
            "path": path,
            "language": "python" if path == "one" else language,
            "sources": ["src"],
            "depends_on": ["one"] if depends and path == "two" else [],
            "checks": [command("lock", "lockfiles"), command("run", "tests")],
        }
        for path in TESTS
    ]
    (root / "hard-eng.gates.json").write_text(json.dumps({"packages": packages, "shared": []}))
    for test in TESTS.values():
        (root / test).parent.mkdir(parents=True, exist_ok=True)
        (root / test).write_text("def test_x(): ...\n")
    return packages


def run(
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    packages: list,
    failed: list[str],
    installs: dict[str, bool],
    paths: list[str],
) -> list[str]:
    """The tests that go on to their proof; the test gates are left out, as with suites left to CI."""
    reached: list[str] = []
    groups: list[gate_config.Group] = [
        {**group, "checks": [c for c in group["checks"] if c["role"] != "tests"]}
        for group in packages
    ]
    lost = [
        gate_key(group, gate, None)
        for group in groups
        for gate in group["checks"]
        if group["path"] in failed
    ]
    monkeypatch.setattr(
        proof_owner,
        "_full_order_candidates",
        lambda *_: ([candidate(path) for path in paths], None),
    )
    monkeypatch.setattr(
        proof_owner,
        "_ci_proofs",
        lambda _root, cands, *_: reached.extend(c.path for c in cands) or [],
    )
    monkeypatch.setattr(process_group, "INSTALLS", installs)
    monkeypatch.setattr(proof_owner, "INSTALLS", installs)
    monkeypatch.setattr("sys.argv", ["check"])
    gate_schedule.CI_LEAVES.set()
    try:
        assert proof_owner.check_regressions(root, "base", groups, lost, None) == []
    finally:
        gate_schedule.CI_LEAVES.clear()
    return reached


ONE, TWO = "python:one", "python:two"
BOTH = [TESTS["one"], TESTS["two"]]
SECOND = [TESTS["two"]]


@pytest.mark.parametrize(
    ("failed", "installs", "shape", "reached"),
    [
        (["one"], {ONE: False, TWO: True}, {}, SECOND),
        (["two"], {ONE: True, TWO: False}, {}, [TESTS["one"]]),
        (["one"], {ONE: False, TWO: False}, {}, []),
        (["one"], {ONE: False}, {}, []),
        (["one", "two"], {ONE: False, TWO: False}, {}, []),
        (["one"], {ONE: False, TWO: True}, {"depends": True}, []),
        (["one"], {ONE: False, "go:two": True}, {"language": "go"}, []),
    ],
    ids=[
        "first-failed",
        "second-failed",
        "second-generate-failed",
        "second-install-did-not-run",
        "both-failed",
        "second-depends-on-first",
        "unsupported-language",
    ],
)
def test_only_a_proof_with_its_own_passed_install_runs(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    failed: list[str],
    installs: dict[str, bool],
    shape: dict,
    reached: list[str],
) -> None:
    packages = project(tmp_path, **shape)
    stray = "tests/test_stray.py"
    paths = [*BOTH, stray]
    assert run(tmp_path, monkeypatch, packages, failed, installs, paths) == reached
    printed = capsys.readouterr().out
    reason = "a lockfile gate failed in this check"
    for path in paths:
        owed = any(
            reason in line and f"`{path}::test_x`" in line
            for line in printed.splitlines()
        )
        assert owed is (path not in reached)


def test_with_no_failed_lockfile_gate_each_proof_goes_on(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    packages = project(tmp_path)
    paths = [*BOTH, "tests/test_stray.py"]
    assert run(tmp_path, monkeypatch, packages, [], {}, paths) == paths


def test_with_suites_left_to_ci_the_other_installs_still_run(tmp_path: Path) -> None:
    groups: list[gate_config.Group] = [
        {**group, "checks": [c for c in group["checks"] if c["role"] != "tests"]}
        for group in project(tmp_path)
    ]
    ran: list[str] = []

    def install(group: gate_config.Group, gate: gate_config.Gate) -> bool:
        ran.append(group["path"])
        failed = group["path"] == "one"
        key = process_group.install_key(group)
        process_group.note_install(key, gate["role"], failed)
        return failed

    checks = [(group, gate) for group in groups for gate in group["checks"]]
    process_group.INSTALLS.clear()
    gate_schedule.CI_LEAVES.set()
    try:
        gate_schedule.run_checks(checks, install, groups, report_root=tmp_path)
    finally:
        gate_schedule.CI_LEAVES.clear()
        process_group.INSTALLS.clear()
    assert ran == ["one", "two"]
