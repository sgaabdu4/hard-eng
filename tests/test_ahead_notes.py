"""One static run names every fault it can find, a plan that is not Complete lists the outside calls that need a real run, and a clean look names the screens with no judged picture (#1893)."""

from pathlib import Path
from types import ModuleType

import look
import pytest
from conftest import commit, configure, gate, git
from test_look_prepare import clear_ci, fake_browser, fake_reviewer, route_plans

NEW_FAULT = "print('late.py:1:1: F1 a new fault'); raise SystemExit(1)"
CLIENT = """export async function send(order) {
  return await fetch("https://pay.example/v1", {
    method: "POST",
    body: order,
  });
}
"""


@pytest.mark.parametrize(("static", "both"), [(True, True), (False, False)])
def test_a_static_run_names_a_rule_fault_and_a_gate_fault(
    runner: ModuleType,
    tmp_path: Path,
    capfd: pytest.CaptureFixture[str],
    static: bool,
    both: bool,
) -> None:
    configure(tmp_path, [gate("format", NEW_FAULT, role="format")])
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    base = commit(tmp_path, "fixture")
    (tmp_path / "late.py").write_text("value = 1  # TODO later\n")
    if both:
        assert runner.check(quick=True, static=static, combined=True, base=base) == 1
    else:
        with pytest.raises(ValueError, match="late.py:1"):
            runner.check(quick=True, base=base)
    shown = capfd.readouterr()
    assert ("late.py:1:1: F1 a new fault" in shown.out) is both
    assert ("late.py:1" in shown.err and "TODO" in shown.err) is both


def test_a_static_run_names_each_rule_group(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
) -> None:
    import comments
    import plans

    def refuse(text: str) -> object:
        def run(*_arguments: object, **_options: object) -> None:
            raise ValueError(text)

        return run

    configure(tmp_path, [gate("format", "pass", role="format")])
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    base = commit(tmp_path, "fixture")
    monkeypatch.setattr(comments, "ui_source_check", refuse("a screen fault"))
    monkeypatch.setattr(comments, "instruction_lint", refuse("a rule file fault"))
    monkeypatch.setattr(plans, "validate_records", refuse("a record fault"))
    (tmp_path / "late.py").write_text("value = 1  # TODO later\n")
    assert runner.check(quick=True, static=True, combined=True, base=base) == 1
    shown = capfd.readouterr().err
    for text in ("TODO", "a screen fault", "a rule file fault", "a record fault"):
        assert text in shown


@pytest.mark.parametrize(
    ("text", "suffix", "changed", "lines"),
    [
        (CLIENT, ".js", {4}, [2]),
        (CLIENT, ".js", {1}, []),
        ("// fetch('/a')\nconst a = 'fetch(1)'\n", ".js", {1, 2}, []),
        ("prefetch(1)\ncache.fetch(2)\n", ".js", {1, 2}, []),
        ("reply = requests.post(\n    url,\n    json=body,\n)\n", ".py", {3}, [1]),
        ("final r = await http.get(url);\n", ".dart", {1}, [1]),
        ("await supabase.from('orders').insert(row)\n", ".ts", {1}, [1]),
        (
            "await supabase\n  .from('orders')\n  .insert({\n    id,\n  })\n",
            ".ts",
            {4},
            [1],
        ),
        ("await supabase.from('a').select()\nconst b = {\n  c,\n}\n", ".ts", {3}, []),
        (
            "await Supabase.instance.client.from('a').insert({\n  'b': c,\n});\n",
            ".dart",
            {2},
            [1],
        ),
        ("window.fetch(\n  url)\n", ".js", {2}, [1]),
        ("reply, err := http.Get(url)\n", ".go", {1}, [1]),
        ("let r = reqwest::get(url).await?;\n", ".rs", {1}, [1]),
        ("value = total(1)\n", ".py", {1}, []),
    ],
)
def test_a_changed_line_inside_an_outside_call_names_the_call(
    text: str, suffix: str, changed: set[int], lines: list[int]
) -> None:
    from ahead_notes import call_lines

    assert call_lines(text, suffix, changed) == lines


def plan_text(status: str, service: str) -> str:
    return f"# Pay\n\nStatus: {status}\n\n## Verification\n\nReal service: {service}\n"


REQUIRED = "Required — pay: one order"


@pytest.fixture
def paying(tmp_path: Path) -> tuple[Path, str]:
    git(tmp_path, "init", "-q", "-b", "main")
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    (tmp_path / "README.md").write_text("# Shop\n")
    return tmp_path, commit(tmp_path, "start")


def noted(paying: tuple[Path, str], status: str, service: str, source: str) -> str:
    root, base = paying
    names = {
        "features/pay/PLAN.md": plan_text(status, service),
        "src/pay.js": source,
        "src/ship.js": source,
        "tests/pay.test.js": source,
    }
    for name, text in names.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    commit(root, "change")
    from ahead_notes import calls_note

    return calls_note(root, base, set(names))


@pytest.mark.parametrize("status", ["Draft", "Ready"])
def test_a_plan_that_is_not_complete_lists_the_outside_calls(
    paying: tuple[Path, str], status: str
) -> None:
    note = noted(paying, status, REQUIRED, CLIENT)
    assert "2 changed calls to outside services" in note
    assert "src/pay.js:2" in note
    assert "src/ship.js:2" in note
    assert "tests/" not in note
    assert "BEFORE the push" in note
    assert "real-service --plan features/pay/PLAN.md" in note


@pytest.mark.parametrize(
    ("status", "service", "source"),
    [
        ("Ready", REQUIRED, "export const total = 1;\n"),
        ("Ready", "Passed — pay: one order was taken", CLIENT),
        ("Complete", REQUIRED, CLIENT),
        ("Ready", 'N/A — user, this session: later, "skip it"', CLIENT),
    ],
)
def test_no_list_without_an_open_real_run(
    paying: tuple[Path, str], status: str, service: str, source: str
) -> None:
    assert noted(paying, status, service, source) == ""


@pytest.mark.parametrize("status", ["Ready", "Complete"])
def test_a_clean_look_names_the_changed_screens_with_no_judged_picture(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    status: str,
) -> None:
    clear_ci(monkeypatch)
    root = route_plans(tmp_path / "work", ("/account", "/settings"))
    fake_reviewer(tmp_path, monkeypatch, 6)
    fake_browser(tmp_path, monkeypatch)
    command = ["prepare", "--url", "http://127.0.0.1:9", "--host", "claude"]
    assert look.look_main(root, command) == 0
    assert "no picture that a clean `look` judged" not in capsys.readouterr().out
    for record in (root / ".git/hard-eng/look").glob("*.json"):
        record.unlink()
    if status == "Ready":
        for number in range(2):
            plan = root / f"features/ui-{number}/PLAN.md"
            plan.write_text(
                plan.read_text().replace("Status: Complete", "Status: Ready")
            )
    (tmp_path / "again").mkdir()
    fake_reviewer(tmp_path / "again", monkeypatch, 3)
    images = [
        str(root / f".hard-eng/browser/account-{width}.png")
        for width in (390, 768, 1280)
    ]
    assert look.look_main(root, [*images, "--host", "claude"]) == 0
    out = capsys.readouterr().out
    assert "no picture that a clean `look` judged at this commit: /settings." in out
    assert "/account" not in out.partition("Hard Eng: ahead:")[2]


def test_a_note_that_cannot_be_made_refuses_nothing(paying: tuple[Path, str]) -> None:
    from ahead_notes import calls_note, screens_note

    root, _ = paying
    plan = root / "features/pay/PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_bytes(b"Status: Ready\n\xff\n")
    commit(root, "a plan that is no text")
    assert calls_note(root, "0" * 39 + "1", {"features/pay/PLAN.md"}) == ""
    assert screens_note(root, "0" * 39 + "1") == ""


def test_a_change_with_no_look_names_each_changed_screen(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from ahead_notes import screens_note

    clear_ci(monkeypatch)
    root = route_plans(tmp_path / "work", ("/account", "/settings"))
    assert "/account, /settings." in screens_note(root)
