"""HE-REQUIREMENT-REGISTRY: each checked rule names its check and a fixture, and the check fails that fixture."""

import importlib
import json
from collections.abc import Callable
from pathlib import Path

import pytest
from conftest import SOURCE, commit, git, init
from requirement_registry import RULE_PROOFS, registry_entries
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
    text = "# first line of a block\n# second line of a block\nx = 1\n"
    (tmp_path / "a.py").write_text(text)
    return ("a.py", tmp_path / "a.py", text)


def rust_lint_allowed(_: Path, __: pytest.MonkeyPatch) -> Arguments:
    return ([["cargo", "clippy", "--", "-A", "clippy::all"]],)


def unnamed_markdown(_: Path, __: pytest.MonkeyPatch) -> Arguments:
    return ({"docs/lost.md": "# Lost\n", "README.md": "# App\n"},)


def missing_script(_: Path, __: pytest.MonkeyPatch) -> Arguments:
    texts = {"README.md": "Run `npm run seed`.\n", "package.json": "{}\n"}
    return (texts, ["README.md"])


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
    return (tmp_path, "AGENTS.md", "Read [the guide](docs/missing.md).\n", set[str]())


def production_on_develop(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Arguments:
    monkeypatch.delenv("GITHUB_EVENT_PATH", raising=False)
    workflow = (
        "on:\n  push:\n    branches: [develop]\njobs:\n  ship:\n"
        "    environment: production\n    runs-on: ubuntu-latest\n"
        "    steps:\n      - run: ./deploy.sh\n"
    )
    return (tmp_path, {".github/workflows/deploy.yml": workflow})


FIXTURES: dict[str, Callable[[Path, pytest.MonkeyPatch], Arguments]] = {
    builder.__name__: builder
    for builder in (
        registry_without_test,
        low_coverage,
        long_file,
        no_performance_suite,
        new_debt_file,
        comment_block,
        rust_lint_allowed,
        unnamed_markdown,
        missing_script,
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
        production_on_develop,
    )
}


EXPECTED = {
    "registry_without_test": "has no test naming it",
    "low_coverage": "Line coverage is below 70%",
    "long_file": "big.py: 1001 lines",
    "no_performance_suite": "Missing mandatory performance suite",
    "new_debt_file": "can add hard-eng.debt.json",
    "comment_block": "a.py:1 holds a 2-line comment block",
    "rust_lint_allowed": "must not allow lints",
    "unnamed_markdown": "docs/lost.md:1 is named by no other tracked file",
    "missing_script": "package.json has no `seed` script",
    "transition_all": "a transition on every property",
    "text_wall": "lib/l10n/app_en.arb",
    "untyped_json": "tsconfig.json omits",
    "decision_without_scope": "needs an 'Applies to:' line",
    "foreground_sleep": "waits in the foreground with sleep",
    "artifact_page": "do not publish a hand-made mock",
    "hidden_timer": "zero-delay or next-frame call",
    "too_many_commits": "PR has 101 commits",
    "unread_source": "is not read in full",
    "no_real_service_line": "found 0",
    "full_temp_folder": "Largest: left",
    "undeclared_environment": "src/app.ts:1 reads",
    "dead_rule_link": "links docs/missing.md, which is no file",
    "production_on_develop": "deploys to production on a push to `develop`",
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
    if EXPECTED[fixture.partition("::")[2]] in finding(check, arguments):
        return None
    return (
        f"{rule}: {fixture} passes {check}; the check does not stop the case it names"
    )


@pytest.mark.parametrize("rule", sorted(RULE_PROOFS))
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
