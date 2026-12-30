"""Smaller faults in posts, cards, reports and error messages."""

import http.client
from pathlib import Path

from trello_board import api, board, commands, config, health

from fakes import BOARD, make_card
from harness import Case, ours, parametrize


class Faults(Case):
    def setUp(self):
        super().setUp()
        self.project.fake.cards = [make_card(1, "#1 Card", "l-doing")]

    def note(self, body, name="note.txt"):
        path = self.tmp / name
        path.write_text(body)
        return str(path)

    def assert_refused(self, result, reason):
        self.assertEqual(result.code, 1, result.text)
        self.assertIn(reason, str(result.payload["error"]))
        self.assertEqual(self.project.fake.writes, [])

    def test_a_link_to_another_board_or_card_is_refused_in_each_comment(self):
        for link in ("https://trello.com/b/OUTSIDE", "https://trello.com/c/OUTSIDE"):
            asked = self.note(f"@sam please try {link}")
            self.assert_refused(self.project.write("comment", "1", asked), "OUTSIDE")
            moved = self.project.write("move", "1", "testing", "--comment", asked, "--check", "Tap it.")
            self.assert_refused(moved, "OUTSIDE")
        own = self.note(f"Open https://trello.com/b/{BOARD} and https://trello.com/c/sl1 now.")
        self.assertEqual(self.project.write("comment", "1", own).code, 0)

    def test_a_new_card_keeps_its_description_when_the_comment_fails(self):
        def lost(*_args):
            raise commands.TrelloError("timed out")

        self.patch.setattr(commands, "post_comment", lost)
        details = "Can Sam confirm the total?"
        result = self.project.write(
            "new", "todo", "Export the list", "--description-file", self.note(details, "d.txt"),
            "--comment", self.note("@sam can you confirm the total?"),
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
    def test_open_work_beside_finished_work_waits_on_us(self, text, listed):
        self.project.fake.cards = [make_card(1, "#1 Card", "l-testing")]
        ours(self.project, ("o1", 1, text, 2))
        self.assertEqual(bool(self.project.report()["waitsOnUs"]), listed)

    @parametrize("line, reopen", [("unresolved", False), ("waits for the resolve", True)])
    def test_the_word_unresolved_is_no_wait_for_the_resolve(self, line, reopen):
        issues = [{"id": "ERR-4", "lastSeen": "2030-01-02T08:00:00Z", "cameBack": False}]
        found = health.with_owners(issues, f"ERR-4 card 5: {line}", {"5"})
        self.assertIs(found[0]["reopen"], reopen)

    @parametrize("role, asked", [("l-done", False), ("l-doing", True)])
    def test_a_done_card_asks_for_no_needs_label(self, role, asked):
        self.project.fake.cards = [make_card(1, "#1 Card", role)]
        ours(self.project, ("o1", 1, "@sam please confirm?", 2))
        self.assertEqual(bool(self.project.report()["labels"]), asked)

    def test_a_rename_keeps_the_card_number(self):
        other = self.project.write("update", "1", "--name", "#7 Better title")
        self.assert_refused(other, "--renumber")
        for name in ("Better title", "#1 Better title"):
            result = self.project.write("update", "1", "--name", name)
            self.assertEqual(result.code, 0, result.text)
            self.assertEqual(self.project.fake.writes[-1].form, {"name": "#1 Better title"})

    @parametrize("title", ['"Help"', "'Help'"])
    def test_a_link_with_a_title_gives_its_address_alone(self, title):
        url = "https://example.invalid/help"
        self.assertEqual(board.source_links(f"[{url}]({url} {title})"), {url})

    def test_an_interrupted_answer_is_reported(self):
        class Cut:
            def read(self):
                raise http.client.IncompleteRead(b"partial")

        self.assertEqual(api.read_body(Cut()), b"")

        def cut(*_args):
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
    def test_a_damaged_trigger_file_is_told_apart_from_none(self, content, broken):
        self.patch.setenv("HOME", str(self.tmp))
        path = self.tmp / config.TRIGGER_DESCRIPTOR
        if content is not None:
            path.parent.mkdir(parents=True)
            path.write_text(content)
        found = config.inspect_trigger(self.project.main)
        self.assertEqual(("unreadable" in found, found["installed"]), (broken, False))

    def test_a_long_attachment_name_is_saved(self):
        names = ["b" * 250 + ".png", "b" * 250 + ".log", "é" * 130 + ".png", "shot.png"]
        self.project.fake.attachments = [
            {"id": f"{number:024}", "name": name, "isUpload": True, "date": "2030-01-01T00:00:00Z"}
            for number, name in enumerate(names)
        ]
        result = self.project.run("download", "1", "--dir", str(self.tmp / "saved"))
        self.assertEqual(result.code, 0, result.text)
        saved = [Path(path).name for path in result.payload["paths"]]
        self.assertEqual(len(set(saved)), 4)
        self.assertEqual([name[-4:] for name in saved], [name[-4:] for name in names])
        self.assertEqual(saved[3], f"{3:024}-shot.png")

    def test_a_bad_date_or_undecodable_text_is_an_error_message(self):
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
    def test_markdown_hides_no_prose_rule(self, body, reason):
        with self.raises(api.TrelloError, match=reason):
            config.refuse_wall(body)
        config.refuse_wall("https://example.invalid/api\n\nThe list is ready.")
        first = "The new title and the new layout of the app are ready today."
        second = "Please open the app and check the new title at the top of the screen."
        config.refuse_wall(f"**{first}** {second}")
