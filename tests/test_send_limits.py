from pathlib import Path
from types import ModuleType

import pytest
from conftest import commit, configure, git
from gate_config import Group

RULE = "send-limit-code-scheduled-js"


@pytest.mark.parametrize("ci", ["GITHUB_ACTIONS", "GITLAB_CI"])
@pytest.mark.parametrize(
    ("source", "content", "expected"),
    [("scheduler.ts", "export {}\n", 1), ("scheduler.py", "value = 1\n", 0)],
)
def test_only_ci_adds_the_send_limit_rule_to_the_security_scan(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    ci: str,
    source: str,
    content: str,
    expected: int,
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    monkeypatch.delenv("GITLAB_CI", raising=False)
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.setattr(runner, "judge_settings", lambda *_: None)
    monkeypatch.setattr(runner, "provision_tools", lambda *_: None)
    configure(
        tmp_path,
        [
            {
                "name": "security",
                "role": "security",
                "command": ["semgrep", "scan", "."],
            },
        ],
    )
    (tmp_path / source).write_text(content)
    git(tmp_path, "config", "user.name", "Send Limit Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    commit(tmp_path, "configure security")
    selected: list[tuple[int, list[Path]]] = []

    def run(
        groups: list[Group],
        timeout: float,
        _related: str | None,
        ci_security: bool = False,
    ) -> bool:
        [(group, gate)] = [
            (group, gate) for group in groups for gate in group["checks"]
        ]
        command = runner.prepare_command(group, gate, timeout, groups, ci_security)
        configs = [
            tmp_path / command[index + 1]
            for index, word in enumerate(command)
            if word == "--config"
        ]
        selected.append(
            (
                command.count("scan"),
                [path for path in configs if RULE in path.read_text()],
            )
        )
        return False

    monkeypatch.setattr(runner, "run_gates", run)
    assert runner.check(full=True, verify_plan=False) == 0
    assert selected[-1] == (1, [])
    monkeypatch.setenv(ci, "true")
    assert runner.check(full=True, verify_plan=False) == 0
    invocations, configs = selected[-1]
    assert invocations == 1
    assert len(configs) == expected
    monkeypatch.setenv("HARD_ENG_ONE_COMMIT", str(tmp_path))
    assert runner.check(full=True, verify_plan=False) == 0
    assert selected[-1] == (1, [])
