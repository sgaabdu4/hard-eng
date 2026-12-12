"""The local UI proof compares each changed screen's head capture with its capture at the base, and passes a cut that the approved mock shows."""

import json
from pathlib import Path

import local_ui_proof
import look
import pytest
import ui_measure
from conftest import commit, git
from test_local_ui_proof import DESIGN, clear_ci, web_change_repo
from test_ui_quality import REAL_UX, WIDTHS, write_look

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


@pytest.mark.parametrize(
    ("head_findings", "blocked"),
    [
        (LONG_LINE, False),
        ([*LONG_LINE, {**LONG_LINE[0], "at": "Refund text"}], True),
    ],
    ids=["the-long-line-its-base-records", "a-new-long-line"],
)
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


@pytest.mark.parametrize(
    ("head_findings", "blocked"),
    [
        (LONG_LINE, False),
        ([*LONG_LINE, {**LONG_LINE[0], "at": "Refund text"}], True),
    ],
    ids=["the-long-line-its-base-records", "a-new-long-line"],
)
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
    found = measured_problem(root, head, after) or ""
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


def test_a_head_taken_after_steps_gets_the_measure_steps_for_its_base(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    captures(root, "after", every(WHOLE), steps=["click"])
    found = problem(root)
    assert "take the same steps (click)" in found and "browser measure" in found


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
