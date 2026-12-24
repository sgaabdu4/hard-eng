"""The size of a changed label with its test, one row for each case of #1459."""

from pathlib import Path

import change_size
import pytest
from test_small_change import (
    BODY,
    REPOINTED,
    USER,
    Files,
    on_base,
    put,
    renamed,
    small,
)


def changed(root: Path, before: Files, after: Files) -> None:
    on_base(root, before)
    put(root, after)


def label(text: str) -> str:
    return f'<button title="{text}"></button>\n'


def label_test(line: str) -> str:
    return f"from a import label\n\n\ndef test_label():\n{line}\n"


def label_change(line: str, edited: str, new: str = "Store") -> tuple[Files, Files]:
    return (
        {"src/a.html": label("Save"), "tests/test_b.py": label_test(line)},
        {"src/a.html": label(new), "tests/test_b.py": label_test(edited)},
    )


FOLLOWS_A_TEXT = {
    "equal": label_change(
        '    assert label() == "Save"', '    assert label() == "Store"'
    ),
    "longer-label": label_change(
        "    assert label() == 'Save'",
        "    assert label() == 'Save changes'",
        "Save changes",
    ),
    "with-a-comment": label_change(
        '    assert label() == "Save"  # the button',
        '    assert label() == "Store"  # the button',
    ),
    "two-lines": label_change(
        '    assert label() == "Save"\n    assert label() in {"Save"}',
        '    assert label() == "Store"\n    assert label() in {"Store"}',
    ),
}


@pytest.mark.parametrize("case", FOLLOWS_A_TEXT)
def test_a_test_line_that_follows_a_changed_text_is_small(
    repository: Path, case: str
) -> None:
    changed(repository, *FOLLOWS_A_TEXT[case])
    assert small(repository)


def button(body: str) -> str:
    return f"export const Save = () => (\n{body}\n);\n"


def code_and_test(
    root: Path, name: str, code: str, old: str = "Save", new: str = "Store"
) -> None:
    """A text of `code` and of its test line changes from `old` to `new`."""
    before, after = (
        {name: code.format(text), "src/a.test.tsx": button_test(text)}
        for text in (old, new)
    )
    changed(root, before, after)


def button_test(text: str) -> str:
    return f"it('saves', () => {{\n  expect(screen.getByText('{text}')).toBeVisible();\n}});\n"


@pytest.mark.parametrize(
    "body",
    [
        "  <button>{}</button>",
        "  <Button onClick={{() => save()}}>{}</Button>",
        '  <button title="{}" />',
        '  <input placeholder="{}" />',
        '  <img src={{logo}} />\n  <img alt="{}" />',
    ],
    ids=["inline", "after-a-handler", "attribute", "input", "image"],
)
def test_a_changed_label_with_its_test_is_small(repository: Path, body: str) -> None:
    code_and_test(repository, "src/Save.tsx", button(body))
    assert small(repository)


@pytest.mark.parametrize(
    ("name", "code"),
    [
        ("src/Save.vue", "<template>\n  <b>{}</b>\n</template>\n"),
        ("lib/save.dart", "final save = Text('{}');\n"),
    ],
)
def test_a_label_in_another_kind_of_markup_is_small(
    repository: Path, name: str, code: str
) -> None:
    code_and_test(repository, name, code)
    assert small(repository)


@pytest.mark.parametrize(
    "line",
    [
        "expect(body).not.toContain('{}');",
        "expect(can('{}')).toBe(false);",
        "expect(screen.queryByText('{}')).toBeNull();",
        "expect(all('{}')).toHaveLength(0);",
        "expect(!has('{}')).toBe(true);",
        "await expect(page.getByText('{}')).toBeHidden();",
        "await page.getByText('{}').waitFor({{ state: 'detached' }});",
        "await waitForElementToBeRemoved(() => screen.getByText('{}'));",
    ],
)
def test_a_test_line_that_wants_a_text_to_be_absent_stays_big(
    repository: Path, line: str
) -> None:
    """Such a line passes with each new word, so the check would be lost."""
    before, after = (
        {
            "src/a.tsx": button(f"  <b>{text}</b>"),
            "src/a.test.tsx": f"it('a', () => {{\n  {line.format(text)}\n}});\n",
        }
        for text in ("password", "passcode")
    )
    changed(repository, before, after)
    assert not small(repository)


VALUES = {
    "role": ("src/a.py", 'def can(u):\n    return u.role == "{}"\n', "admin", "viewer"),
    "scope": ("src/a.ts", "export const scope = '{}';\n", "users:write", "users:read"),
    "origin": ("src/a.py", 'ORIGIN = "{}"\n', "https://app.example.com", "*"),
    "timeout": ("src/a.py", 'TIMEOUT = "{}"\n', "30s", "0s"),
    "label-in-python": ("src/a.py", 'LABEL = "{}"\n', "Save", "Store"),
    "label-in-a-locale": ("src/en.json", '{{"save": "{}"}}\n', "Save", "Store"),
    "constant-in-markup": ("src/a.tsx", 'const title="{}";\n', "admin", "viewer"),
    "prop": ("src/a.tsx", '<Allow role="{}" />;\n', "admin", "viewer"),
    "option": ("src/a.tsx", "<option>{}</option>;\n", "admin", "viewer"),
    "custom": ("src/a.tsx", "<Role>{}</Role>;\n", "admin", "viewer"),
    "role-beside-a-label-in-a-comment": (
        "src/a.tsx",
        "if (role === '{0}') open(); // the <b>{0}</b> badge\n",
        "admin",
        "owner",
    ),
    "address-beside-a-label-in-a-comment": (
        "src/a.tsx",
        "const pay = '{0}'; // <a>{0}</a>\n",
        "/pay",
        "/x",
    ),
    "compared-in-a-dart-text": (
        "lib/a.dart",
        "final a = Text('{}' == user.role ? 'Yes' : 'No');\n",
        "admin",
        "owner",
    ),
    "key-in-a-dart-text": ("lib/a.dart", "final a = Text('{}'.tr());\n", "a.b", "a.c"),
    "dart-method-text": ("lib/a.dart", "final a = api.Text('{}');\n", "admin", "owner"),
    "own-line": ("src/a.tsx", "const roles = [\n  {}\n];\n", "admin", "viewer"),
    "component-label": ("src/a.tsx", '<Allow label="{}" />;\n', "admin", "viewer"),
    "component-title": ("src/a.tsx", '<Can title="{}">x</Can>;\n', "admin", "viewer"),
    "tracked-name": ("src/a.tsx", '<Track label="{}" />;\n', "checkout", "cart"),
    "assigned-in-a-handler": (
        "src/a.tsx",
        '<button onClick={{() => {{ label="{}"; go(label) }}}}>x</button>;\n',
        "admin",
        "viewer",
    ),
    "svelte-component": ("src/a.svelte", "<Can title='{}' />\n", "admin", "viewer"),
    "value-and-text": (
        "src/a.tsx",
        '<button value="{0}">{0}</button>;\n',
        "admin",
        "viewer",
    ),
}


@pytest.mark.parametrize("case", VALUES)
def test_a_changed_value_with_its_test_stays_big(repository: Path, case: str) -> None:
    code_and_test(repository, *VALUES[case])
    assert not small(repository)


@pytest.mark.parametrize(
    ("line", "edited"),
    [
        ("const ok = r === 'admin';", "const ok = r === 'viewer';"),
        ("const ok = r === 'admin';", "const ok =\n  r === 'viewer';"),
        ("const ok = r === 'admin';", "const no = r !== 'viewer';"),
        ("const all = [admin];", "const all = [viewer, owner];"),
        ("const ok = r === Role.ADMIN;", "const ok = r === Role.VIEWER;"),
        ("const at = ROLES[0];", "const at = ROLES[1];"),
        ("const r = who();", "const r = who();\nif (r === 'viewer') return true;"),
    ],
    ids=[
        "same-form",
        "other-line-count",
        "second-edit",
        "no-quotes",
        "other-case",
        "index",
        "new-line",
    ],
)
def test_a_label_whose_text_also_changes_elsewhere_stays_big(
    repository: Path, line: str, edited: str
) -> None:
    before, after = (
        {
            "src/a.tsx": f"{code}\nconst keep = 1;\nconst b = <b>{text}</b>;\n",
            "src/a.test.tsx": button_test(text),
        }
        for code, text in ((line, "admin"), (edited, "viewer"))
    )
    changed(repository, before, after)
    assert not small(repository)


def test_only_the_changed_texts_of_a_long_line_are_searched(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Each search reads the line up to the text, so a minified line must not search for each of its texts."""
    import small_change

    line = "".join(f"<b>x{n}</b>" for n in range(200)) + "<b>{}</b>\n"
    code_and_test(repository, "src/a.html", line)
    asked: list[str] = []
    element = small_change.ELEMENT_TEXT

    class Counted:
        def search(self, text: str) -> object:
            asked.append(text)
            return element.search(text)

    monkeypatch.setattr(small_change, "ELEMENT_TEXT", Counted())
    assert change_size.size_verdict(repository)[0]
    assert len(asked) == 1


WEAKER = {
    "weaker-matcher": ('    assert label() == "Save"', "    assert label()"),
    "removed": ('    assert label() == "Save"\n    x = 1', "    x = 1"),
    "two-to-one": (
        '    assert label() == "Save"\n    assert label()',
        '    assert label() == "Store"',
    ),
    "other-operator": (
        '    assert label() == "Save"',
        '    assert label() != "Store"',
    ),
    "other-text": ('    assert label() == "Save"', '    assert label() == "S"'),
    "number": ("    assert total() == 1", "    assert total() == 2"),
    "indented": (
        '    assert label() == "Save"',
        '        assert label() == "Store"',
    ),
    "return-after-a-break": (
        '    assert label() == "Save"\n    assert label()',
        '    assert label() == "Store"\r    return\n    assert label()',
    ),
}


@pytest.mark.parametrize("case", WEAKER)
def test_a_removed_or_weaker_assertion_stays_big(repository: Path, case: str) -> None:
    changed(repository, *label_change(*WEAKER[case]))
    assert not small(repository)


@pytest.mark.parametrize(
    ("new", "line", "edited"),
    [
        ("", 'assert "Save" in label()', 'assert "" in label()'),
        (" ", 'assert "Save" in label()', 'assert " " in label()'),
        ("{x}", 'assert label() == f"Save"', 'assert label() == f"{x}"'),
    ],
    ids=["empty", "blank", "braces"],
)
def test_a_text_that_can_match_anything_stays_big(
    repository: Path, new: str, line: str, edited: str
) -> None:
    changed(repository, *label_change(f"    {line}", f"    {edited}", new))
    assert not small(repository)


@pytest.mark.parametrize(
    ("text", "counts"),
    [
        ("$count items", False),
        ("a $_count", False),
        ("${count} items", False),
        ("4 items", True),
        (r"\$4 items", True),
    ],
)
def test_a_dart_text_with_a_value_in_it_stays_big(
    repository: Path, text: str, counts: bool
) -> None:
    before, after = (
        {
            "lib/save.dart": f"final save = Text('{held}');\n",
            "test/save_test.dart": f"void main() {{\n  expect(find.text('{held}'), one);\n}}\n",
        }
        for held in ("3 items", text)
    )
    changed(repository, before, after)
    assert small(repository) is counts


def test_a_text_that_only_test_code_changes_stays_big(repository: Path) -> None:
    before, after = label_change(
        '    assert label() == "Save"', '    assert label() == "Store"'
    )
    before["tests/words.html"] = before.pop("src/a.html")
    after["tests/words.html"] = after.pop("src/a.html")
    changed(repository, before, after)
    assert not small(repository)


@pytest.mark.parametrize(
    "line",
    [
        "// <b>{}</b>",
        "x = 1; // <b>{}</b>",
        "/**\n * <b>{}</b>\n */",
        "/*\n<b>{}</b>\n*/",
        "<!-- <b>{}</b> -->",
        "<!--\n<b>{}</b>\n-->",
    ],
    ids=["line", "after-code", "star", "block", "markup", "markup-block"],
)
def test_a_text_that_only_a_comment_changes_stays_big(
    repository: Path, line: str
) -> None:
    code_and_test(repository, "src/a.tsx", f"{line}\n")
    assert not small(repository)


def test_the_limits_still_count_every_other_line(repository: Path) -> None:
    renamed(
        repository,
        {"pkg/cart.py": BODY, **USER},
        "pkg/cart.py",
        "pkg/basket.py",
        REPOINTED,
    )
    for name in ("a.py", "b.py"):
        put(repository, {name: "".join(f"new {n}\n" for n in range(30))})
    assert change_size.size_verdict(repository) == (
        False,
        "it changes 120 lines, more than 20",
    )


def test_a_user_with_another_edit_counts_as_a_file(repository: Path) -> None:
    renamed(
        repository,
        {"pkg/cart.py": BODY, "pkg/app.py": "from pkg.cart import total\nx = 1\n"},
        "pkg/cart.py",
        "pkg/basket.py",
        {"pkg/app.py": "from pkg.basket import total\nx = 2\n"},
    )
    assert change_size.size_verdict(repository) == (
        True,
        "1 renamed, 1 other file, 2 changed lines",
    )
