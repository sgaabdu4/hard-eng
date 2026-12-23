"""A CI check of an installed project prints a notice, never a failure, for each action pin in the project's own workflow files that trails its newest release."""

import sys
from collections.abc import Callable
from datetime import UTC, datetime, timedelta
from http.client import IncompleteRead
from pathlib import Path

import pytest
import tool_pins
from freshness import validate_freshness
from gate_config import SOURCE_FILE, Gate, JsonObject
from project_files import KEPT, keeping

NOW = datetime(2026, 12, 5, 12, 0, tzinfo=UTC)
CURRENT, PATCH, MAJOR = "7.1.1", "7.1.2", "8.0.0"
SHA = "a" * 40
OWN = ".github/workflows/deploy.yml"
RELEASES = "https://api.github.com/repos/owner/tool/releases?per_page=30"
GATE: Gate = {
    "name": "source-freshness",
    "role": "freshness",
    "command": ["git", "ls-files", "--stage"],
    "report": {"type": "freshness", "path": "coverage/sources.txt", "stdout": True},
}
PASSED = "Every direct dependency is on its newest release dated at or before 2026-12-03 00:00 UTC (the two-day cutoff counted from the start of the UTC day)\n"


def uses(version: str = CURRENT, reference: str = SHA) -> str:
    return f"      - uses: owner/tool@{reference} # v{version}\n"


def notice(*moves: str) -> str:
    return (
        f"::notice title=Action pins behind::{'; '.join(moves)}. Each target is the newest stable "
        "release that is at least 2 days old. Move the commit and the version comment of each "
        "pin. This notice fails no check.\n"
    )


def installed(root: Path, files: dict[str, str]) -> Path:
    for name, text in {SOURCE_FILE: "{}\n", "listing.txt": "", **files}.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    return root


def releases(ages: dict[str, float], asked: list[str]) -> Callable[[str], object]:
    def fetch(url: str) -> object:
        asked.append(url)
        assert url == RELEASES
        if not ages:
            raise OSError("no network")
        return [
            {
                "tag_name": f"v{version}",
                "published_at": (NOW - timedelta(days=age)).isoformat(),
                "draft": False,
                "prerelease": False,
            }
            for version, age in ages.items()
        ]

    return fetch


def in_actions(monkeypatch: pytest.MonkeyPatch, holds: list[JsonObject]) -> None:
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    monkeypatch.setenv("GH_TOKEN", "test-token")
    monkeypatch.setattr(tool_pins, "TOOL_HOLDS", holds)


def checked(root: Path, ages: dict[str, float], runs: int = 1) -> list[str]:
    """The addresses that the freshness gates of one check ask for."""
    asked: list[str] = []
    with keeping("references"):
        KEPT["references"][("freshness base",)] = (root, "")
        for _ in range(runs):
            validate_freshness(
                root / "listing.txt", GATE, releases(ages, asked), NOW, directory=root
            )
    return asked


PATCHED = {CURRENT: 30.0, PATCH: 3.0}
BEHIND = notice(f"owner/tool {CURRENT} → {PATCH}")


@pytest.mark.parametrize(
    ("files", "ages", "hold", "said"),
    [
        pytest.param({OWN: uses()}, {CURRENT: 30.0}, None, "", id="current"),
        pytest.param({OWN: uses()}, PATCHED, None, BEHIND, id="behind"),
        pytest.param(
            {OWN: uses(), ".github/workflows/other.yaml": uses("6.0.0")},
            {**PATCHED, MAJOR: 3.0},
            None,
            notice(f"owner/tool 6.0.0 → {MAJOR}", f"owner/tool {CURRENT} → {MAJOR}"),
            id="two-files-two-versions",
        ),
        pytest.param(
            {OWN: uses()}, {CURRENT: 30.0, PATCH: 1.0}, None, "", id="too-young"
        ),
        pytest.param(
            {OWN: uses()},
            PATCHED,
            PATCH,
            f"owner/tool: held at {CURRENT} until 2026-12-12: test\n",
            id="held",
        ),
        pytest.param({OWN: uses()}, PATCHED, MAJOR, BEHIND, id="another-release-held"),
        pytest.param(
            {OWN: uses()},
            {},
            None,
            "owner/tool: lookup failed: OSError('no network')\n",
            id="failed-lookup",
        ),
        pytest.param({OWN: uses(reference="v7")}, PATCHED, None, "", id="a-tag"),
        pytest.param({OWN: uses("7")}, PATCHED, None, "", id="a-short-comment"),
        pytest.param(
            {
                ".github/workflows/hard-eng.yml": uses(),
                ".github/workflows/pr-text.yml": uses(),
            },
            PATCHED,
            None,
            "",
            id="files-that-hard-eng-installs",
        ),
        pytest.param({}, PATCHED, None, "", id="no-workflow"),
    ],
)
def test_a_project_pin_gets_the_result_of_the_table(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    files: dict[str, str],
    ages: dict[str, float],
    hold: str | None,
    said: str,
) -> None:
    held: list[JsonObject] = [
        {
            "package": "owner/tool",
            "version": str(hold),
            "reason": "test",
            "until": "2026-12-12",
        }
    ]
    in_actions(monkeypatch, held if hold else [])
    checked(installed(tmp_path, files), ages)
    assert capsys.readouterr().out == PASSED + said


def test_the_notice_prints_its_words_and_the_check_passes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    in_actions(monkeypatch, [])
    root = installed(tmp_path, {OWN: uses()})
    (root / ".github/workflows/broken.yml").write_bytes(b"\xff\xfe" + uses().encode())
    (root / ".github/workflows/gone.yml").symlink_to("nowhere.yml")
    assert checked(root, PATCHED, runs=2) == [RELEASES]
    assert (
        capsys.readouterr().out
        == PASSED
        + (
            "::notice title=Action pins behind::owner/tool 7.1.1 → 7.1.2. "
            "Each target is the newest stable release that is at least 2 days old. "
            "Move the commit and the version comment of each pin. This notice fails no check.\n"
        )
        + PASSED
    )


def test_only_a_ci_run_of_an_installed_project_reads_action_pins(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    in_actions(monkeypatch, [])
    root = installed(tmp_path, {OWN: uses()})
    monkeypatch.delitem(sys.modules, "action_pins", raising=False)
    (root / SOURCE_FILE).unlink()
    assert checked(root, PATCHED) == []
    (root / SOURCE_FILE).write_text("{}\n")
    monkeypatch.delenv("GITHUB_ACTIONS")
    assert checked(root, PATCHED) == []
    assert "action_pins" not in sys.modules
    assert capsys.readouterr().out == PASSED * 2
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    assert checked(root, PATCHED) == [RELEASES]


@pytest.mark.parametrize(
    ("error", "said"),
    [
        (IncompleteRead(b""), "IncompleteRead(0 bytes read)"),
        (RuntimeError("no thread"), "RuntimeError('no thread')"),
    ],
)
def test_a_notice_that_stops_prints_one_line_and_the_check_passes(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    error: Exception,
    said: str,
) -> None:
    in_actions(monkeypatch, [])
    asked: list[str] = []

    def fetch(url: str) -> object:
        asked.append(url)
        raise error

    root = installed(tmp_path, {OWN: uses()})
    with keeping("references"):
        KEPT["references"][("freshness base",)] = (root, "")
        for _ in range(2):
            validate_freshness(root / "listing.txt", GATE, fetch, NOW, directory=root)
    assert asked == [RELEASES]
    line = (
        f"The action pin notice stopped: {said}. It changes no result of this check.\n"
    )
    assert capsys.readouterr().out == PASSED + line + PASSED


def test_a_bad_hold_stops_the_notice_and_not_the_check(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    in_actions(monkeypatch, [{"package": "owner/tool"}])
    assert checked(installed(tmp_path, {OWN: uses()}), PATCHED) == []
    assert capsys.readouterr().out == PASSED + (
        "The action pin notice stopped: ValueError('Each hold needs package, version, "
        "reason and until'). It changes no result of this check.\n"
    )
