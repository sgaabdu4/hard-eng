"""One failure of the vulnerabilities gate names every package that cannot pass and the fixed releases of the report."""

import json
import urllib.error
from collections import Counter
from collections.abc import Callable
from email.message import Message
from itertools import permutations
from pathlib import Path
from types import ModuleType

import debt
import freshness
import pytest
import reports
from gate_config import Gate, Group
from test_osv_unfixed import (
    BOUNDED,
    FIXED,
    ID,
    Events,
    Item,
    affected,
    package_item,
    report_of,
    run_gate,
)

GATE: Gate = {"name": "vulnerabilities", "command": ["osv-scanner"]}
OPEN: Events = [{"introduced": "0"}]
HEAD = "OSV reports vulnerable packages: "
OTHER = "GHSA-dddd-eeee-ffff"


def notice(name: str, key: str, events: Events, kind: str = "SEMVER") -> Item:
    entry = affected(events, "npm", name)
    entry["ranges"] = [{"type": kind, "events": events}]
    return {"id": key, "affected": [entry]}


def package(name: str, *notices: Item) -> Item:
    item = package_item(OPEN, "1.0.0", name=name)
    item["vulnerabilities"] = list(notices)
    item["groups"] = [{"ids": [found["id"]]} for found in notices]
    return item


def fixed_at(*releases: str) -> Events:
    return [
        event
        for release in releases
        for event in ({"introduced": "0"}, {"fixed": release})
    ]


THREE = [
    package("alpha", notice("alpha", "GHSA-1", fixed_at("1.0.1", "2.0.3"))),
    package(
        "beta",
        notice("beta", "GHSA-2", fixed_at("1.4.0")),
        notice("beta", "GHSA-3", fixed_at("1.4.0", "1.5.0")),
    ),
    package("gamma", notice("gamma", "GHSA-4", fixed_at("3.0.0"))),
]
THREE_TEXT = (
    f"{HEAD}3 cannot pass this gate: alpha@1.0.0, beta@1.0.0, gamma@1.0.0\n"
    "  alpha@1.0.0: GHSA-1; a fixed release exists; the report names 1.0.1, 2.0.3\n"
    "  beta@1.0.0: GHSA-2, GHSA-3; a fixed release exists; the report names 1.4.0, 1.5.0\n"
    "  gamma@1.0.0: GHSA-4; a fixed release exists; the report names 3.0.0\n"
)


class Asked:
    """A registry that holds a newer release only for the package `unproven`, does not answer for `unanswered`, and keeps each address it was asked."""

    def __init__(self) -> None:
        self.urls: list[str] = []

    def __call__(self, url: str) -> object:
        self.urls.append(url)
        if url.endswith("/unanswered"):
            raise urllib.error.URLError("timed out")
        newer = ["2.0.0"] if url.endswith("/unproven") else []
        return {"versions": dict.fromkeys(["1.0.0", *newer], "")}


@pytest.fixture
def registry(monkeypatch: pytest.MonkeyPatch) -> Asked:
    asked = Asked()
    monkeypatch.setattr(freshness, "fetch_json", asked)
    return asked


def scanned(
    path: Path, capsys: pytest.CaptureFixture[str], code: int = 1
) -> tuple[bool, str]:
    """Whether the gate passes this report, and what it prints or raises."""
    try:
        passed = reports.scanner_result(code, "osv", GATE, path, [], path.parent, 1.0)
    except ValueError as error:
        return False, f"{capsys.readouterr().out}{error}\n"
    return passed or code == 0, capsys.readouterr().out


@pytest.mark.parametrize("code", [0, 1], ids=["no-reader", "unfixed-reader"])
def test_one_failure_names_every_package_and_the_first_line_gives_the_count(
    tmp_path: Path, registry: Asked, capsys: pytest.CaptureFixture[str], code: int
) -> None:
    assert scanned(report_of(tmp_path, *THREE), capsys, code) == (False, THREE_TEXT)


def test_the_same_package_in_two_lockfiles_counts_one_time(
    tmp_path: Path, registry: Asked, capsys: pytest.CaptureFixture[str]
) -> None:
    path = report_of(tmp_path, *THREE, *THREE)
    assert scanned(path, capsys) == (False, THREE_TEXT)


def test_a_package_line_gives_the_fixed_releases_of_the_report(
    tmp_path: Path, registry: Asked, capsys: pytest.CaptureFixture[str]
) -> None:
    item = package(
        "alpha",
        notice("alpha", "GHSA-1", fixed_at("1.0.1")),
        notice("alpha", OTHER, BOUNDED),
    )
    assert scanned(report_of(tmp_path, item), capsys)[1] == (
        f"{HEAD}alpha@1.0.0: GHSA-1, {OTHER}; a fixed release exists; "
        f"the report names 1.0.1; none read for {OTHER}\n"
    )


@pytest.mark.parametrize(
    "found",
    [
        {"id": ID},
        {"id": ID, "affected": 7},
        {"id": ID, "affected": [7]},
        {"id": ID, "affected": [{"package": None, "ranges": 7}]},
        {"id": ID, "affected": [{**affected(FIXED, "npm", "alpha"), "ranges": 7}]},
        {
            "id": ID,
            "affected": [
                {**affected(FIXED, "npm", "alpha"), "ranges": [{"events": [7]}]}
            ],
        },
        notice("alpha", ID, [{"fixed": ""}]),
        notice("alpha", ID, fixed_at("0a1b2c3"), kind="GIT"),
        {"id": ID, "affected": [affected(FIXED, "npm", "other")]},
        {"id": ID, "affected": [affected(FIXED, "PyPI", "alpha")]},
    ],
    ids=[
        "no-affected",
        "affected-number",
        "affected-item-number",
        "no-package",
        "ranges-number",
        "event-number",
        "empty-release",
        "commit",
        "other-package",
        "other-ecosystem",
    ],
)
def test_only_readable_releases_of_the_same_package_are_named(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], found: Item
) -> None:
    path = report_of(tmp_path, package("alpha", found))
    assert scanned(path, capsys, 0) == (False, f"{HEAD}alpha@1.0.0: {ID}\n")


RECORDS: dict[str, Item] = {
    "fixable": package("fixable", notice("fixable", "GHSA-1", FIXED)),
    "unfixed": package("unfixed", notice("unfixed", "GHSA-2", OPEN)),
    "unproven": package("unproven", notice("unproven", "GHSA-3", OPEN)),
    "malformed": {"package": "malformed"},
    "malicious": package("malicious", notice("malicious", "MAL-4", OPEN)),
    "unanswered": package("unanswered", notice("unanswered", "GHSA-5", OPEN)),
    "clean": {"package": {"name": "clean", "version": "1.0.0", "ecosystem": "npm"}},
}
REFUSED = {
    0: {"fixable", "unfixed", "unproven", "malicious", "unanswered"},
    1: {"fixable", "unproven", "malicious", "unanswered"},
}
ORDERS = [order for size in range(1, 5) for order in permutations(RECORDS, size)]


@pytest.mark.parametrize("code", [0, 1], ids=["no-reader", "unfixed-reader"])
def test_each_order_of_records_has_the_verdict_of_the_rule(
    tmp_path: Path, registry: Asked, capsys: pytest.CaptureFixture[str], code: int
) -> None:
    """Exit 0 passes only clean records; exit 1 passes only with an unfixed package and nothing refused."""
    wrong = []
    for order in ORDERS:
        held = set(order)
        passes = not held & (REFUSED[code] | {"malformed"})
        if code == 1:
            passes = passes and "unfixed" in held
        path = report_of(tmp_path, *(RECORDS[name] for name in order))
        if scanned(path, capsys, code)[0] != passes:
            wrong.append(order)
    assert wrong == []


@pytest.mark.parametrize("code", [0, 1], ids=["no-reader", "unfixed-reader"])
def test_each_order_of_records_names_every_package_that_cannot_pass(
    tmp_path: Path, registry: Asked, capsys: pytest.CaptureFixture[str], code: int
) -> None:
    wrong = []
    for order in ORDERS:
        read = order[: order.index("malformed")] if "malformed" in order else order
        path = report_of(tmp_path, *(RECORDS[name] for name in order))
        printed = scanned(path, capsys, code)[1]
        lines = [
            line for line in printed.splitlines() if "no fixed release" not in line
        ]
        named = {name for name in RECORDS if f"{name}@1.0.0: " in "\n".join(lines)}
        silent = read[read.index("unanswered") :] if "unanswered" in read else ()
        if named != set(read) & REFUSED[code] | set(silent) & {"unfixed"}:
            wrong.append(order)
    assert wrong == []


def test_an_unfixed_package_after_a_fixable_one_gets_its_line(
    tmp_path: Path, registry: Asked, capsys: pytest.CaptureFixture[str]
) -> None:
    path = report_of(tmp_path, RECORDS["fixable"], RECORDS["unfixed"])
    assert scanned(path, capsys) == (
        False,
        (
            "OSV: unfixed@1.0.0 GHSA-2: no fixed release exists yet, so this passes; "
            "it will fail as soon as a fixed release exists\n"
            f"{HEAD}fixable@1.0.0: GHSA-1; a fixed release exists; the report names 4.0.8\n"
        ),
    )


@pytest.mark.parametrize(
    ("bad", "error"),
    [
        (RECORDS["malformed"], "OSV report is incomplete or malformed"),
        ({"package": {"version": "1"}}, "OSV report lists a package with no name"),
    ],
    ids=["wrong-type", "no-name"],
)
def test_a_record_that_cannot_be_read_keeps_the_packages_before_it(
    tmp_path: Path,
    registry: Asked,
    capsys: pytest.CaptureFixture[str],
    bad: Item,
    error: str,
) -> None:
    passed, printed = scanned(report_of(tmp_path, *THREE[:2], bad, THREE[2]), capsys)
    assert not passed
    assert printed.startswith(
        f"{HEAD}at least 2 cannot pass this gate: alpha@1.0.0, beta@1.0.0\n"
        + "".join(THREE_TEXT.splitlines(keepends=True)[1:3])
        + "  Hard Eng cannot read the next record, so more packages can fail: "
        + error
    )


def test_the_debt_entries_hold_only_the_findings_of_the_report(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    debt.OUTPUTS.clear()
    monkeypatch.setattr(runner, "ROOT", tmp_path)

    def three(folder: Path, *_items: Item) -> Path:
        return report_of(folder, *THREE)

    monkeypatch.setattr("test_osv_unfixed.report_of", three)
    assert run_gate(runner, tmp_path, monkeypatch, 1, THREE[0])
    gate: Gate = {**GATE, "report": {"type": "osv", "path": "coverage/osv.json"}}
    group: Group = {"path": ".", "language": "javascript", "sources": [], "checks": []}
    remembered = debt.OUTPUTS["./vulnerabilities"]
    assert debt.fingerprints(tmp_path, group, gate, remembered) == Counter(
        ["alpha 1.0.0 GHSA-1", "beta 1.0.0 GHSA-2,GHSA-3", "gamma 1.0.0 GHSA-4"]
    )


@pytest.mark.parametrize(
    ("item", "text"),
    [
        (
            package("alpha", notice("alpha", ID, FIXED)),
            f"{ID}; a fixed release exists; the report names 4.0.8",
        ),
        (
            package("alpha", notice("alpha", ID, fixed_at("0a1b2c3"), kind="GIT")),
            f"{ID} (not proven unfixable: {ID}: it has a fixed event)",
        ),
        (
            package(
                "alpha", notice("alpha", "MAL-4", OPEN), notice("alpha", ID, FIXED)
            ),
            (
                f"MAL-4, {ID} (not proven unfixable: MAL-4: it is a malicious package record, "
                "which has no fix by design); a fixed release exists; the report names 4.0.8; "
                "none read for MAL-4"
            ),
        ),
        (
            package(
                "alpha", notice("alpha", ID, [{"introduced": "0"}, {"limit": "5"}])
            ),
            f"{ID} (not proven unfixable: {ID}: it has an event that Hard Eng cannot read)",
        ),
        (
            package("unproven", notice("unproven", ID, OPEN)),
            (
                f"{ID} (not proven unfixable: the release 2.0.0 is above the affected range "
                "or, for a range with no end, the installed version)"
            ),
        ),
    ],
    ids=["fixed", "commit-only", "malicious-and-fixed", "unreadable", "newer-release"],
)
def test_the_reason_stays_unless_a_named_release_says_more(
    tmp_path: Path,
    registry: Asked,
    capsys: pytest.CaptureFixture[str],
    item: Item,
    text: str,
) -> None:
    printed = scanned(report_of(tmp_path, item), capsys)[1]
    assert printed.split("@1.0.0: ", 1)[1] == f"{text}\n"


@pytest.mark.parametrize("count", [3, 30])
def test_only_a_package_with_no_fixed_event_asks_the_registry(
    tmp_path: Path, registry: Asked, capsys: pytest.CaptureFixture[str], count: int
) -> None:
    fixable = [package(f"f{n}", notice(f"f{n}", "GHSA-1", FIXED)) for n in range(count)]
    unfixed = [package(f"u{n}", notice(f"u{n}", "GHSA-2", OPEN)) for n in range(count)]
    assert not scanned(report_of(tmp_path, *fixable), capsys)[0]
    assert registry.urls == []
    assert not scanned(report_of(tmp_path, *fixable, *unfixed), capsys)[0]
    assert len(registry.urls) == count


NOT_ASKED = (
    " (not proven unfixable: the registry was not asked for this package, "
    "because it did not answer for an earlier one)"
)


def registry_of(
    monkeypatch: pytest.MonkeyPatch, answer: Callable[[str], object]
) -> list[str]:
    """Each address that the gate asks this registry for."""
    urls: list[str] = []

    def fetch(url: str) -> object:
        urls.append(url)
        return answer(url)

    monkeypatch.setattr(freshness, "fetch_json", fetch)
    return urls


def saying(body: object) -> Callable[[str], object]:
    def answer(_url: str) -> object:
        return body

    return answer


def raising(error: Exception) -> Callable[[str], object]:
    def answer(_url: str) -> object:
        raise error

    return answer


OPEN_THREE = [
    package(name, notice(name, "GHSA-1", OPEN)) for name in ("alpha", "beta", "gamma")
]


@pytest.mark.parametrize(
    "error",
    [
        urllib.error.URLError("no route to host"),
        TimeoutError("timed out"),
        ConnectionResetError("reset by peer"),
    ],
    ids=["network-error", "time-limit", "connection-reset"],
)
def test_a_registry_that_does_not_answer_is_asked_one_time(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    error: Exception,
) -> None:
    urls = registry_of(monkeypatch, raising(error))
    path = report_of(tmp_path, *OPEN_THREE, RECORDS["fixable"])
    assert scanned(path, capsys) == (
        False,
        (
            f"{HEAD}4 cannot pass this gate: alpha@1.0.0, beta@1.0.0, gamma@1.0.0, fixable@1.0.0\n"
            f"  alpha@1.0.0: GHSA-1 (not proven unfixable: the registry could not be read: {error})\n"
            f"  beta@1.0.0: GHSA-1{NOT_ASKED}\n"
            f"  gamma@1.0.0: GHSA-1{NOT_ASKED}\n"
            "  fixable@1.0.0: GHSA-1; a fixed release exists; the report names 4.0.8\n"
        ),
    )
    assert len(urls) == 1


@pytest.mark.parametrize(
    "answer",
    [
        saying({"versions": {"1.0.0": "", "2.0.0": ""}}),
        saying({"error": "Not found"}),
        raising(urllib.error.HTTPError("https://r", 404, "Not Found", Message(), None)),
        raising(json.JSONDecodeError("bad", "{", 1)),
    ],
    ids=["newer-release", "unknown-body", "http-404", "bad-json"],
)
def test_a_registry_that_answers_is_asked_for_each_package(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    answer: Callable[[str], object],
) -> None:
    urls = registry_of(monkeypatch, answer)
    passed, printed = scanned(report_of(tmp_path, *OPEN_THREE), capsys)
    assert not passed
    assert NOT_ASKED not in printed
    assert len(urls) == 3


def test_another_registry_is_still_asked(
    tmp_path: Path, registry: Asked, capsys: pytest.CaptureFixture[str]
) -> None:
    other = package_item(OPEN, "1.0.0", "PyPI", "other")
    path = report_of(tmp_path, RECORDS["unanswered"], RECORDS["unfixed"], other)
    assert not scanned(path, capsys)[0]
    assert [url.split("/")[2] for url in registry.urls] == [
        "registry.npmjs.org",
        "pypi.org",
    ]
