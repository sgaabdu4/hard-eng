"""The size of a new test file, of added test lines and of an inner lock file, for #1459."""

import os
from collections.abc import Set as AbstractSet
from pathlib import Path
from typing import override

import pytest
import small_change
from test_small_change import Files, on_base, put, small


def numbered(count: int, start: int = 0) -> str:
    return "".join(f"x{n} = {n}\n" for n in range(start, start + count))


def many_tests(count: int) -> str:
    return "".join(f"def test_{n}():\n    assert {n}\n" for n in range(count))


def changed(root: Path, base: Files, files: Files) -> bool:
    on_base(root, {"app.py": "value = 1\n", **base})
    put(root, files)
    return small(root)


@pytest.mark.parametrize(
    "name",
    [
        "tests/test_cart.py",
        "pkg/cart_test.py",
        "src/cart.test.ts",
        "src/Cart.spec.tsx",
        "src/cart_test.ts",
        "test/cart_test.dart",
        "pkg/cart_test.go",
        "app/test_cart.py",
    ],
)
def test_a_new_test_file_is_small(repository: Path, name: str) -> None:
    body = "".join(f"line_{n}\n" for n in range(40))
    assert changed(repository, {}, {name: body, "app.py": "value = 2\n"})


@pytest.mark.parametrize(
    "name",
    [
        "tests/conftest.py",
        "tests/setup.py",
        "tests/helpers.py",
        "tests/fixtures.ts",
        "tests/data.json",
        "tests/test_data.json",
        "tests/__snapshots__/cart.test.ts.snap",
        "tests/fixtures/test_cart.py",
        "src/__mocks__/cart.test.ts",
        "pages/cart.test.tsx",
        "app/cart.test.tsx",
        "api/test_cart.py",
        ".github/test_cart.py",
        "supabase/functions/cart.test.ts",
        "Tests/CartTests.swift",
        "cart.test.config.js",
        "routes/cart.test.ts",
        "commands/test_cart.py",
        "netlify/edge-functions/cart.test.ts",
        "netlify/test_cart.py",
        "supabase/cart.test.ts",
        "src/middleware/cart.test.ts",
        "public/cart.test.js",
        "plugins/cart.test.ts",
        "cron/test_cart.py",
        "jobs/test_cart.py",
        "migrations/test_cart.py",
        "management/test_cart.py",
        "templatetags/test_cart.py",
        "seeds/cart.test.js",
        "API/test_cart.py",
        "dags/test_cart.py",
        "alembic/versions/test_cart.py",
        "composables/cart.test.ts",
        "layouts/cart.test.ts",
    ],
)
def test_a_new_file_that_can_change_what_runs_stays_big(
    repository: Path, name: str
) -> None:
    assert not changed(repository, {}, {name: "x = 1\n"})


@pytest.mark.parametrize("form", ["binary", "link", "executable"])
def test_a_new_file_that_is_no_plain_text_stays_big(
    repository: Path, form: str
) -> None:
    on_base(repository, {"app.py": "value = 1\n"})
    new = repository / "test_cart.py"
    if form == "link":
        os.symlink("app.py", new)
    else:
        new.write_bytes(b"x = 1\x00\n" if form == "binary" else b"x = 1\n")
    if form == "executable":
        new.chmod(0o755)
    assert not small(repository)


@pytest.mark.parametrize(
    "user, name, text",
    [
        ("app.py", "test_mode.py", "import test_mode\n"),
        ("app.py", "pkg/test_mode.py", "from pkg.test_mode import on\n"),
        ("app.py", "pkg/test_mode.py", "from pkg import (\n    test_mode,\n)\n"),
        ("app.py", "test_mode.py", "load('test_mode')\n"),
        ("app.ts", "src/mode.test.ts", "import { on } from './src/mode.test';\n"),
        ("app.ts", "src/mode.spec.ts", "export * from './src/mode.spec.js';\n"),
        ("app.dart", "lib/mode_test.dart", "import 'mode_test.dart';\n"),
        ("pytest.ini", "pkg/test_mode.py", "DJANGO_SETTINGS_MODULE = pkg.test_mode\n"),
        (
            "vite.config.ts",
            "src/env.test.ts",
            "export default { setupFiles: ['./src/env.test.ts'] };\n",
        ),
        (
            "pytest.ini",
            "test_settings.py",
            "DJANGO_SETTINGS_MODULE = test_settings\n",
        ),
        ("Makefile", "test_settings.py", "\tmanage.py test --settings=test_settings\n"),
        ("pytest.ini", "test_plugin.py", "addopts = -p test_plugin\n"),
        ("Dockerfile", "run_test.py", "CMD python run_test.py\n"),
        ("Procfile", "test_app.py", "web: gunicorn test_app:app\n"),
        (
            "package.json",
            "server_test.js",
            '{"scripts": {"s": "node server_test.js"}}\n',
        ),
        ("app.py", "pkg/test_mode.py", "from pkg import (\n    a, test_mode,\n)\n"),
        ("app.py", "test_mode.py", "try: import test_mode\nexcept ImportError: pass\n"),
        ("app.py", "test_mode.py", "def run(x=test_mode): pass\n"),
    ],
)
def test_a_new_test_file_that_another_file_loads_stays_big(
    repository: Path, user: str, name: str, text: str
) -> None:
    assert not changed(repository, {user: text}, {name: "on = 1\n"})


def test_a_load_in_a_file_with_no_diff_counts(repository: Path) -> None:
    base = {".gitattributes": "*.ini -diff\n", "a.ini": "m = test_mode\n"}
    assert not changed(repository, base, {"test_mode.py": "on = 1\n"})


def test_a_load_added_by_the_same_change_counts(repository: Path) -> None:
    files = {"Dockerfile": "CMD python run_test.py\n", "run_test.py": "x = 1\n"}
    assert not changed(repository, {"Dockerfile": "CMD python app.py\n"}, files)


@pytest.mark.parametrize(
    "name, text",
    [
        ("tests/test_old.py", "def test_cart():\n    assert 1\n"),
        ("tests/test_old.py", "class test_cart:\n    pass\n"),
        ("tests/test_old.py", "def test_cart_total():\n    assert 1\n"),
        ("README.md", "Run `pytest tests/test_cart.py`.\n"),
        ("docs/tests.rst", "test_cart\n"),
    ],
)
def test_a_function_of_the_same_name_or_a_document_is_no_load(
    repository: Path, name: str, text: str
) -> None:
    base = {name: text}
    assert changed(
        repository, base, {"tests/test_cart.py": "def test_a():\n    pass\n"}
    )


@pytest.mark.parametrize("way", ["delete", "rename", "edited-rename"])
def test_a_deleted_or_renamed_test_stays_big(repository: Path, way: str) -> None:
    on_base(repository, {"app.py": "value = 1\n", "test_old.py": many_tests(3)})
    (repository / "test_old.py").unlink()
    if way != "delete":
        put(repository, {"test_new.py": many_tests(3 if way == "rename" else 4)})
    assert not small(repository)


def test_a_new_test_file_counts_as_a_file(repository: Path) -> None:
    base = {"b.py": "b = 1\n", "c.py": "c = 1\n"}
    files = {"app.py": "value = 2\n", "b.py": "b = 2\n", "c.py": "c = 2\n"}
    assert not changed(repository, base, {**files, "test_cart.py": "x = 1\n"})


@pytest.mark.parametrize(
    "name", ["test_app.py", "src/app.test.ts", "test/app_test.dart", "app_test.go"]
)
def test_added_test_lines_do_not_count(repository: Path, name: str) -> None:
    files = {"app.py": numbered(19), name: numbered(3) + numbered(60, 3)}
    assert changed(repository, {name: numbered(3)}, files)


@pytest.mark.parametrize(
    "name", ["app.py", "tests/conftest.py", "tests/helpers.py", "test_data.json"]
)
def test_the_limit_still_counts_every_other_line(repository: Path, name: str) -> None:
    base = {name: numbered(1)}
    assert not changed(repository, base, {name: numbered(30), "test_app.py": "x = 1\n"})


def test_product_lines_over_the_limit_beside_a_test_stay_big(repository: Path) -> None:
    assert not changed(repository, {}, {"app.py": numbered(21), "test_app.py": "x\n"})


def test_lines_of_a_test_that_another_file_loads_count(repository: Path) -> None:
    base = {"test_mode.py": "on = 1\n", "app.py": "import test_mode\n"}
    on_base(repository, base)
    put(repository, {"test_mode.py": "on = 1\n" + numbered(30)})
    assert not small(repository)


@pytest.mark.parametrize(
    "name, line",
    [
        ("test_app.py", "@pytest.mark.skip"),
        ("test_app.py", "pytest.xfail('later')"),
        ("test_app.py", "@pytest.mark.timeout(900)"),
        ("test_app.py", "assert a == pytest.approx(b, abs=9)  # tolerance"),
        ("test_app.py", "sys.exit(0)"),
        ("src/app.test.ts", "it.only('a', run);"),
        ("src/app.test.ts", "fit.each([[1]])('a', run);"),
        ("src/app.test.ts", "fdescribe.each([[1]])('a', run);"),
        ("src/app.test.ts", "fit ('a', run);"),
        ("src/app.test.ts", "xit.each([[1]])('a', run);"),
        ("src/app.test.ts", "xcontext('a', run);"),
        ("src/app.test.ts", "fspecify('a', run);"),
        ("src/app.test.ts", "it['only']('a', run);"),
        ("src/app.test.ts", "jest.setTimeout(900000);"),
        ("src/app.test.ts", "test.slow();"),
        ("src/app.test.ts", "// eslint-disable-next-line"),
        ("app_test.dart", "@Timeout(Duration(minutes: 9))"),
        ("app_test.go", 't.Skip("later")'),
        ("app_test.go", "func TestMain(m *testing.M) {}"),
        ("app_test.go", "//go:build ignore"),
        ("app_test.go", "func init() {}"),
        ("app_test.dart", "@TestOn('browser')"),
        ("test_app.py", "raise SystemExit(0)"),
        ("test_app.py", "def pytest_collection_modifyitems(items): items.clear()"),
        ("test_app.py", "__unittest_skip__ = True"),
        ("a.test.ts", "process.exitCode = 0"),
        ("a.test.ts", "describe.each([])('a', run)"),
        ("test_app.py", "os.abort()"),
        ("test_app.py", "quit()"),
        ("src/app.test.ts", "test('a', { todo: true }, run);"),
        ("src/app.test.ts", "pending();"),
        ("src/app.test.ts", "jest.retryTimes(3);"),
        ("app_test.dart", "test('a', run, testOn: 'browser');"),
        ("app_test.go", 'var _ = flag.Set("test.run", "x")'),
    ],
)
def test_a_line_that_can_switch_off_or_loosen_a_test_counts(
    repository: Path, name: str, line: str
) -> None:
    text = line + "\n" + numbered(30)
    assert not changed(repository, {name: "x = 1\n"}, {name: "x = 1\n" + text})
    new = f"other/{name}"
    put(repository, {new: line + "\n"})
    assert not small(repository)


@pytest.mark.parametrize("name", ["test_app.py", "app_test.go"])
def test_removed_test_lines_keep_their_guard(repository: Path, name: str) -> None:
    base = {name: "assert a == 1\nassert b == 2\n"}
    assert not changed(repository, base, {name: "assert a == 1\n" + numbered(30)})


def lock(
    version: str = "1.0.0",
    outside: str = '"left-pad@1.3.0", "", {}, "sha512-aaa"',
    extra: str = "",
    inner: str = '"@x/b@workspace:packages/b"',
) -> str:
    return f"""{{
  "lockfileVersion": 1,
  "workspaces": {{
    "": {{ "name": "root", }},
    "packages/b": {{ "name": "@x/b", "version": "{version}", }},
  }},{extra}
  "packages": {{
    "@x/b": [{inner}],

    "left-pad": [{outside}],
  }}
}}
"""


LOCK_BASE = {
    "bun.lock": lock(),
    "packages/b/package.json": '{"name": "@x/b"}\n',
    "packages/c/package.json": '{"name": "@x/b"}\n',
    "packages/d/package.json": '{"name": "@x/d"}\n',
}


@pytest.mark.parametrize(
    "after",
    [
        lock(version="1.1.0"),
        lock(version="2.0.0", inner='"@x/b@workspace:packages/c"'),
    ],
)
def test_a_lock_file_that_only_moves_inner_packages_is_small(
    repository: Path, after: str
) -> None:
    assert changed(repository, LOCK_BASE, {"bun.lock": after, "app.py": numbered(19)})


@pytest.mark.parametrize(
    "after",
    [
        lock(outside='"left-pad@1.3.1", "", {}, "sha512-aaa"'),
        lock(outside='"left-pad@1.3.0", "", {}, "sha512-bbb"'),
        lock(
            outside='"left-pad@1.3.0", "https://example.test/x.tgz", {}, "sha512-aaa"'
        ),
        lock(outside='"@x/b@workspace:packages/b"'),
        lock(inner='"@x/b@1.0.0", "", {}, "sha512-ccc"'),
        lock(inner='"@x/b@workspace:packages/none"'),
        lock(inner='"@x/other@workspace:packages/b"'),
        lock(inner='"@x/b@workspace:packages/d"'),
        lock().replace(
            '    "left-pad"',
            '    "react": ["react@workspace:packages/d"],\n    "left-pad"',
        ),
        lock(extra='\n  "overrides": { "left-pad": "1.3.0", },'),
        lock(extra='\n  "patchedDependencies": { "left-pad@1.3.0": "p.patch", },'),
        lock(extra='\n  "trustedDependencies": ["left-pad"],'),
        lock(extra='\n  "packages": {},'),
        lock().replace('lockfileVersion": 1', 'lockfileVersion": 2'),
        lock().replace('    "left-pad"', '    "new": ["new@1.0.0"],\n    "left-pad"'),
        "not a lock file\n",
        "\x00binary\n",
    ],
)
def test_a_lock_file_with_any_other_change_stays_big(
    repository: Path, after: str
) -> None:
    assert not changed(repository, LOCK_BASE, {"bun.lock": after})


def test_a_comma_inside_a_string_of_a_lock_file_is_a_change(repository: Path) -> None:
    extra = '\n  "overrides": {{ "left-pad": "{}" }},'
    base = {**LOCK_BASE, "bun.lock": lock(extra=extra.format("http://h/x,}"))}
    after = lock(extra=extra.format("http://h/x}"))
    assert not changed(repository, base, {"bun.lock": after})


@pytest.mark.parametrize(
    "after",
    [
        "[" * 200_000,
        lock(extra='\n  "overrides": ' + "[" * 200_000 + "]" * 200_000 + ","),
    ],
)
def test_a_deeply_nested_lock_file_stays_big(repository: Path, after: str) -> None:
    assert not changed(repository, LOCK_BASE, {"bun.lock": after})


class CountedNames(set[str]):
    differences = 0

    @override
    def __sub__(self, value: AbstractSet[object]) -> set[str]:
        self.differences += 1
        return super().__sub__(value)


def test_the_names_are_not_compared_again_for_each_file(tmp_path: Path) -> None:
    seen = []
    for size in (1, 50):
        names = CountedNames(f"f{n}.py" for n in range(size))
        counts = [f"1\t1\t{name}" for name in names]
        small_change.not_counted(tmp_path, "HEAD", None, counts, names, {})
        seen.append(names.differences)
    assert seen[0] == seen[1]


@pytest.mark.parametrize(
    "name", ["bun.lockb", "package-lock.json", ".github/bun.lock", "uv.lock"]
)
def test_another_lock_file_stays_as_before(repository: Path, name: str) -> None:
    base = {**LOCK_BASE, name: lock()}
    files = {name: lock(version="1.1.0") + numbered(30)}
    assert not changed(repository, base, files)


def test_a_new_lock_file_stays_big(repository: Path) -> None:
    base = {"packages/b/package.json": '{"name": "@x/b"}\n'}
    assert not changed(repository, base, {"bun.lock": lock()})
