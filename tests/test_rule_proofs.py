"""HE-REQUIREMENT-REGISTRY: each checked rule names its check and a fixture, and the check fails that fixture."""

import importlib
import json
from collections.abc import Callable
from pathlib import Path

import pytest
from conftest import SOURCE, commit, git, init
from requirement_registry import RULE_PROOFS, registry_entries
from test_send_limits import send_limit_report
from test_untrusted_input import UNTRUSTED, fake_tsc

Arguments = tuple[object, ...]
# Built so this file names no real registry ID.
REQ = "REQ"


def project(tmp_path: Path, files: dict[str, str]) -> Path:
    root = tmp_path / "project"
    init(root)
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    commit(root, "fixture")
    return root


def registry_without_test(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    rule = f"## {REQ}-APP-TOTALS\n\nThe cart total adds tax to every line.\n\nProof: check\n"
    return (project(tmp_path, {"docs/requirements.md": rule}),)


def uncapped_send(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    return (send_limit_report(tmp_path),)


def low_coverage(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    (tmp_path / "a.py").write_text("x = 1\ny = 2\nz = 3\nw = 4\n")
    report = {
        "files": {
            "a.py": {
                "executed_lines": [1],
                "missing_lines": [2, 3, 4],
                "summary": {"covered_lines": 1, "num_statements": 4},
            }
        }
    }
    (tmp_path / "coverage.json").write_text(json.dumps(report))
    expected = {(tmp_path / "a.py").resolve()}
    return (tmp_path / "coverage.json", "python-tests", tmp_path, expected)


def long_file(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    (tmp_path / "big.py").write_text("x = 1\n" * 1001)
    limits: dict[str, dict[str, str]] = {}
    return (tmp_path, limits, ([tmp_path / "big.py"], ["big.py"]))


def no_performance_suite(_: Path, __: pytest.MonkeyPatch) -> Arguments:
    checks: list[str] = []
    return ({"path": ".", "language": "python", "checks": checks},)


def new_debt_file(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    root = project(tmp_path, {".hooks/hard-eng-source.json": '{"revision": "a"}\n'})
    base = git(root, "rev-parse", "HEAD")
    (root / "hard-eng.debt.json").write_text("{}\n")
    commit(root, "record old findings by hand")
    return (root, base)


def comment_block(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    root = project(tmp_path, {"README.md": "# App\n"})
    base = git(root, "rev-parse", "HEAD")
    (root / "a.py").write_text(
        "# first line of a block\n# second line of a block\nx = 1\n"
    )
    return (root, base)


def rust_lint_allowed(_: Path, __: pytest.MonkeyPatch) -> Arguments:
    return ([["cargo", "clippy", "--", "-A", "clippy::all"]],)


def unnamed_markdown(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    return (project(tmp_path, {"docs/lost.md": "# Lost\n", "README.md": "# App\n"}),)


def missing_script(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    files = {"README.md": "Run `npm run seed`.\n", "package.json": "{}\n"}
    return (project(tmp_path, files),)


def unrun_test(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    files = {
        "README.md": "# App\n",
        "hard-eng.gates.json": '{"packages": [], "shared": []}\n',
        "e2e/pay.spec.ts": 'test("pays", async () => {});\n',
    }
    return (project(tmp_path, files),)


def transition_all(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    root = project(tmp_path, {"src/App.css": ".card { transition: all 0.2s; }\n"})
    return (root, {"src/App.css": [(1, ".card { transition: all 0.2s; }")]})


def text_wall(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    from text_walls import arb_blocks, settings

    sentence = "This screen explains every step of the order in one long block. "
    name = "lib/l10n/app_en.arb"
    blocks = arb_blocks(name, json.dumps({"intro": sentence * 12}), None)["blocks"]
    return (name, blocks, settings(tmp_path))


def untyped_json(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Arguments:
    (tmp_path / "src").mkdir()
    (tmp_path / "src/app.ts").write_text("export {};\n")
    shown: dict[str, object] = {
        "compilerOptions": {"strict": True, "checkJs": True},
        "files": ["src/app.ts"],
    }
    fake_tsc(monkeypatch, lambda _: shown)
    assert UNTRUSTED.endswith(".d.ts")
    return (tmp_path, ["tsc"], tmp_path, {tmp_path / "src/app.ts"}, 10)


def decision_without_scope(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    root = project(tmp_path, {"src/pay/a.py": "x = 1\n"})
    (root / "docs/adr").mkdir(parents=True)
    (root / "docs/adr/0001-pay.md").write_text("# 0001 — Pay\n\nStatus: Accepted\n")
    return (root, "HEAD")


def foreground_sleep(_: Path, __: pytest.MonkeyPatch) -> Arguments:
    command = "sleep 60 && gh run view 12"
    return ({"tool_name": "Bash", "tool_input": {"command": command}},)


def artifact_page(_: Path, __: pytest.MonkeyPatch) -> Arguments:
    page = {"action": "publish", "file_path": "mock.html"}
    return ({"tool_name": "Artifact", "tool_input": page},)


def hidden_timer(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    root = project(tmp_path, {"src/app.js": "setTimeout(() => render(), 0);\n"})
    place = {"line": 1, "col": 1, "offset": 0}
    end = {"line": 1, "col": 31, "offset": 30}
    return ([{"path": "src/app.js", "start": place, "end": end}], root)


def too_many_commits(_: Path, __: pytest.MonkeyPatch) -> Arguments:
    return (101,)


def unread_source(_: Path, __: pytest.MonkeyPatch) -> Arguments:
    section = "Sources: issue #12\nReviewer: N/A — one source.\nDeliverables: None\n"
    return ({"Sources + coverage": section},)


def no_real_service_line(_: Path, __: pytest.MonkeyPatch) -> Arguments:
    verification = "Result: Passed\nEvidence: ran the tests.\nE2E: N/A — no journey.\n"
    return (verification, "Complete", False, None)


def full_temp_folder(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    (tmp_path / "left").mkdir()
    (tmp_path / "left/browser.bin").write_bytes(b"x" * 4096)
    return (tmp_path, 1024)


def undeclared_environment(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    shipping: dict[str, object] = {
        "base": "main",
        "checks": ["ci"],
        "ui_paths": [],
        "environments": ["local", "production"],
    }
    files = {
        "hard-eng.gates.json": json.dumps({"shipping": shipping}),
        "src/app.ts": "export const key = process.env.API_KEY;\n",
        ".gitignore": ".env.local\n.env.*.local\n",
    }
    return (project(tmp_path, files),)


def dead_rule_link(tmp_path: Path, _: pytest.MonkeyPatch) -> Arguments:
    return (project(tmp_path, {"AGENTS.md": "Read [the guide](docs/missing.md).\n"}),)


FIXTURES: dict[str, Callable[[Path, pytest.MonkeyPatch], Arguments]] = {
    builder.__name__: builder
    for builder in (
        registry_without_test,
        uncapped_send,
        low_coverage,
        long_file,
        no_performance_suite,
        new_debt_file,
        comment_block,
        rust_lint_allowed,
        unnamed_markdown,
        missing_script,
        unrun_test,
        transition_all,
        text_wall,
        untyped_json,
        decision_without_scope,
        foreground_sleep,
        artifact_page,
        hidden_timer,
        too_many_commits,
        unread_source,
        no_real_service_line,
        full_temp_folder,
        undeclared_environment,
        dead_rule_link,
    )
}


EXPECTED: dict[str, tuple[str, str]] = {
    "registry_without_test": ("has no test naming it", "add a test"),
    "uncapped_send": ("cron-uncapped.ts:", "Read a stored send count"),
    "low_coverage": ("Line coverage is below 70%", "Add tests"),
    "long_file": ("big.py: 1001 lines", "Split the file"),
    "no_performance_suite": (
        "Missing mandatory performance suite",
        "configure a workload",
    ),
    "new_debt_file": ("can add hard-eng.debt.json", "repair the findings"),
    "comment_block": (
        "a.py:1 holds a 2-line comment block",
        "fix each block below at its cause",
    ),
    "rust_lint_allowed": ("must not allow lints", "fix each finding at its cause"),
    "unnamed_markdown": (
        "docs/lost.md:1 is named by no other tracked file",
        "name it where a reader opens it or delete it",
    ),
    "missing_script": ("package.json has no `seed` script", "fix the doc at the cause"),
    "unrun_test": (
        "e2e/pay.spec.ts:1 is run by no workflow and no gate",
        "run each file below in a workflow or a gate, or delete it",
    ),
    "transition_all": (
        "a transition on every property",
        "List the properties that change",
    ),
    "text_wall": ("lib/l10n/app_en.arb", "Split it into blocks"),
    "untyped_json": (
        "tsconfig.json omits",
        'add ".hooks/untrusted-input.d.ts" to its files list',
    ),
    "decision_without_scope": (
        "needs an 'Applies to:' line",
        "listing path prefixes in backticks",
    ),
    "foreground_sleep": (
        "waits in the foreground with sleep",
        "Start the long job once with run_in_background",
    ),
    "artifact_page": (
        "do not publish a hand-made mock",
        "Build the change in the real app",
    ),
    "hidden_timer": ("zero-delay or next-frame call", "fix the call at its cause"),
    "too_many_commits": ("PR has 101 commits", "Move the oldest finished commits"),
    "unread_source": ("is not read in full", "read the parts that you have not read"),
    "no_real_service_line": ("found 0", "write one line under Verification"),
    "full_temp_folder": ("Largest: left", "Set up a tool install"),
    "undeclared_environment": (
        "src/app.ts:1 reads",
        "move reads into the package config",
    ),
    "dead_rule_link": (
        "links docs/missing.md, which is no file",
        "move its detail to the file that the route links",
    ),
}


def finding(check: str, arguments: Arguments) -> str:
    """The check's refusal: the text of a ValueError it raises, or what it returns when that is not empty."""
    path, _, name = check.partition("::")
    function = getattr(importlib.import_module(Path(path).stem), name)
    try:
        result = function(*arguments)
    except ValueError as error:
        return str(error) or type(error).__name__
    return "" if not result else str(result)


def unproven(rule: str, check: str, fixture: str, arguments: Arguments) -> str | None:
    shown = finding(check, arguments)
    case_text, fix_text = EXPECTED[fixture.partition("::")[2]]
    if case_text in shown and fix_text in shown:
        return None
    return (
        f"{rule}: {fixture} passes {check}; the check does not stop the case it names"
    )


@pytest.mark.parametrize(
    "rule",
    [
        pytest.param(rule, marks=pytest.mark.scan) if rule == "HE-SEND-LIMIT" else rule
        for rule in sorted(RULE_PROOFS)
    ],
)
def test_each_checked_rule_check_fails_its_fixture(
    rule: str, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    check, fixture = RULE_PROOFS[rule]
    path, _, name = fixture.partition("::")
    assert (SOURCE / path) == Path(__file__)
    assert (SOURCE / check.partition("::")[0]).is_file()
    arguments = FIXTURES[name](tmp_path, monkeypatch)
    assert unproven(rule, check, fixture, arguments) is None


def test_a_fixture_that_passes_its_check_is_named() -> None:
    fixture = "tests/test_rule_proofs.py::too_many_commits"
    check = ".hooks/change_size.py::commits_problem"
    assert unproven("HE-PR-COMMITS", check, fixture, (100,)) == (
        f"HE-PR-COMMITS: {fixture} passes {check}; the check does not stop the case it names"
    )
    assert unproven("HE-PR-COMMITS", check, fixture, (101,)) is None
    debt = "tests/test_rule_proofs.py::new_debt_file"
    shown = ".hooks/debt_change.py::refuse_new_debt"
    assert unproven("HE-DEBT-SHRINK-ONLY", shown, debt, (SOURCE, "abc123")) == (
        f"HE-DEBT-SHRINK-ONLY: {debt} passes {shown}; the check does not stop the case it names"
    )


def test_each_proof_row_names_a_checked_rule_of_the_registry() -> None:
    entries, _ = registry_entries(SOURCE)
    checked = {rule for rule, (proof, _) in entries.items() if proof == "check"}
    assert set(RULE_PROOFS) <= checked
