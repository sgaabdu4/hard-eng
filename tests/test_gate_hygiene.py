"""Deterministic anti-waste gate hygiene, dependency graph and CI workflow checks."""

import json
import subprocess
import sys
import time
from pathlib import Path

import dependency_graph
import pytest
import tool_setup
import whole_project
from ci_cache import mise_token_hits, playwright_install_messages, report_cache_problems
from conftest import SOURCE, commit, init
from gate_config import (
    Gate,
    GateConfig,
    Group,
    parse_config,
    repository_files,
    validate_group,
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


def _make_js_workspace(tmp_path: Path) -> set[tuple[str, str]]:
    (tmp_path / "package.json").write_text(
        json.dumps({"private": True, "workspaces": ["packages/*"]})
    )
    (tmp_path / "bun.lock").write_text("{}\n")
    (tmp_path / "packages/web").mkdir(parents=True)
    (tmp_path / "packages/web/package.json").write_text(json.dumps({"name": "web"}))
    return {(".", "javascript"), ("packages/web", "javascript")}


def _wf(steps: str, *, wf_env: str = "", job_env: str = "") -> str:
    return (
        f"on: push\n{wf_env}jobs:\n  build:\n    runs-on: ubuntu-latest\n"
        f"{job_env}    steps:\n{steps}"
    )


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

    launcher_dups: list[tuple[list[str], list[str]]] = [
        (["bun", "x", "biome", "ci", "."], ["bunx", "biome", "ci", "."]),
        (["npm", "exec", "--", "biome", "ci", "."], ["npx", "biome", "ci", "."]),
        (["pnpm", "dlx", "biome", "ci", "."], ["pnpx", "biome", "ci", "."]),
    ]
    for first_cmd, second_cmd in launcher_dups:
        dup_cfg: GateConfig = {
            "packages": [
                {
                    "path": ".",
                    "checks": [_gate("first", first_cmd), _gate("second", second_cmd)],
                }
            ],
            "shared": [],
        }
        with pytest.raises(ValueError, match=r"gate `second` duplicates `\./first`"):
            validate_gate_hygiene(tmp_path, dup_cfg, set())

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
                    _gate("ruff-uvx", ["uvx", "ruff@latest", "check", "."]),
                    _gate(
                        "ruff-tool", ["uv", "tool", "run", "ruff@latest", "check", "."]
                    ),
                    _gate("deptry-local", ["deptry", "."]),
                    _gate("deptry-uvx", ["uvx", "deptry@latest", "."]),
                    _gate("pytest-venv", ["pytest", "tests"]),
                    _gate("pytest-uvx", ["uvx", "pytest@latest", "tests"]),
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
        (
            ["tsc", "--noEmit", "--strict", "--skipLibCheck"],
            ["tsc", "--noEmit", "--skipLibCheck"],
        ),
        (
            ["tsc", "--noEmit", "--strict", "--skipLibCheck", "false"],
            ["tsc", "--noEmit"],
        ),
    ],
    ids=[
        "tsc-script",
        "tsgo-script",
        "tsc-direct",
        "tsc-bun-x",
        "both-skip-lib-check",
        "skip-lib-check-false",
    ],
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
    expected_native = "--skipLibCheck" not in types_cmd or "false" in types_cmd
    assert native_typecheck({"typecheck": "tsc --noEmit"}, checks) is expected_native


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
        (
            {"typecheck": "tsc --noEmit"},
            ["tsc", "--noEmit", "--strict", "--skipLibCheck"],
            ["bun", "run", "typecheck"],
        ),
    ],
    ids=[
        "pretypecheck-hook",
        "posttypecheck-hook",
        "project-flag",
        "build-flag",
        "types-custom-project",
        "different-cwd",
        "types-skip-lib-check",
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
    manifests = _make_js_workspace(tmp_path)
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

    def js_pkg(path: str, checks: list[Gate]) -> Group:
        return {"path": path, "language": "javascript", "checks": checks}

    bun_lock = ["bun", "install", "--frozen-lockfile"]
    bun_osv = ["osv-scanner", "scan", "source", "--lockfile=bun.lock"]
    bun_fresh = ["bun", "outdated", "--minimum-release-age=172800"]
    config: GateConfig = {
        "packages": [
            _js_workspace_root_group(recursive_freshness=False),
            js_pkg(
                "packages/own-lock",
                [
                    _gate("own-lock", bun_lock, "lockfiles"),
                    _gate("own-osv", bun_osv, "vulnerabilities"),
                ],
            ),
            js_pkg(
                "packages/custom",
                [
                    _gate(
                        "custom-audit",
                        [sys.executable, "-c", "_ = 1"],
                        "vulnerabilities",
                    ),
                    _gate("child-fresh-no-r", bun_fresh, "freshness"),
                ],
            ),
            js_pkg(
                "packages/standalone",
                [_gate("standalone-lock", bun_lock, "lockfiles")],
            ),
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


def _pkg(path: str, language: str = "", deps: list[str] | None = None) -> Group:
    group: Group = {"path": path, "checks": [], "depends_on": deps or []}
    if language:
        group["language"] = language
    return group


@pytest.mark.parametrize(
    ("packages", "pattern"),
    [
        ([_pkg("app", "python", ["app"])], r"app: `depends_on` cannot list itself"),
        (
            [_pkg("lib", "python"), _pkg("app", "python", ["lib", "lib"])],
            r"app: duplicate entries in `depends_on`: `lib`",
        ),
        (
            [_pkg("lib", "python"), _pkg("app", "python", ["ghost"])],
            r"app: unknown `depends_on` target: `ghost`",
        ),
        (
            [_pkg("a", "python", ["b"]), _pkg("b", "python", ["a"])],
            r"Non-JavaScript packages cannot form a `depends_on` cycle: `a`, `b`",
        ),
        (
            [_pkg("core", "dart", ["ios"]), _pkg("ios", "swift", ["core"])],
            r"Non-JavaScript packages cannot form a `depends_on` cycle: `core`, `ios`",
        ),
        (
            [_pkg("api", "deno", ["worker"]), _pkg("worker", "rust", ["api"])],
            r"Non-JavaScript packages cannot form a `depends_on` cycle: `api`, `worker`",
        ),
        (
            [
                _pkg("a", "python", ["b"]),
                _pkg("b", "python", ["a", "web"]),
                _pkg("web", "javascript", ["a"]),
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
        [_pkg("web", "javascript", ["api"]), _pkg("api", "javascript", ["web"])],
        [_pkg("web", deps=["api"]), _pkg("api", deps=["web"])],
        [_pkg("web", "javascript", ["api"]), _pkg("api", "python", ["web"])],
        [_pkg("lib", "python"), _pkg("app", "python", ["lib"])],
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
        (
            "GITHUB_TOKEN=abc mise install uv@latest\nmise exec uv@latest -- pytest",
            "",
        ),
        (
            "GITHUB_TOKEN=abc mise install uv@latest && mise exec uv@latest -- pytest",
            "",
        ),
        ("mise \\\n  install node@22", ""),
        (
            'cat <<EOF > doc.txt\necho "GITHUB_TOKEN=fake" >> "$GITHUB_ENV"\nEOF\nmise install',
            "",
        ),
        ('read -r -a tools <<< "$SDK_TOOLS"\nmise install', ""),
        (
            "unset GITHUB_TOKEN\nmise install",
            "        env:\n          GITHUB_TOKEN: ${{ github.token }}\n",
        ),
        ('if [ "$EVENT" = "push" ]; then export GITHUB_TOKEN=x; fi\nmise install', ""),
        (
            'GITHUB_TOKEN="" mise install',
            "        env:\n          GITHUB_TOKEN: ${{ github.token }}\n",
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
        "inline-token-only-first-line",
        "inline-token-only-first-and",
        "backslash-continuation",
        "heredoc-spoofed-env",
        "here-string-before-mise",
        "unset-inherited-token",
        "conditional-if-export",
        "inline-empty-clears-token",
    ],
)
def test_workflow_mise_run_step_without_token_is_blocked(
    tmp_path: Path, run_block: str, extra_env: str
) -> None:
    indented = "\n".join(f"          {line}" for line in run_block.splitlines())
    content = _wf(f"      - name: Setup tools\n{extra_env}        run: |\n{indented}\n")
    root = _workflow_repo(tmp_path, "ci.yml", content)
    with pytest.raises(ValueError, match=r"(?s)CI mise token:.*invokes mise without"):
        validate_whole_project(root)


def test_a_failure_upload_that_reads_a_secret_is_blocked_by_the_full_check(
    tmp_path: Path,
) -> None:
    content = _wf(
        "      - run: npx playwright test\n        env:\n"
        "          API_TOKEN: ${{ secrets.API_TOKEN }}\n"
        "      - uses: actions/upload-artifact@v7\n        if: failure()\n"
        "        with:\n          path: test-results/\n"
    )
    root = _workflow_repo(tmp_path, "e2e.yml", content)
    with pytest.raises(
        ValueError, match=r"(?s)CI secret upload:.*e2e.yml:\d+ job build"
    ):
        validate_whole_project(root)
    gitlab = tmp_path / "repo/.gitlab-ci.yml"
    gitlab.write_text(
        "e2e:\n  script:\n    - curl -u admin:$ADMIN_PASSWORD https://example.test\n"
        "  artifacts:\n    when: on_failure\n    paths:\n      - test-results/\n"
    )
    (tmp_path / "repo/.github/workflows/e2e.yml").unlink()
    with pytest.raises(ValueError, match=r"(?s)CI secret upload:.*job e2e"):
        validate_whole_project(root)


@pytest.mark.parametrize(
    "content",
    [
        _wf("      - uses: jdx/mise-action@v2\n"),
        _wf(
            "      - run: mise install\n",
            wf_env="env:\n  GITHUB_TOKEN: ${{ github.token }}\n",
        ),
        _wf(
            "      - run: mise exec -- pytest\n",
            job_env="    env:\n      MISE_GITHUB_TOKEN: ${{ github.token }}\n",
        ),
        _wf(
            "      - env:\n          MISE_GITHUB_CREDENTIAL_COMMAND: gh auth token\n"
            "        run: mise use python@3.12\n"
        ),
        _wf("      - run: GITHUB_TOKEN=${{ github.token }} mise install\n"),
        _wf(
            '      - run: |\n          echo "GITHUB_TOKEN=$TOKEN" >> "$GITHUB_ENV"\n'
            "      - run: mise install\n"
        ),
        _wf(
            "      - run: |\n          # mise install is handled elsewhere\n"
            '          echo "MISE_DATA_DIR=$RUNNER_TEMP/mise/data" >> "$GITHUB_ENV"\n'
            "          rm -rf ~/.local/share/mise\n          mise --version\n"
        ),
        _wf(
            "      - run: |\n          export GITHUB_TOKEN=${{ github.token }}\n"
            "          mise install uv@latest\n          mise exec uv@latest -- pytest\n"
        ),
        _wf(
            "      - run: |\n          cat <<'EOF' > notes.txt\n"
            "          mise install node@22\n          EOF\n"
            "          cat <<-END > other.txt\n          \tmise exec -- pytest\n"
            "          \tEND\n"
        ),
        _wf("      - run: sh -c 'GITHUB_TOKEN=abc mise install'\n"),
    ],
    ids=[
        "mise-action",
        "workflow-env",
        "job-env",
        "step-env-cred-cmd",
        "inline-token",
        "prior-github-env",
        "non-invocation-mentions",
        "exported-token-multi-mise",
        "heredoc-body-skipped",
        "sh-c-inline-token",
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
    assert "Playwright version and browser set" in stderr
    assert "guard only browser downloads" in stderr
    assert "playwright install-deps" in stderr
    assert "guard `playwright install --with-deps`" not in stderr
    assert "existing browser directory" not in stderr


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


def test_workspace_child_vulnerabilities_compares_actual_scan_targets(
    tmp_path: Path,
) -> None:
    manifests = _make_js_workspace(tmp_path)

    def check(root_cmd: list[str], child_cmd: list[str]) -> None:
        cfg: GateConfig = {
            "packages": [
                {
                    "path": ".",
                    "language": "javascript",
                    "checks": [_gate("root-osv", root_cmd, "vulnerabilities")],
                },
                {
                    "path": "packages/web",
                    "language": "javascript",
                    "checks": [_gate("web-osv", child_cmd, "vulnerabilities")],
                },
            ],
            "shared": [],
        }
        validate_gate_hygiene(tmp_path, cfg, manifests)

    osv = ["osv-scanner", "scan", "source"]
    uv_root = [*osv, "--lockfile=tools/uv.lock"]
    bun_root = [*osv, "--lockfile=bun.lock"]
    dir_root = [*osv, "."]
    rec_dir_root = [*osv, "-r", "."]
    child_parent_lock = [*osv, "--lockfile=../../bun.lock"]
    child_nested_lock = [*osv, "--lockfile=tools/uv.lock"]

    check(uv_root, child_parent_lock)
    check(uv_root, [*osv, "--lockfile=bun.lock"])
    check(bun_root, [*child_parent_lock, "--lockfile=extra/custom.lock"])
    check(dir_root, child_nested_lock)
    check([*osv, "--recursive=false", "."], child_nested_lock)
    check([*osv, "--recursive", "--x-exclude=g:**/tools", "."], child_nested_lock)
    check([*osv, "-r", "--config", "osv.toml", "."], child_nested_lock)
    check([*osv, "-r", "--x-exclude=packages/web", "-L", "bun.lock", "."], dir_root)
    for parent_cmd, child_cmd in (
        (bun_root, child_parent_lock),
        (dir_root, child_parent_lock),
        (rec_dir_root, child_nested_lock),
        (rec_dir_root, dir_root),
    ):
        with pytest.raises(ValueError, match="packages/web: redundant vulnerabilities"):
            check(parent_cmd, child_cmd)


def test_tsgo_passes_real_group_loader_and_still_refuses_subsumed_project_typecheck(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "js"
    init(root)
    (root / "package.json").write_text(
        json.dumps(
            {
                "name": "js-app",
                "scripts": {
                    "typecheck": "tsc --noEmit",
                    "test:performance": "bun test perf",
                    "test:coverage": "bun test --coverage",
                },
            }
        )
    )
    (root / "bun.lock").write_text("{}\n")
    (root / "tsconfig.json").write_text("{}\n")
    (root / "src").mkdir()
    (root / "src/index.ts").write_text("export const value: number = 1;\n")
    commit(root, "js app")

    raw = json.loads(
        (SOURCE / ".agents/skills/he/templates/hard-eng.javascript.json").read_text()
    )
    for gate in raw["packages"][0]["checks"]:
        if gate.get("role") == "types":
            gate["command"][0] = "tsgo"
    config = parse_config(json.dumps(raw))
    validate_group(root, config["packages"][0], set())
    validate_required_checks(root, config, repository_files(root))

    provisioned: list[list[str]] = []

    def record_batch(batch: list[str], _timeout: float) -> None:
        provisioned.append(batch)

    monkeypatch.setattr(tool_setup, "provision_batch", record_batch)
    tool_setup.provision_tools(root, config["packages"], 30)
    assert any("npm:@typescript/native-preview@latest" in b for b in provisioned)

    config["packages"][0]["checks"].append(
        _gate("project-typecheck", ["bun", "run", "typecheck"], "project-typecheck")
    )
    validate_group(root, config["packages"][0], set())
    with pytest.raises(ValueError, match="subsumed by strict `types`"):
        validate_required_checks(root, config, repository_files(root))


def test_workflow_mise_token_respects_prior_step_if_conditions() -> None:
    base = (
        "      - if: github.event_name == 'push'\n"
        '        run: echo "GITHUB_TOKEN=$TOKEN" >> "$GITHUB_ENV"\n'
    )
    unconditional = _wf(base + "      - run: mise install\n")
    different_if = _wf(
        base + "      - if: github.event_name == 'pull_request'\n"
        "        run: mise install\n"
    )
    matching_if = _wf(
        base + "      - if: github.event_name == 'push'\n        run: mise install\n"
    )
    unrelated_env = _wf(
        "      - run: |\n          GITHUB_TOKEN=x mise install\n"
        '          echo "MISE_DATA_DIR=/tmp" >> "$GITHUB_ENV"\n'
        "      - run: mise exec -- pytest\n"
    )
    heredoc_env = _wf(
        '      - run: |\n          cat <<EOF >> "$GITHUB_ENV"\n'
        "          GITHUB_TOKEN=$TOKEN\n          EOF\n"
        "      - run: mise install\n"
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", unconditional)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", different_if)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", matching_if) == []
    assert len(mise_token_hits(".github/workflows/ci.yml", unrelated_env)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", heredoc_env) == []


def test_whole_project_reuses_generated_sources_for_mise_token_checks(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    plain_wf = _wf("      - run: echo ok\n")
    mise_wf = _wf(
        "      - run: mise install\n",
        wf_env="env:\n  GITHUB_TOKEN: ${{ github.token }}\n",
    )
    for sub in ("plain", "mise"):
        (tmp_path / sub).mkdir()
    plain_root = _workflow_repo(tmp_path / "plain", "ci.yml", plain_wf)
    mise_root = _workflow_repo(tmp_path / "mise", "ci.yml", mise_wf)

    real_generated = whole_project.generated_sources
    calls = 0

    def counted_generated(root: Path, names: list[str]) -> set[str]:
        nonlocal calls
        calls += 1
        return real_generated(root, names)

    monkeypatch.setattr(whole_project, "generated_sources", counted_generated)
    validate_whole_project(plain_root)
    plain_calls = calls
    calls = 0
    validate_whole_project(mise_root)
    assert plain_calls >= 1
    assert calls == plain_calls


def test_session_start_skips_importing_gate_hygiene_with_packages(
    tmp_path: Path,
) -> None:
    root = tmp_path / "py"
    init(root)
    (root / "pyproject.toml").write_text('[project]\nname = "app"\nversion = "0.1.0"\n')
    (root / "uv.lock").write_text("version = 1\n")
    (root / "src").mkdir()
    (root / "src/app.py").write_text("VALUE = 1\n")
    (root / "hard-eng.gates.json").write_text(
        (SOURCE / ".agents/skills/he/templates/hard-eng.python.json").read_text()
    )
    commit(root, "py app")

    probe = (
        "import sys; from pathlib import Path; "
        f"sys.path.insert(0, {str(SOURCE / '.hooks')!r}); "
        "import gate_config; "
        f"root = Path({str(root)!r}); "
        "cfg = gate_config.parse_config((root / 'hard-eng.gates.json').read_text()); "
        "gate_config.validate_required_checks(root, cfg, gate_config.repository_files(root), starting=True); "
        "print('gate_hygiene' in sys.modules)"
    )
    result = subprocess.run(
        [sys.executable, "-c", probe],
        check=True,
        capture_output=True,
        text=True,
    )
    assert result.stdout.strip() == "False"


def test_dependency_graph_tarjan_scc_scales_linearly_on_long_chains() -> None:
    size = 1500
    chain = [
        _pkg(f"pkg_{i}", "python", [f"pkg_{i - 1}"] if i else []) for i in range(size)
    ]
    start = time.perf_counter()
    assert dependency_graph.dependency_review_guidance(chain) is None
    elapsed = time.perf_counter() - start
    assert elapsed < 1.0

    cycle = [_pkg(f"pkg_{i}", "python", [f"pkg_{(i - 1) % size}"]) for i in range(size)]
    message = dependency_graph.dependency_review_guidance(cycle)
    assert message is not None
    assert "Non-JavaScript packages cannot form a `depends_on` cycle" in message
    assert "`pkg_0`" in message
    assert f"`pkg_{size - 1}`" in message
