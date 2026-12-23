"""Keep the whole-project scan at one token scan for each file text, however many rules read it."""

import re
import tokenize
from collections import Counter
from collections.abc import Callable, Iterator
from pathlib import Path

import pytest
import source_scan
from comments import validate_suppressions
from conftest import commit, init
from scan_project import write_project
from whole_project import whole_kinds


@pytest.fixture
def scanned(monkeypatch: pytest.MonkeyPatch) -> Counter[tuple[object, ...]]:
    """How often each literal of each text, and each Python text, went through a scanner."""
    counts: Counter[tuple[object, ...]] = Counter()
    step, tokens = source_scan.code_step, tokenize.generate_tokens

    def counted_step(
        text: str,
        index: int,
        suffix: str,
        depths: list[int],
        found: list[tuple[int, int]] | None = None,
    ) -> int | None:
        counts[text, index, suffix] += 1
        return step(text, index, suffix, depths, found)

    def counted_tokens(readline: Callable[[], str]) -> Iterator[tokenize.TokenInfo]:
        lines: list[str] = []

        def reading() -> str:
            lines.append(readline())
            return lines[-1]

        try:
            yield from tokens(reading)
        finally:
            counts["".join(lines), "python"] += 1

    monkeypatch.setattr(source_scan, "code_step", counted_step)
    monkeypatch.setattr(tokenize, "generate_tokens", counted_tokens)
    return counts


@pytest.mark.parametrize("files", [10, 60])
def test_each_text_is_scanned_one_time(
    files: int, tmp_path: Path, scanned: Counter[tuple[object, ...]]
) -> None:
    write_project(tmp_path, files, files // 2)
    whole_kinds(tmp_path)
    assert len(scanned) >= files
    assert max(scanned.values()) == 1


def test_the_full_check_prints_the_time_of_each_rule(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = tmp_path / "web"
    init(root)
    write_project(root, 10, 5)
    commit(root, "base")
    with pytest.raises(ValueError, match="HE-UI-SOURCE"):
        validate_suppressions(root, "HEAD", full=True)
    line = capsys.readouterr().out.strip()
    shown = re.fullmatch(r"Whole-project rules; elapsed (\d+\.\d{3})s: (.+)", line)
    assert shown is not None
    times = dict(re.findall(r"([^,]+?) (\d+\.\d{3})s(?:, |$)", shown[2]))
    assert {"HE-UI-SOURCE", "HE-COMMENT-LINES", "HE-NO-SWITCH-OFF"} <= times.keys()
    assert {"HE-ENV-CONFIG", "Workflow and E2E rules", "Test clock rules"} <= set(times)
    seconds = [float(value) for value in times.values()]
    assert seconds == sorted(seconds, reverse=True)
    assert abs(sum(seconds) - float(shown[1])) < 0.05


def test_a_full_store_changes_no_finding_and_keeps_nothing_after_the_scan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write_project(tmp_path, 10, 5)
    found = whole_kinds(tmp_path)
    assert any(hits for _, hits in found)
    monkeypatch.setattr(source_scan, "KEPT_CHARACTERS", 2_000)
    assert whole_kinds(tmp_path) == found
    assert not source_scan.KEPT


def test_the_store_holds_no_more_text_than_its_limit(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr(source_scan, "KEPT_CHARACTERS", 10)
    with source_scan.keeping_scans():
        made = [source_scan.once("size", "x" * size, lambda: 1) for size in (6, 7, 3)]
        assert made == [1, 1, 1]
        assert sum(len(text) for _, text in source_scan.KEPT) == 9
    assert not source_scan.KEPT
