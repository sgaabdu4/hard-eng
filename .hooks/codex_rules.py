"""Owns .codex/rules/hard-eng.rules: the command prefixes Codex refuses before any hook runs."""

import json
from pathlib import Path

from agent_hooks import CODEX_RULES_FILE

WRAPPERS = ("env", "command", "xargs", "exec")
HOMES = ("/opt/homebrew/bin", "/usr/local/bin", "/usr/bin")
MERGE_STEP = "Merge through python3 .hooks/hard-eng.py ship --pr <{}> --stage merge"
HOOK_SKIPS = (
    ["git", "push", "--no-verify"],
    ["git", "commit", "--no-verify"],
    ["git", "commit", "-n"],
    ["git", "-c", "core.hooksPath=/dev/null"],
    ["git", "-c", "core.hooksPath="],
)
HOOK_SKIP_NOTE = (
    "# Codex matches only a command that starts with these exact words. A later\n"
    "# --no-verify, a -nm group, another core.hooksPath value, GIT_CONFIG_* and\n"
    "# git config core.hooksPath are not caught here.\n"
)
HOOK_SKIP_STEP = "This skips a Git hook. Run the command without it and fix the finding the hook reports."


def leads(tool: str) -> list[list[str]]:
    return [
        [tool],
        *([word, tool] for word in WRAPPERS),
        *([f"{home}/{tool}"] for home in HOMES),
    ]


def forbidden(patterns: list[list[str]], justification: str) -> str:
    return "".join(
        f"prefix_rule(\n    pattern = {json.dumps(pattern)},\n"
        '    decision = "forbidden",\n'
        f"    justification = {json.dumps(justification)},\n)\n"
        for pattern in patterns
    )


def rules(root: Path) -> str:
    from forge import detect_forge

    text = forbidden(
        [[*lead, "pr", "merge"] for lead in leads("gh")], MERGE_STEP.format("PR URL")
    )
    text += HOOK_SKIP_NOTE + forbidden(list(HOOK_SKIPS), HOOK_SKIP_STEP)
    if detect_forge(root) == "gitlab":
        text += forbidden(
            [
                [*lead, "mr", action]
                for lead in leads("glab")
                for action in ("merge", "accept")
            ],
            MERGE_STEP.format("MR URL"),
        )
    return text


def rule_change(root: Path) -> dict[str, str]:
    path = root / CODEX_RULES_FILE
    expected = rules(root)
    if (
        not path.is_symlink()
        and path.is_file()
        and path.resolve() == root.resolve() / CODEX_RULES_FILE
        and path.read_text() == expected
    ):
        return {}
    return {CODEX_RULES_FILE: expected}
