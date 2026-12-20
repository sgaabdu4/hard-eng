"""Tests for writing the local stack CI job and for the job's change filter."""

from __future__ import annotations

import json
import os
import subprocess
from collections.abc import Iterator
from pathlib import Path
from types import ModuleType

import pytest
import yaml
from conftest import SOURCE, WORKFLOW_TEMPLATE
from gate_config import GateConfig


def _write(root: Path, rel: str, content: str) -> None:
    target = root / rel
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(content, encoding="utf-8")


def _git(root: Path, *args: str) -> str:
    return subprocess.run(
        ["git", *args], cwd=root, check=True, capture_output=True, text=True
    ).stdout.strip()


def _project(root: Path, backend: str | None) -> GateConfig:
    _git(root, "init", "-q")
    _git(root, "config", "user.email", "test@example.com")
    _git(root, "config", "user.name", "Test")
    config: GateConfig = {
        "packages": [],
        "shared": [],
        "shipping": {
            "base": "main",
            "checks": ["hard-eng"],
            "ui_paths": [],
            "ci_seconds": 600,
            "pre_push_seconds": 600,
            "delivery": [],
            "environments": ["local"],
        },
    }
    _write(root, "hard-eng.gates.json", json.dumps(config))
    _write(
        root, "environments/local.json", json.dumps({"apiUrl": "http://127.0.0.1:1"})
    )
    if backend:
        _write(root, backend, "{}\n")
    _write(root, ".github/workflows/hard-eng.yml", WORKFLOW_TEMPLATE.read_text())
    _git(root, "add", "-A")
    _git(root, "commit", "-q", "-m", "init")
    return config


def _checks(config: GateConfig) -> object:
    return config.get("shipping", {}).get("checks")


def _adapt(root: Path, config: GateConfig) -> dict[str, str]:
    import ci_setup

    changes: dict[str, str] = {"scripts/local-stack.sh": "#!/bin/sh\n"}
    ci_setup.adapt_ci(root, SOURCE, config, changes)
    return changes


def test_setup_adds_the_local_stack_job_once_and_requires_it(tmp_path: Path) -> None:
    import ci_cache
    import ci_jobs
    import local_stack
    import workflow_blocking

    config = _project(tmp_path, "supabase/config.toml")
    workflow = _adapt(tmp_path, config)[".github/workflows/hard-eng.yml"]
    jobs = yaml.safe_load(workflow)["jobs"]
    steps = jobs["local-stack"]["steps"]
    assert [step.get("id") for step in steps] == [
        None,
        "impact",
        None,
        "changed",
        None,
        None,
        None,
    ]
    run, keep, stop = steps[-3], steps[-2], steps[-1]
    assert keep["if"] == "failure()"
    assert run["run"].endswith(" -- sh scripts/local-stack.sh e2e\n")
    assert run["if"] == (
        "steps.impact.outputs.proven != 'true' && steps.changed.outputs.run == 'true'"
    )
    assert stop["run"] == "sh scripts/local-stack.sh stop"
    proven = "steps.impact.outputs.proven != 'true'"
    assert stop["if"] == f"always() && {proven} && steps.changed.outputs.run == 'true'"
    assert run["env"]["GITHUB_TOKEN"] == "${{ github.token }}"
    assert ci_cache.mise_token_hits(".github/workflows/hard-eng.yml", workflow) == []
    name = "ls-${{ github.run_id }}-${{ github.run_attempt }}"
    assert run["env"]["LOCAL_STACK_NAME"] == stop["env"]["LOCAL_STACK_NAME"] == name
    assert jobs["local-stack"]["timeout-minutes"] == 20
    assert "flutter" not in run["env"]["SDK_TOOLS"]
    assert jobs["local-stack"]["env"] == jobs["hard-eng"]["env"]
    assert ci_jobs.runs_whole_check(yaml.safe_load(workflow))
    assert (
        workflow_blocking.workflow_hits(".github/workflows/hard-eng.yml", workflow)
        == []
    )
    assert _checks(config) == ["hard-eng", "local-stack"]
    texts = {".github/workflows/hard-eng.yml": workflow}
    assert local_stack.runs_local_e2e(list(texts), texts)
    (tmp_path / ".github/workflows/hard-eng.yml").write_text(workflow)
    assert ".github/workflows/hard-eng.yml" not in _adapt(tmp_path, config)


def test_no_second_job_beside_one_that_runs_the_stack_or_the_suite(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    config = _project(tmp_path, "supabase/config.toml")
    _write(
        tmp_path,
        ".github/workflows/e2e.yml",
        "jobs:\n  e2e:\n    steps:\n      - run: sh scripts/local-stack.sh e2e\n",
    )
    assert "local-stack" not in _adapt(tmp_path, config).get(
        ".github/workflows/hard-eng.yml", ""
    )
    assert _checks(config) == ["hard-eng"]
    _write(
        tmp_path,
        ".github/workflows/e2e.yml",
        "jobs:\n  e2e:\n    steps:\n      - run: bun run test:e2e\n",
    )
    _write(tmp_path, "package.json", '{"scripts": {"test:e2e": "playwright test"}}\n')
    assert "local-stack" not in _adapt(tmp_path, config).get(
        ".github/workflows/hard-eng.yml", ""
    )
    assert "make it run `sh scripts/local-stack.sh e2e`" in capsys.readouterr().err
    assert _checks(config) == ["hard-eng"]


def test_a_new_workflow_gets_the_job_too(tmp_path: Path) -> None:
    config = _project(tmp_path, "appwrite.config.json")
    _write(tmp_path, "pubspec.yaml", "name: app\n")
    _write(tmp_path, "integration_test/app_test.dart", "void main() {}\n")
    _git(tmp_path, "add", "-A")
    (tmp_path / ".github/workflows/hard-eng.yml").unlink()
    workflow = _adapt(tmp_path, config)[".github/workflows/hard-eng.yml"]
    assert "sh scripts/local-stack.sh e2e" in workflow
    job = yaml.safe_load(workflow)["jobs"]["local-stack"]
    assert job["timeout-minutes"] == 20
    assert job["steps"][-3]["env"]["SDK_TOOLS"].split()[-1] == "flutter@latest"


def test_no_job_runs_a_start_script_that_is_not_there(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    import ci_setup

    config = _project(tmp_path, "supabase/config.toml")
    changes: dict[str, str] = {}
    ci_setup.adapt_ci(tmp_path, SOURCE, config, changes)
    assert "local-stack" not in changes.get(".github/workflows/hard-eng.yml", "")
    assert "scripts/local-stack.sh is missing" in capsys.readouterr().err
    assert _checks(config) == ["hard-eng"]
    _write(tmp_path, "scripts/local-stack.sh", "#!/bin/sh\n")
    ci_setup.adapt_ci(tmp_path, SOURCE, config, changes)
    assert "local-stack.sh e2e" in changes[".github/workflows/hard-eng.yml"]


def test_setup_leaves_the_workflow_alone_without_a_backend(tmp_path: Path) -> None:
    config = _project(tmp_path, None)
    workflow = _adapt(tmp_path, config).get(
        ".github/workflows/hard-eng.yml", WORKFLOW_TEMPLATE.read_text()
    )
    assert "local-stack" not in workflow
    assert _checks(config) == ["hard-eng"]


def test_the_job_runs_only_when_backend_environment_or_app_files_change(
    tmp_path: Path,
) -> None:
    import local_stack_setup

    _project(tmp_path, "supabase/config.toml")
    base = _git(tmp_path, "rev-parse", "HEAD")
    _write(tmp_path, "docs/guide.md", "# Guide\n")
    _write(tmp_path, ".hooks/note.txt", "x\n")
    _git(tmp_path, "add", "-A")
    _git(tmp_path, "commit", "-q", "-m", "docs")
    assert local_stack_setup.needs_stack(tmp_path, base) is False
    for changed in ("environments/local.json", "supabase/config.toml", "src/app.ts"):
        _write(tmp_path, changed, '{"apiUrl": "http://127.0.0.1:2"}\n')
        _git(tmp_path, "add", "-A")
        _git(tmp_path, "commit", "-q", "-m", changed)
        assert local_stack_setup.needs_stack(tmp_path, base) is True
        base = _git(tmp_path, "rev-parse", "HEAD")
    assert local_stack_setup.needs_stack(tmp_path, "0" * 40) is True


PACKAGE = '{"scripts": {"dev": "vite", "test:e2e": "bun test e2e"}}\n'


def _named_by_the_check(root: Path) -> list[str]:
    import env_config

    return [
        hit
        for hit in env_config.env_config_findings(root)
        if hit.startswith("scripts/local-stack.sh")
    ]


def test_setup_writes_a_supabase_start_script_that_the_check_accepts(
    tmp_path: Path,
) -> None:
    import local_stack_setup
    from tool_setup import TOOL_VERSIONS

    _project(tmp_path, "supabase/config.toml")
    _write(tmp_path, "package.json", '{"scripts": {"dev": "vite"}}\n')
    changes: dict[str, str] = {}
    local_stack_setup.plan_local_stack(tmp_path, changes)
    assert changes == {}
    _write(tmp_path, "package.json", PACKAGE)
    local_stack_setup.plan_local_stack(tmp_path, changes)
    script = changes["scripts/local-stack.sh"]
    assert (
        "  APP_ENVIRONMENT_FILE=environments/local.json exec bun run test:e2e\n"
        in script
    )
    assert f"bun x supabase@{TOOL_VERSIONS['supabase']}" in script
    assert "APP_ENVIRONMENT_FILE=environments/local.json exec bun run dev" in script
    assert 'export SUPABASE_PROJECT_ID="$LOCAL_STACK_NAME"' in script
    assert changes[".gitignore"].splitlines()[-2:] == [".local-stack/", "test-results/"]
    _write(tmp_path, "scripts/local-stack.sh", script)
    assert _named_by_the_check(tmp_path) == []
    _write(tmp_path, "scripts/local-stack.sh", "#!/bin/sh\nexit 0\n")
    kept: dict[str, str] = {}
    local_stack_setup.plan_local_stack(tmp_path, kept)
    assert kept == {}


def test_setup_writes_an_appwrite_script_only_beside_a_pinned_compose_file(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    import local_stack_setup

    _project(tmp_path, "appwrite.config.json")
    _write(tmp_path, "pubspec.yaml", "name: app\n")
    _write(tmp_path, "integration_test/app_test.dart", "void main() {}\n")
    changes: dict[str, str] = {}
    local_stack_setup.plan_local_stack(tmp_path, changes)
    assert changes == {}
    assert "appwrite/docker-compose.yml" in capsys.readouterr().err
    _write(
        tmp_path,
        "appwrite/docker-compose.yml",
        "services:\n  appwrite:\n    image: appwrite/appwrite:2.7.5\n",
    )
    _write(
        tmp_path,
        "appwrite/.env.example",
        '_APP_HTTP_PORT="58080"\n_APP_OPENSSL_KEY_V1=local-stack-secret\n',
    )
    local_stack_setup.plan_local_stack(tmp_path, changes)
    script = changes["scripts/local-stack.sh"]
    assert "endpoint=http://localhost:58080/v1" in script
    assert "--config-file .local-stack.appwrite.json" in script
    assert (
        "exec flutter run --dart-define=APP_ENVIRONMENT_FILE=environments/local.json"
        in script
    )
    assert (
        "exec flutter test integration_test --file-reporter=json:test-results/e2e.json -d flutter-tester --dart-define=APP_ENVIRONMENT_FILE=environments/local.json"
        in script
    )
    assert "mkdir -p test-results" not in script
    assert changes[".gitignore"].splitlines()[-3:] == [
        ".local-stack/",
        ".local-stack.appwrite.json",
        "test-results/",
    ]
    _write(tmp_path, "scripts/local-stack.sh", script)
    assert _named_by_the_check(tmp_path) == []


def _appwrite_start_script(root: Path, config: str) -> str:
    """The planned start script of a Flutter project on a local Appwrite stack with this config."""
    import local_stack_setup

    _project(root, "appwrite.config.json")
    _write(root, "appwrite.config.json", config)
    _write(root, "integration_test/app_test.dart", "void main() {}\n")
    _write(root, "pubspec.yaml", "name: app\n")
    _write(
        root,
        "appwrite/docker-compose.yml",
        "services:\n  appwrite:\n    image: appwrite/appwrite:2.7.5\n",
    )
    _write(root, "appwrite/.env.example", '_APP_HTTP_PORT="58080"\n')
    changes: dict[str, str] = {}
    local_stack_setup.plan_local_stack(root, changes)
    return changes["scripts/local-stack.sh"]


def test_the_appwrite_mcp_mode_hands_the_owner_only_key_to_the_pinned_server(
    tmp_path: Path,
) -> None:
    import os
    import stat

    from local_stack_setup import local_appwrite_server
    from tool_setup import TOOL_VERSIONS

    script = _appwrite_start_script(tmp_path, '{"projectId": "zzlocal"}\n')
    assert (
        "(umask 077 && printf '%s\\n' \"$key\" > .local-stack/appwrite-key)" in script
    )
    _write(tmp_path, "scripts/local-stack.sh", script)
    assert local_appwrite_server(tmp_path) == {
        "command": "sh",
        "args": ["scripts/local-stack.sh", "mcp"],
    }
    fake = tmp_path / "bin/uvx"
    _write(
        tmp_path,
        "bin/uvx",
        '#!/bin/sh\nprintf \'%s %s %s %s\\n\' "$1" "$APPWRITE_ENDPOINT" "$APPWRITE_PROJECT_ID" "$APPWRITE_API_KEY"\n',
    )
    fake.chmod(fake.stat().st_mode | stat.S_IXUSR)
    environment = {**os.environ, "PATH": f"{fake.parent}:{os.environ['PATH']}"}

    def mcp() -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            ["sh", "scripts/local-stack.sh", "mcp"],
            cwd=tmp_path,
            env=environment,
            capture_output=True,
            text=True,
            check=False,
        )

    missing = mcp()
    assert (missing.returncode, missing.stdout) == (1, "")
    assert "Start the local stack first" in missing.stderr
    (tmp_path / ".local-stack/appwrite-key").write_text("zzlocalkey\n")
    served = mcp()
    assert served.returncode == 0, served.stderr
    pin = TOOL_VERSIONS["mcp-server-appwrite"]
    assert served.stdout == (
        f"mcp-server-appwrite@{pin} http://localhost:58080/v1 zzlocal zzlocalkey\n"
    )


FAKE_APPWRITE_TOOLS = {
    "docker": "#!/bin/sh\nexit 0\n",
    "curl": '#!/bin/sh\necho \'{"secret":"zzkey"}\'\n',
    "openssl": "#!/bin/sh\necho 0123\n",
    "flutter": "#!/bin/sh\nexit 0\n",
    "bun": (
        "#!/bin/sh\n"
        'case "$*" in *" client "*) ;; *) exit 0 ;; esac\n'
        "target=appwrite.config.json\n"
        'for a; do [ "$prev" != --config-file ] || target=$a; prev=$a; done\n'
        '[ -f "$target" ] || exit 0\n'
        "python3 -c 'import json, sys; p = sys.argv[1]; "
        'json.dump(json.load(open(p)), open(p, "w"), indent=4)\' "$target"\n'
    ),
}


@pytest.mark.parametrize(
    "original", ['{\n  "projectId": "zzlocal"\n}\n', '{\n    "projectId": "zzlocal"\n}']
)
def test_the_appwrite_start_script_keeps_the_tracked_config_bytes(
    tmp_path: Path, original: str
) -> None:
    import os
    import stat

    _write(
        tmp_path, "scripts/local-stack.sh", _appwrite_start_script(tmp_path, original)
    )
    for name, text in FAKE_APPWRITE_TOOLS.items():
        tool = tmp_path / "bin" / name
        _write(tmp_path, f"bin/{name}", text)
        tool.chmod(tool.stat().st_mode | stat.S_IXUSR)
    before = (tmp_path / "appwrite.config.json").read_bytes()
    started = subprocess.run(
        ["sh", "scripts/local-stack.sh"],
        cwd=tmp_path,
        env={**os.environ, "PATH": f"{tmp_path / 'bin'}:{os.environ['PATH']}"},
        capture_output=True,
        text=True,
        check=False,
    )
    assert started.returncode == 0, started.stderr
    assert (tmp_path / "appwrite.config.json").read_bytes() == before
    copy = json.loads((tmp_path / ".local-stack.appwrite.json").read_text())
    assert copy["endpoint"] == "http://localhost:58080/v1"


def test_the_write_command_adds_the_script_and_job_in_this_checkout(
    tmp_path: Path,
) -> None:
    import env_config
    import local_stack_setup

    _project(tmp_path, "supabase/config.toml")
    _write(tmp_path, "package.json", PACKAGE)
    _write(tmp_path, "README.md", "# App\n\nRun `sh scripts/local-stack.sh`.\n")
    _write(tmp_path, ".gitignore", ".env.local\n.env.*.local\n")
    assert local_stack_setup.write_command(tmp_path) == 0
    assert env_config.env_config_findings(tmp_path) == []
    gates = json.loads((tmp_path / "hard-eng.gates.json").read_text())
    assert gates["shipping"]["checks"] == ["hard-eng", "local-stack"]


def test_installing_hard_eng_plans_the_start_script_and_the_job(
    installer: ModuleType, tmp_path: Path
) -> None:
    _project(tmp_path, "supabase/config.toml")
    _write(tmp_path, "package.json", PACKAGE)
    _write(tmp_path, "bun.lock", '{"lockfileVersion": 1}\n')
    changes = installer.plan_install(tmp_path.resolve())[0]
    assert "supabase start" in changes["scripts/local-stack.sh"]
    assert "sh scripts/local-stack.sh e2e" in changes[".github/workflows/hard-eng.yml"]


def test_a_playwright_suite_installs_its_browsers_first_and_caches_them(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    import local_stack_setup

    config = _project(tmp_path, "supabase/config.toml")
    _write(tmp_path, "package.json", PACKAGE)
    _git(tmp_path, "add", "-A")
    assert "playwright install" not in str(local_stack_setup.e2e_line(tmp_path)[0])
    assert (
        "playwright" not in _adapt(tmp_path, config)[".github/workflows/hard-eng.yml"]
    )
    _write(
        tmp_path,
        "package.json",
        '{"scripts": {"test:e2e": "playwright test"}, "devDependencies": {"@playwright/test": "1.57.0"}}\n',
    )
    _write(
        tmp_path,
        "bun.lock",
        '{"packages": {"@playwright/test": ["@playwright/test@1.57.0", "", {}]}}\n',
    )
    assert local_stack_setup.e2e_line(tmp_path) == (
        (
            "bun install --frozen-lockfile\n"
            "  bun x playwright install ${CI:+--with-deps}\n"
            "  APP_ENVIRONMENT_FILE=environments/local.json exec bun run test:e2e"
            " --trace=retain-on-failure --output=test-results"
        ),
        "",
    )
    workflow = _adapt(tmp_path, config)[".github/workflows/hard-eng.yml"]
    import ci_cache
    import workflow_blocking

    assert (
        workflow_blocking.workflow_hits(".github/workflows/hard-eng.yml", workflow)
        == []
    )
    assert (
        ci_cache.browser_cache_messages(".github/workflows/hard-eng.yml", workflow)
        == []
    )
    _git(tmp_path, "add", "-A")
    local_stack_setup.changed_command(tmp_path, "0" * 40)
    assert capsys.readouterr().out.splitlines()[-1] == "playwright=1.57.0"
    cache = yaml.safe_load(workflow)["jobs"]["local-stack"]["steps"][-4]
    assert cache["uses"].startswith(
        "actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9"
    )
    assert cache["with"] == {
        "path": "${{ env.PLAYWRIGHT_BROWSERS_PATH }}",
        "key": "playwright-${{ runner.os }}-${{ steps.changed.outputs.playwright }}",
    }


def test_nested_and_flutter_drive_suites_get_their_own_lines(tmp_path: Path) -> None:
    import local_stack_setup

    _git(tmp_path, "init", "-q")
    _write(tmp_path, "web/package.json", '{"scripts": {"test:e2e": "x", "dev": "y"}}')
    _git(tmp_path, "add", "-A")
    assert local_stack_setup.e2e_line(tmp_path) == (
        (
            'file="$PWD/environments/local.json"\n  cd web\n  bun install --frozen-lockfile\n'
            '  APP_ENVIRONMENT_FILE="$file" exec bun run test:e2e'
        ),
        "",
    )
    (tmp_path / "web/package.json").unlink()
    _write(tmp_path, "pubspec.yaml", "name: app\n")
    _write(tmp_path, "test_driver/smoke.dart", "")
    _write(tmp_path, "test_driver/smoke_test.dart", "")
    _git(tmp_path, "add", "-A")
    assert local_stack_setup.e2e_line(tmp_path) == (
        (
            "flutter drive --driver=test_driver/smoke_test.dart --target=test_driver/smoke.dart "
            "-d flutter-tester --dart-define=APP_ENVIRONMENT_FILE=environments/local.json\n  exit 0"
        ),
        "",
    )
    (tmp_path / "test_driver/smoke.dart").unlink()
    _git(tmp_path, "add", "-A")
    assert (
        "move the tests to integration_test/" in local_stack_setup.e2e_line(tmp_path)[1]
    )


def test_a_flutter_suite_in_a_folder_quotes_the_settings_path_for_the_shell_check(
    tmp_path: Path,
) -> None:
    import local_stack_setup

    _git(tmp_path, "init", "-q")
    _write(tmp_path, "app/pubspec.yaml", "name: app\n")
    _write(tmp_path, "app/integration_test/smoke_test.dart", "")
    _git(tmp_path, "add", "-A")
    line = local_stack_setup.e2e_line(tmp_path)[0]
    assert line is not None
    assert line.endswith('--dart-define=APP_ENVIRONMENT_FILE="$file"')
    _git(tmp_path, "rm", "-rqf", "app/integration_test")
    _write(tmp_path, "app/test_driver/smoke.dart", "")
    _write(tmp_path, "app/test_driver/smoke_test.dart", "")
    _git(tmp_path, "add", "-A")
    line = local_stack_setup.e2e_line(tmp_path)[0]
    assert line is not None
    assert '--dart-define=APP_ENVIRONMENT_FILE="$file"\n  exit 0' in line


def test_the_layout_module_loads_no_local_stack_owner() -> None:
    import ast

    import local_stack_layout

    tree = ast.parse(Path(local_stack_layout.__file__).read_text())
    loaded = {
        alias.name
        for node in ast.walk(tree)
        if isinstance(node, ast.Import)
        for alias in node.names
    } | {node.module for node in ast.walk(tree) if isinstance(node, ast.ImportFrom)}
    assert not loaded & {"local_stack", "local_stack_setup", "mcp_setup"}


SUITES = {
    "flutter-folder": {
        "app/pubspec.yaml": "name: app\n",
        "app/integration_test/a_test.dart": "",
    },
    "flutter-root": {"pubspec.yaml": "name: app\n", "integration_test/a_test.dart": ""},
    "drive-folder": {
        "app/pubspec.yaml": "name: app\n",
        "app/test_driver/a.dart": "",
        "app/test_driver/a_test.dart": "",
    },
    "drive-root": {
        "pubspec.yaml": "name: app\n",
        "test_driver/a.dart": "",
        "test_driver/a_test.dart": "",
    },
    "bun-folder": {
        "web/package.json": '{"scripts": {"dev": "vite", "test:e2e": "playwright test"},'
        ' "devDependencies": {"@playwright/test": "1"}}'
    },
    "bun-root": {
        "package.json": '{"scripts": {"dev": "vite", "test:e2e": "playwright test"},'
        ' "devDependencies": {"@playwright/test": "1"}}'
    },
    "bun-folder-python-serve": {
        "web/package.json": '{"scripts": {"test:e2e": "bun test e2e"}}',
        "pyproject.toml": '[project]\nname = "app"\n',
        "main.py": "print('app')\n",
    },
}
BACKENDS = {
    "Supabase": {"supabase/config.toml": 'project_id = "app"\n'},
    "Appwrite": {
        "appwrite.config.json": '{"projectId": "app"}\n',
        "appwrite/docker-compose.yml": "services:\n  appwrite:\n    image: appwrite/appwrite:2.7.5\n",
        "appwrite/.env.example": '_APP_HTTP_PORT="58080"\n',
    },
}


@pytest.fixture(scope="module")
def pinned_shellcheck() -> Iterator[str]:
    from tool_setup import TOOL_VERSIONS, package_spec, provision_batch

    with pytest.MonkeyPatch.context() as patch:
        patch.setenv("PATH", os.environ["PATH"])
        provision_batch([package_spec("shellcheck")], 900, offline=True)
        version = subprocess.run(
            ["shellcheck", "--version"], capture_output=True, text=True, check=True
        ).stdout
        assert f"version: {TOOL_VERSIONS['shellcheck']}" in version
        yield os.environ["PATH"]


@pytest.mark.parametrize("backend", sorted(BACKENDS))
@pytest.mark.parametrize("suite", sorted(SUITES))
def test_every_start_script_form_passes_the_shellcheck_the_gate_runs(
    installer: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    pinned_shellcheck: str,
    backend: str,
    suite: str,
) -> None:
    import gate_runner
    import local_stack_setup
    from local_stack_layout import SCRIPT

    _git(tmp_path, "init", "-q")
    files = {"environments/local.json": "{}\n", **BACKENDS[backend], **SUITES[suite]}
    for name, text in files.items():
        _write(tmp_path, name, text)
    _git(tmp_path, "add", "-A")
    text, reason = local_stack_setup.start_script(tmp_path, [backend])
    assert text is not None, reason
    _write(tmp_path, SCRIPT, text)
    config: GateConfig = {"packages": [], "shared": []}
    installer.configure_shellcheck(tmp_path, config)
    group = {"path": ".", "language": "shared", "checks": config["shared"]}
    (gate,) = config["shared"]
    monkeypatch.setattr(gate_runner, "ROOT", tmp_path)
    command = gate_runner.prepare_command(group, gate, 60.0, [group])
    assert SCRIPT in command
    monkeypatch.setenv("PATH", pinned_shellcheck)
    ran = subprocess.run(
        command, cwd=tmp_path, capture_output=True, text=True, check=False
    )
    assert ran.returncode == 0, ran.stdout + ran.stderr


def test_a_planned_script_joins_the_listed_shell_check_and_a_custom_one_owns_its_inputs(
    installer: ModuleType, tmp_path: Path
) -> None:
    _git(tmp_path, "init", "-q")
    _write(tmp_path, "own.sh", "echo own\n")
    planned = {
        "scripts/local-stack.sh": "#!/bin/sh\n",
        "scripts/start": "#!/usr/bin/env bash\n",
        "notes": "plain text\n",
        "README.md": "# App\n",
    }
    listed = {"name": "shellcheck", "role": "shell", "command": ["shellcheck", "--"]}
    config: GateConfig = {"packages": [], "shared": [listed]}
    for _ in range(2):
        installer.configure_shellcheck(tmp_path, config, (), planned)
    assert listed["command"] == [
        "shellcheck",
        "--",
        "own.sh",
        "scripts/local-stack.sh",
        "scripts/start",
    ]
    custom = {"name": "shell", "role": "shell", "command": ["custom"]}
    config = {"packages": [], "shared": [custom]}
    installer.configure_shellcheck(tmp_path, config, (), planned)
    assert custom["command"] == ["custom"]


def test_the_local_mcp_servers_count_the_start_script_that_setup_writes(
    tmp_path: Path,
) -> None:
    from local_stack_layout import SCRIPT
    from local_stack_setup import local_appwrite_server
    from supabase_setup import local_supabase_server

    appwrite = tmp_path / "appwrite"
    appwrite.mkdir()
    _appwrite_start_script(appwrite, '{"projectId": "zzlocal"}\n')
    assert not (appwrite / SCRIPT).exists()
    assert local_appwrite_server(appwrite) == {"command": "sh", "args": [SCRIPT, "mcp"]}
    supabase = tmp_path / "supabase"
    supabase.mkdir()
    _project(supabase, "supabase/config.toml")
    _write(supabase, "package.json", PACKAGE)
    _write(
        supabase,
        "environments/local.json",
        '{"supabase": {"url": "http://127.0.0.1:54321"}}',
    )
    assert local_supabase_server(supabase) == {"url": "http://127.0.0.1:54321/mcp"}
    _write(supabase, "package.json", "{}\n")
    assert local_supabase_server(supabase) is None


def _gitlab_project(root: Path, backend: str | None, shards: int = 0) -> GateConfig:
    config = _project(root, backend)
    if shards:
        config["shared"] = [
            {"name": "tests", "role": "tests", "command": ["pytest"], "shards": shards}
        ]
    (root / ".github/workflows/hard-eng.yml").unlink()
    _git(root, "remote", "add", "origin", "https://gitlab.com/team/app.git")
    _git(root, "add", "-A")
    _git(root, "commit", "-q", "-m", "gitlab")
    return config


def _gitlab_setup(root: Path, config: GateConfig) -> dict[str, str]:
    import ci_setup

    changes: dict[str, str] = {"scripts/local-stack.sh": "#!/bin/sh\n"}
    ci_setup.configure_github_ci(root, SOURCE, config, changes)
    return changes


@pytest.mark.parametrize("shards", [0, 3])
def test_a_managed_gitlab_file_gets_the_job_and_keeps_it_on_the_next_run(
    tmp_path: Path, shards: int
) -> None:
    import gitlab_ci
    import local_stack

    config = _gitlab_project(tmp_path, "supabase/config.toml", shards)
    pipeline = _gitlab_setup(tmp_path, config)[".gitlab-ci.yml"]
    job = yaml.safe_load(pipeline)["local-stack"]
    (script,) = job["script"]
    assert script.splitlines()[-1].endswith(" -- sh scripts/local-stack.sh e2e")
    assert "local-stack changed --base" in script
    (stop,) = job["after_script"]
    assert stop.splitlines()[-1].endswith(" -- sh scripts/local-stack.sh stop")
    assert job["variables"]["LOCAL_STACK_NAME"] == "ls-$CI_PIPELINE_ID-$CI_JOB_ID"
    assert job["timeout"] == "20m"
    assert job["stage"] == "verify"
    assert "rules" not in job
    assert "allow_failure" not in job
    assert gitlab_ci.gitlab_workflow_hits(".gitlab-ci.yml", pipeline) == []
    assert _checks(config) == ["hard-eng", "local-stack"]
    texts = {".gitlab-ci.yml": pipeline}
    assert local_stack.runs_local_e2e(list(texts), texts)
    assert local_stack.runs_local_e2e(list(texts), texts, local_stack.CI_STOP)
    (tmp_path / ".gitlab-ci.yml").write_text(pipeline)
    assert ".gitlab-ci.yml" not in _gitlab_setup(tmp_path, config)
    assert _checks(config) == ["hard-eng", "local-stack"]


def test_a_project_gitlab_file_stays_and_a_managed_one_needs_a_backend_and_script(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    import ci_setup

    own = tmp_path / "own"
    own.mkdir()
    config = _gitlab_project(own, "supabase/config.toml")
    _write(own, ".gitlab-ci.yml", "build:\n  script: [echo ok]\n")
    assert ".gitlab-ci.yml" not in _gitlab_setup(own, config)
    assert _checks(config) == ["hard-eng"]
    plain = tmp_path / "plain"
    plain.mkdir()
    config = _gitlab_project(plain, None)
    assert "local-stack" not in _gitlab_setup(plain, config)[".gitlab-ci.yml"]
    assert _checks(config) == ["hard-eng"]
    missing = tmp_path / "missing"
    missing.mkdir()
    config = _gitlab_project(missing, "supabase/config.toml")
    changes: dict[str, str] = {}
    ci_setup.configure_github_ci(missing, SOURCE, config, changes)
    assert "local-stack" not in changes[".gitlab-ci.yml"]
    assert "scripts/local-stack.sh not written" in capsys.readouterr().err


def test_the_write_command_adds_the_job_to_a_managed_gitlab_file(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    import env_config
    import gitlab_ci
    import local_stack_setup

    config = _gitlab_project(tmp_path, "supabase/config.toml")
    _write(tmp_path, "package.json", PACKAGE)
    _write(tmp_path, "README.md", "# App\n\nRun `sh scripts/local-stack.sh`.\n")
    _write(tmp_path, ".gitignore", ".env.local\n.env.*.local\n")
    managed: dict[str, str] = {}
    gitlab_ci.configure_gitlab_ci(tmp_path, config, managed)
    _write(tmp_path, ".gitlab-ci.yml", managed[".gitlab-ci.yml"])
    assert local_stack_setup.write_command(tmp_path) == 0
    said = capsys.readouterr().out
    assert "Local stack: wrote .gitlab-ci.yml." in said
    assert "only the GitHub workflow" not in said
    (conflict,) = env_config.env_config_findings(tmp_path)
    assert "is the GitLab job that Hard Eng writes" in conflict
    gates = json.loads((tmp_path / "hard-eng.gates.json").read_text())
    assert gates["shipping"]["checks"] == ["hard-eng", "local-stack"]
    _write(tmp_path, ".gitlab-ci.yml", "build:\n  script: [echo ok]\n")
    assert local_stack_setup.write_command(tmp_path) == 0
    assert "add a CI job that runs `sh scripts/local-stack.sh e2e`" in (
        capsys.readouterr().out
    )


@pytest.mark.parametrize(
    "pin", ['"aqua:supabase/cli" = "3.0.1"', 'supabase = { version = "3.0.1" }']
)
def test_a_new_start_script_runs_the_mise_pin_of_the_backend_cli(
    tmp_path: Path, pin: str
) -> None:
    import local_stack_setup
    from local_stack_layout import SCRIPT
    from tool_setup import TOOL_VERSIONS

    _project(tmp_path, "supabase/config.toml")
    _write(tmp_path, "package.json", PACKAGE)
    plain: dict[str, str] = {}
    local_stack_setup.plan_local_stack(tmp_path, plain)
    assert f"bun x supabase@{TOOL_VERSIONS['supabase']} " in plain[SCRIPT]
    _write(tmp_path, "mise.toml", f"[tools]\n{pin}\n")
    pinned: dict[str, str] = {}
    local_stack_setup.plan_local_stack(tmp_path, pinned)
    assert pinned[SCRIPT] == plain[SCRIPT].replace(
        f"supabase@{TOOL_VERSIONS['supabase']} ", "supabase@3.0.1 "
    )
    appwrite = tmp_path / "appwrite-project"
    appwrite.mkdir()
    script = _appwrite_start_script(appwrite, '{"projectId": "zzlocal"}\n')
    assert f"bun x appwrite-cli@{TOOL_VERSIONS['appwrite-cli']} " in script
    _write(appwrite, "mise.toml", '[tools]\n"npm:appwrite-cli" = "20.0.1"\n')
    text, _ = local_stack_setup.start_script(appwrite, ["Appwrite"])
    assert text == script.replace(
        f"appwrite-cli@{TOOL_VERSIONS['appwrite-cli']} ", "appwrite-cli@20.0.1 "
    )


def test_setup_moves_only_the_generated_cli_pin_of_an_existing_script(
    tmp_path: Path,
) -> None:
    import local_stack_setup
    from local_stack_layout import SCRIPT
    from tool_setup import TOOL_VERSIONS

    _project(tmp_path, "supabase/config.toml")
    _write(tmp_path, "package.json", PACKAGE)
    planned: dict[str, str] = {}
    local_stack_setup.plan_local_stack(tmp_path, planned)
    script = planned[SCRIPT]
    current = f"bun x supabase@{TOOL_VERSIONS['supabase']} "

    def plan() -> dict[str, str]:
        changes: dict[str, str] = {}
        local_stack_setup.plan_local_stack(tmp_path, changes)
        return changes

    _write(tmp_path, SCRIPT, script)
    assert plan() == {}
    _write(tmp_path, "mise.toml", '[tools]\n"aqua:supabase/cli" = "3.0.1"\n')
    moved = script.replace(current, "bun x supabase@3.0.1 ")
    assert plan() == {SCRIPT: moved}
    _write(tmp_path, SCRIPT, moved)
    assert plan() == {}
    (tmp_path / "mise.toml").unlink()
    assert plan() == {SCRIPT: script}
    for custom in (
        "#!/bin/sh\nsupabase start\n",
        "#!/bin/sh\nnpx supabase@3.0.1 start\n",
    ):
        _write(tmp_path, SCRIPT, custom)
        assert plan() == {}


def test_setup_moves_the_generated_mcp_server_pin_of_an_existing_appwrite_script(
    tmp_path: Path,
) -> None:
    import local_stack_setup
    from local_stack_layout import SCRIPT
    from tool_setup import TOOL_VERSIONS

    script = _appwrite_start_script(tmp_path, '{"projectId": "zzlocal"}\n')
    current = f"exec uvx mcp-server-appwrite@{TOOL_VERSIONS['mcp-server-appwrite']}\n"
    assert current in script
    _write(
        tmp_path,
        SCRIPT,
        script.replace(current, "exec uvx mcp-server-appwrite@1.0.0\n"),
    )
    changes: dict[str, str] = {}
    local_stack_setup.plan_local_stack(tmp_path, changes)
    assert changes == {SCRIPT: script}
    custom = script.replace(
        script[script.index("  APPWRITE_ENDPOINT=") : script.index(current)],
        "  . ./mcp.env && ",
    ).replace(current, "exec uvx mcp-server-appwrite@1.0.0\n")
    _write(tmp_path, SCRIPT, custom)
    changes = {}
    local_stack_setup.plan_local_stack(tmp_path, changes)
    assert changes == {}
    tabbed = script.replace("  APPWRITE_ENDPOINT=", "\tAPPWRITE_ENDPOINT=")
    _write(
        tmp_path,
        SCRIPT,
        tabbed.replace(current, "exec uvx mcp-server-appwrite@1.0.0\n"),
    )
    changes = {}
    local_stack_setup.plan_local_stack(tmp_path, changes)
    assert changes == {SCRIPT: tabbed}


def test_a_managed_gitlab_file_drops_the_required_check_with_its_job(
    tmp_path: Path,
) -> None:
    config = _gitlab_project(tmp_path, "supabase/config.toml")
    (tmp_path / ".gitlab-ci.yml").write_text(
        _gitlab_setup(tmp_path, config)[".gitlab-ci.yml"]
    )
    assert _checks(config) == ["hard-eng", "local-stack"]
    _git(tmp_path, "rm", "-q", "supabase/config.toml")
    assert "local-stack:" not in _gitlab_setup(tmp_path, config)[".gitlab-ci.yml"]
    assert _checks(config) == ["hard-eng"]


def test_the_gitlab_job_skips_a_proven_tree_and_stops_any_stack_it_started(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ci_setup

    def tools(_root: Path, _config: GateConfig) -> list[str]:
        return ["uv@0.9.0", "python@3.12", "bun@1.1.0"]

    monkeypatch.setattr(ci_setup, "workflow_tools", tools)
    config = _gitlab_project(tmp_path, "supabase/config.toml")
    pipeline = _gitlab_setup(tmp_path, config)[".gitlab-ci.yml"]
    job = yaml.safe_load(pipeline)["local-stack"]
    assert job["variables"]["LOCAL_STACK_TOOLS"] == "uv@0.9.0 python@3.12 bun@1.1.0"
    (script,) = job["script"]
    (stop,) = job["after_script"]
    lines = script.splitlines()
    proven = next(i for i, line in enumerate(lines) if "hard-eng.py impact" in line)
    changed = next(i for i, line in enumerate(lines) if "local-stack changed" in line)
    assert proven < changed
    assert ".local-stack/name" not in stop
    started = next(line for line in lines if line.startswith("touch "))
    assert started.endswith("$CI_JOB_ID")
    assert f"[ -f {started.split()[1]} ] || exit 0" in stop.splitlines()


@pytest.mark.parametrize(
    ("backend", "pin"),
    [
        ("Supabase", "supabase = '3.0.1'"),
        ("Supabase", "'aqua:supabase/cli' = { version = '3.0.1' }"),
        ("Appwrite", "'npm:appwrite-cli' = '3.0.1'"),
    ],
)
def test_the_cli_pin_reads_toml_literal_strings(
    tmp_path: Path, backend: str, pin: str
) -> None:
    import local_stack_setup

    _write(tmp_path, "mise.toml", f"[tools]\n{pin}\n")
    assert local_stack_setup.cli_version(tmp_path, backend) == "3.0.1"


@pytest.mark.parametrize(
    "call",
    [
        "bun x appwrite-cli@28.19.0 push all --force",
        'appwrite_cli() { bun x appwrite-cli@28.19.0 "$@"; }',
        'appwrite() { bun x appwrite-cli@28.19.0 "$@"; }',
    ],
)
def test_setup_keeps_a_direct_cli_call_in_a_custom_script(
    tmp_path: Path, call: str
) -> None:
    import local_stack_setup
    from local_stack_layout import SCRIPT

    _project(tmp_path, "appwrite.config.json")
    _write(tmp_path, "mise.toml", '[tools]\n"npm:appwrite-cli" = "20.0.1"\n')
    _write(tmp_path, SCRIPT, f"#!/bin/sh\n{call}\n")
    changes: dict[str, str] = {}
    local_stack_setup.plan_local_stack(tmp_path, changes)
    assert changes == {}
