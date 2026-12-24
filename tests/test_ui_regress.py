"""The local UI proof compares each changed screen's head capture with its capture at the base, and passes a cut that the approved mock shows."""

import json
from pathlib import Path
from types import ModuleType
from typing import cast

import local_ui_proof
import look
import pytest
import ui_measure
from conftest import commit, git
from test_local_ui_proof import DESIGN, clear_ci, web_change_repo
from test_look import good_answer, install_agent, look_project, run_look
from test_look_fail_fast import TOO_SMALL, assert_none_read, entries, old_pages
from test_merged_ui_route import delivered, mark_merged
from test_ui_quality import REAL_UX, WIDTHS, full_ship, ready, write_look

project = pytest.fixture(look_project)

WHOLE: dict[str, object] = {
    "window": [1280, 900],
    "items": [
        ["IMG", 0, 264, 384, 240, 160, "", ""],
        ["Save", 0, 264, 552, 88, 44, "", ""],
    ],
}
CUT: dict[str, object] = {
    "window": [1280, 900],
    "items": [
        ["IMG", 0, 264, 434, 240, 160, "Note 1", None],
        ["Save", 0, 264, 602, 88, 44, "Note 1", None],
    ],
}
MOCK_LINES = (
    "Proposed: ![Proposed](.hard-eng/browser/mock-1280.png)\n"
    'Mock approval: Autonomous — "go" (task thread)\n'
)


def captures(
    root: Path,
    name: str,
    views: dict[int, dict[str, object] | None],
    *,
    commit: str = "",
    findings: list[dict[str, object]] | None = None,
    route: str = "/account",
    steps: list[str] | None = None,
) -> bytes:
    """Write a capture set with these view facts by width; `commit` makes it a capture of that commit from a clean tree."""
    folder = root / ".hard-eng/browser"
    folder.mkdir(parents=True, exist_ok=True)
    for width, view in views.items():
        image = folder / f"{name}-{width}.png"
        image.write_bytes(f"{name}-{width}".encode())
        measured: dict[str, object] | None = {"view": view} if view else None
        path = ui_measure.write_record(
            root, image, width, findings or [], route, measured=measured, steps=steps
        )
        if commit:
            data = json.loads(path.read_text())
            data.update(commit=commit, dirty=False)
            path.write_text(json.dumps(data))
    return f"{name}-{WIDTHS[0]}".encode()


def screen(
    tmp_path: Path,
    head_views: dict[int, dict[str, object] | None],
    base_views: dict[int, dict[str, object] | None] | None,
    *,
    ux: str = REAL_UX,
) -> Path:
    """A web change whose head capture has these view facts, with a base capture of `base_views` and a clean look record of the head."""
    root = web_change_repo(tmp_path, ux=ux, design=DESIGN)
    head = git(root, "rev-parse", "HEAD").strip()
    if base_views is not None:
        base = git(root, "rev-parse", "origin/main").strip()
        captures(root, "after-base", base_views, commit=base)
    after = captures(root, "after", head_views)
    write_look(root, head, after, design_doc=look.design_hash(root))
    return root


def every(view: dict[str, object] | None) -> dict[int, dict[str, object] | None]:
    return dict.fromkeys(WIDTHS, view)


def problem(root: Path) -> str:
    return local_ui_proof.local_ui_proof_problem(root, "origin/main") or ""


def test_a_worse_head_fails_the_local_ui_proof(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, {**every(WHOLE), 1280: CUT}, every(WHOLE))
    found = problem(root)
    assert (
        'IMG at 1280 px in a 1280 x 900 window: whole at the base (box 264, 384, 240 x 160) and cut by the box "Note 1" at the head (box 264, 434, 240 x 160)'
        in found
    )
    assert "Save at 1280 px" in found and " 390 px" not in found


def test_a_head_with_no_base_capture_is_refused_with_the_base_steps(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    base = git(root, "rev-parse", "origin/main").strip()
    found = problem(root)
    assert (
        f"no capture of /account at {WIDTHS[0]} px taken at the base {base[:12]}"
        in found
    )
    assert "--name after-base" in found and "same data" in found


def test_a_base_capture_without_view_facts_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), every(None))
    assert "has no view facts" in problem(root)


def test_a_base_capture_with_an_older_cover_rule_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every({**WHOLE, "coverRule": 1}), every(WHOLE))
    message = problem(root)
    assert "different cover rule" in message
    assert "Update Hard Eng on the target branch" in message


def test_a_new_screen_needs_no_base_capture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    ux = REAL_UX.replace("Surface: Existing — ", "Surface: New — ")
    root = screen(tmp_path, every(WHOLE), None, ux=ux)
    assert problem(root) == ""


def test_a_mock_surface_of_an_existing_route_still_needs_a_base_capture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    ux = REAL_UX.replace("Surface: Existing — ", "Surface: Mock — ")
    root = screen(tmp_path, every(WHOLE), None, ux=ux)
    assert "taken at the base" in problem(root)


def mock_screen(
    tmp_path: Path, head_views: dict[int, dict[str, object] | None]
) -> Path:
    ux = REAL_UX.replace(
        "Proposed: ![Proposed](https://example.test/account-proposed.png)\n", MOCK_LINES
    )
    root = screen(tmp_path, head_views, every(WHOLE), ux=ux)
    captures(root, "mock", {1280: CUT})
    return root


def test_a_cut_that_the_approved_mock_shows_passes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = mock_screen(tmp_path, {**every(WHOLE), 1280: CUT})
    assert problem(root) == ""


def test_a_cut_at_a_width_the_mock_does_not_cover_fails(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = mock_screen(tmp_path, {**every(WHOLE), 390: CUT, 1280: CUT})
    found = problem(root)
    assert f"IMG at {WIDTHS[0]} px" in found and "IMG at 1280 px" not in found
    assert (
        "the approved mock .hard-eng/browser/mock-1280.png has measure records only of /account at 1280 px"
        in found
    )


def test_a_new_clip_finding_at_the_head_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design=DESIGN)
    base = git(root, "rev-parse", "origin/main").strip()
    captures(root, "after-base", every(WHOLE), commit=base)
    clipped: list[dict[str, object]] = [
        {"rule": "clipped-control", "at": "Save", "why": "button text clipped"}
    ]
    captures(root, "after", every(WHOLE), findings=clipped)
    assert "has findings (clipped-control)" in problem(root)


LONG_LINE: list[dict[str, object]] = [
    {"rule": "long-line", "at": "Terms text", "chars": 96, "measure": 80}
]
OLD_OR_NEW = pytest.mark.parametrize(
    ("head_findings", "blocked"),
    [
        (LONG_LINE, False),
        ([*LONG_LINE, {**LONG_LINE[0], "at": "Refund text"}], True),
    ],
    ids=["the-long-line-its-base-records", "a-new-long-line"],
)


@OLD_OR_NEW
def test_a_changed_screen_blocks_only_on_findings_its_base_capture_lacks(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    head_findings: list[dict[str, object]],
    blocked: bool,
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design=DESIGN)
    base = git(root, "rev-parse", "origin/main").strip()
    captures(root, "after-base", every(WHOLE), commit=base, findings=LONG_LINE)
    after = captures(root, "after", every(WHOLE), findings=head_findings)
    head = git(root, "rev-parse", "HEAD").strip()
    write_look(root, head, after, design_doc=look.design_hash(root))
    found = problem(root)
    assert ("has findings (long-line)" in found) is blocked
    assert blocked or found == ""


@OLD_OR_NEW
def test_ship_judges_a_changed_screen_by_the_findings_its_base_capture_lacks(
    tmp_path: Path, head_findings: list[dict[str, object]], blocked: bool
) -> None:
    from ui_proof import measured_problem

    root = web_change_repo(tmp_path, design=DESIGN)
    base = git(root, "rev-parse", "origin/main").strip()
    captures(root, "after-base", every(WHOLE), commit=base, findings=LONG_LINE)
    captures(root, "after", every(WHOLE), findings=head_findings)
    head = git(root, "rev-parse", "HEAD").strip()
    after = [f"after-{width}".encode() for width in WIDTHS]
    found = measured_problem(root, head, after, (), base) or ""
    assert ("has findings (long-line)" in found) is blocked
    assert blocked or found == ""


def test_every_clean_capture_set_of_a_route_group_is_compared(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), every(WHOLE))
    captures(root, "other", {**every(WHOLE), 1280: CUT})
    assert "IMG at 1280 px" in problem(root)


def test_the_base_capture_named_for_the_head_set_wins_over_a_newer_one(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import os

    clear_ci(monkeypatch)
    root = screen(tmp_path, {**every(WHOLE), 1280: CUT}, every(WHOLE))
    base = git(root, "rev-parse", "origin/main").strip()
    captures(root, "other-state", every(CUT), commit=base)
    for width in WIDTHS:
        os.utime(root / f".hard-eng/browser/after-base-{width}.json", (1, 1))
    assert "IMG at 1280 px" in problem(root)


def test_a_responsive_mock_covers_each_width_of_its_capture_set(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = mock_screen(tmp_path, {**every(WHOLE), 390: CUT, 1280: CUT})
    captures(root, "mock", {390: CUT, 1280: CUT})
    assert problem(root) == ""


def test_a_mock_of_another_route_does_not_pass_a_cut(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = mock_screen(tmp_path, {**every(WHOLE), 1280: CUT})
    captures(root, "mock", {1280: CUT}, route="/settings")
    assert "IMG at 1280 px" in problem(root)


@pytest.mark.parametrize(
    "case",
    [
        "shared-digest",
        "renamed-copy",
        "renamed-same-set",
        "renamed-ambiguous",
        "named-record-changed",
    ],
)
def test_only_the_approved_mock_set_matches_the_plan_image(
    tmp_path: Path,
    case: str,
) -> None:
    from ui_regress import _mock_set

    approved = tmp_path / (
        "proposal.png" if case.startswith("renamed-") else "mock-390.png"
    )
    approved.write_bytes(b"the approved mobile screen")
    digest = look.sha256(approved.read_bytes())
    mock = MOCK_LINES.replace(".hard-eng/browser/mock-1280.png", approved.name)
    plans = {"PLAN.md": f"## ux_reference\n{mock}"}
    items: list[tuple[Path, dict[str, object]]] = [
        (tmp_path / f"{name}.json", {"image": f"{name}.png", "sha256": sha})
        for name, sha in (
            (
                "mock-390",
                "retaken mobile" if case == "named-record-changed" else digest,
            ),
            ("mock-1280", digest if case == "renamed-same-set" else "mock desktop"),
            (
                "after-390",
                "after mobile"
                if case in ("renamed-copy", "renamed-same-set")
                else digest,
            ),
            ("after-1280", "after desktop"),
        )
    ]
    _, records = _mock_set(tmp_path, plans, items)
    assert [record["image"] for record in records] == (
        []
        if case in ("named-record-changed", "renamed-ambiguous")
        else ["mock-390.png", "mock-1280.png"]
    )


def test_a_cut_that_the_mock_shows_does_not_hide_a_new_cover() -> None:
    from ui_regress import worse_lines

    covered = {
        "window": [1280, 900],
        "items": [["Save", 0, 264, 552, 88, 44, "Note 1", "Saved"]],
    }
    whole = {"window": [1280, 900], "items": [["Save", 0, 264, 552, 88, 44, "", ""]]}
    cut = {
        "window": [1280, 900],
        "items": [["Save", 0, 264, 552, 88, 44, "Note 1", ""]],
    }
    lines = worse_lines(
        {"width": 1280, "measured": {"view": whole}},
        {"width": 1280, "measured": {"view": covered}},
        {"width": 1280, "measured": {"view": cut}},
    )
    assert [line.split(": ", 1)[1].split(" (")[0] for line in lines] == [
        "uncovered at the base"
    ]


def test_an_older_mock_still_shows_an_image_cover() -> None:
    from ui_regress import worse_lines

    covered = {
        "window": [1280, 900],
        "items": [
            ["IMG", 0, 264, 384, 240, 160, "", "Shade"],
            ["Save", 0, 264, 552, 88, 44, "", "Shade"],
        ],
    }
    lines = worse_lines(
        {"measured": {"view": {**WHOLE, "coverRule": 1}}},
        {
            "width": 1280,
            "measured": {
                "view": {
                    **covered,
                    "coverRule": 1,
                    "items": [
                        [*covered["items"][0], False],
                        [*covered["items"][1], True],
                    ],
                }
            },
            "findings": [{"rule": "covered-text", "at": "Save"}],
        },
        {"measured": {"view": covered}},
    )
    assert len(lines) == 1 and lines[0].startswith("Save ")


def test_a_bottom_button_uses_current_cover_evidence(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from measure_pages import measure_page_text
    from ui_regress import view_of
    from view_pages import bar_page

    page = bar_page(856).replace(
        "<nav class=bar><span>Menu</span></nav>", "<button class=bar>Checkout</button>"
    )
    view = view_of(measure_page_text(tmp_path, site, browser, page))
    assert view and ("Recent activity", 0) in view.versioned_covers


def test_a_head_taken_after_steps_gets_the_measure_steps_for_its_base(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    captures(root, "after", every(WHOLE), steps=["click"])
    found = problem(root)
    assert "browser --session <fresh-name> click '<target>'`" in found
    assert "browser measure" in found


@pytest.mark.parametrize("given", ["main", None])
def test_a_local_base_branch_with_no_remote_ref_still_compares(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, given: str | None
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, {**every(WHOLE), 1280: CUT}, every(WHOLE))
    git(root, "update-ref", "-d", "refs/remotes/origin/main")
    found = local_ui_proof.local_ui_proof_problem(root, given) or ""
    assert "IMG at 1280 px" in found


def test_a_second_push_still_compares_with_the_branch_point(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design=DESIGN)
    first = git(root, "rev-parse", "HEAD").strip()
    (root / "src/App.tsx").write_text("export const App = () => <p>Newer</p>;\n")
    head = commit(root, "more ui work")
    captures(
        root, "after-base", every(WHOLE), commit=git(root, "rev-parse", "main").strip()
    )
    after = captures(root, "after", {**every(WHOLE), 1280: CUT})
    write_look(root, head, after, design_doc=look.design_hash(root))
    found = local_ui_proof.local_ui_proof_problem(root, first) or ""
    assert "IMG at 1280 px" in found and "taken at the base" not in found


def test_the_base_steps_quote_a_capture_name_with_a_space(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design=DESIGN)
    after = captures(root, "account details", every(WHOLE))
    write_look(root, git(root, "rev-parse", "HEAD").strip(), after)
    assert "--name 'account details-base'" in problem(root)


def test_positional_manual_recovery_uses_a_direct_measurement() -> None:
    from ui_regress import _base_steps

    head = {
        "manual_start": "/saved",
        "route": "/orders",
        "width": 1280,
        "viewport_height": 900,
    }
    steps = _base_steps("abc123", "orders", head, positional=True)
    assert "browser --session <fresh-name> set viewport 1280 900`" in steps
    assert "browser --session <fresh-name> open '<url>/saved'`" in steps
    assert "browser measure --session <fresh-name> --name orders-base" in steps


def ordinary_history(tmp_path: Path) -> tuple[Path, str, str]:
    root = web_change_repo(tmp_path)
    return root, git(root, "rev-parse", "origin/main"), git(root, "rev-parse", "HEAD")


def test_an_unchanged_pair_with_different_openings_gets_recovery_steps(
    tmp_path: Path,
) -> None:
    from ui_unchanged import _unchanged_findings_problem

    card = {"rule": "nested-card", "at": "Orders", "element_path": "main > div"}
    shared = {
        "route": "/orders",
        "width": 390,
        "viewport_height": 900,
        "findings": [card],
    }
    replay = {"url": "http://localhost/orders", "steps": [], "opening": "plain-batch"}
    before = {**shared, "replay": replay, "image": "before-390.png"}
    after = {**shared, "manual_start": "/orders"}
    problem = _unchanged_findings_problem(
        before, after, 390, ordinary_history(tmp_path)
    )
    assert (
        problem and "recapture both revisions using the same opening method" in problem
    )


def test_an_unchanged_pair_without_covers_can_mix_cover_versions(
    tmp_path: Path,
) -> None:
    from ui_unchanged import _unchanged_findings_problem

    finding = {"rule": "nested-card", "at": "Orders"}
    before = {"findings": [finding], "measured": {"view": WHOLE}}
    after = {**before, "measured": {"view": {**WHOLE, "coverRule": 1}}}
    assert (
        _unchanged_findings_problem(before, after, 390, ordinary_history(tmp_path))
        is None
    )


def test_delivered_keeps_the_old_findings_that_ready_excused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from ship_evidence import kept_captures

    fixture, fake, _ = full_ship(tmp_path, monkeypatch, findings=LONG_LINE)
    root = fixture.root
    base = git(root, "rev-parse", "origin/main")
    captures(root, "after-base", every(WHOLE), commit=base, findings=LONG_LINE)
    pull = fake.pulls[0]
    cast(dict[str, object], pull["base"])["sha"] = base
    ready(root, fixture)
    assert kept_captures(root, fixture.head)
    (root / "src").mkdir(exist_ok=True)
    (root / "src/App.tsx").write_text("export const App = () => <p>Merged</p>;\n")
    merge = commit(root, "merge commit")
    git(root, "update-ref", "refs/remotes/origin/main", merge)
    mark_merged(monkeypatch, fake, merge, merge, str(pull["body"]))
    assert delivered(root).merged_sha == merge


@pytest.mark.parametrize("positional", [False, True])
def test_the_kept_captures_pick_the_same_base_capture_as_ready(
    tmp_path: Path, positional: bool
) -> None:
    import os
    from types import SimpleNamespace

    from ship_evidence import keep_captures, kept_captures
    from ui_proof import captures_from
    from ui_regress import old_finder

    root = web_change_repo(tmp_path, design=DESIGN)
    base = git(root, "rev-parse", "origin/main")
    head = git(root, "rev-parse", "HEAD")
    captures(root, "b-older", every(WHOLE), commit=base)
    findings = (
        [{**item, "element_path": "main > p"} for item in LONG_LINE]
        if positional
        else LONG_LINE
    )
    captures(root, "a-newer", every(WHOLE), commit=base, findings=findings)
    after = captures(
        root,
        "after",
        every(WHOLE),
        findings=findings,
        steps=["click"] if positional else None,
    )
    folder = root / ".hard-eng/browser"
    if positional:
        for name in ("a-newer-390", "after-390"):
            path = folder / f"{name}.json"
            item = json.loads(path.read_text())
            item["replay"] = {
                "url": "http://localhost:3000/account",
                "steps": [["click", "#show"]],
                "opening": "fresh",
            }
            path.write_text(json.dumps(item))
    for path in folder.glob("b-older-*"):
        os.utime(path, ns=(1, 1))
    record = json.loads((folder / "after-390.json").read_text())
    judge = old_finder(root, root, lambda: base, head)
    assert judge(record) is None
    pull = SimpleNamespace(body="", head_sha=head)
    keep_captures(root, pull, {look.sha256(after)}, [], "")
    with captures_from(kept_captures(root, head)):
        assert judge(record) is None


def test_a_changed_screen_with_findings_and_no_base_capture_gets_the_base_steps(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design=DESIGN)
    after = captures(root, "after", every(WHOLE), findings=LONG_LINE)
    write_look(root, git(root, "rev-parse", "HEAD"), after)
    found = problem(root)
    assert "has findings (long-line)" in found and "--name after-base" in found


def test_a_dirty_after_capture_keeps_a_clean_base_capture_of_its_own_commit(
    tmp_path: Path,
) -> None:
    from ui_regress import old_finder

    root = web_change_repo(tmp_path, design=DESIGN)
    base = git(root, "rev-parse", "origin/main")
    captures(root, "after-base", every(WHOLE), commit=base, findings=LONG_LINE)
    captures(root, "after", every(WHOLE), commit=base, findings=LONG_LINE)
    after = next(
        record
        for path in (root / ".hard-eng/browser").glob("*.json")
        if (record := json.loads(path.read_text()))["image"] == "after-390.png"
    )
    assert (
        old_finder(root, root, lambda: base, git(root, "rev-parse", "HEAD"))(
            {**after, "dirty": True}
        )
        is None
    )


def test_an_old_cover_rule_cannot_excuse_a_new_covered_text_finding(
    tmp_path: Path,
) -> None:
    from ui_regress import old_finder

    root = web_change_repo(tmp_path, design=DESIGN)
    base = git(root, "rev-parse", "origin/main")
    findings: list[dict[str, object]] = [{"rule": "covered-text", "at": "Save"}]
    captures(root, "after-base", every(WHOLE), commit=base, findings=findings)
    captures(root, "after", every({**WHOLE, "coverRule": 1}), findings=findings)
    record = json.loads((root / ".hard-eng/browser/after-390.json").read_text())
    message = old_finder(root, root, lambda: base, git(root, "rev-parse", "HEAD"))(
        record
    )
    assert message and "Update Hard Eng on the target branch" in message


def test_a_compatible_base_recapture_takes_priority_over_the_named_base(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    current = every({**WHOLE, "coverRule": 1})
    root = screen(tmp_path, current, every(WHOLE))
    base = git(root, "rev-parse", "origin/main").strip()
    captures(root, "recaptured", current, commit=base)
    assert problem(root) == ""


@pytest.mark.parametrize("compatible", [False, True])
def test_a_positional_finding_uses_its_own_base_capture(
    tmp_path: Path, compatible: bool
) -> None:
    from ui_regress import old_finder

    root = web_change_repo(tmp_path, design=DESIGN)
    base = git(root, "rev-parse", "origin/main").strip()
    labels: list[dict[str, object]] = [{"rule": "text-size", "at": "Details"}]
    paths: list[dict[str, object]] = [
        {"rule": "nested-card", "at": "Plans", "element_path": "main > section"}
    ]
    for name, findings, start in (
        ("after-base", labels, "archive"),
        ("base-current", paths, "current"),
        ("after", labels + paths, "current"),
    ):
        view = (
            WHOLE if compatible or name == "after-base" else {**WHOLE, "coverRule": 1}
        )
        captures(
            root,
            name,
            every(view),
            findings=findings,
            commit="" if name == "after" else base,
        )
        record_path = root / f".hard-eng/browser/{name}-390.json"
        record = json.loads(record_path.read_text())
        record["replay"] = {
            "url": f"http://localhost:3000/?tab={start}",
            "steps": [],
            "opening": "plain-batch",
        }
        record_path.write_text(json.dumps(record))
    assert (
        old_finder(root, root, lambda: base, git(root, "rev-parse", "HEAD"))(record)
        is None
    )


def test_the_base_capture_of_the_required_state_takes_priority(tmp_path: Path) -> None:
    from ui_regress import old_finder

    root = web_change_repo(tmp_path, design=DESIGN)
    base = git(root, "rev-parse", "origin/main").strip()
    card: dict[str, object] = {
        "rule": "nested-card",
        "at": "Plans",
        "element_path": "main > section",
    }
    replay: dict[str, object] = {
        "replay": {
            "url": "http://localhost/account",
            "steps": [],
            "opening": "plain-batch",
        }
    }
    for name, finding, proof in (
        ("prior-loaded", card, replay),
        (
            "orders-base",
            {**card, "state": "error", "state_route": "/account?view=retry"},
            replay,
        ),
        (
            "other",
            {**card, "state": "error", "state_route": "/account?view=offline"},
            replay,
        ),
        (
            "orders",
            {
                **card,
                "state": "error",
                "state_route": "/account?view=offline",
                "at": "Current plans",
            },
            replay,
        ),
    ):
        captures(
            root,
            name,
            every(WHOLE),
            findings=[finding],
            commit="" if name == "orders" else base,
        )
        path = root / f".hard-eng/browser/{name}-390.json"
        record = {**json.loads(path.read_text()), **proof}
        path.write_text(json.dumps(record))
    assert (
        old_finder(root, root, lambda: base, git(root, "rev-parse", "HEAD"))(record)
        is None
    )


@pytest.mark.parametrize(
    ("start", "opening"),
    [("archived", "plain-batch"), ("current", None), ("current", "manual")],
)
def test_legacy_replay_does_not_prove_a_different_opening(
    start: str, opening: str | None
) -> None:
    from ui_proof import unrecorded

    finding = {"rule": "nested-card", "at": "Orders"}
    screen = {"route": "/orders", "width": 390}
    proof: dict[str, object] = {"url": "http://x/orders?tab=current", "steps": []}
    replay = {**proof, "url": f"http://x/orders?tab={start}"}
    before = {**screen, "findings": [finding], "replay": replay}
    new = {**finding, "element_path": "main > section"}
    current = (
        {"manual_start": "/orders?tab=current"}
        if opening == "manual"
        else {"replay": {**proof, "opening": opening}}
    )
    after = {**screen, **current, "findings": [new]}
    assert unrecorded(after, before) == [new]


@pytest.mark.parametrize(
    "proof",
    [
        "base-missing",
        "base-present",
        "unchanged",
        "unchanged-before",
        "unchanged-after",
        "manual-fill",
        "short-viewport",
    ],
)
def test_manual_structural_findings_get_matching_state_capture_steps(
    tmp_path: Path, proof: str
) -> None:
    from ui_regress import old_finder

    root = web_change_repo(tmp_path, design=DESIGN)
    base = git(root, "rev-parse", "origin/main").strip()
    findings: list[dict[str, object]] = [
        {"rule": "nested-card", "at": "Details", "element_path": "main > section"}
    ]
    if proof not in ("base-missing", "manual-fill", "short-viewport"):
        captures(
            root,
            "after-base",
            every(WHOLE),
            commit=base,
            findings=findings,
            steps=["click"],
        )
    captures(
        root,
        "after",
        every(WHOLE),
        findings=findings,
        steps=["fill" if proof == "manual-fill" else "click"],
    )
    record = json.loads((root / ".hard-eng/browser/after-390.json").read_text())
    if proof == "short-viewport":
        record["viewport_height"] = 720
    if proof.startswith("unchanged"):
        from ui_unchanged import _unchanged_findings_problem

        before = json.loads(
            (root / ".hard-eng/browser/after-base-390.json").read_text()
        )
        replay = {
            "url": "http://localhost:3000/account",
            "steps": [["click", "#archive"]],
        }
        if proof == "unchanged-before":
            before["replay"] = replay
        if proof == "unchanged-after":
            record["replay"] = replay
        message = _unchanged_findings_problem(
            before, record, 390, (root, base, git(root, "rev-parse", "HEAD"))
        )
    else:
        message = old_finder(root, root, lambda: base, git(root, "rev-parse", "HEAD"))(
            record
        )
    if proof == "manual-fill":
        assert (
            message
            and "can replay clicks and waits" in message
            and "--states" not in message
        )
        return
    if proof == "short-viewport":
        assert message and "390 × 720" in message and "--states" not in message
        return
    assert (
        message
        and "both" in message
        and "browser capture --states <file> --session" in message
    )


def test_a_legacy_cover_finding_does_not_excuse_matching_image_evidence() -> None:
    from ui_proof import unrecorded

    finding = {"rule": "covered-text", "at": "Save"}
    legacy: dict[str, object] = {"findings": [finding], "measured": {"view": WHOLE}}
    current = {**legacy, "measured": {"view": {**WHOLE, "coverRule": 1}}}
    assert unrecorded(current, legacy) == [finding]


@pytest.mark.parametrize("proof", ["look", "unchanged-pair"])
def test_an_identical_image_cannot_carry_findings_between_routes(
    tmp_path: Path, proof: str
) -> None:
    from look_ends import untouched

    finding = {
        "rule": "nested-card",
        "at": "Report",
        "element_path": "main > section",
        "state": "error",
    }
    base: dict[str, object] = {
        "image": "before-390.png",
        "sha256": "same image",
        "dirty": False,
        "commit": "base",
        "route": "/first",
        "manual_start": "/first",
        "findings": [finding],
    }
    head: dict[str, object] = {
        **base,
        "commit": "head",
        "image": "after-390.png",
        "route": "/second",
        "findings": [{**finding, "at": "Another report"}],
    }
    if proof == "look":
        assert not untouched("same image", [base], head, (tmp_path, "base", "head"))
    else:
        from ui_unchanged import _unchanged_width_problem

        records: dict[str, tuple[Path, dict[str, object]]] = {
            str(item["image"]): (tmp_path / str(item["image"]), item)
            for item in (base, head)
        }
        problem = _unchanged_width_problem(
            tmp_path,
            records,
            ["before", "after"],
            390,
            "head",
            "base",
            routes=["/first", "/second"],
            allow_dirty_after=False,
            edits=None,
        )
        assert problem and "same screen" in problem


def test_a_changed_screen_with_old_findings_stays_in_the_drift_check(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_skipped
    import ui_drift

    root = web_change_repo(tmp_path, design=DESIGN)
    base = git(root, "rev-parse", "origin/main")
    captures(root, "after-base", every(WHOLE), commit=base, findings=LONG_LINE)
    captures(root, "after", every(WHOLE), findings=LONG_LINE)
    images = [root / f".hard-eng/browser/after-{width}.png" for width in WIDTHS]
    digests = [look.sha256(image.read_bytes()) for image in images]
    seen: set[str] = set()

    def drift(records: list[dict[str, object]]) -> list[str]:
        seen.update(str(record["sha256"]) for record in records)
        return ["the card padding is 16 px on one page and 24 px on another"]

    monkeypatch.setattr(ui_drift, "drift_problem", drift)
    head = git(root, "rev-parse", "HEAD")
    old, same, _ = look_skipped.old_findings(root, head, base, images, digests)
    assert look_skipped.measured_fails(root, head, digests, old, same) == set(digests)
    assert set(digests) <= seen


def test_a_look_refusal_ends_once_the_base_capture_records_the_findings(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    images = old_pages(project, TOO_SMALL, base=False)
    assert_none_read(tmp_path, project, images)
    base = git(project, "rev-parse", "origin/main")
    for image, width in zip(images, (390, 768, 1280), strict=True):
        before = image.with_name(f"before-{width}.png")
        before.write_bytes(image.read_bytes() + b" at the base")
        path = ui_measure.write_record(project, before, width, TOO_SMALL, "/home")
        path.write_text(
            json.dumps({**json.loads(path.read_text()), "commit": base, "dirty": False})
        )
    capsys.readouterr()
    install_agent(tmp_path, "claude", 3, good_answer(3))
    record = run_look(project, "codex", images)
    assert record["outcome"] == "clean"
    assert all(item["read"] is True for item in entries(record).values())
    assert "the base capture of the same screen records them" in capsys.readouterr().out


def test_delivered_uses_the_browser_pins_of_the_saved_head(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import test_ui_quality
    import tool_setup
    from ship_evidence import kept_captures
    from test_base_capture_counts import (
        SCREEN,
        SETUP,
        UPDATE,
        newest_update,
        save,
        update,
    )
    from test_shipping import Fixture, _fixture

    setup = Path(tool_setup.__file__).read_text()
    other = setup.replace(tool_setup.TOOL_VERSIONS["biome"], "0.0.1")

    def with_update(folder: Path, *, ui_paths: list[str]) -> Fixture:
        fixture = _fixture(folder, ui_paths=ui_paths)
        update(fixture.root, {**UPDATE, SETUP: setup})
        save(fixture.root, {**SCREEN, SETUP: other})
        return fixture

    monkeypatch.setattr(test_ui_quality, "_fixture", with_update)
    fixture, fake, _ = full_ship(tmp_path, monkeypatch, findings=LONG_LINE)
    root = fixture.root
    base = git(root, "rev-parse", "origin/main")
    first = git(root, "rev-parse", "HEAD~2")
    captures(root, "after-base", every(WHOLE), commit=first, findings=LONG_LINE)
    pull = fake.pulls[0]
    cast(dict[str, object], pull["base"])["sha"] = base
    ready(root, fixture)
    assert kept_captures(root, fixture.head)
    newer = other.replace(tool_setup.SHELL_VERSION, "999.0.0")
    merge = save(root, {SETUP: newer})
    git(root, "update-ref", "refs/remotes/origin/main", merge)
    mark_merged(monkeypatch, fake, merge, merge, str(pull["body"]))
    monkeypatch.setattr(tool_setup, "SHELL_VERSION", "999.0.0")
    assert delivered(root).merged_sha == merge
    assert newest_update(root, base, fixture.head) == (first, "")
