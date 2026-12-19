"""Tests for #1536: a failed local-stack E2E job keeps its recording, and the check that asks for it."""

from __future__ import annotations

import json
from collections.abc import Callable
from pathlib import Path

import env_config
import pytest
from ci_secret_upload import secret_upload_hits
from test_local_stack import (
    BARE_WORKFLOW,
    KEPT,
    README,
    SUPABASE_SCRIPT,
    UPLOAD_STEP,
    _complete,
    _hosted_app,
    _write,
)
from test_local_stack_setup import (
    _adapt,
    _git,
    _gitlab_project,
    _gitlab_setup,
    _project,
)

GITLAB = (
    "local-stack:\n  script:\n    - sh scripts/local-stack.sh e2e\n"
    "  after_script:\n    - sh scripts/local-stack.sh stop\n"
)


def _recording(root: Path) -> list[str]:
    return [
        hit
        for hit in env_config.env_config_findings(root)
        if " job local-stack " in hit or "cannot read it as" in hit
    ]


def _one_finding(tmp_path: Path, kind: str, text: str) -> str:
    found = _recording((_github if kind == "github" else _gitlab)(tmp_path, text))
    assert len(found) == 1, found
    return found[0]


def _github(tmp_path: Path, workflow: str) -> Path:
    tmp_path.mkdir(parents=True, exist_ok=True)
    root = _hosted_app(tmp_path, {"supabase/config.toml": "project_id = 'app'\n"})
    _complete(root, SUPABASE_SCRIPT, {".github/workflows/hard-eng.yml": workflow})
    return root


def _gitlab(tmp_path: Path, pipeline: str) -> Path:
    tmp_path.mkdir(parents=True, exist_ok=True)
    root = _hosted_app(tmp_path, {"supabase/config.toml": "project_id = 'app'\n"})
    _write(root, "package.json", '{"scripts": {"test:e2e": "playwright test"}}\n')
    _write(root, "scripts/local-stack.sh", SUPABASE_SCRIPT)
    _write(root, "README.md", README)
    _write(root, ".gitlab-ci.yml", pipeline)
    return root


@pytest.mark.parametrize(
    ("kind", "text"),
    [
        ("github", BARE_WORKFLOW),
        ("gitlab", GITLAB),
        ("gitlab", GITLAB + "  artifacts:\n    paths:\n      - test-results\n"),
    ],
)
def test_a_job_without_the_upload_gets_the_finding(
    tmp_path: Path, kind: str, text: str
) -> None:
    root = (_github if kind == "github" else _gitlab)(tmp_path, text)
    found = _recording(root)
    assert len(found) == 1, found
    assert "job local-stack runs `sh scripts/local-stack.sh e2e`" in found[0]
    assert "keeps no recording when it fails" in found[0]
    if kind == "github":
        assert "python3 .hooks/hard-eng.py local-stack write" in found[0]
    assert "test-results" in found[0]


@pytest.mark.parametrize(
    ("kind", "text"),
    [
        ("github", BARE_WORKFLOW + UPLOAD_STEP.format(path="test-results")),
        ("github", BARE_WORKFLOW + UPLOAD_STEP.format(path="./test-results/")),
        (
            "gitlab",
            GITLAB
            + "  artifacts:\n    when: on_failure\n    paths:\n      - test-results\n",
        ),
        (
            "gitlab",
            GITLAB + "  artifacts:\n    when: always\n    paths: [.]\n",
        ),
    ],
)
def test_a_job_with_the_upload_on_failure_passes(
    tmp_path: Path, kind: str, text: str
) -> None:
    root = (_github if kind == "github" else _gitlab)(tmp_path, text)
    assert env_config.env_config_findings(root) == []


@pytest.mark.parametrize(
    ("kind", "text", "why"),
    [
        (
            "github",
            BARE_WORKFLOW + UPLOAD_STEP.format(path="${{ env.OUT }}"),
            "cannot read",
        ),
        (
            "gitlab",
            GITLAB + "  artifacts:\n    when: on_failure\n    paths: [$OUT]\n",
            "cannot read",
        ),
        (
            "github",
            BARE_WORKFLOW + UPLOAD_STEP.format(path="dist"),
            "does not hold the suite's output folder",
        ),
        (
            "github",
            "jobs: [\n  run: sh scripts/local-stack.sh e2e\n  sh scripts/local-stack.sh stop\n",
            "cannot read",
        ),
        (
            "gitlab",
            "local-stack: [\n  - sh scripts/local-stack.sh e2e\n  - sh scripts/local-stack.sh stop\n",
            "cannot read",
        ),
    ],
)
def test_a_job_whose_upload_path_cannot_be_read_gets_the_finding(
    tmp_path: Path, kind: str, text: str, why: str
) -> None:
    assert why in _one_finding(tmp_path, kind, text)


@pytest.mark.parametrize(
    ("kind", "bad", "fixed"),
    [
        (
            "github",
            "jobs: [\n  run: sh scripts/local-stack.sh e2e\n  sh scripts/local-stack.sh stop\n",
            BARE_WORKFLOW + UPLOAD_STEP.format(path="test-results"),
        ),
        (
            "gitlab",
            "local-stack: [\n  - sh scripts/local-stack.sh e2e\n  - sh scripts/local-stack.sh stop\n",
            GITLAB + KEPT,
        ),
    ],
)
def test_an_unreadable_ci_file_gets_a_repair_step(
    tmp_path: Path, kind: str, bad: str, fixed: str
) -> None:
    make = _github if kind == "github" else _gitlab
    (hit,) = _recording(make(tmp_path / "bad", bad))
    assert "; correct the YAML and the job mapping, then run the check again" in hit
    assert env_config.env_config_findings(make(tmp_path / "fixed", fixed)) == []


@pytest.mark.parametrize(
    ("path", "edit", "fixed"),
    [
        (
            "test-results",
            "add `web/test-results` to that upload's paths",
            "|\n            test-results\n            web/test-results",
        ),
        (
            "${{ env.OUT }}",
            "write the folder `web/test-results` in place of `${{ env.OUT }}`",
            "web/test-results",
        ),
        (
            "|\n            web/test-results\n            !web/test-results/**",
            "remove the exclude `web/test-results/**` from the upload path",
            "web/test-results",
        ),
    ],
)
def test_an_existing_upload_step_gets_the_exact_path_edit(
    path: str, edit: str, fixed: str
) -> None:
    import local_stack

    name = ".github/workflows/hard-eng.yml"
    suite = {"web/package.json": PLAYWRIGHT.format(script="vitest run e2e")}

    def hits(upload: str) -> list[str]:
        texts = {**suite, name: BARE_WORKFLOW + UPLOAD_STEP.format(path=upload)}
        found = local_stack.recording_findings(list(texts), texts)
        return [hit for hit in found if " job local-stack " in hit]

    (hit,) = hits(path)
    assert f"; {edit}" in hit
    assert local_stack.WRITE_RUN not in hit
    assert hits(fixed) == []


@pytest.mark.parametrize(
    ("condition", "path", "advice"),
    [
        ("always()", "coverage", "add `test-results` to that upload's paths"),
        ("success()", "dist", "add `- {name: Keep the E2E recording"),
    ],
)
def test_an_unrelated_upload_keeps_its_own_path_and_condition(
    tmp_path: Path, condition: str, path: str, advice: str
) -> None:
    upload = UPLOAD_STEP.format(path=path).replace("failure()", condition)
    hit = _one_finding(tmp_path, "github", BARE_WORKFLOW + upload)
    assert advice in hit
    assert f"change the upload path `{path}`" not in hit
    assert "give that step one of the whole conditions" not in hit


@pytest.mark.parametrize(
    ("condition", "passes"),
    [
        ("failure()", True),
        ("${{ always() }}", True),
        ("' !cancelled() '", True),
        ("success()", False),
        ("always() && steps.e2e.outcome == 'success'", False),
        ("steps.e2e.outcome == 'success'", False),
        ("failure() && github.ref == 'refs/heads/main'", False),
    ],
)
def test_the_upload_condition_must_cover_a_failed_run(
    tmp_path: Path, condition: str, passes: bool
) -> None:
    upload = UPLOAD_STEP.format(path="test-results").replace("failure()", condition)
    root = _github(tmp_path, BARE_WORKFLOW + upload)
    found = _recording(root)
    if passes:
        assert found == []
    else:
        (hit,) = found
        assert "`if: failure()`, `if: always()` or `if: ${{ !cancelled() }}`" in hit


def test_each_printed_upload_condition_works_as_written(tmp_path: Path) -> None:
    import re

    upload = UPLOAD_STEP.format(path="test-results")
    bad = upload.replace("failure()", "success()")
    hit = _one_finding(tmp_path / "bad", "github", BARE_WORKFLOW + bad)
    forms = re.findall(r"`(if: [^`]+)`", hit)
    assert len(forms) == 3, hit
    for number, form in enumerate(forms):
        fixed = upload.replace("if: failure()", form)
        root = _github(tmp_path / str(number), BARE_WORKFLOW + fixed)
        assert _recording(root) == [], form


def test_a_job_that_reads_a_project_secret_is_still_refused(tmp_path: Path) -> None:
    workflow = BARE_WORKFLOW.replace(
        "      - run: sh scripts/local-stack.sh e2e\n",
        "      - run: sh scripts/local-stack.sh e2e\n"
        "        env:\n          API_KEY: ${{ secrets.API_KEY }}\n",
    ) + UPLOAD_STEP.format(path="test-results")
    assert secret_upload_hits(".github/workflows/hard-eng.yml", workflow)
    found = _recording(_github(tmp_path / "github", workflow))
    assert len(found) == 1, found
    assert "reads API_KEY" in found[0]
    assert "move the steps that read it to a job that uploads nothing" in found[0]
    pipeline = (
        GITLAB.replace(
            "    - sh scripts/local-stack.sh e2e\n",
            '    - curl --user "app:$API_KEY" https://example.com\n'
            "    - sh scripts/local-stack.sh e2e\n",
        )
        + KEPT
    )
    assert secret_upload_hits(".gitlab-ci.yml", pipeline)
    found = _recording(_gitlab(tmp_path / "gitlab", pipeline))
    assert len(found) == 1, found
    assert "reads $API_KEY" in found[0]
    assert "move the steps that read it to a job that uploads nothing" in found[0]


PLAYWRIGHT = (
    '{{"scripts": {{"dev": "vite", "test:e2e": "{script}"}}, '
    '"devDependencies": {{"@playwright/test": "1.57.0"}}}}\n'
)


@pytest.mark.parametrize(
    ("script", "flags"),
    [
        ("playwright test", True),
        ("bunx playwright test --project=chromium", True),
        ("playwright test && echo done", False),
        ("playwright test\\necho done", False),
        ("playwright test --", False),
        ("vitest run e2e", False),
    ],
)
def test_the_generated_playwright_command_keeps_a_trace_of_a_failed_first_run(
    tmp_path: Path, script: str, flags: bool
) -> None:
    import local_stack_setup

    _git(tmp_path, "init", "-q")
    _write(tmp_path, "package.json", PLAYWRIGHT.format(script=script))
    _git(tmp_path, "add", "-A")
    line = local_stack_setup.e2e_line(tmp_path)[0]
    assert line is not None
    keep = " --trace=retain-on-failure --output=test-results"
    assert line.endswith("exec bun run test:e2e" + (keep if flags else "")), line


def test_the_generated_github_job_uploads_its_recording_and_passes_both_checks(
    tmp_path: Path,
) -> None:
    import local_stack
    import workflow_blocking
    import yaml
    from shards import UPLOAD as PIN

    config = _project(tmp_path, "supabase/config.toml")
    _write(tmp_path, "web/package.json", PLAYWRIGHT.format(script="playwright test"))
    _git(tmp_path, "add", "-A")
    name = ".github/workflows/hard-eng.yml"
    workflow = _adapt(tmp_path, config)[name]
    steps = yaml.safe_load(workflow)["jobs"]["local-stack"]["steps"]
    run = next(
        i for i, s in enumerate(steps) if local_stack.CI_RUN in str(s.get("run"))
    )
    keep = steps[run + 1]
    assert keep["name"] == "Keep the E2E recording of a failed run"
    assert keep["if"] == "failure()"
    assert keep["uses"] == PIN.split(" #")[0]
    assert keep["with"]["path"] == "web/test-results"
    assert steps[run + 2]["run"] == local_stack.CI_STOP
    import local_stack_setup

    texts = {
        name: workflow,
        "web/package.json": PLAYWRIGHT.format(script="playwright test"),
        "scripts/local-stack.sh": str(local_stack_setup.e2e_line(tmp_path)[0]),
    }
    assert local_stack.recording_findings(list(texts), texts) == []
    assert secret_upload_hits(name, workflow) == []
    assert workflow_blocking.workflow_hits(name, workflow) == []


def test_the_generated_gitlab_job_keeps_no_browser_output_and_names_the_token_conflict(
    tmp_path: Path,
) -> None:
    import gitlab_ci
    import local_stack
    import yaml

    config = _gitlab_project(tmp_path, "supabase/config.toml")
    _write(tmp_path, "package.json", PLAYWRIGHT.format(script="playwright test"))
    _git(tmp_path, "add", "-A")
    pipeline = _gitlab_setup(tmp_path, config)[".gitlab-ci.yml"]
    job = yaml.safe_load(pipeline)["local-stack"]
    assert "artifacts" not in job
    assert 'export GITHUB_TOKEN="${GITHUB_TOKEN:-${GH_TOKEN:-}}"' in job["script"][0]
    assert secret_upload_hits(".gitlab-ci.yml", pipeline) == []
    assert gitlab_ci.gitlab_workflow_hits(".gitlab-ci.yml", pipeline) == []
    texts = {".gitlab-ci.yml": pipeline}
    (hit,) = local_stack.recording_findings(list(texts), texts)
    assert "the GitLab job that Hard Eng writes" in hit
    assert "$GITHUB_TOKEN" in hit
    assert "setup asks the owner to store as a GitLab variable" in hit
    assert "reaches every job" not in hit


def test_the_printed_step_of_each_finding_works(tmp_path: Path) -> None:
    import local_stack
    import local_stack_setup
    import workflow_blocking

    name = ".github/workflows/hard-eng.yml"
    installed = tmp_path / "installed"
    installed.mkdir()
    config = _project(installed, "supabase/config.toml")
    _write(installed, "package.json", PLAYWRIGHT.format(script="playwright test"))
    _write(installed, "scripts/local-stack.sh", "#!/bin/sh\n")
    _git(installed, "add", "-A")
    current = _adapt(installed, config)[name]
    step = current.index(local_stack_setup.KEEP_NAME)
    old = current[:step] + current[current.index(local_stack_setup.STOP_NAME) :]
    _write(installed, name, old)
    _write(installed, "hard-eng.gates.json", json.dumps(config))
    (hit,) = local_stack.recording_findings([name], {name: old})
    assert "keeps no recording when it fails" in hit
    assert f"run `{local_stack.WRITE_RUN}`" in hit
    local_stack_setup.write_command(installed)
    fixed = (installed / name).read_text()
    assert fixed == current
    assert local_stack.recording_findings([name], {name: fixed}) == []
    assert secret_upload_hits(name, fixed) == []
    assert workflow_blocking.workflow_hits(name, fixed) == []
    own_gitlab = {".gitlab-ci.yml": GITLAB}
    (hit,) = local_stack.recording_findings(list(own_gitlab), own_gitlab)
    assert "`artifacts:` with `when: on_failure` and `paths: [test-results]`" in hit
    kept = {".gitlab-ci.yml": GITLAB + KEPT}
    assert local_stack.recording_findings(list(kept), kept) == []
    assert secret_upload_hits(".gitlab-ci.yml", kept[".gitlab-ci.yml"]) == []
    own = BARE_WORKFLOW.replace("name: Hard Eng", "name: E2E")
    (hit,) = local_stack.recording_findings([name], {name: own})
    assert f"add {local_stack.upload_step('test-results')} after the E2E step" in hit
    added = own + UPLOAD_STEP.format(path="test-results")
    assert local_stack.recording_findings([name], {name: added}) == []
    assert secret_upload_hits(name, added) == []


def test_the_printed_github_step_works_as_written() -> None:
    import re

    import local_stack
    import workflow_blocking
    import yaml
    from shards import UPLOAD

    name = ".github/workflows/e2e.yml"
    own = BARE_WORKFLOW.replace("name: Hard Eng", "name: E2E")
    (hit,) = local_stack.recording_findings([name], {name: own})
    printed = re.search(r"`(- \{.*?\}\})`", hit)
    assert printed, hit
    (step,) = yaml.safe_load(printed.group(1))
    assert step["uses"] == UPLOAD.split(" #")[0]
    data = yaml.safe_load(own)
    data["jobs"]["local-stack"]["steps"].insert(1, step)
    fixed = yaml.safe_dump(data, sort_keys=False)
    assert local_stack.recording_findings([name], {name: fixed}) == []
    assert secret_upload_hits(name, fixed) == []
    before = workflow_blocking.workflow_hits(name, own)
    assert workflow_blocking.workflow_hits(name, fixed) == before


def test_no_ci_file_changed_means_no_recording_work(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_stack
    import whole_project

    calls: list[list[str]] = []

    def spy(names: list[str], texts: dict[str, str]) -> list[str]:
        calls.append(names)
        return []

    monkeypatch.setattr(local_stack, "recording_findings", spy)

    def local(changed: set[str] | None) -> bool:
        return changed is None

    monkeypatch.setattr(whole_project, "whole_scan", local)
    root = _github(tmp_path, BARE_WORKFLOW + UPLOAD_STEP.format(path="test-results"))
    whole_project.whole_kinds(root, {"src/app.ts", "README.md", "e2e/cart.spec.ts"})
    assert calls == []
    whole_project.whole_kinds(root, {".github/workflows/hard-eng.yml"})
    assert len(calls) == 1
    whole_project.whole_kinds(root)
    assert len(calls) == 2


@pytest.mark.parametrize(
    ("kind", "text", "why"),
    [
        (
            "github",
            BARE_WORKFLOW + UPLOAD_STEP.format(path="playwright-report"),
            "does not hold the suite's output folder `test-results`",
        ),
        (
            "github",
            BARE_WORKFLOW
            + UPLOAD_STEP.format(
                path="|\n            test-results\n            !test-results/**/trace.zip"
            ),
            "excludes `test-results/**/trace.zip`",
        ),
        (
            "gitlab",
            GITLAB + KEPT + '    exclude: ["test-results/**"]\n',
            "excludes `test-results/**`",
        ),
        ("gitlab", GITLAB + KEPT + "    exclude: [$SKIP]\n", "cannot read"),
    ],
)
def test_the_upload_must_hold_the_suite_output_folder(
    tmp_path: Path, kind: str, text: str, why: str
) -> None:
    assert why in _one_finding(tmp_path, kind, text)


PLAYWRIGHT_ROOT = (
    '{{"scripts": {{"dev": "vite", "test:e2e": "{script}"}}, '
    '"devDependencies": {{"@playwright/test": "1.65.2"}}}}\n'
)


def test_a_playwright_suite_without_the_trace_flags_gets_a_finding(
    tmp_path: Path,
) -> None:
    flags = "--trace=retain-on-failure --output=test-results"
    root = _github(tmp_path, BARE_WORKFLOW + UPLOAD_STEP.format(path="test-results"))
    _write(root, "package.json", PLAYWRIGHT_ROOT.format(script="playwright test"))
    (hit,) = _trace(root)
    assert hit.startswith("scripts/local-stack.sh:1 runs `bun run test:e2e` without")
    assert f"run `bun run test:e2e {flags}`" in hit
    script = SUPABASE_SCRIPT.replace(
        "exec bun run test:e2e\n", f"exec bun run test:e2e {flags}\n"
    )
    _write(root, "scripts/local-stack.sh", script)
    assert env_config.env_config_findings(root) == []
    chained = "playwright test && echo done"
    _write(root, "package.json", PLAYWRIGHT_ROOT.format(script=chained))
    (hit,) = _trace(root)
    assert hit.startswith(
        "package.json:1 script `test:e2e` is not one `playwright test`"
    )
    _write(root, "package.json", PLAYWRIGHT_ROOT.format(script="playwright test"))
    assert env_config.env_config_findings(root) == []


FLAGS = "--trace=retain-on-failure --output=test-results"
RUN = "bun run test:e2e"


@pytest.mark.parametrize(
    ("run", "found"),
    [
        (f"exec {RUN} {FLAGS}", False),
        (f"APP_ENVIRONMENT_FILE=environments/local.json exec {RUN} {FLAGS}", False),
        (f"exec {RUN} --output=test-results --trace=retain-on-failure", False),
        (f"exec {RUN} --trace retain-on-failure --output test-results", False),
        (f"exec {RUN} \"--trace=retain-on-failure\" '--output=test-results'", False),
        (f"exec {RUN} --trace=retain-on-failure --output=test-results-ci", True),
        (f"exec {RUN} --trace=retain-on-failure-x --output=test-results", True),
        (f"exec {RUN} # {FLAGS}", True),
        (f"# exec {RUN} {FLAGS}\n  exec {RUN}", True),
        (
            f"exec {RUN} \\\n    --trace=retain-on-failure \\\n    --output=test-results",
            False,
        ),
        (f"{RUN} || {{ echo To replay: {RUN} {FLAGS}; exit 1; }}", True),
        (f"{RUN} {FLAGS} || {{ echo To replay: {RUN} {FLAGS}; exit 1; }}", False),
        (f'log=$({RUN} {FLAGS}) || {{ echo "$log"; exit 1; }}', False),
        (f'log="$({RUN} {FLAGS} 2>&1)" || exit 1', False),
        (f"log=$(echo $({RUN} {FLAGS}))", False),
        (f"sh -eu <<'RUN'\n{RUN} {FLAGS}\nRUN", False),
        (f"sh -eu <<-RUN\n\t{RUN} {FLAGS}\n\tRUN", False),
        (f"cat <<'RUN' > replay.txt\n{RUN} {FLAGS}\nRUN\n  exec {RUN}", True),
        (f'sh -c "{RUN} {FLAGS}"', False),
        (f"{RUN} {FLAGS} && echo done", False),
        (f"{RUN} {FLAGS} | tee e2e.log", False),
        (f"if ! {RUN} {FLAGS}; then exit 1; fi", False),
        (f"time {RUN} {FLAGS}", False),
        (f"env CI=1 {RUN} {FLAGS}", False),
        (f"({RUN} {FLAGS})", False),
        (f"e2e() {{ {RUN} {FLAGS}; }}\n  e2e", False),
        (f'case "$1" in e2e) exec {RUN} {FLAGS} ;; esac', False),
        (f"mise exec -- {RUN} {FLAGS}", False),
        (f"{RUN} || {{ echo To replay: mise exec -- {RUN} {FLAGS}; exit 1; }}", True),
        (f"echo '$({RUN} {FLAGS})'\n  exec {RUN}", True),
        (f'bash -euo pipefail -c "{RUN} {FLAGS}"', False),
        (f'bash -o pipefail -c "{RUN} {FLAGS}"', False),
        (
            f"cat <<'RUN' > replay.txt && sh other.sh\n{RUN} {FLAGS}\nRUN\n  exec {RUN}",
            True,
        ),
        (f"for attempt in 1; do {RUN} {FLAGS}; done", False),
        (f"while true; do {RUN} {FLAGS}; break; done", False),
        (f"{RUN} {FLAGS} |& tee e2e.log", False),
        (f"{RUN} {FLAGS} &\n  wait $!", False),
        (f"true &&\n    {RUN} {FLAGS}", False),
        (f"command {RUN} {FLAGS}", False),
        (f"xvfb-run {RUN} {FLAGS}", False),
        (f"xvfb-run -a {RUN} {FLAGS}", False),
        (f'xvfb-run -s "-screen 0 1280x720x24" {RUN} {FLAGS}', False),
        (
            f"xvfb-run --auto-servernum --server-args='-screen 0 1280x720x24' {RUN} {FLAGS}",
            False,
        ),
        (f"timeout 600 {RUN} {FLAGS}", False),
        (f"timeout -k 5 600 {RUN} {FLAGS}", False),
        (f"timeout --signal=KILL 10m {RUN} {FLAGS}", False),
        (f"timeout 600 xvfb-run -a {RUN} {FLAGS}", False),
        (f"xvfb-run -a {RUN}", True),
        (
            f"xvfb-run --auto-servernum --server-args='-screen 0 1280x720x24' {RUN}",
            True,
        ),
        (f"timeout -k 5 600 {RUN}", True),
        (f"timeout --signal=KILL 10m {RUN}", True),
        (f"log=`{RUN} {FLAGS}` || exit 1", True),
        (f"sh -eu <<< '{RUN} {FLAGS}'", True),
    ],
)
def test_the_trace_check_reads_each_shell_form_of_the_suite_run(
    tmp_path: Path, run: str, found: bool
) -> None:
    root = _github(tmp_path, BARE_WORKFLOW + UPLOAD_STEP.format(path="test-results"))
    _write(root, "package.json", PLAYWRIGHT_ROOT.format(script="playwright test"))
    script = SUPABASE_SCRIPT.replace(
        "  APP_ENVIRONMENT_FILE=environments/local.json exec bun run test:e2e\n",
        f"  {run}\n",
    )
    _write(root, "scripts/local-stack.sh", script)
    hits = _trace(root)
    assert bool(hits) is found
    assert all("as a direct command or inside `$( )`" in hit for hit in hits)


FLUTTER_RUN = "exec flutter test integration_test -d flutter-tester --dart-define=APP_ENVIRONMENT_FILE=environments/local.json\n"


def test_a_flutter_suite_without_the_json_report_gets_a_finding() -> None:
    import local_stack

    name = ".github/workflows/hard-eng.yml"
    base = {
        "pubspec.yaml": "name: app\n",
        name: BARE_WORKFLOW + UPLOAD_STEP.format(path="test-results"),
    }
    tests = {"integration_test/app_test.dart": "void main() {}\n"}
    old = {**base, **tests, "scripts/local-stack.sh": f"#!/bin/sh\n{FLUTTER_RUN}"}
    (hit,) = local_stack.recording_findings(list(old), old)
    import re

    edit = re.search(r"add `([^`]+)` right after `([^`]+)`", hit)
    assert edit, hit
    assert "run `flutter test" not in hit
    assert "mkdir" not in hit
    flag, command = edit.groups()
    line = FLUTTER_RUN.replace(command, f"{command} {flag}", 1)
    assert "-d flutter-tester --dart-define=APP_ENVIRONMENT_FILE=" in line
    fixed = {**old, "scripts/local-stack.sh": f"#!/bin/sh\n{line}"}
    assert local_stack.recording_findings(list(fixed), fixed) == []
    drive = {
        **base,
        "test_driver/app_test.dart": "void main() {}\n",
        "test_driver/app.dart": "void main() {}\n",
        "scripts/local-stack.sh": "#!/bin/sh\nflutter drive --driver=test_driver/app_test.dart --target=test_driver/app.dart -d flutter-tester\n",
    }
    assert local_stack.recording_findings(list(drive), drive) == []


def _trace(root: Path) -> list[str]:
    return [hit for hit in env_config.env_config_findings(root) if "trace" in hit]


@pytest.mark.parametrize(
    ("kind", "bad", "fixed"),
    [
        (
            "github",
            BARE_WORKFLOW + UPLOAD_STEP.format(path="${{ env.OUT }}"),
            BARE_WORKFLOW + UPLOAD_STEP.format(path="test-results"),
        ),
        (
            "github",
            BARE_WORKFLOW
            + UPLOAD_STEP.format(
                path="|\n            test-results\n            !test-results/**"
            ),
            BARE_WORKFLOW + UPLOAD_STEP.format(path="test-results"),
        ),
        (
            "github",
            BARE_WORKFLOW.replace(
                "      - run: sh scripts/local-stack.sh e2e\n",
                "      - run: ./deploy\n        env:\n          KEY: ${{ secrets.KEY }}\n"
                "      - run: sh scripts/local-stack.sh e2e\n",
            )
            + UPLOAD_STEP.format(path="test-results"),
            BARE_WORKFLOW
            + UPLOAD_STEP.format(path="test-results")
            + "  deploy:\n    runs-on: ubuntu-latest\n    steps:\n"
            "      - run: ./deploy\n        env:\n          KEY: ${{ secrets.KEY }}\n",
        ),
        (
            "gitlab",
            GITLAB + "  artifacts:\n    when: on_failure\n    paths: [$OUT]\n",
            GITLAB + KEPT,
        ),
        (
            "gitlab",
            GITLAB.replace(
                "    - sh scripts/local-stack.sh e2e\n",
                '    - ./deploy --key "$KEY"\n    - sh scripts/local-stack.sh e2e\n',
            )
            + KEPT,
            GITLAB + KEPT + 'deploy:\n  script:\n    - ./deploy --key "$KEY"\n',
        ),
    ],
)
def test_each_new_finding_prints_a_step_that_clears_it(
    tmp_path: Path, kind: str, bad: str, fixed: str
) -> None:
    make = _github if kind == "github" else _gitlab
    (hit,) = _recording(make(tmp_path / "bad", bad))
    assert "; " in hit
    assert env_config.env_config_findings(make(tmp_path / "fixed", fixed)) == []


def test_the_update_adds_no_upload_beside_a_workflow_that_reads_a_secret(
    tmp_path: Path,
) -> None:
    import local_stack
    import local_stack_setup

    name, after = _write_again(tmp_path, _top_secret)
    assert local_stack_setup.KEEP_NAME not in after
    assert secret_upload_hits(name, after) == []
    (hit,) = local_stack.recording_findings([name], {name: after})
    assert "reads KEY" in hit


def _top_secret(workflow: str) -> str:
    return workflow.replace(
        "\njobs:\n", "\nenv:\n  KEY: ${{ secrets.KEY }}\njobs:\n", 1
    )


def _write_again(
    tmp_path: Path,
    change: Callable[[str], str],
    monkeypatch: pytest.MonkeyPatch | None = None,
) -> tuple[str, str]:
    """Run `local-stack write` on an installed generated workflow that has no recording step, after `change`; give the workflow name and text after the write. With `monkeypatch`, the write runs with no YAML reader."""
    import sys

    import local_stack_setup

    name = ".github/workflows/hard-eng.yml"
    config = _project(tmp_path, "supabase/config.toml")
    _write(tmp_path, "package.json", PLAYWRIGHT.format(script="playwright test"))
    _write(tmp_path, "scripts/local-stack.sh", "#!/bin/sh\n")
    _git(tmp_path, "add", "-A")
    current = _adapt(tmp_path, config)[name]
    step = current.index(local_stack_setup.KEEP_NAME)
    old = current[:step] + current[current.index(local_stack_setup.STOP_NAME) :]
    _write(tmp_path, name, change(old))
    _write(tmp_path, "hard-eng.gates.json", json.dumps(config))
    if monkeypatch:
        monkeypatch.setitem(sys.modules, "yaml", None)
    local_stack_setup.write_command(tmp_path)
    return name, (tmp_path / name).read_text()


def test_the_writer_adds_no_upload_to_a_workflow_it_cannot_read(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    import local_stack_setup

    _, after = _write_again(tmp_path, _top_secret, monkeypatch)
    assert local_stack_setup.KEEP_NAME not in after
    assert "cannot read" in capsys.readouterr().err


@pytest.mark.parametrize("secret", [True, False])
def test_the_writer_adds_the_upload_only_to_the_job_it_checked(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], secret: bool
) -> None:
    import local_stack_setup
    from shards import UPLOAD

    token = "          GITHUB_TOKEN: ${{ github.token }}\n"
    key = "          KEY: ${{ secrets.KEY }}\n" if secret else ""

    def renamed(workflow: str) -> str:
        head, job = workflow.split("\n  local-stack:\n", 1)
        return f"{head}\n  browser-e2e:\n" + job.replace(token, token + key, 1)

    _, after = _write_again(tmp_path, renamed)
    assert local_stack_setup.KEEP_NAME not in after
    printed = capsys.readouterr().err
    assert (UPLOAD.split(" #")[0] in printed) is not secret
    assert ("move the steps that read it" in printed) is secret


@pytest.mark.parametrize(
    "form", ["alias in secret job", "anchor in secret job", "merge"]
)
def test_the_writer_adds_no_upload_to_steps_another_job_shares(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], form: str
) -> None:
    import local_stack_setup
    from shards import UPLOAD

    secret = "    env:\n      KEY: ${{ secrets.KEY }}\n"
    deploy = "  deploy:\n    runs-on: ubuntu-latest\n" + secret + "    steps: "

    def shared(workflow: str) -> str:
        head, rest = workflow.split("\n  local-stack:\n", 1)
        job, steps = rest.split("    steps:\n", 1)
        if form == "anchor in secret job":
            return f"{head}\n{deploy}&shared\n{steps}  local-stack:\n{job}    steps: *shared\n"
        if form == "merge":
            return f"{head}\n  local-stack: &stack\n{rest}  deploy:\n    <<: *stack\n{secret}"
        return (
            f"{head}\n  local-stack:\n{job}    steps: &shared\n{steps}{deploy}*shared\n"
        )

    _, after = _write_again(tmp_path, shared)
    assert local_stack_setup.KEEP_NAME not in after
    printed = capsys.readouterr().err
    assert "shares its steps with `deploy`" in printed
    assert UPLOAD.split(" #")[0] not in printed


def test_the_writer_reads_the_checked_job_from_the_parsed_steps(
    tmp_path: Path,
) -> None:
    import local_stack_setup

    token = "          GITHUB_TOKEN: ${{ github.token }}\n"
    setup = "  local-stack:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo setup\n"

    def commented(workflow: str) -> str:
        head, job = workflow.split("\n  local-stack:\n", 1)
        job = job.replace(token, token + "          KEY: ${{ secrets.KEY }}\n", 1)
        return f"{head}\n{setup}  browser-e2e: # browser suite\n{job}"

    name, after = _write_again(tmp_path, commented)
    assert local_stack_setup.KEEP_NAME not in after
    assert secret_upload_hits(name, after) == []


@pytest.mark.parametrize("command", ["local-stack write", "env-config"])
def test_the_commands_that_read_workflows_load_the_yaml_runtime_first(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, command: str
) -> None:
    import local_stack_setup
    import tool_setup

    class Loaded(Exception):
        pass

    def loaded(**_: object) -> None:
        raise Loaded

    monkeypatch.setattr(tool_setup, "ensure_python_runtime", loaded)
    _git(tmp_path, "init", "-q")
    with pytest.raises(Loaded):
        if command == "env-config":
            env_config.env_config_command(tmp_path)
        else:
            local_stack_setup.local_stack_command(tmp_path, "write", None, None)


def test_a_project_with_no_backend_never_asks_for_the_recording(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import whole_project

    asked: list[int] = []

    def needed(*_: object) -> bool:
        asked.append(1)
        return True

    monkeypatch.setattr(whole_project, "_recording_needed", needed)
    _git(tmp_path, "init", "-q")
    _write(tmp_path, "app.py", "x = 1\n")
    _write(tmp_path, ".github/workflows/ci.yml", "on: push\n")
    whole_project.whole_kinds(tmp_path, {"app.py", ".github/workflows/ci.yml"})
    assert asked == []


def test_loading_the_local_stack_rules_compiles_no_recording_pattern() -> None:
    import subprocess
    import sys

    from conftest import SOURCE

    program = (
        "import re, sys\n"
        "seen = []\n"
        "plain = re.compile\n"
        "re.compile = lambda pattern, flags=0: seen.append(str(pattern)) or plain(pattern, flags)\n"
        f"sys.path.insert(0, {str(SOURCE / '.hooks')!r})\n"
        "import local_stack\n"
        "print(sum('playwright' in pattern for pattern in seen))\n"
    )
    run = subprocess.run(
        [sys.executable, "-c", program], capture_output=True, text=True, check=True
    )
    assert run.stdout.strip() == "0"


def test_the_full_check_scans_the_env_rules_once_whatever_the_recording_flag(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from project_files import keeping

    root = _github(tmp_path, BARE_WORKFLOW)
    calls: list[int] = []
    scan: Callable[..., object] = env_config._scan_env_state

    def counted(*args: object, **kwargs: object) -> object:
        calls.append(1)
        return scan(*args, **kwargs)

    monkeypatch.setattr(env_config, "_scan_env_state", counted)
    with keeping("references"):
        assert env_config.env_config_findings(root, recording=lambda: False) == []
        (hit,) = env_config.env_config_findings(root)
    assert "keeps no recording when it fails" in hit
    assert len(calls) == 1


def test_the_recording_read_finds_the_backends_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_stack

    root = _github(tmp_path, BARE_WORKFLOW)
    calls: list[int] = []
    find: Callable[..., list[str]] = local_stack.project_backends

    def counted(names: list[str]) -> list[str]:
        calls.append(1)
        return find(names)

    monkeypatch.setattr(local_stack, "project_backends", counted)
    (hit,) = env_config.env_config_findings(root)
    assert "keeps no recording when it fails" in hit
    assert len(calls) == 1


def test_the_rule_for_a_server_only_failure_names_each_step() -> None:
    from conftest import SOURCE

    skills = SOURCE / ".agents/skills/e2e"
    assert "](references/server-only.md)" in (skills / "SKILL.md").read_text()
    rule = skills / "references/server-only.md"
    assert rule.is_file()
    text = " ".join(rule.read_text().split())
    for step in (
        "A recording is the saved evidence of the failed case",
        "only when the suite writes it and the job uploads it",
        "Get the recording first, and check both parts",
        "First move the steps that read the secret to a job that uploads nothing, then add the upload",
        "A hand-written GitLab job that reads no secret can keep one",
        "Make one fix, with a test that fails first on the cause that the recording shows",
        "Never guess a second cause without new evidence",
        "open an issue with the run link and the recording link, then rerun the job once",
        "the one diagnostic rerun for that issue",
        "If that rerun fails, the merge is blocked",
        "Add the new run link and recording link to the same issue, and do not rerun again",
        "If that rerun passes, the work may merge, but the pass does not resolve the defect",
        "It closes only with a fix whose failing test shows the cause",
        "a new server-only failure of the same case, on any branch, gets no rerun",
        "Add no retry setting",
    ):
        assert step in text, step


@pytest.mark.parametrize(
    ("changed", "reads"),
    [
        ({"src/app.ts"}, False),
        ({"scripts/local-stack.sh"}, True),
        ({"web/package.json"}, True),
        ({".gitlab-ci.yml"}, True),
    ],
)
def test_a_change_to_a_file_that_a_recording_finding_names_reads_the_recording(
    changed: set[str], reads: bool
) -> None:
    import whole_project

    assert whole_project._recording_needed(changed, False) is reads


def test_the_companion_env_compare_sees_the_recording_findings(tmp_path: Path) -> None:
    root = _github(tmp_path, BARE_WORKFLOW)
    _git(root, "add", "-A")
    _git(
        root,
        "-c",
        "user.email=t@example.com",
        "-c",
        "user.name=T",
        "commit",
        "-qm",
        "base",
    )
    compared = env_config.companion_env_findings(
        root, "HEAD", set(), has_recorded=True, blocking=lambda hit: False
    )
    assert compared is not None
    live, base_hits, _, _ = compared
    (recording,) = [hit for hit in live if "keeps no recording" in hit]
    assert recording in base_hits
