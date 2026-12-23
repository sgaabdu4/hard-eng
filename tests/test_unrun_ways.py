"""HE-TEST-RUNS: forms of real CI files, package tools and task files; a false alarm or a hidden file fails here."""

import json
from pathlib import Path
from time import perf_counter

import pytest
from conftest import seed_repo
from test_unrun_tests import (
    CI,
    Files,
    blocks,
    gates,
    manifest,
    scripts,
    specs,
    unrun,
    workflow,
)

E2E = "playwright test"
WEB = specs("web/e2e/a.spec.ts", "api/e2e/b.spec.ts")
TWO = {
    **WEB,
    "web/package.json": scripts({"test:e2e": E2E}),
    "api/package.json": scripts({"test:e2e": E2E}),
}
ONE = specs("e2e/a.spec.ts", "e2e/b.spec.ts")
ROOT_CONFIG = {"playwright.config.ts": 'export default { testDir: "./e2e" };\n'}
UNIT = {"tests/unit/test_a.py": "def test_a() -> None: ...\n"}


def pipeline(*lines: str) -> str:
    return "\n".join([*lines, ""])


def job(command: str) -> str:
    return f"unit:\n  script:\n    - {command}\n"


def called(default: str) -> str:
    return (
        "on:\n  workflow_call:\n    inputs:\n      dir:\n        type: string\n"
        f"{default}jobs:\n  t:\n    runs-on: ubuntu-latest\n    steps:\n"
        "      - run: npx playwright test\n        working-directory: ${{ inputs.dir }}\n"
    )


CALLER = (
    "on: push\njobs:\n  a:\n    strategy:\n      matrix:\n        dir: [web, api]\n"
    "    uses: ./.github/workflows/r.yml\n    with:\n      dir: ${{ matrix.dir }}\n"
)
ENV_FILE = (
    "on: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    env:\n      T: e2e/a.spec.ts\n"
    '    steps:\n      - run: echo "T=e2e/b.spec.ts" >> "$GITHUB_ENV"\n'
    "      - run: npx playwright test $T\n"
)
RUNS: dict[str, Files] = {
    "turbo task with a colon": {CI: workflow("npx turbo run test:e2e"), **TWO},
    "lerna task with a colon": {CI: workflow("npx lerna run test:e2e"), **TWO},
    "turbo needs": {CI: workflow("turbo run ci"), **TWO}
    | {"turbo.json": '{"tasks": {"ci": {"dependsOn": ["test:e2e"]}}}'},
    "turbo package task": {CI: workflow("turbo run web#test:e2e api#test:e2e"), **TWO},
    "filter and a program": {
        CI: workflow("pnpm --filter './*' playwright test"),
        **TWO,
    },
    "yarn workspace and a program": {
        CI: workflow("yarn workspace web playwright test && cd api && yarn test:e2e")
    }
    | {**TWO, "web/package.json": '{"name": "web"}'},
    "recursive exec": {CI: workflow("pnpm -r exec playwright test")}
    | {**TWO, **ROOT_CONFIG, "package.json": "{}"},
    "npm exec in a workspace": {
        CI: workflow("npm exec --workspace=web --workspace=api -- playwright test")
    }
    | {**TWO, **ROOT_CONFIG, "package.json": "{}"},
    "yarn foreach with a filter": {
        CI: workflow("yarn workspaces foreach -A --include '*' run test:e2e"),
        **TWO,
    },
    "option with a value": {CI: workflow("npm --loglevel error run e2e"), **ONE}
    | {"package.json": manifest(e2e=E2E)},
    "recursive with a number": {
        CI: workflow("pnpm -r --workspace-concurrency 1 run test:e2e"),
        **TWO,
    },
    "root of the workspace": {CI: workflow("cd web && pnpm -w run e2e"), **ONE}
    | {"package.json": manifest(e2e=E2E), "web/package.json": "{}"},
    "jest pattern with a group": {CI: workflow("npx jest"), **ONE}
    | {
        "jest.config.js": 'module.exports = {testMatch: ["**/?(*.)(spec|test).ts?(x)"]};'
    },
    "gitlab local include": {
        ".gitlab-ci.yml": pipeline("include:", "  - local: /ci/t.yml"),
        "ci/t.yml": job("pytest tests/unit"),
        **UNIT,
    },
    "gitlab include pattern": {
        ".gitlab-ci.yml": pipeline("include: 'ci/*.yml'"),
        "ci/t.yml": job("pytest tests/unit"),
        **UNIT,
    },
    "gitlab extends an included job": {
        ".gitlab-ci.yml": pipeline("include: ci/t.yml", "unit:", "  extends: .t"),
        "ci/t.yml": "." + job("pytest tests/unit").replace("unit", "t", 1),
        **UNIT,
    },
    "gitlab child pipeline": {
        ".gitlab-ci.yml": pipeline("a:", "  trigger:", "    include: ci/child.yml"),
        "ci/child.yml": job("pytest tests/unit"),
        **UNIT,
    },
    "gitlab rule variable": {
        ".gitlab-ci.yml": pipeline(
            "unit:",
            "  variables: {T: tests/other}",
            "  rules:",
            "    - if: $NIGHT",
            "      variables: {T: tests/unit}",
            "  script: [pytest $T]",
        ),
        **UNIT,
    },
    "popd": {CI: workflow("pushd api; npm ci; popd; npx playwright test"), **ONE},
    "folder before": {CI: workflow("cd api; npm ci; cd -; npx playwright test"), **ONE},
    "two branches": {
        CI: workflow(
            "if a; then T=e2e/a; else T=e2e/b; fi; npx playwright test $T",
        ),
        **ONE,
    },
    "two folders": {
        CI: workflow("if a; then cd web; else cd api; fi; npm run test:e2e"),
        **TWO,
    },
    "case": {
        CI: workflow(
            'case "$1" in a) T=e2e/a;; *) T=e2e/b;; esac; npx playwright test $T'
        ),
        **ONE,
    },
    "loop of folders": {
        CI: workflow("for d in web api; do (cd $d && npm run test:e2e); done"),
        **TWO,
    },
    "list that grows": {
        CI: workflow("t=(e2e/a); t+=(e2e/b); npx playwright test ${t[@]}"),
        **ONE,
    },
    "function that moves": {
        CI: workflow(
            "go() { cd web; }; go; npm run test:e2e; cd ../api; yarn test:e2e"
        ),
        **TWO,
    },
    "env file": {CI: ENV_FILE, **ONE},
    "called with a matrix": {
        CI: CALLER,
        ".github/workflows/r.yml": called("        default: web\n"),
        **WEB,
    },
    "called with a matrix and no default": {
        CI: CALLER,
        ".github/workflows/r.yml": called(""),
        **WEB,
    },
    "dynamic folder": {CI: workflow("npx vitest run"), **ONE}
    | {
        "vitest.config.ts": 'export default {test: {exclude: ["app/[user-id]/**"], include: ["e2e/**"]}};'
    },
    "broken pytest settings": {CI: workflow("pytest"), **UNIT}
    | {"pyproject.toml": "[tool.pytest\n"},
    "firebase": {CI: workflow('npx firebase emulators:exec "npm run e2e"'), **ONE}
    | {"package.json": manifest(e2e=E2E)},
    "find": {
        CI: workflow(
            "find . -name playwright.config.ts -execdir npx playwright test \\;"
        ),
        **ONE,
    },
    "secrets tool": {CI: workflow("doppler run --config ci -- npm run e2e"), **ONE}
    | {"package.json": manifest(e2e=E2E)},
    "compose": {CI: workflow("docker compose run --rm ci npm run e2e"), **ONE}
    | {"package.json": manifest(e2e=E2E)},
    "bash with options": {
        CI: workflow("bash -eo pipefail -c 'npx playwright test'"),
        **ONE,
    },
    "script with options": {CI: workflow("bash -euo pipefail scripts/x.sh"), **ONE}
    | {"scripts/x.sh": "npx playwright test\n"},
    "shell text in a shell": {
        CI: workflow("bash <<'EOF'\nnpx playwright test\nEOF"),
        **ONE,
    },
    "python option": {CI: workflow("python -W error -X dev -m pytest"), **UNIT},
    "node and a package file": {
        CI: workflow("node --inspect ./node_modules/.bin/playwright test"),
        **ONE,
    },
    "node and jest": {
        CI: workflow("node --experimental-vm-modules node_modules/jest/bin/jest.js"),
        **ONE,
    },
    "image that runs tests": {CI: workflow("docker build --target test ."), **ONE}
    | {"Dockerfile": "FROM node\nRUN npm run e2e\n"},
    "makefile in a makefile": {CI: workflow("make unit"), **UNIT}
    | {"Makefile": "include x.mk\n", "x.mk": "unit:\n\tpytest tests/unit\n"},
    "make pattern": {CI: workflow("make test-unit"), **UNIT}
    | {"Makefile": "test-%:\n\tpytest tests/$*\n"},
    "make with a value": {CI: workflow("make test T=tests/unit"), **UNIT}
    | {"Makefile": "T ?= tests/other\ntest:\n\tpytest $(T)\n"},
    "make with nested values": {CI: workflow("make unit"), **UNIT}
    | {
        "Makefile": "VENV := .venv\nPY := $(VENV)/bin/python\nARGS ?=\n.PHONY: unit\nunit:\n\t$(PY) -m pytest tests $(ARGS)\n"
    },
    "just import": {CI: workflow("just unit"), **UNIT}
    | {"justfile": "import 'x.just'\n", "x.just": "unit:\n    pytest tests\n"},
    "mise file": {CI: workflow("mise run unit"), **UNIT}
    | {".mise.toml": '[tasks.unit]\nrun = "pytest"\n'},
    "other task tools": {CI: workflow("task unit"), **UNIT},
    "poe": {CI: workflow("poe unit"), **UNIT},
    "bazel": {CI: workflow("bazel run //:unit"), **UNIT},
    "wireit": {CI: workflow("npm run ci"), **ONE}
    | {"package.json": manifest(ci="wireit")},
    "changed config": {CI: workflow("npx playwright test"), **ONE}
    | {
        "playwright.config.ts": 'const config = { projects: [{ testDir: "./old" }] };\nconfig.projects.push({ testDir: "./e2e" });\nexport default config;\n'
    },
}


LINKED = {
    **TWO,
    "web/package.json": json.dumps(
        {"name": "web", "scripts": {"e2e": E2E}, "dependencies": {"api": "workspace:*"}}
    ),
    "api/package.json": json.dumps({"name": "api", "scripts": {"e2e": E2E}}),
}
OLD = {
    "old.config.ts": 'export default { test: { include: ["e2e/**"] } };\n',
    "vitest.config.ts": 'export default { test: { include: ["src/**"] } };\n',
}
PAIR = {**UNIT, **specs("tests/other/test_b.py")}
RUNS |= {
    "options of a program": {
        CI: workflow("yarn vitest --config=old.config.ts --run"),
        **ONE,
        **OLD,
    },
    "options of a script": {CI: workflow("yarn unit --config=old.config.ts"), **ONE}
    | {**OLD, "package.json": manifest(unit="vitest run")},
    "filter with what it needs": {
        CI: workflow("turbo run e2e --filter=web..."),
        **LINKED,
    },
    "filter with what needs it": {CI: workflow("pnpm --filter ...api e2e"), **LINKED},
    "shared workflow that tests": {
        CI: "on: push\njobs:\n  a:\n    uses: org/deploy/.github/workflows/build-test-deploy.yml@v1\n",
        **ONE,
    },
    "gitlab job in two files": {
        ".gitlab-ci.yml": pipeline(
            "include:", "# shared", "  - local: [ci/t.yml]", "unit:", "  tags: [a]"
        ),
        "ci/t.yml": job("pytest tests/unit"),
        **UNIT,
    },
    "gitlab pipeline that starts itself": {
        ".gitlab-ci.yml": job("pytest")
        + pipeline("again:", "  trigger:", "    include: .gitlab-ci.yml"),
        **UNIT,
    },
    "makefiles by pattern": {CI: workflow("make ci"), **UNIT}
    | {"Makefile": "include mk/*.mk\nci: unit\n", "mk/a.mk": "unit:\n\tpytest\n"},
    "makefiles on one line": {CI: workflow("make ci"), **UNIT}
    | {"Makefile": "include b.mk a.mk\nci: unit\n", "a.mk": "unit:\n\tpytest\n"},
    "make with a shell value": {
        CI: workflow("SUITE=unit make test", "make test"),
        **PAIR,
    }
    | {"Makefile": "SUITE ?= other\ntest:\n\tpytest tests/$(SUITE)\n"},
    "make with two values": {CI: workflow("make test"), **PAIR}
    | {
        "Makefile": "ifeq ($(CI),1)\nT := tests/unit\nelse\nT := tests/other\nendif\ntest:\n\tpytest $(T)\n"
    },
    "make exact before pattern": {CI: workflow("make t-unit"), **UNIT}
    | {"Makefile": "t-%:\n\techo $*\nt-unit:\n\tpytest\n"},
    "make with a named need": {CI: workflow("make test"), **UNIT}
    | {"Makefile": "D := unit\ntest: $(D)\nunit:\n\tpytest\n"},
    "one function in two steps": {
        CI: workflow(
            "in_web() { cd web; }\nin_web\nnpm run lint",
            "in_web() { cd web; }\nin_web\nnpm run test:e2e",
            "in_web() { cd api; }\nin_web\nnpm run test:e2e",
        ),
        **TWO,
        "package.json": scripts({"test:e2e": "echo no"}),
    },
    "publish script": {CI: workflow("npm publish"), **ONE}
    | {"package.json": manifest(prepublishOnly=E2E)},
    "script that a step writes": {
        CI: workflow("cat > run.sh <<'EOF'\nnpx playwright test\nEOF\nbash run.sh"),
        **ONE,
    },
    "script that an earlier step writes": {
        CI: workflow(
            "echo npx playwright test | tee run.sh", "chmod +x run.sh", "./run.sh"
        ),
        **ONE,
    },
    "bun with one exact file": {
        CI: workflow("bun test ./src/__tests__/a.ts"),
        "src/__tests__/a.ts": 'test("adds", () => {});\n',
    },
    "function called twice": {
        CI: workflow("go() { (cd $1; npm run test:e2e); }\ngo web\ngo api\ngo web"),
        **TWO,
    },
    "default task": {CI: workflow("npx gulp"), **ONE},
    "wheel builder": {
        CI: "on: push\njobs:\n  a:\n    runs-on: x\n    steps:\n      - uses: pypa/cibuildwheel@v2\n",
        **UNIT,
    },
    "setup file": {CI: workflow("python setup.py test"), **UNIT},
}


@pytest.mark.parametrize("way", RUNS)
def test_a_real_way_to_a_test_gives_no_false_alarm(tmp_path: Path, way: str) -> None:
    """HE-TEST-RUNS: each form runs every test file of its project."""
    assert unrun(tmp_path, RUNS[way]) == []


SHARED = "on: push\njobs:\n  a:\n    uses: org/shared/.github/workflows/lock-threads.yml@v2\n"
QUIET = [
    "npx nx affected -t build",
    "npx nx run-many -t lint typecheck",
    "npx ng build",
    "npx cypress install && npx cypress verify",
    'psql -c "CREATE DATABASE app_test" && createdb test',
    "zip -r out.zip test-results && unzip test-data.zip && ln -s .env.test .env",
    "npx openapi-typescript spec.yaml",
    "npx dotenv -e .env.test -- prisma migrate deploy",
    "pnpm run typecheck",
    "npm run check",
    "sh scripts/test.sh",
    "bazel build //app",
    "yarn vitest --version && npx jest --clearCache && pytest --help",
    "swift test && task generate && mvn -B package",
    "npx turbo run build $ARGS",
]


@pytest.mark.parametrize("command", [*QUIET, ""])
def test_an_ordinary_command_hides_no_unrun_file(tmp_path: Path, command: str) -> None:
    """HE-TEST-RUNS: a build, a tool with a test word in its arguments, or shell syntax is no possible test run."""
    pairs = {
        "typecheck": "react-router typegen && tsgo --noEmit",
        "check": "svelte-kit sync && svelte-check",
    }
    loop = (
        "run_tests() {\n  for i in 1 2; do npx playwright test e2e/a; done\n}\n"
        'case "$1" in\n  a) run_tests ;;\n  *) run_tests ;;\nesac\n'
    )
    files = {
        CI: workflow(command) if command else SHARED,
        "package.json": scripts(pairs),
        "scripts/test.sh": loop,
        **ONE,
    }
    assert "e2e/b.spec.ts" in unrun(tmp_path, files)


def test_an_exec_in_one_package_hides_no_file_of_another(tmp_path: Path) -> None:
    """HE-TEST-RUNS: a program that a workspace filter starts runs in that package."""
    files = {CI: workflow("pnpm --filter web exec playwright test"), **TWO}
    files |= {"web/package.json": '{"name": "web"}', "package.json": "{}"}
    assert unrun(tmp_path, files) == ["api/e2e/b.spec.ts"]


def test_a_runner_that_takes_files_runs_only_those(tmp_path: Path) -> None:
    """HE-TEST-RUNS: file names behind `borp` or `tape` are the files that run."""
    files = {CI: workflow("npx borp e2e/a.spec.ts", "npx tape 'e2e/a.*'"), **ONE}
    assert unrun(tmp_path, files) == ["e2e/b.spec.ts"]


def test_names_of_other_runners_are_test_files_too(tmp_path: Path) -> None:
    """HE-TEST-RUNS: `*_test.py`, `*_test.ts` and `__tests__` hold tests; a helper there does not."""
    test = 'test("adds", () => {});\n'
    files = {
        CI: workflow("echo done"),
        "app/b_test.py": "def test_b() -> None: ...\n",
        "lib/c_test.ts": test,
        "lib/__tests__/d.ts": test,
        "lib/__tests__/helper.ts": "export const ok = /a/.test(name);\n",
        "lib/__tests__/shared.ts": f"export function cases() {{\n  {test}}}\n",
        "load/load_test.py": "class LoadTestUser(HttpUser): ...\n",
    }
    assert unrun(tmp_path, files) == [
        "app/b_test.py",
        "lib/__tests__/d.ts",
        "lib/c_test.ts",
    ]


def test_scripts_that_start_each_other_are_read_once(tmp_path: Path) -> None:
    """HE-TEST-RUNS: packages that build each other do not multiply the work."""
    build = {"build": "pnpm --filter @x/shared build && tsc", "test": "turbo run test"}
    files = {f"p{at}/package.json": json.dumps({"scripts": build}) for at in range(30)}
    files |= {CI: workflow("pnpm -r build", "turbo run test"), **ONE}
    assert unrun(tmp_path, files) == [*ONE]


@pytest.mark.parametrize(
    "run",
    [
        "npx vitest run e2e/*.spec.ts",
        "for d in p*/; do cd $d; ls; cd ..; done\n" * 6 + "npx vitest run",
    ],
)
def test_long_lists_and_loops_stay_fast(tmp_path: Path, run: str) -> None:
    """HE-TEST-RUNS: 2,000 file names in one command, or six loops over folders, take under two seconds."""
    files = {
        CI: workflow(run),
        **specs(*(f"e2e/a{at}.spec.ts" for at in range(2000))),
        **{f"p{at}/package.json": "{}" for at in range(8)},
    }
    root = seed_repo(tmp_path, {"hard-eng.gates.json": gates(), **files})
    before = perf_counter()
    assert blocks(root) == []
    assert perf_counter() - before < 2
