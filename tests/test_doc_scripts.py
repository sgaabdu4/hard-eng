"""A core doc names only package scripts and make targets that exist."""

import json
from pathlib import Path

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
            "# App\n\nRun `bun run seed` and `npm run dev`.\n"
            "Then `make deploy` or `make test`.\n"
            "```sh\nnpm run nowhere\n```\n"
        ),
        "package.json": PACKAGE,
        "Makefile": MAKEFILE,
        "apps/web/package.json": json.dumps({"scripts": {"start": "next start"}}),
        "apps/web/README.md": "# Web\n\nUse `pnpm run start` or `yarn run lint`.\n",
    }
    message = refusal(project(tmp_path, files))
    assert "README.md:3 names `bun run seed`; package.json has no `seed` script" in (
        message
    )
    assert "README.md:4 names `make deploy`; Makefile has no `deploy` target" in message
    assert (
        "apps/web/README.md:3 names `yarn run lint`; apps/web/package.json has no "
        "`lint` script" in message
    )
    assert message.count(" names `") == 3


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
        "tools/Makefile": "include ../common.mk\n",
        "tools/README.md": "# Tools\n\n`make generated`\n",
    }
    validate_whole_project(project(tmp_path, files))
    bare = {"README.md": "# Bare\n\n`npm run anything` and `make anything`.\n"}
    validate_whole_project(project(tmp_path, bare, "bare"))
