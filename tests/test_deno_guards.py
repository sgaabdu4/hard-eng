"""Deno command allowlist, lockfile, gitignore, checkJs, jscpd, workspace, and TS reference guards."""

import json
import shutil
import subprocess
from datetime import UTC, datetime
from pathlib import Path
from types import ModuleType

import deno_setup
import gate_config
import pytest
import suite_filters
import tool_setup
from conftest import SOURCE, commit, init


def _seed(directory: Path, files: dict[str, str]) -> Path:
    init(directory)
    for rel_path, content in files.items():
        dest = directory / rel_path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(content, encoding="utf-8")
    commit(directory, "seed")
    return directory


def _deno_bin() -> str:
    found = shutil.which("deno")
    if found is None:
        tool_setup.provision_batch(["deno@latest"], 120)
        found = shutil.which("deno")
    assert found is not None
    return found


def test_deno_aliases_directory_globs_and_bare_test(tmp_path: Path) -> None:
    """Local aliases do not trigger locks; directory globs, .. paths, and bare test.ts are handled per language."""
    repo = _seed(
        tmp_path / "local-alias",
        {
            "deno.json": json.dumps(
                {
                    "imports": {"@/": "./src/", "colors": "npm:picocolors@1.0.0"},
                    "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
                }
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "src/routes/bad.ts": "export const bad = 1;\n",
            "src/test.ts": 'Deno.test("ok", () => {});\n',
            "tests/helper.ts": "export const h = 1;\n",
            "tests/sample_test.ts": 'Deno.test("s", () => {});\n',
        },
    )
    assert deno_setup.deno_update_filters(repo, ["npm:picocolors"]) == ["colors"]
    assert deno_setup.deno_update_filters(repo, ["npm:unknown"]) == []
    assert deno_setup.is_deno_test_file(Path("src/test.ts"))
    assert not gate_config.nonproduction_source(Path("src/test.ts"))
    assert not deno_setup.deno_settings_switch_offs(
        repo,
        "deno.json",
        json.dumps({"test": {"include": ["src/test.ts", "tests/**/*_test.ts"]}}),
    )
    for bad_cfg in (
        {"exclude": ["src/*"]},
        {"exclude": ["src/../src/routes/bad.ts"]},
        {"test": {"exclude": ["src/test.ts"]}},
    ):
        assert deno_setup.deno_settings_switch_offs(
            repo, "deno.json", json.dumps(bad_cfg)
        )

    local_only = _seed(
        tmp_path / "local-only",
        {
            "deno.json": json.dumps({"imports": {"@/": "./src/"}}) + "\n",
            "src/mod.ts": 'import { a } from "@/a.ts";\nexport const x = a;\n',
        },
    )
    assert not deno_setup.has_deno_dependencies(local_only)


def test_deno_inline_entrypoints_and_command_allowlist(tmp_path: Path) -> None:
    """Inline external specifiers require frozen entrypoints; command allowlist rejects wrappers and weakening flags."""
    inline = _seed(
        tmp_path / "inline-lock",
        {
            "deno.json": "{}\n",
            "src/mod.ts": 'import pc from "npm:picocolors@1.0.0";\nexport const x = pc;\n',
        },
    )
    with pytest.raises(ValueError, match="--entrypoint src/mod.ts"):
        deno_setup.deno_dependency(inline)
    assert deno_setup.prepare_deno_command(
        inline, ["deno", "install", "--frozen"], "lockfiles"
    ) == ["deno", "install", "--frozen", "--entrypoint", "src/mod.ts"]
    (inline / "deno.lock").write_text("{}\n")
    assert deno_setup.prepare_deno_command(inline, ["deno", "check"], "types") == [
        "deno",
        "check",
        "--frozen",
    ]
    for cmd, role in (
        (["deno", "check", "-cprofiles/custom.json"], "types"),
        (["deno", "lint", "--rules"], "lint"),
        (["deno", "lint", "--rules-tags=jsx"], "lint"),
        (["env", "CI=1", "deno", "lint", "--rules-exclude=no-unused-vars"], "lint"),
        (["deno", "check", "--doc-only"], "types"),
        (["deno", "check", "--v8-flags=--help"], "types"),
        (["deno", "check", "--frozen=false"], "types"),
        (["deno", "test", "--frozen-lockfile=false"], "tests"),
        (["deno", "test", "--env-file", "src/test.ts"], "tests"),
        (["deno", "outdated", "--latest", "nonexistent"], "freshness"),
    ):
        with pytest.raises(ValueError):
            deno_setup.validate_deno_command(cmd, role, tmp_path, "deno")
    with pytest.raises(ValueError, match="Focused test selection"):
        suite_filters.reject_test_filters(
            ["deno", "test", "--env-file", "src/test.ts"], inline, "deno"
        )


def test_deno_workspace_reinclusion_and_jscpd_scope(tmp_path: Path) -> None:
    """Workspace member re-inclusion follows last-match-wins, freshness requires -r, and jscpd rejects source ignores."""
    ws_re = _seed(
        tmp_path / "ws-reinclude",
        {
            "deno.json": json.dumps(
                {"workspace": ["packages/*", "!packages/dev", "packages/dev"]}
            )
            + "\n",
            "packages/dev/deno.json": "{}\n",
            "packages/dev/mod.ts": "export const d = 1;\n",
        },
    )
    assert gate_config.package_manifests(
        ws_re, gate_config.repository_files(ws_re)
    ) == {(".", "deno")}
    with pytest.raises(ValueError, match="-r or --recursive"):
        deno_setup.validate_deno_command(
            ["deno", "outdated", "--latest"], "freshness", ws_re, "deno"
        )

    clone_dir = _seed(
        tmp_path / "jscpd-ignore",
        {
            "deno.json": "{}\n",
            "src/a.ts": "export const a = 1;\n",
            "src/clone1.ts": "export const a = 1;\n",
        },
    )
    grp: gate_config.Group = {
        "name": "d",
        "path": ".",
        "language": "deno",
        "sources": ["src"],
        "checks": [],
    }
    prod = {(clone_dir / "src/a.ts").resolve(), (clone_dir / "src/clone1.ts").resolve()}
    with pytest.raises(ValueError, match="jscpd --ignore"):
        deno_setup.validate_deno_jscpd(
            clone_dir,
            grp,
            [
                "jscpd",
                "src",
                "--threshold",
                "0",
                "--max-size",
                "100mb",
                "--max-lines",
                "1000000",
                "--ignore",
                "**/clone*.ts",
            ],
            prod,
        )


def test_ts_references_preserve_inherited_excludes(
    installer: ModuleType, tmp_path: Path
) -> None:
    """Parent TS projects with references exclude nested Deno trees without dropping inherited excludes."""
    ts_refs = _seed(
        tmp_path / "ts-refs",
        {
            "package.json": json.dumps({"name": "app"}) + "\n",
            "bun.lock": "{}\n",
            "tsconfig.base.json": json.dumps(
                {"compilerOptions": {"strict": True}, "exclude": ["build"]}
            )
            + "\n",
            "tsconfig.json": json.dumps(
                {"files": [], "references": [{"path": "./tsconfig.app.json"}]}
            )
            + "\n",
            "tsconfig.app.json": json.dumps(
                {"extends": "./tsconfig.base.json", "include": ["src"]}
            )
            + "\n",
            "src/app.ts": "export const app = 1;\n",
            "src/functions/deno.json": "{}\n",
            "src/functions/fn.ts": "export const fn = 2;\n",
        },
    )
    installer.install(ts_refs)
    app_exc = json.loads((ts_refs / "tsconfig.app.json").read_text()).get("exclude", [])
    assert "build" in app_exc and "src/functions" in app_exc


def test_real_deno_parity_for_gitignore_checkjs_and_v8_flags(tmp_path: Path) -> None:
    """Real Deno confirms .gitignore skips tracked files, JS needs checkJs + ./ specifier, and --v8-flags skips check."""
    deno = _deno_bin()
    dts = (SOURCE / ".hooks/untrusted-input.d.ts").read_text(encoding="utf-8")
    gi = _seed(
        tmp_path / "gitignored-deno",
        {
            ".hooks/untrusted-input.d.ts": dts,
            "deno.json": json.dumps(
                {
                    "exclude": [".hooks"],
                    "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
                }
            )
            + "\n",
            "src/good.ts": "export const good = 1;\n",
            "src/bad.ts": "export const bad: any = 1;\n",
        },
    )
    (gi / ".gitignore").write_text("src/bad.ts\n")
    assert (
        subprocess.run(
            [deno, "lint"], check=False, cwd=gi, capture_output=True
        ).returncode
        == 0
    )
    with pytest.raises(ValueError, match="matched by .gitignore"):
        deno_setup.validate_deno_config(gi, gi)

    js_deno = _seed(
        tmp_path / "js-in-deno",
        {
            ".hooks/untrusted-input.d.ts": dts,
            "deno.json": json.dumps(
                {
                    "exclude": [".hooks"],
                    "compilerOptions": {
                        "checkJs": True,
                        "types": [".hooks/untrusted-input.d.ts"],
                    },
                }
            )
            + "\n",
            "src/index.js": "export const bad = JSON.parse('\"untrusted\"').property;\n",
        },
    )
    assert (
        subprocess.run(
            [deno, "check", "src/index.js"],
            check=False,
            cwd=js_deno,
            capture_output=True,
        ).returncode
        == 0
    )
    with pytest.raises(ValueError, match="HE-UNTRUSTED-JSON"):
        deno_setup.validate_deno_config(js_deno, js_deno)

    (js_deno / "deno.json").write_text(
        json.dumps(
            {
                "exclude": [".hooks"],
                "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            }
        )
        + "\n"
    )
    assert (
        subprocess.run(
            [deno, "check", "src/index.js"],
            check=False,
            cwd=js_deno,
            capture_output=True,
        ).returncode
        == 0
    )
    with pytest.raises(ValueError, match="checkJs"):
        deno_setup.validate_deno_config(js_deno, js_deno)

    (js_deno / "deno.json").write_text(
        json.dumps(
            {
                "exclude": [".hooks"],
                "compilerOptions": {
                    "checkJs": True,
                    "types": ["./.hooks/untrusted-input.d.ts"],
                },
            }
        )
        + "\n"
    )
    assert (
        subprocess.run(
            [deno, "check", "src/index.js"],
            check=False,
            cwd=js_deno,
            capture_output=True,
        ).returncode
        != 0
    )
    deno_setup.validate_deno_config(js_deno, js_deno)

    v8_help = subprocess.run(
        [deno, "check", "--v8-flags=--help", "src/index.js"],
        check=False,
        cwd=js_deno,
        capture_output=True,
    )
    assert v8_help.returncode == 0
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        deno_setup.validate_deno_command(
            ["deno", "check", "--v8-flags=--help"], "types", js_deno, "deno"
        )


def test_deno_round4_task_double_dash_entrypoints_and_jscpd_allowlist(
    tmp_path: Path,
) -> None:
    """Reject deno task masquerading, -- flag bypasses, partial --entrypoint, lint negation, and unsafe jscpd flags."""
    inline = _seed(
        tmp_path / "two-inline",
        {
            "deno.json": json.dumps(
                {"compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]}}
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "one.ts": 'import a from "npm:is-number@6.0.0";\nexport const x = a(1);\n',
            "two.ts": 'import b from "npm:picocolors@1.0.0";\nexport const y = b;\n',
            "src/good.ts": "export const g = 1;\n",
            "src/bad.ts": "export const b: any = 1;\n",
        },
    )
    for cmd, role in (
        (["deno", "task", "smoke", "deno", "check"], "types"),
        (["deno", "fmt", "--", "--check"], "format"),
        (["deno", "install", "--entrypoint", "one.ts", "--", "--frozen"], "lockfiles"),
        (["deno", "install", "--frozen", "--entrypoint", "one.ts"], "lockfiles"),
    ):
        with pytest.raises(ValueError):
            deno_setup.validate_deno_command(cmd, role, inline, "deno")
    prepared = deno_setup.prepare_deno_command(
        inline, ["deno", "install", "--frozen", "--entrypoint", "one.ts"], "lockfiles"
    )
    assert prepared == [
        "deno",
        "install",
        "--frozen",
        "--entrypoint",
        "one.ts",
        "--entrypoint",
        "two.ts",
    ]
    assert deno_setup.deno_settings_switch_offs(
        inline,
        "deno.json",
        json.dumps({"lint": {"include": ["src/**", "!src/bad.ts", "src/bad.ts"]}}),
    )
    grp: gate_config.Group = {
        "name": "d",
        "path": ".",
        "language": "deno",
        "sources": ["src"],
        "checks": [],
    }
    prod = {(inline / "src/good.ts").resolve(), (inline / "src/bad.ts").resolve()}
    for bad_jscpd in (
        ["jscpd", "src", "--pattern", "src/other/**"],
        ["jscpd", "src", "-i=src/bad.ts"],
        ["jscpd", "src", "--skip-local"],
    ):
        with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
            deno_setup.validate_deno_jscpd(inline, grp, bad_jscpd, prod)
    template = json.loads(
        (SOURCE / ".agents/skills/he/templates/hard-eng.deno.json").read_text()
    )
    dup_cmd = next(
        g["command"]
        for g in template["packages"][0]["checks"]
        if g["role"] == "duplicates"
    )
    assert "**/test.*" in dup_cmd[dup_cmd.index("--ignore") + 1]


def test_deno_round4_bun_root_workspace_local_exclude_and_inline_freshness(
    tmp_path: Path,
) -> None:
    """Bun+Deno root shares deno.lock, .git/info/exclude is not rejected, and inline npm deps check freshness."""
    combo = _seed(
        tmp_path / "bun-deno-ws",
        {
            "package.json": '{"name": "app"}\n',
            "deno.json": json.dumps({"workspace": ["./supabase/functions"]}) + "\n",
            "deno.lock": json.dumps(
                {"version": "5", "specifiers": {"npm:is-number@6.0.0": "6.0.0"}}
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "supabase/functions/deno.json": json.dumps(
                {"compilerOptions": {"types": ["../../.hooks/untrusted-input.d.ts"]}}
            )
            + "\n",
            "supabase/functions/mod.ts": 'import n from "npm:is-number@6.0.0";\nexport const ok = n(1);\n',
        },
    )
    member = combo / "supabase/functions"
    assert deno_setup.deno_workspace_root(member) == combo.resolve()
    assert deno_setup.deno_dependency(member) == (
        "deno",
        ["deno", "install", "--frozen"],
        "deno.lock",
    )
    assert deno_setup.prepare_deno_command(member, ["deno", "check"], "types") == [
        "deno",
        "check",
        "--frozen",
    ]
    (combo / ".git/info/exclude").write_text("supabase/functions/mod.ts\n")
    deno_setup.validate_deno_config(member, combo)

    def fake_fetch(url: str) -> object:
        assert "is-number" in url
        return {
            "versions": {
                "6.0.0": {"name": "is-number"},
                "7.0.0": {"name": "is-number"},
            },
            "time": {
                "6.0.0": "2018-01-01T00:00:00Z",
                "7.0.0": "2018-05-01T00:00:00Z",
            },
        }

    stale = deno_setup.deno_stale(
        "", fake_fetch, datetime(2026, 1, 1, tzinfo=UTC), member
    )
    assert stale == [("npm:is-number", "6.0.0", "7.0.0")]


def test_deno_round5_globs_shallow_include_skips_and_gitignore_negation(
    tmp_path: Path,
) -> None:
    """Bracket globs, small jscpd max-size/max-lines, shallow include, bare test.ts / quoted ignore, and !gitignore."""
    import comments

    repo = _seed(
        tmp_path / "r5-guards",
        {
            "deno.json": json.dumps(
                {"compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]}}
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "src/a.ts": "export const a = 1;\n",
            "src/b.ts": "export const b = 1;\n",
            "src/ok_test.ts": 'Deno.test("ok", () => {});\n',
            "src/deep/fail_test.ts": 'Deno.test("deep", () => {});\n',
            "test.ts": 'Deno.test("clean", () => {});\n',
            "sample_test.ts": 'Deno.test("clean", () => {});\n',
        },
    )
    grp: gate_config.Group = {
        "name": "d",
        "path": ".",
        "language": "deno",
        "sources": ["src"],
        "checks": [],
    }
    prod = {(repo / "src/a.ts").resolve(), (repo / "src/b.ts").resolve()}
    for bad_jscpd in (
        ["jscpd", "src", "--ignore", "**/[ab].ts"],
        ["jscpd", "src", "--ignore", "**/{a,b}.ts"],
        ["jscpd", "src", "--max-size", "3000"],
        ["jscpd", "src", "--max-lines", "5"],
    ):
        with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
            deno_setup.validate_deno_jscpd(repo, grp, bad_jscpd, prod)

    assert deno_setup.deno_settings_switch_offs(
        repo, "deno.json", json.dumps({"test": {"include": ["src/*"]}})
    )
    assert not deno_setup.deno_settings_switch_offs(
        repo,
        "deno.json",
        json.dumps({"test": {"include": ["src", "test.ts", "sample_test.ts"]}}),
    )

    for target, body in (
        ("test.ts", 'Deno.test({ name: "skip", ignore: true, fn() {} });\n'),
        ("sample_test.ts", 'Deno.test({ name: "skip", "ignore": true, fn() {} });\n'),
    ):
        old = (repo / target).read_text()
        (repo / target).write_text(body)
        with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
            comments.validate_suppressions(repo, "HEAD", screens=False, full=True)
        (repo / target).write_text(old)

    (repo / ".gitignore").write_text(
        "*.ts\n!src/\n!src/**\n!test.ts\n!sample_test.ts\n"
    )
    deno_setup.validate_deno_config(repo, repo)


def test_deno_round5_dynamic_import_opts_multi_version_and_ignored_ws_lock(
    tmp_path: Path,
) -> None:
    """Dynamic import with options, multiple inline versions, and gitignored root workspace deno.lock."""
    import project_files
    import project_setup

    multi = _seed(
        tmp_path / "r5-multi",
        {
            "deno.json": "{}\n",
            "deno.lock": json.dumps(
                {
                    "version": "5",
                    "specifiers": {
                        "npm:picocolors@1.1.1": "1.1.1",
                        "npm:picocolors@1.0.0": "1.0.0",
                    },
                }
            )
            + "\n",
            "a.ts": 'export const load = () => import("npm:picocolors@1.1.1", {});\n',
            "b.ts": 'import pc from "npm:picocolors@1.0.0";\nexport const y = pc;\n',
        },
    )
    assert deno_setup.inline_external_files(multi) == ["a.ts", "b.ts"]
    assert deno_setup.prepare_deno_command(
        multi, ["deno", "install", "--frozen"], "lockfiles"
    ) == ["deno", "install", "--frozen", "--entrypoint", "a.ts", "--entrypoint", "b.ts"]

    def fetch_pc(url: str) -> object:
        assert "picocolors" in url
        return {
            "versions": {
                "1.0.0": {"name": "picocolors"},
                "1.1.1": {"name": "picocolors"},
            },
            "time": {
                "1.0.0": "2022-01-01T00:00:00Z",
                "1.1.1": "2024-01-01T00:00:00Z",
            },
        }

    stale = deno_setup.deno_stale("", fetch_pc, datetime(2026, 1, 1, tzinfo=UTC), multi)
    assert stale == [("npm:picocolors", "1.0.0", "1.1.1")]

    ignored_ws = _seed(
        tmp_path / "r5-ignored-ws",
        {
            ".gitignore": "/deno.lock\n",
            "package.json": '{"name": "app"}\n',
            "deno.json": json.dumps({"workspace": ["./functions"]}) + "\n",
            "functions/deno.json": json.dumps(
                {"imports": {"pc": "npm:picocolors@1.1.1"}}
            )
            + "\n",
            "functions/mod.ts": 'import pc from "pc";\nexport const x = pc;\n',
        },
    )
    (ignored_ws / "deno.lock").write_text('{"version": "5"}\n')
    grp: gate_config.Group = {
        "name": "functions",
        "path": "functions",
        "language": "deno",
        "sources": ["."],
        "checks": [
            {
                "name": "lockfile",
                "role": "lockfiles",
                "command": ["deno", "install", "--frozen"],
            }
        ],
    }
    assert list(project_files.group_locks(ignored_ws, [grp])) == [
        ignored_ws.resolve() / "deno.lock"
    ]
    with pytest.raises(ValueError, match="ignored by Git"):
        project_setup.refuse_ignored_locks(
            ignored_ws,
            list(project_files.group_locks(ignored_ws, [grp])),
            set(),
            ask_git=True,
        )


def test_deno_round6_jscpd_config_formats_multiline_skip_and_mixed_children(
    tmp_path: Path,
) -> None:
    """Reject .jscpd.json, missing tsx format, 100mib size, multiline skips, trailing-slash glob; allow reinclusion & mixed-lang JS."""
    import comments

    repo = _seed(
        tmp_path / "r6-guards",
        {
            "deno.json": json.dumps(
                {"compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]}}
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "src/view.tsx": "export const view = () => <div />;\n",
            "test.ts": 'Deno.test("ok", () => {});\n',
            "src/deep/nested_test.ts": 'Deno.test("nested", () => {});\n',
        },
    )
    grp: gate_config.Group = {
        "name": "d",
        "path": ".",
        "language": "deno",
        "sources": ["src"],
        "checks": [],
    }
    prod = {(repo / "src/view.tsx").resolve()}
    for bad_cmd in (
        ["jscpd", "src", "--format", "typescript"],
        ["jscpd", "src", "--format", "typescript,tsx", "--max-size", "100mib"],
    ):
        with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
            deno_setup.validate_deno_jscpd(repo, grp, bad_cmd, prod)
    deno_setup.validate_deno_jscpd(
        repo,
        grp,
        [
            "jscpd",
            "src",
            "--threshold",
            "0",
            "--format",
            "typescript,tsx",
            "--max-size",
            "100mb",
            "--max-lines",
            "1000000",
        ],
        prod,
    )
    (repo / ".jscpd.json").write_text('{"pattern": "**/ok.ts"}\n')
    with pytest.raises(ValueError, match=".jscpd.json"):
        deno_setup.validate_deno_jscpd(repo, grp, ["jscpd", "src"], prod)
    with pytest.raises(ValueError, match=".jscpd.json"):
        deno_setup.validate_deno_config(repo, repo)
    (repo / ".jscpd.json").unlink()

    (repo / "test.ts").write_text(
        'Deno.test({ name: "skip", ignore: // comment\n  true, fn() {} });\n'
    )
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        comments.validate_suppressions(repo, "HEAD", screens=False, full=True)
    (repo / "test.ts").write_text('Deno.test("ok", () => {});\n')

    assert deno_setup.deno_settings_switch_offs(
        repo, "deno.json", json.dumps({"test": {"include": ["test.ts", "src/*/"]}})
    )
    assert deno_setup.deno_settings_switch_offs(
        repo,
        "deno.json",
        json.dumps(
            {
                "test": {
                    "include": ["test.ts", "src/**", "!src/deep/**", "src/deep/*.ts"]
                }
            }
        ),
    )
    assert not deno_setup.deno_settings_switch_offs(
        repo,
        "deno.json",
        json.dumps(
            {
                "test": {
                    "include": [
                        "test.ts",
                        "src/**",
                        "!src/deep/**",
                        "src/deep/nested_test.ts",
                    ]
                }
            }
        ),
    )

    combo = _seed(
        tmp_path / "r6-combo",
        {
            "package.json": '{"name": "app"}\n',
            "deno.json": json.dumps({"workspace": ["./functions"]}) + "\n",
            "functions/deno.json": "{}\n",
            "functions/mod.ts": "export const x = 1;\n",
        },
    )
    member = combo / "functions"
    with pytest.raises(ValueError, match="-r or --recursive"):
        deno_setup.validate_deno_command(
            ["deno", "outdated", "--latest"], "freshness", member, "deno"
        )
    pkg: gate_config.Group = {
        "name": "functions",
        "path": "functions",
        "language": "deno",
        "sources": ["."],
        "checks": [
            {
                "name": "freshness",
                "role": "freshness",
                "command": ["deno", "outdated", "--latest"],
            }
        ],
    }
    deno_setup.deno_adapt_workspace(combo, member, pkg, "deno.lock")
    assert "-r" in pkg["checks"][0]["command"]

    mixed = tmp_path / "r6-mixed"
    (mixed / "src/backend").mkdir(parents=True)
    browser = (mixed / "src/backend/browser.ts").resolve()
    browser.write_text("export const b = 1;\n")
    js_grp: gate_config.Group = {
        "name": "web",
        "path": ".",
        "language": "javascript",
        "sources": ["src"],
        "checks": [],
    }
    py_grp: gate_config.Group = {
        "name": "api",
        "path": "src/backend",
        "language": "python",
        "sources": ["."],
        "checks": [],
    }
    assert deno_setup.without_child_packages(
        mixed, mixed, js_grp, [js_grp, py_grp], {browser}
    ) == {browser}


def test_deno_round7_dir_readd_commented_skip_readers_above_ignore_and_ws_exclude(
    tmp_path: Path,
) -> None:
    """Dir re-add, commented skip vs test data, Deno readers_above, .ignore/.git/info/exclude, space max-size, importMap lock, parent ws exclude, and parent .jscpd.json."""
    import comments
    import dependency_graph

    repo = _seed(
        tmp_path / "r7-guards",
        {
            "deno.json": json.dumps(
                {"compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]}}
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "src/a.ts": "export const a = 1;\n",
            "src/b.ts": "export const b = 1;\n",
            "src/root_test.ts": 'Deno.test("r", () => {});\n',
            "src/nested/sub_test.ts": 'Deno.test("s", () => {});\n',
            "test.ts": 'Deno.test("ok", () => { const options = { ignore: true }; return options; });\n',
        },
    )
    assert deno_setup.deno_settings_switch_offs(
        repo,
        "deno.json",
        json.dumps({"test": {"include": ["src", "!src/nested", "src/nested"]}}),
    )
    comments.validate_suppressions(repo, "HEAD", screens=False, full=True)
    (repo / "test.ts").write_text(
        'Deno.test({ name: "s", "ignore" /* reason */: true, fn() {} });\n'
    )
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        comments.validate_suppressions(repo, "HEAD", screens=False, full=True)
    (repo / "test.ts").write_text('Deno.test("ok", () => {});\n')

    by_path: dict[str, gate_config.Group] = {
        ".": {
            "name": "root",
            "path": ".",
            "language": "deno",
            "sources": ["src"],
            "checks": [],
        },
        "nested/python": {
            "name": "py",
            "path": "nested/python",
            "language": "python",
            "sources": ["."],
            "checks": [],
        },
    }
    assert dependency_graph.readers_above(
        by_path, "nested/python/generate.ts", "nested/python"
    ) == {"."}

    grp = by_path["."]
    prod = {(repo / "src/a.ts").resolve(), (repo / "src/b.ts").resolve()}
    with pytest.raises(ValueError, match="--max-size"):
        deno_setup.validate_deno_jscpd(
            repo, grp, ["jscpd", "src", "--max-size", "100 mb"], prod
        )
    (repo / ".ignore").write_text("src/b.ts\n")
    with pytest.raises(ValueError, match=".ignore"):
        deno_setup.validate_deno_jscpd(repo, grp, ["jscpd", "src"], prod)
    (repo / ".ignore").unlink()
    (repo / ".git/info/exclude").write_text("src/b.ts\n")
    with pytest.raises(ValueError, match="exclude"):
        deno_setup.validate_deno_jscpd(repo, grp, ["jscpd", "src"], prod)
    (repo / ".git/info/exclude").write_text("")

    ext_lock = _seed(
        tmp_path / "r7-ext-lock",
        {
            "deno.json": json.dumps({"importMap": "./import_map.json"}) + "\n",
            "import_map.json": json.dumps({"imports": {"pc": "npm:picocolors@1.1.1"}})
            + "\n",
            "src/mod.ts": 'import pc from "pc";\nexport const x = pc;\n',
        },
    )
    assert deno_setup.has_deno_dependencies(ext_lock)
    with pytest.raises(ValueError, match="deno.lock"):
        deno_setup.deno_dependency(ext_lock)

    ws_exc = _seed(
        tmp_path / "r7-ws-exc",
        {
            "package.json": '{"name": "app"}\n',
            ".jscpd.json": '{"pattern": "**/ok.ts"}\n',
            "deno.json": json.dumps(
                {"workspace": ["./member"], "exclude": ["member/src/a_test.ts"]}
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "member/deno.json": json.dumps(
                {"compilerOptions": {"types": ["../.hooks/untrusted-input.d.ts"]}}
            )
            + "\n",
            "member/src/a_test.ts": 'Deno.test("a", () => {});\n',
            "member/src/b_test.ts": 'Deno.test("b", () => {});\n',
        },
    )
    member = ws_exc / "member"
    with pytest.raises(ValueError, match="member/src/a_test.ts"):
        deno_setup.validate_deno_config(member, ws_exc)
    (ws_exc / "deno.json").write_text(json.dumps({"workspace": ["./member"]}) + "\n")
    deno_setup.validate_deno_config(member, ws_exc)


def test_deno_round8_dot_ignore_root_include_computed_skip_null_imports_and_inline_step(
    tmp_path: Path,
) -> None:
    """Leading-slash/dir .ignore, root test.include on member, ["ignore"]: true, imports:null, and inline freshness advice."""
    import comments
    import freshness

    repo = _seed(
        tmp_path / "r8-ignore",
        {
            "deno.json": json.dumps(
                {"compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]}}
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "src/copies/copy.ts": "export const c = 1;\n",
            "test.ts": 'Deno.test("ok", () => {});\n',
        },
    )
    grp: gate_config.Group = {
        "name": "d",
        "path": ".",
        "language": "deno",
        "sources": ["src"],
        "checks": [],
    }
    prod = {(repo / "src/copies/copy.ts").resolve()}
    for rule in ("/src/copies/copy.ts\n", "src/copies\n"):
        (repo / ".ignore").write_text(rule)
        with pytest.raises(ValueError, match=".ignore"):
            deno_setup.validate_deno_jscpd(repo, grp, ["jscpd", "src"], prod)
    (repo / ".ignore").unlink()

    (repo / "test.ts").write_text(
        'Deno.test({ name: "skip", ["ignore"]: true, fn() {} });\n'
    )
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        comments.validate_suppressions(repo, "HEAD", screens=False, full=True)

    ws = _seed(
        tmp_path / "r8-ws-inc",
        {
            "package.json": '{"name": "app"}\n',
            "deno.json": json.dumps(
                {"workspace": ["./member"], "test": {"include": ["root_test.ts"]}}
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "member/deno.json": json.dumps(
                {"compilerOptions": {"types": ["../.hooks/untrusted-input.d.ts"]}}
            )
            + "\n",
            "member/mod_test.ts": 'Deno.test("m", () => {});\n',
        },
    )
    deno_setup.validate_deno_config(ws / "member", ws)

    null_imp = _seed(
        tmp_path / "r8-null-imp",
        {
            "deno.json": json.dumps({"imports": None, "importMap": "./map.json"})
            + "\n",
            "map.json": json.dumps({"imports": {"tslib": "npm:tslib@2.8.0"}}) + "\n",
            "src/mod.ts": 'import "npm:tslib@2.8.0";\n',
        },
    )
    assert deno_setup.has_deno_dependencies(null_imp)
    with pytest.raises(ValueError, match="deno.lock"):
        deno_setup.deno_dependency(null_imp)

    inline_only = _seed(
        tmp_path / "r8-inline-advice",
        {
            "deno.json": "{}\n",
            "deno.lock": json.dumps(
                {"version": "5", "specifiers": {"npm:tslib@2.8.0": "2.8.0"}}
            )
            + "\n",
            "src/mod.ts": 'import "npm:tslib@2.8.0";\n',
        },
    )
    report = inline_only / "outdated.txt"
    report.write_text("")
    gate: gate_config.Gate = {
        "name": "freshness",
        "role": "freshness",
        "command": ["deno", "outdated", "--latest"],
    }
    with pytest.raises(ValueError, match="inline specifier") as exc:
        freshness.validate_freshness(
            report,
            gate,
            fetch=lambda _url: {
                "versions": {"2.8.0": {"name": "tslib"}, "2.8.1": {"name": "tslib"}},
                "time": {
                    "2.8.0": "2024-01-01T00:00:00Z",
                    "2.8.1": "2024-11-01T00:00:00Z",
                },
            },
            now=datetime(2026, 1, 1, tzinfo=UTC),
            directory=inline_only,
        )
    assert "deno update" not in str(exc.value)


def test_workspace_member_manifests_precompiles_member_globs_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    ws = tmp_path / "ws"
    ws.mkdir()
    (ws / "deno.json").write_text(
        json.dumps({"workspace": ["packages/*", "!packages/skip"]})
    )
    for name in ("a", "b", "c", "skip"):
        pkg = ws / "packages" / name
        pkg.mkdir(parents=True)
        (pkg / "deno.json").write_text("{}\n")
    calls = 0
    orig = deno_setup._segment_glob_regex

    def spy(pattern: str) -> object:
        nonlocal calls
        calls += 1
        return orig(pattern)

    monkeypatch.setattr(deno_setup, "_segment_glob_regex", spy)
    found = deno_setup._workspace_member_manifests(ws)
    assert len(found) == 3
    assert calls == 2

    calls = 0
    manifests = [
        ws / "deno.json",
        *(ws / "packages" / n / "deno.json" for n in ("a", "b", "c", "skip")),
    ]
    kept = deno_setup.filter_deno_manifests(manifests, root=ws)
    assert kept == [ws / "deno.json", ws / "packages/skip/deno.json"]
    assert calls == 2
