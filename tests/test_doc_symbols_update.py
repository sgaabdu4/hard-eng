"""HE-LIVING-DOCS: lines that Hard Eng's install or update removed are not symbols that the project removed."""

import json
from pathlib import Path
from unittest.mock import Mock

import pytest
import source_trees
import update
import update_pr
import update_runner
from comments import validate_rules
from conftest import commit, git
from doc_fixtures import project
from test_updates import select_release

RECORD = ".hooks/hard-eng-source.json"
EXAMPLE = ".agents/skills/demo/assets/example.json"
OWN = ".agents/skills/own/config.json"
EVENT = "Triggered by `databases.<id>.tables.<name>.rows.*.update`.\n"


def removed_findings(root: Path, base: str) -> list[str]:
    try:
        validate_rules(root, base, True, True)
    except ValueError as error:
        return [
            line.strip()
            for line in str(error).splitlines()
            if "was removed by this branch" in line
        ]
    return []


def finding(name: str, line: int) -> str:
    return f"`{name}` was removed by this branch but a core doc still names it at README.md:{line}"


def install_record(revision: str, *, files: bool) -> str:
    record: dict[str, object] = {"revision": revision * 40, "skills": ["demo"]}
    if files:
        record["files"] = [EXAMPLE]
    return json.dumps(record) + "\n"


def drop_the_skill(root: Path) -> None:
    (root / EXAMPLE).unlink()
    (root / RECORD).write_text(
        json.dumps({"revision": "b" * 40, "skills": [], "files": []}) + "\n"
    )


@pytest.mark.parametrize("files", [True, False], ids=["file-list", "skill-folders"])
def test_a_skill_file_that_an_update_drops_gives_no_removed_symbol(
    tmp_path: Path, files: bool
) -> None:
    """HE-LIVING-DOCS: a common word that was a key of a dropped skill file does not fail a README that uses it in a path."""
    root = project(
        tmp_path,
        {
            "README.md": "# App\n" + EVENT,
            EXAMPLE: '{"rows": [["To fix", "12"]]}\n',
            RECORD: install_record("a", files=files),
        },
    )
    base = git(root, "rev-parse", "HEAD")
    drop_the_skill(root)

    assert removed_findings(root, base) == []


def test_a_symbol_that_the_project_removes_is_found_beside_a_dropped_skill_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-LIVING-DOCS: the project's own removals still count in the branch of an update, also below `.hooks/` and `.agents/`."""
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=False))
    root = project(
        tmp_path,
        {
            "README.md": "# App\n"
            + EVENT
            + "Set `own_skill_key`, call `own_hook` and pass `--legacy-mode`.\n",
            EXAMPLE: '{"rows": []}\n',
            OWN: '{"own_skill_key": 1}\n',
            ".hooks/own.py": "def own_hook() -> int:\n    return 1\n",
            "cli.py": "FLAGS = ['--legacy-mode']\n",
            RECORD: install_record("a", files=True),
        },
    )
    base = git(root, "rev-parse", "HEAD")
    drop_the_skill(root)
    (root / OWN).write_text("{}\n")
    (root / ".hooks/own.py").write_text("")
    (root / "cli.py").write_text("FLAGS = []\n")

    assert removed_findings(root, base) == [
        finding("--legacy-mode", 3),
        finding("own_hook", 3),
        finding("own_skill_key", 3),
    ]


TOOL = ".hooks/tool.py"
KEPT = "def kept() -> int:\n    return 2\n"
OWN_CODE = "def own_name() -> int:\n    return 1\n"


def record(revision: str, *files: str) -> str:
    return (
        json.dumps({"revision": revision * 40, "skills": ["demo"], "files": files})
        + "\n"
    )


def branch_findings(
    tmp_path: Path, start: dict[str, str], *commits: dict[str, str | None]
) -> list[str]:
    """The removed symbols of a branch that writes these files, or deletes those with no text, one commit for each group."""
    readme = "# App\nUse `rows` and call `own_name`.\n"
    root = project(tmp_path, {"README.md": readme, **start})
    base = git(root, "rev-parse", "HEAD")
    git(root, "checkout", "-qb", "work")
    for files in commits:
        for name, text in files.items():
            path = root / name
            path.parent.mkdir(exist_ok=True)
            if text is None:
                path.unlink()
            else:
                path.write_text(text)
        commit(root, "change")
    return removed_findings(root, base)


@pytest.mark.parametrize(
    ("start", "commits", "found"),
    [
        pytest.param(
            {RECORD: record("a", EXAMPLE), EXAMPLE: '{"rows": 1}\n'},
            [{EXAMPLE: "{}\n"}],
            ["rows"],
            id="no-update",
        ),
        pytest.param(
            {
                RECORD: record("a", EXAMPLE, TOOL),
                EXAMPLE: '{"rows": 1}\n',
                TOOL: OWN_CODE,
            },
            [{RECORD: record("b", TOOL), EXAMPLE: None}, {TOOL: KEPT}],
            ["own_name"],
            id="after-the-update",
        ),
        pytest.param(
            {
                RECORD: record("a", EXAMPLE, TOOL),
                EXAMPLE: '{"rows": 1}\n',
                TOOL: KEPT + OWN_CODE,
            },
            [{TOOL: KEPT}, {RECORD: record("b", TOOL), EXAMPLE: None}],
            ["own_name"],
            id="before-the-update",
        ),
        pytest.param(
            {RECORD: record("a", EXAMPLE), TOOL: OWN_CODE},
            [{RECORD: record("b", EXAMPLE, TOOL), TOOL: KEPT}],
            ["own_name"],
            id="own-file-newly-listed",
        ),
        pytest.param(
            {EXAMPLE: '{"rows": 1}\n'},
            [{RECORD: record("a", EXAMPLE), EXAMPLE: "{}\n"}],
            ["rows"],
            id="first-install",
        ),
        pytest.param(
            {RECORD: record("a", EXAMPLE), TOOL: OWN_CODE},
            [{RECORD: "{\n", TOOL: KEPT}],
            ["own_name"],
            id="record-made-unreadable",
        ),
    ],
)
def test_a_removal_by_hand_is_found_in_an_installed_file(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    start: dict[str, str],
    commits: list[dict[str, str | None]],
    found: list[str],
) -> None:
    """HE-LIVING-DOCS: only the commit that changes the install record is the update; a symbol that the project removes by hand counts, also in a file that the record lists."""
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=False))
    assert branch_findings(tmp_path, start, *commits) == [
        finding(name, 2) for name in found
    ]


def test_two_updates_and_a_later_edit_give_no_removed_symbol(tmp_path: Path) -> None:
    """HE-LIVING-DOCS: each update of a branch is left out, and a hand edit that removes no symbol brings none back."""
    start = {
        RECORD: record("a", EXAMPLE, TOOL),
        EXAMPLE: '{"rows": 1}\n',
        TOOL: OWN_CODE + KEPT,
    }
    assert (
        branch_findings(
            tmp_path,
            start,
            {RECORD: record("b", TOOL), EXAMPLE: None},
            {RECORD: record("c", TOOL), TOOL: KEPT},
            {TOOL: KEPT + "# A note.\n"},
        )
        == []
    )


def test_without_an_install_record_the_hook_folders_hold_the_project_source(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: in Hard Eng's own repository a symbol removed from `.hooks/` or `.agents/` is still found."""
    root = project(
        tmp_path,
        {
            "README.md": "# Tool\nCall `own_hook` and set `rows`.\n",
            EXAMPLE: '{"rows": []}\n',
            ".hooks/own.py": "def own_hook() -> int:\n    return 1\n",
        },
    )
    base = git(root, "rev-parse", "HEAD")
    (root / EXAMPLE).unlink()
    (root / ".hooks/own.py").write_text("")

    assert removed_findings(root, base) == [
        finding("own_hook", 2),
        finding("rows", 2),
    ]


def test_a_record_at_the_base_that_is_no_json_leaves_the_finding(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a base record that cannot be read lists nothing, so the line counts."""
    root = project(
        tmp_path,
        {"README.md": "# App\n" + EVENT, EXAMPLE: '{"rows": []}\n', RECORD: "{\n"},
    )
    base = git(root, "rev-parse", "HEAD")
    drop_the_skill(root)

    assert removed_findings(root, base) == [finding("rows", 2)]


def update_that_changes_a_workflow(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    own_line: str = "",
) -> Path:
    """An installed project, on its update branch, whose release removed the `sparse-checkout` key from a generated workflow; the project takes its own line out of that workflow before the update."""
    source, target, _ = release
    with (target / "README.md").open("a") as readme:
        readme.write(
            "\nThe job sets `sparse-checkout`; call `legacy_export` with `own_skill_key`.\n"
            "Pass `--own-note`.\n"
        )
    (target / OWN).parent.mkdir(parents=True)
    (target / OWN).write_text('{"own_skill_key": 1}\n')
    (target / "tool.py").write_text("def legacy_export() -> int:\n    return 1\n")
    generated = target / ".github/workflows/pr-text.yml"
    installed = generated.read_text()
    generated.write_text(installed + own_line)
    commit(target, "project doc and tool")
    git(target, "update-ref", "refs/heads/main", "HEAD")
    git(target, "checkout", "-qb", update_runner.UPDATE_BRANCH)
    if own_line:
        generated.write_text(installed)
        commit(target, "project removes its own line")
    workflow = source / ".github/workflows/pr-text.yml"
    workflow.write_text(
        "".join(
            line
            for line in workflow.read_text().splitlines(keepends=True)
            if "sparse-checkout:" not in line
        )
    )
    select_release(source, monkeypatch)
    update.update(target)
    assert update_pr.record_waiting(target)
    assert (
        "sparse-checkout" not in (target / ".github/workflows/pr-text.yml").read_text()
    )
    return target


def doc_line(root: Path) -> int:
    lines = (root / "README.md").read_text().splitlines()
    return next(
        number for number, line in enumerate(lines, 1) if "legacy_export" in line
    )


def test_a_key_that_a_verified_update_removes_from_a_workflow_is_no_removed_symbol(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-LIVING-DOCS: a generated workflow is in no install record; the update's proof leaves its lines out, and the project's own removal still counts."""
    target = update_that_changes_a_workflow(release, monkeypatch)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))

    assert removed_findings(target, "main") == []

    (target / "tool.py").write_text("")
    (target / OWN).write_text("{}\n")
    commit(target, "project removes its own function and key beside the update")

    line = doc_line(target)
    assert removed_findings(target, "main") == [
        finding("legacy_export", line),
        finding("own_skill_key", line),
    ]

    workflow = target / ".github/workflows/pr-text.yml"
    workflow.write_text(workflow.read_text() + "# The project's own note.\n")
    commit(target, "project edits the generated workflow")

    assert finding("sparse-checkout", line) in removed_findings(target, "main")


def test_a_line_that_the_project_took_out_of_a_workflow_before_the_update_is_found(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-LIVING-DOCS: the proof of the update covers what its commit removed, not what the project removed from the same workflow before it."""
    target = update_that_changes_a_workflow(
        release, monkeypatch, "# Pass `--own-note`.\n"
    )
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))

    assert removed_findings(target, "main") == [
        finding("--own-note", doc_line(target) + 1)
    ]


def test_a_key_that_an_unproven_update_removes_from_a_workflow_is_still_found(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """HE-LIVING-DOCS: with no proof of the update, a file outside the install record is judged as before, and one line says why."""
    target = update_that_changes_a_workflow(release, monkeypatch)
    source_trees.forget_all()
    monkeypatch.setattr(
        update, "verified_revision", Mock(side_effect=OSError("no route to host"))
    )
    source_trees.VERIFIED.clear()
    source_trees.TOLD.clear()

    assert removed_findings(target, "main") == [
        finding("sparse-checkout", doc_line(target))
    ]
    assert (
        "Hard Eng could not prove the update: no route to host."
        in capsys.readouterr().err
    )
