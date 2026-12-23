"""HE-TEST-RUNS: a browser spec that no change-time gate runs needs a recorded run at the head when the change touches its page."""

import json
import os
import re
import shlex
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
    "gate": {"hard-eng.gates.json": gates(["npx", "playwright", "test"])},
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
    runner.write_text(
        f'#!/bin/sh\necho "$PWD $*" >> "{log}"\nexit ${{RUNNER_EXIT:-0}}\n'
    )
    runner.chmod(0o755)
    monkeypatch.setenv("PATH", f"{runner.parent}{os.pathsep}{os.environ['PATH']}")
    return log


def project(
    tmp_path: Path,
    runner: str = "schedule",
    imports: str = "",
    extra: Files | None = None,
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


def routed(
    surface: str = "/settings", source: str = "export const title = 2;\n"
) -> Files:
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


def run_named(root: Path, base: str) -> str:
    """The refusal, after the command that it names ran word for word and passed."""
    [problem] = refusals(root, base)
    [named] = NAMED.findall(problem)
    done = spec_run(root, *shlex.split(named)[3:])
    assert done.returncode == 0, done.stdout + done.stderr
    return problem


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
            OTHER: workflow(
                SCHEDULE, "cd web && npx playwright test --config=nightly.config.ts"
            ),
        },
    )
    change(root, routed())
    [problem] = refusals(root, base)
    [named] = NAMED.findall(problem)
    python, *words = shlex.split(named)
    assert python == "python3"
    done = subprocess.run(
        [sys.executable, *words],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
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


def test_a_spec_that_no_config_selects_is_named_with_its_step(tmp_path: Path) -> None:
    """HE-TEST-RUNS: the command cannot select such a spec, so the refusal says what comes first."""
    config = 'export default {{ testDir: "e2e"{0} }};\n'
    ignore = ', testIgnore: "**/settings.spec.ts"'
    root, base = project(
        tmp_path, extra={"playwright.config.ts": config.format(ignore)}
    )
    change(root, routed())
    [problem] = refusals(root, base)
    assert f"No test config selects {NAME}" in problem
    change(root, {"playwright.config.ts": config.format("")})
    [problem] = refusals(root, base)
    assert "No test config" not in problem


def test_an_untracked_file_that_git_does_not_ignore_records_nothing(
    tmp_path: Path,
) -> None:
    """HE-TEST-RUNS: no commit holds an untracked file, so a run that may use it is no proof."""
    root, base = project(tmp_path, imports='import { h } from "../src/helper";')
    change(root, routed())
    (root / "src/helper.ts").write_text("export const h = 1;\n")
    done = spec_run(root, NAME)
    assert done.returncode == 2
    assert "commit these files first" in done.stderr
    assert "src/helper.ts" in done.stderr
    assert refusals(root, base)
    (root / ".git/info/exclude").write_text(".hooks\nsrc/helper.ts\n")
    (root / "features/y").mkdir()
    (root / "features/y/PLAN.md").write_text("# New\n")
    done = spec_run(root, NAME)
    assert done.returncode == 0, done.stdout + done.stderr


@pytest.mark.parametrize(
    ("name", "said"),
    [
        ("src/settings.ts", "src/settings.ts is no browser spec"),
        ("e2e/ignored.spec.ts", "e2e/ignored.spec.ts is no browser spec"),
        ("e2e/new.spec.ts", "commit these files first"),
    ],
    ids=["no spec", "ignored", "untracked"],
)
@pytest.mark.parametrize("given", [[], ["--", "true"]], ids=["derived", "named"])
def test_a_name_that_is_no_known_spec_is_refused_in_words(
    tmp_path: Path, name: str, said: str, given: list[str]
) -> None:
    """HE-TEST-RUNS: a spec that Git ignores or does not track, and a file that is no spec."""
    root, _ = project(tmp_path)
    (root / ".git/info/exclude").write_text(".hooks\ne2e/ignored.spec.ts\n")
    if name.endswith(".spec.ts"):
        (root / name).write_text(SPEC.format(imports="", route="/settings"))
    done = spec_run(root, name, *given)
    assert done.returncode == 2, done.stdout + done.stderr
    assert said in done.stderr
    assert "Traceback" not in done.stderr
    assert not (root / ".git/hard-eng/spec-runs.jsonl").exists()


def test_a_plan_in_a_folder_with_a_non_ascii_name_is_a_plan(tmp_path: Path) -> None:
    """HE-TEST-RUNS: Git quotes such a name unless its output is read with `-z`."""
    plan = "features/café/PLAN.md"
    root, base = project(tmp_path)
    change(root, {**routed(), plan: PLAN.format(surface="/settings")})
    (root / plan).write_text((root / plan).read_text() + "\nNot yet committed.\n")
    done = spec_run(root, NAME)
    assert done.returncode == 0, done.stdout + done.stderr
    commit(root, "record the result")
    assert not refusals(root, base)


NIGHTLY = (
    'import {{ defineConfig }} from "@playwright/test";\n'
    'export default defineConfig({{ testDir: "{0}" }});\n'
)
CONFIG = "config/nightly.config.ts"
FLAG = f"--config={CONFIG}"
EARLY = ".github/workflows/early.yml"
HIDDEN = NIGHTLY.format("e2e").replace('"e2e"', "process.env.DIR")


def nightly(*words: str, folder: str = "../e2e") -> Files:
    return {
        CONFIG: NIGHTLY.format(folder),
        OTHER: workflow(SCHEDULE, " ".join((RUNS, FLAG, *words))),
    }


def scripted(words: str) -> Files:
    scripts = {"nightly": f"playwright test -c config/nightly.ts {words}".strip()}
    return {
        "package.json": json.dumps({"scripts": scripts}),
        "config/nightly.ts": NIGHTLY.format("../e2e"),
        OTHER: workflow(SCHEDULE, "npm run nightly"),
    }


MOVED: dict[str, tuple[str, Files, str, str]] = {
    "equals form": (NAME, nightly(), "", f"{NAME} {FLAG}"),
    "short form in a package script": (
        NAME,
        scripted(""),
        "",
        f"{NAME} --config=config/nightly.ts",
    ),
    "default config above the package": (
        "web/e2e/settings.spec.ts",
        {
            "web/package.json": '{"name": "web"}',
            "playwright.config.ts": NIGHTLY.format("web/e2e"),
            OTHER: workflow(SCHEDULE, RUNS),
        },
        "",
        "web/e2e/settings.spec.ts",
    ),
    "grep": (NAME, nightly("--grep @nightly"), "", f"{NAME} {FLAG}"),
    "short grep in a package script": (
        NAME,
        scripted("-g @nightly"),
        "",
        f"{NAME} --config=config/nightly.ts",
    ),
    "only changed": (NAME, nightly("--only-changed"), "", f"{NAME} {FLAG}"),
    "project from a variable": (
        NAME,
        nightly("--project=$BROWSER"),
        "",
        f"{NAME} {FLAG}",
    ),
    "test folder that the text does not show": (
        NAME,
        {
            "nightly.config.ts": HIDDEN,
            OTHER: workflow(SCHEDULE, f"{RUNS} -c nightly.config.ts"),
        },
        "",
        f"{NAME} --config=nightly.config.ts",
    ),
    "two jobs with one config": (
        NAME,
        {
            **nightly("--grep @a"),
            EARLY: workflow(SCHEDULE, f"{RUNS} -c {CONFIG} --grep @b"),
        },
        "",
        f"{NAME} {FLAG}",
    ),
    "a sure run beside one that only may run it": (
        NAME,
        {
            **nightly(),
            "config/early.config.ts": NIGHTLY.format("../e2e"),
            EARLY: workflow(SCHEDULE, f"{RUNS} -c config/early.config.ts -g @a"),
        },
        "",
        f"{NAME} {FLAG}",
    ),
    "a job in a folder beside the spec": (
        NAME,
        {
            **nightly(),
            "tools/package.json": '{"name": "tools"}',
            OTHER: workflow(SCHEDULE, f"cd tools && {RUNS} -c ../{CONFIG}"),
        },
        "tools",
        f"{NAME} --config=../{CONFIG}",
    ),
}


@pytest.mark.parametrize(
    ("name", "files", "folder", "ran"), MOVED.values(), ids=MOVED.keys()
)
def test_the_command_keeps_the_config_of_the_job_that_runs_the_spec(
    tmp_path: Path,
    fake_runner: Path,
    name: str,
    files: Files,
    folder: str,
    ran: str,
) -> None:
    """HE-TEST-RUNS: the printed command runs the spec as the job that runs it today, from its folder and with its config."""
    spec = SPEC.format(imports="", route="/settings")
    root, base = project(tmp_path, "debt", extra={name: spec, **files})
    if name != NAME:
        (root / NAME).unlink()
    change(root, routed())
    assert "No test config" not in run_named(root, base)
    [run] = fake_runner.read_text().splitlines()
    assert run == f"{root / folder} --no-install playwright test {ran}"
    assert not refusals(root, base)


def test_the_command_runs_where_the_job_finds_the_runner(
    tmp_path: Path, fake_runner: Path
) -> None:
    """HE-TEST-RUNS: a folder with a package file that is no workspace member holds no runner of pnpm."""
    (tmp_path / "bin/pnpm").symlink_to("npx")
    name = "web/e2e/settings.spec.ts"
    root, base = project(
        tmp_path,
        "debt",
        extra={
            name: SPEC.format(imports="", route="/settings"),
            "package.json": "{}",
            "pnpm-lock.yaml": "",
            "web/package.json": '{"type": "commonjs"}',
            "playwright.config.ts": NIGHTLY.format("web/e2e"),
            OTHER: workflow(SCHEDULE, "pnpm exec playwright test"),
        },
    )
    (root / NAME).unlink()
    change(root, routed())
    run_named(root, base)
    assert fake_runner.read_text().splitlines() == [
        f"{root} exec playwright test {name}"
    ]
    record = json.loads((root / ".git/hard-eng/spec-runs.jsonl").read_text())
    assert record["target"] == name
    assert record["command"] == ["pnpm", "exec", "playwright", "test", name]
    assert not refusals(root, base)


TWINS = {
    "end of another path": (NAME, f"web/{NAME}", "repo"),
    "folder of the checkout": (f"web/{NAME}", NAME, "web"),
    "a dot for another mark": ("e2e/user.login.spec.ts", "e2e/user-login.spec.ts", ""),
    "upper case": (NAME, NAME.replace("e2e", "E2E"), ""),
}


@pytest.mark.parametrize(("name", "other", "folder"), TWINS.values(), ids=TWINS)
def test_a_spec_whose_path_holds_for_another_one_runs_alone(
    tmp_path: Path, fake_runner: Path, name: str, other: str, folder: str
) -> None:
    """HE-TEST-RUNS: Playwright takes each file whose full path matches the argument, so a run of the other spec would be recorded."""
    spec = SPEC.format(imports="", route="/settings")
    files: Files = {name: spec, other: spec, "nightly.config.ts": HIDDEN}
    files[OTHER] = workflow(SCHEDULE, f"{RUNS} -c nightly.config.ts")
    root, base = project(tmp_path, "debt", extra=files)
    if folder:
        root = root.rename(tmp_path / folder)
    change(root, routed())
    done = spec_run(root, name)
    assert done.returncode == 0, done.stdout + done.stderr
    [run] = fake_runner.read_text().splitlines()
    pattern = run.split(" playwright test ")[1].split(" --config=")[0]
    assert pattern.startswith("/") and pattern.endswith("$/")
    for one in (name, other):
        assert bool(re.search(pattern[1:-1], str(root / one))) == (one == name)
    assert name not in "".join(refusals(root, base)).split("spec-run ")[-1].split()


@pytest.mark.parametrize(
    "run",
    [
        f"mkdir out && cd out && {RUNS} -c ../{CONFIG}",
        f"cd dist && {RUNS} -c ../{CONFIG} --grep @a",
    ],
)
def test_a_job_in_a_folder_that_only_ci_makes_runs_from_the_package(
    tmp_path: Path, fake_runner: Path, run: str
) -> None:
    """HE-TEST-RUNS: the folder of the job is not in the checkout, so the package folder keeps its config."""
    files = {CONFIG: NIGHTLY.format("../e2e"), OTHER: workflow(SCHEDULE, run)}
    root, base = project(tmp_path, "debt", extra=files)
    change(root, routed())
    run_named(root, base)
    assert fake_runner.read_text().splitlines() == [
        f"{root} --no-install playwright test {NAME} {FLAG}"
    ]


VARIABLE_CONFIG = workflow(SCHEDULE, f'{RUNS} --config="$CFG"')
UNDECIDED: dict[str, tuple[Files, str]] = {
    "config in a variable": (
        {CONFIG: NIGHTLY.format("../e2e"), OTHER: VARIABLE_CONFIG},
        "cannot be read",
    ),
    "a variable beside a readable config": (
        {**nightly("-g @a"), EARLY: VARIABLE_CONFIG},
        "cannot be read",
    ),
    "two jobs with two configs": (
        {
            **nightly("--grep @a"),
            "config/early.config.ts": NIGHTLY.format("../e2e"),
            EARLY: workflow(SCHEDULE, f"{RUNS} -c config/early.config.ts -g @b"),
        },
        "different configs",
    ),
}


@pytest.mark.parametrize(("files", "why"), UNDECIDED.values(), ids=UNDECIDED.keys())
def test_a_config_that_cannot_be_chosen_asks_for_the_command(
    tmp_path: Path, fake_runner: Path, files: Files, why: str
) -> None:
    """HE-TEST-RUNS: a run with another config would clear the refusal while the job fails."""
    root, base = project(tmp_path, "debt", extra=files)
    change(root, routed())
    [problem] = refusals(root, base)
    step = f"spec-run {NAME} -- <the command that runs it>`"
    assert why in problem
    assert step in problem
    assert not NAMED.findall(problem)
    assert "$CFG" not in problem
    done = spec_run(root, NAME)
    assert done.returncode == 2, done.stdout + done.stderr
    assert why in done.stderr
    assert step in done.stderr
    assert not fake_runner.exists()
    assert not (root / ".git/hard-eng/spec-runs.jsonl").exists()
    done = spec_run(root, NAME, "--", "true")
    assert done.returncode == 0, done.stdout + done.stderr
    assert not refusals(root, base)


def test_the_command_names_only_the_specs_whose_config_is_clear(tmp_path: Path) -> None:
    """HE-TEST-RUNS: the printed command must run word for word, so a spec that needs its own command is named apart."""
    other = "e2e/other.spec.ts"
    run = f'{RUNS} {NAME} --config="$CFG" && {RUNS} {other}'
    root, base = project(
        tmp_path,
        "debt",
        extra={
            other: SPEC.format(imports="", route="/settings"),
            OTHER: workflow(SCHEDULE, run),
        },
    )
    change(root, routed())
    [problem] = refusals(root, base)
    [named] = NAMED.findall(problem)
    assert shlex.split(named)[3:] == [other]
    assert f"spec-run {NAME} -- <the command that runs it>`" in problem
    done = spec_run(root, *shlex.split(named)[3:])
    assert done.returncode == 0, done.stdout + done.stderr


def test_a_cypress_spec_takes_no_config_of_playwright(
    tmp_path: Path, fake_runner: Path
) -> None:
    """HE-TEST-RUNS: a Playwright command that may select a Cypress spec says nothing of how to run it."""
    spec = 'it("shows", () => {\n  cy.visit("/settings");\n});\n'
    root, base = project(tmp_path, "debt", extra={NAME: spec, OTHER: VARIABLE_CONFIG})
    change(root, routed())
    run_named(root, base)
    assert fake_runner.read_text().splitlines() == [
        f"{root} --no-install cypress run --spec {NAME}"
    ]


@pytest.mark.parametrize("mark", ["$", "^", "|", "?", "*", "\\"])
def test_a_spec_with_a_pattern_mark_in_its_name_is_selected(
    tmp_path: Path, mark: str
) -> None:
    """HE-TEST-RUNS: Playwright reads a file argument as a pattern, so the mark is escaped."""
    name = f"e2e/a{mark}lang.spec.ts"
    root, base = project(
        tmp_path,
        extra={
            "playwright.config.ts": 'export default { testDir: "e2e" };\n',
            name: SPEC.format(imports="", route="/settings"),
        },
    )
    (root / NAME).unlink()
    change(root, routed())
    [problem] = refusals(root, base)
    assert "No test config" not in problem
    done = spec_run(root, name)
    assert done.returncode == 0, done.stdout + done.stderr
    record = json.loads((root / ".git/hard-eng/spec-runs.jsonl").read_text())
    assert record["command"][-3:] == ["playwright", "test", re.escape(name)]
    assert not refusals(root, base)
