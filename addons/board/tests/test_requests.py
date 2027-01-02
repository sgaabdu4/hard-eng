"""A request of a person is listed as theirs, once, for as long as it stands."""

import shutil
import urllib.request
from collections.abc import Iterator
from datetime import timedelta
from pathlib import Path
from typing import override

from fakes import (
    NOW,
    Data,
    ago,
    comment,
    create_action,
    edit_comment,
    make_action,
    make_card,
    move_action,
    picture,
    refs,
)
from harness import Case, parametrize


def no_change(*_args: object) -> None:
    """A step of the board that changes nothing."""


def no_rows(*_args: object) -> list[Data]:
    return []


def excerpts(items: list[dict[str, str]]) -> list[str]:
    return [item["excerpt"] for item in items]


class Requests(Case):
    @override
    def setUp(self) -> None:
        super().setUp()
        self.project.fake.cards = [make_card(1, "#1 Card", "l-doing")]
        self.state = self.project.mods.state

    def report(self) -> dict[str, list[dict[str, str]]]:
        found = self.project.report()
        self.state.end_lease(self.project.state, self.project.run_id)
        return found

    def reply(self, ident: str, hours: float) -> None:
        self.project.fake.actions.append(comment(ident, 1, "m-owner", "Ready", hours))
        self.state.log_posted(self.project.state, ident)

    def since(self, **saved: object) -> None:
        self.state.save_state(self.project.state, saved)

    def spoil(self, name: str, broken: str) -> tuple[Path, bytes]:
        path = self.project.state / name
        kept = path.read_bytes()
        if name == "posted.log":
            path.unlink()
            path.mkdir()
        else:
            path.write_text(broken)
        return path, kept

    @parametrize("name, broken", [("posted.log", ""), ("state.json", "{"), ("state.json", "[]")])
    def test_unreadable_history_stops_every_step_and_is_not_rewritten(
        self, name: str, broken: str
    ) -> None:
        self.since(firstCheck=ago(10))
        self.reply("ours", 3)
        self.project.fake.actions.append(comment("manual", 1, "m-owner", "Please wait", 2))
        note = self.tmp / "note.txt"
        note.write_text("Noted.")
        path, kept = self.spoil(name, broken)
        writes = len(self.project.fake.writes)
        for result in (self.project.run("check"), self.project.write("comment", "1", str(note))):
            self.assertEqual(result.code, 1, result.text)
            self.assertIn(
                f"{name} in the state folder cannot be read", str(result.payload["error"])
            )
        self.assertEqual(len(self.project.fake.writes), writes)
        if path.is_dir():
            self.assertEqual(list(path.iterdir()), [])
            shutil.rmtree(path)
        else:
            self.assertEqual(path.read_text(), broken)
        path.write_bytes(kept)
        self.state.end_lease(self.project.state, self.state.live_lease(self.project.state, 15))
        self.assertEqual(excerpts(self.report()["owner"]), ["Please wait"])

    def test_an_edit_by_hand_from_the_shared_account_is_listed(self) -> None:
        self.since(firstCheck=ago(10))
        self.project.fake.actions.append(
            edit_comment(comment("manual", 1, "m-owner", "Make it red", 4), 2)
        )
        self.reply("ours", 3)
        report = self.report()
        self.assertEqual(excerpts(report["owner"]), ["Make it red"])

    @parametrize(
        "kind, data, shown",
        [
            (
                "addAttachmentToCard",
                {"attachment": {"id": "a", "name": "new.png"}},
                "[image] new.png",
            ),
            ("updateCard", {"old": {"desc": "before"}}, "[description edited]"),
        ],
    )
    @parametrize(
        "who, logged, owner", [("m-owner", False, 1), ("m-owner", True, 0), ("m-sam", False, 0)]
    )
    def test_a_picture_or_description_by_hand_is_listed(
        self, kind: str, data: dict[str, object], shown: str, who: str, logged: bool, owner: int
    ) -> None:
        self.since(firstCheck=ago(10))
        self.project.fake.actions = [make_action("act", kind, 1, who, 2, **data)]
        if logged:
            self.state.log_posted(self.project.state, "act")
        report = self.report()
        self.assertEqual(excerpts(report["owner"]), [shown] * owner)
        self.assertEqual(excerpts(report["requests"]), [shown] * (who == "m-sam"))

    @parametrize("command", ["upload", "new"])
    def test_our_own_picture_or_description_is_no_instruction(self, command: str) -> None:
        self.since(firstCheck=ago(10))
        if command == "upload":
            args = ["upload", "1", str(picture(self.tmp / "shot.png"))]
        else:
            details = self.write_note("Can Sam confirm the total?", "d.txt")
            asked = self.write_note("@sam can you confirm the total?")
            args = ["new", "todo", "Export the list", "--description-file", details]
            args += ["--comment", asked]
        result = self.project.write(*args)
        self.assertEqual(result.code, 0, result.text)
        self.state.end_lease(self.project.state, self.project.run_id)
        kinds = {str(a["type"]) for a in self.project.fake.actions}
        self.assertIn("addAttachmentToCard" if command == "upload" else "updateCard", kinds)
        self.assertEqual(self.report()["owner"], [])

    def test_a_dry_run_of_a_new_card_reads_nothing_of_its_description(self) -> None:
        details = self.write_note("Can Sam confirm the total?", "d.txt")
        asked = self.write_note("@sam can you confirm the total?")
        args = ["new", "todo", "Export the list", "--description-file", details]
        result = self.project.run(*args, "--comment", asked, "--dry-run")
        self.assertEqual(result.code, 0, result.text)
        self.assertIn("desc", result.text)
        paths = [call.path for call in self.project.fake.calls]
        self.assertNotIn("/cards/new-card/actions", paths)
        self.assertEqual(self.state.posted_ids(self.project.state), set())

    def refuse_the_read_after_a_write(self) -> None:
        """The board answers each read that looks for our own upload or description with 503."""
        real = self.project.mods.api.transport

        def refusing(request: urllib.request.Request) -> object:
            url = request.full_url
            if "filter=addAttachmentToCard" in url or "filter=updateCard%3Adesc" in url:
                return self.project.mods.api.Reply(503, {}, b"down")
            return real(request)

        self.patch.setattr(self.project.mods.api, "transport", refusing)

    @parametrize("command", ["upload", "comment", "move", "new"])
    def test_a_finished_write_stands_when_the_read_after_it_is_refused(self, command: str) -> None:
        shot = str(picture(self.tmp / "shot.png"))
        asked = self.write_note("@sam can you confirm the total?")
        if command == "upload":
            args = ["upload", "1", shot]
        elif command == "comment":
            args = ["comment", "1", asked, "--image", shot]
        elif command == "move":
            args = ["move", "1", "testing", "--proof", shot]
            args += ["--shows", "The new total", "--comment", asked]
        else:
            details = self.write_note("Can Sam confirm the total?", "d.txt")
            args = ["new", "todo", "Export the list", "--description-file", details]
            args += ["--comment", asked]
        self.refuse_the_read_after_a_write()
        result = self.project.write(*args)
        self.assertEqual(result.code, 0, result.text)
        fake = self.project.fake
        if command == "upload":
            self.assertIn("att-1", str(result.payload["attachments"]))
        elif command == "new":
            self.assertEqual(result.payload["addedMembers"], ["sam"])
        uploads = [c for c in fake.writes if c.path.endswith("/attachments")]
        self.assertEqual(len(uploads), 0 if command == "new" else 1)

    @parametrize("fault", ["the read is refused", "a later file fails"])
    def test_an_upload_of_ours_is_never_a_picture_by_hand(self, fault: str) -> None:
        self.since(firstCheck=ago(10))
        args = ["upload", "1", str(picture(self.tmp / "shot.png"))]
        if fault == "the read is refused":
            self.refuse_the_read_after_a_write()
        else:
            args.append(str(picture(self.tmp / "next.png")))
            self.fail_the_second_upload()
        result = self.project.write(*args)
        self.assertEqual(result.code, int(fault == "a later file fails"), result.text)
        self.state.end_lease(self.project.state, self.project.run_id)
        self.assertEqual(self.report()["owner"], [])

    def fail_the_second_upload(self) -> None:
        real = self.project.mods.api.transport
        uploads: list[str] = []

        def failing(request: urllib.request.Request) -> object:
            if request.get_method() == "POST" and request.full_url.endswith("/attachments"):
                uploads.append(request.full_url)
                if len(uploads) == 2:
                    return self.project.mods.api.Reply(503, {}, b"down")
            return real(request)

        self.patch.setattr(self.project.mods.api, "transport", failing)

    def reply_after_a_new_comment(self, at: float) -> None:
        """A comment comes in after the check, and then we reply."""
        self.project.fake.actions.append(comment("new", 1, "m-sam", "Also fix Save", at))
        result = self.project.write("comment", "1", self.write_note("The title is blue."))
        self.assertEqual(result.code, 0, result.text)
        self.state.end_lease(self.project.state, self.project.run_id)

    @parametrize("at, listed", [(-0.01, ["Also fix Save"]), (0.5, []), (-0.5, ["Also fix Save"])])
    def test_our_reply_hides_no_request_that_came_after_the_read(
        self, at: float, listed: list[str]
    ) -> None:
        fake = self.project.fake
        fake.actions = [comment("old", 1, "m-sam", "Make the title blue", 4)]
        self.assertEqual(excerpts(self.report()["requests"]), ["Make the title blue"])
        self.reply_after_a_new_comment(at)
        self.assertEqual(excerpts(self.report()["requests"]), listed)
        self.assertEqual(excerpts(self.report()["requests"]), listed)

    def test_a_local_clock_that_runs_ahead_hides_no_request(self) -> None:
        fake = self.project.fake
        real = self.project.mods.api.transport

        def dated(request: urllib.request.Request) -> object:
            reply = real(request)
            reply.headers["date"] = "Tue, 15 Jan 2030 12:00:00 GMT"
            return reply

        self.patch.setattr(self.project.mods.api, "transport", dated)
        self.patch.setattr(self.state, "utc_now", lambda: NOW + timedelta(minutes=10))
        fake.actions = [comment("old", 1, "m-sam", "Make the title blue", 4)]
        self.assertEqual(excerpts(self.report()["requests"]), ["Make the title blue"])
        self.reply_after_a_new_comment(-0.02)
        self.assertEqual(excerpts(self.report()["requests"]), ["Also fix Save"])

    def test_a_comment_read_in_the_second_of_the_answer_is_not_listed_again(self) -> None:
        fake = self.project.fake
        real = self.project.mods.api.transport

        def dated(request: urllib.request.Request) -> object:
            reply = real(request)
            reply.headers["date"] = "Tue, 15 Jan 2030 12:00:00 GMT"
            return reply

        self.patch.setattr(self.project.mods.api, "transport", dated)
        # A Date header has whole seconds, so this comment reads as later than its own answer.
        fake.actions = [comment("old", 1, "m-sam", "Make the title blue", -0.0001)]
        self.assertEqual(excerpts(self.report()["requests"]), ["Make the title blue"])
        result = self.project.write("comment", "1", self.write_note("The title is blue."))
        self.assertEqual(result.code, 0, result.text)
        self.state.end_lease(self.project.state, self.project.run_id)
        self.assertEqual(excerpts(self.report()["requests"]), [])

    def test_a_comment_newer_than_an_edit_seen_in_the_check_is_not_hidden(self) -> None:
        fake = self.project.fake
        fake.cards = [make_card(1, "#1 Card", "l-doing", dateLastActivity=ago(-0.01))]
        old = comment("asked", 1, "m-sam", "Make it blue", 5)
        fake.actions = [old]
        self.since(checkedAt=ago(1))
        real = self.project.mods.api.transport

        def meanwhile(request: urllib.request.Request) -> object:
            # After the board's actions were read: a new comment, then an edit of the old one.
            if "/cards/card1/actions" in request.full_url and len(fake.actions) == 1:
                fake.actions.append(comment("new", 1, "m-sam", "Also fix Save", -0.01))
                edit_comment(old, -0.015)
            return real(request)

        self.patch.setattr(self.project.mods.api, "transport", meanwhile)
        self.assertEqual(excerpts(self.report()["requests"]), ["Make it blue"])
        result = self.project.write("comment", "1", self.write_note("It is blue."))
        self.assertEqual(result.code, 0, result.text)
        self.state.end_lease(self.project.state, self.project.run_id)
        # The edit came after the check began, so it is listed once more beside the new one.
        listed = excerpts(self.report()["requests"])
        self.assertEqual(listed, ["Also fix Save", "Make it blue"])

    def test_an_edit_read_on_a_later_page_hides_no_comment(self) -> None:
        fake = self.project.fake
        self.patch.setattr(self.project.mods.board, "PAGE", 1)
        fake.cards = [make_card(1, "#1 Card", "l-doing", dateLastActivity=ago(2))]
        old = comment("asked", 1, "m-sam", "Make it blue", 0.5)
        fake.actions = [old, make_action("fill", "updateCard", 1, "m-sam", 0.4)]
        self.since(checkedAt=ago(1))
        real = self.project.mods.api.transport

        def meanwhile(request: urllib.request.Request) -> object:
            # Between the first and the second page of the board's actions: a new comment, then an edit of an older one.
            if "/actions" in request.full_url and "before=" in request.full_url and len(fake.actions) == 2:
                fake.actions.append(comment("new", 1, "m-sam", "Also fix Save", -0.01))
                edit_comment(old, -0.015)
            return real(request)

        self.patch.setattr(self.project.mods.api, "transport", meanwhile)
        self.report()
        result = self.project.write("comment", "1", self.write_note("It is blue."))
        self.assertEqual(result.code, 0, result.text)
        self.state.end_lease(self.project.state, self.project.run_id)
        self.assertIn("Also fix Save", excerpts(self.report()["requests"]))

    @parametrize("header", ["not a date", "Tue, 15 Jan 2030 12:00:00"])
    def test_a_date_header_that_cannot_be_read_stops_no_check(self, header: str) -> None:
        real = self.project.mods.api.transport

        def dated(request: urllib.request.Request) -> object:
            reply = real(request)
            reply.headers["date"] = header
            return reply

        self.patch.setattr(self.project.mods.api, "transport", dated)
        self.project.fake.actions = [comment("asked", 1, "m-sam", "Make it blue", 4)]
        self.assertEqual(excerpts(self.report()["requests"]), ["Make it blue"])

    def test_a_question_asked_after_a_late_request_stays_open(self) -> None:
        self.project.fake.cards = [make_card(1, "#1 Card", "l-doing", idLabels=["lb-sam"])]
        self.project.fake.actions = [comment("new", 1, "m-sam", "Also fix Save", 90)]
        self.project.fake.actions.append(comment("ours", 1, "m-owner", "Which blue?", 80))
        self.state.log_posted(self.project.state, "ours", ago(100))
        report = self.report()
        self.assertEqual(excerpts(report["requests"]), ["Also fix Save"])
        self.assertEqual(excerpts(report["silent"]), ["Which blue?"])

    def test_a_log_line_with_no_read_time_still_counts(self) -> None:
        self.state.log_posted(self.project.state, "first")
        self.state.log_posted(self.project.state, "second", ago(1))
        self.assertEqual(self.state.posted_ids(self.project.state), {"first", "second"})
        self.assertEqual(self.state.posted_reads(self.project.state), {"second": ago(1)})

    def test_an_edit_of_our_reply_hides_no_later_request(self) -> None:
        self.reply("ours", 3)
        edit_comment(self.project.fake.actions[-1], 1)
        self.project.fake.actions.append(comment("asked", 1, "m-sam", "Also fix Save", 2))
        self.assertEqual(excerpts(self.report()["requests"]), ["Also fix Save"])

    @parametrize("data", [{"action": {"id": "gone"}}, {}])
    def test_a_deleted_comment_leaves_the_requests(self, data: dict[str, object]) -> None:
        fake = self.project.fake
        fake.actions = [
            comment("gone", 1, "m-sam", "Fix the title", 3),
            comment("stays", 1, "m-sam", "Fix Save", 2),
        ]
        self.assertEqual(len(self.report()["requests"]), 2)
        self.assertEqual(len(self.report()["requests"]), 2)
        del fake.actions[0]
        fake.actions.append(make_action("del", "deleteComment", 1, "m-sam", 0, **data))
        self.assertEqual(excerpts(self.report()["requests"]), ["Fix Save"])

    def test_an_edit_just_before_the_last_check_is_read_once(self) -> None:
        fake = self.project.fake
        at = 1 + 3 / 3600
        fake.cards = [
            make_card(1, "#1 Card", "l-doing", dateLastActivity=ago(at)),
            make_card(2, "#2 Card", "l-doing", dateLastActivity=ago(3)),
        ]
        fake.actions = [edit_comment(comment("asked", 1, "m-sam", "Make it blue", 5), at)]
        self.since(checkedAt=ago(1))
        self.assertEqual(excerpts(self.report()["requests"]), ["Make it blue"])
        self.assertEqual(excerpts(self.report()["requests"]), ["Make it blue"])
        self.assertNotIn("/cards/card2/actions", [call.path for call in fake.calls])

    def test_a_reorder_claims_no_earlier_change_as_ours(self) -> None:
        # A card that stays in its list gets no list change from the board.
        self.patch.setattr(self.project.fake, "moved", no_change)
        self.project.fake.actions = [create_action("by-hand", 1, "m-owner", 2)]
        result = self.project.write("move", "1", "doing")
        self.assertEqual(result.code, 0, result.text)
        self.assertEqual(self.state.posted_ids(self.project.state), set())

    def test_a_move_records_its_own_action_and_no_other(self) -> None:
        self.project.fake.actions = [
            move_action("by-sam", 1, "l-testing", -1, who="m-sam"),
            move_action("other-list", 1, "l-done", -1),
        ]
        result = self.project.write(
            "move", "1", "testing", "--comment", self.ready_note(), "--check", "Tap it."
        )
        self.assertEqual(result.code, 0, result.text)
        ours = [a["id"] for a in self.project.fake.actions if a["type"] == "updateCard"][-1]
        posted = self.state.posted_ids(self.project.state)
        self.assertEqual(posted, {str(result.payload["comment"]), ours})

    def test_an_earlier_move_to_the_same_list_is_not_claimed(self) -> None:
        self.patch.setattr(self.project.fake, "moved", no_change)
        lists = {"listBefore": {"id": "l-doing"}, "listAfter": {"id": "l-done"}}
        self.project.fake.actions = [make_action("by-hand", "updateCard", 1, "m-owner", 2, **lists)]
        result = self.project.write("move", "1", "done")
        self.assertEqual(result.code, 0, result.text)
        self.assertEqual(self.state.posted_ids(self.project.state), set())

    def test_a_move_is_ours_when_the_card_left_another_list_than_read(self) -> None:
        real = self.project.fake.moved

        def moved(ident: str, list_id: str) -> None:
            # A person moved the card after this step read it.
            self.project.fake.cards[0]["idList"] = "l-todo"
            real(ident, list_id)

        self.patch.setattr(self.project.fake, "moved", moved)
        result = self.project.write("move", "1", "done")
        self.assertEqual(result.code, 0, result.text)
        ours = {a["id"] for a in self.project.fake.actions if a["type"] == "updateCard"}
        self.assertEqual(self.state.posted_ids(self.project.state), ours)

    def after_our_move(self, *later: Data) -> None:
        real = self.project.fake.moved

        def moved(ident: str, list_id: str) -> None:
            real(ident, list_id)
            self.project.fake.actions.extend(later)

        self.patch.setattr(self.project.fake, "moved", moved)

    def move_done(self) -> tuple[set[str], list[str]]:
        result = self.project.write("move", "1", "done")
        self.assertEqual(result.code, 0, result.text)
        reads = [
            c.query["limit"] for c in self.project.fake.calls if c.path == "/cards/card1/actions"
        ]
        return self.state.posted_ids(self.project.state), reads

    def test_a_later_move_to_the_same_list_is_not_claimed_instead_of_ours(self) -> None:
        self.after_our_move(move_action("by-hand", 1, "l-done", -1))
        self.assertEqual(self.move_done(), ({"act-1"}, ["20", "20"]))

    def test_our_move_is_found_behind_twenty_later_changes(self) -> None:
        self.after_our_move(*(move_action(f"later-{n}", 1, "l-todo", -1 - n) for n in range(20)))
        self.assertEqual(self.move_done(), ({"act-1"}, ["20", "20", "1000"]))

    def test_an_old_move_behind_twenty_changes_is_not_claimed(self) -> None:
        self.patch.setattr(self.project.fake, "moved", no_change)
        self.project.fake.actions = [move_action("long-ago", 1, "l-done", 50)]
        self.project.fake.actions += [
            move_action(f"old-{n}", 1, "l-todo", 1 + n) for n in range(20)
        ]
        self.assertEqual(self.move_done(), (set(), ["20", "20", "1000"]))

    def test_a_deletion_on_many_cards_reads_the_saved_events_once(self) -> None:
        class Events(list[object]):
            reads = 0

            @override
            def __iter__(self) -> Iterator[object]:
                self.reads += 1
                return super().__iter__()

        board = self.project.mods.board
        self.patch.setattr(board, "paged", no_rows)
        cards = (1, 2, 3)
        events = Events(
            board.Event(f"c{n}", f"card{n}", "comment", ago(1), "sam", "Fix") for n in cards
        )
        deletions = [make_action(f"d{n}", "deleteComment", n, "m-sam", 0) for n in cards]
        self.assertEqual(board.deleted_comments(None, deletions, events), {"c1", "c2", "c3"})
        self.assertEqual(events.reads, 1)

    def ready_note(self) -> str:
        path = self.tmp / "note.txt"
        path.write_text("**Ready to try.**\n\n@sam please look.")
        return str(path)

    @parametrize(
        "kind",
        ["createCard", "copyCard", "convertToCardFromCheckItem", "moveCardToBoard", "emailCard"],
    )
    def test_a_card_that_comes_onto_the_board_is_a_request(self, kind: str) -> None:
        self.project.fake.actions = [make_action("in", kind, 1, "m-sam", 2)]
        report = self.report()
        self.assertEqual(excerpts(report["requests"]), ["[made the card]"])

    def test_a_card_that_leaves_the_board_is_no_request(self) -> None:
        self.project.fake.actions = [make_action("out", "moveCardFromBoard", 1, "m-sam", 2)]
        self.assertEqual(refs(self.report()["requests"]), set())
