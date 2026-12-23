"""HE-TEST-RUNS: 2,000 test files are judged in under two seconds."""

import json
from pathlib import Path
from time import perf_counter

from conftest import seed_repo
from whole_project import whole_kinds

SPEC = 'test("adds", () => {\n  expect(1).toBe(1);\n});\n'


def test_two_thousand_test_files_take_under_two_seconds(tmp_path: Path) -> None:
    """HE-TEST-RUNS: the whole full-check rule pass, with 40 packages, 80 scripts and a CI matrix."""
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
    before = perf_counter()
    kinds = whole_kinds(root)
    assert perf_counter() - before < 2
    hits = [
        hit for head, found in kinds for hit in found if head[:12] == "HE-TEST-RUNS"
    ]
    assert len(hits) == 50
