"""Tests for caching MISE_DATA_DIR/installs across workflows, migrations, impact, and tool_setup (#1259)."""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from pathlib import Path

import ci_jobs
import pytest
import tool_setup
import workflow_blocking
import yaml
from ci_setup import configure_ci
from conftest import SOURCE, WORKFLOW_TEMPLATE, commit, init
from test_shard_workflow import generated, installed, rewritten, suite_config
from tool_setup import TOOL_VERSIONS

UV = TOOL_VERSIONS["uv"]
BIOME = TOOL_VERSIONS["biome"]
GITLEAKS = TOOL_VERSIONS["gitleaks"]


def _step_by_name(job: dict[str, object], name: str) -> dict[str, object]:
    steps = job["steps"]
    assert isinstance(steps, list)
    return next(
        step for step in steps if isinstance(step, dict) and step.get("name") == name
    )


def _run_with_stub_bun(
    script: str, env: dict[str, str], *, fail_install: bool = False
) -> subprocess.CompletedProcess[str]:
    fail = (
        'if [ "$4" = install ] || [ "$5" = install ]; then exit 23; fi\n'
        if fail_install
        else ""
    )
    stub = f'bun() {{\n  printf "%s\\n" "$*"\n  {fail}}}\n'
    return subprocess.run(
        ["bash", "-e", "-c", stub + script],
        env={"PATH": os.environ["PATH"], **env},
        text=True,
        capture_output=True,
        check=False,
    )


def _assert_job_caches_mise(
    job_name: str,
    job: dict[str, object],
    *,
    expects_seed: bool,
    expects_native: bool,
) -> None:
    cache = _step_by_name(job, "Cache mise tool installs")
    assert cache["id"] == "mise-cache", job_name
    assert str(cache["uses"]).startswith("actions/cache@"), job_name
    params = cache["with"]
    assert isinstance(params, dict)
    assert params["path"] == "${{ env.MISE_DATA_DIR }}/installs", job_name
    key = str(params["key"])
    assert "runner.os" in key and "runner.arch" in key, job_name
    assert "env.MISE_PACKAGE" in key, job_name
    assert (
        "env.MISE_TOOLS" in key
        if job_name.startswith("canary")
        else "steps.impact.outputs.tools" in key and "env.EXTRA_SDK_TOOLS" in key
    ), job_name
    job_env = job["env"]
    assert isinstance(job_env, dict)
    assert job_env["MISE_FETCH_REMOTE_VERSIONS_CACHE"] == "0s", job_name
    assert job_env["MISE_USE_VERSIONS_HOST"] == "false", job_name
    assert job_env["MISE_PREFER_OFFLINE"] == "false", job_name
    steps = job["steps"]
    assert isinstance(steps, list)
    step_names = [s.get("name") for s in steps if isinstance(s, dict)]
    assert (
        "Seed mise tool installs on the base branch" in step_names
    ) == expects_seed, job_name
    assert ("Cache native check tools" in step_names) == expects_native, job_name
    if expects_native:
        native = _step_by_name(job, "Cache native check tools")
        native_with = native["with"]
        assert isinstance(native_with, dict)
        assert (
            native_with["path"]
            == "${{ runner.temp }}/hard-eng-tools/native/mise/data/installs"
        ), job_name
        native_key = str(native_with["key"])
        assert "runner.os" in native_key and "runner.arch" in native_key, job_name
        assert (
            "matrix.target" in native_key
            and "'.agents/skills/he/templates/hard-eng.*.json'" in native_key
            and "'.agents/starters/**'" in native_key
            and "'.hooks/*_setup.py'" in native_key
            if job_name.startswith("canary")
            else "steps.impact.outputs.native_tools" in native_key
        ), job_name
    if job_name == "own/tests":
        bun_step = next(
            s
            for s in steps
            if isinstance(s, dict)
            and str(s.get("uses", "")).startswith("oven-sh/setup-bun@")
        )
        assert bun_step["if"] == "steps.impact.outputs.proven != 'true'"


def _assert_step_skips_install_on_hit(
    step: dict[str, object], extra_env: dict[str, str], *, drop_git_config: bool = False
) -> None:
    step_env = step["env"]
    assert isinstance(step_env, dict)
    assert step_env["MISE_CACHE_HIT"] == "${{ steps.mise-cache.outputs.cache-hit }}"
    script = str(step["run"])
    if drop_git_config:
        script = "\n".join(
            line
            for line in script.splitlines()
            if not line.strip().startswith("git config")
        )
    warm = _run_with_stub_bun(script, {**extra_env, "MISE_CACHE_HIT": "true"})
    assert warm.returncode == 0, warm.stderr
    assert len(warm.stdout.splitlines()) == 1
    assert " exec " in warm.stdout and " install " not in warm.stdout
    cold = _run_with_stub_bun(script, {**extra_env, "MISE_CACHE_HIT": ""})
    assert cold.returncode == 0, cold.stderr
    assert len(cold.stdout.splitlines()) == 2
    assert " install " in cold.stdout.splitlines()[0]
    assert " exec " in cold.stdout.splitlines()[1]
    broken = _run_with_stub_bun(
        script, {**extra_env, "MISE_CACHE_HIT": ""}, fail_install=True
    )
    assert broken.returncode == 23
    assert " exec " not in broken.stdout


def test_workflows_cache_mise_installs_and_skip_install_on_hit() -> None:
    template_text = WORKFLOW_TEMPLATE.read_text()
    own_text = (SOURCE / ".github/workflows/hard-eng.yml").read_text()
    canary_text = (SOURCE / ".github/workflows/canary.yml").read_text()

    assert workflow_blocking.workflow_hits(".github/hard-eng.yml", template_text) == []
    assert (
        workflow_blocking.workflow_hits(".github/workflows/hard-eng.yml", own_text)
        == []
    )

    template_job = yaml.safe_load(template_text)["jobs"]["hard-eng"]
    own_jobs = yaml.safe_load(own_text)["jobs"]
    canary_job = yaml.safe_load(canary_text)["jobs"]["new-project"]

    for job_name, job, expects_seed, expects_native in (
        ("template/hard-eng", template_job, True, True),
        ("own/checks", own_jobs["checks"], True, True),
        ("own/tests", own_jobs["tests"], False, False),
        ("canary/new-project", canary_job, False, True),
    ):
        _assert_job_caches_mise(
            job_name, job, expects_seed=expects_seed, expects_native=expects_native
        )

    forged_literal = template_text.replace(
        "MISE_CACHE_HIT: ${{ steps.mise-cache.outputs.cache-hit }}",
        'MISE_CACHE_HIT: "true"',
    )
    assert workflow_blocking.workflow_hits(".github/hard-eng.yml", forged_literal)
    forged_job_env = template_text.replace(
        "MISE_CACHE_HIT: ${{ steps.mise-cache.outputs.cache-hit }}\n",
        "",
    ).replace(
        '      EXTRA_SDK_TOOLS: ""\n',
        '      EXTRA_SDK_TOOLS: ""\n      MISE_CACHE_HIT: "true"\n',
        1,
    )
    assert workflow_blocking.workflow_hits(".github/hard-eng.yml", forged_job_env)

    for step_name, extra_env in (
        (
            "Run required checks",
            {
                "SDK_TOOLS": f"uv@{UV} python@3.12",
                "EXTRA_SDK_TOOLS": "",
                "MISE_PACKAGE": "pkg",
                "BASE_SHA": "abc",
            },
        ),
        (
            "Run the secret scan for docs-only changes",
            {"MISE_PACKAGE": "pkg", "BASE_SHA": "abc"},
        ),
    ):
        _assert_step_skips_install_on_hit(
            _step_by_name(template_job, step_name), extra_env
        )

    dirs_run = str(_step_by_name(canary_job, "Set tool directories")["run"])
    assert (
        "MISE_DATA_DIR=${MISE_DATA_DIR:-$RUNNER_TEMP/hard-eng-tools/mise/data}"
        in dirs_run
    )
    assert "MISE_PACKAGE=" in dirs_run and "MISE_TOOLS=" in dirs_run
    _assert_step_skips_install_on_hit(
        _step_by_name(canary_job, "Set up and check the new project"),
        {
            "MISE_PACKAGE": "pkg",
            "MISE_TOOLS": f"uv@{UV} python@3.12",
            "TARGET": "greenfield-python",
        },
        drop_git_config=True,
    )


def _strip_mise_cache(workflow: str) -> str:
    """Turn a current workflow back into its pre-#1259 form without mise install caching."""
    for heading in (
        "      - name: Cache mise tool installs\n",
        "      - name: Cache native check tools\n",
        "      - name: Seed mise tool installs on the base branch\n",
    ):
        while (start := workflow.find(heading)) >= 0:
            after = workflow.find("\n      - ", start + len(heading))
            end = len(workflow) if after < 0 else after + 1
            workflow = workflow[:start] + workflow[end:]
    workflow = re.sub(
        r"(?m)^(      - uses: oven-sh/setup-bun@[^\n]*\n)        if: [^\n]*\n",
        r"\1        if: steps.impact.outputs.proven != 'true'\n",
        workflow,
    )
    workflow = workflow.replace(
        "          MISE_CACHE_HIT: ${{ steps.mise-cache.outputs.cache-hit }}\n", ""
    )
    workflow = re.sub(
        r"(?m)^          HARD_ENG_NATIVE_DATA_DIR: [^\n]*\n", "", workflow
    )
    workflow = re.sub(
        r'\{ \[ "\$MISE_CACHE_HIT" = true \] \|\| ([^;\n]+); \} &&',
        r"\1 &&",
        workflow,
    )
    return workflow


@pytest.mark.parametrize("shards", [None, 3])
def test_installed_workflow_gains_mise_cache_migration_idempotently(
    tmp_path: Path, shards: int | None
) -> None:
    current = generated(tmp_path, SOURCE, suite_config(shards))
    older = _strip_mise_cache(current)
    assert older != current
    assert "Cache mise tool installs" not in older
    assert "MISE_CACHE_HIT" not in older

    project = installed(tmp_path / "upgrade", older)
    (project / "uv.lock").write_text("")
    migrated = rewritten(project, suite_config(shards))
    assert migrated == current

    (project / ".github/workflows/hard-eng.yml").write_text(migrated)
    repeated: dict[str, str] = {}
    configure_ci(project, SOURCE, suite_config(shards), repeated)
    assert repeated == {}

    legacy_cache = (
        "      - name: Cache native tool downloads\n"
        "        uses: actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9 # v6.1.0\n"
        "        with:\n"
        "          path: ${{ runner.temp }}/hard-eng-tools/mise/data/installs\n"
        "          key: ${{ runner.os }}-hard-eng-tools-v2\n"
    )
    with_legacy = older.replace(
        "      - uses: oven-sh/setup-bun@",
        legacy_cache + "      - uses: oven-sh/setup-bun@",
        1,
    )
    legacy_project = installed(tmp_path / "legacy", with_legacy)
    (legacy_project / "uv.lock").write_text("")
    assert rewritten(legacy_project, suite_config(shards)) == current

    custom = "name: Custom\non:\n  pull_request:\njobs:\n  ci:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo ok\n"
    custom_project = installed(tmp_path / "custom", custom)
    (custom_project / "uv.lock").write_text("")
    custom_changes: dict[str, str] = {}
    configure_ci(custom_project, SOURCE, suite_config(shards), custom_changes)
    assert custom_changes == {}

    if shards is None:
        static_pin = older.replace(
            f"          SDK_TOOLS: ${{{{ steps.impact.outputs.tools || 'uv@{UV} python@3.12' }}}}\n",
            "",
        ).replace(
            '          read -r -a tools <<< "$SDK_TOOLS ${EXTRA_SDK_TOOLS:-}"\n'
            '          bun x --package="$MISE_PACKAGE" mise --no-config install "${tools[@]}" &&\n'
            '          MISE_FETCH_REMOTE_VERSIONS_CACHE=1h bun x --package="$MISE_PACKAGE" mise --no-config exec "${tools[@]}" -- ',
            f'          bun x --package="$MISE_PACKAGE" mise --no-config install uv@{UV} python@3.11 &&\n'
            f'          MISE_FETCH_REMOTE_VERSIONS_CACHE=1h bun x --package="$MISE_PACKAGE" mise --no-config exec uv@{UV} python@3.11 -- ',
        )
        static_project = installed(tmp_path / "static-pin", static_pin)
        (static_project / "uv.lock").write_text("")
        static_changes: dict[str, str] = {}
        configure_ci(static_project, SOURCE, suite_config(None), static_changes)
        assert static_changes == {}


def _proven_push_env(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    def no_carry(_root: Path) -> bool:
        return False

    monkeypatch.setattr("ci_usage.carry_proven_cache", no_carry)
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    monkeypatch.setenv("GITHUB_EVENT_NAME", "push")
    monkeypatch.setenv("RUNNER_TEMP", str(tmp_path / "runner"))
    monkeypatch.setenv(
        "MISE_DATA_DIR", str(tmp_path / "runner/hard-eng-tools/mise/data")
    )
    monkeypatch.delenv("HARD_ENG_GATE_STORE", raising=False)


def _swift_and_gitleaks_config(
    packages: list[dict[str, object]],
) -> dict[str, object]:
    return {
        "packages": [
            *packages,
            {
                "path": "ios",
                "language": "swift",
                "depends_on": [],
                "checks": [
                    {"name": "build", "role": "build", "command": ["swift", "build"]}
                ],
            },
        ],
        "shared": [
            {
                "name": "secrets-files",
                "role": "secrets-files",
                "command": ["gitleaks", "dir", "."],
            }
        ],
    }


def _always_proven(_base: str, **_: object) -> bool:
    return True


def test_proven_base_push_emits_seed_tools_and_skips_kept_mise_store(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    repo = tmp_path / "repo"
    init(repo)
    (repo / ".hooks").mkdir()
    (repo / ".hooks/dart_declarations.pubspec.lock").write_text("packages: {}\n")
    (repo / "api/tests").mkdir(parents=True)
    (repo / "api/tests/test_dart.py").write_text("import dart_coverage\n")
    (repo / "api/app.py").write_text("VALUE = 1\n")
    (repo / "mobile").mkdir()
    (repo / "mobile/pubspec.yaml").write_text("name: mobile\n")
    (repo / "ios").mkdir()
    (repo / "ios/App.swift").write_text("let x = 1\n")
    (repo / "hard-eng.gates.json").write_text(
        json.dumps(
            _swift_and_gitleaks_config(
                [
                    {
                        "path": "api",
                        "language": "python",
                        "depends_on": [],
                        "checks": [
                            {
                                "name": "tests",
                                "role": "tests",
                                "shards": 2,
                                "command": ["uv", "run", "pytest"],
                                "report": {
                                    "type": "python-tests",
                                    "tests": "j.xml",
                                    "coverage": "c.json",
                                },
                            }
                        ],
                    },
                    {
                        "path": "mobile",
                        "language": "dart",
                        "depends_on": [],
                        "checks": [
                            {
                                "name": "analyze",
                                "role": "types-lint",
                                "command": ["flutter", "analyze"],
                            }
                        ],
                    },
                ]
            )
        )
    )
    base = commit(repo, "start")
    (repo / "api/app.py").write_text("VALUE = 2\n")
    commit(repo, "change")
    _proven_push_env(tmp_path, monkeypatch)

    for shard, expected_tools in (
        (None, f"tools=uv@{UV} python@3.12 dart@latest"),
        ("rest", f"tools=uv@{UV} python@3.12"),
    ):
        assert (
            ci_jobs.impact_outputs(
                repo, base, _always_proven, ci_jobs.NO_LANGUAGES, shard
            )
            == 0
        )
        out = capsys.readouterr().out.splitlines()
        assert "proven=true" in out
        assert expected_tools in out
        assert "flutter@latest" not in " ".join(out)
        assert f"native_tools=aqua:gitleaks/gitleaks@{GITLEAKS}" in out
        assert "apple=false" in out
        assert f"bun={TOOL_VERSIONS['bun']}" in out
        assert "mise_store=kept" not in out

    assert (
        ci_jobs.impact_outputs(repo, base, _always_proven, ci_jobs.NO_LANGUAGES, "1")
        == 0
    )
    shard_out = capsys.readouterr().out.splitlines()
    assert "proven=true" in shard_out
    assert not any(line.startswith(("tools=", "native_tools=")) for line in shard_out)

    (repo / "ios/App.swift").write_text("let x = 2\n")
    commit(repo, "swift-change")
    assert (
        ci_jobs.impact_outputs(repo, base, _always_proven, ci_jobs.NO_LANGUAGES, "rest")
        == 0
    )
    swift_out = capsys.readouterr().out.splitlines()
    assert "apple=true" in swift_out

    monkeypatch.setenv("MISE_DATA_DIR", str(tmp_path / "persistent/mise/data"))
    assert (
        ci_jobs.impact_outputs(repo, base, _always_proven, ci_jobs.NO_LANGUAGES, "rest")
        == 0
    )
    kept_out = capsys.readouterr().out.splitlines()
    assert "mise_store=kept" in kept_out
    assert not any(line.startswith(("tools=", "native_tools=")) for line in kept_out)


def _write_fake_mise(path: Path, state: Path, *, allow_offline_hit: bool) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        f"#!{sys.executable}\n"
        "import json, os, shutil, sys\n"
        "from pathlib import Path\n"
        f"state = Path({str(state)!r})\n"
        "args = sys.argv[2:]\n"
        "offline = os.environ.get('MISE_OFFLINE', '')\n"
        "cache = os.environ.get('MISE_FETCH_REMOTE_VERSIONS_CACHE', '')\n"
        "host = os.environ.get('MISE_USE_VERSIONS_HOST', '')\n"
        "with (state / 'log').open('a') as f:\n"
        "    f.write(f'{args[0]}|offline={offline}|cache={cache}|host={host}|{\" \".join(args[1:])}\\n')\n"
        "data = Path(os.environ['MISE_DATA_DIR'])\n"
        "if args[0] == 'install':\n"
        "    for spec in args[1:]:\n"
        "        name, version = spec.rsplit('@', 1)\n"
        "        slug = name.replace(':', '-').replace('/', '-').replace('@', '')\n"
        "        bin_dir = data / 'installs' / slug / version / 'bin'\n"
        "        bin_dir.mkdir(parents=True, exist_ok=True)\n"
        "        exe = 'biome' if 'biome' in slug else 'gitleaks'\n"
        "        target = bin_dir / exe\n"
        "        if not target.exists():\n"
        "            target.write_text('#!/bin/sh\\necho ok\\n')\n"
        "            target.chmod(0o755)\n"
        "elif args[0] == 'uninstall':\n"
        "    for spec in args[1:]:\n"
        "        name, version = spec.rsplit('@', 1)\n"
        "        slug = name.replace(':', '-').replace('/', '-').replace('@', '')\n"
        "        shutil.rmtree(data / 'installs' / slug / version, ignore_errors=True)\n"
        "elif args[0] == 'env':\n"
        "    specs = args[2:]\n"
        f"    if offline == '1' and not {allow_offline_hit!r}:\n"
        "        sys.exit(1)\n"
        "    dirs = []\n"
        "    for spec in specs:\n"
        "        name, version = spec.rsplit('@', 1)\n"
        "        slug = name.replace(':', '-').replace('/', '-').replace('@', '')\n"
        "        bin_dir = data / 'installs' / slug / version / 'bin'\n"
        "        if not bin_dir.is_dir():\n"
        "            sys.exit(1)\n"
        "        dirs.append(str(bin_dir))\n"
        "    print(json.dumps({'PATH': os.pathsep.join(dirs)}))\n"
    )
    path.chmod(0o755)


def _fake_mise_env(
    tmp_path: Path,
    mise: Path,
    data: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> tuple[Path, str, dict[str, str]]:
    state = tmp_path / "state"
    state.mkdir()
    _write_fake_mise(mise, state, allow_offline_hit=True)
    original_path = os.environ["PATH"]
    monkeypatch.setenv("PATH", original_path)
    return state, original_path, {"PATH": original_path, "MISE_DATA_DIR": str(data)}


def test_tool_setup_uses_cached_pinned_installs_offline_before_online_install(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    storage = tmp_path / "shared"
    data = storage / "mise/data"
    spec = f"aqua:gitleaks/gitleaks@{GITLEAKS}"
    bin_dir = data / f"installs/aqua-gitleaks-gitleaks/{GITLEAKS}/bin"
    bin_dir.mkdir(parents=True)
    (bin_dir / "gitleaks").write_text("#!/bin/sh\necho ok\n")
    (bin_dir / "gitleaks").chmod(0o755)

    mise = tmp_path / "bin/mise"
    state, original_path, env = _fake_mise_env(tmp_path, mise, data, monkeypatch)

    tool_setup._install_and_export([spec], storage, dict(env), mise, 30)
    lines = (state / "log").read_text().splitlines()
    assert len(lines) == 1
    assert lines[0].startswith("env|offline=1|")
    assert os.environ["PATH"].split(os.pathsep)[0] == str(bin_dir.resolve())

    (state / "log").unlink()
    missing_spec = f"npm:@biomejs/biome@{BIOME}"
    monkeypatch.setenv("PATH", original_path)
    tool_setup._install_and_export([missing_spec], storage, dict(env), mise, 30)
    lines = (state / "log").read_text().splitlines()
    assert lines[0].startswith("install|offline=|cache=0s|host=false|")
    assert lines[1].startswith("env|offline=|cache=1h|host=false|")

    (state / "log").unlink()
    monkeypatch.setenv("PATH", original_path)
    tool_setup._install_and_export(
        ["aqua:gitleaks/gitleaks@latest"], storage, dict(env), mise, 30
    )
    lines = (state / "log").read_text().splitlines()
    assert lines[0].startswith("install|offline=|cache=0s|host=false|")


def test_tool_setup_reinstalls_broken_cached_aqua_and_npm_tools(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    storage = tmp_path / "shared"
    data = storage / "mise/data"
    spec = f"aqua:gitleaks/gitleaks@{GITLEAKS}"
    missing_spec = f"npm:@biomejs/biome@{BIOME}"
    bin_dir = data / f"installs/aqua-gitleaks-gitleaks/{GITLEAKS}/bin"
    biome_bin = data / f"installs/npm-biomejs-biome/{BIOME}/bin"
    for folder, exe in ((bin_dir, "gitleaks"), (biome_bin, "biome")):
        folder.mkdir(parents=True)
        (folder / exe).write_text("#!/bin/sh\necho broken >&2\nexit 1\n")
        (folder / exe).chmod(0o755)

    mise = tmp_path / "bin/mise"
    state = tmp_path / "state"
    state.mkdir()
    _write_fake_mise(mise, state, allow_offline_hit=True)

    original_path = os.environ["PATH"]
    env = {"PATH": original_path, "MISE_DATA_DIR": str(data)}

    for broken_spec in (missing_spec, spec):
        if (state / "log").exists():
            (state / "log").unlink()
        monkeypatch.setenv("PATH", original_path)
        tool_setup._install_and_export([broken_spec], storage, dict(env), mise, 30)
        lines = (state / "log").read_text().splitlines()
        assert lines[0].startswith("env|offline=1|")
        assert any(line.startswith("uninstall|") for line in lines)
        assert any(
            line.startswith("install|offline=|cache=0s|host=false|") for line in lines
        )

    (state / "log").unlink()
    monkeypatch.setenv("PATH", original_path)
    tool_setup._install_and_export(
        [spec], storage, dict(env), mise, 30, try_offline=False
    )
    lines = (state / "log").read_text().splitlines()
    assert not any(line.startswith("env|offline=1|") for line in lines)
    assert lines[0].startswith("install|offline=|cache=0s|host=false|")


def test_tool_setup_redirects_native_dir_and_skips_double_offline_in_quick_mode(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    spec = f"aqua:gitleaks/gitleaks@{GITLEAKS}"
    data = tmp_path / "shared/mise/data"
    seen_env: list[dict[str, str]] = []
    seen_try: list[bool] = []

    def capture_pinned(
        _batch: list[str],
        _storage: Path,
        captured_env: dict[str, str],
        _timeout: float,
        _launchers: Path | None = None,
        *,
        try_offline: bool = True,
    ) -> None:
        seen_env.append(dict(captured_env))
        seen_try.append(try_offline)

    native_dir = tmp_path / "native/mise/data"
    monkeypatch.setenv("HARD_ENG_NATIVE_DATA_DIR", str(native_dir))
    monkeypatch.setenv("MISE_DATA_DIR", str(data))

    def miss_offline(*_args: object, **_kwargs: object) -> bool:
        return False

    monkeypatch.setattr(tool_setup, "provision_pinned", capture_pinned)
    monkeypatch.setattr(tool_setup, "use_installed_tools", miss_offline)
    tool_setup.provision_batch([spec], 30, offline=True)
    assert seen_env[-1]["MISE_DATA_DIR"] == str(native_dir)
    assert seen_try[-1] is False


def test_workflow_blocking_rejects_forged_mise_cache_producer() -> None:
    template_text = WORKFLOW_TEMPLATE.read_text()
    forged_run = re.sub(
        r"(?ms)      - name: Cache mise tool installs\n.*?(?=      - name: Cache native check tools\n)",
        "      - name: Cache mise tool installs\n"
        "        id: mise-cache\n"
        '        run: echo cache-hit=true >> "$GITHUB_OUTPUT"\n',
        template_text,
    )
    assert workflow_blocking.workflow_hits(".github/hard-eng.yml", forged_run)
    forged_restore = template_text.replace(
        "          path: ${{ env.MISE_DATA_DIR }}/installs\n",
        "          path: ${{ env.MISE_DATA_DIR }}/installs\n"
        "          restore-keys: hard-eng-mise-\n",
        1,
    )
    assert workflow_blocking.workflow_hits(".github/hard-eng.yml", forged_restore)
    forged_lookup = template_text.replace(
        "          path: ${{ env.MISE_DATA_DIR }}/installs\n",
        "          path: ${{ env.MISE_DATA_DIR }}/installs\n"
        "          lookup-only: true\n",
        1,
    )
    assert workflow_blocking.workflow_hits(".github/hard-eng.yml", forged_lookup)
    forged_env = template_text.replace(
        "        id: mise-cache\n",
        "        id: mise-cache\n        env:\n          MISE_DATA_DIR: /tmp/other\n",
        1,
    )
    assert workflow_blocking.workflow_hits(".github/hard-eng.yml", forged_env)
    forged_sdk = template_text.replace(
        f"SDK_TOOLS: ${{{{ steps.impact.outputs.tools || 'uv@{UV} python@3.12' }}}}",
        f"SDK_TOOLS: uv@{UV} python@3.11",
        1,
    )
    assert workflow_blocking.workflow_hits(".github/hard-eng.yml", forged_sdk)


def test_static_literal_sdk_tools_legacy_no_impact_and_custom_bun_if(
    tmp_path: Path,
) -> None:
    import ci_mise_cache

    current = generated(tmp_path, SOURCE, suite_config(None))
    older = _strip_mise_cache(current)
    literal = older.replace(
        f"          SDK_TOOLS: ${{{{ steps.impact.outputs.tools || 'uv@{UV} python@3.12' }}}}\n",
        f"          SDK_TOOLS: uv@{UV} python@3.11\n",
    )
    lit_project = installed(tmp_path / "literal", literal)
    (lit_project / "uv.lock").write_text("")
    lit_changes: dict[str, str] = {}
    configure_ci(lit_project, SOURCE, suite_config(None), lit_changes)
    assert "Cache mise tool installs" not in lit_changes.get(
        ".github/workflows/hard-eng.yml", literal
    )

    no_impact = (
        "name: Hard Eng\non:\n  pull_request:\njobs:\n  hard-eng:\n"
        "    runs-on: ubuntu-latest\n    steps:\n"
        "      - uses: actions/checkout@v4\n"
        "      - uses: oven-sh/setup-bun@0c5077e51419868618aeaa5fe8019c62421857d6\n"
        "        with:\n          bun-version: 1.4.5\n"
        "      - name: Run required checks\n        run: |\n"
        f'          bun x --package="$MISE_PACKAGE" mise --no-config install uv@{UV} python@3.11 &&\n'
        f'          bun x --package="$MISE_PACKAGE" mise --no-config exec uv@{UV} python@3.11 -- uv run --no-project --with pyyaml python .hooks/hard-eng.py check --base "$BASE_SHA"\n'
    )
    legacy = installed(tmp_path / "no-impact", no_impact)
    (legacy / "uv.lock").write_text("")
    migrated = rewritten(legacy, suite_config(None))
    assert "Cache mise tool installs" not in migrated
    assert "MISE_CACHE_HIT" not in migrated

    pinned_after = current.replace(
        f"          SDK_TOOLS: ${{{{ steps.impact.outputs.tools || 'uv@{UV} python@3.12' }}}}\n",
        f"          SDK_TOOLS: uv@{UV} python@3.11\n",
    )
    after_project = installed(tmp_path / "pinned-after", pinned_after)
    (after_project / "uv.lock").write_text("")
    stripped = rewritten(after_project, suite_config(None))
    assert "Cache mise tool installs" not in stripped
    assert "MISE_CACHE_HIT" not in stripped

    custom_bun = (
        "      - uses: oven-sh/setup-bun@0c5077e51419868618aeaa5fe8019c62421857d6\n"
        "        if: steps.impact.outputs.proven != 'true' || "
        "(steps.impact.outputs.mise_store != 'kept' && "
        "((steps.impact.outputs.tools != '' && steps.mise-cache.outputs.cache-hit != 'true') || "
        "(steps.impact.outputs.native_tools != '' && steps.native-cache.outputs.cache-hit != 'true')))"
        " || vars.RUN_EXTRA == 'true'\n"
    )
    assert ci_mise_cache.strip_shard_seed(custom_bun) == custom_bun


def test_proven_push_swift_kept_store_language_filter_and_docs_seed(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    repo = tmp_path / "repo"
    init(repo)
    (repo / "api").mkdir()
    (repo / "api/app.py").write_text("VALUE = 1\n")
    (repo / "ios").mkdir()
    (repo / "ios/App.swift").write_text("let x = 1\n")
    (repo / "README.md").write_text("hello\n")
    (repo / "hard-eng.gates.json").write_text(
        json.dumps(
            _swift_and_gitleaks_config(
                [
                    {
                        "path": "api",
                        "language": "python",
                        "depends_on": [],
                        "checks": [
                            {
                                "name": "lint",
                                "role": "lint",
                                "command": ["ruff", "check"],
                            }
                        ],
                    }
                ]
            )
        )
    )
    base = commit(repo, "start")
    (repo / "ios/App.swift").write_text("let x = 2\n")
    swift_head = commit(repo, "swift")
    _proven_push_env(tmp_path, monkeypatch)
    monkeypatch.setenv("HARD_ENG_GATE_STORE", str(tmp_path / "kept-store"))

    assert (
        ci_jobs.impact_outputs(
            repo, base, _always_proven, ci_jobs.LanguageFilter((), ("swift",)), None
        )
        == 0
    )
    captured = capsys.readouterr()
    assert all("=" in line for line in captured.out.splitlines())
    assert "apple=true" in captured.out.splitlines()
    assert "Language filter" in captured.err

    monkeypatch.delenv("HARD_ENG_GATE_STORE", raising=False)
    (repo / "README.md").write_text("updated\n")
    commit(repo, "docs")
    assert (
        ci_jobs.impact_outputs(
            repo, swift_head, _always_proven, ci_jobs.NO_LANGUAGES, None
        )
        == 0
    )
    docs_out = capsys.readouterr().out.splitlines()
    assert f"tools=uv@{UV} python@3.12" in docs_out
    assert "seed_docs=true" in docs_out
    assert f"native_tools=aqua:gitleaks/gitleaks@{GITLEAKS}" in docs_out


def test_tool_setup_repairs_oserror_binary_and_quick_mode_broken_aqua(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    storage = tmp_path / "shared"
    data = storage / "mise/data"
    spec = f"aqua:gitleaks/gitleaks@{GITLEAKS}"
    bin_dir = data / f"installs/aqua-gitleaks-gitleaks/{GITLEAKS}/bin"
    bin_dir.mkdir(parents=True)
    binary = bin_dir / "gitleaks"
    binary.write_text("#!/nonexistent/interpreter/hard-eng-test\n")
    binary.chmod(0o755)

    launchers = storage / tool_setup.LAUNCHER_FOLDER
    mise = launchers / TOOL_VERSIONS["mise"] / tool_setup.MISE_BINARY
    state, _, env = _fake_mise_env(tmp_path, mise, data, monkeypatch)
    used = tool_setup.use_installed_tools([spec], storage, dict(env), 30, launchers)
    assert not used

    tool_setup._install_and_export(
        [spec], storage, dict(env), mise, 30, try_offline=False
    )
    lines = (state / "log").read_text().splitlines()
    assert any(line.startswith("uninstall|") for line in lines)
    assert binary.read_text() == "#!/bin/sh\necho ok\n"

    (state / "log").unlink()
    binary.chmod(0o644)
    monkeypatch.setenv("PATH", env["PATH"])
    used = tool_setup.use_installed_tools([spec], storage, dict(env), 30, launchers)
    assert not used
    tool_setup._install_and_export(
        [spec], storage, dict(env), mise, 30, try_offline=False
    )
    assert any(
        line.startswith("uninstall|")
        for line in (state / "log").read_text().splitlines()
    )
    assert os.access(binary, os.X_OK)
