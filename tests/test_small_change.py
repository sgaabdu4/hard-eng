"""The size of a rename and of a changed label, one row for each case of #1459."""

import os
from collections.abc import Callable
from pathlib import Path

import change_size
import pytest
from conftest import commit, git
from test_plans import sized_branch

Files = dict[str, str]


def on_base(root: Path, files: Files) -> None:
    sized_branch(root)
    git(root, "switch", "-q", "main")
    put(root, files)
    commit(root, "files")
    git(root, "switch", "-q", "work")
    git(root, "rebase", "-q", "main")


def put(root: Path, files: Files) -> None:
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)


def rename(root: Path, old: str, new: str) -> None:
    (root / new).parent.mkdir(parents=True, exist_ok=True)
    (root / old).rename(root / new)


def renamed(root: Path, files: Files, old: str, new: str, edits: Files) -> None:
    on_base(root, files)
    rename(root, old, new)
    put(root, edits)


def small(root: Path) -> bool:
    verdict = change_size.size_verdict(root)
    git(root, "add", "-A")
    git(root, "commit", "-qm", "change")
    assert change_size.size_verdict(root, revision="HEAD") == verdict
    return verdict[0]


BODY = "def total():\n    return 1\n"
CART = "export const total = () => 1;\n"
FOLLOWED = {
    "python-from": (
        {"pkg/cart.py": BODY, "pkg/app.py": "from pkg.cart import total\ntotal()\n"},
        "pkg/cart.py",
        "pkg/basket.py",
        {"pkg/app.py": "from pkg.basket import total\ntotal()\n"},
    ),
    "python-relative": (
        {"pkg/cart.py": BODY, "pkg/app.py": "from .cart import total as t\n"},
        "pkg/cart.py",
        "pkg/basket.py",
        {"pkg/app.py": "from .basket import total as t\n"},
    ),
    "python-module-name": (
        {"pkg/cart.py": BODY, "pkg/app.py": "from pkg import a, cart as c\n"},
        "pkg/cart.py",
        "pkg/basket.py",
        {"pkg/app.py": "from pkg import a, basket as c\n"},
    ),
    "python-import": (
        {"pkg/cart.py": BODY, "pkg/app.py": "import pkg.cart as c\n"},
        "pkg/cart.py",
        "pkg/basket.py",
        {"pkg/app.py": "import pkg.basket as c\n"},
    ),
    "typescript-app-and-test-user": (
        {
            "src/cart.ts": CART,
            "src/app.ts": "import { total } from './cart';\n",
            "src/cart.test.ts": "import { total } from './cart';\nit('a', total);\n",
        },
        "src/cart.ts",
        "src/basket.ts",
        {
            "src/app.ts": "import { total } from './basket';\n",
            "src/cart.test.ts": "import { total } from './basket';\nit('a', total);\n",
        },
    ),
    "typescript-alias": (
        {"src/ui/cart.ts": CART, "src/app.ts": 'export * from "@/ui/cart";\n'},
        "src/ui/cart.ts",
        "src/ui/basket.ts",
        {"src/app.ts": 'export * from "@/ui/basket";\n'},
    ),
    "typescript-closing-line": (
        {"src/cart.ts": CART, "src/app.ts": "import {\n  total,\n} from './cart';\n"},
        "src/cart.ts",
        "src/basket.ts",
        {"src/app.ts": "import {\n  total,\n} from './basket';\n"},
    ),
    "dart-package": (
        {
            "pubspec.yaml": "name: app\n",
            "lib/star.dart": "class Star {}\n",
            "lib/app.dart": "import 'package:app/star.dart';\n",
        },
        "lib/star.dart",
        "lib/compass.dart",
        {"lib/app.dart": "import 'package:app/compass.dart';\n"},
    ),
    "typescript-with-a-comment": (
        {"src/cart.ts": CART, "src/app.ts": "import a from './cart'; // sum\n"},
        "src/cart.ts",
        "src/basket.ts",
        {"src/app.ts": "import a from './basket'; // sum\n"},
    ),
    "dart-relative": (
        {"lib/star.dart": "class Star {}\n", "lib/app.dart": "import 'star.dart';\n"},
        "lib/star.dart",
        "lib/compass.dart",
        {"lib/app.dart": "import 'compass.dart';\n"},
    ),
    "many-users": (
        {
            "pkg/cart.py": BODY,
            **{f"pkg/u{n}.py": "from pkg.cart import total\n" for n in range(12)},
        },
        "pkg/cart.py",
        "pkg/basket.py",
        {f"pkg/u{n}.py": "from pkg.basket import total\n" for n in range(12)},
    ),
}


@pytest.mark.parametrize("case", FOLLOWED)
def test_a_rename_with_the_import_lines_of_its_users_is_small(
    repository: Path, case: str
) -> None:
    renamed(repository, *FOLLOWED[case])
    assert small(repository)


USER = {"pkg/app.py": "from pkg.cart import total\n"}
REPOINTED = {"pkg/app.py": "from pkg.basket import total\n"}


def test_a_pure_rename_that_no_import_follows_stays_big(repository: Path) -> None:
    on_base(repository, {"pkg/cart.py": BODY})
    rename(repository, "pkg/cart.py", "pkg/basket.py")
    assert not small(repository)


def imports(module: str) -> Files:
    return {"src/app.ts": f"import x from './{module}';\n"}


RISKY_NAMES = [
    ("src/index.ts", "src/entry.ts"),
    ("src/view.ts", "src/page.ts"),
    ("src/view.ts", "src/_view.ts"),
    ("src/view.ts", "src/models.ts"),
    ("src/proxy.ts", "src/guard.ts"),
    ("src/view.ts", "src/sitemap.ts"),
    ("src/tailwind.config.ts", "src/theme.config.ts"),
    ("src/view.ts", "src/+view.ts"),
    ("src/view.ts", "src/view.service.ts"),
    ("src/view.ts", "src/view.js"),
    ("src/view.test.ts", "src/other.test.ts"),
    ("src/view.test.ts", "src/other.ts"),
    ("src/pages/about.ts", "src/pages/info.ts"),
    ("src/routes/about.ts", "src/routes/info.ts"),
    ("src/view.ts", "src/ui/view.ts"),
    (".hooks/view.ts", ".hooks/other.ts"),
]


@pytest.mark.parametrize(("old", "new"), RISKY_NAMES)
def test_a_rename_that_can_change_what_runs_stays_big(
    repository: Path, old: str, new: str
) -> None:
    folder = old.rpartition("/")[0]
    user = f"{folder}/user.ts"
    stems = [name.removeprefix(f"{folder}/").removesuffix(".ts") for name in (old, new)]
    on_base(repository, {old: CART, user: f"import x from './{stems[0]}';\n"})
    rename(repository, old, new)
    put(repository, {user: f"import x from './{stems[1]}';\n"})
    assert not small(repository)


TYPE_ONLY = "import type {{ Charge }} from './{}';"


@pytest.mark.parametrize(
    ("old", "new", "line"),
    [
        ("api/charge.ts", "api/pay.ts", TYPE_ONLY),
        ("app/profile.tsx", "app/account.tsx", TYPE_ONLY),
        ("server/api/users.ts", "server/api/people.ts", TYPE_ONLY),
        ("netlify/functions/charge.ts", "netlify/functions/pay.ts", TYPE_ONLY),
        (
            "shop/management/commands/purge.py",
            "shop/management/commands/clear.py",
            "from .{} import total",
        ),
        ("src/lambda_function.py", "src/handler.py", "from {} import total"),
    ],
    ids=["api", "expo", "nuxt", "netlify", "django", "lambda"],
)
def test_a_rename_of_a_file_that_a_tool_finds_stays_big(
    repository: Path, old: str, new: str, line: str
) -> None:
    """App code can import only a type of such a file, while a tool runs it by its path."""
    user = f"{Path(old).parent}/user{Path(old).suffix}".replace(".tsx", ".ts")
    before, after = (line.format(Path(name).stem) + "\n" for name in (old, new))
    renamed(repository, {old: BODY, user: before}, old, new, {user: after})
    assert not small(repository)


@pytest.mark.parametrize(
    ("old", "new", "beside"),
    [
        ("pkg/cart.py", "pkg/basket.py", "pkg/basket/__init__.py"),
        ("src/Cart.tsx", "src/Basket.tsx", "src/Cart.native.tsx"),
        ("src/cart.ts", "src/basket.ts", "src/basket.tsx"),
    ],
    ids=["new-package", "old-platform-file", "new-other-suffix"],
)
def test_a_rename_beside_a_file_of_the_old_or_the_new_name_stays_big(
    repository: Path, old: str, new: str, beside: str
) -> None:
    """Such a file or folder changes which file an import loads."""
    user = f"{Path(old).parent}/app{Path(old).suffix}"
    line = "from .{} import total" if old.endswith(".py") else "import a from './{}';"
    before, after = (line.format(Path(name).stem) + "\n" for name in (old, new))
    files = {old: BODY, beside: "x = 2\n", user: before}
    renamed(repository, files, old, new, {user: after})
    assert not small(repository)


def test_only_import_lines_with_the_old_or_the_new_name_are_compared(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A big edit beside a rename compared each removed line with each added line, also when each holds the name."""
    import small_change

    files, old, new, edits = FOLLOWED["typescript-alias"]
    before = "".join(f"const cart{n} = 1;\n" for n in range(200))
    renamed(
        repository,
        {**files, "src/app.ts": files["src/app.ts"] + before},
        old,
        new,
        {"src/app.ts": edits["src/app.ts"] + before.replace("cart", "basket")},
    )
    asked: list[str] = []
    follows = small_change._follows

    def counted(user: str, line: str, edited: str, pair: tuple[str, str]) -> bool:
        asked.append(line)
        return follows(user, line, edited, pair)

    monkeypatch.setattr(small_change, "_follows", counted)
    assert not change_size.size_verdict(repository)[0]
    assert asked == [files["src/app.ts"].rstrip("\n")]


def test_a_rename_of_only_the_case_is_small_on_a_disk_that_ignores_case(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = {"src/Cart.ts": CART, "src/app.ts": "import { total } from './Cart';\n"}
    edits = {"src/app.ts": "import { total } from './cart';\n"}
    renamed(repository, files, "src/Cart.ts", "src/cart.ts", edits)
    real = Path.is_file

    def is_file(path: Path) -> bool:
        return real(path) or real(path.with_name(path.name.lower()))

    monkeypatch.setattr(Path, "is_file", is_file)
    assert small(repository)


def with_an_edit(root: Path) -> None:
    put(root, {"pkg/basket.py": BODY.replace("1", "2")})


def beside_a_new_file(root: Path) -> None:
    put(root, {"pkg/extra.py": "x = 2\n"})


def beside_a_deleted_file(root: Path) -> None:
    (root / "d.py").unlink()


def made_executable(root: Path) -> None:
    (root / "pkg/basket.py").chmod(0o755)


def as_a_link(root: Path) -> None:
    (root / "pkg/basket.py").unlink()
    os.symlink("app.py", root / "pkg/basket.py")


@pytest.mark.parametrize(
    "change",
    [
        with_an_edit,
        beside_a_new_file,
        beside_a_deleted_file,
        made_executable,
        as_a_link,
    ],
)
def test_a_rename_with_more_than_the_rename_stays_big(
    repository: Path, change: Callable[[Path], None]
) -> None:
    renamed(
        repository,
        {"pkg/cart.py": BODY, **USER},
        "pkg/cart.py",
        "pkg/basket.py",
        REPOINTED,
    )
    change(repository)
    assert not small(repository)


def test_a_document_renamed_to_code_stays_big(repository: Path) -> None:
    renamed(
        repository,
        {"pkg/cart.md": BODY, **USER},
        "pkg/cart.md",
        "pkg/basket.py",
        REPOINTED,
    )
    assert not small(repository)


@pytest.mark.parametrize(("count", "kept"), [(3, True), (4, False)])
def test_more_than_three_renames_stay_big(
    repository: Path, count: int, kept: bool
) -> None:
    names = range(count)
    on_base(
        repository,
        {
            **{f"pkg/old{n}.py": f"x = {n}\n" for n in names},
            "pkg/app.py": "".join(f"import pkg.old{n}\n" for n in names),
        },
    )
    for n in names:
        rename(repository, f"pkg/old{n}.py", f"pkg/new{n}.py")
    put(repository, {"pkg/app.py": "".join(f"import pkg.new{n}\n" for n in names)})
    assert small(repository) is kept


@pytest.mark.parametrize(
    ("old", "new"),
    [
        ("src/profile.ts", "src/account.ts"),
        ("web/charge.ts", "web/pay.ts"),
    ],
)
def test_a_rename_that_only_a_test_follows_stays_big(
    repository: Path, old: str, new: str
) -> None:
    user = old.replace(".ts", ".test.ts")
    before, after = (f"import x from './{Path(name).stem}';\n" for name in (old, new))
    renamed(repository, {old: CART, user: before}, old, new, {user: after})
    assert not small(repository)


@pytest.mark.parametrize("new", ["json", "sitecustomize"])
def test_a_rename_to_a_module_that_python_loads_itself_stays_big(
    repository: Path, new: str
) -> None:
    renamed(
        repository,
        {"src/cart.py": BODY, "src/app.py": "from cart import total\n"},
        "src/cart.py",
        f"src/{new}.py",
        {"src/app.py": f"from {new} import total\n"},
    )
    assert not small(repository)


@pytest.mark.parametrize(
    ("old", "user", "line"),
    [
        ("src/ui/cart.ts", "src/app.ts", "import x from '@/{}';"),
        ("one/pkg/cart.py", "two/app.py", "from pkg.{} import total"),
    ],
    ids=["alias", "python"],
)
def test_an_import_of_a_file_with_the_same_path_ending_does_not_follow(
    repository: Path, old: str, user: str, line: str
) -> None:
    new = old.replace("cart", "basket")
    renamed(
        repository,
        {old: CART, user: line.format("cart") + "\n"},
        old,
        new,
        {user: line.format("basket") + "\n"},
    )
    assert not small(repository)


@pytest.mark.parametrize(
    ("suffix", "text"),
    [
        ("ts", "/*\nimport x from './{}';\n*/\n"),
        ("py", '"""\nfrom pkg.{} import total\n"""\n'),
        ("ts", "// const c = require('./{}');\n"),
        ("ts", "run(); // require('./{}')\n"),
        ("ts", "const doc = `\nimport x from './{}';\n`;\n"),
        ("ts", "// a ` mark\nconst doc = `\nimport x from './{}';\n`;\n"),
    ],
    ids=["block", "docstring", "line-comment", "after-code", "backtick", "odd-mark"],
)
def test_an_import_in_a_comment_or_a_text_is_no_user(
    repository: Path, suffix: str, text: str
) -> None:
    old, new, user = (f"pkg/{name}.{suffix}" for name in ("cart", "basket", "app"))
    renamed(
        repository,
        {old: BODY, user: text.format("cart")},
        old,
        new,
        {user: text.format("basket")},
    )
    assert not small(repository)


MORE_THAN_THE_NAME = [
    ("py", "from pkg.cart import total", "from pkg.basket import other"),
    ("py", "from pkg.cart import total", "from pkg.basket import total; stop()"),
    ("py", "from pkg.cart import total", "from pkg.other import total"),
    ("py", "from pkg.cart import total", "from other.basket import total"),
    ("py", "from other.cart import total", "from other.basket import total"),
    ("py", "from ..cart import total", "from ..basket import total"),
    ("py", "from lib import cart", "from lib import basket"),
    ("py", "import pkg.cart", "import pkg.basket, os"),
    ("py", "PATH = 'pkg.cart'", "PATH = 'pkg.basket'"),
    ("ts", "import { a } from './cart';", "import { b } from './basket';"),
    ("ts", "import a from './cart';", "import a from './other';"),
    ("ts", "import a from 'cart';", "import a from 'basket';"),
    ("ts", "export const a = './cart';", "export const a = './basket';"),
    ("ts", "const a = './cart';", "const a = './basket';"),
]


def one_import(suffix: str, line: str, edited: str) -> tuple[Files, str, str, Files]:
    user = f"pkg/app.{suffix}"
    old, new = f"pkg/cart.{suffix}", f"pkg/basket.{suffix}"
    return {old: BODY, user: f"{line}\n"}, old, new, {user: f"{edited}\n"}


@pytest.mark.parametrize(("suffix", "line", "edited"), MORE_THAN_THE_NAME)
def test_an_import_line_that_does_more_than_follow_the_rename_counts(
    repository: Path, suffix: str, line: str, edited: str
) -> None:
    renamed(repository, *one_import(suffix, line, edited))
    assert not small(repository)


@pytest.mark.parametrize(
    ("suffix", "line", "edited"),
    [
        ("py", "from pkg.cart import total", "from pkg.basket import total\rstop()"),
        (
            "ts",
            "import a from './cart';",
            "import a from './basket';\u2028stop();",
        ),
    ],
    ids=["return", "line-separator"],
)
def test_code_after_a_line_break_on_an_import_line_stays_big(
    repository: Path, suffix: str, line: str, edited: str
) -> None:
    renamed(repository, *one_import(suffix, line, edited))
    assert not small(repository)


def test_an_import_of_another_package_does_not_follow(repository: Path) -> None:
    renamed(
        repository,
        {
            "lib/material.dart": "class Star {}\n",
            "lib/app.dart": "import 'package:flutter/material.dart';\n",
        },
        "lib/material.dart",
        "lib/compass.dart",
        {"lib/app.dart": "import 'package:app/compass.dart';\n"},
    )
    assert not small(repository)


def test_an_alias_does_not_reach_a_file_below_a_deeper_folder(
    repository: Path,
) -> None:
    """`@/cart` is `src/cart`, so this import moves between two files that were not renamed."""
    renamed(
        repository,
        {
            "src/ui/cart.ts": CART,
            "src/cart.ts": "export const a = 1;\n",
            "src/basket.ts": "export const a = 2;\n",
            "src/ui/app.ts": "import a from '@/cart';\n",
        },
        "src/ui/cart.ts",
        "src/ui/basket.ts",
        {"src/ui/app.ts": "import a from '@/basket';\n"},
    )
    assert not small(repository)


@pytest.mark.parametrize(
    ("pubspec", "package"),
    [({"pubspec.yaml": "name: app\n"}, "flutter"), ({}, "app")],
    ids=["another-package", "no-pubspec"],
)
def test_a_dart_import_of_a_package_not_known_as_its_own_does_not_follow(
    repository: Path, pubspec: Files, package: str
) -> None:
    before, after = (
        f"import 'package:{package}/{name}.dart';\n"
        for name in ("material", "cupertino")
    )
    renamed(
        repository,
        {**pubspec, "lib/material.dart": CART, "lib/app.dart": before},
        "lib/material.dart",
        "lib/cupertino.dart",
        {"lib/app.dart": after},
    )
    assert not small(repository)


def test_a_new_name_that_python_code_already_imports_stays_big(
    repository: Path,
) -> None:
    """The new file would hide the installed package of that name."""
    renamed(
        repository,
        {
            "src/cart.py": BODY,
            "src/app.py": "from cart import total\n",
            "src/net.py": "import requests\n",
        },
        "src/cart.py",
        "src/requests.py",
        {"src/app.py": "from requests import total\n"},
    )
    assert not small(repository)


@pytest.mark.parametrize(
    "other",
    [
        {"basket.py": "def total():\n    return 2\n"},
        {"lib/basket/__init__.py": ""},
        {"requirements.txt": "basket==5\n"},
        {"pyproject.toml": '[project]\ndependencies = ["basket>=2"]\n'},
    ],
    ids=["file", "package", "requirement", "project"],
)
def test_a_new_python_name_that_the_project_already_holds_stays_big(
    repository: Path, other: Files
) -> None:
    """Python could load the other module of that name, or this file in place of it."""
    renamed(
        repository,
        {"src/cart.py": BODY, "src/app.py": "from cart import total\n", **other},
        "src/cart.py",
        "src/basket.py",
        {"src/app.py": "from basket import total\n"},
    )
    assert not small(repository)


def test_a_new_name_of_a_declared_package_stays_big(repository: Path) -> None:
    renamed(
        repository,
        {
            "src/cart.ts": CART,
            "src/app.ts": "import a from './cart';\n",
            "package.json": '{"dependencies": {"react": "19.0.0"}}\n',
        },
        "src/cart.ts",
        "src/react.ts",
        {"src/app.ts": "import a from './react';\n"},
    )
    assert not small(repository)


@pytest.mark.parametrize(
    "user", ["src/notes.txt", "src/a.html", "src/b.stories.ts", "examples/a.ts"]
)
def test_a_file_that_is_no_running_code_is_no_user(repository: Path, user: str) -> None:
    folder = "." if user.startswith("src/") else "../src"
    line = f"import a from '{folder}/{{}}';\n"
    renamed(
        repository,
        {"src/cart.ts": CART, user: line.format("cart")},
        "src/cart.ts",
        "src/basket.ts",
        {user: line.format("basket")},
    )
    assert not small(repository)


def two_blocks(first: str, second: str) -> str:
    return (
        f"def one():\n{first}    x = 1\n    return x\n\n\n"
        f"def two():\n{second}    y = 2\n    return y\n"
    )


def test_an_indented_import_that_moves_to_another_block_stays_big(
    repository: Path,
) -> None:
    renamed(
        repository,
        {
            "pkg/cart.py": BODY,
            "pkg/app.py": two_blocks("    import pkg.cart\n", ""),
        },
        "pkg/cart.py",
        "pkg/basket.py",
        {"pkg/app.py": two_blocks("", "    import pkg.basket\n")},
    )
    assert not small(repository)


@pytest.mark.parametrize(
    ("before", "after"),
    [
        (
            two_blocks("    import pkg.cart\n", ""),
            two_blocks("    import pkg.basket\n", ""),
        ),
        (
            "from pkg.cart import total\nfrom pkg.mid import a\nfrom pkg.old import b\n",
            "from pkg.mid import a\nfrom pkg.old import b\nfrom pkg.zebra import total\n",
        ),
    ],
    ids=["in-a-block", "sorted-to-another-place"],
)
def test_an_import_that_stays_in_its_block_follows(
    repository: Path, before: str, after: str
) -> None:
    new = "pkg/zebra.py" if "zebra" in after else "pkg/basket.py"
    renamed(
        repository,
        {"pkg/cart.py": BODY, "pkg/app.py": before},
        "pkg/cart.py",
        new,
        {"pkg/app.py": after},
    )
    assert small(repository)


def test_a_bare_import_of_a_module_in_another_folder_does_not_follow(
    repository: Path,
) -> None:
    renamed(
        repository,
        {"pkg/cart.py": BODY, "app.py": "import cart\n"},
        "pkg/cart.py",
        "pkg/basket.py",
        {"app.py": "import basket\n"},
    )
    assert not small(repository)


MARKS = "pkg/cart.py linguist-generated\npkg/basket.py linguist-generated\n"
UNREAD = {
    "binary": (
        {
            "src/logo.png": "\x89PNG\x00\x01",
            "src/app.ts": "import logo from './logo.png';\n",
        },
        "src/logo.png",
        "src/mark.png",
        {"src/app.ts": "import logo from './mark.png';\n"},
    ),
    "generated": (
        {"pkg/cart.py": BODY, ".gitattributes": MARKS, **USER},
        "pkg/cart.py",
        "pkg/basket.py",
        REPOINTED,
    ),
}


@pytest.mark.parametrize("case", UNREAD)
def test_a_renamed_binary_or_generated_file_stays_big(
    repository: Path, case: str
) -> None:
    renamed(repository, *UNREAD[case])
    assert not small(repository)
