"""The member and label commands add or remove one id on a card and change nothing when it is already so."""

import argparse
import re
from pathlib import Path

from trello_board import board, commands
from trello_board.api import Client, Secrets
from trello_board.config import Config
from trello_board.secrets import Place

from harness import Case, parametrize


def session():
    config = Config(
        board="b1",
        account="me",
        allowed=None,
        lists={},
        needs={},
        every_minutes=1.0,
        chase_hours=1.0,
        promise_hours=1.0,
        done_grace_hours=1.0,
        privacy=(re.compile("x"),),
    )
    place = Place(Path("."), Path("."), Path("."))
    return commands.Session(Client(Secrets("k", "t"), dry_run=True), config, place, "me")


class Toggle(Case):
    @parametrize(
        "command, field, ident, extra",
        [
            ("member", "idMembers", "m1", {"username": "@Ann"}),
            ("label", "idLabels", "l1", {"label": "bug"}),
        ],
    )
    @parametrize(
        "action, present, calls",
        [
            ("add", False, [("POST", "/cards/c1/{field}")]),
            ("add", True, []),
            ("remove", True, [("DELETE", "/cards/c1/{field}/{ident}")]),
            ("remove", False, []),
        ],
    )
    def test_a_card_id_toggles_only_when_it_changes(
        self, command, field, ident, extra, action, present, calls
    ):
        card = {"id": "c1", field: [ident] if present else []}
        self.patch.setattr(commands, "member_ids", lambda _session: {"ann": "m1"})
        self.patch.setattr(board, "fetch_names", lambda *_: {"l1": "bug"})
        self.patch.setattr(commands, "resolve_card", lambda _session, _ref: card)
        current = session()
        args = argparse.Namespace(card="c1", action=action, **extra)
        result = getattr(commands, command)(current, args)
        sent = [(item["method"], item["path"]) for item in current.client.planned]
        self.assertEqual(
            sent, [(method, path.format(field=field, ident=ident)) for method, path in calls]
        )
        self.assertEqual("unchanged" in result, not calls)
