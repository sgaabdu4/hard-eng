"""A change that draws the same pixels as its base is not failed on the findings that its base already had, and the records of a tree that a history rewrite kept carry to the new commit."""

from itertools import product
from pathlib import Path
from typing import NamedTuple

import pytest
import ui_unchanged
from conftest import SOURCE, git
from test_capture_freshness import change, ui_repo, write_capture
from test_look_fail_fast import EXTRA_AXE, NEW_FINDINGS, OLD_AXE, SWAPPED_AXE
from test_ui_quality import UNCHANGED_UX

CHECKS = SOURCE / ".agents/skills/he-ship/references/checks.md"
TOO_SMALL: list[dict[str, object]] = [{"rule": "text-size", "at": "DD-48230"}]


def same(width: int) -> bytes:
    return f"same-{width}".encode()


def swapped(tmp_path: Path, found: list[dict[str, object]]) -> tuple[Path, str, str]:
    """A repository whose Before is captured at the base and whose After is captured after a UI file changed, both with these findings and equal bytes."""
    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    write_capture(root, "before", found, image=same)
    change(root, {"src/App.tsx": "export const App = () => <p>Same</p>;\n"})
    write_capture(root, "after", found, image=same)
    return root, base, git(root, "rev-parse", "HEAD")


def test_an_unchanged_pair_with_the_old_findings_of_its_base_is_accepted(
    tmp_path: Path,
) -> None:
    root, base, head = swapped(tmp_path, TOO_SMALL)
    assert ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base) is None


@pytest.mark.parametrize("new", NEW_FINDINGS)
def test_an_unchanged_pair_whose_after_has_a_finding_that_its_before_did_not_record_is_refused(
    tmp_path: Path, new: dict[str, object]
) -> None:
    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    write_capture(root, "before", TOO_SMALL, image=same)
    change(root, {"src/App.tsx": "export const App = () => <p>Same</p>;\n"})
    write_capture(root, "after", [*TOO_SMALL, new], image=same)
    head = git(root, "rev-parse", "HEAD")
    problem = ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base)
    assert problem is not None and "did not record" in problem


def axe_pair(tmp_path: Path, after: list[dict[str, object]]) -> str | None:
    """The problem of an unchanged pair whose Before records the old axe finding and whose After records these."""
    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    write_capture(root, "before", [OLD_AXE], image=same)
    change(root, {"src/App.tsx": "export const App = () => <p>Same</p>;\n"})
    write_capture(root, "after", after, image=same)
    head = git(root, "rev-parse", "HEAD")
    return ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base)


def test_an_unchanged_pair_keeps_an_axe_finding_old_after_a_class_swap(
    tmp_path: Path,
) -> None:
    assert axe_pair(tmp_path, [SWAPPED_AXE]) is None


@pytest.mark.parametrize("found", EXTRA_AXE)
def test_an_unchanged_pair_refuses_a_second_element_with_the_same_axe_check(
    tmp_path: Path, found: list[dict[str, object]]
) -> None:
    problem = axe_pair(tmp_path, found)
    assert problem is not None and "did not record" in problem


def test_an_unchanged_pair_whose_before_is_not_a_clean_capture_is_refused(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    write_capture(root, "before", TOO_SMALL, image=same, dirty=True)
    change(root, {"src/App.tsx": "export const App = () => <p>Same</p>;\n"})
    write_capture(root, "after", TOO_SMALL, image=same)
    head = git(root, "rev-parse", "HEAD")
    problem = ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base)
    assert problem is not None and "uncommitted changes" in problem


def test_an_unchanged_pair_whose_bytes_differ_is_refused_whatever_its_findings(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    write_capture(root, "before", TOO_SMALL, image=same)
    change(root, {"src/App.tsx": "export const App = () => <p>Other</p>;\n"})
    write_capture(
        root, "after", TOO_SMALL, image=lambda width: f"other-{width}".encode()
    )
    head = git(root, "rev-parse", "HEAD")
    problem = ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base)
    assert problem is not None and "differs" in problem


def test_ship_ready_accepts_the_unchanged_line_when_the_pair_has_old_findings(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import json

    from test_ui_quality import ready, unchanged_ship, write_pair

    fixture, base = unchanged_ship(tmp_path, monkeypatch)
    write_pair(fixture.root, base, fixture.head)
    for path in (fixture.root / ".hard-eng/browser").glob("*.json"):
        saved = json.loads(path.read_text())
        path.write_text(json.dumps({**saved, "findings": TOO_SMALL}))
    ready(fixture.root, fixture)


def draw(
    root: Path, name: str, spacing: tuple[int, int], found: list[dict[str, object]]
) -> list[str]:
    """Give the captured page `name` these part lengths and findings; the digests of its records."""
    import json

    from test_ui_drift import two_parts

    paths = sorted((root / ".hard-eng/browser").glob(f"{name}-*.json"))
    saved = [
        json.loads(path.read_text())
        | {"measured": {"parts": two_parts(*spacing, "/account")}, "findings": found}
        for path in paths
    ]
    for path, data in zip(paths, saved, strict=True):
        path.write_text(json.dumps(data))
    return [str(data["sha256"]) for data in saved]


def test_old_pages_leave_the_drift_check_to_the_pages_that_the_change_drew(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_records
    from test_local_ui_proof import clear_ci, web_change_repo, write_clean_browser

    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design="# Design\n\n## Overview\nNavy.\n")
    digests: dict[str, list[str]] = {}
    clean: list[dict[str, object]] = []
    for name, spacing, found in (
        ("a", (20, 20), TOO_SMALL),
        ("b", (12, 4), clean),
        ("c", (16, 12), clean),
    ):
        write_clean_browser(root, name=name, route="/account")
        digests[name] = draw(root, name, spacing, found)
    head = git(root, "rev-parse", "HEAD").strip()
    every = [digest for found in digests.values() for digest in found]
    old = set(digests["a"])
    verdict, text = look_records.measure_verdict(root, head, every, old, old)
    assert verdict == "Fail"
    assert "b-" in text and "c-" in text and "a-" not in text


def test_a_rebase_onto_a_base_with_only_neutral_changes_keeps_both_captures(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    old_base = git(root, "rev-parse", "HEAD")
    write_capture(root, "before", image=lambda width: f"same-{width}".encode())
    topic = change(root, {"tests/test_app.py": "def test_c() -> None: ...\n"})
    write_capture(root, "after", image=lambda width: f"same-{width}".encode())
    git(root, "switch", "-q", "-c", "rebased", old_base)
    base = change(root, {"PLAN.md": "# moved base\n"})
    git(root, "cherry-pick", topic)
    head = git(root, "rev-parse", "HEAD")
    assert head != topic
    assert ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base) is None


def test_delete_at_the_update_does_not_displace_edit_at_the_base(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ui_measure
    from test_base_capture_counts import SCREEN, save, update
    from test_look import look_project, make_images
    from test_look_ends import branch_off, not_counted
    from test_look_old_measured import LEFT, NOT_CENTRED, OLD, read_item

    root = look_project(tmp_path, monkeypatch)
    branch_off(root)
    images = make_images(root, 1)
    edit = images[0].with_name("edit.png")
    delete = images[0].with_name("delete.png")
    edit.write_bytes(images[0].read_bytes())
    delete.write_bytes(edit.read_bytes() + b"delete")

    def measure(image: Path, target: str) -> None:
        ui_measure.write_record(
            root,
            image,
            390,
            [],
            "/orders",
            measured=LEFT,
            steps=["click"],
            step_targets=[target],
            image_height=900,
            viewport_height=900,
        )

    measure(edit, "e" * 64)
    update(root)
    measure(delete, "d" * 64)
    save(root, SCREEN)
    measure(images[0], "e" * 64)
    judgement = "image-1.png: the Edit dialog is cramped [judgement]"
    record = read_item(tmp_path, root, images, f"{judgement}; {NOT_CENTRED}")
    assert record["outcome"] == "clean"
    assert [item["reason"] for item in not_counted(record)] == [
        "picture not touched by this change",
        OLD,
    ]


class DialogCapture(NamedTuple):
    place: str
    same_route: bool
    same_steps: bool
    same_target: bool
    same_bytes: bool
    clean: bool

    def record(self, name: str, commit: str) -> dict[str, object]:
        return {
            "image": name,
            "commit": commit,
            "dirty": not self.clean,
            "route": "/orders" if self.same_route else "/other",
            "width": 390,
            "viewport_height": 900,
            "steps": ["click" if self.same_steps else "find click"],
            "step_targets": [("e" if self.same_target else "d") * 64],
            "sha256": ("a" if self.same_bytes else "b") * 64,
            "measured": {"source": name},
            "findings": [],
        }


def expected_pictures(pair: dict[str, DialogCapture], *, measured: bool) -> set[str]:
    for place in ("later-update", "update", "base"):
        eligible = set()
        for name, capture in pair.items():
            if not capture.clean or capture.place != place:
                continue
            screen = capture.same_route and capture.same_steps and capture.same_target
            picture = capture.same_bytes and (place == "base" or capture.same_route)
            if screen or (picture and not measured):
                eligible.add(name)
        if eligible:
            return {name for name in eligible if pair[name].same_bytes}
    return set()


def test_picture_identity_before_ranking_base_captures(tmp_path: Path) -> None:
    from look_ends import ends_of
    from look_pictures import Pictures
    from project_files import keeping
    from test_base_capture_counts import DEBT, SCREEN, head_of, save, update

    root = ui_repo(tmp_path)
    base = head_of(root)
    commits = {
        "base": base,
        "update": update(root),
        "later-update": save(root, {DEBT: "{}\n"}),
        "branch": save(root, SCREEN),
    }
    head = save(root, {"src/Orders.tsx": "export const Orders = () => null\n"})
    own = DialogCapture("head", True, True, True, True, True).record("head.png", head)
    pictures: list[tuple[str, str, str]] = [("frame", "head.png", "a" * 64)]
    cases = [
        DialogCapture(place, *flags)
        for place in commits
        for flags in product((False, True), repeat=5)
    ]
    differences = []
    checked = 0
    with keeping("records", "run", "references"):
        for first, second, reverse in product(cases, cases, (False, True)):
            pair = {"one.png": first, "two.png": second}
            records = [c.record(name, commits[c.place]) for name, c in pair.items()]
            if reverse:
                records.reverse()
            ends = ends_of(
                root, head, pictures, [], Pictures([*records, own]), base, set(), {}
            )
            untouched = bool(expected_pictures(pair, measured=False))
            sources = expected_pictures(pair, measured=True) if untouched else set()
            found = {m["source"] for m in ends.measured.get("frame", ())[1:]}
            actual = ("frame" in ends.untouched, found)
            if actual != (untouched, sources):
                differences.append((pair, reverse, (untouched, sources), actual))
            checked += 1
    print(f"{checked:,} capture pairs, {len(differences):,} differences")
    assert checked == 32_768
    assert not differences, (len(differences), differences[:2])


def test_the_rule_text_names_the_old_measured_item_rule() -> None:
    assert (
        "A `[judgement]` item on an image that the change did not touch "
        "(a capture from a clean checkout at or before the branch point has the "
        "same bytes) does not count. Nor does an [old measured item]"
        "(look.md#old-measured-items) on it. The image's browser findings are old "
        "when that same-bytes capture has each of them too, as `look` matches them: "
        "they fail nothing in `look` or an `N/A — unchanged:` line."
    ) in CHECKS.read_text()
    rule = CHECKS.with_name("look.md").read_text()
    conditions = (
        "An old measured item does not count.",
        "`look` lists it under `not counted`.",
        "Leave it: it needs no fix, no dispute and no debt record.",
        "An item is old when all of these hold:",
        "Its kind is measured (every kind but `[judgement]`), other than `[colour]`.",
        "Its image is untouched (checks.md defines this).",
        (
            "The capture of its bytes that counts at the head (the head capture) "
            "and a clean capture of the same bytes at or before the branch point "
            "(the base capture) show the same route and state at the same viewport size."
        ),
        "The base capture nearest to the branch point decides.",
        "When several are equally near, all must agree on the required facts.",
        (
            "The head and base captures hold the same facts for the item's element "
            "and, for a `[weight]` or `[line]` item, for each element its note names."
        ),
        "A fact missing on either side makes the item count.",
        (
            "If a measured item counts on an untouched image or one with no base "
            "capture and neither design file changed, take one new clean capture of "
            "the same route, state and viewport size at the branch point. Use the old "
            "base capture's file name when one exists, never the head image's name, "
            "and check that it has the head image's bytes (`sha256` in the two "
            "`.hard-eng/browser` records; command in "
            "[checks.md](checks.md#ui-evidence-in-the-pr)). Then commit a change "
            "that keeps the head capture current, run `look` again and fix the item "
            "if it still counts."
        ),
        "`DESIGN.md` and `UI-LIBRARY.md` have the same content as at the branch point.",
        (
            "This also holds for a measured item whose verdict code wrote "
            "(`— code:`), and for a measured Fail of an earlier read."
        ),
        "Browser findings follow the rule in checks.md.",
        "Every other measured item counts in every read.",
        "You may change the image or either design file.",
        "Then fix each item that now counts.",
    )
    assert [condition for condition in conditions if condition not in rule] == []
