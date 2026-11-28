"""Deno command allowlist, lockfile, gitignore, checkJs, jscpd, workspace, and TS reference guards."""

import json
import shutil
import subprocess
from datetime import UTC, datetime
from pathlib import Path
from types import ModuleType

import deno_setup
import gate_config
import gate_runner
import pytest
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
        gate_runner.reject_test_filters(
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
            clone_dir, grp, ["jscpd", "src", "--ignore", "**/clone*.ts"], prod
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
