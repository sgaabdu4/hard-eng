"""An agent command that skips a Git hook is refused by the command hook; other git commands pass, and a command with no push, commit or core.hooksPath change loads nothing new."""

import json
import re
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

import pytest
from conftest import SOURCE, init

HOOK = SOURCE / ".hooks/polling.py"
COMMIT_MESSAGE = """git commit -m "$(cat <<'EOF'
Refuse git push --no-verify and git commit -n in the agent hook

The guard names the skipped hook.
EOF
)\""""


def decide(command: str, agy: bool = False, cwd: Path = SOURCE) -> str:
    payload: dict[str, object] = (
        {"toolCall": {"name": "run_command", "args": {"CommandLine": command}}}
        if agy
        else {
            "tool_name": "Bash",
            "cwd": str(cwd),
            "tool_input": {"command": command},
        }
    )
    return subprocess.run(
        [sys.executable, str(HOOK)],
        input=json.dumps(payload),
        capture_output=True,
        text=True,
        check=True,
    ).stdout


@pytest.mark.parametrize(
    ("command", "hook"),
    [
        ("git push --no-verify origin main", "pre-push"),
        ("git push origin feature --no-verify", "pre-push"),
        ("git push --no-veri origin main", "pre-push"),
        ("git commit --no-verify -m 'save'", "pre-commit"),
        ("git commit --no-verif -m save", "pre-commit"),
        ("git commit -n -m save", "pre-commit"),
        ("git commit -nm save", "pre-commit"),
        ("git commit -anm save", "pre-commit"),
        ("git commit -am save -n", "pre-commit"),
        ("git -c core.hooksPath=/dev/null push origin main", "pre-push"),
        ("git -c core.hooksPath= commit -m save", "pre-commit"),
        ("git -C . -c CORE.HOOKSPATH=/tmp/none push", "pre-push"),
        ("HP=/dev/null git --config-env=core.hooksPath=HP commit -m x", "pre-commit"),
        ("git --config-env core.hooksPath=HP push", "pre-push"),
        (
            "GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0=/dev/null git push",
            "pre-push",
        ),
        (
            "env GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0=x git commit -m x",
            "pre-commit",
        ),
        (
            "export GIT_CONFIG_PARAMETERS=\"'core.hooksPath'='/dev/null'\"; git push",
            "pre-push",
        ),
        ("cd app && git add -A && git commit --no-verify -m wip", "pre-commit"),
        ("bash -c 'git push --no-verify'", "pre-push"),
        ("/usr/bin/git push --no-verify", "pre-push"),
        ("git push $'--no-verify'", "pre-push"),
        (COMMIT_MESSAGE + " --no-verify", "pre-commit"),
        ('git push origin "$(git branch --show-current)" --no-verify', "pre-push"),
        ("git push origin `git branch --show-current` --no-verify", "pre-push"),
        (
            'git -c user.email="$(git config --global user.email)" commit -n -m x',
            "pre-commit",
        ),
        ("cd app&&git commit -n -m x", "pre-commit"),
        ('git -c user.name="A B" commit -n -m x', "pre-commit"),
        ('git -C "/tmp/my repo" push --no-verify', "pre-push"),
        ("git -C /tmp/my\\ repo push --no-verify", "pre-push"),
        ('git "push" --no-verify', "pre-push"),
        ("(git push --no-verify)", "pre-push"),
        ('git -C "$(git rev-parse --show-toplevel)" push --no-verify', "pre-push"),
        (
            "perl -e 'alarm shift; exec @ARGV or exit 127' 900 git push --no-verify",
            "pre-push",
        ),
        *(
            (command, "pre-push")
            for command in (
                "git config core.hooksPath /dev/null",
                "git config --local core.hooksPath .none",
                "git config --worktree core.hooksPath .none",
                "git config --global core.hooksPath /dev/null",
                "git config --system core.hooksPath /dev/null",
                "git config --file .git/config core.hooksPath /dev/null",
                "git config -f .git/config core.hooksPath /dev/null",
                "git config --add core.hooksPath /dev/null",
                "git config --replace-all core.hooksPath /dev/null",
                "git config --type path core.hooksPath /dev/null",
                "git config set core.hooksPath /dev/null",
                "git config set --all core.hooksPath /dev/null",
                "git config CORE.HOOKSPATH /dev/null",
                "git config --unset core.hooksPath",
                "git config --unset-all core.hooksPath",
                "git config unset core.hooksPath",
                "git config --remove-section core",
                "git config remove-section core",
                "cd app && git config core.hooksPath /dev/null && git push",
                "git config --get core.hooksPath; git config core.hooksPath /dev/null",
                'git config core.hooksPath ""',
                "git config core.hooksPath /dev/null 2>/dev/null",
                'git -C "/tmp/my repo" config --remove-section core',
                'git -C "/tmp/my repo" config --rename-section core old',
                'git -C "$(git rev-parse --show-toplevel)" config --remove-section core',
                "git -C $(pwd) config --remove-section core",
                'git "config" --remove-section core',
                'git config --un"set" core.hooksPath',
                'git config --remove-"section" core',
                "git config -t path core.hooksPath /dev/null",
                "git config set -t path core.hooksPath /dev/null",
                "git config set --url x core.hooksPath /dev/null",
                "git config core.hooksPath --show-origin 2>/dev/null",
                "git config core.hooksPath --local 2>/dev/null",
                "git config set core.hooksPath --foo",
                "git config core.hooksPath -",
                "git config -- core.hooksPath -none",
            )
        ),
        ('/usr/bin/"git" push --no-verify', "pre-push"),
        ('g"i"t push --no-verify', "pre-push"),
        ("git push --no-ver\\ify", "pre-push"),
        ("git push 2>&1 --no-verify", "pre-push"),
        ("git commit -m x 2>/dev/null -n", "pre-commit"),
        ('git commit -m ">" --no-verify', "pre-commit"),
        ('git push "&>" --no-verify', "pre-push"),
        ("git commit -m 1 >/dev/null -n", "pre-commit"),
    ],
)
def test_a_command_that_skips_a_git_hook_is_refused(command: str, hook: str) -> None:
    reply = json.loads(decide(command))["hookSpecificOutput"]
    assert reply["permissionDecision"] == "deny"
    reason = reply["permissionDecisionReason"]
    assert reason.startswith("Hook skip refused:")
    assert hook in reason
    assert "fix the finding the hook reports" in reason


def test_antigravity_gets_the_same_refusal() -> None:
    reply = json.loads(decide("git push --no-verify", agy=True))
    assert reply["decision"] == "deny"
    assert "pre-push" in reply["reason"]


@pytest.mark.parametrize(
    "command",
    [
        "git push origin main",
        "git push -n origin main",
        "git push -u origin feature",
        "git push -o --no-verify origin main",
        "git push --push-option --no-verify origin main",
        "git commit -m 'fix the label'",
        'git commit -m "no-verify in text"',
        "git commit -m --no-verify",
        "git commit -mn",
        "git commit -uno -m save",
        "git commit -- --no-verify",
        "git log -n 5",
        "git log --grep commit -n 5",
        "git config --get core.hooksPath",
        "git -c core.hooksPath=/dev/null worktree add --detach /tmp/copy HEAD",
        "git -c core.hooksPath=/dev/null switch --detach",
        "python3 .hooks/hard-eng.py ship --stage merge --pr 12",
        "echo 'never run git push --no-verify'",
        COMMIT_MESSAGE,
        COMMIT_MESSAGE + " && git log -n 5",
        "git config core.hooksPath",
        "git config get core.hooksPath",
        "git config --show-origin core.hooksPath",
        "git config --file .git/config core.hooksPath",
        "git config --get-regexp hookspath",
        "git config --get-regexp '^branch'",
        "git config --remove-section branch.feature",
        "git config --unset-all branch.feature.merge",
        "git config user.email reviewer@example.com",
        "git log --format=$'%h\\t%s'",
        "grep -n hooksPath .git/config",
        "git config get core.hooksPath --show-origin",
        "git config core.hooksPath 2>/dev/null && git push",
        "git config core.hooksPath 2>&1 && git push",
        "git config core.hooksPath >/tmp/out",
        "python3 .hooks/hard-eng.py update-pr",
        "curl -fsSL https://raw.githubusercontent.com/sgaabdu4/hard-eng/main/setup.sh | sh",
    ],
)
def test_a_command_that_keeps_git_hooks_passes(command: str) -> None:
    assert decide(command) == ""


def loaded_after(command: str, cwd: Path, names: set[str]) -> list[str]:
    """Which of `names` the Bash hook loads to decide on `command`."""
    code = (
        "import json, sys; sys.path.insert(0, sys.argv[1]); import polling; "
        "polling.decision(json.loads(sys.argv[2])); "
        "print(json.dumps(sorted(set(json.loads(sys.argv[3])) & set(sys.modules))))"
    )
    payload = {"tool_name": "Bash", "cwd": str(cwd), "tool_input": {"command": command}}
    return json.loads(
        subprocess.run(
            [
                sys.executable,
                "-c",
                code,
                str(SOURCE / ".hooks"),
                json.dumps(payload),
                json.dumps(sorted(names)),
            ],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
    )


@pytest.mark.parametrize(
    "command",
    [
        "ls -la",
        "git status",
        "git push origin HEAD",
        'git commit -m "fix the label"',
        "git log --grep commit -n 5",
        "git log --format=$'%h\\t%s'",
        "grep -n hooksPath .git/config",
        "git -c core.hooksPath=/dev/null worktree add --detach /tmp/copy HEAD",
        "git config --get core.hooksPath",
        "git config core.hooksPath",
        'git log --grep "commit" -n 5',
        "git config --get core.hooksPath 2>/dev/null",
        "git config --get core.hooksPath 2>&1",
        "git config --remove-section branch.feature",
        "git config --unset-all branch.feature.merge",
        "git commit -m \"$(cat <<'EOF'\nFix the label\nEOF\n)\"",
        'git -C "/tmp/my repo" config --get core.hooksPath 2>/dev/null',
    ],
)
def test_a_command_with_no_hook_skip_sign_loads_no_guard_module(command: str) -> None:
    assert loaded_after(command, SOURCE, {"hook_skip"}) == []


SPELLINGS: dict[str, Callable[[str], str]] = {
    "redirect at the end": lambda command: command + " 2>/dev/null",
    "joined redirect at the end": lambda command: command + " 2>&1",
    "joined redirect in the middle": lambda command: (
        " 2>&1 ".join(command.split(" ", 2)[:2]) + " " + command.split(" ", 2)[2]
    ),
    "quote inside a word": lambda command: command.replace("git ", 'g"i"t ', 1),
    "backslash inside a word": lambda command: command.replace("git ", "gi\\t ", 1),
    "quoted path with a space": lambda command: command.replace(
        "git ", 'git -C "/tmp/my repo" ', 1
    ),
}


@pytest.mark.parametrize("spelling", SPELLINGS)
@pytest.mark.parametrize(
    ("command", "refused"),
    [
        ("git push --no-verify origin main", True),
        ("git commit -n -m save", True),
        ("git config core.hooksPath /dev/null", True),
        ("git config --unset core.hooksPath", True),
        ("git config --remove-section core", True),
        ("git config --type path core.hooksPath /dev/null", True),
        ("git push origin main", False),
        ("git commit -m save", False),
        ("git config --get core.hooksPath", False),
        ("git config --show-origin core.hooksPath", False),
        ("git config --remove-section branch.feature", False),
    ],
)
def test_a_skip_reads_the_same_in_each_bash_spelling(
    command: str, refused: bool, spelling: str
) -> None:
    reply = decide(SPELLINGS[spelling](command))
    assert reply.startswith('{"hookSpecificOutput"') is refused


@pytest.fixture
def chained(tmp_path: Path) -> Path:
    """A checkout whose `.githooks`, Husky and `.git/hooks` folders hold the pre-push Hard Eng's setup chains, beside a folder whose pre-push is the project's own, one whose Hard Eng pre-push is not executable, and one with none."""
    import hook_launchers

    root = tmp_path / "project"
    init(root)
    for folder in (".githooks", ".husky/_", ".plain", ".empty", ".noexec"):
        (root / folder).mkdir(parents=True)
    (root / ".githooks/pre-push").write_text(hook_launchers.CHAINED_LAUNCHER)
    (root / ".git/hooks/pre-push").write_text(hook_launchers.CHAINED_LAUNCHER)
    (root / ".noexec/pre-push").write_text(hook_launchers.CHAINED_LAUNCHER)
    (root / ".husky/pre-push").write_text(hook_launchers.HUSKY_CHAINED_LAUNCHER)
    (root / ".husky/_/pre-push").write_text(
        '#!/usr/bin/env sh\n. "$(dirname "$0")/h"\n'
    )
    (root / ".husky/_/h").write_text("")
    (root / ".plain/pre-push").write_text("#!/bin/sh\nexit 0\n")
    (root / "README.md").write_text("Project\n")
    for hook in (".githooks", ".git/hooks", ".husky/_", ".plain"):
        (root / hook / "pre-push").chmod(0o755)
    return root


@pytest.mark.parametrize(
    "command",
    [
        "git config core.hooksPath .githooks",
        "git config core.hooksPath .husky/_",
        "git config core.hooksPath ./.githooks/",
        "git config --local core.hooksPath .githooks",
        "git config --worktree core.hooksPath .husky/_",
        "git config set core.hooksPath .githooks",
        'git -C "$repo_root" config core.hooksPath .husky/_',
        'git -C "$worktree_path" config --worktree core.hooksPath .husky/_',
    ],
)
def test_a_hooks_path_that_keeps_hard_engs_pre_push_is_allowed(
    chained: Path, command: str
) -> None:
    assert decide(command, cwd=chained) == ""


def test_a_hooks_path_set_through_git_dash_c_from_another_folder_is_allowed(
    chained: Path,
) -> None:
    assert decide(f"git -C {chained} config core.hooksPath .husky/_") == ""


def test_a_hooks_path_set_in_a_linked_worktree_is_allowed(
    chained: Path, tmp_path: Path
) -> None:
    from conftest import commit

    commit(chained, "hooks")
    linked = tmp_path / "linked"
    subprocess.run(
        ["git", "-C", str(chained), "worktree", "add", "-q", str(linked)], check=True
    )
    assert (linked / ".git").is_file()
    assert decide("git config core.hooksPath .githooks", cwd=linked) == ""
    assert (
        decide(
            'git -C "$worktree_path" config --worktree core.hooksPath .husky/_',
            cwd=linked,
        )
        == ""
    )


@pytest.mark.parametrize("value", [".githooks", ".husky/_", "/dev/null"])
def test_a_hooks_path_set_loads_no_git_process_or_hook_install_module(
    chained: Path, value: str
) -> None:
    names = {"subprocess", "shutil", "pathlib", "hook_chain", "agent_hooks"}
    command = f"git config core.hooksPath {value}"
    assert loaded_after(command, chained, names) == []


@pytest.mark.parametrize(
    "command",
    [
        "git config core.hooksPath /dev/null",
        'git config core.hooksPath ""',
        "git config core.hooksPath .empty",
        "git config core.hooksPath .plain",
        "git config core.hooksPath .missing",
        "git config core.hooksPath ../outside",
        "git config core.hooksPath /tmp",
        "git config --global core.hooksPath .githooks",
        "git config --add core.hooksPath .githooks",
        "git config --unset core.hooksPath",
        "git config --remove-section core",
        "git -c core.hooksPath=.githooks push",
        "git -c core.hooksPath=.githooks commit -m x",
        "git config core.hooksPath .githooks && git config core.hooksPath .plain",
        "GIT_DIR=/tmp/other git config core.hooksPath .githooks",
        "cd /tmp && git config core.hooksPath .githooks",
        "builtin cd /tmp && git config core.hooksPath .githooks",
        "env -C /tmp git config core.hooksPath .githooks",
        "sudo -D /tmp git config core.hooksPath .githooks",
        "find /tmp -execdir git config core.hooksPath .githooks ;",
        "git --git-dir=/tmp/other config core.hooksPath .githooks",
        "git config --file other core.hooksPath .githooks",
        "bash -c 'git config core.hooksPath .githooks'",
        "git config core.hooksPath '.git/hooks/$'",
        "git config core.hooksPath '.git/$hooks'",
        "git config core.hooksPath '.git$hooks'",
        "git config core.hooksPath $'.githooks/\\x24'",
        "git config core.hooksPath '.husky/$_'",
        "git config core.hooksPath .husky/#",
        "git config core.hooksPath nonexistent/../.git/hooks",
        "git config core.hooksPath README.md/../.git/hooks",
        "git config core.hooksPath nonexistent/../.githooks",
        "git config core.hooksPath <root>/.githooks",
        "git config core.hooksPath .noexec",
        "# a b .git/hooks\ngit config core.hooksPath /dev/null",
        "cat <<EOF >/dev/null\na b c .git/hooks\nEOF\ngit config core.hooksPath /dev/null",
        "git config core.hooksPath '.git/\\\nhooks'",
        "echo '$(' `true` ; git config core.hooksPath /dev/null ; true b c .git/hooks",
        "cd x && git config core.hooksPath .githooks",
        "git config core.hooksPath .githooks; true",
        'git -C `echo "`a config core.hooksPath .githooks',
        "git -C $(echo ')')a config core.hooksPath .githooks",
    ],
)
def test_a_hooks_path_that_drops_hard_engs_pre_push_is_refused(
    chained: Path, command: str
) -> None:
    reply = decide(command.replace("<root>", str(chained)), cwd=chained)
    assert reply.startswith('{"hookSpecificOutput"')


def test_a_hooks_path_set_in_a_folder_whose_name_holds_a_hash_is_refused(
    chained: Path, tmp_path: Path
) -> None:
    (tmp_path / "copy_name").symlink_to(chained)
    init(tmp_path / "copy#name")
    command = f"git -C {tmp_path}/copy#name config core.hooksPath .githooks"
    assert decide(command).startswith('{"hookSpecificOutput"')


@pytest.mark.parametrize(
    ("command", "folder"),
    [
        ("git config core.hooksPath ~/.githooks", "chained"),
        ("git -C ~ config core.hooksPath .githooks", "source"),
    ],
)
def test_a_home_folder_mark_in_a_hooks_path_is_refused(
    chained: Path, monkeypatch: pytest.MonkeyPatch, command: str, folder: str
) -> None:
    monkeypatch.setenv("HOME", str(chained))
    cwd = chained if folder == "chained" else SOURCE
    assert decide(command, cwd=cwd).startswith('{"hookSpecificOutput"')


def test_a_hooks_path_to_hard_engs_hooks_in_another_checkout_is_refused(
    chained: Path, tmp_path: Path
) -> None:
    other = tmp_path / "other"
    init(other)
    assert decide(f"git config core.hooksPath {chained}/.githooks", cwd=other) != ""


def test_the_reader_drops_a_redirect_with_its_file_number_and_keeps_a_here_string() -> (
    None
):
    from command_guard import shell_segments

    assert shell_segments("git config core.hookspath 2>/dev/null 1>&2 &>x") == [
        ["git", "config", "core.hookspath"]
    ]
    assert shell_segments("git config core.hookspath 1 >x") == [
        ["git", "config", "core.hookspath", "1"]
    ]
    assert shell_segments('git commit -m ">" "2>x" -n') == [
        ["git", "commit", "-m", ">", "2>x", "-n"]
    ]
    assert shell_segments("bash <<< 'gh pr merge 1'; git log") == [
        ["bash", "gh pr merge 1"],
        ["git", "log"],
    ]


def test_setup_installs_codex_rules_for_the_skip_forms_a_prefix_can_catch(
    tmp_path: Path,
) -> None:
    import setup

    root = tmp_path / "project"
    init(root)
    changes: dict[str, str] = {}
    setup.configure_hooks(root, changes)
    rules = changes[".codex/rules/hard-eng.rules"]
    skips = [
        json.loads(found)
        for found, why in re.findall(
            r"pattern = (\[.*\]),\n.*\n    justification = (.*),", rules
        )
        if "skips a Git hook" in why
    ]
    gits = ["git", "/opt/homebrew/bin/git", "/usr/local/bin/git", "/usr/bin/git"]
    wrappers = ["env", "command", "xargs", "exec"]
    tails = [
        ["push", "--no-verify"],
        ["commit", "--no-verify"],
        ["commit", "-n"],
        ["-c", "core.hooksPath=/dev/null"],
        ["-c", "core.hooksPath="],
    ]
    assert skips == [
        pattern
        for tail in tails
        for pattern in ([gits, *tail], [wrappers, gits, *tail])
    ]
    assert rules.count("fix the finding the hook reports") == len(skips)
    assert "git config core.hooksPath and other wrappers are not caught" in rules
    assert rules == (SOURCE / ".codex/rules/hard-eng.rules").read_text()


def test_codex_rules_forbid_kill_by_name_and_blanket_staging(tmp_path: Path) -> None:
    """Codex refuses the kill-by-name and blanket staging prefixes and its note names what a prefix cannot catch."""
    import codex_rules

    root = tmp_path / "project"
    init(root)
    rules = codex_rules.rules(root)
    found = {
        json.dumps(json.loads(pattern)): why
        for pattern, why in re.findall(
            r"pattern = (\[.*\]),\n.*\n    justification = (.*),", rules
        )
    }
    gits = ["git", "/opt/homebrew/bin/git", "/usr/local/bin/git", "/usr/bin/git"]
    wrappers = ["env", "command", "xargs", "exec"]
    for tool in ("pkill", "killall"):
        for pattern in ([tool], ["xargs", tool], [f"/usr/bin/{tool}"]):
            assert (
                "never a PID that pgrep or ps found by name"
                in found[json.dumps(pattern)]
            )
    for lead in ([gits], [wrappers, gits]):
        add = json.dumps([*lead, "add", ["-A", "--all", ".", "./"]])
        commit = json.dumps([*lead, "commit", ["-a", "-am", "--all"]])
        assert "git add <paths>" in found[add]
        assert "git add <paths>" in found[commit]
    assert (
        "kill $(pgrep ...), a later blanket flag and inline comment bodies are not "
        "caught here" in rules
    )
