"""With suites left to CI, a failed lockfile gate owes only the proofs that need its install."""

import json
from pathlib import Path
from typing import TypedDict

import gate_config
import gate_schedule
import process_group
import pytest
from gate_times import gate_key
from plan_order import RegressionCandidate

import proof_owner

TESTS = {"one": "one/tests/test_one.py", "two": "two/tests/test_two.py"}


class Shape(TypedDict, total=False):
    language: str
    depends: bool
    lockless: bool
    generated: bool


def candidate(path: str) -> RegressionCandidate:
    return RegressionCandidate(path, "test_x", "test_x", frozenset({"x.py"}), "fix")


def project(
    root: Path,
    language: str = "python",
    depends: bool = False,
    lockless: bool = False,
    generated: bool = False,
) -> list[gate_config.Group]:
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
    if lockless:
        del packages[1]["checks"][0]
    if generated:
        packages[1]["checks"].insert(1, command("generate", "generated"))
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"packages": packages, "shared": []})
    )
    for test in TESTS.values():
        (root / test).parent.mkdir(parents=True, exist_ok=True)
        (root / test).write_text("def test_x(): ...\n")
    text = (root / "hard-eng.gates.json").read_text()
    return gate_config.config_groups(gate_config.parse_config(text))


def run(
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    packages: list[gate_config.Group],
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

    def found(*_: object) -> tuple[list[RegressionCandidate], None]:
        return [candidate(path) for path in paths], None

    def proofs(_root: Path, cands: list[RegressionCandidate], *_: object) -> list[str]:
        reached.extend(cand.path for cand in cands)
        return []

    monkeypatch.setattr(proof_owner, "_full_order_candidates", found)
    monkeypatch.setattr(proof_owner, "_ci_proofs", proofs)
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
        (["one"], {ONE: False, TWO: True}, {"lockless": True}, []),
        (["one"], {ONE: False}, {"lockless": True}, []),
        (["one"], {ONE: True, TWO: True}, {}, SECOND),
        (["two"], {ONE: True, TWO: True}, {}, [TESTS["one"]]),
        (["one"], {ONE: False, TWO: False}, {"generated": True}, []),
        (["one"], {ONE: False}, {"generated": True}, []),
        (["one"], {ONE: False, TWO: True}, {"generated": True}, SECOND),
        (["one"], {ONE: False, "go:two": True}, {}, []),
        (["one"], {TWO: True}, {"depends": True}, []),
    ],
    ids=[
        "first-failed",
        "second-failed",
        "second-generate-failed",
        "second-install-did-not-run",
        "both-failed",
        "second-depends-on-first",
        "unsupported-language",
        "second-has-no-lockfile-gate",
        "no-lockfile-gate-and-no-mark",
        "failed-gate-with-a-passed-mark",
        "failed-second-gate-with-a-passed-mark",
        "second-lock-and-generate-failed",
        "second-with-generate-did-not-run",
        "second-with-generate-passed",
        "mark-of-another-language",
        "second-depends-on-first-without-a-mark",
    ],
)
def test_only_a_proof_with_its_own_passed_install_runs(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    failed: list[str],
    installs: dict[str, bool],
    shape: Shape,
    reached: list[str],
) -> None:
    packages = project(
        tmp_path,
        language=shape.get("language", "python"),
        depends=shape.get("depends", False),
        lockless=shape.get("lockless", False),
        generated=shape.get("generated", False),
    )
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


def test_a_lockfile_gate_that_this_run_lacks_owes_the_proof(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A workspace member is granted by the lockfile gate of a root that was not selected."""
    packages = project(tmp_path)
    elsewhere = {"name": "lockfiles", "role": "lockfiles", "command": ["root"]}
    granted = proof_owner.service_grants

    def grants(
        root: Path, group: gate_config.Group
    ) -> dict[str, list[gate_config.Gate]]:
        own = granted(root, group)
        if group["path"] != "two":
            return own
        return {"lockfiles": [*own["lockfiles"], elsewhere]}

    monkeypatch.setattr(proof_owner, "service_grants", grants)
    installs = {ONE: False, TWO: True}
    assert run(tmp_path, monkeypatch, packages, ["one"], installs, BOTH) == []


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


@pytest.mark.parametrize("dropped", [True, False])
def test_the_checks_that_a_failed_lockfile_gate_drops_are_told(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], dropped: bool
) -> None:
    lint: gate_config.Gate = {"name": "lint", "role": "lint", "command": ["lint"]}
    groups = project(tmp_path, generated=True)
    for group in groups:
        kept = [gate for gate in group["checks"] if gate["role"] != "tests"]
        group["checks"] = [*kept, lint] if dropped else kept
    ran: list[str] = []

    def check(group: gate_config.Group, gate: gate_config.Gate) -> bool:
        ran.append(f"{group['path']}/{gate['role']}")
        return ran[-1] == "one/lockfiles"

    checks = [(group, gate) for group in groups for gate in group["checks"]]
    gate_schedule.CI_LEAVES.set()
    try:
        gate_schedule.run_checks(checks, check, groups, report_root=tmp_path)
    finally:
        gate_schedule.CI_LEAVES.clear()
    assert ran == ["one/lockfiles", "two/lockfiles", "two/generated"]
    line = "Dependency setup failed; of the remaining checks only the other installs and code generation run.\n"
    assert capsys.readouterr().out == (line if dropped else "")


def package(
    path: str, language: str = "javascript", needs: str = ""
) -> dict[str, object]:
    checks = [
        {"name": role, "role": role, "command": [role]}
        for role in ("lockfiles", "tests")
    ]
    return {
        "path": path,
        "language": language,
        "sources": ["src"],
        "depends_on": [needs] if needs else [],
        "checks": checks,
    }


@pytest.mark.parametrize(
    ("packages", "absent", "failed", "runs"),
    [
        ([package("app"), package("app/web")], "", "app", False),
        ([package("app", "deno"), package("app/web")], "", "app", False),
        ([package("app"), package("app/a"), package("app/a/web")], "", "app", False),
        ([package("app"), package("app-two/web")], "", "app", True),
        ([package("app/web"), package("app/web/deep")], "", "app/web/deep", True),
        ([package("app", "python"), package("app/web")], "", "app", True),
        ([package("lib"), package("app/web", needs="lib")], "lib", "", False),
        ([package("lib"), package("app/web")], "lib", "", True),
    ],
    ids=[
        "node-reads-the-folder-above",
        "deno-shares-the-folder-above",
        "two-folders-above",
        "near-folder-name",
        "folder-below",
        "python-above",
        "dependency-not-in-this-run",
        "other-package-not-in-this-run",
    ],
)
def test_a_proof_that_can_read_an_unproved_install_is_owed(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    packages: list[dict[str, object]],
    absent: str,
    failed: str,
    runs: bool,
) -> None:
    """Node resolves a package from each folder above, and a dependency that this run did not select has no passed install."""
    every = [*packages, package("other", "python")]
    text = json.dumps({"packages": every, "shared": []})
    (tmp_path / "hard-eng.gates.json").write_text(text)
    folder = next(str(p["path"]) for p in packages if str(p["path"]).endswith("/web"))
    test = f"{folder}/src/x.test.ts"
    (tmp_path / test).parent.mkdir(parents=True)
    (tmp_path / test).write_text("test('test_x', () => {});\n")
    broken = failed or "other"
    groups = [
        group
        for group in gate_config.config_groups(gate_config.parse_config(text))
        if group["path"] != absent
    ]
    installs = {
        process_group.install_key(group): group["path"] != broken for group in groups
    }
    reached = run(tmp_path, monkeypatch, groups, [broken], installs, [test])
    assert reached == ([test] if runs else [])
