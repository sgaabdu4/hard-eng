"""A scheduled job bumps each direct dependency whose newest release passed the freshness cutoff, in one PR, so open PRs never fail on freshness."""

import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

from gate_config import SOURCE_FILE, GateConfig, Group

BUMP_WORKFLOW = ".github/workflows/hard-eng-bump.yml"
BUMP_BRANCH = "hard-eng/dependency-bump"
BUMP_REF = "refs/heads/" + BUMP_BRANCH
BUMP_TITLE = "Bump dependencies that passed the freshness cutoff"
TOKEN_SECRET = "HARD_ENG_BUMP_TOKEN"
BOT = ("github-actions[bot]", "41898283+github-actions[bot]@users.noreply.github.com")
OUTDATED = "Outdated direct dependencies: "
AUTOMATIC = re.compile(
    r"Run (`[^`]+`(?:, then `[^`]+`)*) in a separate PR first \(baseline repair\)\."
)
QUOTED = re.compile(r"`([^`]+)`")
MARIONETTE = re.compile(r"marionette_mcp@[0-9][0-9A-Za-z.+-]*")
GATE_SECONDS = 600
STEP_SECONDS = 1800
BODY = """Each direct dependency below had a new release pass the two-day freshness cutoff.
This PR moves each one to that release, so open PRs keep passing the freshness check.

{steps}

## Before and after

**Before**

```mermaid
flowchart LR
  A[New release] --> B[PRs fail]
```

**After**

```mermaid
flowchart LR
  A[New release] --> B[Bump PR]
  B --> C[PRs pass]
```

Undo: close this PR; the next scheduled run opens it again while the bump is due.

Not checked: these versions before this PR; its own checks run the full gate on them.
"""


def repair_commands(message: str) -> list[str] | None:
    """The repair commands of a freshness failure, or None when one step needs a person."""
    if not message.startswith(OUTDATED):
        return None
    steps = message.split(". ", 1)[1] if ". " in message else ""
    found = AUTOMATIC.fullmatch(steps.strip())
    return QUOTED.findall(found[1]) if found else None


def due_repairs(
    root: Path, groups: list[Group]
) -> tuple[list[tuple[Path, str]], list[str]]:
    """(directory, command) of each repair that a freshness gate asks for, and each failure the job cannot repair."""
    import gate_runner
    from freshness import freshness_waiting, validate_freshness
    from gitleaks_scan import run_gate_command

    repairs: list[tuple[Path, str]] = []
    manual: list[str] = []
    for group in groups:
        for gate in group["checks"]:
            if gate.get("role") != "freshness":
                continue
            directory = root / group["path"]
            command = gate_runner.prepare_command(group, gate, GATE_SECONDS, groups)
            with tempfile.NamedTemporaryFile("w+", suffix=".txt") as report:
                with tempfile.TemporaryFile("w+") as log:
                    run_gate_command(
                        "freshness", command, directory, GATE_SECONDS, report, log
                    )
                report.flush()
                try:
                    validate_freshness(
                        Path(report.name),
                        gate,
                        waiting=freshness_waiting(gate, directory),
                        directory=directory,
                    )
                except ValueError as error:
                    commands = repair_commands(str(error))
                    if commands is None:
                        manual.append(f"{group['path']}: {error}")
                    repairs += [(directory, step) for step in commands or []]
    return repairs, manual


def apply_repairs(
    root: Path, repairs: list[tuple[Path, str]], manual: list[str], steps: Path
) -> int:
    """Run each repair and list it in the steps file, which the PR body names."""
    lines = []
    for directory, command in repairs:
        lines.append(f"{directory.relative_to(root).as_posix()}: {command}")
        print(lines[-1], flush=True)
        subprocess.run(
            ["bash", "-c", command], cwd=directory, check=True, timeout=STEP_SECONDS
        )
    steps.write_text("".join(f"{line}\n" for line in lines))
    if manual:
        print("A person must repair these:\n" + "\n".join(manual), file=sys.stderr)
        return 1
    if not repairs:
        print(
            "Nothing is due: each direct dependency is on its newest release past the cutoff."
        )
    return 0


def repin_mcp(root: Path) -> list[str]:
    """Move each existing Marionette MCP entry to the locked marionette_flutter version; add none."""
    from agy_plugins import plugin_mcp_files
    from mcp_setup import marionette_server
    from project_files import MCP_FILES

    server = marionette_server(root) or {}
    args = server.get("args")
    wanted = str(args[1]) if isinstance(args, list) and len(args) == 2 else ""
    if not MARIONETTE.fullmatch(wanted):
        return []
    moved = []
    for name in (*MCP_FILES, *plugin_mcp_files(root)):
        path = root / name
        if not path.is_file():
            continue
        text = path.read_text()
        if (pinned := MARIONETTE.sub(wanted, text)) != text:
            path.write_text(pinned)
            moved.append(f"{name}: {wanted}")
    return moved


def bump(root: Path, steps: Path) -> int:
    from gate_config import load_groups

    if code := apply_repairs(root, *due_repairs(root, load_groups(root)), steps):
        return code
    moved = repin_mcp(root)
    if not (root / SOURCE_FILE).exists():
        from tool_pins import bump_pins

        pins, failed = bump_pins(root)
        if failed:
            print("Tool pin lookups failed:\n" + "\n".join(failed), file=sys.stderr)
            return 1
        moved += pins
    with steps.open("a") as listed:
        listed.write("".join(f"{line}\n" for line in moved))
    for line in moved:
        print(line, flush=True)
    return 0


def run(command: list[str], root: Path) -> str:
    done = subprocess.run(
        command,
        cwd=root,
        check=False,
        capture_output=True,
        text=True,
        timeout=GATE_SECONDS,
    )
    if done.returncode:
        sys.stderr.write(done.stdout + done.stderr)
        done.check_returncode()
    return done.stdout


def pushed_tree(root: Path) -> str:
    """The tree on origin's bump branch, or "" when the branch does not exist."""
    fetched = subprocess.run(
        ["git", "fetch", "--quiet", "origin", BUMP_REF],
        cwd=root,
        check=False,
        capture_output=True,
        timeout=GATE_SECONDS,
    )
    if fetched.returncode:
        return ""
    return run(["git", "rev-parse", "FETCH_HEAD^{tree}"], root)


def publish(root: Path, base: str, steps: str) -> int:
    """Push the bumped tree to the one bump branch unless origin holds that tree, then open its PR or give the open one the new steps; nothing changed opens nothing."""
    status = run(["git", "status", "--porcelain", "--untracked-files=all"], root)
    if not status.strip():
        print("Nothing is due; no PR.")
        return 0
    workflows = any(
        line[3:].startswith(".github/workflows/") for line in status.splitlines()
    )
    if workflows and os.environ.get("BUMP_TOKEN_SET") != "true":
        print(
            f"The bump moves workflow pins, which the job's own token cannot push; add the {TOKEN_SECRET} secret.",
            file=sys.stderr,
        )
        return 1
    name, email = BOT
    run(["git", "switch", "--force-create", BUMP_BRANCH], root)
    run(["git", "add", "--all"], root)
    run(
        [
            "git",
            "-c",
            f"user.name={name}",
            "-c",
            f"user.email={email}",
            "commit",
            "--quiet",
            "--message",
            BUMP_TITLE,
        ],
        root,
    )
    run(["gh", "auth", "setup-git"], root)
    changed = pushed_tree(root) != run(["git", "rev-parse", "HEAD^{tree}"], root)
    if changed:
        run(["git", "push", "--force", "origin", "HEAD:" + BUMP_REF], root)
    open_pull = run(
        [
            "gh",
            "pr",
            "list",
            "--head",
            BUMP_BRANCH,
            "--state",
            "open",
            "--json",
            "number",
            "--jq",
            ".[].number",
        ],
        root,
    )
    body = BODY.format(
        steps="\n".join(f"- `{line}`" for line in steps.splitlines() if line)
    )
    if number := open_pull.strip():
        if changed:
            run(["gh", "pr", "edit", number, "--body", body], root)
            print(f"Updated the open bump PR #{number}.")
        else:
            print(f"The open bump PR #{number} already holds this bump.")
        return 0
    run(
        [
            "gh",
            "pr",
            "create",
            "--base",
            base,
            "--head",
            BUMP_BRANCH,
            "--title",
            BUMP_TITLE,
            "--body",
            body,
        ],
        root,
    )
    return 0


CHECKOUT = re.compile(r"- uses: actions/checkout@\S+ # \S+")
SETUP_BUN = re.compile(r"- uses: oven-sh/setup-bun@\S+ # \S+")
BUN_DEFAULT = re.compile(
    r"bun-version: \$\{\{ steps\.impact\.outputs\.bun \|\| '([^']+)' \}\}"
)
RUNS_ON = re.compile(r"(?m)^    runs-on: .+$")
JOB_ENV = re.compile(r"(?m)^      (MISE_[A-Z_]+: .+)$")
TOOL_FOLDERS = re.compile(r'(?ms)^          \{\n.*?^          \} >> "\$GITHUB_ENV"$')
STEPS_FILE = '"$RUNNER_TEMP/hard-eng-bump.txt"'
CRON = "7 * * * *"
JOB = re.compile(r"(?m)^  [\w-]+:\n(?:(?: {4}.*)?\n)*")
STEP = re.compile(r"(?m)^      - .+\n(?: {8}.*\n)*")
SETUP_ACTION = re.compile(r"uses: ([\w.-]+/setup-[\w.-]+)@")
MAIN_WORKFLOW = ".github/workflows/hard-eng.yml"


def added_setup_steps(workflow: str, template: str) -> str:
    """Setup steps the project added to its Hard Eng jobs on the bump job's runner; the bump job runs the same tools."""
    runner = RUNS_ON.search(template)
    jobs = [
        job
        for job in JOB.findall(workflow)
        if runner and runner[0] in RUNS_ON.findall(job)
    ]
    steps: list[str] = []
    for step in STEP.findall("".join(jobs)):
        action = SETUP_ACTION.search(step)
        new = action and action[1] not in template and step not in steps
        if new and "steps." not in step:
            steps.append(step)
    return "".join(steps)


def bump_workflow(template: str, base: str, tools: list[str], added: str) -> str:
    """The bump workflow: pins, runner and tool lines from the release's main workflow template, plus the project's added setup steps."""
    checkout, setup_bun = CHECKOUT.search(template), SETUP_BUN.search(template)
    bun, folders = BUN_DEFAULT.search(template), TOOL_FOLDERS.search(template)
    runs_on = RUNS_ON.search(template)
    if not (checkout and setup_bun and bun and folders and runs_on):
        raise ValueError(
            f"The release's workflow template lacks a part that {BUMP_WORKFLOW} copies"
        )
    environment = "".join(f"      {line}\n" for line in JOB_ENV.findall(template))
    run_bump = " ".join(
        [
            'bun x --package="$MISE_PACKAGE" mise --no-config exec "${tools[@]}" --',
            f"uv run --no-project --with pyyaml python .hooks/dependency_bump.py bump {STEPS_FILE}",
        ]
    )
    return f"""name: Hard Eng dependency bump

on:
  schedule:
    - cron: "{CRON}"
  workflow_dispatch:

permissions: {{}}

concurrency:
  group: hard-eng-dependency-bump
  cancel-in-progress: false

jobs:
  dependency-bump:
    name: dependency-bump
{runs_on[0]}
    timeout-minutes: 30
    environment: hard-eng-bump
    permissions:
      contents: write # Push the bump branch.
      pull-requests: write # Open the bump PR.
    env:
{environment}    steps:
      {checkout[0]}
        with:
          ref: {base}
          persist-credentials: false
      - name: Keep the tools in the runner's temporary folder
        run: |
{folders[0]}
      {setup_bun[0]}
        with:
          bun-version: {bun[1]}
{added}      - name: Bump each direct dependency whose newest release passed the freshness cutoff
        env:
          GH_TOKEN: ${{{{ github.token }}}}
          GITHUB_TOKEN: ${{{{ github.token }}}}
          SDK_TOOLS: {" ".join(tools)}
        run: |
          read -r -a tools <<< "$SDK_TOOLS"
          bun x --package="$MISE_PACKAGE" mise --no-config install "${{tools[@]}}" &&
          {run_bump}
      - name: Open the one bump PR, or update it
        env:
          GH_TOKEN: ${{{{ secrets.{TOKEN_SECRET} || github.token }}}}
          BUMP_TOKEN_SET: ${{{{ secrets.{TOKEN_SECRET} != '' }}}}
        run: python3 .hooks/dependency_bump.py publish {base} {STEPS_FILE}
"""


def write_bump_workflow(
    root: Path, source: Path, config: GateConfig, changes: dict[str, str]
) -> None:
    """Plan the bump workflow beside the generated main workflow when a gate checks freshness."""
    from ci_setup import template_text, workflow_extra_tools, workflow_tools
    from shipping import load_policy

    gates = [
        *config["shared"],
        *(gate for package in config["packages"] for gate in package["checks"]),
    ]
    policy = load_policy(root, required=False)
    if policy is None or not any(gate.get("role") == "freshness" for gate in gates):
        return
    tools = list(
        dict.fromkeys(workflow_tools(root, config) + workflow_extra_tools(root, config))
    )
    template = template_text(source)
    main = root / MAIN_WORKFLOW
    workflow = changes.get(MAIN_WORKFLOW) or (
        main.read_text() if main.is_file() else ""
    )
    added = added_setup_steps(workflow, template)
    text = bump_workflow(template, policy["base"], tools, added)
    path = root / BUMP_WORKFLOW
    if not path.is_file() or path.read_text() != text:
        changes[BUMP_WORKFLOW] = text


def main(argv: list[str]) -> int:
    root = Path(__file__).resolve().parents[1]
    if argv[:1] == ["bump"] and len(argv) == 2:
        return bump(root, Path(argv[1]))
    if argv[:1] == ["publish"] and len(argv) == 3:
        return publish(root, argv[1], Path(argv[2]).read_text())
    print("usage: dependency_bump.py bump STEPS | publish BASE STEPS", file=sys.stderr)
    return 2


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
