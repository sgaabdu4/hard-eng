"""Deterministic anti-waste gate hygiene, dependency graph and CI workflow checks."""

import json
import sys
from pathlib import Path

import pytest
from ci_cache import mise_token_hits, playwright_install_messages, report_cache_problems
from conftest import SOURCE, commit, init
from gate_config import (
    Gate,
    GateConfig,
    Group,
    parse_config,
    repository_files,
    validate_required_checks,
)
from gate_hygiene import validate_gate_hygiene
from project_setup import native_typecheck
from whole_project import validate_whole_project


def _gate(name: str, command: list[str], role: str = "") -> Gate:
    entry: Gate = {"name": name, "command": command}
    if role:
        entry["role"] = role
    return entry


def _js_base_checks(
    types_cmd: list[str] | None = None,
    extra: list[Gate] | None = None,
) -> list[Gate]:
    checks: list[Gate] = [
        _gate("types", types_cmd or ["tsc", "--noEmit", "--strict"], "types"),
        _gate("lint", ["biome", "ci", "."], "format-lint"),
        *(extra or []),
    ]
    return checks


def _script_lint_config() -> GateConfig:
    return {
        "packages": [
            {
                "path": ".",
                "checks": [
                    _gate("format-lint", ["biome", "ci", "."]),
                    _gate("script-lint", ["bun", "run", "lint"]),
                ],
            }
        ],
        "shared": [],
    }


def _js_workspace_root_group(*, recursive_freshness: bool) -> Group:
    fresh_cmd = ["bun", "outdated", "--minimum-release-age=172800"]
    if recursive_freshness:
        fresh_cmd.append("-r")
    return {
        "path": ".",
        "checks": [
            _gate("root-lock", ["bun", "install", "--frozen-lockfile"], "lockfiles"),
            _gate(
                "root-osv",
                ["osv-scanner", "scan", "source", "--lockfile=bun.lock"],
                "vulnerabilities",
            ),
            _gate("root-fresh", fresh_cmd, "freshness"),
        ],
    }


def _workflow_repo(tmp_path: Path, name: str, content: str) -> Path:
    root = tmp_path / "repo"
    init(root)
    (root / "README.md").write_text("fixture\n")
    wf = root / ".github/workflows" / name
    wf.parent.mkdir(parents=True, exist_ok=True)
    wf.write_text(content)
    commit(root, "workflow")
    return root


def test_duplicate_gate_names_in_same_group_are_refused(tmp_path: Path) -> None:
    (tmp_path / "a").mkdir()
    (tmp_path / "b").mkdir()
    same_pkg: GateConfig = {
        "packages": [
            {
                "path": "a",
                "checks": [
                    _gate("lint", ["ruff", "check", "src"]),
                    _gate("lint", ["ruff", "format", "--check", "src"]),
                ],
            }
        ],
        "shared": [],
    }
    with pytest.raises(ValueError, match=r"a: duplicate gate name `lint`"):
        validate_gate_hygiene(tmp_path, same_pkg, set())

    same_shared: GateConfig = {
        "packages": [],
        "shared": [
            _gate("scan", ["gitleaks", "dir", "."]),
            _gate("scan", ["gitleaks", "git", "."]),
        ],
    }
    with pytest.raises(ValueError, match=r"shared: duplicate gate name `scan`"):
        validate_gate_hygiene(tmp_path, same_shared, set())

    distinct_groups: GateConfig = {
        "packages": [
            {"path": "a", "checks": [_gate("tests", ["pytest", "tests/a"])]},
            {"path": "b", "checks": [_gate("tests", ["pytest", "tests/b"])]},
        ],
        "shared": [],
    }
    validate_gate_hygiene(tmp_path, distinct_groups, set())


def test_duplicate_gate_commands_including_uvx_and_script_expansion_are_refused(
    tmp_path: Path,
) -> None:
    (tmp_path / "apps/web").mkdir(parents=True)
    (tmp_path / "package.json").write_text(
        json.dumps({"scripts": {"lint": "biome ci ."}})
    )
    (tmp_path / "apps/web/package.json").write_text(
        json.dumps({"scripts": {"check": "biome ci ."}})
    )

    direct_dup: GateConfig = {
        "packages": [{"path": ".", "checks": [_gate("a", ["ruff", "check", "."])]}],
        "shared": [_gate("b", ["ruff", "check", "."])],
    }
    with pytest.raises(ValueError, match=r"shared: gate `b` duplicates `\./a`"):
        validate_gate_hygiene(tmp_path, direct_dup, set())

    uvx_dup: GateConfig = {
        "packages": [
            {
                "path": ".",
                "checks": [
                    _gate("first", ["uvx", "ruff@latest", "check", "."]),
                    _gate("second", ["ruff", "check", "."]),
                ],
            }
        ],
        "shared": [],
    }
    with pytest.raises(ValueError, match=r"gate `second` duplicates `\./first`"):
        validate_gate_hygiene(tmp_path, uvx_dup, set())

    with pytest.raises(
        ValueError, match=r"gate `script-lint` duplicates `\./format-lint`"
    ):
        validate_gate_hygiene(tmp_path, _script_lint_config(), set())

    cwd_dup: GateConfig = {
        "packages": [
            {"path": "apps/web", "checks": [_gate("web-lint", ["biome", "ci", "."])]}
        ],
        "shared": [
            _gate("root-web-lint", ["bun", "--cwd=apps/web", "run", "check"]),
        ],
    }
    with pytest.raises(
        ValueError, match=r"gate `root-web-lint` duplicates `apps/web/web-lint`"
    ):
        validate_gate_hygiene(tmp_path, cwd_dup, set())


@pytest.mark.parametrize("hook", ["prelint", "postlint"])
def test_package_scripts_with_lifecycle_hooks_are_not_conflated_with_direct_commands(
    tmp_path: Path, hook: str
) -> None:
    (tmp_path / "package.json").write_text(
        json.dumps({"scripts": {"lint": "biome ci .", hook: "bun run codegen"}})
    )
    validate_gate_hygiene(tmp_path, _script_lint_config(), set())


def test_distinct_cwds_and_pinned_uvx_versions_are_not_duplicate_commands(
    tmp_path: Path,
) -> None:
    for name in ("apps/a", "apps/b"):
        (tmp_path / name).mkdir(parents=True)
    config: GateConfig = {
        "packages": [
            {
                "path": "apps/a",
                "checks": [
                    _gate("lint", ["biome", "ci", "."]),
                    _gate("ruff-pinned", ["uvx", "ruff@0.9.0", "check", "."]),
                    _gate("ruff-plain", ["ruff", "check", "."]),
                ],
            },
            {"path": "apps/b", "checks": [_gate("lint", ["biome", "ci", "."])]},
        ],
        "shared": [],
    }
    validate_gate_hygiene(tmp_path, config, set())


@pytest.mark.parametrize(
    ("types_cmd", "pt_cmd"),
    [
        (["tsc", "--noEmit", "--strict"], ["bun", "run", "typecheck"]),
        (["tsgo", "--noEmit", "--strict"], ["bun", "run", "typecheck"]),
        (["tsc", "--noEmit", "--strict"], ["tsc", "--noEmit"]),
        (["tsc", "--noEmit", "--strict"], ["bun", "x", "tsc", "--noEmit"]),
    ],
    ids=["tsc-script", "tsgo-script", "tsc-direct", "tsc-bun-x"],
)
def test_subsumed_plain_tsc_no_emit_project_typecheck_is_refused(
    tmp_path: Path, types_cmd: list[str], pt_cmd: list[str]
) -> None:
    (tmp_path / "package.json").write_text(
        json.dumps({"scripts": {"typecheck": "tsc --noEmit"}})
    )
    checks = _js_base_checks(
        types_cmd, [_gate("project-typecheck", pt_cmd, "project-typecheck")]
    )
    config: GateConfig = {
        "packages": [{"path": ".", "language": "javascript", "checks": checks}],
        "shared": [],
    }
    with pytest.raises(ValueError, match="subsumed by strict `types`"):
        validate_gate_hygiene(tmp_path, config, {(".", "javascript")})
    assert native_typecheck({"typecheck": "tsc --noEmit"}, checks) is True


@pytest.mark.parametrize(
    ("scripts", "types_cmd", "pt_cmd"),
    [
        (
            {"typecheck": "tsc --noEmit", "pretypecheck": "node gen.mjs"},
            ["tsc", "--noEmit", "--strict"],
            ["bun", "run", "typecheck"],
        ),
        (
            {"typecheck": "tsc --noEmit", "posttypecheck": "node verify.mjs"},
            ["tsc", "--noEmit", "--strict"],
            ["bun", "run", "typecheck"],
        ),
        (
            {"typecheck": "tsc -p tsconfig.app.json --noEmit"},
            ["tsc", "--noEmit", "--strict"],
            ["bun", "run", "typecheck"],
        ),
        (
            {"typecheck": "tsc --build"},
            ["tsc", "--noEmit", "--strict"],
            ["bun", "run", "typecheck"],
        ),
        (
            {"typecheck": "tsc --noEmit"},
            ["tsc", "-p", "tsconfig.strict.json", "--noEmit", "--strict"],
            ["bun", "run", "typecheck"],
        ),
        (
            {"typecheck": "tsc --noEmit"},
            ["tsc", "--noEmit", "--strict"],
            ["bun", "--cwd=sub", "run", "typecheck"],
        ),
    ],
    ids=[
        "pretypecheck-hook",
        "posttypecheck-hook",
        "project-flag",
        "build-flag",
        "types-custom-project",
        "different-cwd",
    ],
)
def test_distinct_project_typecheck_configurations_are_allowed(
    tmp_path: Path,
    scripts: dict[str, str],
    types_cmd: list[str],
    pt_cmd: list[str],
) -> None:
    (tmp_path / "package.json").write_text(json.dumps({"scripts": scripts}))
    (tmp_path / "sub").mkdir()
    (tmp_path / "sub/package.json").write_text(json.dumps({"scripts": scripts}))
    checks = _js_base_checks(
        types_cmd, [_gate("project-typecheck", pt_cmd, "project-typecheck")]
    )
    config: GateConfig = {
        "packages": [{"path": ".", "language": "javascript", "checks": checks}],
        "shared": [],
    }
    validate_gate_hygiene(tmp_path, config, {(".", "javascript")})


@pytest.mark.parametrize(
    ("role", "child_cmd"),
    [
        ("lockfiles", ["bun", "install", "--frozen-lockfile"]),
        (
            "vulnerabilities",
            ["osv-scanner", "scan", "source", "--lockfile=bun.lock"],
        ),
        ("freshness", ["bun", "outdated", "--minimum-release-age=172800"]),
    ],
)
def test_redundant_js_workspace_child_service_gates_are_refused(
    tmp_path: Path, role: str, child_cmd: list[str]
) -> None:
    (tmp_path / "package.json").write_text(
        json.dumps({"private": True, "workspaces": ["packages/*"]})
    )
    (tmp_path / "bun.lock").write_text("{}\n")
    (tmp_path / "packages/web").mkdir(parents=True)
    (tmp_path / "packages/web/package.json").write_text(json.dumps({"name": "web"}))
    config: GateConfig = {
        "packages": [
            _js_workspace_root_group(recursive_freshness=True),
            {
                "path": "packages/web",
                "language": "javascript",
                "checks": [_gate(f"web-{role}", child_cmd, role)],
            },
        ],
        "shared": [],
    }
    manifests = {(".", "javascript"), ("packages/web", "javascript")}
    with pytest.raises(ValueError, match=rf"packages/web: redundant {role} gate"):
        validate_gate_hygiene(tmp_path, config, manifests)


def test_workspace_child_exemptions_pass_hygiene(tmp_path: Path) -> None:
    (tmp_path / "package.json").write_text(
        json.dumps(
            {"private": True, "workspaces": ["packages/*", "!packages/standalone"]}
        )
    )
    (tmp_path / "bun.lock").write_text("{}\n")
    for rel in ("packages/own-lock", "packages/custom", "packages/standalone"):
        (tmp_path / rel).mkdir(parents=True)
        (tmp_path / rel / "package.json").write_text(json.dumps({"name": rel}))
    (tmp_path / "packages/own-lock/bun.lock").write_text("{}\n")

    config: GateConfig = {
        "packages": [
            _js_workspace_root_group(recursive_freshness=False),
            {
                "path": "packages/own-lock",
                "language": "javascript",
                "checks": [
                    _gate(
                        "own-lock", ["bun", "install", "--frozen-lockfile"], "lockfiles"
                    ),
                    _gate(
                        "own-osv",
                        ["osv-scanner", "scan", "source", "--lockfile=bun.lock"],
                        "vulnerabilities",
                    ),
                ],
            },
            {
                "path": "packages/custom",
                "language": "javascript",
                "checks": [
                    _gate(
                        "custom-audit",
                        [sys.executable, "-c", "_ = 1"],
                        "vulnerabilities",
                    ),
                    _gate(
                        "child-fresh-no-r",
                        ["bun", "outdated", "--minimum-release-age=172800"],
                        "freshness",
                    ),
                ],
            },
            {
                "path": "packages/standalone",
                "language": "javascript",
                "checks": [
                    _gate(
                        "standalone-lock",
                        ["bun", "install", "--frozen-lockfile"],
                        "lockfiles",
                    ),
                ],
            },
        ],
        "shared": [],
    }
    manifests = {
        (".", "javascript"),
        ("packages/own-lock", "javascript"),
        ("packages/custom", "javascript"),
        ("packages/standalone", "javascript"),
    }
    validate_gate_hygiene(tmp_path, config, manifests)


def test_redundant_python_and_deno_workspace_child_services_are_refused(
    tmp_path: Path,
) -> None:
    py_root = tmp_path / "py"
    (py_root / "packages/lib").mkdir(parents=True)
    (py_root / "pyproject.toml").write_text(
        '[project]\nname="root"\n[tool.uv.workspace]\nmembers=["packages/*"]\n'
    )
    (py_root / "uv.lock").write_text("version = 1\n")
    (py_root / "packages/lib/pyproject.toml").write_text('[project]\nname="lib"\n')
    py_cfg: GateConfig = {
        "packages": [
            {
                "path": ".",
                "language": "python",
                "checks": [_gate("root-lock", ["uv", "sync", "--locked"], "lockfiles")],
            },
            {
                "path": "packages/lib",
                "language": "python",
                "checks": [_gate("lib-lock", ["uv", "sync", "--locked"], "lockfiles")],
            },
        ],
        "shared": [],
    }
    with pytest.raises(ValueError, match="packages/lib: redundant lockfiles gate"):
        validate_gate_hygiene(
            py_root, py_cfg, {(".", "python"), ("packages/lib", "python")}
        )

    deno_root = tmp_path / "deno"
    (deno_root / "svc").mkdir(parents=True)
    (deno_root / "deno.json").write_text(json.dumps({"workspace": ["./svc"]}))
    (deno_root / "deno.lock").write_text("{}\n")
    (deno_root / "svc/deno.json").write_text(json.dumps({"name": "svc"}))
    deno_cfg: GateConfig = {
        "packages": [
            {
                "path": ".",
                "language": "deno",
                "checks": [
                    _gate(
                        "root-fresh",
                        ["deno", "outdated", "--latest", "-r"],
                        "freshness",
                    )
                ],
            },
            {
                "path": "svc",
                "language": "deno",
                "checks": [
                    _gate("svc-fresh", ["deno", "outdated", "--latest"], "freshness")
                ],
            },
        ],
        "shared": [],
    }
    with pytest.raises(ValueError, match="svc: redundant freshness gate"):
        validate_gate_hygiene(deno_root, deno_cfg, {(".", "deno"), ("svc", "deno")})


@pytest.mark.parametrize(
    ("packages", "pattern"),
    [
        (
            [
                {
                    "path": "app",
                    "language": "python",
                    "checks": [],
                    "depends_on": ["app"],
                }
            ],
            r"app: `depends_on` cannot list itself",
        ),
        (
            [
                {"path": "lib", "language": "python", "checks": [], "depends_on": []},
                {
                    "path": "app",
                    "language": "python",
                    "checks": [],
                    "depends_on": ["lib", "lib"],
                },
            ],
            r"app: duplicate entries in `depends_on`: `lib`",
        ),
        (
            [
                {"path": "lib", "language": "python", "checks": [], "depends_on": []},
                {
                    "path": "app",
                    "language": "python",
                    "checks": [],
                    "depends_on": ["ghost"],
                },
            ],
            r"app: unknown `depends_on` target: `ghost`",
        ),
        (
            [
                {"path": "a", "language": "python", "checks": [], "depends_on": ["b"]},
                {"path": "b", "language": "python", "checks": [], "depends_on": ["a"]},
            ],
            r"Non-JavaScript packages cannot form a `depends_on` cycle: `a`, `b`",
        ),
        (
            [
                {
                    "path": "core",
                    "language": "dart",
                    "checks": [],
                    "depends_on": ["ios"],
                },
                {
                    "path": "ios",
                    "language": "swift",
                    "checks": [],
                    "depends_on": ["core"],
                },
            ],
            r"Non-JavaScript packages cannot form a `depends_on` cycle: `core`, `ios`",
        ),
        (
            [
                {
                    "path": "api",
                    "language": "deno",
                    "checks": [],
                    "depends_on": ["worker"],
                },
                {
                    "path": "worker",
                    "language": "rust",
                    "checks": [],
                    "depends_on": ["api"],
                },
            ],
            r"Non-JavaScript packages cannot form a `depends_on` cycle: `api`, `worker`",
        ),
        (
            [
                {
                    "path": "a",
                    "language": "python",
                    "checks": [],
                    "depends_on": ["b"],
                },
                {
                    "path": "b",
                    "language": "python",
                    "checks": [],
                    "depends_on": ["a", "web"],
                },
                {
                    "path": "web",
                    "language": "javascript",
                    "checks": [],
                    "depends_on": ["a"],
                },
            ],
            r"Non-JavaScript packages cannot form a `depends_on` cycle: `a`, `b`",
        ),
    ],
    ids=[
        "self-dep",
        "duplicate-dep",
        "unknown-dep",
        "python-cycle",
        "dart-swift-cycle",
        "deno-rust-cycle",
        "non-js-subcycle-with-js",
    ],
)
def test_dependency_graph_refuses_invalid_edges_and_non_js_cycles_at_parse_time(
    packages: list[Group], pattern: str
) -> None:
    raw = json.dumps({"packages": packages, "shared": []})
    with pytest.raises(ValueError, match=pattern):
        parse_config(raw)


@pytest.mark.parametrize(
    "packages",
    [
        [
            {
                "path": "web",
                "language": "javascript",
                "checks": [],
                "depends_on": ["api"],
            },
            {
                "path": "api",
                "language": "javascript",
                "checks": [],
                "depends_on": ["web"],
            },
        ],
        [
            {"path": "web", "checks": [], "depends_on": ["api"]},
            {"path": "api", "checks": [], "depends_on": ["web"]},
        ],
        [
            {
                "path": "web",
                "language": "javascript",
                "checks": [],
                "depends_on": ["api"],
            },
            {"path": "api", "language": "python", "checks": [], "depends_on": ["web"]},
        ],
        [
            {"path": "lib", "language": "python", "checks": [], "depends_on": []},
            {"path": "app", "language": "python", "checks": [], "depends_on": ["lib"]},
        ],
    ],
    ids=["js-cycle", "unspecified-cycle", "mixed-js-python-cycle", "python-dag"],
)
def test_dependency_graph_allows_js_cycles_and_non_js_dags(
    packages: list[Group],
) -> None:
    parsed = parse_config(json.dumps({"packages": packages, "shared": []}))
    assert len(parsed["packages"]) == len(packages)


@pytest.mark.parametrize(
    ("run_block", "extra_env"),
    [
        ("mise install", ""),
        ("mise exec uv@latest -- pytest", ""),
        ("mise use python@3.12", ""),
        ("mise upgrade", ""),
        ("mise x -- bun test", ""),
        ("~/.local/bin/mise --no-config install", ""),
        ('bun x --package="$MISE_PACKAGE" mise --no-config install uv@latest', ""),
        ("mise install", "        env:\n          GH_TOKEN: ${{ github.token }}\n"),
        (
            "mise install",
            '        env:\n          GITHUB_TOKEN: ""\n',
        ),
        (
            "# GITHUB_TOKEN=fake\nmise install",
            "",
        ),
        (
            'mise_command=(bun x --package="$MISE_PACKAGE" mise)\n"${mise_command[@]}" --no-config install uv@latest',
            "",
        ),
    ],
    ids=[
        "install",
        "exec",
        "use",
        "upgrade",
        "x",
        "full-path",
        "bun-x-mise",
        "gh-token-only",
        "empty-github-token",
        "commented-token",
        "array-launcher",
    ],
)
def test_workflow_mise_run_step_without_token_is_blocked(
    tmp_path: Path, run_block: str, extra_env: str
) -> None:
    indented = "\n".join(f"          {line}" for line in run_block.splitlines())
    content = (
        "on: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n"
        f"      - name: Setup tools\n{extra_env}        run: |\n{indented}\n"
    )
    root = _workflow_repo(tmp_path, "ci.yml", content)
    with pytest.raises(ValueError, match=r"(?s)CI mise token:.*invokes mise without"):
        validate_whole_project(root)


@pytest.mark.parametrize(
    "content",
    [
        (
            "on: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n"
            "      - uses: jdx/mise-action@v2\n"
        ),
        (
            "on: push\nenv:\n  GITHUB_TOKEN: ${{ github.token }}\njobs:\n  build:\n"
            "    runs-on: ubuntu-latest\n    steps:\n      - run: mise install\n"
        ),
        (
            "on: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    env:\n"
            "      MISE_GITHUB_TOKEN: ${{ github.token }}\n    steps:\n      - run: mise exec -- pytest\n"
        ),
        (
            "on: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n"
            "      - env:\n          MISE_GITHUB_CREDENTIAL_COMMAND: gh auth token\n"
            "        run: mise use python@3.12\n"
        ),
        (
            "on: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n"
            "      - run: GITHUB_TOKEN=${{ github.token }} mise install\n"
        ),
        (
            "on: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n"
            '      - run: |\n          echo "GITHUB_TOKEN=$TOKEN" >> "$GITHUB_ENV"\n'
            "      - run: mise install\n"
        ),
        (
            "on: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n"
            "      - run: |\n"
            "          # mise install is handled elsewhere\n"
            '          echo "MISE_DATA_DIR=$RUNNER_TEMP/mise/data" >> "$GITHUB_ENV"\n'
            "          rm -rf ~/.local/share/mise\n"
            "          mise --version\n"
        ),
    ],
    ids=[
        "mise-action",
        "workflow-env",
        "job-env",
        "step-env-cred-cmd",
        "inline-token",
        "prior-github-env",
        "non-invocation-mentions",
    ],
)
def test_workflow_mise_with_token_or_non_invocation_passes(
    tmp_path: Path, content: str
) -> None:
    root = _workflow_repo(tmp_path, "ci.yml", content)
    validate_whole_project(root)


def test_hard_eng_repository_passes_gate_hygiene_and_mise_token_checks() -> None:
    config = parse_config((SOURCE / "hard-eng.gates.json").read_text())
    validate_required_checks(SOURCE, config, repository_files(SOURCE))
    for workflow in sorted((SOURCE / ".github/workflows").glob("*.yml")):
        relative = workflow.relative_to(SOURCE).as_posix()
        assert mise_token_hits(relative, workflow.read_text()) == []


@pytest.mark.parametrize(
    ("cache_path", "install_cmd"),
    [
        ("~/.cache/ms-playwright", "npx playwright install --with-deps"),
        (
            "${{ env.PLAYWRIGHT_BROWSERS_PATH }}",
            "bun x playwright install chromium --with-deps",
        ),
    ],
    ids=["default-path", "env-browsers-path"],
)
def test_unconditional_playwright_install_alongside_cache_warns(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    cache_path: str,
    install_cmd: str,
) -> None:
    text = (
        "on: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n"
        "      - id: pw-cache\n        uses: actions/cache@v4\n        with:\n"
        f"          path: {cache_path}\n          key: pw-v1\n"
        f"      - run: {install_cmd}\n"
    )
    wf = tmp_path / ".github/workflows/e2e.yml"
    wf.parent.mkdir(parents=True)
    wf.write_text(text)
    report_cache_problems(tmp_path, {})
    stderr = capsys.readouterr().err
    assert "CI Playwright install: .github/workflows/e2e.yml job e2e" in stderr
    assert "cache-hit" in stderr


@pytest.mark.parametrize(
    "steps",
    [
        (
            "      - id: pw-cache\n        uses: actions/cache@v4\n        with:\n"
            "          path: ~/.cache/ms-playwright\n          key: pw-v1\n"
            "      - if: steps.pw-cache.outputs.cache-hit != 'true'\n"
            "        run: npx playwright install --with-deps\n"
        ),
        (
            "      - uses: actions/cache@v4\n        with:\n"
            "          path: ~/.cache/ms-playwright\n          key: pw-v1\n"
            "      - run: |\n"
            '          if [ ! -d "$HOME/.cache/ms-playwright" ]; then\n'
            "            npx playwright install --with-deps\n"
            "          fi\n"
        ),
        (
            "      - uses: actions/cache@v4\n        with:\n"
            "          path: ~/.cache/ms-playwright\n          key: pw-v1\n"
            "      - run: npx playwright install-deps chromium\n"
        ),
        "      - run: npx playwright install --with-deps\n",
    ],
    ids=["if-cache-hit", "shell-dir-guard", "install-deps-only", "no-cache-step"],
)
def test_guarded_or_uncached_playwright_install_emits_no_warning(steps: str) -> None:
    text = f"on: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n{steps}"
    assert playwright_install_messages(".github/workflows/e2e.yml", text) == []
