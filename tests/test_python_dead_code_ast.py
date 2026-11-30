"""O(N) module-qualified Python AST dead-code attribution, PyLayout, and branch-join tests."""

import time
from collections.abc import Callable
from pathlib import Path

import pytest
import python_dead_code as pdc
import python_dead_code_ast as ast_mod
import python_package_layout as py_layout
import whole_project
from test_python_dead_code import seed_repo as _repo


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
    start = time.process_time()
    layout = py_layout.build_py_layout(tmp_path, py_files, texts=texts)
    for idx in range(200):
        hits = py_layout.resolve_py_targets(
            f"packages/p_{idx:03d}/src/mod_{idx:03d}/a.py",
            f"mod_{idx:03d}.b",
            layout,
        )
        assert hits == (f"packages/p_{idx:03d}/src/mod_{idx:03d}/b.py",)
    elapsed = time.process_time() - start
    assert elapsed < 5.0, f"200-package layout indexing took {elapsed:.3f}s"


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


def test_lambda_preserves_enclosing_self_reference_and_credits_other_helpers(
    tmp_path: Path,
) -> None:
    root = _repo(
        tmp_path / "lambda_self_ref",
        {
            "src/pkg/__init__.py": "",
            "src/pkg/late_mod.py": "def _late_fn() -> int:\n    return 5\n",
            "src/pkg/tree.py": (
                "def _walk(node: object) -> list[object]:\n"
                "    return list(map(lambda child: _walk(child), getattr(node, 'children', [])))\n\n"
                "def _nested_walk(node: object) -> object:\n"
                "    return (lambda a: (lambda b: _nested_walk(b))(a))(node)\n\n"
                "def _used_by_lambda(x: object) -> object:\n"
                "    return x\n\n"
                "def _called_from_public_lambda(x: object) -> object:\n"
                "    return x\n\n"
                "def _walk_delegating(node: object) -> list[object]:\n"
                "    return list(map(lambda child: _used_by_lambda(child), getattr(node, 'children', [])))\n\n"
                "def public_entry(node: object) -> list[object]:\n"
                "    return list(map(lambda child: _called_from_public_lambda(child), getattr(node, 'children', [])))\n\n"
                "def public_late() -> int:\n"
                "    fn = lambda: late._late_fn()\n"
                "    import pkg.late_mod as late\n\n"
                "    return fn()\n"
            ),
            "tests/test_tree.py": (
                "from pkg.late_mod import _late_fn\n"
                "from pkg.tree import (\n"
                "    _called_from_public_lambda,\n"
                "    _nested_walk,\n"
                "    _used_by_lambda,\n"
                "    _walk,\n"
                "    _walk_delegating,\n"
                ")\n\n"
                "def test_lambda_refs() -> None:\n"
                "    assert _walk(object()) == []\n"
                "    assert _nested_walk is not None\n"
                "    assert _used_by_lambda(1) == 1\n"
                "    assert _called_from_public_lambda(2) == 2\n"
                "    assert _walk_delegating(object()) == []\n"
                "    assert _late_fn() == 5\n"
            ),
        },
    )
    assert _dead_code_lines(root) == [
        "src/pkg/tree.py:1 defines private _walk used only in tests; delete it or move it to tests",
        "src/pkg/tree.py:4 defines private _nested_walk used only in tests; delete it or move it to tests",
        "src/pkg/tree.py:13 defines private _walk_delegating used only in tests; delete it or move it to tests",
    ]


def _measure_ast_ops(
    monkeypatch: pytest.MonkeyPatch, run: Callable[[], None]
) -> tuple[int, float]:
    ops = 0
    orig_extend = ast_mod._extend_table
    orig_accum = ast_mod._accumulate_deltas
    orig_push = ast_mod._push_try_base
    orig_snap = ast_mod._snapshot_and_restore

    def count_extend[T](
        table: dict[str, set[T] | None],
        undo_log: ast_mod._UndoChannel[T] | None,
        key: str,
        added: set[T],
        getter: Callable[[str], set[T] | None],
    ) -> None:
        nonlocal ops
        ops += len(added)
        orig_extend(table, undo_log, key, added, getter)

    def count_accum[T](
        deltas: list[ast_mod._BranchDelta[T]],
    ) -> tuple[dict[str, set[T]], dict[str, int]]:
        nonlocal ops
        for delta in deltas:
            ops += sum(len(val) if val else 1 for val in delta.replaced.values())
            ops += sum(len(val) for val in delta.added.values())
        return orig_accum(deltas)

    def count_push[T](
        table: dict[str, set[T] | None],
        try_delta: ast_mod._BranchDelta[T],
        getter: Callable[[str], set[T] | None],
    ) -> tuple[dict[str, set[T]], dict[str, set[T] | None | ast_mod._MissingType]]:
        nonlocal ops
        ops += sum(len(val) if val else 1 for val in try_delta.replaced.values())
        ops += sum(len(val) for val in try_delta.added.values())
        return orig_push(table, try_delta, getter)

    def count_snap[T](
        table: dict[str, set[T] | None],
        undo_log: ast_mod._UndoChannel[T],
        getter: Callable[[str], set[T] | None],
    ) -> ast_mod._BranchDelta[T]:
        nonlocal ops
        result = orig_snap(table, undo_log, getter)
        ops += sum(len(val) if val else 1 for val in result.replaced.values())
        ops += sum(len(val) for val in result.added.values())
        return result

    with monkeypatch.context() as mp:
        mp.setattr(ast_mod, "_extend_table", count_extend)
        mp.setattr(ast_mod, "_accumulate_deltas", count_accum)
        mp.setattr(ast_mod, "_push_try_base", count_push)
        mp.setattr(ast_mod, "_snapshot_and_restore", count_snap)
        start = time.process_time()
        run()
        return ops, time.process_time() - start


def _assert_linear_ops(
    small: tuple[int, float],
    mid: tuple[int, float],
    large: tuple[int, float],
    n_large: int,
    label: str,
) -> None:
    ops_s, _ = small
    ops_m, _ = mid
    ops_l, cpu_l = large
    assert cpu_l < 15.0, f"{label} took {cpu_l:.3f}s CPU"
    assert ops_l <= 20 * n_large, f"{label} did {ops_l} ops for N={n_large}"
    assert ops_s > 0
    assert ops_m / ops_s <= 2.25, f"non-linear {label} (2x): {ops_s} vs {ops_m}"
    assert ops_l / ops_m <= 2.25, f"non-linear {label} (2x): {ops_m} vs {ops_l}"
    assert ops_l / ops_s <= 4.5, f"non-linear {label} (4x): {ops_s} vs {ops_l}"


def test_match_branch_join_scales_linearly_with_distinct_imports_per_case(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def _run_match(count: int) -> tuple[int, float]:
        texts: dict[str, str] = {"src/pkg/__init__.py": ""}
        cases: list[str] = []
        for idx in range(count):
            texts[f"src/pkg/m_{idx:04d}.py"] = f"def _act() -> int:\n    return {idx}\n"
            cases.append(
                f"        case {idx}:\n"
                f"            import pkg.m_{idx:04d} as m_{idx:04d}\n"
                f"            return m_{idx:04d}._act()"
            )
        texts["src/pkg/router.py"] = (
            "def dispatch(code: int) -> int:\n    match code:\n"
            + "\n".join(cases)
            + "\n    return -1\n"
        )
        texts["tests/test_router.py"] = (
            "import pkg.m_0000 as m_0000\n\ndef test_m0() -> None:\n    assert m_0000._act() == 0\n"
        )
        return _measure_ast_ops(monkeypatch, lambda: _assert_no_hits(tmp_path, texts))

    _assert_linear_ops(
        _run_match(400), _run_match(800), _run_match(1600), 1600, "match join"
    )

    join_root = _repo(
        tmp_path / "join_semantics",
        {
            "src/pkg/__init__.py": "",
            "src/pkg/old_be.py": "def _op() -> int:\n    return 0\n",
            "src/pkg/a_be.py": "def _op() -> int:\n    return 1\n",
            "src/pkg/b_be.py": "def _op() -> int:\n    return 2\n",
            "src/pkg/keep_be.py": "def _op() -> int:\n    return 3\n",
            "src/pkg/consumer.py": (
                "def exhaustive_match(tag: int) -> int:\n"
                "    import pkg.old_be as be\n\n"
                "    match tag:\n"
                "        case 1:\n"
                "            import pkg.a_be as be\n"
                "        case _:\n"
                "            import pkg.b_be as be\n"
                "    return be._op()\n\n"
                "def partial_match(tag: int) -> int:\n"
                "    import pkg.keep_be as be\n\n"
                "    match tag:\n"
                "        case 1:\n"
                "            import pkg.a_be as be\n"
                "    return be._op()\n\n"
                "def try_overwrite() -> int:\n"
                "    import pkg.old_be as be\n\n"
                "    try:\n"
                "        import pkg.a_be as be\n"
                "    except RuntimeError:\n"
                "        import pkg.b_be as be\n"
                "    return be._op()\n"
            ),
            "tests/test_join.py": (
                "from pkg.a_be import _op as a_op\n"
                "from pkg.b_be import _op as b_op\n"
                "from pkg.keep_be import _op as k_op\n"
                "from pkg.old_be import _op as o_op\n\n"
                "def test_ops() -> None:\n"
                "    assert a_op() + b_op() + k_op() + o_op() == 6\n"
            ),
        },
    )
    assert _dead_code_lines(join_root) == [
        "src/pkg/old_be.py:1 defines private _op used only in tests; delete it or move it to tests",
    ]


def _assert_no_hits(root: Path, texts: dict[str, str]) -> None:
    assert pdc.dead_code_hits(root, texts) == []


def test_branch_delta_tracking_scales_linearly_on_800_if_branches(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def _run_if(count: int) -> tuple[int, float]:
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
        return _measure_ast_ops(monkeypatch, lambda: _assert_no_hits(tmp_path, texts))

    ops_small, _ = _run_if(400)
    ops_large, t_large = _run_if(800)
    assert ops_small == 0 and ops_large == 0
    assert t_large < 10.0, f"800-branch scan took {t_large:.3f}s CPU"


def test_repeated_if_rebind_of_same_alias_scales_linearly_to_3200_branches(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def _run_rebinds(count: int) -> tuple[int, float]:
        texts: dict[str, str] = {"src/pkg/__init__.py": ""}
        clauses = [
            f"    if flags[{idx}]:\n        import pkg.s_{idx:04d} as selected"
            for idx in range(count)
        ]
        for idx in range(count):
            texts[f"src/pkg/s_{idx:04d}.py"] = f"def _go() -> int:\n    return {idx}\n"
        texts["src/pkg/selector.py"] = (
            "def choose(flags: list[bool]) -> int:\n"
            + "\n".join(clauses)
            + "\n    return selected._go()\n"
        )
        texts["tests/test_selector.py"] = (
            "import pkg.s_0000 as s_0000\n\ndef test_s0() -> None:\n    assert s_0000._go() == 0\n"
        )
        return _measure_ast_ops(monkeypatch, lambda: _assert_no_hits(tmp_path, texts))

    _assert_linear_ops(
        _run_rebinds(800),
        _run_rebinds(1600),
        _run_rebinds(3200),
        3200,
        "repeated if rebind",
    )

    nested_root = _repo(
        tmp_path / "cow_isolation",
        {
            "src/pkg/__init__.py": "",
            "src/pkg/base_be.py": "def _run() -> int:\n    return 1\n",
            "src/pkg/inner_be.py": (
                "def _run() -> int:\n    return 2\n\n"
                "def _only_else() -> int:\n    return 3\n"
            ),
            "src/pkg/flow.py": (
                "def run(outer: bool, inner: bool) -> int:\n"
                "    import pkg.base_be as be\n\n"
                "    if outer:\n"
                "        if inner:\n"
                "            import pkg.inner_be as be\n"
                "        return be._run()\n"
                "    else:\n"
                "        return be._only_else()\n"
            ),
            "tests/test_flow.py": (
                "from pkg.base_be import _run as base_run\n"
                "from pkg.inner_be import _only_else, _run as inner_run\n\n"
                "def test_all() -> None:\n"
                "    assert base_run() + inner_run() + _only_else() == 6\n"
            ),
        },
    )
    assert _dead_code_lines(nested_root) == [
        "src/pkg/inner_be.py:4 defines private _only_else used only in tests; delete it or move it to tests",
    ]


def test_sequential_try_except_optional_imports_scale_linearly(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def _run_tries(count: int, *, gated: bool) -> tuple[int, float]:
        files: dict[str, str] = {"src/pkg/__init__.py": ""}
        body_tpl = (
            "    try:\n        if enabled:\n            import pkg.t_{idx:04d} as selected\n"
            "    except ImportError:\n        pass"
            if gated
            else "    try:\n        import pkg.t_{idx:04d} as selected\n"
            "    except ImportError:\n        pass"
        )
        blocks = [body_tpl.format(idx=idx) for idx in range(count)]
        for idx in range(count):
            files[f"src/pkg/t_{idx:04d}.py"] = (
                f"def _load() -> int:\n    return {idx}\n"
            )
        files["src/pkg/loader.py"] = (
            "def load_all(enabled: bool) -> int:\n"
            + "\n".join(blocks)
            + "\n    return selected._load()\n"
        )
        files["tests/test_loader.py"] = (
            "from pkg.t_0000 import _load\n\ndef test_t0() -> None:\n    assert _load() == 0\n"
        )
        return _measure_ast_ops(monkeypatch, lambda: _assert_no_hits(tmp_path, files))

    _assert_linear_ops(
        _run_tries(400, gated=False),
        _run_tries(800, gated=False),
        _run_tries(1600, gated=False),
        1600,
        "sequential try/except",
    )
    _assert_linear_ops(
        _run_tries(400, gated=True),
        _run_tries(800, gated=True),
        _run_tries(1600, gated=True),
        1600,
        "feature-gated try+if",
    )

    edge_root = _repo(
        tmp_path / "try_reimport_preserves_existing",
        {
            "src/pkg/__init__.py": "",
            "src/pkg/first.py": "def _ping() -> int:\n    return 1\n",
            "src/pkg/second.py": "def _ping() -> int:\n    return 2\n",
            "src/pkg/unused.py": "def _ping() -> int:\n    return 3\n",
            "src/pkg/driver.py": (
                "def drive(flag: bool) -> int:\n"
                "    import pkg.first as selected\n"
                "    try:\n"
                "        if flag:\n"
                "            import pkg.first as selected\n"
                "    except ImportError:\n"
                "        pass\n"
                "    try:\n"
                "        import pkg.second as selected\n"
                "    except ImportError:\n"
                "        return selected._ping()\n"
                "    return selected._ping()\n"
            ),
            "tests/test_driver.py": (
                "from pkg.first import _ping as p1\n"
                "from pkg.second import _ping as p2\n"
                "from pkg.unused import _ping as p3\n\n"
                "def test_pings() -> None:\n"
                "    assert p1() + p2() + p3() == 6\n"
            ),
        },
    )
    assert _dead_code_lines(edge_root) == [
        "src/pkg/unused.py:1 defines private _ping used only in tests; delete it or move it to tests",
    ]
