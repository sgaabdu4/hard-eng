"""Conditional Supabase detection, skill installation, MCP wiring and plan protection."""

import json
import tomllib
from pathlib import Path, PurePosixPath
from types import ModuleType

import change_size
import pytest
import supabase_setup
from test_mcp_setup import executable_launcher
from test_setup import repository


def _clear_supabase_env(monkeypatch: pytest.MonkeyPatch) -> None:
    for name in ("SUPABASE_PROJECT_REF", "SUPABASE_MCP_URL", "SUPABASE_URL"):
        monkeypatch.delenv(name, raising=False)


def test_non_supabase_repo_installs_no_supabase_files_or_mcp(
    installer: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _clear_supabase_env(monkeypatch)
    repository(tmp_path)
    (tmp_path / "src/app.py").parent.mkdir(parents=True, exist_ok=True)
    (tmp_path / "src/app.py").write_text(
        "# from supabase import create_client\n"
        'DOC = "import supabase"\n'
        "def greet() -> str:\n    return DOC\n"
    )
    (tmp_path / "src/web.ts").write_text(
        '// import { createClient } from "@supabase/supabase-js";\n'
        "export const note = 'import \"@supabase/supabase-js\"';\n"
    )
    (tmp_path / "other").mkdir()
    (tmp_path / "other/config.toml").write_text("project_id = 'plain'\n")

    installer.install(tmp_path)

    assert "Supabase" not in supabase_setup.integrated_services(tmp_path)
    assert not (tmp_path / ".agents/skills/supabase-backend").exists()
    assert not (tmp_path / ".claude/skills/supabase-backend").exists()
    assert not (tmp_path / ".mcp.json").exists()
    assert not (tmp_path / ".agents/mcp_config.json").exists()
    gates = json.loads((tmp_path / "hard-eng.gates.json").read_text())
    assert all(group.get("language") != "deno" for group in gates["packages"])


@pytest.mark.parametrize(
    ("relative", "content"),
    [
        ("supabase/config.toml", 'project_id = "demo"\n'),
        ("supabase/config.jsonc", '// supabase\n{ "project_id": "demo" }\n'),
        ("src/db.ts", 'import { createClient } from "@supabase/supabase-js";\n'),
        (
            "src/cdn.ts",
            'import { createClient } from "https://esm.sh/@supabase/supabase-js@2";\n',
        ),
        ("src/lazy.ts", 'export const load = () => import("@supabase/supabase-js");\n'),
        ("src/tpl.ts", "export const load = () => import(`@supabase/supabase-js`);\n"),
        ("src/ssr.ts", 'import { createServerClient } from "@supabase/ssr";\n'),
        (
            "supabase/functions/a/index.ts",
            'import { createClient } from "npm:@supabase/supabase-js@2.49.0";\n',
        ),
        ("src/client.py", "from supabase import create_client\n"),
        ("src/multi.py", "import os, supabase\n"),
        ("lib/main.dart", "import 'package:supabase_flutter/supabase_flutter.dart';\n"),
    ],
)
def test_supabase_detection_and_skill_install(
    installer: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    relative: str,
    content: str,
) -> None:
    _clear_supabase_env(monkeypatch)
    repository(tmp_path)
    target = tmp_path / relative
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(content)

    assert "Supabase" in supabase_setup.integrated_services(tmp_path)
    if relative == "supabase/config.toml":
        installer.install(tmp_path)
        assert "MCP setup pending: Supabase needs the project target" in (
            capsys.readouterr().err
        )
        assert (
            tmp_path / ".agents/skills/supabase-backend/references/deploy-and-mcp.md"
        ).is_file()
        assert (tmp_path / ".claude/skills/supabase-backend/SKILL.md").is_file()
        assert not (tmp_path / ".agents/skills/appwrite-backend").exists()
        assert not (tmp_path / ".agents/skills/building-flutter-apps").exists()


def test_supabase_mcp_cloud_self_hosted_pending_and_conflicts(
    installer: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    from supabase_setup import supabase_server

    _clear_supabase_env(monkeypatch)
    repository(tmp_path)
    (tmp_path / "supabase").mkdir()
    (tmp_path / "supabase/config.toml").write_text('project_id = "demo"\n')

    assert supabase_server(tmp_path) is None
    assert "MCP setup pending: Supabase needs the project target" in (
        capsys.readouterr().err
    )

    monkeypatch.setenv("SUPABASE_PROJECT_REF", "demo-proj-1")
    expected_cloud = {
        "url": "https://mcp.supabase.com/mcp?project_ref=demo-proj-1&read_only=true"
    }
    assert supabase_server(tmp_path) == expected_cloud
    changes: dict[str, str] = {}
    installer.configure_mcp(tmp_path, changes)
    assert json.loads(changes[".mcp.json"])["mcpServers"]["supabase"] == {
        "type": "http",
        **expected_cloud,
    }
    assert (
        "supabase"
        in json.loads(changes[".claude/settings.json"])["enabledMcpjsonServers"]
    )
    assert tomllib.loads(changes[".codex/config.toml"])["mcp_servers"]["supabase"] == (
        expected_cloud
    )
    assert json.loads(changes[".agents/mcp_config.json"])["mcpServers"]["supabase"] == (
        expected_cloud
    )

    (tmp_path / ".mcp.json").write_text(changes[".mcp.json"])
    _clear_supabase_env(monkeypatch)
    assert supabase_server(tmp_path) == expected_cloud

    monkeypatch.setenv("SUPABASE_PROJECT_REF", "other-proj")
    with pytest.raises(ValueError, match="Conflicting SUPABASE_PROJECT_REF"):
        supabase_server(tmp_path)

    monkeypatch.delenv("SUPABASE_PROJECT_REF")
    monkeypatch.setenv("SUPABASE_URL", "https://supabase.internal.test")
    with pytest.raises(ValueError, match="conflicts with self-hosting"):
        supabase_server(tmp_path)

    (tmp_path / ".mcp.json").unlink()
    _clear_supabase_env(monkeypatch)
    monkeypatch.setenv("SUPABASE_URL", "https://supabase.internal.test")
    assert supabase_server(tmp_path) is None
    assert "self-hosted Supabase requires executable scripts/supabase-mcp" in (
        capsys.readouterr().err
    )
    executable_launcher(tmp_path, "scripts/supabase-mcp")
    assert supabase_server(tmp_path) == {"command": "./scripts/supabase-mcp"}

    (tmp_path / ".mcp.json").write_text(
        json.dumps(
            {
                "mcpServers": {
                    "supabase": {
                        "command": "./scripts/supabase-mcp",
                        "env": {"SUPABASE_ACCESS_TOKEN": "bad"},
                    }
                }
            }
        )
    )
    with pytest.raises(ValueError, match="migrate arguments/env"):
        supabase_server(tmp_path)

    (tmp_path / ".mcp.json").write_text(
        json.dumps(
            {
                "mcpServers": {
                    "supabase": {
                        "command": "npx",
                        "args": ["-y", "@supabase/mcp-server-supabase"],
                    }
                }
            }
        )
    )
    with pytest.raises(ValueError, match="Legacy Supabase stdio entry"):
        supabase_server(tmp_path)


def test_supabase_mcp_url_allowlist_and_existing_entry_validation(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from supabase_setup import supabase_server

    _clear_supabase_env(monkeypatch)
    repository(tmp_path)
    (tmp_path / "supabase").mkdir()
    (tmp_path / "supabase/config.toml").write_text('project_id = "demo"\n')

    for bad_url in (
        "https://mcp.supabase.com/mcp?access_token=bad",
        "https://mcp.supabase.com/mcp?api_key=bad",
        "https://mcp.supabase.com/mcp?project_ref=demo-proj-1#frag",
        "https://mcp.supabase.com/mcp?project_ref=a&project_ref=b",
        "https://mcp.supabase.com/mcp?read_only=maybe",
    ):
        monkeypatch.setenv("SUPABASE_MCP_URL", bad_url)
        with pytest.raises(ValueError, match="documented query parameters"):
            supabase_server(tmp_path)

    monkeypatch.setenv(
        "SUPABASE_MCP_URL",
        "https://mcp.supabase.com/mcp?project_ref=demo-proj-1&read_only=true&features=database,docs",
    )
    assert supabase_server(tmp_path) == {
        "url": "https://mcp.supabase.com/mcp?project_ref=demo-proj-1&read_only=true&features=database,docs"
    }

    _clear_supabase_env(monkeypatch)
    (tmp_path / ".mcp.json").write_text(
        json.dumps(
            {"mcpServers": {"supabase": {"url": "https://mcp.supabase.com/mcp"}}}
        )
    )
    monkeypatch.setenv("SUPABASE_PROJECT_REF", "demo-proj-1")
    with pytest.raises(ValueError, match="Conflicting SUPABASE_PROJECT_REF"):
        supabase_server(tmp_path)

    (tmp_path / ".mcp.json").write_text(
        json.dumps({"mcpServers": {"supabase": {"url": "https://evil.example/mcp"}}})
    )
    with pytest.raises(ValueError, match="Unsupported existing Supabase MCP entry"):
        supabase_server(tmp_path)

    (tmp_path / ".mcp.json").write_text(
        json.dumps(
            {
                "mcpServers": {
                    "supabase": {
                        "type": "stdio",
                        "url": "https://mcp.supabase.com/mcp?project_ref=demo-proj-1",
                    }
                }
            }
        )
    )
    with pytest.raises(ValueError, match="Unsupported existing Supabase MCP entry"):
        supabase_server(tmp_path)

    (tmp_path / ".mcp.json").write_text(
        json.dumps(
            {
                "mcpServers": {
                    "supabase": {
                        "type": "http",
                        "serverUrl": "https://mcp.supabase.com/mcp?project_ref=demo-proj-1&read_only=true",
                    }
                }
            }
        )
    )
    with pytest.raises(ValueError, match="use 'url' instead of 'serverUrl'"):
        supabase_server(tmp_path)

    (tmp_path / ".mcp.json").write_text(
        json.dumps({"mcpServers": {"supabase": "https://mcp.supabase.com/mcp"}})
    )
    with pytest.raises(TypeError, match="expected an object"):
        supabase_server(tmp_path)

    _clear_supabase_env(monkeypatch)
    (tmp_path / ".mcp.json").write_text(
        json.dumps(
            {
                "mcpServers": {
                    "supabase": {
                        "type": "http",
                        "url": "https://mcp.supabase.com/mcp?project_ref=prod-ref&read_only=true",
                    }
                }
            }
        )
    )
    (tmp_path / ".codex").mkdir(exist_ok=True)
    (tmp_path / ".codex/config.toml").write_text(
        '[mcp_servers.supabase]\nurl = "https://mcp.supabase.com/mcp?read_only=true&project_ref=prod-ref"\n'
    )
    assert supabase_server(tmp_path) == {
        "url": "https://mcp.supabase.com/mcp?project_ref=prod-ref&read_only=true"
    }
    monkeypatch.setenv("SUPABASE_URL", "https://staging-ref.supabase.co")
    with pytest.raises(ValueError, match="Conflicting SUPABASE_URL project"):
        supabase_server(tmp_path)
    (tmp_path / ".mcp.json").unlink()
    (tmp_path / ".codex/config.toml").unlink()

    _clear_supabase_env(monkeypatch)
    monkeypatch.setenv("SUPABASE_PROJECT_REF", "INVALID REF!")
    with pytest.raises(ValueError, match="lowercase letters, digits and hyphens"):
        supabase_server(tmp_path)


def test_supabase_and_deno_manifests_are_protected() -> None:
    protected = (
        "supabase/config.toml",
        "supabase/config.jsonc",
        "apps/api/supabase/config.toml",
        "deno.json",
        "deno.jsonc",
        "deno.lock",
        "supabase/functions/deno.json",
        "supabase/functions/deno.lock",
    )
    for name in protected:
        assert change_size._is_protected(PurePosixPath(name)), name
    for name in ("other/config.toml", "config.jsonc", "src/app.ts"):
        assert not change_size._is_protected(PurePosixPath(name)), name


def test_sql_rls_auth_tokenizer_handles_comments_quotes_and_long_policies(
    tmp_path: Path,
) -> None:
    import hot_paths
    import whole_project
    from conftest import commit, init

    good_sql = """
/* CREATE POLICY "in_block" ON items USING (user_id = auth.uid());
   /* nested CREATE POLICY "nested" ON items USING (user_id = auth.role()); */ */
-- CREATE POLICY "in_line" ON items USING (user_id = auth.uid());
CREATE FUNCTION f() RETURNS text LANGUAGE sql AS $$
  CREATE POLICY "in_dollar" ON items USING (user_id = auth.uid());
$$;
CREATE FUNCTION g() RETURNS text LANGUAGE sql AS $body$
  CREATE POLICY "in_tagged" ON items USING (user_id = auth.jwt() ->> 'role');
$body$;
SELECT 'CREATE POLICY "in_str" ON items USING (user_id = auth.uid());';
CREATE POLICY "ok_uid" ON items FOR SELECT TO authenticated USING (user_id = (SELECT auth.uid()));
CREATE POLICY "ok_coalesce" ON items FOR SELECT TO authenticated USING (user_id = (SELECT COALESCE(auth.uid(), '00000000-0000-0000-0000-000000000000'::uuid)));
CREATE POLICY "ok_initplan_from" ON items FOR SELECT TO authenticated USING (owner = (SELECT auth.uid() FROM memberships m WHERE m.active AND m.user_id = auth.uid()));
CREATE POLICY "ok_jwt" ON items FOR SELECT TO authenticated USING ((((SELECT auth.jwt()) -> 'roles') ->> 0) = 'admin');
CREATE POLICY "ok_role" ON items FOR SELECT TO authenticated USING ((SELECT auth.role()) = 'authenticated');
ALTER TABLE items ADD COLUMN created_by uuid DEFAULT auth.uid();
"""
    assert supabase_setup.uncached_rls_auth_lines(good_sql) == []

    long_clauses = "  col = 'x' OR\n" * 600
    bad_sql = (
        'CREATE POLICY "with_comment" ON items FOR SELECT TO authenticated\n'
        "/* allow owner */ USING (user_id = auth.uid());\n"
        'CREATE POLICY "quoted_and_commented" ON items FOR SELECT TO authenticated USING (\n'
        '  user_id = "auth"."uid"() OR role_name = auth /* c */ . role()\n'
        ");\n"
        'CREATE POLICY "correlated_where" ON items FOR SELECT TO authenticated USING (\n'
        "  user_id = (SELECT auth.uid() WHERE items.active)\n"
        ");\n"
        'CREATE POLICY "correlated_bare_col" ON items FOR SELECT TO authenticated USING (\n'
        "  (SELECT auth.uid() = user_id)\n"
        ");\n"
        'ALTER POLICY "altered" ON items USING (user_id = auth.uid());\n'
        'CREATE POLICY "in_exists" ON items FOR SELECT TO authenticated USING (\n'
        "  EXISTS (SELECT 1 FROM memberships m WHERE m.org_id = items.org_id AND m.user_id = auth.uid())\n"
        ");\n"
        'CREATE POLICY "mixed" ON items FOR UPDATE TO authenticated\n'
        "  USING (user_id = (SELECT auth.uid()))\n"
        "  WITH CHECK (owner_id = auth.role());\n"
        'CREATE POLICY "long_policy" ON items FOR SELECT TO authenticated USING (\n'
        f"{long_clauses}"
        "  owner_id = auth.jwt() ->> 'sub'\n"
        ");\n"
    )
    hits = supabase_setup.uncached_rls_auth_lines(bad_sql)
    assert hits == [
        (2, "auth.uid()"),
        (4, "auth.uid()"),
        (4, "auth.role()"),
        (7, "auth.uid()"),
        (10, "auth.uid()"),
        (12, "auth.uid()"),
        (14, "auth.uid()"),
        (18, "auth.role()"),
        (620, "auth.jwt()"),
    ]

    non_git = tmp_path / "plain-dir"
    non_git.mkdir()
    (non_git / "a.sql").write_text(bad_sql)
    assert len(hot_paths.sql_rls_results(non_git, ["."])) == 9

    repo = tmp_path / "sql-repo"
    init(repo)
    (repo / "supabase/migrations").mkdir(parents=True)
    (repo / "supabase/migrations/001.sql").write_text(bad_sql)
    commit(repo, "sql")
    with pytest.raises(ValueError, match="HE-HOT-PATH"):
        whole_project.validate_whole_project(repo)
    assert len(hot_paths.sql_rls_results(repo, None)) == 9

    alias_repo = tmp_path / "alias-sb"
    init(alias_repo)
    (alias_repo / "deno.json").write_text(
        json.dumps({"imports": {"sb": "npm:@supabase/supabase-js@2.49.0"}}) + "\n"
    )
    (alias_repo / "src").mkdir()
    (alias_repo / "src/mod.ts").write_text('import { createClient } from "sb";\n')
    commit(alias_repo, "alias")
    assert "Supabase" in supabase_setup.integrated_services(alias_repo)

    (repo / "supabase/migrations/001.sql").write_text(good_sql)
    assert hot_paths.sql_rls_results(repo, None) == []
    whole_project.validate_whole_project(repo)


def test_supabase_round4_custom_domain_scoped_aliases_and_legacy_alias_mcp(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """Custom Cloud domains work with project ref, scoped/external importMaps stay scoped, and aliased legacy MCP is refused."""
    import re

    import mcp_setup
    from conftest import SOURCE, commit, init

    _clear_supabase_env(monkeypatch)
    custom = tmp_path / "custom-domain"
    custom.mkdir()
    monkeypatch.setenv("SUPABASE_URL", "https://api.example.com")
    monkeypatch.setenv("SUPABASE_PROJECT_REF", "abcdefghijklmnopqrst")
    assert supabase_setup.supabase_server(custom) == {
        "url": "https://mcp.supabase.com/mcp?project_ref=abcdefghijklmnopqrst&read_only=true"
    }

    legacy_alias = tmp_path / "legacy-alias"
    init(legacy_alias)
    (legacy_alias / ".mcp.json").write_text(
        json.dumps(
            {
                "mcpServers": {
                    "supabase-prod": {
                        "command": "npx",
                        "args": [
                            "-y",
                            "@supabase/mcp-server-supabase",
                            "--access-token",
                            "fake-token",
                        ],
                    }
                }
            }
        )
        + "\n"
    )
    commit(legacy_alias, "legacy")
    changes: dict[str, str] = {}
    with pytest.raises(ValueError, match="Legacy Supabase stdio"):
        mcp_setup.configure_mcp(legacy_alias, changes)
    assert ".agents/mcp_config.json" not in changes

    scoped = tmp_path / "scoped-alias"
    init(scoped)
    (scoped / "deno.json").write_text(
        json.dumps(
            {"scopes": {"./island/": {"db": "npm:@supabase/supabase-js@2.49.0"}}}
        )
        + "\n"
    )
    (scoped / "app").mkdir()
    (scoped / "app/main.ts").write_text(
        'import { x } from "db";\nexport const y = x;\n'
    )
    commit(scoped, "scoped")
    assert "Supabase" not in supabase_setup.integrated_services(scoped)

    ext_map = tmp_path / "ext-import-map"
    init(ext_map)
    (ext_map / "deno.json").write_text(
        json.dumps({"importMap": "./imports.json"}) + "\n"
    )
    (ext_map / "imports.json").write_text(
        json.dumps({"imports": {"sb": "npm:@supabase/supabase-js@2.49.0"}}) + "\n"
    )
    (ext_map / "src").mkdir()
    (ext_map / "src/mod.ts").write_text('import { createClient } from "sb";\n')
    commit(ext_map, "ext")
    assert "Supabase" in supabase_setup.integrated_services(ext_map)

    doc = (
        SOURCE / ".agents/skills/supabase-backend/references/deploy-and-mcp.md"
    ).read_text(encoding="utf-8")
    match = re.search(r"encrypted_regex: '([^']+)'", doc)
    assert match is not None
    pattern = re.compile(match[1])
    for secret_key in (
        "SUPABASE_SECRET_KEY",
        "POSTGRES_URL",
        "POSTGRES_URL_NON_POOLING",
        "DATABASE_URL",
    ):
        assert pattern.search(secret_key), secret_key
    for plain_key in ("SUPABASE_URL", "SUPABASE_PROJECT_REF"):
        assert not pattern.search(plain_key), plain_key


def test_supabase_round5_headers_case_sensitive_alias_override_and_private_ips(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """Reject literal headers on aliased Cloud MCP, preserve quoted SQL case, honor scope overrides, and block IP hosts."""
    import mcp_setup
    from conftest import commit, init

    hdr_repo = tmp_path / "cloud-headers"
    init(hdr_repo)
    (hdr_repo / ".mcp.json").write_text(
        json.dumps(
            {
                "mcpServers": {
                    "db": {
                        "type": "http",
                        "url": "https://mcp.supabase.com/mcp?project_ref=abcdefghijklmnopqrst&read_only=true",
                        "headers": {"Authorization": "Bearer secret-value"},
                    }
                }
            }
        )
        + "\n"
    )
    commit(hdr_repo, "headers")
    changes: dict[str, str] = {}
    with pytest.raises(ValueError, match="headers"):
        mcp_setup.configure_mcp(hdr_repo, changes)
    assert ".agents/mcp_config.json" not in changes

    quoted_case_bad = (
        'CREATE POLICY "bad_case" ON documents FOR SELECT TO authenticated USING (\n'
        '  owner = (SELECT auth.uid() FROM memberships AS "DOCUMENTS" WHERE documents.id > 0 LIMIT 1)\n'
        ");\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(quoted_case_bad) == [
        (2, "auth.uid()")
    ]
    quoted_case_ok = (
        'CREATE POLICY "ok_case" ON documents FOR SELECT TO authenticated USING (\n'
        '  owner = (SELECT auth.uid() FROM memberships AS "DOCUMENTS" WHERE "DOCUMENTS".user_id = auth.uid() LIMIT 1)\n'
        ");\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(quoted_case_ok) == []

    override = tmp_path / "override-alias"
    init(override)
    (override / "deno.json").write_text(
        json.dumps(
            {
                "imports": {"client": "npm:@supabase/supabase-js@2.49.0"},
                "scopes": {"./app/": {"client": "./local.ts"}},
            }
        )
        + "\n"
    )
    (override / "app").mkdir()
    (override / "app/main.ts").write_text(
        'import { x } from "client";\nexport const y = x;\n'
    )
    commit(override, "override")
    assert "Supabase" not in supabase_setup.integrated_services(override)

    _clear_supabase_env(monkeypatch)
    monkeypatch.setenv("SUPABASE_PROJECT_REF", "abcdefghijklmnopqrst")
    for ip_url in ("https://192.168.1.23:8443", "https://[fd00::1]:8443"):
        monkeypatch.setenv("SUPABASE_URL", ip_url)
        with pytest.raises(ValueError, match="conflicts with self-hosting"):
            supabase_setup.supabase_server(tmp_path)

    exact_scope = tmp_path / "exact-scope"
    init(exact_scope)
    (exact_scope / "deno.json").write_text(
        json.dumps(
            {
                "imports": {"client": "./local.ts"},
                "scopes": {"./feature": {"client": "npm:@supabase/supabase-js@2.49.0"}},
            }
        )
        + "\n"
    )
    (exact_scope / "feature").mkdir()
    (exact_scope / "feature/main.ts").write_text(
        'import { x } from "client";\nexport const y = x;\n'
    )
    commit(exact_scope, "exact")
    assert "Supabase" not in supabase_setup.integrated_services(exact_scope)


def test_supabase_round8_null_imports_subpath_and_do_block_rls(tmp_path: Path) -> None:
    """Inactive importMap vs imports:null, exact vs prefix alias subpaths, and DO $policy$ blocks."""
    from conftest import commit, init

    inactive_map = tmp_path / "inactive-map"
    init(inactive_map)
    (inactive_map / "deno.json").write_text(
        json.dumps(
            {"imports": {"client": "./local.ts"}, "importMap": "./import_map.json"}
        )
        + "\n"
    )
    (inactive_map / "import_map.json").write_text(
        json.dumps({"imports": {"client": "npm:@supabase/supabase-js@2.49.0"}}) + "\n"
    )
    (inactive_map / "src").mkdir()
    (inactive_map / "src/main.ts").write_text(
        'import { x } from "client";\nexport const y = x;\n'
    )
    commit(inactive_map, "inactive")
    assert "Supabase" not in supabase_setup.integrated_services(inactive_map)

    null_map = tmp_path / "null-imports-map"
    init(null_map)
    (null_map / "deno.json").write_text(
        json.dumps({"imports": None, "importMap": "./map.json"}) + "\n"
    )
    (null_map / "map.json").write_text(
        json.dumps({"imports": {"sb": "npm:@supabase/supabase-js@2.49.0"}}) + "\n"
    )
    (null_map / "src").mkdir()
    (null_map / "src/main.ts").write_text('import { createClient } from "sb";\n')
    commit(null_map, "null-imp")
    assert "Supabase" in supabase_setup.integrated_services(null_map)

    subpath_local = tmp_path / "subpath-local"
    init(subpath_local)
    (subpath_local / "deno.json").write_text(
        json.dumps(
            {
                "imports": {
                    "db": "npm:@supabase/supabase-js@2.49.0",
                    "db/types": "./lib.ts",
                }
            }
        )
        + "\n"
    )
    (subpath_local / "src").mkdir()
    (subpath_local / "src/main.ts").write_text('import type { Row } from "db/types";\n')
    commit(subpath_local, "subpath")
    assert "Supabase" not in supabase_setup.integrated_services(subpath_local)

    do_bad = (
        "DO $policy$\n"
        "BEGIN\n"
        "  IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE policyname = 'p') THEN\n"
        '    CREATE POLICY "p" ON items FOR SELECT USING (auth.uid() = user_id);\n'
        "  END IF;\n"
        "END $policy$;\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(do_bad) == [(4, "auth.uid()")]
    do_ok = do_bad.replace("auth.uid()", "(SELECT auth.uid())")
    assert supabase_setup.uncached_rls_auth_lines(do_ok) == []


def test_supabase_round9_subpath_scope_priority_and_dynamic_execute_rls(
    tmp_path: Path,
) -> None:
    """Detect unversioned/aliased Supabase subpaths, honor scoped prefix overrides, and scan EXECUTE dynamic policy SQL."""
    from conftest import commit, init

    unversioned = tmp_path / "unversioned-subpath"
    init(unversioned)
    (unversioned / "deno.json").write_text("{}\n")
    (unversioned / "src").mkdir()
    (unversioned / "src/cors.ts").write_text(
        'import { corsHeaders } from "npm:@supabase/supabase-js/cors";\nexport { corsHeaders };\n'
    )
    commit(unversioned, "unversioned")
    assert "Supabase" in supabase_setup.integrated_services(unversioned)

    aliased = tmp_path / "aliased-subpath"
    init(aliased)
    (aliased / "deno.json").write_text(
        json.dumps({"imports": {"db": "npm:@supabase/supabase-js@2.49.0"}}) + "\n"
    )
    (aliased / "src").mkdir()
    (aliased / "src/cors.ts").write_text(
        'import { corsHeaders } from "db/cors";\nexport { corsHeaders };\n'
    )
    commit(aliased, "aliased")
    assert "Supabase" in supabase_setup.integrated_services(aliased)

    scoped_prefix = tmp_path / "scoped-prefix-override"
    init(scoped_prefix)
    (scoped_prefix / "deno.json").write_text(
        json.dumps(
            {
                "imports": {"db/types": "npm:@supabase/supabase-js@2.49.0"},
                "scopes": {"./functions/": {"db/": "./lib/"}},
            }
        )
        + "\n"
    )
    (scoped_prefix / "functions").mkdir()
    (scoped_prefix / "functions/index.ts").write_text(
        'import type { Row } from "db/types";\nexport type { Row };\n'
    )
    commit(scoped_prefix, "scoped-prefix")
    assert "Supabase" not in supabase_setup.integrated_services(scoped_prefix)

    exec_dollar = (
        "DO $migration$\n"
        "BEGIN\n"
        "  EXECUTE $policy$\n"
        '    CREATE POLICY "p" ON items FOR SELECT USING (owner_id = auth.uid());\n'
        "  $policy$;\n"
        "END $migration$;\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(exec_dollar) == [(4, "auth.uid()")]
    exec_single = (
        "DO $$\n"
        "BEGIN\n"
        "  EXECUTE 'CREATE POLICY p ON items FOR SELECT USING (auth.uid() = owner_id)';\n"
        "END $$;\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(exec_single) == [(3, "auth.uid()")]
    exec_ok = exec_dollar.replace("auth.uid()", "(SELECT auth.uid())")
    assert supabase_setup.uncached_rls_auth_lines(exec_ok) == []


def test_supabase_round10_rls_type_col_from_col_dynamic_format_prefix_and_mcp_idempotency(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """Catch date-column SubPlans and E/format EXECUTE policies, allow local FROM InitPlans, honor longer pkg aliases, and rerun Codex MCP setup cleanly."""
    import mcp_setup
    from conftest import commit, init

    date_col_bad = (
        'CREATE POLICY "p" ON docs FOR SELECT USING (\n'
        "  owner = (SELECT CASE WHEN date >= DATE '2026-01-01' THEN auth.uid() END)\n"
        ");\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(date_col_bad) == [(2, "auth.uid()")]

    local_from_ok = (
        'CREATE POLICY "p" ON docs FOR SELECT USING (\n'
        "  owner = (SELECT auth.uid() FROM memberships m WHERE NOT disabled LIMIT 1)\n"
        ");\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(local_from_ok) == []

    schema_outer_bad = (
        "CREATE TABLE docs (id uuid, owner uuid, archived boolean);\n"
        "CREATE TABLE memberships (id uuid, disabled boolean);\n"
        'CREATE POLICY "p" ON docs FOR SELECT USING (\n'
        "  owner = (SELECT auth.uid() FROM memberships m WHERE NOT archived LIMIT 1)\n"
        ");\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(schema_outer_bad) == [
        (4, "auth.uid()")
    ]

    exec_e_bad = (
        "DO $$\n"
        "BEGIN\n"
        "  EXECUTE E'CREATE\\nPOLICY p ON docs USING (auth.uid() = owner)';\n"
        "END $$;\n"
    )
    assert len(supabase_setup.uncached_rls_auth_lines(exec_e_bad)) == 1

    exec_fmt_bad = (
        "DO $$\n"
        "BEGIN\n"
        "  EXECUTE format('CREATE POLICY %I ON %I USING (%s)', 'p', 'docs', 'auth.uid() = owner');\n"
        "END $$;\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(exec_fmt_bad) == [(3, "auth.uid()")]

    exec_fmt_lit_ok = (
        "DO $$\n"
        "BEGIN\n"
        "  EXECUTE format('SELECT %L', 'CREATE POLICY p ON docs USING (auth.uid() = owner)');\n"
        "END $$;\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(exec_fmt_lit_ok) == []

    longer_pkg = tmp_path / "longer-pkg"
    init(longer_pkg)
    (longer_pkg / "deno.json").write_text(
        json.dumps(
            {
                "imports": {
                    "sdk/": "./stubs/",
                    "sdk/api": "npm:@supabase/supabase-js@2.119.2",
                }
            }
        )
        + "\n"
    )
    (longer_pkg / "src").mkdir()
    (longer_pkg / "src/cors.ts").write_text(
        'import { corsHeaders } from "sdk/api/cors";\nexport { corsHeaders };\n'
    )
    commit(longer_pkg, "longer")
    assert "Supabase" in supabase_setup.integrated_services(longer_pkg)

    _clear_supabase_env(monkeypatch)
    idempotent = tmp_path / "codex-mcp-rerun"
    init(idempotent)
    (idempotent / "supabase").mkdir()
    (idempotent / "supabase/config.toml").write_text('project_id = "demo"\n')
    (idempotent / ".codex").mkdir()
    (idempotent / ".codex/config.toml").write_text(
        "[mcp_servers.supabase]\n"
        'url = "https://mcp.supabase.com/mcp?project_ref=abcdefghijklmnopqrst&read_only=true"\n'
        'enabled_tools = ["list_tables"]\n'
        "tool_timeout_sec = 90\n"
    )
    commit(idempotent, "seed")
    changes1: dict[str, str] = {}
    mcp_setup.configure_mcp(idempotent, changes1)
    for rel, content in changes1.items():
        dest = idempotent / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(content, encoding="utf-8")
    changes2: dict[str, str] = {}
    mcp_setup.configure_mcp(idempotent, changes2)
    assert changes2 == {}


def test_supabase_round11_schema_qualified_rls_format_args_comments_and_relative_py(
    tmp_path: Path,
) -> None:
    """Separate schema tables and infer outer policy cols in RLS, handle %2$s/%s and pg_catalog.format, and fix comment/relative imports."""
    import hot_paths
    from conftest import commit, init

    schema_split_bad = (
        "CREATE TABLE private.lookup (owner uuid);\n"
        "CREATE TABLE public.lookup (id int);\n"
        "CREATE TABLE public.docs (owner uuid);\n"
        'CREATE POLICY "p" ON public.docs FOR SELECT USING (\n'
        "  (SELECT auth.uid() FROM public.lookup WHERE owner IS NOT NULL) = owner\n"
        ");\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(schema_split_bad) == [
        (5, "auth.uid()")
    ]

    standalone_outer_bad = (
        'CREATE POLICY "p" ON public.docs FOR SELECT USING (\n'
        "  (SELECT auth.uid() FROM public.lookup WHERE owner IS NOT NULL) = owner\n"
        ");\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(standalone_outer_bad) == [
        (2, "auth.uid()")
    ]

    split_repo = tmp_path / "split-sql"
    init(split_repo)
    (split_repo / "supabase/migrations").mkdir(parents=True)
    (split_repo / "supabase/migrations/001_tables.sql").write_text(
        "CREATE TABLE private.lookup (secret boolean);\n"
        "CREATE TABLE public.lookup (id int);\n"
        "CREATE TABLE public.docs (owner uuid, secret boolean);\n"
    )
    (split_repo / "supabase/migrations/002_rls.sql").write_text(
        'CREATE POLICY "p" ON public.docs FOR SELECT USING (\n'
        "  (SELECT auth.uid() FROM public.lookup WHERE secret) = owner\n"
        ");\n"
    )
    commit(split_repo, "migrations")
    assert len(hot_paths.sql_rls_results(split_repo, None)) == 1

    fmt_pos = (
        "DO $$\n"
        "BEGIN\n"
        "  EXECUTE format('create policy p on public.docs using (%2$s = %s)', 'unused', 'owner', 'auth.uid()');\n"
        "END $$;\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(fmt_pos) == [(3, "auth.uid()")]

    fmt_pg_cat = (
        "DO $$\n"
        "BEGIN\n"
        "  EXECUTE pg_catalog.format('create policy p on public.docs using (%s = %s)', 'owner', 'auth.uid()');\n"
        "END $$;\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(fmt_pg_cat) == [(3, "auth.uid()")]

    comment_imp = tmp_path / "comment-imp"
    init(comment_imp)
    (comment_imp / "src").mkdir()
    (comment_imp / "src/db.ts").write_text(
        'import { createClient } from /* SDK */ "npm:@supabase/supabase-js@2.100.0";\nexport { createClient };\n'
    )
    commit(comment_imp, "comment")
    assert "Supabase" in supabase_setup.integrated_services(comment_imp)

    rel_py = tmp_path / "rel-py"
    init(rel_py)
    (rel_py / "pkg").mkdir()
    (rel_py / "pkg/supabase.py").write_text("def create_client():\n    return None\n")
    (rel_py / "pkg/app.py").write_text("from .supabase import create_client\n")
    commit(rel_py, "rel-py")
    assert "Supabase" not in supabase_setup.integrated_services(rel_py)


def test_supabase_round12_chronological_ddl_whole_project_parity_file_scope_and_width_format(
    tmp_path: Path,
) -> None:
    """Replay DDL chronologically in both hot_paths and whole_project (including RENAME COLUMN), handle file:// scopes, and format('%*s', ...)."""
    import hot_paths
    import whole_project
    from conftest import commit, init

    ok_repo = tmp_path / "r12-parity-ok"
    init(ok_repo)
    (ok_repo / "supabase/migrations").mkdir(parents=True)
    (ok_repo / "supabase/migrations/001_init.sql").write_text(
        "CREATE TABLE public.docs (id uuid PRIMARY KEY, owner uuid); ALTER TABLE public.docs ENABLE ROW LEVEL SECURITY;\n"
        "CREATE TABLE public.lookup (id uuid PRIMARY KEY, owner uuid);\n"
    )
    (ok_repo / "supabase/migrations/002_policy.sql").write_text(
        'CREATE POLICY "p" ON public.docs FOR SELECT USING (\n'
        "  (SELECT auth.uid() FROM public.lookup WHERE owner IS NOT NULL LIMIT 1) = owner\n"
        ");\n"
    )
    commit(ok_repo, "ok")
    assert hot_paths.sql_rls_results(ok_repo, None) == []
    whole_project.validate_whole_project(ok_repo)

    renamed_repo = tmp_path / "r12-rename-bad"
    init(renamed_repo)
    (renamed_repo / "supabase/migrations").mkdir(parents=True)
    (renamed_repo / "supabase/migrations/001_init.sql").write_text(
        "CREATE TABLE public.docs (id uuid PRIMARY KEY, owner uuid); ALTER TABLE public.docs ENABLE ROW LEVEL SECURITY;\n"
        "CREATE TABLE public.lookup (id uuid PRIMARY KEY, owner uuid);\n"
    )
    (renamed_repo / "supabase/migrations/002_rename.sql").write_text(
        "ALTER TABLE public.lookup RENAME COLUMN owner TO account_id;\n"
    )
    (renamed_repo / "supabase/migrations/003_policy.sql").write_text(
        'CREATE POLICY "p" ON public.docs FOR SELECT USING (\n'
        "  (SELECT auth.uid() FROM public.lookup WHERE owner IS NOT NULL LIMIT 1) IS NOT NULL\n"
        ");\n"
    )
    commit(renamed_repo, "renamed")
    assert len(hot_paths.sql_rls_results(renamed_repo, None)) == 1
    with pytest.raises(ValueError, match="HE-HOT-PATH"):
        whole_project.validate_whole_project(renamed_repo)

    width_fmt = (
        "DO $$\n"
        "BEGIN\n"
        "  EXECUTE pg_catalog.format('%*s', 1, 'CREATE POLICY p ON docs USING (owner = auth.uid())');\n"
        "END $$;\n"
    )
    assert supabase_setup.uncached_rls_auth_lines(width_fmt) == [(3, "auth.uid()")]

    file_scope = tmp_path / "r12-file-scope"
    init(file_scope)
    (file_scope / "src").mkdir()
    scope_uri = (file_scope / "src").resolve().as_uri().rstrip("/") + "/"
    (file_scope / "deno.json").write_text(
        json.dumps(
            {"scopes": {scope_uri: {"client": "npm:@supabase/supabase-js@2.49.1"}}}
        )
        + "\n"
    )
    (file_scope / "src/app.ts").write_text(
        'import { createClient } from "client";\nexport { createClient };\n'
    )
    commit(file_scope, "scope")
    assert "Supabase" in supabase_setup.integrated_services(file_scope)


def test_supabase_url_validation_parses_each_url_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    orig, calls = supabase_setup.urlparse, list[str]()

    def spy(url: str) -> object:
        calls.append(url)
        return orig(url)

    monkeypatch.setattr(supabase_setup, "urlparse", spy)
    local, ref = "http://127.0.0.1:54321/mcp", "a" * 20
    cloud = f"https://mcp.supabase.com/mcp?project_ref={ref}"
    assert supabase_setup._is_local_supabase_mcp_url(local) and len(calls) == 1
    supabase_setup._validate_url_entry(".mcp.json", {"type": "http", "url": local})
    assert (
        supabase_setup._resolve_cloud_url([{"url": cloud}], ref) == cloud
        and len(calls) == 3
    )
    calls.clear()
    mcp = {"mcpServers": {"supabase": {"type": "http", "url": cloud}}}
    (tmp_path / ".mcp.json").write_text(json.dumps(mcp))
    monkeypatch.setenv("SUPABASE_URL", f"https://{ref}.supabase.co")
    assert (
        supabase_setup.supabase_server(tmp_path) == {"url": cloud}
        and calls.count(cloud) == 1
    )
