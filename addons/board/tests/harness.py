"""What a test of the add-on needs: a private Git world, a project, and a fake board."""

import atexit
import contextlib
import io
import itertools
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime
from pathlib import Path
from unittest import mock

from fakes import CONFIG, KEY, NOW, TOKEN, FakeTrello, Project, comment, make_card, modules, refs
from trello_board import api, claim, health, secrets, state

CLAIM_REF = "refs/trello-coordinator/claim"
SEAL: Path | None = None


def seal():
    """No test reads this machine's Git settings or `gh` sign-in, or reaches a network."""
    global SEAL
    if not SEAL:
        SEAL = make_seal()
    for name in [n for n in os.environ if n.startswith(("GIT_", "GH_"))]:
        del os.environ[name]
    path = os.environ.get("PATH", "").removeprefix(f"{SEAL}{os.pathsep}")
    os.environ |= {
        "GIT_CONFIG_GLOBAL": str(SEAL / "gitconfig"),
        "GIT_CONFIG_NOSYSTEM": "1",
        "HOME": str(SEAL),
        "PATH": f"{SEAL}{os.pathsep}{path}",
        "HTTPS_PROXY": "http://127.0.0.1:9",
        "HTTP_PROXY": "http://127.0.0.1:9",
        "NO_PROXY": "127.0.0.1,localhost",
    }
    api.BASE = "http://127.0.0.1:9/1"
    return SEAL


def make_seal() -> Path:
    folder = Path(tempfile.mkdtemp(prefix="board-tests-")).resolve()
    atexit.register(shutil.rmtree, folder, ignore_errors=True)
    (folder / "gitconfig").write_text(
        "[user]\n\tuseConfigOnly = true\n[core]\n\tcompression = 0\n\tlooseCompression = 0\n"
        "[init]\n\tdefaultBranch = main\n"
    )
    (folder / "gh").write_text("#!/bin/sh\nexit 1\n")
    (folder / "gh").chmod(0o755)
    return folder


def git(root, *arguments):
    return subprocess.check_output(
        ["git", *arguments], cwd=root, text=True, stderr=subprocess.DEVNULL
    ).strip()


def init(root):
    root.mkdir()
    subprocess.run(["git", "init", "-q", str(root)], check=True)
    with (root / ".git/config").open("a") as config:
        config.write("[user]\n\tname = Fixture\n\temail = fixture@example.invalid\n")


def commit(root, message):
    git(root, "add", ".")
    git(root, "commit", "-qm", message)
    return git(root, "rev-parse", "HEAD")


def add_origin(root):
    git(root, "branch", "-M", "main")
    remote = root.parent / "origin.git"
    git(root, "clone", "--bare", str(root), str(remote))
    git(root, "remote", "add", "origin", str(remote))
    git(root, "fetch", "-q", "origin")
    git(root, "remote", "set-head", "origin", "main")
    return remote


def build_template():
    """One project with its origin and its claim; each test works on a copy."""
    assert SEAL, "the template stands in the sealed folder of a test"
    folder = SEAL / "template"
    if folder.is_dir():
        return folder
    folder.mkdir()
    main = folder / "main"
    init(main)
    (main / ".gitignore").write_text(".env.trello.local\n")
    (main / "trello.json").write_text(json.dumps(CONFIG))
    (main / ".env.trello.local").write_text(f"TRELLO_KEY={KEY}\nTRELLO_TOKEN={TOKEN}\n")
    commit(main, "fixture")
    add_origin(main)
    with mock.patch.object(claim, "utc_now", lambda: NOW):
        place = secrets.locate(main)
        assert claim.hold(place, api.Secrets(KEY, TOKEN)) is None
    return folder


def make_project(case):
    folder = case.tmp / "world"
    shutil.copytree(build_template(), folder, symlinks=True)
    main = folder / "main"
    config = main / ".git/config"
    config.write_text(config.read_text().replace(str(build_template()), str(folder)))
    fake = FakeTrello(api)
    waits = []
    real = api.transport
    patch = case.patch
    patch.setattr(state, "utc_now", lambda: NOW)
    patch.setattr(claim, "utc_now", lambda: NOW)
    patch.setattr(api, "transport", fake)
    patch.setattr(api, "pause", waits.append)
    patch.setattr(health, "merged_pulls", serve_pulls([]))
    patch.chdir(main)
    return Project(main, fake, modules(), waits, real)


class Patch:
    def __init__(self):
        self.undo = []

    def close(self):
        while self.undo:
            self.undo.pop()()

    def setattr(self, target, name, value):
        patcher = mock.patch.object(target, name, value)
        patcher.start()
        self.undo.append(patcher.stop)

    def setenv(self, name, value):
        patcher = mock.patch.dict(os.environ, {name: value})
        patcher.start()
        self.undo.append(patcher.stop)

    def chdir(self, path):
        before = os.getcwd()
        os.chdir(path)
        self.undo.append(lambda: os.chdir(before))

    @contextlib.contextmanager
    def context(self):
        inner = Patch()
        try:
            yield inner
        finally:
            inner.close()


def parametrize(names, rows, ids=None):
    keys = [name.strip() for name in names.split(",")] if isinstance(names, str) else list(names)

    def wrap(method):
        table = getattr(method, "table", [{}])
        method.table = [
            previous | dict(zip(keys, row if len(keys) > 1 else (row,)))
            for row in rows
            for previous in table
        ]
        return method

    return wrap


def each_row(method):
    def run(self):
        for number, row in enumerate(method.table):
            if number:
                self.reset()
            with self.subTest(**{k: str(v)[:60] for k, v in row.items()}):
                method(self, **row)

    run.__name__ = method.__name__
    return run


class Case(unittest.TestCase):
    def __init_subclass__(cls, **kwargs):
        super().__init_subclass__(**kwargs)
        for name, method in list(vars(cls).items()):
            if name.startswith("test_") and hasattr(method, "table"):
                setattr(cls, name, each_row(method))

    def setUp(self):
        # Tests of another folder can run in this process later, and they need the machine as it was.
        self.machine = dict(os.environ)
        self.tmp = Path(tempfile.mkdtemp(dir=seal()))
        self.patch = Patch()
        self._project = None

    def reset(self):
        self.tearDown()
        self.setUp()

    def tearDown(self):
        self.patch.close()
        os.environ.clear()
        os.environ.update(self.machine)
        shutil.rmtree(self.tmp, ignore_errors=True)

    @property
    def project(self):
        if self._project is None:
            self._project = make_project(self)
        return self._project

    @contextlib.contextmanager
    def raises(self, error, match=""):
        with self.assertRaises(error) as caught:
            yield caught
        if match:
            self.assertRegex(str(caught.exception), match)


def serve_pulls(pulls):
    return lambda _root: pulls


def enter(patch, project):
    patch.chdir(project.main)
    return project


def origin_of(project):
    return project.main.parent / "origin.git"


def claim_commit(project):
    return git(origin_of(project), "for-each-ref", "--format=%(objectname)", CLAIM_REF)


def private_remote(_place):
    return True


def make_note(folder):
    note = folder / "claim-note.txt"
    note.write_text("Planned text")
    return note


def drop_claim(*projects):
    git(origin_of(projects[0]), "update-ref", "-d", CLAIM_REF)
    for project in projects:
        (project.state / "claim-record").unlink(missing_ok=True)


def second_machine(project, name="second"):
    clone = project.main.parent / name
    git(project.main, "clone", "-q", str(origin_of(project)), str(clone))
    git(clone, "config", "user.name", "Repo Owner")
    git(clone, "config", "user.email", "owner@example.invalid")
    (clone / ".env.trello.local").write_text(f"TRELLO_KEY={KEY}\nTRELLO_TOKEN={TOKEN}\n")
    return Project(clone, project.fake, project.mods, project.waits, project.real_transport)


def run_and_remember(case, project):
    project.fake.cards = [make_card(1, "#1 Card", "l-doing")]
    case.assertEqual(project.run("check").code, 0)
    note = str(make_note(case.tmp))
    case.assertEqual(project.run("comment", "1", note, "--run", project.run_id).code, 0)
    (project.state / "handover.md").write_text("card 1: worker thread t1\n")
    case.assertEqual(project.finish().payload, {"finished": True})


def is_listed_as_waiting(project: Project, role: str, text: str) -> bool:
    project.fake.cards = [make_card(1, "#1 Card", role)]
    project.fake.actions = [comment("ours-1", 1, "m-owner", text, 2)]
    project.mods.state.log_posted(project.state, "ours-1")
    return refs(project.report()["waitsOnUs"]) == {"1"}

def ours(project: Project, *rows: tuple[str, int, str, float]) -> None:
    for ident, card, text, hours in rows:
        project.fake.actions.append(comment(ident, card, "m-owner", text, hours))
        project.mods.state.log_posted(project.state, ident)


def save_both_secrets(project, folder):
    return [
        (name, value, project.run("save-secret", name, paste(folder, name, value)))
        for name, value in (("TRELLO_KEY", KEY), ("TRELLO_TOKEN", TOKEN))
    ]


def paste(folder, name, value):
    pasted = folder / name
    pasted.write_text(value + "\n")
    return str(pasted)
