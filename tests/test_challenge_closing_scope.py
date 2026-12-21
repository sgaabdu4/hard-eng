"""A review round after new code hunts that code openly (#1093, #1533)."""

from pathlib import Path

import challenge
import pytest
from challenge_bundle import checked_verdict
from conftest import commit, git
from test_challenge import assert_review_code
from test_challenge_delta_round import lose_tree
from test_gate_speed import counted_git, started

FINDINGS = "app.py:1 must fix — the value is wrong\nVERDICT: findings"
DELTA = "This is a delta round."


def save_checked_review(
    root: Path, reviewed: tuple[str, str | None], text: str
) -> None:
    outcome, points = checked_verdict(root, "codex", reviewed, False, text)
    assert not outcome.startswith("not done")
    code = challenge.save(root, reviewed, "codex", (outcome, text), closing=points)
    assert_review_code(root, code)


def reviewed_with_findings(branch: Path) -> str:
    (branch / "app.py").write_text("value = 2\n")
    head = commit(branch, "change")
    point = git(branch, "merge-base", "HEAD", "main")
    save_checked_review(branch, (head, point), FINDINGS)
    return point


def new_code_counts(
    branch: Path, point: str, head: tuple[str, str], place: str
) -> None:
    """The round after new code hunts it openly: its added line is in the prompt, and a finding on it counts."""
    later, added = head
    prompt = challenge.prompt_for(branch, point, later)
    assert DELTA in prompt
    assert added in prompt
    save_checked_review(
        branch, (later, point), f"{place} must fix — new\nVERDICT: findings"
    )
    record = challenge.store(branch, later).with_suffix(".json").read_text()
    assert '"outcome": "findings"' in record


def test_a_round_after_new_code_is_open(branch: Path) -> None:
    point = reviewed_with_findings(branch)
    (branch / "extra.py").write_text("value = 5\n")
    later = commit(branch, "new code")
    new_code_counts(branch, point, (later, "+value = 5"), "extra.py:1")


def test_an_open_round_after_a_closing_round_focuses_from_the_last_open_round(
    branch: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    point = reviewed_with_findings(branch)
    opened = git(branch, "rev-parse", "HEAD")
    (branch / "app.py").write_text("value = 3\n")
    fixed = commit(branch, "fix")
    save_checked_review(branch, (fixed, point), "VERDICT: clean")
    (branch / "extra.py").write_text("value = 5\n")
    later = commit(branch, "new code")
    lose_tree(branch, fixed)
    capsys.readouterr()
    challenge.prompt_for(branch, point, later)
    assert f"focus starts at {opened[:12]}" in capsys.readouterr().out


def test_an_open_round_after_long_closing_rounds_focuses_from_the_last_open_round(
    branch: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    point = reviewed_with_findings(branch)
    opened = git(branch, "rev-parse", "HEAD")
    long = FINDINGS.replace("\n", "\n" + "x" * (challenge.REVIEW_BYTES - 100) + "\n")
    for value in range(3, 6):
        (branch / "app.py").write_text(f"value = {value}\n")
        fixed = commit(branch, "fix")
        save_checked_review(branch, (fixed, point), long)
    (branch / "app.py").write_text("value = 6\n")
    fixed = commit(branch, "fix")
    save_checked_review(branch, (fixed, point), "VERDICT: clean")
    (branch / "extra.py").write_text("value = 9\n")
    later = commit(branch, "new code")
    lose_tree(branch, fixed)
    capsys.readouterr()
    challenge.prompt_for(branch, point, later)
    assert f"focus starts at {opened[:12]}" in capsys.readouterr().out


def test_a_plain_round_after_a_clean_closing_round_lists_the_fixed_files(
    branch: Path,
) -> None:
    point = reviewed_with_findings(branch)
    (branch / "app.py").write_text("value = 3\n")
    fixed = commit(branch, "fix")
    save_checked_review(branch, (fixed, point), "VERDICT: clean")
    (branch / "billing.py").write_text("value = 5\n")
    later = commit(branch, "new code")
    lose_tree(branch, fixed)
    start, _ = challenge.covered_point(branch, None, later)
    prompt = challenge.prompt_for(branch, start or point, later)
    assert f"`git diff --name-only {point} {later}`" in prompt


def test_a_round_after_fixes_to_the_cited_files_stays_closing(branch: Path) -> None:
    point = reviewed_with_findings(branch)
    (branch / "app.py").write_text("value = 3\n")
    (branch / "tests").mkdir()
    (branch / "tests/test_app.py").write_text("def test_value():\n    assert True\n")
    (branch / "features/fix").mkdir(parents=True)
    (branch / "features/fix/PLAN.md").write_text("# Fix\n")
    later = commit(branch, "fix")
    with counted_git() as starts:
        prompt = challenge.prompt_for(branch, point, later)
    assert DELTA in prompt
    assert "1: value = 3" in prompt
    assert started(starts, "hash-object") == 0, starts
    assert started(starts, "--numstat") == 0, starts


@pytest.mark.parametrize(
    "change", ["replacement", "deletion", "textconv", "mode", "text", "color"]
)
def test_ordinary_closing_review_shows_a_changed_image_as_binary(
    branch: Path, change: str
) -> None:
    image = branch / "image.png"
    png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"
    image.write_bytes(png + b"old")
    first = commit(branch, "add an image")
    point = git(branch, "merge-base", first, "main")
    save_checked_review(
        branch, (first, point), "image.png:1 wrong image\nVERDICT: findings"
    )
    if change == "textconv":
        (branch / ".git/info/attributes").write_text("image.png diff=preview\n")
        git(branch, "config", "diff.preview.textconv", "true")
    if change == "color":
        git(branch, "config", "color.ui", "always")
    if change == "deletion":
        image.unlink()
    elif change == "mode":
        image.chmod(0o755)
        git(branch, "update-index", "--chmod=+x", image.name)
    elif change == "text":
        image.write_text("text wrapper\n")
    else:
        image.write_bytes(png + b"replacement")
    later = commit(branch, "change the image")
    with counted_git() as starts:
        prompt = challenge.prompt_for(branch, point, later)
    assert DELTA in prompt
    assert ("Binary files " in prompt) is (change != "mode")
    assert ("image.png (binary file" in prompt) is (change not in {"deletion", "text"})
    assert ("1: text wrapper" in prompt) is (change == "text")
    assert "IHDR" not in prompt
    assert "\x1b[" not in prompt
    assert started(starts, "hash-object") == 0, starts
    assert started(starts, "--numstat") == 0, starts


def test_a_round_after_moving_uncited_code_into_tests_is_open(branch: Path) -> None:
    (branch / "helper.py").write_text("def helper():\n    return 1\n")
    point = reviewed_with_findings(branch)
    (branch / "tests").mkdir()
    git(branch, "mv", "helper.py", "tests/helper.py")
    (branch / "app.py").write_text("value = 3\n")
    later = commit(branch, "fix")
    new_code_counts(branch, point, (later, "+def helper():"), "tests/helper.py:1")
