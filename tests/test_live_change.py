"""HE-SEND-LIMIT: a bulk change of live rows goes through `live-change`, which fails and prints the undo when a row outside the list changed."""

import json
import shlex
import subprocess
import sys
from pathlib import Path

import command_guard
import pytest
from conftest import SOURCE, git, init
from live_change import live_change

ROWS = [
    {"$id": "a", "status": "open"},
    {"$id": "b", "status": "open"},
    {"$id": "c", "status": "open"},
]
EDIT = """
import json, sys
rows = json.load(open("table.json"))
for row in rows:
    if row["$id"] in sys.argv[1:]:
        row["status"] = "closed"
json.dump(rows, open("table.json", "w"))
if "fail" in sys.argv:
    sys.exit(3)
"""


@pytest.fixture
def table(tmp_path: Path) -> Path:
    (tmp_path / "table.json").write_text(json.dumps(ROWS))
    (tmp_path / "edit.py").write_text(EDIT)
    (tmp_path / "ids.txt").write_text("# rows to close\na\nb\n")
    return tmp_path


def snapshot() -> str:
    return f"{shlex.quote(sys.executable)} -c 'print(open(\"table.json\").read())'"


def edit(*ids: str) -> str:
    return " ".join([shlex.quote(sys.executable), "edit.py", *ids])


def test_a_change_of_only_the_listed_rows_passes(
    table: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    assert (
        live_change(table, table / "ids.txt", snapshot(), edit("a", "b"), yes=True) == 0
    )
    assert "Passed: only listed rows changed." in capsys.readouterr().out


def test_a_change_that_touches_a_row_outside_the_list_fails_and_prints_the_undo(
    table: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    assert (
        live_change(table, table / "ids.txt", snapshot(), edit("a", "b", "c"), yes=True)
        == 1
    )
    out = capsys.readouterr().out
    assert "Failed: rows outside the list changed: c" in out
    assert '{"id": "c", "before": {"$id": "c", "status": "open"}}' in out


def test_the_dry_run_changes_no_row(
    table: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    assert (
        live_change(
            table, table / "ids.txt", snapshot(), edit("a", "b", "c"), yes=False
        )
        == 0
    )
    assert json.loads((table / "table.json").read_text()) == ROWS
    assert "Apply command, not run" in capsys.readouterr().out


def test_the_command_line_refuses_a_listed_row_that_the_snapshot_lacks(
    table: Path,
) -> None:
    (table / "ids.txt").write_text("a\nz\n")
    done = subprocess.run(
        [
            sys.executable,
            str(SOURCE / ".hooks/hard-eng.py"),
            "live-change",
            "--ids",
            "ids.txt",
            "--snapshot",
            snapshot(),
            "--apply",
            edit("a"),
            "--yes",
        ],
        cwd=table,
        capture_output=True,
        text=True,
        check=False,
    )
    assert done.returncode == 1
    assert "listed rows not in the snapshot: z" in done.stdout + done.stderr
    assert json.loads((table / "table.json").read_text()) == ROWS


def test_an_apply_command_that_fails_after_a_change_still_prints_the_undo(
    table: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    assert (
        live_change(table, table / "ids.txt", snapshot(), edit("a", "fail"), yes=True)
        == 1
    )
    out = capsys.readouterr().out
    assert "Failed: the apply command failed" in out
    assert '{"id": "a", "before": {"$id": "a", "status": "open"}}' in out


def test_a_second_snapshot_that_fails_points_to_the_before_rows(
    table: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    script = table / "apply.py"
    script.write_text(
        "import os, subprocess, sys\n"
        "subprocess.run([sys.executable, 'edit.py', 'a'], check=True)\n"
        "os.remove('table.json')\n"
    )
    assert (
        live_change(
            table,
            table / "ids.txt",
            snapshot(),
            f"{shlex.quote(sys.executable)} apply.py",
            yes=True,
        )
        == 1
    )
    out = capsys.readouterr().out
    assert "Failed: the second snapshot failed" in out
    assert "before.json" in out


SCRIPT = "scripts/fix.mjs"
HELPER = "python3 .hooks/hard-eng.py live-change --ids ids.txt"
READY_LINE = f"Live data: {SCRIPT}; dry run: 12 rows; backup: /tmp/before.json\n"


@pytest.fixture
def project(tmp_path: Path) -> Path:
    root = tmp_path / "app"
    init(root)
    for name in (SCRIPT, "scripts/read.mjs"):
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text("console.log(1)\n")
    (root / "environments").mkdir()
    for env in ("local", "staging", "production"):
        (root / f"environments/{env}.json").write_text("{}\n")
    (root / ".hooks").mkdir()
    (root / ".hooks/hard-eng.py").write_text("print(1)\n")
    git(root, "add", ".")
    git(root, "commit", "-qm", "scripts")
    git(root, "branch", "-M", "main")
    git(root, "update-ref", "refs/remotes/origin/main", "HEAD")
    git(root, "checkout", "-qb", "task")
    return root


def plan(root: Path, status: str, line: str) -> None:
    (root / "features/fix").mkdir(parents=True, exist_ok=True)
    (root / "features/fix/PLAN.md").write_text(
        f"# Fix rows\n\nStatus: {status}\n\n## Outcome + scope\n\n{line}"
    )


def refusal(root: Path, command: str, agy: bool = False) -> str | None:
    payload: dict[str, object] = (
        {"toolCall": {"name": "run_command", "args": {"CommandLine": command}}}
        if agy
        else {"tool_name": "Bash", "tool_input": {"command": command}}
    )
    payload["cwd"] = str(root)
    found = command_guard.decision(payload)
    if found is None:
        return None
    if agy:
        return str(found["reason"])
    output = found["hookSpecificOutput"]
    assert isinstance(output, dict)
    return str(output["permissionDecisionReason"])


def test_a_production_run_of_a_script_that_is_not_on_the_base_branch_is_refused(
    project: Path,
) -> None:
    """#939: a production run of an unmerged script was allowed; it is refused, and the message names the helper."""
    (project / "scripts/new.mjs").write_text("console.log(2)\n")
    plan(project, "Ready", READY_LINE.replace(SCRIPT, "scripts/new.mjs"))
    for command in (
        "node scripts/new.mjs --env-file environments/production.json",
        "node --env-file=.env.production.local scripts/new.mjs",
        "set -a; source .env.production; bun scripts/new.mjs",
    ):
        reason = refusal(project, command)
        assert reason is not None, command
        assert "scripts/new.mjs" in reason
        assert "live-change" in reason
    git(project, "add", "scripts/new.mjs")
    git(project, "commit", "-qm", "new script")
    command = "node scripts/new.mjs --env-file environments/production.json"
    assert "unmerged commits" in str(refusal(project, command, agy=True))
    (project / ".gitignore").write_text("scripts/ignored.mjs\n")
    (project / "scripts/ignored.mjs").write_text("console.log(3)\n")
    git(project, "add", ".gitignore")
    git(project, "commit", "-qm", "ignore")
    git(project, "update-ref", "refs/remotes/origin/main", "HEAD")
    plan(project, "Ready", READY_LINE.replace(SCRIPT, "scripts/ignored.mjs"))
    ignored = "node scripts/ignored.mjs --env-file .env.production"
    assert "is not on origin/main" in str(refusal(project, ignored))
    hooked = subprocess.run(
        [sys.executable, str(SOURCE / ".hooks/polling.py")],
        input=json.dumps(
            {
                "tool_name": "Bash",
                "cwd": str(project),
                "tool_input": {"command": command},
            }
        ),
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    assert '"permissionDecision": "deny"' in hooked


def test_a_production_run_of_a_script_with_local_edits_is_refused(
    project: Path,
) -> None:
    plan(project, "Ready", READY_LINE)
    command = f"node {SCRIPT} --env-file environments/production.json"
    assert refusal(project, command) is None
    (project / SCRIPT).write_text("console.log('edited')\n")
    assert f"local edits or untracked code outside the plans ({SCRIPT})" in str(
        refusal(project, command)
    )


def test_a_production_run_of_a_merged_script_needs_a_ready_plan_line(
    project: Path,
) -> None:
    command = f"node {SCRIPT} --env-file environments/production.json"
    assert "no Ready plan" in str(refusal(project, command))
    plan(project, "Draft", READY_LINE)
    assert "no Ready plan" in str(refusal(project, command))
    plan(project, "Ready", f"Live data: {SCRIPT}; backup: /tmp/before.json\n")
    assert "do not match" in str(refusal(project, command))
    plan(project, "Ready", READY_LINE)
    assert refusal(project, command) is None


@pytest.mark.parametrize(
    "command",
    [
        "node scripts/new.mjs --env-file environments/staging.json",
        "node scripts/new.mjs --env-file environments/local.json",
        "node --env-file=.env.local scripts/new.mjs",
        "set -a; source .env.test; bun scripts/new.mjs",
    ],
)
def test_a_run_with_test_or_local_settings_passes(project: Path, command: str) -> None:
    assert refusal(project, command) is None


def test_the_helper_passes_a_merged_script_with_a_ready_plan_and_refuses_an_unmerged_one(
    project: Path,
) -> None:
    plan(project, "Ready", READY_LINE + "Live data: scripts/read.mjs; read only\n")
    read = "'node scripts/read.mjs --env-file environments/production.json'"
    merged = f"{HELPER} --snapshot {read} --apply 'node {SCRIPT} --env-file environments/production.json' --yes"
    assert refusal(project, merged) is None
    (project / "scripts/new.mjs").write_text("console.log(2)\n")
    unmerged = merged.replace(SCRIPT, "scripts/new.mjs")
    assert "scripts/new.mjs" in str(refusal(project, unmerged))


def test_a_helper_dry_run_judges_only_its_snapshot(project: Path) -> None:
    plan(project, "Ready", "Live data: scripts/read.mjs; read only\n")
    apply = "'node scripts/new.mjs --env-file environments/production.json'"
    read = "'node scripts/read.mjs --env-file environments/production.json'"
    assert refusal(project, f"{HELPER} --snapshot {read} --apply {apply}") is None


COMMON = [
    "git status",
    "git diff --stat",
    "ls -la",
    "uv run pytest -q",
    "cat README.md",
    "rg foo src",
    "git log --oneline -5",
    "python3 .hooks/hard-eng.py check --base origin/develop",
    "node scripts/build.mjs",
    "make lint",
]
MANAGER_COMMANDS = ["npm test", "pnpm lint", "yarn build", "bun run dev"]


PROD_WORDS = [
    "ls src/products",
    "grep -rn production docs",
    "npm run build:prod",
    "cat docs/production-notes.md",
    "rg -n prod src",
    "git log --grep=prod",
    "cd products && ls",
    "pytest tests/test_production_flags.py",
    "echo reproduce",
    "node scripts/build-prod.mjs",
]


def loaded(folder: Path, commands: list[str]) -> str:
    code = (
        "import sys\n"
        f"sys.path.insert(0, {str(SOURCE / '.hooks')!r})\n"
        "import command_guard\n"
        "before = set(sys.modules)\n"
        f"for command in {commands!r}:\n"
        f"    payload = {{'tool_name': 'Bash', 'cwd': {str(folder)!r}, 'tool_input': {{'command': command}}}}\n"
        "    assert command_guard.decision(payload) is None, command\n"
        "print(sorted(set(sys.modules) - before))\n"
    )
    done = subprocess.run(
        [sys.executable, "-c", code], capture_output=True, text=True, check=True
    )
    return done.stdout.strip()


def test_a_command_with_no_prod_or_package_manager_loads_no_new_module(
    tmp_path: Path,
) -> None:
    (tmp_path / ".env.production").write_text("URL=x\n")
    (tmp_path / "package.json").write_text('{"scripts": {"test": "vitest"}}\n')
    assert loaded(tmp_path, COMMON) == "[]"


def test_a_package_manager_command_loads_only_the_production_scan(
    tmp_path: Path,
) -> None:
    (tmp_path / "package.json").write_text('{"scripts": {"test": "vitest"}}\n')
    assert loaded(tmp_path, MANAGER_COMMANDS) == "['production_scan']"


def test_a_package_manager_command_beside_production_scripts_loads_only_the_scan(
    tmp_path: Path,
) -> None:
    (tmp_path / "package.json").write_text(
        json.dumps(
            {
                "scripts": {
                    "test": "vitest",
                    "migrate:prod": "node --env-file=.env.production x.mjs",
                }
            }
        )
    )
    assert loaded(tmp_path, MANAGER_COMMANDS) == "['production_scan']"


def test_a_command_with_a_prod_word_loads_only_the_names_and_the_scan(
    tmp_path: Path,
) -> None:
    assert loaded(tmp_path, PROD_WORDS) == "['env_config_names', 'production_scan']"


HOOK_ENTRY = """
import contextlib, io, json, runpy, sys
sys.path.insert(0, {hooks!r})
for command in {commands!r}:
    payload = {{"tool_name": "Bash", "cwd": {folder!r}, "tool_input": {{"command": command}}}}
    sys.stdin = io.TextIOWrapper(io.BytesIO(json.dumps(payload).encode()))
    with contextlib.suppress(SystemExit):
        runpy.run_path({entry!r}, run_name="__main__")
print(sorted({{"production_scan", "env_config_names", "live_change"}} & set(sys.modules)))
"""


def test_the_bash_hook_entry_loads_no_production_module_for_a_command_with_no_hint_word(
    tmp_path: Path,
) -> None:
    (tmp_path / ".env.production").write_text("URL=x\n")
    (tmp_path / "package.json").write_text('{"scripts": {"test": "vitest"}}\n')
    code = HOOK_ENTRY.format(
        hooks=str(SOURCE / ".hooks"),
        commands=COMMON,
        folder=str(tmp_path),
        entry=str(SOURCE / ".hooks/polling.py"),
    )
    done = subprocess.run(
        [sys.executable, "-c", code], capture_output=True, text=True, check=True
    )
    assert done.stdout.strip().splitlines()[-1] == "[]"


def test_the_command_word_reader_loads_no_production_module() -> None:
    code = (
        f"import sys; sys.path.insert(0, {str(SOURCE / '.hooks')!r}); import command_words\n"
        "print('production_scan' in sys.modules)"
    )
    done = subprocess.run(
        [sys.executable, "-c", code], capture_output=True, text=True, check=True
    )
    assert done.stdout.strip() == "False"


def test_the_guard_hint_words_cover_every_scan_trigger() -> None:
    from command_words import MANAGERS as SCRIPT_MANAGERS
    from env_config_names import ENV_DIR, PRODUCTION, PRODUCTION_DOTENVS
    from production_scan import MANAGERS, PRODUCTION_MARK

    assert MANAGERS == SCRIPT_MANAGERS
    names = [f"{ENV_DIR}/{PRODUCTION}.json", *PRODUCTION_DOTENVS]
    assert all(PRODUCTION_MARK in name for name in names)
    triggers = [PRODUCTION_MARK, *MANAGERS]
    assert all(
        any(hint in word for hint in command_guard.PRODUCTION_HINTS)
        for word in triggers
    )


@pytest.mark.parametrize(
    "command",
    [
        "cat scripts/new.mjs .env.production.local",
        "git diff origin/main -- scripts/new.mjs environments/production.json",
        "git add scripts/new.mjs environments/production.json",
    ],
)
def test_reading_a_script_beside_a_production_file_passes(
    project: Path, command: str
) -> None:
    assert refusal(project, command) is None


def test_a_production_run_from_outside_a_checkout_is_refused(project: Path) -> None:
    outside = project.parent
    for command in (
        "cd app && node scripts/fix.mjs --env-file .env.production",
        "cd app/scripts && node fix.mjs --env-file ../environments/production.json",
        f"node {project}/scripts/fix.mjs --env-file {project}/environments/production.json",
    ):
        assert "outside any checkout" in str(refusal(outside, command)), command


def test_an_abbreviated_helper_option_is_read_as_the_helper_reads_it(
    project: Path,
) -> None:
    apply = "'node scripts/new.mjs --env-file environments/production.json'"
    for command in (
        f"{HELPER} --snapshot x --apply {apply} --ye",
        f"{HELPER} --snapshot x --app={apply} --yes",
    ):
        assert refusal(project, command) is not None, command


@pytest.mark.parametrize(
    "command",
    [
        'git commit -m "node scripts/new.mjs --env-file .env.production"',
        'echo "node scripts/new.mjs --env-file .env.production"',
        'grep -n "node scripts/new.mjs --env-file .env.production" README.md',
        "cat > notes.md <<'EOF'\nnode scripts/new.mjs --env-file .env.production\nEOF",
    ],
)
def test_quoted_text_that_names_a_production_run_passes(
    project: Path, command: str
) -> None:
    assert refusal(project, command) is None


PACKAGE_SCRIPTS = {
    "migrate:prod": "node --env-file=.env.production scripts/new.mjs",
    "again:prod": "npm run migrate:prod",
    "fix": "node scripts/new.mjs",
    "lint:prod": "eslint .",
    "report:prod": "node --env-file=.env.production scripts/fix.mjs",
    "migrateProd": "node --env-file=.env.production scripts/new.mjs",
    "quoted:prod": 'node --env-file=".env.production" scripts/new.mjs',
    "start": "node --env-file=.env.production scripts/new.mjs",
}
RUN_FORMS = [
    "npm run migrate:prod",
    "pnpm run migrate:prod",
    "pnpm migrate:prod",
    "yarn migrate:prod",
    "yarn run migrate:prod",
    "bun run migrate:prod",
    "npm run fix -- --env-file .env.production",
    "npm start",
    "npm run again:prod",
    "npm run migrateProd",
    "npm run quoted:prod",
    "bash -lc 'npm run migrate:prod'",
    "npm run --silent migrate:prod",
    "bun --bun run migrate:prod",
    "pnpm --filter web run migrate:prod",
    "eval 'npm run migrate:prod'",
    "pnpm --reporter silent migrate:prod",
    "pnpm --loglevel error migrate:prod",
    "npm run -w web migrate:prod",
]


@pytest.mark.parametrize("command", RUN_FORMS)
def test_a_package_script_run_is_judged_as_its_command(
    project: Path, command: str
) -> None:
    (project / "package.json").write_text(json.dumps({"scripts": PACKAGE_SCRIPTS}))
    assert refusal(project, command) is not None


def test_a_package_script_with_no_production_run_passes(project: Path) -> None:
    (project / "package.json").write_text(json.dumps({"scripts": PACKAGE_SCRIPTS}))
    assert refusal(project, "npm run lint:prod") is None
    assert refusal(project, "npm run missing:prod") is None
    assert refusal(project, 'git commit -m "npm start fails"') is None
    assert refusal(project, "git log --grep 'yarn start'") is None


def test_a_read_only_plan_line_lets_a_merged_script_run_with_production_settings(
    project: Path,
) -> None:
    command = f"node {SCRIPT} --env-file environments/production.json"
    plan(project, "Ready", f"Live data: {SCRIPT}; read only\n")
    assert refusal(project, command) is None
    plan(
        project,
        "Ready",
        f"Live data: {SCRIPT}; read only\nLive data: {SCRIPT}; close the open rows\n",
    )
    assert "dry run: <N> rows" in str(refusal(project, command))


@pytest.mark.parametrize("mark", ["- ", "* ", "  - "])
def test_a_plan_line_in_a_list_counts(project: Path, mark: str) -> None:
    plan(project, "Ready", mark + READY_LINE)
    assert refusal(project, f"node {SCRIPT} --env-file .env.production") is None
