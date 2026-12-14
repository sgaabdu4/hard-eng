"""Tests for HE-ENV-CONFIG activation, policy validation, CLI, quick mode, and hook wiring."""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

import change_size
import comments
import debt_change
import debt_rules
import env_config
import gate_config
import pytest
import shipping
import whole_project
from test_debt_schedule import project

__all__ = ["project"]

SENTRY_DSN = (
    "https://0123456789abcdef0123456789abcdef@o123456.ingest.sentry.io/4504000000000000"
)


def _init_git(root: Path) -> None:
    subprocess.run(["git", "init", "-q"], cwd=root, check=True)
    subprocess.run(
        ["git", "config", "user.email", "test@example.com"], cwd=root, check=True
    )
    subprocess.run(["git", "config", "user.name", "Test User"], cwd=root, check=True)


def _write(root: Path, rel: str, content: str) -> Path:
    target = root / rel
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(content, encoding="utf-8")
    return target


def _commit_all(root: Path, message: str = "init") -> None:
    subprocess.run(["git", "add", "-A"], cwd=root, check=True)
    subprocess.run(["git", "commit", "-q", "-m", message], cwd=root, check=True)


def _make_clean_hosted_repo(root: Path, *, with_staging: bool = False) -> None:
    _init_git(root)
    envs = (
        ["local", "staging", "production"] if with_staging else ["local", "production"]
    )
    _write(
        root,
        "hard-eng.gates.json",
        json.dumps(
            {
                "shipping": {
                    "base": "main",
                    "checks": ["ci"],
                    "ui_paths": [],
                    "environments": envs,
                    "config_owners": ["src/config.ts"],
                }
            }
        ),
    )
    _write(root, ".gitignore", ".env.local\n.env.*.local\n")
    _write(
        root,
        "environments/local.json",
        json.dumps(
            {
                "apiUrl": "http://localhost:8787",
                "projectId": "proj-local-01",
                "optionalTag": None,
                "sentry": {"dsn": None, "environment": "local"},
            }
        ),
    )
    if with_staging:
        _write(
            root,
            "environments/staging.json",
            json.dumps(
                {
                    "apiUrl": "https://api-staging.example.com",
                    "projectId": "proj-staging-01",
                    "optionalTag": "stg",
                    "sentry": {"dsn": SENTRY_DSN, "environment": "staging"},
                }
            ),
        )
    _write(
        root,
        "environments/production.json",
        json.dumps(
            {
                "apiUrl": "https://api.example.com",
                "projectId": "proj-prod-01",
                "optionalTag": "prod",
                "sentry": {"dsn": SENTRY_DSN, "environment": "production"},
            }
        ),
    )
    _write(root, "src/config.ts", "export const api = process.env.API_URL;\n")
    _write(
        root,
        "src/app.ts",
        'import { api } from "./config";\nexport const run = () => api;\n',
    )
    _commit_all(root)


def test_inactive_without_shipping_or_environments(tmp_path: Path) -> None:
    _init_git(tmp_path)
    _write(
        tmp_path, "src/lib.py", "def add(a: int, b: int) -> int:\n    return a + b\n"
    )
    _write(tmp_path, "environments/schema.json", '{"type": "object"}\n')
    _write(tmp_path, "environments/app.schema.json", '{"type": "object"}\n')
    _commit_all(tmp_path)
    assert env_config.env_config_findings(tmp_path) == []


def test_a_project_opts_in_by_declaring_environments_never_by_its_hosting_files(
    tmp_path: Path,
) -> None:
    """HE-ENV-CONFIG is active only when a project declares its environments."""
    _init_git(tmp_path)
    shipping_policy: dict[str, object] = {
        "base": "main",
        "checks": ["ci"],
        "ui_paths": [],
    }
    _write(tmp_path, "hard-eng.gates.json", json.dumps({"shipping": shipping_policy}))
    _write(tmp_path, ".vercel/project.json", '{"projectId": "prj_1"}\n')
    _write(tmp_path, "firebase.json", '{"hosting": {"public": "dist"}}\n')
    _write(
        tmp_path,
        "appwrite.config.json",
        '{"projectId": "demo", "functions": [], "sites": []}\n',
    )
    _write(tmp_path, "tests/fixtures/vercel.json", '{"cleanUrls": true}\n')
    _write(tmp_path, ".agents/templates/wrangler.toml", 'name = "tpl"\n')
    block = "on: push\njobs:\n  d:\n    runs-on: ubuntu-latest\n    steps:\n      - name: Test notarytool wrapper\n        run: |\n          # xcrun notarytool submit app.zip\n          command -v notarytool\n          xcrun --find notarytool\n          wrangler deploy\n      - run: |\n          echo ok\n        name: Test notarytool wrapper\n      - run: command -v notarytool\n      - run: xcrun -f notarytool\n    environment:\n      name: release\nenv:\n  C: |\n    environment: staging\n      name: staging\n"
    _write(tmp_path, ".github/workflows/deploy.yml", block)
    _deploy_workflow(tmp_path, "production", ".github/workflows/old.yml.off")
    _deploy_workflow(tmp_path, "production", "web/.github/workflows/deploy.yml")
    for name in ("release", "pub-dev", "github-pages", "appwrite-ci"):
        _deploy_workflow(tmp_path, name, f".github/workflows/{name}.yml")
    _write(tmp_path, "src/app.ts", "export const key = process.env.API_KEY;\n")
    _write(tmp_path, ".gitignore", ".env.local\n.env.*.local\n")
    _commit_all(tmp_path)
    assert env_config.env_config_findings(tmp_path) == []

    _write(tmp_path, "wrangler.jsonc", '{"name": "scratch"}\n')
    _write(
        tmp_path,
        ".github/workflows/notarize.yml",
        "on: push\njobs:\n  sign:\n    runs-on: macos-latest\n    steps:\n      - run: xcrun notarytool submit app.zip\n",
    )
    assert env_config.env_config_findings(tmp_path) == []
    assert env_config.env_config_command(tmp_path) == 0
    assert (
        env_config.sentry_notice(
            tmp_path,
            {
                ".github/workflows/notarize.yml": (
                    tmp_path / ".github/workflows/notarize.yml"
                ).read_text()
            },
        )
        is None
    )
    (tmp_path / "wrangler.jsonc").unlink()
    (tmp_path / ".github/workflows/notarize.yml").unlink()

    _write(tmp_path, "vercel.json", '{"cleanUrls": true}\n')
    env_config.env_config_quick_check(
        tmp_path, {"vercel.json": [(1, '{"cleanUrls": true}')]}, {"vercel.json"}
    )
    (tmp_path / "vercel.json").unlink()

    declared = {**shipping_policy, "environments": ["local", "production"]}
    _write(tmp_path, "hard-eng.gates.json", json.dumps({"shipping": declared}))
    findings = env_config.env_config_findings(tmp_path)
    assert any("environments/local.json:1 is missing" in f for f in findings)
    assert any("environments/production.json:1 is missing" in f for f in findings)
    assert any("src/app.ts:1 reads environment variables" in f for f in findings)


def _deploy_workflow(
    root: Path, environment: str, path: str = ".github/workflows/deploy.yml"
) -> None:
    job = f"  deploy:\n    runs-on: ubuntu-latest\n    environment: {environment}\n"
    _write(root, path, f"on: push\njobs:\n{job}    steps:\n      - run: make deploy\n")


def _deploy_lines(findings: list[str]) -> list[str]:
    return [f for f in findings if " deploys to the " in f]


def _deploys(env: str) -> str:
    return (
        f".github/workflows/deploy.yml: job `deploy` deploys to the {env} environment, "
        f'so environments/{env}.json must hold a Sentry DSN tagged "{env}"'
    )


def test_a_project_that_deploys_from_ci_needs_its_environments(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setitem(sys.modules, "yaml", None)
    _init_git(tmp_path)
    _deploy_workflow(tmp_path, "production")
    _write(tmp_path, "src/app.py", "VALUE = 1\n")
    pending = (
        '{"version": 1, "gates": {}, "rules": {}, "schedules": [], "pending": "x"}'
    )
    _write(tmp_path, "hard-eng.debt.json", pending)
    _commit_all(tmp_path)
    with pytest.raises(ValueError, match="HE-ENV-CONFIG:") as refused:
        whole_project.validate_whole_project(tmp_path)
    assert _deploys("production") in str(refused.value)
    assert "environments/local.json:1 is missing" not in str(refused.value)
    findings = env_config.env_config_findings(tmp_path)
    assert any("environments/local.json:1 is missing" in f for f in findings)
    assert any("environments/production.json:1 is missing" in f for f in findings)

    ref = "${{ github.ref == 'refs/heads/main' && 'production' || 'staging' }}"
    _deploy_workflow(tmp_path, f"\n      name: {ref}")
    wide = (tmp_path / ".github/workflows/deploy.yml").read_text().replace("  ", "    ")
    _write(tmp_path, ".github/workflows/deploy.yml", wide)
    findings = env_config.env_config_findings(tmp_path)
    assert _deploy_lines(findings) == [_deploys("production"), _deploys("staging")]
    assert any("environments/staging.json:1 is missing" in f for f in findings)

    (tmp_path / ".github/workflows/deploy.yml").unlink()
    gitlab = "variables:\n  environment: staging\ndeploy:\n  script: [make]\n  environment: production\n"
    _write(tmp_path, ".gitlab-ci.yml", gitlab)
    assert _deploy_lines(env_config.env_config_findings(tmp_path)) == [
        _deploys("production").replace(".github/workflows/deploy.yml", ".gitlab-ci.yml")
    ]

    _declare_environments(tmp_path, ["local"])
    _write(tmp_path, "environments/local.json", '{"sentry": {"dsn": null}}\n')
    findings = env_config.env_config_findings(tmp_path)
    assert any("environments/production.json:1 is missing" in f for f in findings)


def test_each_deployed_environment_needs_its_dsn(tmp_path: Path) -> None:
    _make_clean_hosted_repo(tmp_path, with_staging=True)
    _deploy_workflow(
        tmp_path, "${{ inputs.target == 'staging' && 'staging' || 'production' }}"
    )
    _commit_all(tmp_path, "deploy")
    assert _deploy_lines(env_config.env_config_findings(tmp_path)) == []

    staging = json.loads((tmp_path / "environments/staging.json").read_text())
    _write(tmp_path, "environments/staging.json", json.dumps({**staging, "sentry": {}}))
    assert _deploy_lines(env_config.env_config_findings(tmp_path)) == [
        _deploys("staging")
    ]


def test_setup_prints_the_sentry_steps_for_a_deploying_project(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    import local_stack_setup

    _make_clean_hosted_repo(tmp_path)
    production = (tmp_path / "environments/production.json").read_text()
    _deploy_workflow(tmp_path, "production")
    _write(tmp_path, "environments/production.json", '{"apiUrl": "https://x.io"}\n')
    _commit_all(tmp_path, "deploy")
    local_stack_setup.plan_local_stack(tmp_path, {})
    notice = capsys.readouterr().err
    assert f"Sentry setup pending: {_deploys('production')}" in notice
    assert "env-config.md#sentry-project" in notice
    _write(tmp_path, "environments/production.json", production)
    local_stack_setup.plan_local_stack(tmp_path, {})
    assert "Sentry setup pending:" not in capsys.readouterr().err


def _declare_environments(root: Path, envs: list[str] | None) -> None:
    policy: dict[str, object] = {
        "base": "main",
        "checks": ["ci"],
        "ui_paths": [],
        "config_owners": ["src/config.ts"],
    }
    if envs is not None:
        policy["environments"] = envs
    _write(root, "hard-eng.gates.json", json.dumps({"shipping": policy}))


def test_a_staging_first_project_passes_without_a_production_environment(
    tmp_path: Path,
) -> None:
    """A project that declares only local and staging is not asked for production."""
    _make_clean_hosted_repo(tmp_path, with_staging=True)
    production = (tmp_path / "environments/production.json").read_text(encoding="utf-8")
    (tmp_path / "environments/production.json").unlink()
    _declare_environments(tmp_path, ["local", "staging"])
    _commit_all(tmp_path, "staging first")
    assert env_config.env_config_findings(tmp_path) == []

    _write(tmp_path, "environments/production.json", production)
    findings = env_config.env_config_findings(tmp_path)
    assert findings == [
        "environments/production.json:1 is not listed in shipping.environments"
    ]

    _declare_environments(tmp_path, ["local", "staging", "production"])
    assert env_config.env_config_findings(tmp_path) == []
    _write(
        tmp_path,
        "environments/production.json",
        (tmp_path / "environments/staging.json").read_text(encoding="utf-8"),
    )
    findings = env_config.env_config_findings(tmp_path)
    assert any("production needs its own isolated" in f for f in findings)


def test_environment_files_without_a_declared_list_still_need_production(
    tmp_path: Path,
) -> None:
    _make_clean_hosted_repo(tmp_path, with_staging=True)
    (tmp_path / "environments/production.json").unlink()
    _declare_environments(tmp_path, None)
    _commit_all(tmp_path, "no declared list")
    missing = (
        "environments/production.json:1 is missing; create non-secret config for the "
        "production environment, or list this project's environments in shipping.environments"
    )
    assert env_config.env_config_findings(tmp_path) == [missing]

    (tmp_path / "environments/local.json").unlink()
    findings = env_config.env_config_findings(tmp_path)
    assert (
        "environments/local.json:1 is missing; create non-secret config for the local environment"
        in findings
    )


def _write_empty_envs_gates(root: Path) -> None:
    _write(
        root,
        "hard-eng.gates.json",
        json.dumps(
            {
                "shipping": {
                    "base": "main",
                    "checks": ["ci"],
                    "ui_paths": [],
                    "environments": [],
                }
            }
        ),
    )


def test_empty_declared_environments_stays_inactive(tmp_path: Path) -> None:
    _init_git(tmp_path)
    _write_empty_envs_gates(tmp_path)
    _write(tmp_path, "fly.toml", 'app = "demo"\n')
    _write(tmp_path, "src/index.ts", "export const answer = 42;\n")
    _commit_all(tmp_path)
    assert env_config.env_config_findings(tmp_path) == []


def test_trello_board_requires_staging_file_and_policy_entry(
    tmp_path: Path,
) -> None:
    _make_clean_hosted_repo(tmp_path, with_staging=False)
    _write(tmp_path, "trello.json", '{"boardId": "abc"}\n')
    _commit_all(tmp_path, "add trello")
    findings = env_config.env_config_findings(tmp_path)
    assert any('add "staging" to shipping.environments' in f for f in findings)
    assert any("environments/staging.json:1 is missing" in f for f in findings)


def test_undeclared_extra_env_and_nested_non_json_files_fail(tmp_path: Path) -> None:
    _make_clean_hosted_repo(tmp_path)
    _write(tmp_path, "environments/qa.json", '{"apiUrl": "https://qa.example.com"}\n')
    _write(
        tmp_path, "environments/sub/extra.json", '{"apiUrl": "https://x.example.com"}\n'
    )
    _write(tmp_path, "environments/notes.txt", "readme\n")
    _write(
        tmp_path, "environments/Bad_Name.json", '{"apiUrl": "https://b.example.com"}\n'
    )
    _commit_all(tmp_path, "bad layout")
    findings = env_config.env_config_findings(tmp_path)
    assert any("environments/qa.json:1 is not listed" in f for f in findings)
    assert any("environments/sub/extra.json:1 is unsupported" in f for f in findings)
    assert any("environments/notes.txt:1 is unsupported" in f for f in findings)
    assert any("invalid environment name" in f for f in findings)


def test_symlinks_in_environments_are_refused(tmp_path: Path) -> None:
    _make_clean_hosted_repo(tmp_path)
    _write(tmp_path, "outside.json", '{"apiUrl": "https://s.example.com"}\n')
    (tmp_path / "environments/staging.json").symlink_to(tmp_path / "outside.json")
    _commit_all(tmp_path, "add symlinks")
    findings = env_config.env_config_findings(tmp_path)
    assert any("environments/staging.json:1 is a symlink" in f for f in findings)


def test_shipping_policy_rejects_bad_environments_and_owner_globs() -> None:
    base_raw: dict[str, gate_config.JsonValue] = {
        "base": "main",
        "checks": ["ci"],
        "ui_paths": [],
    }
    with pytest.raises(shipping.ShippingError, match="lowercase names"):
        env_config.validate_shipping_env_keys({**base_raw, "environments": ["PROD"]})
    with pytest.raises(shipping.ShippingError, match="unique"):
        env_config.validate_shipping_env_keys(
            {**base_raw, "environments": ["local", "local", "production"]}
        )
    with pytest.raises(shipping.ShippingError, match='must include "local"'):
        env_config.validate_shipping_env_keys(
            {**base_raw, "environments": ["staging", "production"]}
        )
    env_config.validate_shipping_env_keys(
        {**base_raw, "environments": ["local", "staging"]}
    )
    with pytest.raises(shipping.ShippingError, match="stay inside the repository"):
        env_config.validate_shipping_env_keys(
            {**base_raw, "config_owners": ["../outside.ts"]}
        )
    with pytest.raises(shipping.ShippingError, match="cannot use '\\*\\*'"):
        env_config.validate_shipping_env_keys(
            {**base_raw, "config_owners": ["apps/**/config.ts"]}
        )
    with pytest.raises(shipping.ShippingError, match="whole repository"):
        env_config.validate_shipping_env_keys({**base_raw, "config_owners": ["*"]})


def test_cli_command_reports_inactive_clean_and_findings(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    script = Path(__file__).resolve().parents[1] / ".hooks/hard-eng.py"
    typed = subprocess.run(
        [sys.executable, "-B", str(script), "env-config"],
        capture_output=True,
        text=True,
        check=False,
    )
    assert (typed.returncode, typed.stdout.split()[:2]) == (
        0,
        ["HE-ENV-CONFIG:", "inactive"],
    )

    _init_git(tmp_path)
    _write(tmp_path, "src/index.ts", "export const x = 1;\n")
    _commit_all(tmp_path)
    assert env_config.env_config_command(tmp_path) == 0
    assert "inactive" in capsys.readouterr().out
    _deploy_workflow(tmp_path, "production")
    assert env_config.env_config_command(tmp_path) == 1
    assert _deploys("production") in capsys.readouterr().out

    _make_clean_hosted_repo(tmp_path)
    assert env_config.env_config_command(tmp_path) == 0
    assert "HE-ENV-CONFIG: clean." in capsys.readouterr().out

    _write(tmp_path, "src/app.ts", "export const bad = process.env.SECRET_X;\n")
    assert env_config.env_config_command(tmp_path) == 1
    assert "HE-ENV-CONFIG:" in capsys.readouterr().out


def test_quick_check_skips_inactive_runs_full_on_config_and_added_lines_on_source(
    tmp_path: Path,
) -> None:
    _init_git(tmp_path)
    _write(tmp_path, "src/app.ts", "export const x = process.env.ANY;\n")
    _commit_all(tmp_path)
    env_config.env_config_quick_check(
        tmp_path,
        {"src/app.ts": [(1, "export const x = process.env.ANY;")]},
        {"src/app.ts"},
    )

    _make_clean_hosted_repo(tmp_path)
    _deploy_workflow(tmp_path, "staging")
    env_config.env_config_quick_check(
        tmp_path, {"hard-eng.gates.json": [(1, "{}")]}, {"hard-eng.gates.json"}
    )
    _write(
        tmp_path,
        "src/app.ts",
        "export const old = process.env.OLD_VAR;\nexport const ok = 1;\n",
    )
    env_config.env_config_quick_check(
        tmp_path, {"src/app.ts": [(2, "export const ok = 1;")]}, {"src/app.ts"}
    )
    with pytest.raises(ValueError, match="src/app.ts:1 reads environment variables"):
        env_config.env_config_quick_check(
            tmp_path,
            {"src/app.ts": [(1, "export const old = process.env.OLD_VAR;")]},
            {"src/app.ts"},
        )
    _write(tmp_path, "environments/production.json", "{}\n")
    with pytest.raises(ValueError, match="must not be empty"):
        env_config.env_config_quick_check(
            tmp_path,
            {"environments/production.json": [(1, "{}")]},
            {"environments/production.json"},
        )


def test_change_size_protects_environments_and_whole_project_enforces_gate(
    tmp_path: Path,
) -> None:
    assert change_size._is_protected(change_size.PurePosixPath("environments"))
    assert change_size._is_protected(
        change_size.PurePosixPath("environments/production.json")
    )
    _make_clean_hosted_repo(tmp_path)
    _write(tmp_path, "src/app.ts", "export const leak = process.env.API_URL;\n")
    _commit_all(tmp_path, "bad read")
    with pytest.raises(ValueError, match="HE-ENV-CONFIG:"):
        whole_project.validate_whole_project(tmp_path)


def test_all_six_modules_import_with_bare_stdlib_and_shipping_stays_lazy() -> None:
    hooks_dir = Path(__file__).resolve().parents[1] / ".hooks"
    modules = (
        "env_config",
        "env_config_values",
        "env_config_parity",
        "env_config_dotenv",
        "env_config_reads",
        "env_config_scan",
    )
    for mod in modules:
        cmd = [
            sys.executable,
            "-B",
            "-S",
            "-c",
            f"import sys; sys.path.insert(0, {str(hooks_dir)!r}); __import__({mod!r})",
        ]
        result = subprocess.run(cmd, capture_output=True, text=True, check=False)
        assert result.returncode == 0, result.stderr
    check_shipping = [
        sys.executable,
        "-B",
        "-S",
        "-c",
        (
            f"import sys; sys.path.insert(0, {str(hooks_dir)!r}); "
            "import shipping; "
            "assert not [m for m in sys.modules if m.startswith('env_config')]"
        ),
    ]
    result = subprocess.run(check_shipping, capture_output=True, text=True, check=False)
    assert result.returncode == 0, result.stderr


def _head(root: Path) -> str:
    return subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=root, text=True
    ).strip()


def test_a_tracked_host_config_marks_production(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    import local_stack_setup

    sources = [
        ("vercel.json", '{"cleanUrls": true}\n', "vercel.json"),
        ("apps/web/vercel.json", '{"cleanUrls": true}\n', "apps/web/vercel.json"),
        ("wrangler.toml", 'name = "worker"\n', "wrangler.toml"),
        ("wrangler.json", '{"name": "worker"}\n', "wrangler.json"),
        ("wrangler.jsonc", '{"name": "worker"}\n', "wrangler.jsonc"),
        (
            "appwrite.json",
            '{"projectId": "demo", "functions": [{"$id": "fn1"}]}\n',
            "appwrite.json",
        ),
        (
            "appwrite.config.json",
            '{"projectId": "demo", "sites": [{"$id": "web"}]}\n',
            "appwrite.config.json",
        ),
        ("codemagic.yaml", "workflows:\n  release: {}\n", "codemagic.yaml"),
        ("scripts/installer.iss", "[Setup]\nAppName=App\n", "scripts/installer.iss"),
        (
            "installer/test_runner.iss",
            "[Setup]\nAppName=App\n",
            "installer/test_runner.iss",
        ),
        (
            ".github/workflows/notarize.yml",
            "on: push\njobs:\n  sign:\n    runs-on: macos-latest\n    steps:\n      - run: xcrun notarytool submit app.zip\n",
            ".github/workflows/notarize.yml: job `sign`",
        ),
        (
            ".gitlab-ci.yml",
            "notarize:\n  script:\n    - xcrun notarytool submit app.zip\n",
            ".gitlab-ci.yml: job `notarize`",
        ),
        (
            ".gitlab-ci.yml",
            "notarize:\n  script:\n  - xcrun notarytool submit app.zip\n",
            ".gitlab-ci.yml: job `notarize`",
        ),
    ]
    for idx, (rel, body, expected_where) in enumerate(sources):
        repo = tmp_path / f"src_{idx}"
        repo.mkdir()
        _init_git(repo)
        _write(repo, rel, body)
        _commit_all(repo)
        findings = env_config.env_config_findings(repo)
        assert any(
            f"{expected_where} deploys to the production environment" in f
            for f in findings
        ), (rel, findings)
        assert any("environments/local.json:1 is missing" in f for f in findings)
        assert any("environments/production.json:1 is missing" in f for f in findings)

    vercel_repo = tmp_path / "src_0"
    _write(
        vercel_repo,
        "hard-eng.debt.json",
        '{"version": 1, "gates": {}, "rules": {}, "schedules": [], "pending": "x"}',
    )
    _commit_all(vercel_repo, "pending")
    with pytest.raises(ValueError, match="vercel.json deploys to the production"):
        whole_project.validate_whole_project(vercel_repo)

    local_stack_setup.plan_local_stack(vercel_repo, {})
    assert "Sentry setup pending: vercel.json deploys" in capsys.readouterr().err
    _write(vercel_repo, ".gitignore", ".env.local\n.env.*.local\n")
    _write(
        vercel_repo,
        "environments/local.json",
        json.dumps({"sentry": {"dsn": None, "environment": "local"}}),
    )
    _write(
        vercel_repo,
        "environments/production.json",
        json.dumps({"sentry": {"dsn": SENTRY_DSN, "environment": "production"}}),
    )
    _commit_all(vercel_repo, "add env")
    assert env_config.env_config_findings(vercel_repo) == []
    local_stack_setup.plan_local_stack(vercel_repo, {})
    assert "Sentry setup pending:" not in capsys.readouterr().err

    plain = tmp_path / "no_git"
    plain.mkdir()
    _write(plain, "vercel.json", '{"cleanUrls": true}\n')
    local_stack_setup.plan_local_stack(plain, {})
    assert "Sentry setup pending: vercel.json deploys" in capsys.readouterr().err


def test_ci_deploy_reader_handles_inline_maps_folded_names_ref_checks_and_github_job_ids() -> (
    None
):
    inline_release = (
        "on: push\njobs:\n  deploy:\n    runs-on: ubuntu-latest\n"
        "    environment: {name: release, url: https://staging.example.com}\n"
    )
    assert (
        env_config.deploy_environments({".github/workflows/d.yml": inline_release})
        == {}
    )
    inline_prod = inline_release.replace("name: release", "name: production")
    assert env_config.deploy_environments({".github/workflows/d.yml": inline_prod}) == {
        "production": ".github/workflows/d.yml: job `deploy`"
    }
    inline_comma = (
        "on: push\njobs:\n  deploy:\n    runs-on: ubuntu-latest\n"
        """    environment: {name: "${{ format('{0}-{1}', 'production', matrix.region) }}", url: https://staging.example.com}\n"""
    )
    assert env_config.deploy_environments(
        {".github/workflows/c.yml": inline_comma}
    ) == {"production": ".github/workflows/c.yml: job `deploy`"}
    inline_apostrophe = (
        "on: push\njobs:\n  deploy:\n    runs-on: ubuntu-latest\n"
        "    environment: {name: team's preview, url: https://staging.example.com}\n"
    )
    assert (
        env_config.deploy_environments({".github/workflows/a.yml": inline_apostrophe})
        == {}
    )

    folded = (
        "on: push\njobs:\n  ship:\n    runs-on: ubuntu-latest\n"
        "    environment:\n      name: >-\n        production\n"
    )
    assert env_config.deploy_environments({".github/workflows/f.yml": folded}) == {
        "production": ".github/workflows/f.yml: job `ship`"
    }

    ref_check = (
        "on: push\njobs:\n  deploy:\n    runs-on: ubuntu-latest\n"
        "    environment: ${{ github.ref == 'refs/heads/staging' && 'preview' || 'production' }}\n"
    )
    assert env_config.deploy_environments({".github/workflows/r.yml": ref_check}) == {
        "production": ".github/workflows/r.yml: job `deploy`"
    }

    gh_job_id = (
        "on: push\njobs:\n  default:\n    runs-on: ubuntu-latest\n"
        "    environment: production\n"
    )
    assert env_config.deploy_environments({".github/workflows/g.yml": gh_job_id}) == {
        "production": ".github/workflows/g.yml: job `default`"
    }


def test_quick_check_skips_recorded_env_config_debt_and_unrelated_rules(
    tmp_path: Path,
) -> None:
    _make_clean_hosted_repo(tmp_path)
    _write(tmp_path, ".gitignore", "node_modules/\n")
    _write(tmp_path, "src/app.ts", "export const old = process.env.OLD_VAR;\n")
    _commit_all(tmp_path, "legacy env config")
    rules = {
        key: dict(found) for key, found in debt_rules.rule_lines(tmp_path, None).items()
    }
    rules["HE-ENV-CONFIG"]["src/removed.ts:N reads environment variables"] = 1
    rules["HE-UI-SOURCE"] = {
        "app/page.tsx:N: a colour typed in the file (#fff). Use a token.": 1
    }
    _write(
        tmp_path,
        "hard-eng.debt.json",
        json.dumps({"version": 1, "gates": {}, "rules": rules}),
    )
    _commit_all(tmp_path, "record debt")
    base = _head(tmp_path)
    _write(tmp_path, ".gitignore", "node_modules/\ndist/\n")

    comments.validate_rules(tmp_path, base, full=False)
    blocks = whole_project.whole_blocks(tmp_path, None, {}, base)
    assert any("HE-DEBT-SHRINK-ONLY" in block for block in blocks)

    _write(
        tmp_path,
        "hard-eng.debt.json",
        json.dumps({"version": 1, "pending": "update", "gates": {}, "rules": {}}),
    )
    comments.validate_rules(tmp_path, base, full=False)


def test_quick_check_still_refuses_new_env_reads_unrecorded_hits_and_secrets_with_debt(
    tmp_path: Path,
) -> None:
    _make_clean_hosted_repo(tmp_path)
    _write(tmp_path, "src/app.ts", "export const old = process.env.OLD_VAR;\n")
    spaced = "Sources/Network Clients/Client.swift"
    _write(tmp_path, spaced, 'let old = ProcessInfo.processInfo.environment["OLD"]\n')
    _commit_all(tmp_path, "legacy reads")
    rules = {
        key: dict(found) for key, found in debt_rules.rule_lines(tmp_path, None).items()
    }
    _write(
        tmp_path,
        "hard-eng.debt.json",
        json.dumps({"version": 1, "gates": {}, "rules": rules}),
    )
    _commit_all(tmp_path, "record debt")
    base = _head(tmp_path)
    prod = (tmp_path / "environments/production.json").read_text(encoding="utf-8")
    gi = (tmp_path / ".gitignore").read_text(encoding="utf-8")

    _write(tmp_path, ".gitignore", gi + "dist/\n")
    _write(
        tmp_path,
        "src/app.ts",
        "export const old = process.env.OLD_VAR;\nexport const bad = process.env.NEW_VAR;\n",
    )
    with pytest.raises(ValueError, match=r"src/app\.ts:2") as err:
        comments.validate_rules(tmp_path, base, full=False)
    assert "src/app.ts:1" not in str(err.value)

    _write(tmp_path, ".gitignore", gi)
    with pytest.raises(ValueError, match=r"src/app\.ts:2"):
        comments.validate_rules(tmp_path, base, full=False)

    _write(tmp_path, "src/app.ts", "export const old = process.env.OLD_VAR;\n")
    _write(tmp_path, spaced, 'let next = ProcessInfo.processInfo.environment["NEW"]\n')
    with pytest.raises(ValueError, match=r"Sources/Network Clients/Client\.swift:1"):
        comments.validate_rules(tmp_path, base, full=False)
    with pytest.raises(ValueError, match=r"Sources/Network Clients/Client\.swift:1"):
        comments.validate_rules(tmp_path, base, full=True)
    _write(tmp_path, spaced, 'let old = ProcessInfo.processInfo.environment["OLD"]\n')

    prod_data = json.loads(prod)
    _write(
        tmp_path,
        "environments/production.json",
        json.dumps({**prod_data, "apiUrl": ""}, indent=2) + "\n",
    )
    with pytest.raises(ValueError, match="leaves apiUrl blank") as blank_err:
        comments.validate_rules(tmp_path, base, full=False)
    assert "src/app.ts:1" not in str(blank_err.value)

    secret_form = (
        "environments/production.json:N stores secret key apiSecret; "
        "move secrets to CI or gitignored .env.local"
    )
    forged = {"HE-ENV-CONFIG": {**rules["HE-ENV-CONFIG"], secret_form: 1}}
    _write(
        tmp_path,
        "environments/production.json",
        json.dumps({**prod_data, "apiSecret": "plain-placeholder"}, indent=2) + "\n",
    )
    _write(
        tmp_path,
        "hard-eng.debt.json",
        json.dumps({"version": 1, "gates": {}, "rules": forged}),
    )
    with pytest.raises(ValueError, match="stores secret key apiSecret"):
        comments.validate_rules(tmp_path, base, full=False)

    _write(
        tmp_path,
        "hard-eng.debt.json",
        json.dumps({"version": 1, "pending": "update", "gates": {}, "rules": {}}),
    )
    with pytest.raises(ValueError, match="stores secret key apiSecret"):
        comments.validate_rules(tmp_path, base, full=False)
    _write(tmp_path, "environments/production.json", prod)
    _write(tmp_path, ".env.local", "FOO=bar\n")
    subprocess.run(["git", "add", "-f", ".env.local"], cwd=tmp_path, check=True)
    with pytest.raises(ValueError, match="must stay untracked"):
        comments.validate_rules(tmp_path, base, full=False)


def test_existing_debt_env_blocks_new_hardcoded_url_on_untouched_source(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from unittest import mock

    import debt
    import debt_update
    import env_config_values
    import test_update_pr_refusal as upr
    from conftest import commit, git
    from test_debt_schedule import updated

    upr.setup_deploy_predebt(project)
    (project / ".hooks/tool_setup.py").write_text(
        "TOOL_VERSIONS: dict[str, str] = {}\n"
    )
    (project / "src").mkdir(exist_ok=True)
    (project / "src/api.py").write_text('API_URL = "https://api.example.com/v1"\n')
    (project / debt.DEBT_FILE).write_text(upr.debt_json([(12, 0)]))
    main = commit(project, "base with existing hardcoded URL")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project, "b" * 40)
    (project / debt.DEBT_FILE).write_text(upr.debt_json([(12, 0)]))
    commit(project, "Update Hard Eng")
    local, prod_old, prod_new = (
        '{"apiUrl": "http://localhost:3000", "sentry": {"dsn": null, "environment": "local"}}\n',
        '{"apiUrl": "https://api.example.com/v1", "sentry": {"dsn": "https://abc@o1.ingest.sentry.io/42", "environment": "production"}}\n',
        '{"apiUrl": "https://next.example.com/v1", "sentry": {"dsn": "https://abc@o1.ingest.sentry.io/42", "environment": "production"}}\n',
    )
    upr.write_env_plan(project, local, prod_old)
    commit(project, "Copy base hardcoded URL into companion env JSON")
    with monkeypatch.context() as patched:
        patched.setattr(
            env_config_values,
            "load_base_envs",
            mock.Mock(side_effect=AssertionError("read base envs without suppression")),
        )
        with pytest.raises(ValueError, match="src/api.py:1 hard-codes apiUrl"):
            debt.checked_rules(project, main, False, True, None)
    assert upr.record_env_lint(project)[0] == 0
    rec = debt.load_record(project)
    assert rec is not None and "HE-ENV-CONFIG" in rec.rules
    assert rec.schedules[0] == (12, 1)
    with pytest.raises(ValueError, match="HE-DEBT-SHRINK-ONLY"):
        debt.require_shrink(project, main, full=True)
    with pytest.raises(ValueError, match="HE-DEBT-SHRINK-ONLY"):
        debt_update.judge_update(project, main, ([upr.ENV_LINT], []), (set(), {}))
    git(project, "switch", "-qf", "main")
    git(project, "branch", "-D", "hard-eng/update")
    (project / "src/api.py").write_text(
        'OLD_URL = "https://api.example.com/v1"\nNEW_URL = "https://next.example.com/v1"\n'
    )
    upr.write_env_plan(project, local, prod_old)
    hit = "src/api.py:N hard-codes apiUrl from environments/production.json; read it from the config owner"
    shift_debt = upr.debt_json([(13, 0)], extra_rules={"HE-ENV-CONFIG": {hit: 1}})
    (project / debt.DEBT_FILE).write_text(shift_debt)
    shift_base = commit(project, "base with recorded hardcoded URL on line 1")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project, "b" * 40)
    (project / debt.DEBT_FILE).write_text(shift_debt)
    commit(project, "Update Hard Eng")
    upr.write_env_plan(project, local, prod_new)
    commit(project, "Shift hardcoded URL finding from line 1 to line 2")
    with pytest.raises(ValueError, match="src/api.py:2 hard-codes apiUrl"):
        debt.checked_rules(project, shift_base, False, True, None)


def test_existing_debt_env_blocks_waiting_base_unchanged_gate_and_sole_delete(
    project: Path,
) -> None:
    import debt
    import debt_update
    from conftest import commit, git
    from gate_config import Group
    from test_debt_schedule import updated
    from test_update_pr_refusal import debt_json, setup_deploy_predebt, write_env_plan

    setup_deploy_predebt(project)
    (project / ".hooks/tool_setup.py").write_text(
        "TOOL_VERSIONS: dict[str, str] = {}\n"
    )
    env_gate: Group = {
        "path": ".",
        "checks": [
            {
                "name": "env-lint",
                "role": "lint",
                "command": ["ruff", "check", "environments"],
            }
        ],
    }
    gates_doc = json.loads((project / "hard-eng.gates.json").read_text())
    gates_doc["shared"] = [env_gate["checks"][0]]
    (project / "hard-eng.gates.json").write_text(json.dumps(gates_doc))
    (project / debt.DEBT_FILE).write_text(debt_json([(12, 0)], 0, pending="main"))
    waiting_base = commit(project, "base holding waiting mark and env-scoped lint gate")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project, "b" * 40)
    commit(project, "Update Hard Eng")
    write_env_plan(project)
    commit(project, "Add clean environment configs")
    env_found = {"./env-lint": "environments/local.json:1:1: E1 bad\n"}
    assert debt_update.update_run(project, [env_gate], waiting_base) == []
    assert debt.record(project, [env_gate], {"./env-lint"}, env_found, update=True) == 0
    kept = debt.load_record(project)
    assert kept is not None and "./env-lint" not in kept.gates
    smuggled = json.loads((project / debt.DEBT_FILE).read_text())
    smuggled["gates"] = {"./env-lint": {"environments/local.json:N:N: EN bad": 1}}
    smuggled["schedules"] = [{"total": 12, "prs": 0}, {"total": 1, "prs": 0}]
    (project / debt.DEBT_FILE).write_text(json.dumps(smuggled))
    with pytest.raises(ValueError, match="did not change"):
        debt.require_shrink(project, waiting_base, full=True)
    with pytest.raises(ValueError, match="HE-DEBT-SHRINK-ONLY"):
        debt_update.judge_update(
            project, waiting_base, ([env_gate], [env_gate]), ({"./env-lint"}, env_found)
        )
    git(project, "switch", "-qf", "main")
    git(project, "branch", "-D", "hard-eng/update")
    (project / "codemagic.yaml").unlink()
    (project / "app/blog/[slug]/page2.py").write_text("value0 = 0\n")
    sole_text = debt_json([(1, 0)], 1, include_marker=False)
    (project / debt.DEBT_FILE).write_text(sole_text)
    sole_base = commit(project, "base holding sole debt for deletion check")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project, "b" * 40)
    (project / debt.DEBT_FILE).unlink()
    commit(project, "Sole update deletes base debt file")
    with pytest.raises(ValueError, match="keeps each schedule"):
        debt_update.judge_update(project, sole_base, ([], []), (set(), {}))


def assert_existing_debt_non_env_refused(
    project: Path, main: str, env_tip: str, recorded_tip: str
) -> None:
    import debt
    from conftest import commit, git
    from test_update_pr_refusal import debt_json

    schema = '{"type": "object"}\n'
    for reset_to, rel, body, match in (
        (recorded_tip, "lib/app.dart", "void main() {}\n", "at most 10 lines"),
        (recorded_tip, "environments/env.schema.json", schema, "at most 10 lines"),
        (f"{env_tip}~1", "environments/env.schema.json", schema, "HE-DEBT-SHRINK-ONLY"),
        (
            f"{env_tip}~1",
            "features/plan-only/PLAN.md",
            "# Plan\n\nStatus: Complete\n",
            "HE-DEBT-SHRINK-ONLY",
        ),
    ):
        git(project, "reset", "--hard", "-q", reset_to)
        path = project / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(body)
        commit(project, f"add {rel}")
        assert debt_change.judged_update(project, main) is False
        with pytest.raises(ValueError, match=match):
            debt.require_shrink(project, main, full=True)
    (project / debt.DEBT_FILE).write_text(debt_json([(12, 0)], pending="main"))
    debt.require_shrink(project, main, full=False)
