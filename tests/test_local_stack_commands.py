"""Tests for the whole-command test that decides whether a CI file runs the E2E suite or the local stack."""

from __future__ import annotations

from pathlib import Path

import pytest
from test_local_stack_setup import _adapt, _checks, _git, _project, _write

SUITE = "bun run test:e2e"
STACK = "sh scripts/local-stack.sh e2e"


@pytest.mark.parametrize(
    ("line", "command", "counts"),
    [
        ("bun run test:e2e:smoke", SUITE, False),
        ("bun run test:e2e-report --open", SUITE, False),
        ("bun run test:e2e.ci", SUITE, False),
        ("bun run test:e2e:smoke", "bun run test", False),
        ("mybun run test:e2e", SUITE, False),
        ("# bun run test:e2e", SUITE, False),
        ("sh scripts/local-stack.sh e2e2", STACK, False),
        ("sh scripts/local-stack.sh e2e-fast", STACK, False),
        (
            "flutter test integration_test/a_test.dart -d linux",
            "flutter test integration_test",
            True,
        ),
        ("flutter test integration_tests", "flutter test integration_test", False),
        (r"sh -c \"bun run test:e2e\"", SUITE, True),
        (r'run: "cd web\nbun run test:e2e\necho done"', SUITE, True),
        ("flutter test integration_test/", "flutter test integration_test", True),
        ("bun run test:e2e", SUITE, True),
        ("cd web && bun run test:e2e", SUITE, True),
        ("cd web&&bun run test:e2e;echo done", SUITE, True),
        ("bun run test:e2e --reporter=line", SUITE, True),
        ("bun run test:e2e>out.log", SUITE, True),
        ('run: "bun run test:e2e"', SUITE, True),
        ("out=$(bun run test:e2e)", SUITE, True),
        ("out=`bun run test:e2e`", SUITE, True),
        ("script: [bun run test:e2e,echo done]", SUITE, True),
        ("script: [echo start,bun run test:e2e]", SUITE, True),
        ("- {run: bun run test:e2e}", SUITE, True),
        ("bun run test:e2e:smoke && bun run test:e2e", SUITE, True),
        ("sh scripts/local-stack.sh e2e", STACK, True),
        ("bash scripts/local-stack.sh e2e", STACK, True),
        ("/bin/sh scripts/local-stack.sh e2e", STACK, True),
    ],
)
def test_a_command_counts_only_as_a_whole_command(
    line: str, command: str, counts: bool
) -> None:
    import local_stack

    name = ".github/workflows/e2e.yml"
    for text in (line, f"jobs:\n  a:\n    {line}\n  b: x\n"):
        assert local_stack.runs_local_e2e([name], {name: text}, command) is counts


def _longer(root: Path, command: str) -> None:
    _write(root, "package.json", '{"scripts": {"test:e2e": "playwright test"}}\n')
    _write(
        root,
        ".github/workflows/e2e.yml",
        f"jobs:\n  e2e:\n    steps:\n      - run: {command}\n",
    )
    _git(root, "add", "-A")


@pytest.mark.parametrize("command", ["bun run test:e2e:smoke", f"{STACK}2"])
def test_a_longer_command_does_not_stop_the_job(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], command: str
) -> None:
    config = _project(tmp_path, "supabase/config.toml")
    _longer(tmp_path, command)
    workflow = _adapt(tmp_path, config)[".github/workflows/hard-eng.yml"]
    assert f"-- {STACK}\n" in workflow
    assert "already runs" not in capsys.readouterr().err
    assert _checks(config) == ["hard-eng", "local-stack"]


def test_a_longer_command_in_the_generated_workflow_does_not_stop_the_job(
    tmp_path: Path,
) -> None:
    config = _project(tmp_path, "supabase/config.toml")
    path = tmp_path / ".github/workflows/hard-eng.yml"
    text = path.read_text().rstrip("\n")
    own = (
        f"\n\n  fast:\n    runs-on: ubuntu-latest\n    steps:\n      - run: {STACK}2\n"
    )
    path.write_text(text + own)
    assert (
        f"-- {STACK}\n"
        in _adapt(tmp_path, config)[path.relative_to(tmp_path).as_posix()]
    )


def test_every_reader_of_the_start_command_agrees() -> None:
    import local_stack

    package = {"package.json": '{"scripts": {"test:e2e": "bun test e2e"}}'}
    github = (
        "jobs:\n  fast:\n    runs-on: ubuntu-latest\n    steps:\n"
        f"      - run: {STACK}2\n"
    )
    whole = f"  full:\n    runs-on: ubuntu-latest\n    steps:\n      - run: {STACK}\n"
    gitlab = f"fast:\n  script: [{STACK}2]\n"
    for name, longer, full in (
        (".github/workflows/e2e.yml", github, whole),
        (".gitlab-ci.yml", gitlab, f"full:\n  script: [{STACK}]\n"),
    ):
        texts = {**package, name: longer}
        assert local_stack.recording_findings(list(texts), texts) == []
        texts[name] = longer + full
        (found,) = local_stack.recording_findings(list(texts), texts)
        assert "job full " in found
