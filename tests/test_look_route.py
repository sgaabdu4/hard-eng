"""The route of a class swap on old pages, in one run: `look`, then `challenge`, then `ship --stage ready`."""

import json
from pathlib import Path

import challenge
import look
import pytest
from conftest import git
from test_challenge_carry import REVIEW, asked
from test_look import run_look
from test_look_prepare import fake_reviewer
from test_look_untouched import TOO_SMALL
from test_ui_quality import WIDTHS, ready, sha_of, unchanged_ship, write_pair


def draw_pair(root: Path, base: str, head: str) -> list[Path]:
    """The Before at the base and the After at the head: equal bytes for each width, one picture for each width, each with old findings."""
    write_pair(root, base, head)
    folder = root / ".hard-eng/browser"
    for name in ("before", "after"):
        for width in WIDTHS:
            data = f"class-swap-{width}".encode()
            (folder / f"{name}-{width}.png").write_bytes(data)
            path = folder / f"{name}-{width}.json"
            saved = json.loads(path.read_text())
            path.write_text(
                json.dumps({**saved, "sha256": sha_of(data), "findings": TOO_SMALL})
            )
    return [folder / f"after-{width}.png" for width in WIDTHS]


def test_a_class_swap_on_old_pages_goes_through_look_challenge_and_ship_ready(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    fixture, base = unchanged_ship(tmp_path, monkeypatch)
    root = fixture.root
    images = draw_pair(root, base, fixture.head)
    fake_reviewer(tmp_path, monkeypatch, len(images))
    capsys.readouterr()
    record = run_look(root, "codex", images)
    shown = capsys.readouterr().out
    assert record["outcome"] == "clean"
    assert [item["read"] for item in look.listed_images(record)] == [True] * 3
    for image in images:
        assert f"{image.name} has measure findings that are old" in shown
    point = git(root, "merge-base", "HEAD", "origin/main")
    challenge.save(root, (fixture.head, point), "codex", ("clean", REVIEW), closing=[])
    code, text = asked(root, monkeypatch, capsys)
    assert code == 0 and "look" not in text.lower()
    ready(root, fixture)
