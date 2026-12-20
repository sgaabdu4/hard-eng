"""The quick check runs only the fast gate roles."""

import json
import threading
from pathlib import Path
from types import ModuleType
from typing import IO, cast

import process_group
import pytest
from command_words import direct
from conftest import SOURCE, commit, configure, gate
from gate_config import Gate, Group
from reports import quick_groups

QUICK_ROLES = ("format", "lint", "types")
SLOW_ROLES = ("complexity", "dead-code", "custom")


def test_the_quick_check_runs_the_format_gate_of_the_shipped_texts() -> None:
    """A skill text that the formatter would change fails the quick check, and not first in CI."""
    shared = json.loads((SOURCE / "hard-eng.gates.json").read_text())["shared"]
    kept = quick_groups(SOURCE, [cast("Group", {"checks": shared})])[0]["checks"]
    assert "shipped-format" in {check["name"] for check in kept}


HOOK_TEXT_TESTS = (
    "tests/test_updates.py::test_installed_hooks_pass_react_doctor_command_input_rule",
    "tests/test_agent_hooks.py::test_installed_hooks_spell_out_no_claude_email_address",
)


def test_the_local_full_check_runs_the_tests_that_read_every_shipped_hook_file() -> (
    None
):
    """Installed projects scan the shipped hook files; no focused run picks these tests, and the quick and static checks stay fast."""
    packages = json.loads((SOURCE / "hard-eng.gates.json").read_text())["packages"]
    groups = cast("list[Group]", packages)

    def commands(chosen: list[Group]) -> str:
        return " ".join(" ".join(g["command"]) for c in chosen for g in c["checks"])

    local = commands(quick_groups(SOURCE, groups, quick=False, ci_owned=True))
    fast = commands(
        quick_groups(SOURCE, groups) + quick_groups(SOURCE, groups, static=True)
    )
    for test in HOOK_TEXT_TESTS:
        assert test in local and test not in fast
        path, _, name = test.partition("::")
        assert f"def {name}(" in (SOURCE / path).read_text()


def test_quick_set_leaves_out_slow_and_unlabelled_gates(runner: ModuleType) -> None:
    slow = [
        "tests",
        "performance",
        "complexity",
        "dead-code",
        "duplicates",
        "dependencies",
        "lockfiles",
        "vulnerabilities",
        "security",
        "secrets-history",
        "workflows",
        "shell",
        "custom",
    ]
    group: Group = {
        "path": ".",
        "checks": [{"name": role, "role": role, "command": ["x"]} for role in slow]
        + [{"name": "unlabelled", "command": ["x"]}],
    }
    marked = frozenset({process_group.install_key(group)})
    assert quick_groups(SOURCE, [group], installed=marked)[0]["checks"] == []


@pytest.mark.parametrize(
    ("quick", "expected"),
    [(True, QUICK_ROLES), (False, QUICK_ROLES + SLOW_ROLES)],
)
def test_quick_check_runs_only_the_fast_roles_and_plain_check_runs_all(
    runner: ModuleType, tmp_path: Path, quick: bool, expected: tuple[str, ...]
) -> None:
    configure(
        tmp_path,
        [
            gate(
                role,
                f"open({role!r}, 'w').close()",
                role=role,
                parallel=True,
            )
            for role in QUICK_ROLES + SLOW_ROLES
        ],
    )
    assert runner.check(quick=quick) == 0
    ran = {path.name for path in tmp_path.iterdir()} & set(QUICK_ROLES + SLOW_ROLES)
    assert ran == set(expected)


STATIC_ROLES = ("complexity", "dead-code", "duplicates", "dependencies")
TWISTY = "def f(a):\n" + "".join(
    f"    if a == {n}:\n        return {n}\n" for n in range(5)
)
OVER_LIMIT = (
    "import ast, sys; tree = ast.parse(open('src.py').read()); "
    "sys.exit(sum(isinstance(node, ast.If) for node in ast.walk(tree)) > 3)"
)


def test_a_static_check_runs_the_analyzer_roles_and_no_tests(
    runner: ModuleType, tmp_path: Path
) -> None:
    roles = QUICK_ROLES + STATIC_ROLES + ("tests", "custom")
    configure(
        tmp_path,
        [
            gate(role, f"open({role!r}, 'w').close()", role=role, parallel=True)
            for role in roles
        ],
    )
    assert runner.check(quick=True, static=True) == 0
    assert {path.name for path in tmp_path.iterdir()} & set(roles) == set(STATIC_ROLES)


def test_a_function_over_the_complexity_limit_fails_the_static_check_and_passes_the_quick_one(
    runner: ModuleType, tmp_path: Path
) -> None:
    (tmp_path / "src.py").write_text(TWISTY)
    configure(
        tmp_path,
        [
            gate("format", "pass", role="format", parallel=True),
            gate("complexity", OVER_LIMIT, role="complexity", parallel=True),
            gate(
                "tests", "open('tests-ran', 'w').close()", role="tests", parallel=True
            ),
        ],
    )
    assert runner.check(quick=True) == 0
    assert runner.check(quick=True, static=True) == 1
    assert not (tmp_path / "tests-ran").exists()
    (tmp_path / "src.py").write_text("def f(a):\n    return a\n")
    assert runner.check(quick=True, static=True) == 0


def test_the_own_lint_gate_checks_complexity_with_the_complexity_gate_limits() -> None:
    from gate_schedule import QUICK_ROLES as RUN_ROLES

    config = json.loads((SOURCE / "hard-eng.gates.json").read_text())
    gates = {
        check["name"]: check
        for group in [*config["packages"], {"checks": config["shared"]}]
        for check in group["checks"]
    }
    limits = gates["complexity"]["command"][-6:]
    assert gates["lint"]["role"] in RUN_ROLES
    assert gates["lint"]["command"][-8:] == [
        "--extend-select",
        "C901,PLR0912,PLR0915",
        *limits,
    ]


def template_packages(language: str, path: str) -> list[Group]:
    from gate_config import parse_config

    template = SOURCE / f".agents/skills/he/templates/hard-eng.{language}.json"
    return [
        {**group, "path": path}
        for group in parse_config(template.read_text()).get("packages", [])
    ]


FALLOW: Gate = next(
    check
    for check in template_packages("javascript", ".")[0]["checks"]
    if check.get("report", {}).get("type") == "fallow"
)
COVERAGE_MAP = '{"health": {"coverage": "coverage/coverage-final.json"}}'


def test_a_static_check_leaves_out_the_gates_that_need_the_tests_coverage(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    named: Gate = {
        **FALLOW,
        "name": "named-coverage",
        "command": [*FALLOW["command"], "--coverage", "coverage/coverage-final.json"],
    }
    attached: Gate = {**FALLOW, "command": [*FALLOW["command"], "--coverage=c.json"]}
    groups = [
        *template_packages("dart", "mobile"),
        *template_packages("javascript", "web"),
    ]
    groups.append({"path": "site", "checks": [named]})
    groups.append({"path": "docs", "checks": [attached]})
    kept = {
        (group["path"], check.get("report", {}).get("type")): check["command"]
        for group in quick_groups(tmp_path, groups, static=True)
        for check in group["checks"]
    }
    assert ("mobile", "dart-decimate") not in kept
    assert kept[("web", "fallow")] == FALLOW["command"]
    assert kept[("site", "fallow")] == kept[("docs", "fallow")] == FALLOW["command"]
    lines = capsys.readouterr().out.splitlines()
    assert lines == [
        (
            "Hard Eng: --static left out mobile/dead-code-duplicates: "
            "each needs the coverage that the tests gate writes, or is not one "
            "native scan without it. Run `check --full` to run them."
        )
    ]

    quick_groups(tmp_path, groups, quick=True)
    assert capsys.readouterr().out == ""


SCAN = " ".join(FALLOW["command"])
RUN = ["bun", "run", "check:fallow"]
TESTS = "bun test --coverage"
CHAIN = "bun run test:coverage && bun run scan"


def scripts(**named: str) -> dict[str, str]:
    return {"package.json": json.dumps({"scripts": named})}


@pytest.mark.parametrize(
    ("files", "command", "left"),
    [
        pytest.param({}, FALLOW["command"], False, id="plain"),
        pytest.param(
            {"fallow.toml": "[health]\nmaxCrap = 30\n"},
            FALLOW["command"],
            False,
            id="other-settings",
        ),
        pytest.param(
            {".fallowrc.json": COVERAGE_MAP}, FALLOW["command"], True, id="settings-map"
        ),
        pytest.param(
            {"ci/fallow.json": COVERAGE_MAP},
            [*FALLOW["command"], "-c", "ci/fallow.json"],
            True,
            id="named-config",
        ),
        pytest.param(
            {
                ".fallowrc.json": '{"extends": ["./base.json"]}',
                "base.json": '{"extends": "./root.json"}',
                "root.json": '{"health": {"maxCrap": 30}}',
            },
            FALLOW["command"],
            False,
            id="local-extends",
        ),
        pytest.param(
            {
                ".fallowrc.json": '{"extends": ["./base.json"]}',
                "base.json": COVERAGE_MAP,
            },
            FALLOW["command"],
            True,
            id="extends-map",
        ),
        pytest.param(
            {".fallowrc.json": '{"extends": ["https://example.com/fallow.json"]}'},
            FALLOW["command"],
            True,
            id="remote-extends",
        ),
        pytest.param(
            {".fallowrc.json": '{"extends": ["npm:@example/fallow-config"]}'},
            FALLOW["command"],
            True,
            id="unread-npm-extends",
        ),
        pytest.param(
            {".fallowrc.json": '{"extends": ["./base.json"]}'},
            FALLOW["command"],
            True,
            id="missing-extends",
        ),
        pytest.param(
            {"../.fallowrc.json": COVERAGE_MAP},
            FALLOW["command"],
            True,
            id="parent-map",
        ),
        pytest.param(
            {
                "../.fallowrc.json": COVERAGE_MAP,
                "fallow.toml": "[health]\nmaxCrap = 30\n",
            },
            FALLOW["command"],
            False,
            id="nearer-settings",
        ),
        pytest.param(
            {"fallow.toml": "[health]\nmaxCrap = 30\n", ".fallowrc.json": COVERAGE_MAP},
            FALLOW["command"],
            True,
            id="first-settings-name",
        ),
        pytest.param(
            {
                ".fallowrc.json": '{"health": {"maxCrap": 30}}',
                "fallow.toml": '[health]\ncoverage = "coverage/coverage-final.json"\n',
            },
            FALLOW["command"],
            False,
            id="ignored-settings-name",
        ),
        pytest.param(scripts(**{"check:fallow": SCAN}), RUN, False, id="script"),
        pytest.param(
            scripts(**{"check:fallow": CHAIN, "test:coverage": TESTS, "scan": SCAN}),
            RUN,
            True,
            id="script-chain",
        ),
        pytest.param(
            scripts(
                **{"check:fallow": f"{SCAN} --coverage coverage/coverage-final.json"}
            ),
            RUN,
            False,
            id="script-flag",
        ),
        pytest.param(
            {**scripts(**{"check:fallow": SCAN}), ".fallowrc.json": COVERAGE_MAP},
            RUN,
            True,
            id="script-settings-map",
        ),
        pytest.param({}, RUN, True, id="script-missing"),
        pytest.param(
            scripts(**{"check:fallow": SCAN}),
            ["bun", "--cwd=.", "run", "check:fallow"],
            True,
            id="script-cwd",
        ),
        pytest.param(
            scripts(**{"check:fallow": SCAN}),
            ["bun", "check:fallow"],
            True,
            id="implicit",
        ),
        pytest.param(
            scripts(**{"check:fallow": f"uv run --no-sync {SCAN}"}),
            RUN,
            True,
            id="script-uv",
        ),
    ],
)
def test_a_static_check_keeps_a_fallow_gate_only_when_it_names_no_coverage_file(
    tmp_path: Path, files: dict[str, str], command: list[str], left: bool
) -> None:
    for name, text in files.items():
        (tmp_path / "web" / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / "web" / name).write_text(text)
    direct(command, tmp_path / "web")
    group: Group = {"path": "web", "checks": [{**FALLOW, "command": command}]}
    kept = quick_groups(tmp_path, [group], static=True)[0]["checks"]
    assert (kept == []) is left
    if kept and command == RUN:
        assert kept[0]["command"][:1] == ["fallow"]
        assert not any(word.startswith("--coverage") for word in kept[0]["command"])


def test_a_quick_check_refuses_a_bad_plan_line_as_the_full_check_does(
    runner: ModuleType,
    tmp_path: Path,
    completed_plan: str,
    capsys: pytest.CaptureFixture[str],
) -> None:
    configure(tmp_path, [gate("format", "pass", role="format", parallel=True)])
    assert runner.check(quick=True) == 0
    bad = "- [x] Observe the configured command exit."
    (tmp_path / "PLAN.md").write_text(
        completed_plan.replace(
            "- [x] Observe the configured command exit → N/A — fixture plan has no product test.",
            bad,
        )
    )
    assert bad in (tmp_path / "PLAN.md").read_text()
    capsys.readouterr()
    for quick in (True, False):
        assert runner.check(quick=quick) == 1
        assert "Acceptance + steps line needs" in capsys.readouterr().err


@pytest.mark.parametrize(
    ("name", "text", "refusal"),
    [
        (".agents/skills/s/references/r.md", "y" * 36001, "has 36001 bytes; Codex"),
        ("src/long.py", "value = 1\n" * 1001, "1001"),
    ],
    ids=["skill-bytes", "module-lines"],
)
def test_a_quick_check_refuses_a_changed_file_over_its_size_limit(
    runner: ModuleType, tmp_path: Path, name: str, text: str, refusal: str
) -> None:
    configure(tmp_path, [gate("format", "pass", role="format", parallel=True)])
    with (tmp_path / ".git/config").open("a") as config:
        config.write("[user]\n\tname = Fixture\n\temail = fixture@example.invalid\n")
    commit(tmp_path, "base")
    assert runner.check(quick=True) == 0
    (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
    (tmp_path / name).write_text(text)
    with pytest.raises(ValueError, match=refusal):
        runner.check(quick=True)


def test_the_first_quick_check_in_a_checkout_runs_the_install_one_time(
    runner: ModuleType, tmp_path: Path
) -> None:
    install = "import os, sys; open('trace', 'a').write('x'); sys.exit(os.path.exists('broken'))"
    configure(
        tmp_path,
        [
            gate("install", install, role="lockfiles"),
            gate("format", "pass", role="format", parallel=True),
        ],
    )
    state = tmp_path / ".git/hard-eng-installed"

    def installs(*, quick: bool) -> tuple[int, int]:
        code = runner.check(quick=quick)
        return code, len((tmp_path / "trace").read_text())

    assert installs(quick=True) == (0, 1)
    assert installs(quick=True) == (0, 1)
    state.unlink()
    assert installs(quick=False) == (0, 2)
    assert installs(quick=True) == (0, 2)
    state.unlink()
    (tmp_path / "broken").touch()
    assert installs(quick=True) == (1, 3)
    assert installs(quick=True) == (1, 4)
    (tmp_path / "broken").unlink()
    assert installs(quick=True) == (0, 5)
    (tmp_path / "broken").touch()
    assert installs(quick=False) == (1, 6)
    assert installs(quick=True) == (1, 7)


def test_a_quick_check_generates_code_before_the_types_until_the_install_and_it_pass(
    runner: ModuleType, tmp_path: Path
) -> None:
    made = "import os, sys; open('trace', 'a').write('x'); open('made', 'w').close(); sys.exit(os.path.exists('broken'))"
    reads = "import os, sys; sys.exit(not os.path.exists('made'))"
    configure(
        tmp_path,
        [
            gate("install", "pass", role="lockfiles"),
            gate("codegen", made, role="generated"),
            gate("types", reads, role="types", parallel=True),
        ],
    )

    def generates() -> tuple[int, int]:
        code = runner.check(quick=True)
        return code, len((tmp_path / "trace").read_text())

    assert generates() == (0, 1)
    assert generates() == (0, 1)
    (tmp_path / ".git/hard-eng-installed").unlink()
    (tmp_path / "broken").touch()
    assert generates() == (1, 2)
    assert generates() == (1, 3)
    (tmp_path / "broken").unlink()
    assert generates() == (0, 4)
    assert generates() == (0, 4)


def test_an_install_marks_only_its_own_group_in_a_shared_folder(
    runner: ModuleType, tmp_path: Path
) -> None:
    install = cast(Gate, gate("install", "pass", role="lockfiles"))
    python, web = (
        cast(Group, {"path": ".", "language": language, "checks": [install]})
        for language in ("python", "javascript")
    )
    with (tmp_path / "lock").open("w+") as lock:
        before = process_group.read_installed(lock, tmp_path)
        assert runner.run_gate(python, install, 300, threading.Lock()) is False
        process_group.save_installed(lock, before, tmp_path)
        installed = process_group.read_installed(lock, tmp_path)
    kept = quick_groups(SOURCE, [python, web], installed=installed)
    assert [len(group["checks"]) for group in kept] == [0, 1]


def mark_install(tmp_path: Path, lock: IO[str], key: str) -> None:
    before = process_group.read_installed(lock, tmp_path)
    process_group.note_install(key, "lockfiles", False)
    process_group.save_installed(lock, before, tmp_path)
    assert process_group.read_installed(lock, tmp_path) == {key}


def test_a_changed_lock_file_drops_the_install_mark(tmp_path: Path) -> None:
    key = process_group.install_key({"path": "app", "language": "python"})
    package = tmp_path / "app"
    package.mkdir()
    (package / "uv.lock").write_text("one\n")
    with (tmp_path / "lock").open("w+") as lock:
        mark_install(tmp_path, lock, key)
        (package / "uv.lock").write_text("one\ntwo\n")
        assert process_group.read_installed(lock, tmp_path) == frozenset()


def test_a_removed_install_folder_drops_the_install_mark(tmp_path: Path) -> None:
    key = process_group.install_key({"path": "app", "language": "python"})
    package = tmp_path / "app"
    (package / ".venv").mkdir(parents=True)
    (package / "uv.lock").write_text("one\n")
    with (tmp_path / "lock").open("w+") as lock:
        mark_install(tmp_path, lock, key)
        (package / ".venv").rmdir()
        assert process_group.read_installed(lock, tmp_path) == frozenset()


def test_a_quick_check_installs_again_after_the_lock_file_of_a_group_with_no_language_changes(
    runner: ModuleType, tmp_path: Path
) -> None:
    """A workspace root that holds only its members has the install and no language."""
    configure(
        tmp_path,
        [
            gate("install", "open('trace', 'a').write('x')", role="lockfiles"),
            gate("format", "pass", role="format", parallel=True),
        ],
    )
    lock = tmp_path / "bun.lock"
    lock.write_text("one\n")

    def installs() -> int:
        assert runner.check(quick=True) == 0
        return len((tmp_path / "trace").read_text())

    assert installs() == 1
    assert installs() == 1
    lock.write_text("one\ntwo\n")
    assert installs() == 2
    assert installs() == 2


def test_a_passing_static_check_does_not_say_the_quick_checks_passed(
    runner: ModuleType, capsys: pytest.CaptureFixture[str]
) -> None:
    configure(runner.ROOT, [gate("passes", "print('ok')", role="complexity")])
    assert runner.check(plan_stage="Complete", quick=True, static=True) == 0
    shown = capsys.readouterr().out
    assert "Hard Eng: static checks passed" in shown
    assert "quick checks passed" not in shown


@pytest.mark.parametrize("quick", [True, False])
def test_the_full_and_quick_checks_run_their_gates_before_they_report_a_plan_refusal(
    runner: ModuleType, quick: bool, capsys: pytest.CaptureFixture[str]
) -> None:
    """#1028: a format fault shows in the same run as the plan refusal, and the run still fails."""
    plan = runner.ROOT / "PLAN.md"
    plan.write_text(plan.read_text().replace("Status: Complete", "Status: Draft"))
    configure(runner.ROOT, [gate("format", "raise SystemExit(1)", role="format")])
    assert runner.check(plan_stage="Complete", quick=quick) == 1
    shown = capsys.readouterr()
    assert "FAIL format" in shown.out
    assert "PLAN.md: plan is Draft; this check requires Complete" in shown.err
