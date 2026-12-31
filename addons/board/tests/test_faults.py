"""Smaller faults in posts, cards, reports and error messages."""

import http.client
from pathlib import Path
from typing import NoReturn, override

from fakes import BOARD, KEY, make_card, modules
from harness import Case, ours, parametrize

TRELLO = modules()
api, board, commands = TRELLO.api, TRELLO.board, TRELLO.commands
config, health = TRELLO.config, TRELLO.health


class Faults(Case):
    @override
    def setUp(self) -> None:
        super().setUp()
        self.project.fake.cards = [make_card(1, "#1 Card", "l-doing")]

    def test_a_link_to_another_board_or_card_is_refused_in_each_comment(self) -> None:
        for link in ("https://trello.com/b/OUTSIDE", "https://trello.com/c/OUTSIDE"):
            asked = self.write_note(f"@sam please try {link}")
            self.assert_refused(self.project.write("comment", "1", asked), "OUTSIDE")
            moved = self.project.write(
                "move", "1", "testing", "--comment", asked, "--check", "Tap it."
            )
            self.assert_refused(moved, "OUTSIDE")
        own = self.write_note(
            f"Open https://trello.com/b/{BOARD} and https://trello.com/c/sl1 now."
        )
        self.assertEqual(self.project.write("comment", "1", own).code, 0)

    @parametrize(
        "body, kind, message",
        [
            ("invalid token", api.TokenRefused, "revoked or expired; make a new one"),
            ("Expired token", api.TokenRefused, "revoked or expired; make a new one"),
            ("invalid key", api.TokenRefused, "check the key in the secrets"),
            (f"invalid key {KEY}", api.TokenRefused, "check the key in the secrets"),
            ("unauthorized permission requested", api.TokenRefused, "no right to this board"),
        ],
    )
    def test_a_401_names_what_trello_refused(
        self, body: str, kind: type[Exception], message: str
    ) -> None:
        self.project.fake.rejections = [(401, dict[str, str](), body)]
        with self.raises(api.Refused, match=message) as caught:
            api.Client(api.Secrets(KEY, "t")).send("GET", "/boards/x", {}, [])
        self.assertIs(type(caught.exception), kind)
        self.assertNotIn(KEY, str(caught.exception))
        self.assertNotIn(body, str(caught.exception))

    def test_a_new_card_keeps_its_description_when_the_comment_fails(self) -> None:
        def lost(*_args: object) -> NoReturn:
            raise commands.TrelloError("timed out")

        self.patch.setattr(commands, "post_comment", lost)
        details = "Can Sam confirm the total?"
        result = self.project.write(
            "new",
            "todo",
            "Export the list",
            "--description-file",
            self.write_note(details, "d.txt"),
            "--comment",
            self.write_note("@sam can you confirm the total?"),
        )
        self.assertIn("a later step failed", str(result.payload["error"]))
        self.assertEqual(list(self.project.fake.descriptions.values()), [details])

    @parametrize(
        "text, listed",
        [
            ("Save is live. Export is not built yet.", True),
            ("I’m fixing Save.", True),
            ("Export was not built yet. It is live.", False),
        ],
    )
    def test_open_work_beside_finished_work_waits_on_us(self, text: str, listed: bool) -> None:
        self.project.fake.cards = [make_card(1, "#1 Card", "l-testing")]
        ours(self.project, ("o1", 1, text, 2))
        self.assertEqual(bool(self.project.report()["waitsOnUs"]), listed)

    @parametrize("line, reopen", [("unresolved", False), ("waits for the resolve", True)])
    def test_the_word_unresolved_is_no_wait_for_the_resolve(self, line: str, reopen: bool) -> None:
        issues = [{"id": "ERR-4", "lastSeen": "2030-01-02T08:00:00Z", "cameBack": False}]
        found = health.with_owners(issues, f"ERR-4 card 5: {line}", {"5"})
        self.assertIs(found[0]["reopen"], reopen)

    @parametrize("role, asked", [("l-done", False), ("l-doing", True)])
    def test_a_done_card_asks_for_no_needs_label(self, role: str, asked: bool) -> None:
        self.project.fake.cards = [make_card(1, "#1 Card", role)]
        ours(self.project, ("o1", 1, "@sam please confirm?", 2))
        self.assertEqual(bool(self.project.report()["labels"]), asked)

    def test_a_rename_keeps_the_card_number(self) -> None:
        other = self.project.write("update", "1", "--name", "#7 Better title")
        self.assert_refused(other, "--renumber")
        for name in ("Better title", "#1 Better title"):
            result = self.project.write("update", "1", "--name", name)
            self.assertEqual(result.code, 0, result.text)
            self.assertEqual(self.project.fake.writes[-1].form, {"name": "#1 Better title"})

    @parametrize("title", ['"Help"', "'Help'"])
    def test_a_link_with_a_title_gives_its_address_alone(self, title: str) -> None:
        url = "https://example.invalid/help"
        self.assertEqual(board.source_links(f"[{url}]({url} {title})"), {url})

    def test_an_interrupted_answer_is_reported(self) -> None:
        class Cut:
            def read(self) -> NoReturn:
                raise http.client.IncompleteRead(b"partial")

        self.assertEqual(api.read_body(Cut()), b"")

        def cut(*_args: object) -> NoReturn:
            raise http.client.IncompleteRead(b"partial")

        self.patch.setattr(health, "unresolved_issues", cut)
        tracker = {"url": "https://sentry.example", "organization": "acme", "project": "web"}
        self.project.configure(errorTracker=tracker)
        with (self.project.main / ".env.trello.local").open("a") as env:
            env.write("SENTRY_ACCESS_TOKEN=tracker-token\n")
        result = self.project.run("check")
        self.assertEqual(result.code, 0, result.text)
        self.assertIs(result.payload["healthy"], False)
        self.assertIn("Error tracker", str(result.payload["notChecked"]))

    @parametrize("content, broken", [(None, False), ("{", True), ("[]", True)])
    def test_a_damaged_trigger_file_is_told_apart_from_none(
        self, content: str | None, broken: bool
    ) -> None:
        self.patch.setenv("HOME", str(self.tmp))
        path = self.tmp / config.TRIGGER_DESCRIPTOR
        if content is not None:
            path.parent.mkdir(parents=True)
            path.write_text(content)
        found = config.inspect_trigger(self.project.main)
        self.assertEqual(("unreadable" in found, found["installed"]), (broken, False))

    def test_a_long_attachment_name_is_saved(self) -> None:
        names = [
            "b" * 250 + ".png",
            "b" * 250 + ".log",
            "é" * 130 + ".png",
            "shot.png",
            "c." + "d" * 30,
        ]
        self.project.fake.attachments = [
            {"id": f"{number:024}", "name": name, "isUpload": True, "date": "2030-01-01T00:00:00Z"}
            for number, name in enumerate(names)
        ]
        result = self.project.run("download", "1", "--dir", str(self.tmp / "saved"))
        self.assertEqual(result.code, 0, result.text)
        paths = result.payload["paths"]
        assert isinstance(paths, list)
        saved = [Path(str(path)).name for path in paths]
        self.assertEqual(len(set(saved)), 5)
        self.assertEqual([name[-4:] for name in saved], [name[-4:] for name in names])
        self.assertEqual(saved[3:], [f"{3:024}-shot.png", f"{4:024}-{names[4]}"])

    def test_a_bad_date_or_undecodable_text_is_an_error_message(self) -> None:
        self.assert_refused(self.project.run("download", "1", "--since", "yesterday"), "--since")
        path = self.tmp / "bad.txt"
        path.write_bytes(bytes([255]))
        self.assert_refused(self.project.write("comment", "1", str(path)), "bad.txt")
        described = self.project.write("new", "todo", "Card", "--description-file", str(path))
        self.assert_refused(described, "description")

    @parametrize(
        "body, reason",
        [
            ("https://example.invalid/ API is ready", "technical word"),
            ("```\nsee\n```", "code formatting"),
        ],
    )
    def test_markdown_hides_no_prose_rule(self, body: str, reason: str) -> None:
        with self.raises(api.TrelloError, match=reason):
            config.refuse_wall(body)
        config.refuse_wall("https://example.invalid/api\n\nThe list is ready.")
        first = "The new title and the new layout of the app are ready today."
        second = "Please open the app and check the new title at the top of the screen."
        config.refuse_wall(f"**{first}** {second}")
