"""HE-LIVING-DOCS: a core doc fails when it names a CLI flag, exported symbol or config key removed by this branch."""

import json
import sys
from pathlib import Path

import doc_checks
import pytest
from comments import validate_rules
from conftest import commit, git
from doc_fixtures import branch_refusal, project


def test_a_removed_flag_exported_name_or_config_key_still_named_in_a_core_doc_fails(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a removed CLI flag, exported symbol or config key named in a core doc fails."""
    files = {
        "README.md": (
            "# Tool\n"
            "Pass `--legacy-mode` to run the old path.\n"
            "Call `legacy_export()` from Python or `renderLegacy` from TypeScript.\n"
            "Rust exposes `old_rust_api`, Go exposes `OldGoHandler`.\n"
            "Configure `legacy_timeout` in `config.json` and `old_toml_flag` in `settings.toml`.\n"
            "YAML accepts `old_yaml_opt`, `quoted_toml_key`, `quoted_yaml_key`.\n"
            "Constants `DEFAULT_TIMEOUT` and `DefaultGoTimeout` and `npm run configure -- legacy_timeout=30`.\n"
            "Feature flag `--feature-flag` and codex key `codex_old_key`.\n"
            "```sh\ntool --fenced-flag\n```\n"
        ),
        "cli.py": (
            "DEFAULT_TIMEOUT = 30\n\n"
            "def legacy_export() -> int:\n    return 1\n\n"
            "FLAGS = ['--legacy-mode', '--fenced-flag', '--keep-mode']\n"
        ),
        "features/billing/cli.py": "FLAGS = ['--feature-flag']\n",
        ".codex/config.toml": "codex_old_key = true\n",
        "src/ui.ts": "export function renderLegacy(): number { return 1; }\nexport const kept = 2;\n",
        "src/lib.rs": "pub fn old_rust_api() -> u8 { 1 }\npub fn kept_api() -> u8 { 2 }\n",
        "cmd/app.go": (
            "package main\n"
            "const DefaultGoTimeout = 30\n"
            "func OldGoHandler() {}\n"
            "func KeptGoHandler() {}\n"
        ),
        "cmd/app_test.go": 'package main\nvar x = "--legacy-mode"\n',
        "config.json": json.dumps({"legacy_timeout": 30, "keep_timeout": 60}) + "\n",
        "settings.toml": 'old_toml_flag = true\n"quoted_toml_key" = 1\nkeep_toml_flag = true\n',
        "config.yaml": 'old_yaml_opt: 1\n"quoted_yaml_key": 2\nkeep_yaml_opt: 3\n',
        "package.json": json.dumps({"scripts": {"configure": "echo ok"}}) + "\n",
    }
    root = project(tmp_path, files)
    base = git(root, "rev-parse", "HEAD")
    (root / "cli.py").write_text("FLAGS = ['--keep-mode']\n")
    (root / "features/billing/cli.py").write_text("FLAGS = []\n")
    (root / ".codex/config.toml").write_text("keep = true\n")
    (root / "src/ui.ts").write_text("export const kept = 2;\n")
    (root / "src/lib.rs").write_text("pub fn kept_api() -> u8 { 2 }\n")
    (root / "cmd/app.go").write_text("package main\nfunc KeptGoHandler() {}\n")
    (root / "config.json").write_text(json.dumps({"keep_timeout": 60}) + "\n")
    (root / "settings.toml").write_text("keep_toml_flag = true\n")
    (root / "config.yaml").write_text("keep_yaml_opt: 3\n")

    message = branch_refusal(root, base)
    assert (
        "`--legacy-mode` was removed by this branch but a core doc still names it at README.md:2"
        in message
    )
    assert (
        "`legacy_export` was removed by this branch but a core doc still names it at README.md:3"
        in message
    )
    assert (
        "`renderLegacy` was removed by this branch but a core doc still names it at README.md:3"
        in message
    )
    assert (
        "`old_rust_api` was removed by this branch but a core doc still names it at README.md:4"
        in message
    )
    assert (
        "`OldGoHandler` was removed by this branch but a core doc still names it at README.md:4"
        in message
    )
    assert (
        "`legacy_timeout` was removed by this branch but a core doc still names it at README.md:5"
        in message
    )
    assert (
        "`old_toml_flag` was removed by this branch but a core doc still names it at README.md:5"
        in message
    )
    assert (
        "`old_yaml_opt` was removed by this branch but a core doc still names it at README.md:6"
        in message
    )
    assert (
        "`quoted_toml_key` was removed by this branch but a core doc still names it at README.md:6"
        in message
    )
    assert (
        "`quoted_yaml_key` was removed by this branch but a core doc still names it at README.md:6"
        in message
    )
    assert (
        "`DEFAULT_TIMEOUT` was removed by this branch but a core doc still names it at README.md:7"
        in message
    )
    assert (
        "`DefaultGoTimeout` was removed by this branch but a core doc still names it at README.md:7"
        in message
    )
    assert (
        "`legacy_timeout` was removed by this branch but a core doc still names it at README.md:7"
        in message
    )
    assert (
        "`--feature-flag` was removed by this branch but a core doc still names it at README.md:8"
        in message
    )
    assert (
        "`codex_old_key` was removed by this branch but a core doc still names it at README.md:8"
        in message
    )
    assert (
        "`--fenced-flag` was removed by this branch but a core doc still names it at README.md:10"
        in message
    )

    (root / "README.md").write_text("# Tool\nPass `--keep-mode`.\n")
    validate_rules(root, base, True, True)

    upper = project(
        tmp_path,
        {
            "README.MD": "# Tool\nPass `--upper-only`.\n",
            "cli.py": "FLAGS = ['--upper-only', '--keep']\n",
        },
        "upper",
    )
    upper_base = git(upper, "rev-parse", "HEAD")
    (upper / "cli.py").write_text("FLAGS = ['--keep']\n")
    assert "`--upper-only`" in branch_refusal(upper, upper_base)


def test_reexports_bindings_dotted_toml_rst_and_moved_to_tests_fail(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: multiline re-exports, Python re-export aliases, bindings, short-prefix dotted TOML keys, .rst docs and moves into tests/ are caught; TOML table rewrites pass."""
    files = {
        "README.md": (
            "# Tool\n"
            "Import `legacyClient`, `LegacyClient` or `default_timeout`.\n"
            "Set `db.legacy_timeout` and `server.kept_timeout` in `settings.toml`.\n"
            "Pass `--rst-masked` and call `dropped_api`.\n"
            "Dart builds keys with `cacheKey()` and bodies with `requestBody` and `jsonEncode()`.\n"
        ),
        "lib/cache.dart": (
            "String cacheKey(String id) => 'user=$id';\nString keptKey() => 'k';\n"
            "String get requestBody => isForm ? 'data=$data' : jsonEncode(data);\n"
        ),
        "docs/cli.rst": "CLI\n===\nPass ``--rst-masked``.\n",
        "src/index.ts": 'export { current as legacyClient, keptExport } from "./client";\n',
        "pkg/__init__.py": "from .client import Client as LegacyClient\nfrom .client import Keep\n",
        "config.py": "default_timeout = 30\nkeep_timeout = 60\nFLAGS = ['--rst-masked']\n",
        "settings.toml": (
            "db.legacy_timeout = 30\n"
            "server.legacy_timeout = 45\n"
            "server.kept_timeout = 60\n"
        ),
        "api.py": (
            "def dropped_api() -> int:\n    return 1\n\n"
            "def kept_api_one() -> int:\n    return 2\n\n"
            "def kept_api_two() -> int:\n    return 3\n\n"
            "def kept_api_three() -> int:\n    return 4\n"
        ),
    }
    root = project(tmp_path, files)
    base = git(root, "rev-parse", "HEAD")
    (root / "src/index.ts").write_text('export { keptExport } from "./client";\n')
    (root / "pkg/__init__.py").write_text("from .client import Keep\n")
    (root / "config.py").write_text("keep_timeout = 60\nFLAGS = []\n")
    (root / "lib/cache.dart").write_text("String keptKey() => 'k';\n")
    (root / "settings.toml").write_text(
        "[server]\nlegacy_timeout = 45\nkept_timeout = 60\n"
    )
    (root / "tests").mkdir()
    git(root, "mv", "api.py", "tests/api_fixture.py")
    (root / "tests/api_fixture.py").write_text(
        "def kept_api_one() -> int:\n    return 2\n\n"
        "def kept_api_two() -> int:\n    return 3\n\n"
        "def kept_api_three() -> int:\n    return 4\n"
    )

    message = branch_refusal(root, base)
    for expected in (
        "`legacyClient` was removed by this branch but a core doc still names it at README.md:2",
        "`LegacyClient` was removed by this branch but a core doc still names it at README.md:2",
        "`default_timeout` was removed by this branch but a core doc still names it at README.md:2",
        "`db.legacy_timeout` was removed by this branch but a core doc still names it at README.md:3",
        "`--rst-masked` was removed by this branch but a core doc still names it at README.md:4",
        "`dropped_api` was removed by this branch but a core doc still names it at README.md:4",
        "`cacheKey` was removed by this branch but a core doc still names it at README.md:5",
        "`requestBody` was removed by this branch but a core doc still names it at README.md:5",
    ):
        assert expected in message, message
    assert "kept_timeout" not in message, message
    assert "jsonEncode" not in message, message


def test_private_multiline_import_and_qualified_toml_boundaries(tmp_path: Path) -> None:
    """HE-LIVING-DOCS: private multiline import aliases pass, removed TOML tables keep qualified identity, dotted keys use boundaries, and inline TOML tables preserve keys."""
    files = {
        "README.md": (
            "# Tool\n"
            "Standalone example uses `privateAlias`, `test_db.legacy_timeout`, `server.legacy_timeout` and `limits.request_timeout`.\n"
            "Old table `server.pool`, old key `db.legacy_timeout`, Dart `requestTimeout`, `onDisconnect` and `buildLabel()`, "
            "compact `escaped_legacy`, inline `inline_srv.old_opt` and array `endpoints.retry_limit`.\n"
        ),
        "src/app.ts": (
            'import {\n  helper as privateAlias,\n  keptImport,\n} from "./internal";\n'
            "export const ok = keptImport;\n"
        ),
        "lib/config.dart": (
            "const Duration requestTimeout = Duration(seconds: 30);\n"
            "final void Function() onDisconnect = closeConnection;\n"
            "String buildLabel({String prefix = 'app'}) => prefix;\n"
        ),
        "compact.json": '{"quote":"\\"", "escaped_legacy":30, "keep_json":1}\n',
        "settings.toml": (
            "db.legacy_timeout = 30\n"
            "test_db.legacy_timeout = 60\n"
            "server.legacy_timeout = 30\n"
            "inline_srv = { old_opt = 30, keep_alive = true }\n"
            'endpoints = [{ address = "localhost", retry_limit = 3 }]\n\n'
            "[app]\n"
            "limits = { request_timeout = 30, max_connections = 20 }\n\n"
            "[staging.db]\n"
            "legacy_timeout = 90\n\n"
            "[server.pool]\nsize = 4\n\n"
            "[worker.pool]\nsize = 4\n"
        ),
    }
    root = project(tmp_path, files)
    base = git(root, "rev-parse", "HEAD")
    (root / "src/app.ts").write_text(
        'import {\n  keptImport,\n} from "./internal";\nexport const ok = keptImport;\n'
    )
    (root / "lib/config.dart").write_text(
        "const Duration keepTimeout = Duration(seconds: 60);\n"
    )
    (root / "compact.json").write_text('{"quote":"\\"", "keep_json":1}\n')
    (root / "settings.toml").write_text(
        "test_db.legacy_timeout = 60\n"
        "server = { legacy_timeout = 30 }\n"
        "inline_srv = { keep_alive = true }\n"
        'endpoints = [{ address = "localhost" }]\n\n'
        "[app]\n"
        "limits = { request_timeout = 30, max_connections = 50 }\n\n"
        "[staging.db]\n"
        "legacy_timeout = 90\n\n"
        "[worker.pool]\nsize = 4\n"
    )
    message = branch_refusal(root, base)
    for expected in (
        "`server.pool` was removed by this branch but a core doc still names it at README.md:3",
        "`db.legacy_timeout` was removed by this branch but a core doc still names it at README.md:3",
        "`requestTimeout` was removed by this branch but a core doc still names it at README.md:3",
        "`onDisconnect` was removed by this branch but a core doc still names it at README.md:3",
        "`buildLabel` was removed by this branch but a core doc still names it at README.md:3",
        "`escaped_legacy` was removed by this branch but a core doc still names it at README.md:3",
        "`inline_srv.old_opt` was removed by this branch but a core doc still names it at README.md:3",
        "`endpoints.retry_limit` was removed by this branch but a core doc still names it at README.md:3",
    ):
        assert expected in message, message
    assert "`privateAlias`" not in message, message
    assert "`server.legacy_timeout`" not in message, message
    assert "`limits.request_timeout`" not in message, message
    assert "README.md:2" not in message, message

    (root / "README.md").write_text(
        "# Tool\n"
        "Standalone example uses `privateAlias`, `test_db.legacy_timeout`, `server.legacy_timeout` and `limits.request_timeout`.\n"
    )
    validate_rules(root, base, True, True)


def test_importing_and_running_doc_symbols_on_ordinary_edit_compiles_no_regex(
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: loading doc_symbols and scanning a top-level declaration edit compiles zero regexes."""
    import importlib
    import re

    import doc_symbols

    compiled: list[str | bytes] = []
    real_compile = re.compile

    def spy_compile(
        pattern: str | bytes, flags: int = 0
    ) -> re.Pattern[str] | re.Pattern[bytes]:
        compiled.append(pattern)
        return real_compile(pattern, flags)

    monkeypatch.delitem(sys.modules, "removed_tests", raising=False)
    monkeypatch.setattr(re, "compile", spy_compile)
    importlib.reload(doc_symbols)
    hits = doc_symbols.removed_symbol_hits(
        tmp_path,
        ["README.md", "app.py"],
        {"README.md": "# App\n", "app.py": "def keep(x: int) -> int:\n    return x\n"},
        ["README.md"],
        {"app.py": [(1, "def keep() -> int:"), (2, "    return 1")]},
    )
    assert hits == []
    assert compiled == [], compiled


def test_a_name_still_present_elsewhere_in_the_project_passes(tmp_path: Path) -> None:
    """HE-LIVING-DOCS: a moved symbol, flag or key, a CSS custom property, an HTML comment, or plain prose passes."""
    files = {
        "README.md": (
            "# Tool\n"
            "Use `--shared-flag`, `moved_helper` and `shared_key`.\n"
            "Style uses `--brand-color` and prose mentions removed_prose_word.\n"
            "<!-- `--commented-flag` `commented_fn` -->\n"
        ),
        "a.py": (
            "def moved_helper() -> int:\n    return 1\n\n"
            "def removed_prose_word() -> int:\n    return 2\n\n"
            "def commented_fn() -> int:\n    return 3\n\n"
            "FLAGS = ['--shared-flag', '--commented-flag']\n"
        ),
        "b.py": "def kept() -> int:\n    return 0\n",
        "styles.css": ":root { --brand-color: #111; }\n",
        "config.json": json.dumps({"shared_key": 1}) + "\n",
        "other.json": json.dumps({"shared_key": 2}) + "\n",
    }
    root = project(tmp_path, files)
    base = git(root, "rev-parse", "HEAD")
    (root / "a.py").write_text("FLAGS = []\n")
    (root / "b.py").write_text(
        "def moved_helper() -> int:\n    return 1\n\nFLAGS = ['--shared-flag']\n"
    )
    (root / "styles.css").write_text(":root { --other: #222; }\n")
    (root / "config.json").write_text("{}\n")
    validate_rules(root, base, True, True)


_GIT_CALLS: list[list[str]] = []
_RECORDING = [False]


def _record_git(event: str, arguments: tuple[object, ...]) -> None:
    if _RECORDING[0] and event == "subprocess.Popen":
        command = arguments[1]
        if isinstance(command, list) and command and command[0] == "git":
            _GIT_CALLS.append([str(part) for part in command])


sys.addaudithook(_record_git)


def _no_doc_hits(*_: object) -> list[str]:
    return []


def _run_and_count_git(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name: str, enabled: bool
) -> list[list[str]]:
    files = {
        "README.md": "# App\nUse `--keep`.\n",
        "cli.py": "def old_sym() -> int:\n    return 1\n\nFLAGS = ['--old-flag', '--keep']\n",
        "config.json": json.dumps({"old_key": 1, "keep": 2}) + "\n",
    }
    root = project(tmp_path, files, name)
    base = git(root, "rev-parse", "HEAD")
    (root / "cli.py").write_text("FLAGS = ['--keep']\n")
    (root / "config.json").write_text(json.dumps({"keep": 2}) + "\n")
    commit(root, "remove old names")
    _GIT_CALLS.clear()
    _RECORDING[0] = True
    try:
        with monkeypatch.context() as patch:
            if not enabled:
                patch.setattr(doc_checks, "doc_hits", _no_doc_hits)
            validate_rules(root, base, True, True)
    finally:
        _RECORDING[0] = False
    return [
        [part.replace(str(root), "ROOT").replace(base, "BASE") for part in call]
        for call in _GIT_CALLS
    ]


def test_removing_a_name_flag_or_config_key_adds_no_extra_git_call(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-LIVING-DOCS: checking removed symbols, flags and config keys reuses the diff and adds zero git calls."""
    with_check = _run_and_count_git(tmp_path, monkeypatch, "on", True)
    without_check = _run_and_count_git(tmp_path, monkeypatch, "off", False)
    assert with_check
    assert with_check == without_check
