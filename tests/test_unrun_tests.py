"""HE-TEST-RUNS: the full check refuses a test file that no workflow and no gate runs."""

import json
import subprocess
import sys
from pathlib import Path

import debt
import pytest
from comments import diff_lines
from conftest import SOURCE, commit, seed_repo
from whole_project import whole_blocks, whole_kinds

SPEC = 'test("adds", () => {\n  expect(1).toBe(1);\n});\n'
PYTEST = "def test_adds() -> None:\n    assert 1 + 1 == 2\n"
CONFIG = 'export default defineConfig({{ testDir: "{0}" }});\n'
CI = ".github/workflows/ci.yml"
Files = dict[str, str]


def workflow(*runs: str, head: str = "on: push", job: str = "") -> str:
    steps = "".join(f"      - run: {json.dumps(run)}\n" for run in runs)
    return (
        f"{head}\njobs:\n  tests:\n    runs-on: ubuntu-latest\n{job}    steps:\n{steps}"
    )


def manifest(**scripts: str) -> str:
    return json.dumps({"name": "app", "scripts": scripts})


def scripts(pairs: Files) -> str:
    return json.dumps({"name": "app", "scripts": pairs})


def specs(*names: str) -> Files:
    return {name: PYTEST if name.endswith(".py") else SPEC for name in names}


def gates(*commands: list[str], path: str = ".") -> str:
    checks = [
        {"name": f"gate{at}", "command": command} for at, command in enumerate(commands)
    ]
    package = {"name": "app", "path": path, "checks": checks}
    return json.dumps({"version": 1, "shared": [], "packages": [package]})


RULE_PASS = """
import json, os, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
from unrun_tests import unrun_kinds
from whole_project import listed_names, project_names, text_files
root = Path(sys.argv[2])
texts = text_files(root, project_names(root, listed_names(root), legacy_hooks=False))
before = sum(os.times()[:4])
kinds = unrun_kinds(root, texts, None)
seconds = sum(os.times()[:4]) - before
print(json.dumps([seconds, sum(len(found) for _, found in kinds)]))
"""


def rule_pass(root: Path) -> list[float]:
    """The processor seconds of this rule in its own process, with no coverage tracing, and the count of its unrun files."""
    command = [sys.executable, "-c", RULE_PASS, str(SOURCE / ".hooks"), str(root)]
    return json.loads(subprocess.check_output(command, text=True))


def blocks(root: Path) -> list[tuple[str, list[str]]]:
    return [
        (header, sorted(hits))
        for header, hits in whole_kinds(root)
        if header.startswith("HE-TEST-RUNS:") and hits
    ]


def unrun(tmp_path: Path, files: Files) -> list[str]:
    root = seed_repo(tmp_path, {"hard-eng.gates.json": gates(), **files})
    hits = [hit for _, found in blocks(root) for hit in found]
    return sorted(hit.partition(":")[0] for hit in hits)


def test_a_second_config_that_nothing_starts_is_refused(tmp_path: Path) -> None:
    """HE-TEST-RUNS: the reproduction of issue 1799, with the script that could run the file."""
    root = seed_repo(
        tmp_path,
        {
            "hard-eng.gates.json": gates(),
            CI: workflow("bun run test:e2e"),
            "package.json": scripts(
                {
                    "test:e2e": "playwright test a.spec.ts",
                    "test:e2e:new": "playwright test --config=new.config.ts",
                }
            ),
            "playwright.config.ts": CONFIG.format("e2e"),
            "new.config.ts": CONFIG.format("new"),
            **specs("e2e/a.spec.ts", "new/b.spec.ts"),
        },
    )
    [(header, hits)] = blocks(root)
    assert hits == ["new/b.spec.ts:1 is run by no workflow and no gate"]
    assert "`bun run test:e2e:new` (package.json)" in header
    assert "delete" in header


def test_a_spec_that_the_config_leaves_out_is_refused(tmp_path: Path) -> None:
    """HE-TEST-RUNS: `testMatch` and `testIgnore` leave files out; the nearest suite is named."""
    root = seed_repo(
        tmp_path,
        {
            "hard-eng.gates.json": gates(),
            CI: workflow("npx playwright test"),
            "playwright.config.ts": (
                'const FOLDER = "e2e";\n'
                "export default defineConfig({\n"
                "  testDir: `./${FOLDER}`,\n"
                '  testMatch: ["**/*.e2e.spec.ts", /smoke\\/.*\\.spec\\.ts$/],\n'
                '  testIgnore: "**/old/**", // not "**/new/**"\n'
                '  use: { ...devices["Desktop Chrome"], trace: "on" },\n'
                "});\n"
            ),
            **specs(
                "e2e/a.e2e.spec.ts",
                "e2e/smoke/b.spec.ts",
                "e2e/new/c.e2e.spec.ts",
                "e2e/old/d.e2e.spec.ts",
                "e2e/e.spec.ts",
            ),
        },
    )
    [(header, hits)] = blocks(root)
    assert [hit.partition(":")[0] for hit in hits] == [
        "e2e/e.spec.ts",
        "e2e/old/d.e2e.spec.ts",
    ]
    assert f"`npx playwright test` ({CI})" in header


def test_a_script_that_no_workflow_names_runs_nothing(tmp_path: Path) -> None:
    """HE-TEST-RUNS: a package script alone is no runner, and neither is a comment or an echo of it."""
    files = {
        CI: workflow("bun run test:unit", "# bun run test:api\necho bun run test:api"),
        "package.json": scripts(
            {"test:unit": "bun test src", "test:api": "bun test api"}
        ),
        **specs("src/a.test.ts", "api/b.test.ts"),
    }
    assert unrun(tmp_path, files) == ["api/b.test.ts"]


@pytest.mark.parametrize(
    "command",
    [
        "npx playwright test e2e/{cart,login}/",
        "npx playwright test e2e/{cart,login}/*.spec.ts",
        "npx playwright test e2e/c*/ e2e/l*n/",
        "for folder in cart login; do\n  npx playwright test e2e/$folder\ndone",
        "FOLDERS='e2e/cart e2e/login'\nnpx playwright test $FOLDERS",
    ],
)
def test_a_shell_expanded_folder_selects_only_its_files(
    tmp_path: Path, command: str
) -> None:
    """HE-TEST-RUNS: the shell's own expansion is read against the files of the project."""
    files = {
        CI: workflow(command),
        **specs("e2e/cart/a.spec.ts", "e2e/login/b.spec.ts", "e2e/pay/c.spec.ts"),
    }
    assert unrun(tmp_path, files) == ["e2e/pay/c.spec.ts"]


MATRIX = "    strategy:\n      matrix:\n        suite: [cart, login]\n"
GITLAB_MATRIX = "e2e:\n  parallel:\n    matrix:\n      - SUITE: [cart, login]\n  script:\n    - npx playwright test e2e/$SUITE\n"
PAIR = specs("e2e/cart/a.spec.ts", "e2e/login/b.spec.ts")
STACK = (
    'set -e\ncd "$(dirname "$0")/.."\ncase "$1" in\n  e2e) bun run test:e2e ;;\nesac\n'
)
REACHED: dict[str, Files] = {
    "folder": {CI: workflow("npx playwright test e2e")},
    "pattern": {CI: workflow("npx vitest run --config vitest.config.ts")}
    | {
        "vitest.config.ts": 'export default defineConfig({ test: { include: ["e2e/**/*.spec.ts"] } });\n'
    },
    "script calls script": {CI: workflow("npm run ci")}
    | {"package.json": manifest(ci="npm run lint && npm test", test="playwright test")},
    "pre script": {CI: workflow("npm run build")}
    | {"package.json": manifest(prebuild="playwright test", build="next build")},
    "matrix": {CI: workflow("npx playwright test e2e/${{ matrix.suite }}", job=MATRIX)},
    "gitlab": {".gitlab-ci.yml": GITLAB_MATRIX},
    "shell script": {CI: workflow("sh scripts/local-stack.sh e2e")}
    | {
        "scripts/local-stack.sh": STACK,
        "package.json": scripts({"test:e2e": "playwright test"}),
    },
    "script with the name of a shell command": {CI: workflow("scripts/test")}
    | {"scripts/test": "#!/bin/sh\nnpx coverage run playwright test $@\n"},
    "script behind a tool": {CI: workflow("xvfb-run scripts/e2e")}
    | {"scripts/e2e": "#!/bin/sh\nnpx playwright test\n"},
    "matrix expression": {
        CI: workflow("just mode=${{ matrix.os == 'mac' && 'slow' || '' }} e2e")
    }
    | {"justfile": "e2e:\n    npx playwright test\n"},
    "just": {CI: workflow("just mode=fast cov")}
    | {
        "justfile": 'mode := ""\n\ncov *args="e2e --quiet":\n    npx {{ if mode != "" { "-y" } else { "" } }} playwright test {{args}}\n'
    },
    "local action": {
        CI: "on: push\njobs:\n  tests:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: ./.github/actions/e2e\n",
        ".github/actions/e2e/action.yml": "runs:\n  using: composite\n  steps:\n    - run: npx playwright test\n      shell: bash\n",
    },
    "make": {CI: workflow("make ci")}
    | {"Makefile": "RUN := npx\nci: lint e2e\n\ne2e:\n\t$(RUN) playwright test\n"},
    "wrapper": {CI: workflow("npx start-server-and-test start :3000 e2e")}
    | {"package.json": manifest(start="next start", e2e="playwright test")},
    "program": {CI: workflow("node scripts/e2e.mjs")}
    | {"scripts/e2e.mjs": 'spawnSync("npx", ["playwright", "test"]);\n'},
    "gate": {"hard-eng.gates.json": gates(["bun", "run", "e2e"])}
    | {"package.json": manifest(e2e="playwright test")},
}


@pytest.mark.parametrize("way", REACHED)
def test_a_reached_file_passes(tmp_path: Path, way: str) -> None:
    """HE-TEST-RUNS: each way from a CI file or a gate to a test file counts."""
    assert unrun(tmp_path, {**PAIR, **REACHED[way]}) == []


@pytest.mark.parametrize(
    "trigger", ["workflow_dispatch: {}", 'schedule: [{cron: "5 4 * * *"}]']
)
def test_a_manual_or_scheduled_workflow_is_a_runner(
    tmp_path: Path, trigger: str
) -> None:
    """HE-TEST-RUNS: a test that needs a person or a live service names its runner in a workflow."""
    text = workflow("npx playwright test", head=f"on: {{{trigger}}}")
    assert unrun(tmp_path, {CI: text, **PAIR}) == []


@pytest.mark.parametrize(
    "command",
    [
        "npx playwright test $SPECS",
        "npx playwright test $(git diff --name-only)",
        "npx playwright test --grep @smoke",
        "npm run ${{ inputs.script }}",
        'bash -c "$COMMAND"',
        "npx dotenv -- playwright test --config $CONFIG",
    ],
)
def test_an_unclear_command_is_named_and_refuses_nothing(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], command: str
) -> None:
    """HE-TEST-RUNS: a variable or a shell expression is not known, so it accuses no file."""
    package = {"package.json": manifest(e2e="playwright test", unit="vitest run src")}
    assert unrun(tmp_path, {CI: workflow(command), **package, **PAIR}) == []
    shown = [
        line for line in capsys.readouterr().out.splitlines() if "ot known" in line
    ]
    assert len(shown) == 1
    assert CI in shown[0]
    assert command.split()[1] in shown[0]
    assert "2 test files" in shown[0]


@pytest.mark.parametrize(
    ("script", "named"),
    [
        ("eslint . && specrunner --fast", "specrunner --fast"),
        ("tsc && node --test dist/", "node --test dist/"),
        ("tsc && node dist/test/all.js", "node dist/test/all.js"),
        ("specrunner --title ' '", "specrunner --title"),
    ],
)
def test_a_test_script_with_an_unknown_tool_refuses_nothing(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], script: str, named: str
) -> None:
    """HE-TEST-RUNS: a test script can start a tool, or a built file, that the text cannot show."""
    files = {CI: workflow("npm test"), "package.json": manifest(test=script), **PAIR}
    assert unrun(tmp_path, files) == []
    assert named in capsys.readouterr().out


def test_a_tests_gate_that_the_text_cannot_show_refuses_nothing(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """HE-TEST-RUNS: a gate with the role `tests` runs tests, also with a tool that is not known."""
    check = {"name": "unit", "role": "tests", "command": ["bazel", "coverage", "//app"]}
    config = {"version": 1, "shared": [check]}
    assert unrun(tmp_path, {"hard-eng.gates.json": json.dumps(config), **PAIR}) == []
    assert "bazel coverage //app" in capsys.readouterr().out


def test_a_known_build_tool_is_no_unclear_command(tmp_path: Path) -> None:
    """HE-TEST-RUNS: a build in a check script does not hide a file that nothing runs."""
    script = "next build && size-limit && vitest run src"
    steps = ("npx playwright install --with-deps chromium", "npm run ci")
    files = {CI: workflow(*steps), "package.json": manifest(ci=script)}
    files |= {**PAIR, **specs("src/unit.test.ts")}
    assert unrun(tmp_path, files) == [*PAIR]


def test_a_variable_that_picks_no_test_is_no_unclear_command(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """HE-TEST-RUNS: only a variable that decides the selection makes a command unclear."""
    files = {
        CI: workflow('echo "$REPORT"', "npx playwright test e2e --workers $WORKERS"),
        **PAIR,
        **specs("other/c.spec.ts"),
    }
    assert unrun(tmp_path, files) == ["other/c.spec.ts"]
    assert "ot known" not in capsys.readouterr().out


RUNNERS: dict[str, tuple[Files, list[str], list[str]]] = {
    "playwright projects": (
        {
            CI: workflow("npx playwright test --project=web"),
            "playwright.config.ts": (
                'const web = { name: "web", testDir: "./web", dependencies: ["setup"] };\n'
                "export default defineConfig({ projects: [\n"
                '  { name: "setup", testDir: "setup" }, web,\n'
                '  { name: "admin", testDir: "admin" },\n'
                "] });\n"
            ),
        },
        ["web/a.spec.ts", "setup/b.spec.ts"],
        ["admin/c.spec.ts"],
    ),
    "vitest": (
        {
            CI: workflow("npx vitest run --coverage"),
            "vite.config.ts": 'const plugins = [react()];\nexport default defineConfig(({ mode }) => ({ plugins, base: "/" }));\n',
            "vitest.config.ts": 'import base from "./vite.config";\n\nexport default mergeConfig(base, defineConfig({ test: { exclude: [...configDefaults.exclude, "e2e/**"] } }));\n',
        },
        ["src/a.test.ts", "src/b.spec.tsx"],
        ["e2e/c.spec.ts"],
    ),
    "jest": (
        {
            CI: workflow("npx jest"),
            "package.json": json.dumps(
                {"jest": {"roots": ["<rootDir>/src"], "testRegex": "\\.test\\.ts$"}}
            ),
        },
        ["src/a.test.ts"],
        ["src/b.spec.ts", "lib/c.test.ts"],
    ),
    "bun": (
        {
            CI: workflow("cd web && bun test"),
            "web/bunfig.toml": '[test]\nroot = "src"\n',
        },
        ["web/src/a.test.ts", "web/src/b.spec.ts"],
        ["web/e2e/c.spec.ts", "api/d.test.ts"],
    ),
    "node": (
        {CI: workflow("node --test 'src/**/*.test.js'")},
        ["src/a/b.test.js"],
        ["lib/c.test.js"],
    ),
    "deno": (
        {
            CI: workflow("deno task test"),
            "deno.json": '{"tasks": {"test": "deno test src"}}',
        },
        ["src/a.test.ts"],
        ["src/b.spec.ts", "lib/c.test.ts"],
    ),
    "pytest": (
        {
            "hard-eng.gates.json": gates(
                ["uv", "run", "--with", "pytest", "pytest", "--cov", "src"]
            ),
            "pyproject.toml": '[tool.pytest.ini_options]\ntestpaths = ["tests"]\naddopts = "--ignore=tests/slow"\n',
        },
        ["tests/test_a.py", "tests/unit/test_b.py"],
        ["tests/slow/test_c.py", "scripts/test_d.py"],
    ),
    "unittest": (
        {CI: workflow("python -m unittest discover -s tests")},
        ["tests/test_a.py"],
        ["scripts/test_b.py"],
    ),
    "flutter": (
        {"hard-eng.gates.json": gates(["flutter", "test", "--coverage"], path="app")},
        ["app/test/a_test.dart", "app/test/unit/b_test.dart"],
        ["app/integration_test/c_test.dart"],
    ),
}


@pytest.mark.parametrize("runner", RUNNERS)
def test_each_runner_selects_its_own_files(tmp_path: Path, runner: str) -> None:
    """HE-TEST-RUNS: each runner takes the files that its settings and arguments select."""
    files, taken, left = RUNNERS[runner]
    assert unrun(tmp_path, {**files, **specs(*taken, *left)}) == sorted(left)


def test_a_file_that_holds_no_test_is_no_test_file(tmp_path: Path) -> None:
    """HE-TEST-RUNS: a test name on a helper, a fixture or a settings file accuses nothing."""
    files = {
        CI: workflow("npx playwright test e2e"),
        **PAIR,
        "tsconfig.test.json": "{}\n",
        "scripts/test_names.py": 'NAMES = ("a", "b")\n',
        "vite.config.test.ts": "export default { plugins: [] };\n",
        "tests/fixtures/broken.test.ts": SPEC,
    }
    assert unrun(tmp_path, files) == []


def recorded(tmp_path: Path) -> tuple[Path, str]:
    """A project with one unrun spec in its debt record, and the commit that holds it."""
    files = {
        "hard-eng.gates.json": gates(),
        CI: workflow("npx playwright test e2e"),
        **PAIR,
        **specs("old/c.spec.ts"),
    }
    root = seed_repo(tmp_path, files)
    assert debt.record(root, [], set(), {}) == 0
    base = commit(root, "Record the old findings")
    return root, base


def test_an_old_list_is_debt_and_a_new_file_is_refused(tmp_path: Path) -> None:
    """HE-TEST-RUNS: the record holds the old files, also after a new suite, and never a new file."""
    root, base = recorded(tmp_path)
    (root / "package.json").write_text(manifest(old="playwright test old"))
    assert "HE-TEST-RUNS" not in "\n".join(refusals(root, base))
    (root / "old/d.spec.ts").write_text(SPEC)
    commit(root, "Add a spec that nothing runs")
    [block] = [found for found in refusals(root, base) if "HE-TEST-RUNS" in found]
    assert "old/d.spec.ts:1" in block
    assert "old/c.spec.ts" not in block


def refusals(root: Path, base: str) -> list[str]:
    added, removed = diff_lines(root, base)
    return whole_blocks(root, {*added, *removed}, added, base, removed)


def test_a_plan_that_cites_an_unrun_test_is_refused(tmp_path: Path) -> None:
    """HE-TEST-RUNS: a changed plan cannot use a recorded, unrun test file as proof."""
    root, base = recorded(tmp_path)
    plan = root / "features/cart/PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_text(
        "# Cart\n\n- [ ] Pays → `e2e/cart/a.spec.ts::adds`\n- [ ] Logs in → `old/c.spec.ts::adds`\n"
    )
    commit(root, "Plan the cart")
    [block] = [found for found in refusals(root, base) if "HE-TEST-RUNS" in found]
    assert "features/cart/PLAN.md:4 cites old/c.spec.ts as proof" in block
    assert "PLAN.md:3" not in block
