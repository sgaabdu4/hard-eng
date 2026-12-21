"""A changed line that holds a provider secret value in one piece is refused before the push."""

import subprocess
from collections.abc import Callable
from pathlib import Path
from typing import NoReturn, SupportsIndex, cast, override

import pytest
from comments import validate_rules, validate_suppressions
from switch_off_forms import SWITCHES
from test_comments import switch_root

KEY = "sk_" + "live_" + "51HabcdefGHIJKLmnopQRSTuvwxYZ0123"
LINES = {
    "tests/test_a.py": 'secret = found({"apiSecret": "' + KEY + '"})\n',
    "config/app.yaml": "stripe: '" + KEY + "'\n",
}


@pytest.mark.parametrize("count", [1, 1000])
def test_home_path_miss_does_no_line_work(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, count: int
) -> None:
    import secret_text

    root = switch_root(tmp_path, "PLAN.md", "Title\n")
    (root / "PLAN.md").write_text("Title\n" + "Update the import.\n" * count)
    output = cast(Callable[..., str], subprocess.check_output)
    checks: list[str] = []
    scans: list[str] = []

    class Text(str):
        @override
        def find(
            self,
            value: str,
            start: SupportsIndex | None = None,
            end: SupportsIndex | None = None,
            /,
        ) -> int:
            if value in ("/home/", "/Users/"):
                checks.append(value)
            return super().find(value, start, end)

    def read(command: list[str], **kwargs: object) -> str:
        result = output(command, **kwargs)
        return Text(result) if "diff" in command else result

    def scan(*args: object, **kwargs: object) -> list[str]:
        scans.append("line scan")
        return []

    monkeypatch.setattr(subprocess, "check_output", read)
    monkeypatch.setattr(secret_text, "home_paths", scan)
    validate_suppressions(root, "HEAD")
    assert scans == []
    assert sorted(checks) == ["/Users/", "/home/"]


def test_only_added_roots_in_plans_reach_the_pattern(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import secret_text
    from conftest import commit

    path = "/home/" + "sample"
    root = switch_root(tmp_path, "PLAN.md", path + "\n")
    other = root / "features/two words/PLAN.md"
    other.parent.mkdir(parents=True)
    other.write_text("Title\n")
    commit(root, "Add another plan")
    (root / "PLAN.md").write_text("Updated\n")
    (root / "README.md").write_text(path + "\n")
    other.write_text(f"Title\n++ heading\n{path}\n")
    calls: list[str] = []

    def scan(name: str, lines: list[tuple[int, str]]) -> list[str]:
        calls.append(name)
        assert lines == [(2, "++ heading"), (3, path)]
        return []

    monkeypatch.setattr(secret_text, "home_paths", scan)
    validate_suppressions(root, "HEAD")
    assert calls == ["features/two words/PLAN.md"]


@pytest.mark.parametrize(
    ("folder", "account", "prefix"),
    [
        ("home", "sample/brief.md", ""),
        ("Users", "sample", "Brief: "),
        ("Users", "sample/notes", "file://"),
        ("home", "7sample", "("),
        ("Users", "_a.b-c", "`"),
    ],
)
def test_home_folder_in_a_plan(
    tmp_path: Path, folder: str, account: str, prefix: str
) -> None:
    name = "features/x/PLAN.md" if not prefix else "plan.md"
    root = switch_root(tmp_path, name, "Title\n" if prefix else "")
    path = root / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(f"Title\n{prefix}/{folder}/{account}\n")
    with pytest.raises(ValueError) as error:
        validate_suppressions(root, "HEAD")
    assert str(error.value) == (
        f"{name}:2 holds a home-folder path; write the path relative to the project, or as `~/…`"
    )
    path.write_text("Title\n~/brief.md\nnotes/brief.md\n")
    validate_suppressions(root, "HEAD")


@pytest.mark.parametrize(
    "line",
    [
        "~/x",
        "$HOME/x",
        "/home/<name>/x",
        "lib/features/home/a.dart",
        "notes/Users/x",
        *[f"{prefix}/home/x" for prefix in "1_.~-"],
        *[f"/Users/{name}" for name in ("", ".a", "-a")],
    ],
)
def test_a_plan_can_name_a_folder_without_a_home_path(
    tmp_path: Path, line: str
) -> None:
    root = switch_root(tmp_path, "PLAN.md", "Title\n")
    (root / "PLAN.md").write_text(f"Title\n{line}\n")
    validate_suppressions(root, "HEAD")


def test_a_container_can_use_an_absolute_home_folder(tmp_path: Path) -> None:
    root = switch_root(tmp_path, "Dockerfile", "")
    (root / "Dockerfile").write_text("WORKDIR /home/" + "node/app\n")
    validate_suppressions(root, "HEAD")


@pytest.mark.parametrize("name", sorted(LINES))
def test_a_changed_line_with_a_one_piece_key_is_refused(
    tmp_path: Path, name: str
) -> None:
    root = switch_root(tmp_path, name, "ok = 1\n")
    (root / name).write_text("ok = 1\n" + LINES[name])
    with pytest.raises(ValueError) as error:
        validate_suppressions(root, "HEAD")
    message = str(error.value)
    assert f"{name}:2 adds a secret value in one piece" in message
    assert '"sk_" + "live_" + "..."' in message
    assert KEY not in message


def test_a_split_value_and_a_bare_prefix_pass(tmp_path: Path) -> None:
    root = switch_root(tmp_path, "tests/test_a.py", "ok = 1\n")
    split = 'secret = "sk_" + "live_" + "51HabcdefGHIJKLmnopQRSTuvwxYZ0123"\n'
    (root / "tests/test_a.py").write_text("ok = 1\n" + split)
    (root / "README.md").write_text(
        "fixture\nA Stripe live key starts with `sk_live_`.\n"
    )
    validate_suppressions(root, "HEAD")


def test_the_full_check_refuses_a_one_piece_key(tmp_path: Path) -> None:
    name = "tests/test_a.py"
    root = switch_root(tmp_path, name, "ok = 1\n")
    (root / name).write_text("ok = 1\n" + LINES[name])
    with pytest.raises(ValueError, match=rf"{name}:2 adds a secret value in one piece"):
        validate_rules(root, "HEAD", True, True)


def test_a_first_push_against_the_empty_tree_refuses_a_one_piece_key(
    tmp_path: Path,
) -> None:
    name = "config/app.yaml"
    root = switch_root(tmp_path, name, "ok: 1\n" + LINES[name])
    with pytest.raises(ValueError, match=rf"{name}:2 adds a secret value in one piece"):
        validate_suppressions(root, "0" * 40)


def test_a_one_piece_key_is_named_beside_a_switch_off_in_the_same_change(
    tmp_path: Path,
) -> None:
    name, switch, pattern = SWITCHES[0]
    root = switch_root(tmp_path, name, "ok = 1\n")
    (root / name).write_text("ok = 1\n" + switch + LINES["tests/test_a.py"])
    with pytest.raises(ValueError) as error:
        validate_suppressions(root, "HEAD")
    assert f"{name}:2 adds {pattern!r}" in str(error.value)
    assert f"{name}:3 adds a secret value in one piece" in str(error.value)


def test_a_change_with_no_added_line_loads_no_key_scan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import secret_text

    root = switch_root(tmp_path, "tests/test_a.py", "ok = 1\n")
    (root / "tests/__init__.py").write_text("")

    def scanned(*_: object) -> NoReturn:
        pytest.fail("the key scan ran")

    monkeypatch.setattr(secret_text, "one_piece_keys", scanned)
    validate_suppressions(root, "HEAD")


def test_a_quoted_private_key_header_alone_passes(tmp_path: Path) -> None:
    name = "tests/test_pem.py"
    root = switch_root(tmp_path, name, "ok = 1\n")
    header = "-----BEGIN " + "PRIVATE KEY-----"
    (root / name).write_text(f"ok = 1\nstarts = text.startswith('{header}')\n")
    validate_suppressions(root, "HEAD")


def test_the_key_scan_compiles_no_pattern(monkeypatch: pytest.MonkeyPatch) -> None:
    import secret_text

    def compiled(*_: object) -> NoReturn:
        pytest.fail("the key scan compiled a pattern")

    monkeypatch.setattr(secret_text.re, "compile", compiled)
    added = {"config/app.yaml": [(2, "stripe: '" + KEY + "'")]}
    assert "config/app.yaml:2" in "".join(secret_text.one_piece_keys(added, ()))
