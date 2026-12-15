"""A core doc names only package scripts and make targets that exist."""

import json
import re
import subprocess
import sys
from pathlib import Path

import doc_checks
import pytest
from conftest import SOURCE
from doc_fixtures import project, refusal
from whole_project import validate_whole_project

PACKAGE = json.dumps(
    {
        "scripts": {"dev": "vite", "test:e2e": "playwright test"},
        "devDependencies": {"eslint": "9.0.0"},
    }
)
MAKEFILE = ".PHONY: test\ntest:\n\tpytest\nbuild lint: deps\n\techo ok\nVERSION := 1\n"


def test_a_core_doc_that_names_a_missing_script_or_target_fails(
    tmp_path: Path,
) -> None:
    files = {
        "README.md": (
            "# App\n\nRun `npm run seed` and `npm run dev`.\n"
            "Then `make deploy` or `make test`.\n"
            "```sh\nnpm run nowhere\n```\n"
            "`npm run preview # don't use this in production`\n"
            '`npm run gone -- --grep "bug #12"`\n'
        ),
        "package.json": PACKAGE,
        "Makefile": MAKEFILE,
        "apps/web/package.json": json.dumps({"scripts": {"start": "next start"}}),
        "apps/web/README.md": "# Web\n\nUse `pnpm run start` or `npm run lint`.\n",
        "cli/Makefile": "all:\n\techo\n",
        "cli/cli.sh": "echo cli\n",
        "cli/README.md": "# Cli\n\n`make cli.o`\n",
        "ops/deploy.md": "# Deploy\n\nSteps.\n",
        "ops/Makefile": "build:\n\techo\n",
        "ops/README.md": "# Ops\n\nSee [deploy](deploy.md), then `make deploy`.\n",
    }
    message = refusal(project(tmp_path, files))
    assert "README.md:3 names `npm run seed`; package.json has no `seed` script" in (
        message
    )
    assert "README.md:4 names `make deploy`; Makefile has no `deploy` target" in message
    assert (
        "apps/web/README.md:3 names `npm run lint`; apps/web/package.json has no "
        "`lint` script" in message
    )
    assert "ops/README.md:3 names `make deploy`; ops/Makefile has no" in message
    assert "README.md:8 names `npm run preview`; package.json has no" in message
    assert "cli/README.md:3 names `make cli.o`; cli/Makefile has no" in message
    assert "README.md:9 names `npm run gone`; package.json has no" in message
    assert message.count(" names `") == 7


def test_a_core_doc_that_names_a_real_script_or_target_passes(tmp_path: Path) -> None:
    files = {
        "README.md": (
            "# App\n\n`npm run dev`, `pnpm run test:e2e`, `cd apps/web && bun run start`,\n"
            "`yarn run eslint`, `bun run scripts/seed.ts`, `npm run <script>`,\n"
            "`pnpm --filter web run start`, `make test`, `make build lint`, `make`,\n"
            "`make -C tools x`, `make VERSION=2 test`, `npm run -s dev`.\n"
        ),
        "package.json": PACKAGE,
        "Makefile": MAKEFILE,
        "apps/web/package.json": json.dumps({"scripts": {"start": "next start"}}),
        "tools/Makefile": "include\t../common.mk\n",
        "tools/README.md": "# Tools\n\n`make generated`\n<!-- `npm run gone` -->\n",
        "ops/Makefile": "-include\tlocal.mk\n",
        "ops/README.md": "# Ops\n\n`make local`\n",
        "lib/Makefile": "sinclude local.mk\n",
        "cli/Makefile": "ifdef DEBUG\n  spaced:\n\techo\nendif\nall:\n\techo\n",
        "cli/tool.c": "int main(void) { return 0; }\n",
        "cli/cli.sh": "echo cli\n",
        "cli/README.md": (
            "# Cli\n\n`make spaced`, `make tool`, `make tool.o`, `$ make all`,\n"
            "`npm run dev -- --grep make install`, `npm run env`,\n"
            '`npm run dev -- --grep "setup; make install flow"`,\n'
            "`npm run dev -- --grep 'setup;' make install`, `make cli`,\n"
            '`npm run dev -- --grep "renders \\"setup; make install flow\\""`.\n'
            "`make all # then (make sure port 5173 is free)`\n"
        ),
        "lib/README.md": "# Lib\n\n<!--\n`npm run old`\n-->\n`make local`\n",
    }
    validate_whole_project(project(tmp_path, files))
    bare = {"README.md": "# Bare\n\n`npm run anything` and `make anything`.\n"}
    validate_whole_project(project(tmp_path, bare, "bare"))


def test_a_script_counts_only_in_the_package_that_the_folder_runs(
    tmp_path: Path,
) -> None:
    files = {
        "README.md": "# App\n\n`bun run seed` and `pnpm run seed.ts`.\n",
        "seed.ts": "console.log(1)\n",
        "package.json": PACKAGE,
        "apps/web/package.json": json.dumps({"scripts": {"start": "next start"}}),
        "apps/web/README.md": "# Web\n\n`npm run dev`\n",
    }
    message = refusal(project(tmp_path, files))
    assert "README.md:3 names `pnpm run seed.ts`; package.json has no" in message
    assert "apps/web/README.md:3 names `npm run dev`; apps/web/package.json" in message
    assert "bun run seed" not in message


def test_a_yarn_or_bun_name_that_is_no_script_gives_no_finding(tmp_path: Path) -> None:
    files = {
        "README.md": "# App\n\n`yarn run tsc`, `bun run tsc` and `bun run gone.ts`.\n",
        "package.json": json.dumps({"devDependencies": {"typescript": "5.0.0"}}),
    }
    validate_whole_project(project(tmp_path, files))


def test_a_core_doc_that_names_a_missing_hard_eng_command_fails(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = {
        ".hooks/hard-eng.py": "# installed launcher\n",
        "README.md": (
            "# App\n\n"
            "Run `python3 .hooks/hard-eng.py bogus`, "
            "`uv run python .hooks/hard-eng.py missing-cmd`, "
            "`uv run --no-sync --with pyyaml python .hooks/hard-eng.py chek`, "
            "`python3 -W ignore .hooks/hard-eng.py badflag`, "
            "and `.hooks/hard-eng.py nope`.\n"
            "Valid: `python3 .hooks/hard-eng.py check --base origin/main`, "
            "`python3 .hooks/hard-eng.py update-pr`, "
            "`python3 .hooks/hard-eng.py look shot.png`, "
            "`python3 .hooks/hard-eng.py mistakes`, "
            "`python3 .hooks/hard-eng.py problem add env x`, "
            "`python3 .hooks/hard-eng.py --help`, "
            "`python3 .hooks/hard-eng.py <command>`, "
            "`git add .hooks/hard-eng.py README.md`.\n"
            "```sh\npython3 .hooks/hard-eng.py fenced-bogus\n```\n"
        ),
        "AGENTS.md": "Check via `python3 .hooks/hard-eng.py nonexistent`.\n",
    }
    calls = 0
    real_commands = doc_checks.hard_eng_commands

    def counted() -> frozenset[str]:
        nonlocal calls
        calls += 1
        return real_commands()

    monkeypatch.setattr(doc_checks, "hard_eng_commands", counted)
    message = refusal(project(tmp_path, files))
    assert calls == 1
    assert (
        "README.md:3 names `hard-eng.py bogus`; .hooks/hard-eng.py has no `bogus` command"
        in message
    )
    assert (
        "README.md:3 names `hard-eng.py missing-cmd`; .hooks/hard-eng.py has no "
        "`missing-cmd` command" in message
    )
    assert (
        "README.md:3 names `hard-eng.py chek`; .hooks/hard-eng.py has no `chek` command"
        in message
    )
    assert (
        "README.md:3 names `hard-eng.py badflag`; .hooks/hard-eng.py has no `badflag` command"
        in message
    )
    assert (
        "README.md:3 names `hard-eng.py nope`; .hooks/hard-eng.py has no `nope` command"
        in message
    )
    assert (
        "AGENTS.md:1 names `hard-eng.py nonexistent`; .hooks/hard-eng.py has no "
        "`nonexistent` command" in message
    )
    assert message.count(" names `hard-eng.py ") == 6

    bare = {"README.md": "# Bare\n\n`python3 .hooks/hard-eng.py bogus`.\n"}
    validate_whole_project(project(tmp_path, bare, "bare"))


def test_hard_eng_commands_constant_matches_the_cli() -> None:
    help_text = subprocess.check_output(
        [sys.executable, str(SOURCE / ".hooks/hard-eng.py"), "--help"],
        cwd=SOURCE,
        text=True,
    )
    match = re.search(r"\{([a-z0-9,-]+)\}", help_text)
    assert match is not None
    runner = (SOURCE / ".hooks/gate_runner.py").read_text()
    routed = re.search(r"sys\.argv\[1:2\] in \(([^)]*)\):", runner)
    assert routed is not None
    direct = set(re.findall(r'\["([a-z-]+)"\]', routed.group(1)))
    assert "mistakes" in direct
    cli_commands = set(match.group(1).split(",")) | direct | {"look"}
    assert doc_checks.hard_eng_commands() == cli_commands
