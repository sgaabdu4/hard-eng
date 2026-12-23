"""The quick check refuses, in the files a change holds, the findings that one file's text decides; the full check refuses each of them too."""

import json
import subprocess
from pathlib import Path

import pytest
from comments import validate_rules
from conftest import seed_repo
from debt import checked_rules
from test_e2e_writes import JOURNEY
from test_quick_dart_analysis import write_parts
from whole_project import validate_whole_project

SPEC = "e2e/save.spec.ts"
CLEAN = 'import { test } from "@playwright/test";\n'
SLEEP = """const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

test("saves", async ({ page }) => {
  await sleep(450);
});
"""
CLOCK = """test("stamps", () => {
  expect(Date.now()).toBeGreaterThan(0);
});
"""
SELECTOR = """test("picks", async ({ page }) => {
  await page.locator("li:nth-child(2)").click();
});
"""
RETRIES = """import OpenAI from "openai";
import pRetry from "p-retry";

const client = new OpenAI();

export async function run(input: string) {
  return pRetry(() => client.responses.create({ model: "gpt-5-mini", input }));
}
"""
MISE = """on: push
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - run: (export GITHUB_TOKEN="$TOKEN"; mise install) && echo ok; mise exec -- pytest
"""
UPLOAD = """on: push
jobs:
  e2e:
    runs-on: ubuntu-latest
    env:
      API_TOKEN: ${{ secrets.API_TOKEN }}
    steps:
      - uses: actions/upload-artifact@v7
        if: failure()
        with:
          path: test-results/
"""
FAULTS = [
    (SPEC, CLEAN + SLEEP, "e2e/save.spec.ts:2 waits a fixed time"),
    ("src/stamp.test.ts", CLOCK, "src/stamp.test.ts:2 reads the real clock"),
    (SPEC, CLEAN + SELECTOR, "Positional selectors in tests"),
    ("src/total.ts", "export const total = 1; // TODO\n", "holds a TODO marker"),
    ("src/list.ts", "export const list = 1; // keep in sync\n", "`keep in sync`"),
    ("e2e/orders.spec.ts", JOURNEY, "writes through the backend"),
    ("src/ai.ts", RETRIES, "src/ai.ts:"),
    (".github/workflows/e2e.yml", UPLOAD, ".github/workflows/e2e.yml:"),
]


@pytest.fixture(autouse=True)
def local(monkeypatch: pytest.MonkeyPatch) -> None:
    for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(name, raising=False)


def quick(root: Path, base: str = "HEAD") -> None:
    checked_rules(root, base, True, True, None)


def refusal(root: Path, base: str = "HEAD") -> str:
    with pytest.raises(ValueError) as caught:
        quick(root, base)
    return str(caught.value)


@pytest.mark.parametrize(("name", "text", "found"), FAULTS)
def test_the_quick_check_refuses_a_changed_file_that_the_full_check_refuses(
    tmp_path: Path, name: str, text: str, found: str
) -> None:
    root = seed_repo(tmp_path, {"README.md": "fixture\n"})
    write_parts(root, {name: text})
    message = refusal(root)
    assert found in message
    with pytest.raises(ValueError) as full:
        validate_rules(root, "HEAD", full=True)
    assert [line for line in message.splitlines() if line not in str(full.value)] == []


def test_the_quick_check_names_a_mise_token_that_leaves_its_command(
    tmp_path: Path,
) -> None:
    root = seed_repo(tmp_path, {"README.md": "fixture\n"})
    write_parts(root, {".github/workflows/ci.yml": MISE})
    assert ".github/workflows/ci.yml:" in refusal(root)


def test_a_committed_fault_since_the_base_is_refused(tmp_path: Path) -> None:
    root = seed_repo(tmp_path, {SPEC: CLEAN})
    base = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True)
    write_parts(root, {SPEC: CLEAN + SLEEP})
    subprocess.run(["git", "commit", "-qam", "wait"], cwd=root, check=True)
    assert "waits a fixed time" in refusal(root, base.strip())


def test_a_fault_in_an_unchanged_deleted_or_only_renamed_file_passes(
    tmp_path: Path,
) -> None:
    faults = {name: text for name, text, _ in FAULTS}
    faults["src/gone.test.ts"] = "const made = Date.now();\n"
    root = seed_repo(tmp_path, faults)
    write_parts(root, {"src/other.ts": "export const other = 1;\n"})
    (root / "src/gone.test.ts").unlink()
    subprocess.run(
        ["git", "mv", "src/stamp.test.ts", "src/moved.test.ts"], cwd=root, check=True
    )
    quick(root)


def test_a_poll_loop_and_a_fake_clock_pass(tmp_path: Path) -> None:
    root = seed_repo(
        tmp_path,
        {
            "tests/conftest.py": "import pytest\n\n\n@pytest.fixture(autouse=True)\n"
            'def frozen(time_machine):\n    time_machine.move_to("2026-01-01")\n'
        },
    )
    write_parts(
        root,
        {
            SPEC: CLEAN
            + "async function ready(page) {\n"
            + "  while (!(await page.isVisible('text=Saved'))) {\n"
            + "    await new Promise((r) => setTimeout(r, 100));\n  }\n}\n",
            "src/stamp.test.ts": 'vi.useFakeTimers();\nvi.setSystemTime("2026-01-01");\n'
            + CLOCK,
            "tests/test_stamp.py": "from datetime import datetime\n\n\n"
            "def test_stamp() -> None:\n    assert datetime.now().year == 2026\n",
        },
    )
    quick(root)


def test_a_generated_file_passes(tmp_path: Path) -> None:
    root = seed_repo(tmp_path, {".gitattributes": f"{SPEC} linguist-generated=true\n"})
    write_parts(root, {SPEC: CLEAN + SLEEP})
    quick(root)


def test_a_recorded_old_finding_passes_and_a_new_line_with_it_does_not(
    tmp_path: Path,
) -> None:
    old = "export const total = 1; // TODO\n"
    root = seed_repo(tmp_path, {"src/total.ts": old})
    with pytest.raises(ValueError) as full:
        validate_whole_project(root)
    hit = next(
        line.strip() for line in str(full.value).splitlines() if "total.ts" in line
    )
    record: dict[str, object] = {
        "version": 1,
        "gates": {},
        "rules": {"HE-COMMENT-LINES": {hit.replace(":1 ", ":N "): 1}},
    }
    (root / "hard-eng.debt.json").write_text(json.dumps(record))
    subprocess.run(["git", "add", "."], cwd=root, check=True)
    subprocess.run(["git", "commit", "-qm", "record"], cwd=root, check=True)
    write_parts(root, {"src/total.ts": old + "export const more = 2;\n"})
    quick(root)
    validate_rules(root, "HEAD", full=True)
    write_parts(root, {"src/total.ts": old + "export const more = 2; // TODO\n"})
    assert "total.ts:2 holds a TODO marker" in refusal(root)
