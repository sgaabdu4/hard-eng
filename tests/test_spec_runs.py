"""HE-TEST-RUNS: a browser spec that no change-time gate runs needs a recorded run at the head when the change touches its page."""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

import change_size
import pytest
from conftest import SOURCE, commit, seed_repo

SPEC = """import {{ test }} from "@playwright/test";
{imports}
test("shows", async ({{ page }}) => {{
  await page.goto("{route}");
}});
"""
PLAN = """# Change

Status: Draft

## ux_reference

Surface: Existing — {surface}, rendered by the settings screen
"""
NAME = "e2e/settings.spec.ts"
RUNS = "npx playwright test"
CI = ".github/workflows/ci.yml"
OTHER = ".github/workflows/other.yml"
NAMED = re.compile(r"`(python3 \.hooks/hard-eng\.py spec-run [^`<]+)`")
Files = dict[str, str]


def workflow(head: str, run: str) -> str:
    step = f"      - run: {json.dumps(run)}\n"
    return f"on:{head}\njobs:\n  tests:\n    runs-on: ubuntu-latest\n    steps:\n{step}"


def gates(*commands: list[str]) -> str:
    checks = [
        {"name": f"gate{at}", "command": command} for at, command in enumerate(commands)
    ]
    package = {"name": "app", "path": ".", "checks": checks}
    return json.dumps({"version": 1, "shared": [], "packages": [package]})


def called(head: str) -> Files:
    job = f"on:{head}\njobs:\n  e2e:\n    uses: ./{OTHER}\n"
    return {CI: job, OTHER: workflow("\n  workflow_call:", RUNS)}


SCHEDULE = '\n  schedule:\n    - cron: "0 3 * * *"'
RUNNERS: dict[str, Files] = {
    "gate": {"hard-eng.gates.json": gates(RUNS.split())},
    "push": {CI: workflow(" push", RUNS)},
    "pull request and schedule": {
        CI: workflow(f"\n  pull_request:{SCHEDULE}", RUNS),
    },
    "called on push": called(" push"),
    "gitlab": {".gitlab-ci.yml": f"e2e:\n  script:\n    - {RUNS}\n"},
    "not readable": {CI: workflow(" push", 'npx playwright test "$SUITE"')},
    "debt": {CI: workflow(" push", "echo none")},
    "schedule": {CI: workflow(SCHEDULE, RUNS)},
    "manual": {CI: workflow("\n  workflow_dispatch:", RUNS)},
    "called on schedule": called(SCHEDULE),
}


@pytest.fixture(autouse=True)
def fake_runner(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A local run, and an `npx` that writes its folder and words and exits with RUNNER_EXIT."""
    for name in ("CI", "GITHUB_ACTIONS"):
        monkeypatch.delenv(name, raising=False)
    log = tmp_path / "runs.log"
    runner = tmp_path / "bin" / "npx"
    runner.parent.mkdir()
    runner.write_text(f'#!/bin/sh\necho "$PWD $*" >> "{log}"\nexit ${{RUNNER_EXIT:-0}}\n')
    runner.chmod(0o755)
    monkeypatch.setenv("PATH", f"{runner.parent}{os.pathsep}{os.environ['PATH']}")
    return log


def project(
    tmp_path: Path, runner: str = "schedule", imports: str = "", extra: Files | None = None
) -> tuple[Path, str]:
    files = {
        "hard-eng.gates.json": gates(),
        NAME: SPEC.format(imports=imports, route="/settings"),
        "src/settings.ts": "export const title = 1;\n",
        "src/other/index.ts": "export const other = 1;\n",
        **RUNNERS[runner],
        **(extra or {}),
    }
    root = seed_repo(tmp_path, files)
    (root / ".hooks").symlink_to(SOURCE / ".hooks")
    (root / ".git/info/exclude").write_text(".hooks\n")
    return root, subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=root, text=True
    ).strip()


def change(root: Path, files: Files) -> None:
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    commit(root, "change")


def routed(surface: str = "/settings", source: str = "export const title = 2;\n") -> Files:
    return {
        "features/x/PLAN.md": PLAN.format(surface=surface),
        "src/settings.ts": source,
    }


def refusals(root: Path, base: str, *, quick: bool = False) -> list[str]:
    _, problems = change_size.deferred_stage(root, base, None, quick, True)
    return [problem for problem in problems if "spec-run" in problem]


def spec_run(root: Path, *words: str) -> subprocess.CompletedProcess[str]:
    command = [sys.executable, ".hooks/hard-eng.py", "spec-run", *words]
    return subprocess.run(
        command, cwd=root, capture_output=True, text=True, check=False
    )


def test_a_changed_page_refuses_a_spec_that_only_a_schedule_runs(
    tmp_path: Path,
) -> None:
    """HE-TEST-RUNS: the reproduction of issue 1482."""
    root, base = project(tmp_path)
    change(root, routed())
    [problem] = refusals(root, base)
    assert f"{NAME} (opens /settings)" in problem


IMPORT = 'import { title } from "../src/settings";'
LINKS: dict[str, tuple[str, Files]] = {
    "route": ("", routed()),
    "import": (IMPORT, {"src/settings.ts": "export const title = 2;\n"}),
    "none": ("", {"src/settings.ts": "export const title = 2;\n"}),
    "other route": ("", routed(surface="/billing")),
    "documents only": (
        "",
        {"features/x/PLAN.md": PLAN.format(surface="/settings"), "README.md": "new\n"},
    ),
}
STATES = [
    *(
        (runner, "route", "absent", False)
        for runner in ("gate", "push", "pull request and schedule", "called on push")
    ),
    ("gitlab", "route", "absent", False),
    ("not readable", "route", "absent", False),
    *(
        (runner, link, record, refused)
        for runner in ("debt", "schedule", "manual")
        for link in ("route", "import")
        for record, refused in (("absent", True), ("stale", True), ("present", False))
    ),
    ("called on schedule", "route", "absent", True),
    *((runner, "none", "absent", False) for runner in ("debt", "schedule", "manual")),
    ("schedule", "other route", "absent", False),
    ("schedule", "documents only", "absent", False),
    ("push", "import", "absent", False),
]


@pytest.mark.parametrize(("runner", "link", "record", "refused"), STATES)
def test_the_state_table(
    tmp_path: Path, runner: str, link: str, record: str, refused: bool
) -> None:
    """HE-TEST-RUNS: each row of the table of batch 90; `route` rows have a plan and `import` rows have none."""
    imports, files = LINKS[link]
    root, base = project(tmp_path, runner, imports)
    change(root, files)
    if record != "absent":
        done = spec_run(root, NAME)
        assert done.returncode == 0, done.stdout + done.stderr
    if record == "stale":
        change(root, {"src/settings.ts": "export const title = 3;\n"})
    assert bool(refusals(root, base)) is refused


@pytest.mark.parametrize(
    ("imports", "route", "surface", "changed", "refused"),
    [
        ("", "/settings/?tab=1#top", "/settings", "src/settings.ts", True),
        ("", "/settings", "/settings/", "src/settings.ts", True),
        ("", "/settings/profile", "/settings", "src/settings.ts", False),
        ("", "/users/5", "/users/[id]", "src/settings.ts", False),
        ("", "http://localhost/settings", "/settings", "src/settings.ts", False),
        ("", "${BASE}/settings", "/settings", "src/settings.ts", False),
        ('import "../src/settings.ts";', "/a", "/b", "src/settings.ts", True),
        ('import x from "../src/other";', "/a", "/b", "src/other/index.ts", True),
        ('const x = require("../src/settings");', "/a", "/b", "src/settings.ts", True),
        ('await import("../src/settings");', "/a", "/b", "src/settings.ts", True),
        ('export * from "../src/settings";', "/a", "/b", "src/settings.ts", True),
        ('import x from "@/settings";', "/a", "/b", "src/settings.ts", False),
        ('import x from "src/settings";', "/a", "/b", "src/settings.ts", False),
        ('import x from "../src/sett";', "/a", "/b", "src/settings.ts", False),
    ],
)
def test_a_link_counts_only_as_written(
    tmp_path: Path, imports: str, route: str, surface: str, changed: str, refused: bool
) -> None:
    """HE-TEST-RUNS: a route or an import that cannot be read exactly gives no finding."""
    root, base = project(
        tmp_path, extra={NAME: SPEC.format(imports=imports, route=route)}
    )
    change(
        root,
        {
            "features/x/PLAN.md": PLAN.format(surface=surface),
            changed: "export const title = 2;\n",
        },
    )
    assert bool(refusals(root, base)) is refused


def test_the_named_command_records_the_run_and_the_check_passes(
    tmp_path: Path, fake_runner: Path
) -> None:
    """HE-TEST-RUNS: the printed command, word for word, for two specs in two package folders with a second config."""
    nightly = "web/e2e/a b.spec.ts"
    root, base = project(
        tmp_path,
        extra={
            "web/package.json": '{"name": "web"}',
            "web/nightly.config.ts": 'export default { testDir: "e2e" };\n',
            nightly: SPEC.format(imports="", route="/settings"),
            OTHER: workflow(SCHEDULE, "cd web && npx playwright test --config=nightly.config.ts"),
        },
    )
    change(root, routed())
    [problem] = refusals(root, base)
    [named] = NAMED.findall(problem)
    command = named.replace("python3", sys.executable, 1)
    done = subprocess.run(
        command, shell=True, cwd=root, capture_output=True, text=True, check=False
    )
    assert done.returncode == 0, done.stdout + done.stderr
    assert sorted(fake_runner.read_text().splitlines()) == [
        f"{root} --no-install playwright test {NAME}",
        f"{root}/web --no-install playwright test e2e/a b.spec.ts --config=nightly.config.ts",
    ]
    assert not refusals(root, base)
    plan = root / "features/x/PLAN.md"
    plan.write_text(plan.read_text() + "\nThe specs passed.\n")
    commit(root, "record the result")
    assert not refusals(root, base)
    assert not (root / ".git/hard-eng/real-service.jsonl").exists()


def test_a_failed_or_dirty_run_records_nothing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-TEST-RUNS: only a run of committed code that exits 0 counts; the quick check and CI do not ask."""
    root, base = project(tmp_path)
    change(root, routed())
    monkeypatch.setenv("RUNNER_EXIT", "1")
    assert spec_run(root, NAME).returncode == 1
    assert refusals(root, base)
    monkeypatch.delenv("RUNNER_EXIT")
    (root / "src/settings.ts").write_text("export const title = 4;\n")
    done = spec_run(root, NAME)
    assert done.returncode == 2
    assert "commit" in done.stderr
    assert refusals(root, base)
    subprocess.run(["git", "checkout", "-q", "src/settings.ts"], cwd=root, check=True)
    assert spec_run(root, "e2e/missing.spec.ts").returncode == 2
    assert spec_run(root, NAME, "--", "true").returncode == 0
    assert not refusals(root, base)
    change(root, {"src/settings.ts": "export const title = 5;\n"})
    assert refusals(root, base)
    assert not refusals(root, base, quick=True)
    monkeypatch.setenv("CI", "true")
    assert not refusals(root, base)
