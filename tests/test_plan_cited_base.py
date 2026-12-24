"""The citation rule reads only the Usability lines that the branch adds to a plan."""

from hashlib import sha256
from pathlib import Path
from unittest.mock import Mock

import pytest
from conftest import commit, git, init, ux_rules_block

NAME = "features/task/PLAN.md"
OLD = "Pass — judged in the look run, `shots/old.png`"


def _write(root: Path, craft: str, extra: str = "") -> None:
    (root / NAME).parent.mkdir(parents=True, exist_ok=True)
    (root / NAME).write_text(
        "# Task\nStatus: Complete\n## ux_reference\n"
        "Surface: Existing — /account, rendered by src/App.tsx\n"
        f"{ux_rules_block(Craft=craft)}\n{extra}"
    )


def _outside_ci(monkeypatch: pytest.MonkeyPatch) -> None:
    for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI", "HARD_ENG_PUSH_REF"):
        monkeypatch.delenv(name, raising=False)


def _later_branch(root: Path) -> None:
    """A branch that starts where the base branch holds what the checkout holds now."""
    commit(root, "the branch point")
    git(root, "update-ref", "refs/remotes/origin/main", "HEAD")
    git(root, "switch", "-q", "-c", "later")


def test_a_pass_line_of_the_branch_point_keeps_its_result(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from plan_runs import cited_proof_check

    _outside_ci(monkeypatch)
    root = tmp_path / "project"
    init(root)
    _write(root, OLD)
    _later_branch(root)
    _write(root, OLD, "## Notes\nA later branch corrects a path.\n")
    commit(root, "an edit beside the line")
    cited_proof_check(root, {NAME})

    _write(root, "Pass — clean edges in `shots/new.png`")
    with pytest.raises(ValueError, match=r"Craft cites `shots/new\.png`"):
        cited_proof_check(root, {NAME})


@pytest.mark.parametrize("staged", [True, False])
def test_a_pass_line_of_a_moved_plan_keeps_its_result(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, staged: bool
) -> None:
    from plan_runs import cited_proof_check

    _outside_ci(monkeypatch)
    root = tmp_path / "project"
    init(root)
    _write(root, OLD)
    _later_branch(root)
    moved = "features/r\u00e9sum\u00e9/PLAN.md"
    (root / "features/task").rename((root / moved).parent)
    if staged:
        commit(root, "the folder moved")
    cited_proof_check(root, {NAME, moved})

    plan = root / moved
    plan.write_text(plan.read_text().replace("shots/old.png", "shots/new.png"))
    with pytest.raises(ValueError, match=r"Craft cites `shots/new\.png`"):
        cited_proof_check(root, {NAME, moved})


@pytest.mark.parametrize(
    ("text", "missing"),
    [
        ("the hero shows `/images/hero.webp` with no crop", ""),
        ("`public/old.png` is replaced by `public/new.png`", ""),
        ("`beside.png` and `./beside.png` are gone", ""),
        ("`public/old.png` is replaced by `public/none.png`", "public/none.png"),
        ("clean edges in `public/other.png`", "public/other.png"),
    ],
)
def test_a_served_address_or_a_replaced_file_is_no_missing_capture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, text: str, missing: str
) -> None:
    from plan_runs import cited_proof_check

    _outside_ci(monkeypatch)
    root = tmp_path / "project"
    init(root)
    _write(root, "Pass — 3 parts")
    (root / "public").mkdir()
    (root / "public/old.png").write_bytes(b"\x89PNG\xff")
    (root / "features/task/beside.png").write_bytes(b"\x89PNG\xff")
    _later_branch(root)
    (root / "public/old.png").unlink()
    (root / "features/task/beside.png").unlink()
    (root / "public/new.png").write_bytes(b"\x89PNG")
    _write(root, f"Pass — {text}")
    if not missing:
        cited_proof_check(root, {NAME})
        return
    with pytest.raises(ValueError, match="that file does not exist") as refused:
        cited_proof_check(root, {NAME})
    assert f"Craft cites `{missing}`" in str(refused.value)
    assert "\n" not in str(refused.value)


def test_no_commit_and_an_old_plan_that_is_not_utf_8_give_no_raw_error(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from plan_runs import cited_proof_check

    _outside_ci(monkeypatch)
    root = tmp_path / "project"
    init(root)
    _write(root, "Pass — judged in the look run")
    with pytest.raises(ValueError, match="no commit yet") as refused:
        cited_proof_check(root, {NAME})
    assert "UX Rules: Craft cites a look record" in str(refused.value)

    _write(root, OLD)
    with (root / NAME).open("ab") as plan:
        plan.write(b"## Notes\n\xff\n")
    _later_branch(root)
    _write(root, OLD, "## Notes\nReadable now.\n")
    cited_proof_check(root, {NAME})


def test_only_a_clean_record_that_read_the_picture_backs_a_line(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from plan_runs import cited_proof_check
    from test_local_ui_proof import web_change_repo, write_clean_browser

    _outside_ci(monkeypatch)
    root = web_change_repo(tmp_path)
    _write(root, "Pass — judged in the look run")
    digest = sha256(write_clean_browser(root, route="/account")).hexdigest()
    image = root / ".hard-eng/browser/after-390.png"
    for outcome, read, owner, backs in (
        ("clean", True, None, True),
        ("clean", False, None, False),
        ("findings", True, None, False),
        ("findings", True, NAME, False),
        ("clean", False, NAME, True),
    ):
        shown = {"file": image.name, "sha256": digest, "read": read}
        record: dict[str, object] = {
            "outcome": outcome,
            "plan": owner,
            "images": [shown],
        }
        monkeypatch.setattr(
            "look_records.record_files", Mock(return_value=[(image, record)])
        )
        if backs:
            cited_proof_check(root, {NAME})
            continue
        with pytest.raises(ValueError, match="no clean look record"):
            cited_proof_check(root, {NAME})
