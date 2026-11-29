"""HE-NO-SWITCH-OFF: Vulture/Deptry switch-off refusal, tool-config parity, test-only private helpers and empty Python files."""

import json
import time
import tomllib
from pathlib import Path

import gate_config
import pytest
import python_dead_code as pdc
import python_package_layout as py_layout
import whole_project
from conftest import SOURCE, commit, init


def _repo(tmp_path: Path, files: dict[str, str]) -> Path:
    root = tmp_path / "repo"
    root.parent.mkdir(parents=True, exist_ok=True)
    init(root)
    for rel, content in files.items():
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content)
    commit(root, "seed")
    return root


@pytest.mark.parametrize(
    ("command", "expected"),
    [
        (["vulture", "src", "--min-confidence", "61"], "min_confidence"),
        (["vulture", "src", "--min-confidence=80"], "min_confidence"),
        (["uvx", "vulture@latest", "src", "--min-confidence", "100"], "min_confidence"),
        (["vulture", "src", "--make-whitelist"], "make_whitelist"),
        (["vulture", "src", "--ignore-names", "*"], "wildcard"),
        (["vulture", "src", "--ignore-names", "visit_*"], "wildcard"),
        (["vulture", "src", "--ignore-names", "helper?"], "wildcard"),
        (["vulture", "src", "--ignore-names", "[a-z]_fn"], "wildcard"),
        (["vulture", "src", "--ignore-names", "not_an_entry"], "non-entry-point"),
        (["vulture", "src", "--ignore-decorators", "@*"], "wildcard decorator"),
        (["vulture", "src", "--ignore-decorators", "*"], "wildcard decorator"),
        (["vulture", "src", "--ignore-decorators", "@app.*"], "wildcard decorator"),
        (["vulture", "src", "--exclude", "legacy"], "excludes tracked Python file"),
        (["vulture", "src", "--exclude=*legacy*"], "excludes tracked Python file"),
        (["vulture", "src", "--config", "../outside.toml"], "outside the package"),
        (["vulture", "src", "--min-conf", "100"], "unlisted or abbreviated flag"),
        (["vulture", "src", "--make-white"], "unlisted or abbreviated flag"),
        (["vulture", "src", "--conf=../outside.toml"], "unlisted or abbreviated flag"),
        (["vulture", "src", "--ign=foo"], "unlisted or abbreviated flag"),
    ],
)
def test_vulture_gate_command_refuses_switch_offs(
    tmp_path: Path, command: list[str], expected: str
) -> None:
    """HE-NO-SWITCH-OFF: Vulture gate commands refuse confidence raises, whitelists, wildcards and file drops."""
    root = _repo(
        tmp_path,
        {
            "src/app.py": "VALUE = 1\n",
            "src/legacy.py": "OLD = 2\n",
        },
    )
    gate: gate_config.Gate = {
        "name": "dead-code",
        "role": "dead-code",
        "command": command,
    }
    with pytest.raises(ValueError, match=f"HE-NO-SWITCH-OFF.*{expected}"):
        gate_config.validate_gate(gate, root, set(), "python")


def test_vulture_gate_allows_valid_confidence_entry_points_decorators_and_exempt_excludes(
    tmp_path: Path,
) -> None:
    """HE-NO-SWITCH-OFF: Vulture accepts confidence <= 60, declared entry points, concrete decorators and exempt excludes."""
    root = _repo(
        tmp_path,
        {
            "pyproject.toml": (
                '[project]\nname = "demo"\nversion = "0.1.0"\n\n'
                '[project.scripts]\ndemo = "pkg.cli:run_cli"\n\n'
                '[project.gui-scripts]\ndemo-ui = "pkg.gui:open_gui"\n'
            ),
            ".gitattributes": "src/generated.py linguist-generated=true\n",
            "src/app.py": "VALUE = 1\n",
            "src/generated.py": "GEN = 1\n",
            "docs/conf.py": 'project = "demo"\n',
            ".hooks/hook.py": "HOOK = 1\n",
            "packages/child/pyproject.toml": '[project]\nname = "child"\nversion = "0.1.0"\n',
            "packages/child/uv.lock": "version = 1\n",
            "packages/child/mod.py": "CHILD = 1\n",
        },
    )
    gate: gate_config.Gate = {
        "name": "dead-code",
        "role": "dead-code",
        "command": [
            "uvx",
            "vulture@latest",
            "src",
            "--min-confidence",
            "60",
            "--ignore-names",
            "run_cli,open_gui",
            "--ignore-decorators",
            "@app.route",
            "--exclude",
            "docs,.hooks,packages/child,src/generated.py",
        ],
    }
    gate_config.validate_gate(gate, root, set(), "python")


@pytest.mark.parametrize(
    ("toml_body", "expected"),
    [
        ("min_confidence = 80\n", "min_confidence"),
        ("make_whitelist = true\n", "make_whitelist"),
        ('ignore_names = ["visit_*"]\n', "wildcard"),
        ('ignore_names = ["unused_helper"]\n', "non-entry-point"),
        ('ignore_decorators = ["@*"]\n', "wildcard decorator"),
        ('exclude = ["src/legacy.py"]\n', "excludes tracked Python file"),
    ],
)
def test_pyproject_vulture_switch_offs_fail_whole_project(
    tmp_path: Path, toml_body: str, expected: str
) -> None:
    """HE-NO-SWITCH-OFF: [tool.vulture] switch-offs in pyproject.toml fail whole_project validation."""
    root = _repo(
        tmp_path,
        {
            "pyproject.toml": f"[tool.vulture]\n{toml_body}",
            "src/legacy.py": "OLD = 1\n",
        },
    )
    with pytest.raises(ValueError, match=expected):
        whole_project.validate_whole_project(root)


def test_vulture_config_resolution_matches_cli_over_toml_precedence(
    tmp_path: Path,
) -> None:
    root = _repo(
        tmp_path,
        {
            "pyproject.toml": (
                '[tool.vulture]\npaths = ["src"]\nmin_confidence = 80\n'
                'exclude = ["legacy"]\nignore_names = ["a"]\n'
            ),
            "custom.toml": '[tool.vulture]\npaths = ["pkg"]\nmin_confidence = 75\n',
            "src/a.py": "X = 1\n",
            "src/legacy/old.py": "Y = 2\n",
            "pkg/b.py": "Z = 3\n",
        },
    )
    from_toml = pdc.resolve_vulture_config(root, [])
    assert from_toml["min_confidence"] == 80
    assert from_toml["paths"] == ["src"]
    assert pdc.vulture_scanned_files(root, from_toml) == ["src/a.py"]

    overridden = pdc.resolve_vulture_config(
        root, ["--min-confidence", "60", "--exclude", "none", "--", "pkg"]
    )
    assert overridden["min_confidence"] == 60
    assert overridden["paths"] == ["pkg"]
    assert pdc.vulture_scanned_files(root, overridden) == ["pkg/b.py"]

    custom = pdc.resolve_vulture_config(root, ["--config", "custom.toml"])
    assert custom["min_confidence"] == 75
    assert custom["paths"] == ["pkg"]


@pytest.mark.parametrize(
    ("command", "expected"),
    [
        (["deptry", ".", "--ignore", "DEP001,DEP002"], "ignores deptry rules"),
        (["deptry", ".", "-i", "DEP003"], "ignores deptry rules"),
        (["deptry", ".", "-iDEP001"], "ignores deptry rules"),
        (["deptry", ".", "-viDEP002"], "ignores deptry rules"),
        (["deptry", ".", "-vi", "DEP002"], "ignores deptry rules"),
        (["deptry", ".", "--ignore=DEP004"], "ignores deptry rules"),
        (
            ["deptry", ".", "--per-rule-ignores", "DEP001=foo|bar"],
            "per_rule_ignores",
        ),
        (["deptry", ".", "-pri", "DEP002=pkg"], "per_rule_ignores"),
        (["deptry", ".", "-pri=DEP001=foo"], "per_rule_ignores"),
        (["deptry", ".", "--exclude", "^src/"], "deptry exclude"),
        (["deptry", ".", "-e", "src"], "deptry exclude"),
        (["deptry", ".", "-esrc"], "deptry exclude"),
        (["deptry", ".", "-ve^src/"], "deptry exclude"),
        (["deptry", ".", "-ee=^src/"], "deptry extend_exclude"),
        (
            ["deptry", ".", "--extend-exclude", "^src/app\\.py$"],
            "deptry extend_exclude",
        ),
        (
            ["deptry", ".", "--extend-exclude", r".*app\.py\z"],
            "deptry extend_exclude",
        ),
        (
            ["deptry", ".", "--extend-exclude", r"(?-u)src"],
            "unreadable deptry regex",
        ),
        (["deptry", ".", "--exclude", "[unclosed"], "unreadable deptry regex"),
        (["deptry", ".", "-vx"], "unlisted flag"),
        (["deptry", ".", "--bogus"], "unlisted flag"),
        (["deptry", ".", "-ee", "^src/"], "deptry extend_exclude"),
        (
            [
                "uv",
                "run",
                "--no-sync",
                "--with",
                "deptry",
                "--refresh-package",
                "deptry",
                "deptry",
                ".",
                "--ignore",
                "DEP002",
            ],
            "ignores deptry rules",
        ),
        (["deptry", ".", "--config", "../outside.toml"], "outside the package"),
    ],
)
def test_deptry_gate_command_refuses_switch_offs(
    tmp_path: Path, command: list[str], expected: str
) -> None:
    """HE-NO-SWITCH-OFF: Deptry gate commands refuse rule ignores and source-dropping excludes."""
    root = _repo(
        tmp_path,
        {
            "src/app.py": "import os\n",
            "tests/test_app.py": "import os\n",
            "setup.py": "X = 1\n",
        },
    )
    gate: gate_config.Gate = {
        "name": "dependencies",
        "role": "dependencies",
        "command": command,
    }
    with pytest.raises(ValueError, match=f"HE-NO-SWITCH-OFF.*{expected}"):
        gate_config.validate_gate(gate, root, set(), "python")


@pytest.mark.parametrize(
    ("toml_body", "expected"),
    [
        ('ignore = ["DEP001"]\n', "ignores deptry rules"),
        ('[tool.deptry.per_rule_ignores]\nDEP002 = ["yaml"]\n', "per_rule_ignores"),
        ('exclude = ["src"]\n', "deptry exclude"),
        ('extend_exclude = ["^src/app\\\\.py$"]\n', "deptry extend_exclude"),
        ('extend_exclude = [".*app\\\\.py\\\\z"]\n', "deptry extend_exclude"),
        ('extend_exclude = ["(?-u)src"]\n', "unreadable deptry regex"),
    ],
)
def test_pyproject_deptry_switch_offs_fail_whole_project(
    tmp_path: Path, toml_body: str, expected: str
) -> None:
    """HE-NO-SWITCH-OFF: [tool.deptry] switch-offs in pyproject.toml fail whole_project validation."""
    header = "" if toml_body.startswith("[") else "[tool.deptry]\n"
    root = _repo(
        tmp_path,
        {
            "pyproject.toml": f"{header}{toml_body}",
            "src/app.py": "import os\n",
        },
    )
    with pytest.raises(ValueError, match=expected):
        whole_project.validate_whole_project(root)


def test_deptry_preserves_hard_eng_and_library_layouts(tmp_path: Path) -> None:
    """HE-NO-SWITCH-OFF: Deptry allows benign flags, default excludes, Sphinx docs, .hooks/.agents and known_first_party."""
    root = _repo(
        tmp_path,
        {
            "pyproject.toml": (
                '[project]\nname = "libdemo"\nversion = "0.1.0"\n\n'
                "[tool.deptry]\n"
                "extend_exclude = ['^\\.agents/skill-sources/', '^docs(/|$)']\n"
                'known_first_party = ["libdemo"]\n'
            ),
            "src/libdemo/__init__.py": "VERSION = '1'\n",
            "src/libdemo/core.py": "X = 1\n",
            "docs/conf.py": 'project = "libdemo"\n',
            "tests/test_core.py": "X = 1\n",
            "setup.py": "X = 1\n",
            ".agents/skill-sources/ext.py": "X = 1\n",
            ".hooks/runner.py": "X = 1\n",
        },
    )
    gate: gate_config.Gate = {
        "name": "dependencies",
        "role": "dependencies",
        "command": [
            "deptry",
            ".",
            "--extend-exclude",
            r"(^|/)\.(hooks|agents)(/|$)",
            "--ignore-notebooks",
            "--no-ansi",
        ],
    }
    gate_config.validate_gate(gate, root, set(), "python")
    whole_project.validate_whole_project(root)

    cfg = pdc.resolve_deptry_config(root, ["."])
    assert pdc.deptry_scanned_files(root, cfg) == [
        ".hooks/runner.py",
        "src/libdemo/__init__.py",
        "src/libdemo/core.py",
    ]


def test_private_test_only_production_helpers_are_flagged_with_zero_false_positives(
    tmp_path: Path,
) -> None:
    bad = _repo(
        tmp_path / "bad",
        {
            "src/mod.py": (
                "def _only_for_tests(x: int) -> int:\n"
                "    return x + 1\n\n"
                "async def _async_test_only() -> int:\n"
                "    return 1\n\n"
                "class _TestOnlyBox:\n"
                "    value = 1\n\n"
                "def _recursive_test_only(n: int) -> int:\n"
                "    return 0 if n <= 0 else _recursive_test_only(n - 1)\n"
            ),
            "tests/test_mod.py": (
                "from src.mod import _only_for_tests, _async_test_only, _TestOnlyBox, _recursive_test_only\n"
                "def test_all() -> None:\n"
                "    assert _only_for_tests(1) == 2\n"
                "    assert _TestOnlyBox.value == 1\n"
                "    assert _recursive_test_only(1) == 0\n"
                "    assert _async_test_only is not None\n"
            ),
        },
    )
    with pytest.raises(ValueError, match="Dead Python code") as caught:
        whole_project.validate_whole_project(bad)
    message = str(caught.value)
    for symbol in (
        "_only_for_tests",
        "_async_test_only",
        "_TestOnlyBox",
        "_recursive_test_only",
    ):
        assert symbol in message

    clean = _repo(
        tmp_path / "clean",
        {
            "src/mod.py": (
                "from dataclasses import dataclass\n\n"
                '__all__ = ["_exported_private"]\n\n'
                "def _used_in_prod(x: int) -> int:\n"
                "    return x + 1\n\n"
                "def _exported_private() -> int:\n"
                "    return 1\n\n"
                "def _unused_everywhere() -> int:\n"
                "    return 0\n\n"
                "@dataclass\n"
                "class _DecoratedRecord:\n"
                "    value: int\n\n"
                "def __getattr__(name: str) -> str:\n"
                "    return name\n\n"
                "def public(x: int) -> int:\n"
                "    return _used_in_prod(x)\n"
            ),
            "tests/test_mod.py": (
                "from src.mod import _used_in_prod, _exported_private, _DecoratedRecord, __getattr__, public\n"
                "def test_ok() -> None:\n"
                "    assert _used_in_prod(1) == 2\n"
                "    assert _exported_private() == 1\n"
                "    assert _DecoratedRecord(1).value == 1\n"
                "    assert __getattr__('x') == 'x'\n"
                "    assert public(1) == 2\n"
            ),
        },
    )
    whole_project.validate_whole_project(clean)


def test_empty_non_init_python_files_fail_while_exempt_files_pass(
    tmp_path: Path,
) -> None:
    bad = _repo(
        tmp_path / "bad",
        {
            "src/empty.py": "",
            "src/doc_only.py": '"""Just a docstring."""\n',
            "src/comment_only.py": "# single line comment\n",
        },
    )
    with pytest.raises(ValueError, match="empty Python source file") as caught:
        whole_project.validate_whole_project(bad)
    message = str(caught.value)
    assert "src/empty.py:1" in message
    assert "src/doc_only.py:1" in message
    assert "src/comment_only.py:1" in message

    clean = _repo(
        tmp_path / "clean",
        {
            ".gitattributes": "src/gen.py linguist-generated=true\n",
            "src/__init__.py": "",
            "src/py.typed": "",
            "src/gen.py": "",
            "src/real.py": "VALUE = 1\n",
            "tests/fixtures/empty_sample.py": "",
            ".agents/empty_skill_helper.py": "",
        },
    )
    whole_project.validate_whole_project(clean)


def test_private_helpers_respect_entry_points_and_module_qualified_attribution(
    tmp_path: Path,
) -> None:
    root = _repo(
        tmp_path / "qualified",
        {
            "pyproject.toml": (
                '[project]\nname = "demo"\nversion = "0.1.0"\n\n'
                '[project.scripts]\ndemo = "pkg.cli:_main"\n\n'
                '[project.gui-scripts]\ndemo-ui = "pkg.cli:_gui"\n\n'
                '[project.entry-points."demo.plugins"]\next = "pkg.cli:_plugin"\n\n'
                '[tool.poetry.scripts]\npcli = "pkg.cli:_poetry_main"\n'
            ),
            "src/pkg/__init__.py": "",
            "src/pkg/cli.py": (
                "def _main() -> int:\n    return 1\n\n"
                "def _gui() -> int:\n    return 2\n\n"
                "def _plugin() -> int:\n    return 3\n\n"
                "def _poetry_main() -> int:\n    return 4\n"
            ),
            "src/pkg/new.py": (
                "def _normalize(x: str) -> str:\n    return x.strip()\n\n"
                "def run(x: str) -> str:\n    return _normalize(x)\n"
            ),
            "src/pkg/legacy.py": (
                "def _normalize(x: str) -> str:\n    return x.lower()\n"
            ),
            "src/pkg/unrelated.py": (
                "def _local_only(x: int) -> int:\n    return x + 1\n"
            ),
            "tests/test_qualified.py": (
                "import pkg.legacy as leg\n"
                "from pkg.cli import _gui, _main, _plugin, _poetry_main\n\n"
                "def _local_only(x: int) -> int:\n    return x * 2\n\n"
                "def test_all() -> None:\n"
                "    assert _main() + _gui() + _plugin() + _poetry_main() == 10\n"
                "    assert leg._normalize('A') == 'a'\n"
                "    assert _local_only(2) == 4\n"
            ),
        },
    )
    with pytest.raises(ValueError, match="Dead Python code") as caught:
        whole_project.validate_whole_project(root)
    message = str(caught.value)
    assert "src/pkg/legacy.py:1 defines private _normalize" in message
    for allowed in (
        "src/pkg/cli.py",
        "src/pkg/new.py",
        "src/pkg/unrelated.py",
        "_local_only",
    ):
        assert allowed not in message


def test_scoped_import_aliases_and_nested_src_entry_points(tmp_path: Path) -> None:
    root = _repo(
        tmp_path / "scoped",
        {
            "src/pkg/__init__.py": "",
            "src/pkg/alpha.py": "def _parse(x: str) -> str:\n    return x.strip()\n",
            "src/pkg/beta.py": "def _parse(x: str) -> str:\n    return x.upper()\n",
            "src/pkg/gamma.py": "def _parse(x: str) -> str:\n    return x.lower()\n",
            "src/pkg/dispatch.py": (
                "def first(x: str) -> str:\n"
                "    import pkg.alpha as parser\n"
                "    return parser._parse(x)\n\n"
                "def second(x: str) -> str:\n"
                "    import pkg.beta as parser\n"
                "    return parser._parse(x)\n"
            ),
            "apps/demo/pyproject.toml": (
                '[project]\nname = "demo"\nversion = "0.1.0"\n\n'
                '[project.scripts]\ndemo = "nested_pkg.cli:_main"\n'
            ),
            "apps/demo/src/nested_pkg/__init__.py": "",
            "apps/demo/src/nested_pkg/cli.py": "def _main() -> int:\n    return 0\n",
            "apps/demo/tests/test_cli.py": (
                "from nested_pkg.cli import _main\n\n"
                "def test_cli() -> None:\n"
                "    assert _main() == 0\n"
            ),
            "tests/test_dispatch.py": (
                "import pkg.alpha as a\n"
                "import pkg.beta as b\n"
                "import pkg.gamma as g\n\n"
                "def test_parsers() -> None:\n"
                "    assert a._parse('x') == 'x'\n"
                "    assert b._parse('x') == 'X'\n"
                "    assert g._parse('X') == 'x'\n"
            ),
        },
    )
    with pytest.raises(ValueError, match="Dead Python code") as caught:
        whole_project.validate_whole_project(root)
    message = str(caught.value)
    assert "src/pkg/gamma.py:1 defines private _parse" in message
    assert "src/pkg/alpha.py" not in message
    assert "src/pkg/beta.py" not in message
    assert "apps/demo/src/nested_pkg/cli.py" not in message


def _dead_code_lines(root: Path) -> list[str]:
    with pytest.raises(ValueError, match="Dead Python code") as caught:
        whole_project.validate_whole_project(root)
    return [line.strip() for line in str(caught.value).splitlines()[1:]]


def test_closure_late_import_shallow_py_index_and_setuptools_where_precedence(
    tmp_path: Path,
) -> None:
    root = _repo(
        tmp_path / "round3",
        {
            "pyproject.toml": (
                '[project]\nname = "demo"\nversion = "0.1.0"\n\n'
                '[project.scripts]\ncustom = "custom_pkg.cli:_entry"\n\n'
                '[tool.setuptools.packages.find]\nwhere = ["lib"]\n'
            ),
            "src/pkg/__init__.py": "",
            "src/pkg/closure_target.py": "def _late_helper() -> int:\n    return 7\n",
            "src/pkg/lexer.py": "def _tok() -> int:\n    return 1\n",
            "src/pkg/caller.py": (
                "import pkg.lexer as lex\n\n"
                "def outer() -> int:\n"
                "    def inner() -> int:\n"
                "        return late._late_helper() + lex._tok()\n\n"
                "    import pkg.closure_target as late\n\n"
                "    return inner()\n"
            ),
            "examples/tutorial/pyproject.toml": (
                '[project]\nname = "tut"\nversion = "0.1.0"\n'
            ),
            "examples/tutorial/src/pkg/__init__.py": "",
            "examples/tutorial/src/pkg/lexer.py": "def _tok() -> int:\n    return 2\n",
            "examples/tutorial/tests/test_tut.py": (
                "from pkg.lexer import _tok\n\n"
                "def test_tut() -> None:\n"
                "    assert _tok() == 2\n"
            ),
            "lib/custom_pkg/__init__.py": "",
            "lib/custom_pkg/cli.py": "def _entry() -> int:\n    return 10\n",
            "src/custom_pkg/__init__.py": "",
            "src/custom_pkg/cli.py": "def _entry() -> int:\n    return 20\n",
            "tests/test_round3.py": (
                "import lib.custom_pkg.cli as lib_cli\n"
                "import pkg.closure_target as target\n"
                "import pkg.lexer as lex\n"
                "import src.custom_pkg.cli as src_cli\n\n"
                "def test_all() -> None:\n"
                "    assert target._late_helper() == 7\n"
                "    assert lex._tok() == 1\n"
                "    assert lib_cli._entry() == 10\n"
                "    assert src_cli._entry() == 20\n"
            ),
        },
    )
    assert _dead_code_lines(root) == [
        "examples/tutorial/src/pkg/lexer.py:1 defines private _tok used only in tests; delete it or move it to tests",
        "src/custom_pkg/cli.py:1 defines private _entry used only in tests; delete it or move it to tests",
    ]


def test_unmanifested_snapshot_where_dot_and_conditional_closure_imports(
    tmp_path: Path,
) -> None:
    root = _repo(
        tmp_path / "round4",
        {
            "pyproject.toml": (
                '[project]\nname = "demo"\nversion = "0.1.0"\n\n'
                '[tool.setuptools.packages.find]\nwhere = ["."]\n'
            ),
            "pkg/__init__.py": "",
            "pkg/lexer.py": "def _normalize(x: str) -> str:\n    return x.strip()\n",
            "pkg/fast.py": "def _compute() -> int:\n    return 1\n",
            "pkg/slow.py": "def _compute() -> int:\n    return 2\n",
            "pkg/unused_backend.py": "def _compute() -> int:\n    return 3\n",
            "pkg/selector.py": (
                "def run(use_fast: bool) -> int:\n"
                "    def callback() -> int:\n"
                "        return backend._compute()\n\n"
                "    if use_fast:\n"
                "        import pkg.fast as backend\n"
                "    else:\n"
                "        import pkg.slow as backend\n"
                "    return callback()\n"
            ),
            "src/pkg/__init__.py": "",
            "src/pkg/lexer.py": "def _normalize(x: str) -> str:\n    return x.upper()\n",
            "examples/tutorial/src/pkg/__init__.py": "",
            "examples/tutorial/src/pkg/lexer.py": (
                "def _normalize(x: str) -> str:\n    return x.lower()\n"
            ),
            "examples/tutorial/run.py": (
                "from pkg.lexer import _normalize\n\n"
                "def main() -> str:\n"
                "    return _normalize(' hi ')\n"
            ),
            "tests/test_round4.py": (
                "from pkg.fast import _compute as fast_compute\n"
                "from pkg.lexer import _normalize\n"
                "from pkg.slow import _compute as slow_compute\n"
                "from pkg.unused_backend import _compute as unused_compute\n"
                "from src.pkg.lexer import _normalize as legacy_normalize\n\n"
                "def test_all() -> None:\n"
                "    assert _normalize(' x ') == 'x'\n"
                "    assert legacy_normalize('x') == 'X'\n"
                "    assert fast_compute() + slow_compute() + unused_compute() == 6\n"
            ),
        },
    )
    assert _dead_code_lines(root) == [
        "pkg/unused_backend.py:1 defines private _compute used only in tests; delete it or move it to tests",
        "src/pkg/lexer.py:1 defines private _normalize used only in tests; delete it or move it to tests",
    ]


def test_hatch_setuptools_packages_tool_only_pyproject_and_branch_closure_envs(
    tmp_path: Path,
) -> None:
    hatch_root = _repo(
        tmp_path / "hatch_multi",
        {
            "pyproject.toml": (
                '[project]\nname = "multi"\nversion = "0.1.0"\n\n'
                "[tool.hatch.build.targets.wheel]\n"
                'packages = ["lib/shared", "src/tools"]\n'
            ),
            "lib/shared/__init__.py": "",
            "lib/shared/util.py": "def _fmt(v: str) -> str:\n    return v.strip()\n",
            "src/tools/__init__.py": "",
            "src/tools/launcher.py": "def _launch() -> int:\n    return 1\n",
            "src/tools/app.py": (
                "from shared.util import _fmt\n"
                "from tools.launcher import _launch\n\n"
                "def main() -> tuple[str, int]:\n"
                "    return _fmt(' ok '), _launch()\n"
            ),
            "lib/tools/__init__.py": "",
            "lib/tools/launcher.py": "def _launch() -> int:\n    return 9\n",
            "tests/test_hatch.py": (
                "from lib.tools.launcher import _launch as legacy_launch\n"
                "from shared.util import _fmt\n"
                "from tools.launcher import _launch\n\n"
                "def test_all() -> None:\n"
                "    assert _fmt('a') == 'a'\n"
                "    assert _launch() + legacy_launch() == 10\n"
            ),
        },
    )
    assert _dead_code_lines(hatch_root) == [
        "lib/tools/launcher.py:1 defines private _launch used only in tests; delete it or move it to tests",
    ]

    flow_root = _repo(
        tmp_path / "flow_and_setuptools",
        {
            "pyproject.toml": (
                '[project]\nname = "flow"\nversion = "0.1.0"\n\n'
                '[tool.setuptools]\npackages = ["pkg"]\n'
            ),
            "examples/tutorial/pyproject.toml": "[tool.ruff]\nline-length = 100\n",
            "examples/tutorial/src/pkg/__init__.py": "",
            "examples/tutorial/src/pkg/lexer.py": (
                "def _normalize(x: str) -> str:\n    return x.lower()\n"
            ),
            "examples/tutorial/run.py": (
                "from pkg.lexer import _normalize\n\n"
                "def main() -> str:\n"
                "    return _normalize(' hi ')\n"
            ),
            "pkg/__init__.py": "",
            "pkg/lexer.py": "def _normalize(x: str) -> str:\n    return x.strip()\n",
            "src/pkg/__init__.py": "",
            "src/pkg/lexer.py": "def _normalize(x: str) -> str:\n    return x.upper()\n",
            "pkg/default_be.py": "def _run() -> int:\n    return 1\n",
            "pkg/alt_be.py": "def _run() -> int:\n    return 2\n",
            "pkg/fast_be.py": "def _compute() -> int:\n    return 3\n",
            "pkg/slow_be.py": (
                "def _compute() -> int:\n    return 4\n\n"
                "def compute() -> int:\n    return 5\n"
            ),
            "pkg/runner.py": (
                "def execute(cond: bool) -> int:\n"
                "    import pkg.default_be as backend\n\n"
                "    def cb() -> int:\n"
                "        return backend._run()\n\n"
                "    if cond:\n"
                "        import pkg.alt_be as backend\n"
                "    return cb()\n\n"
                "def pick(cond: bool) -> int:\n"
                "    if cond:\n"
                "        import pkg.fast_be as backend\n"
                "        return backend._compute()\n"
                "    else:\n"
                "        import pkg.slow_be as backend\n"
                "        return backend.compute()\n"
            ),
            "tests/test_flow.py": (
                "from pkg.alt_be import _run as alt_run\n"
                "from pkg.default_be import _run as default_run\n"
                "from pkg.fast_be import _compute as fast_compute\n"
                "from pkg.lexer import _normalize\n"
                "from pkg.slow_be import _compute as slow_compute\n"
                "from src.pkg.lexer import _normalize as legacy_normalize\n\n"
                "def test_all() -> None:\n"
                "    assert _normalize(' x ') == 'x'\n"
                "    assert legacy_normalize('x') == 'X'\n"
                "    assert default_run() + alt_run() + fast_compute() + slow_compute() == 10\n"
            ),
        },
    )
    assert _dead_code_lines(flow_root) == [
        "pkg/slow_be.py:1 defines private _compute used only in tests; delete it or move it to tests",
        "src/pkg/lexer.py:1 defines private _normalize used only in tests; delete it or move it to tests",
    ]


def test_python_layout_indexing_scales_linearly_with_200_packages(
    tmp_path: Path,
) -> None:
    texts: dict[str, str] = {}
    py_files: list[str] = []
    for idx in range(200):
        base = f"packages/p_{idx:03d}"
        texts[f"{base}/pyproject.toml"] = (
            f'[project]\nname = "p-{idx:03d}"\nversion = "0.1.0"\n\n'
            '[tool.setuptools.packages.find]\nwhere = ["src"]\n'
        )
        for mod in ("a", "b"):
            rel = f"{base}/src/mod_{idx:03d}/{mod}.py"
            texts[rel] = "VALUE = 1\n"
            py_files.append(rel)
    start = time.perf_counter()
    layout = py_layout.build_py_layout(tmp_path, py_files, texts=texts)
    for idx in range(200):
        hits = py_layout.resolve_py_targets(
            f"packages/p_{idx:03d}/src/mod_{idx:03d}/a.py",
            f"mod_{idx:03d}.b",
            layout,
        )
        assert hits == (f"packages/p_{idx:03d}/src/mod_{idx:03d}/b.py",)
    elapsed = time.perf_counter() - start
    assert elapsed < 0.5, f"200-package layout indexing took {elapsed:.3f}s"


def test_match_patterns_setuptools_subpkg_dir_hatch_root_sources_and_env_only(
    tmp_path: Path,
) -> None:
    root_a = _repo(
        tmp_path / "setuptools_match",
        {
            "pyproject.toml": (
                '[project]\nname = "demo"\nversion = "0.1.0"\n\n'
                '[tool.setuptools]\npackages = ["pkg", "pkg.plugins"]\n\n'
                '[tool.setuptools.package-dir]\npkg = "lib/pkg"\n'
            ),
            "examples/tutorial/pyproject.toml": (
                "[tool.hatch.envs.default]\nskip-install = true\n"
            ),
            "examples/tutorial/src/pkg/__init__.py": "",
            "examples/tutorial/src/pkg/protocol.py": ("class _Success:\n    pass\n"),
            "examples/tutorial/run.py": (
                "import pkg.protocol as protocol\n\n"
                "def check(val: object) -> bool:\n"
                "    match val:\n"
                "        case protocol._Success():\n"
                "            return True\n"
                "        case x if protocol._guard(x):\n"
                "            return True\n"
                "        case _:\n"
                "            return False\n"
            ),
            "lib/pkg/__init__.py": "",
            "lib/pkg/protocol.py": (
                "class _Success:\n    pass\n\n"
                "class _Unused:\n    pass\n\n"
                "def _guard(val: object) -> bool:\n    return val is not None\n"
            ),
            "lib/pkg/plugins/__init__.py": "",
            "lib/pkg/plugins/auth.py": "def _check() -> bool:\n    return True\n",
            "lib/pkg/app.py": (
                "from pkg.plugins.auth import _check\n\n"
                "def run() -> bool:\n    return _check()\n"
            ),
            "pkg/plugins/__init__.py": "",
            "pkg/plugins/auth.py": "def _check() -> bool:\n    return False\n",
            "tests/test_subpkg.py": (
                "from lib.pkg.plugins.auth import _check as live_check\n"
                "from pkg.plugins.auth import _check as legacy_check\n"
                "from pkg.protocol import _guard, _Success, _Unused\n\n"
                "def test_all() -> None:\n"
                "    assert live_check() and not legacy_check()\n"
                "    assert _guard(_Success()) and _Unused is not None\n"
            ),
        },
    )
    assert _dead_code_lines(root_a) == [
        "lib/pkg/protocol.py:4 defines private _Unused used only in tests; delete it or move it to tests",
    ]
    # Also verify legacy flat pkg/plugins/auth.py is NOT credited by `from pkg.plugins.auth import _check`:
    root_b = _repo(
        tmp_path / "setuptools_subpkg_legacy",
        {
            "pyproject.toml": (
                '[project]\nname = "demo"\nversion = "0.1.0"\n\n'
                '[tool.setuptools]\npackages = ["pkg", "pkg.plugins"]\n\n'
                '[tool.setuptools.package-dir]\npkg = "lib/pkg"\n'
            ),
            "lib/pkg/__init__.py": "",
            "lib/pkg/plugins/__init__.py": "",
            "lib/pkg/plugins/auth.py": "def _check() -> bool:\n    return True\n",
            "lib/pkg/app.py": (
                "from pkg.plugins.auth import _check\n\n"
                "def run() -> bool:\n    return _check()\n"
            ),
            "legacy_flat/pkg/__init__.py": "",
            "pkg/plugins/__init__.py": "",
            "pkg/plugins/auth.py": "def _check() -> bool:\n    return False\n",
            "tests/test_legacy.py": ("from pathlib import Path\nimport importlib\n"),
        },
    )
    layout_b = py_layout.build_py_layout(
        root_b,
        ["lib/pkg/plugins/auth.py", "lib/pkg/app.py", "pkg/plugins/auth.py"],
        texts=whole_project.text_files(root_b),
    )
    assert py_layout.resolve_py_targets(
        "lib/pkg/app.py", "pkg.plugins.auth", layout_b
    ) == ("lib/pkg/plugins/auth.py",)

    hatch_root = _repo(
        tmp_path / "hatch_empty_source",
        {
            "pyproject.toml": (
                '[project]\nname = "demo"\nversion = "0.1.0"\n\n'
                '[project.scripts]\nboot = "launcher:_boot"\n\n'
                "[tool.hatch.build.targets.wheel]\n"
                'packages = ["src/tools"]\n'
                'sources = {"src/tools" = ""}\n'
            ),
            "src/tools/launcher.py": (
                "def _boot() -> int:\n    return 1\n\n"
                "def _helper() -> int:\n    return 2\n"
            ),
            "src/app.py": (
                "import launcher\n\ndef run() -> int:\n    return launcher._helper()\n"
            ),
            "launcher.py": "def _helper() -> int:\n    return 9\n",
            "tests/test_hatch_root.py": (
                "import launcher\n\n"
                "def test_boot() -> None:\n"
                "    assert launcher._boot() + launcher._helper() == 3\n"
            ),
        },
    )
    texts_h = whole_project.text_files(hatch_root)
    assert pdc.dead_code_hits(hatch_root, texts_h) == []
    layout_h = py_layout.build_py_layout(
        hatch_root,
        ["src/tools/launcher.py", "src/app.py", "launcher.py"],
        texts=texts_h,
    )
    assert py_layout.resolve_py_targets("src/app.py", "launcher", layout_h) == (
        "src/tools/launcher.py",
    )


def test_branch_delta_tracking_scales_linearly_on_800_if_branches(
    tmp_path: Path,
) -> None:
    def _time_for(count: int) -> float:
        texts: dict[str, str] = {"src/pkg/__init__.py": ""}
        imports = [f"import pkg.p_{idx:03d} as p_{idx:03d}" for idx in range(count)]
        checks = [
            f"    if flag == {idx}:\n        total += p_{idx:03d}._run()"
            for idx in range(count)
        ]
        for idx in range(count):
            texts[f"src/pkg/p_{idx:03d}.py"] = f"def _run() -> int:\n    return {idx}\n"
        texts["src/pkg/dispatch.py"] = (
            "\n".join(imports)
            + "\n\ndef run(flag: int) -> int:\n    total = 0\n"
            + "\n".join(checks)
            + "\n    return total\n"
        )
        texts["tests/test_dispatch.py"] = (
            "import pkg.p_000 as p_000\n\ndef test_one() -> None:\n    assert p_000._run() == 0\n"
        )
        start = time.perf_counter()
        assert pdc.dead_code_hits(tmp_path, texts) == []
        return time.perf_counter() - start

    t_small = _time_for(400)
    t_large = _time_for(800)
    assert t_large < 0.8, f"800-branch scan took {t_large:.3f}s"
    assert t_large < max(t_small * 3.5, 0.15), (
        f"non-linear branch scaling: 400={t_small:.3f}s vs 800={t_large:.3f}s"
    )


def test_hard_eng_self_check_has_zero_dead_code_or_switch_off_findings() -> None:
    pyproject = (SOURCE / "pyproject.toml").read_text()
    assert pdc.settings_switch_offs(SOURCE, "pyproject.toml", pyproject) == []
    texts = whole_project.text_files(SOURCE)
    assert pdc.dead_code_hits(SOURCE, texts) == []
    gates = json.loads((SOURCE / "hard-eng.gates.json").read_text())
    for gate in gates["packages"][0]["checks"]:
        pdc.validate_dead_code_command(gate["command"], SOURCE, gate.get("role"))
    assert (
        "python_dead_code"
        in tomllib.loads(pyproject)["tool"]["deptry"]["known_first_party"]
    )


def test_javascript_template_enables_unreachable_code_and_unused_label_checks() -> None:
    template = json.loads(
        (SOURCE / ".agents/skills/he/templates/hard-eng.javascript.json").read_text()
    )
    types_gate = next(
        gate
        for gate in template["packages"][0]["checks"]
        if gate.get("role") == "types"
    )
    cmd = types_gate["command"]
    assert cmd[cmd.index("--allowUnreachableCode") + 1] == "false"
    assert cmd[cmd.index("--allowUnusedLabels") + 1] == "false"
