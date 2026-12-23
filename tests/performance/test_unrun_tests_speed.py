"""HE-TEST-RUNS: 2,000 test files are judged in under one second of processor time, well inside the two seconds of the issue."""

import json
from pathlib import Path

from conftest import seed_repo
from test_unrun_tests import rule_pass

SPEC = 'test("adds", () => {\n  expect(1).toBe(1);\n});\n'


def test_two_thousand_test_files_take_under_two_seconds(tmp_path: Path) -> None:
    """HE-TEST-RUNS: the rule on its own, with 40 packages, 80 scripts and a CI matrix."""
    files = {
        f"apps/p{at % 40}/{'e2e' if at % 2 else 'src'}/f{at}.{'spec' if at % 2 else 'test'}.ts": SPEC
        for at in range(2000)
    }
    for at in range(40):
        scripts = {"test": "vitest run src", "test:e2e": "playwright test"}
        files[f"apps/p{at}/package.json"] = json.dumps({"scripts": scripts})
        files[f"apps/p{at}/playwright.config.ts"] = (
            'export default defineConfig({ testDir: "e2e" });\n'
        )
    names = ", ".join(f"p{at}" for at in range(39))
    files[".github/workflows/ci.yml"] = (
        "on: push\njobs:\n  tests:\n    runs-on: ubuntu-latest\n    strategy:\n"
        f"      matrix:\n        app: [{names}]\n    steps:\n"
        "      - run: npm test && npm run test:e2e\n"
        "        working-directory: apps/${{ matrix.app }}\n"
    )
    files["hard-eng.gates.json"] = json.dumps({"version": 1, "packages": []})
    root = seed_repo(tmp_path, files)
    seconds, unrun = rule_pass(root)
    assert unrun == 50
    assert seconds < 1
