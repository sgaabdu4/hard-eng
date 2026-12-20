import dataclasses
import importlib
import json
from collections.abc import Callable
from datetime import datetime
from pathlib import Path
from types import ModuleType

import pytest
from conftest import add_origin, commit, git, init
from trello_fakes import (
    CONFIG,
    KEY,
    NOW,
    SCRIPTS,
    TOKEN,
    FakeTrello,
    Mods,
    Project,
    Result,
    make_card,
)

CLAIM_REF = "refs/trello-coordinator/claim"


def load_claim() -> ModuleType:
    return importlib.import_module("trello_board.claim")


def fixed_now() -> datetime:
    return NOW


def serve_pulls(
    pulls: list[dict[str, object]],
) -> Callable[[Path], list[dict[str, object]]]:
    def read(_root: Path) -> list[dict[str, object]]:
        return pulls

    return read


def load_health() -> ModuleType:
    return importlib.import_module("trello_board.health")


def origin_of(project: Project) -> Path:
    return project.main.parent / "origin.git"


def claim_commit(project: Project) -> str:
    return git(origin_of(project), "for-each-ref", "--format=%(objectname)", CLAIM_REF)


def private_remote(_place: object) -> bool:
    return True


def make_note(tmp_path: Path) -> Path:
    note = tmp_path / "claim-note.txt"
    note.write_text("Planned text")
    return note


def run_and_remember(project: Project, tmp_path: Path) -> None:
    project.fake.cards = [make_card(1, "#1 Card", "l-doing")]
    assert project.run("check").code == 0
    assert (
        project.run(
            "comment", "1", str(make_note(tmp_path)), "--run", project.run_id
        ).code
        == 0
    )
    (project.state / "handover.md").write_text("card 1: worker thread t1\n")
    assert project.finish().payload == {"finished": True}


def drop_claim(*projects: Project) -> None:
    git(origin_of(projects[0]), "update-ref", "-d", CLAIM_REF)
    for project in projects:
        (project.state / "claim-record").unlink(missing_ok=True)


def second_machine(project: Project, name: str = "second") -> Project:
    clone = project.main.parent / name
    git(project.main, "clone", "-q", str(origin_of(project)), str(clone))
    git(clone, "config", "user.name", "Repo Owner")
    git(clone, "config", "user.email", "owner@example.invalid")
    (clone / ".env.trello.local").write_text(
        f"TRELLO_KEY={KEY}\nTRELLO_TOKEN={TOKEN}\n"
    )
    return dataclasses.replace(project, main=clone, run_id="")


def enter(monkeypatch: pytest.MonkeyPatch, project: Project) -> Project:
    monkeypatch.chdir(project.main)
    return project


def load_mods(monkeypatch: pytest.MonkeyPatch) -> Mods:
    monkeypatch.syspath_prepend(str(SCRIPTS))
    load = importlib.import_module
    return Mods(
        load("trello_board.api"),
        load("trello_board.board"),
        load("trello_board.commands"),
        load("trello_board.config"),
        load("trello_board.report"),
        load("trello_board.state"),
    )


def make_project(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    mods: Mods,
) -> Project:
    main = tmp_path / "main"
    init(main)
    (main / ".gitignore").write_text(".env.trello.local\n")
    (main / "trello.json").write_text(json.dumps(CONFIG))
    (main / ".env.trello.local").write_text(f"TRELLO_KEY={KEY}\nTRELLO_TOKEN={TOKEN}\n")
    commit(main, "fixture")
    add_origin(main)
    monkeypatch.setattr(mods.state, "utc_now", fixed_now)
    monkeypatch.setattr(load_claim(), "utc_now", fixed_now)
    place = importlib.import_module("trello_board.secrets").locate(main)
    assert load_claim().hold(place, mods.api.Secrets(KEY, TOKEN)) is None
    fake = FakeTrello(mods.api)
    waits: list[float] = []
    real = mods.api.transport
    monkeypatch.chdir(main)
    monkeypatch.setattr(mods.api, "transport", fake)
    monkeypatch.setattr(mods.api, "pause", waits.append)
    monkeypatch.setattr(load_health(), "merged_pulls", serve_pulls([]))
    return Project(main, fake, mods, capsys, waits, real)


def paste(folder: Path, name: str, value: str) -> str:
    pasted = folder / name
    pasted.write_text(value + "\n")
    return str(pasted)


def save_both_secrets(project: Project, folder: Path) -> list[tuple[str, str, Result]]:
    return [
        (name, value, project.run("save-secret", name, paste(folder, name, value)))
        for name, value in (("TRELLO_KEY", KEY), ("TRELLO_TOKEN", TOKEN))
    ]
