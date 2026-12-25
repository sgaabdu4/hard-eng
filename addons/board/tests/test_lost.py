"""A comment of ours whose answer was lost stays ours: it never reads as the owner's words."""

import json
from urllib.parse import urlsplit

from trello_board import api

from fakes import ADD_ON, ago, comment, make_card, picture, refs
from harness import Case, parametrize

TEXT = "**The export is live.**\n\nIt goes out on 30 January."


class Lost(Case):
    def setUp(self):
        super().setUp()
        self.project.fake.cards = [make_card(1, "#1 Card", "l-doing")]
        self.note = self.tmp / "note.txt"
        self.note.write_text("**Ready to try.**\n\nOpen the list today.")

    def lose(self, status=None, body="", lands=True, call=None):
        """The board stores the comment, or not, and no usable answer comes back."""
        project = self.project
        board = project.mods.api.transport
        held = []

        def transport(request):
            if request.get_method() != "POST" or not urlsplit(request.full_url).path.endswith("/comments"):
                return board(request)
            kept = project.state / "posting.json"
            held.append(kept.read_text() if kept.is_file() else "")
            if lands:
                board(request)
            if status is None:
                raise api.TrelloError("Trello could not be reached: timed out")
            return api.Reply(status, {}, body.encode())

        with self.patch.context() as broken:
            broken.setattr(api, "transport", transport)
            result = project.write(*(call or ("comment", "1", str(self.note))))
        self.assertEqual(result.code, 1, result.text)
        project.finish()
        self.held = held
        return result

    def comments(self):
        return [c for c in self.project.fake.writes if c.path.endswith("/comments")]

    def pending(self):
        return (self.project.state / "posting.json").is_file()

    @parametrize("status, body", [(None, ""), (200, "{}"), (502, "gateway"), (302, "")])
    def test_our_comment_with_a_lost_answer_is_never_the_owners(self, status, body):
        self.lose(status, body)
        report = self.project.report()
        self.assertEqual(report["owner"], [])
        self.assertIn("act-1", self.project.mods.state.posted_ids(self.project.state))
        self.assertFalse(self.pending())

    def test_the_intent_is_written_before_the_comment_is_sent(self):
        self.lose()
        self.assertIn("Open the list today.", self.held[0])

    def test_our_comment_with_a_lost_answer_sets_no_due_date(self):
        self.lose()
        result = self.project.write("update", "1", "--due", "2030-01-15T17:00:00+00:00", "--from", "act-1")
        self.assertEqual(result.code, 1, result.text)
        self.assertIn("no comment of the owner", str(result.payload["error"]))

    def test_the_same_comment_again_is_not_posted_twice(self):
        self.lose()
        again = self.project.write("comment", "1", str(self.note))
        self.assertEqual(again.code, 0, again.text)
        self.assertEqual(again.payload["comment"], "act-1")
        self.assertEqual(len(self.comments()), 1)
        self.assertFalse(self.pending())

    def test_a_comment_that_shows_later_is_still_ours(self):
        project = self.project
        self.lose(lands=False)
        self.assertEqual(project.report()["owner"], [])
        project.finish()
        self.assertTrue(self.pending())
        path = f"/cards/card1/actions/comments"
        project.fake.reply(path, self.note.read_text().rstrip())
        self.assertEqual(project.report()["owner"], [])

    def test_a_comment_by_hand_with_other_words_stays_the_owners(self):
        project = self.project
        self.lose(lands=False)
        project.fake.reply("/cards/card1/actions/comments", "Stop, do not release it")
        self.assertEqual(refs(project.report()["owner"]), {"1"})

    def test_a_refused_comment_leaves_no_intent(self):
        self.lose(400, "bad text", lands=False)
        self.assertFalse(self.pending())

    def test_an_intent_that_never_landed_goes_after_a_week(self):
        project = self.project
        self.lose(lands=False)
        later = project.state / "posting.json"
        later.write_text(later.read_text().replace(ago(0)[:10], ago(24 * 8)[:10]))
        project.report()
        self.assertFalse(self.pending())

    @parametrize("name", ["settled.json", "posting.json"])
    @parametrize("row", ['[{"card": "card1"}]', '[{"at": "soon"}]', '[{"at": 5}]', "[{"])
    def test_a_damaged_record_stops_with_its_name(self, name, row):
        project = self.project
        (project.state / name).write_text(row)
        for step in (("check",), ("comment", "1", str(self.note))):
            result = project.write(*step) if step[1:] else project.run(*step)
            self.assertEqual(result.code, 1, result.text)
            self.assertIn(f"{name} in the state folder cannot be read", str(result.payload["error"]))
        self.assertEqual(self.comments(), [])

    def shot(self, name="a.png"):
        return str(picture(self.tmp / name))

    def uploads(self):
        return [c for c in self.project.fake.writes if c.path.endswith("/attachments")]

    def assert_once(self, call, pictures=1):
        """The step again reports the comment that is there, and sends no second one."""
        again = self.project.write(*call)
        self.assertEqual(again.code, 0, again.text)
        self.assertEqual(again.payload["comment"], "act-1")
        self.assertIs(again.payload["alreadyPosted"], True)
        self.assertEqual((len(self.comments()), len(self.uploads())), (1, pictures))

    def test_a_comment_with_a_picture_is_neither_uploaded_nor_posted_twice(self):
        for name in ("a.png", "a [1].webm"):
            self.reset()
            call = ("comment", "1", str(self.note), "--image", self.shot(name))
            self.lose(call=call)
            self.assert_once(call)

    def test_a_picture_with_a_closing_line_is_not_posted_twice(self):
        rules = dict.fromkeys(self.project.mods.commands.UI_RULES, "Checked on the picture.")
        shot = str(picture(self.tmp / "new.png", uiRules=rules))
        call = ("comment", "1", str(self.note), "--image", shot)
        self.lose(call=call)
        self.assert_once(call)

    def testing_move(self):
        self.note.write_text("**Ready to try.**\n\n@sam open the list today.")
        return (
            *("move", "1", "testing", "--comment", str(self.note)),
            *("--proof", self.shot(), "--shows", "The new list"),
        )

    def test_a_testing_move_is_done_once(self):
        call = self.testing_move()
        self.lose(call=call)
        self.assert_once(call)
        self.assertEqual(self.project.fake.cards[0]["idList"], "l-testing")

    def test_a_move_that_fails_after_its_comment_posts_none_twice(self):
        project, call = self.project, self.testing_move()
        board = project.mods.api.transport

        def transport(request):
            if request.get_method() == "PUT":
                return api.Reply(502, {}, b"gateway")
            return board(request)

        with self.patch.context() as broken:
            broken.setattr(api, "transport", transport)
            self.assertEqual(project.write(*call).code, 1)
        self.assert_once(call)

    @parametrize("shown", [False, True])
    def test_steps_in_between_lose_no_record_of_the_comment(self, shown):
        project = self.project
        project.fake.cards.append(make_card(2, "#2 Card", "l-doing"))
        call = ("comment", "1", str(self.note), *(("--image", self.shot()) if shown else ()))
        self.lose(call=call)
        other = self.tmp / "other.txt"
        other.write_text("**On it.**")
        lease = project.write("move", "2", "todo")
        self.assertEqual(lease.code, 0, lease.text)
        run = project.mods.state.live_lease(project.state, 15)
        for step in (
            (*call, "--dry-run"),
            ("card", "1", "--run", run),
            ("label", "2", "add", "Needs Sam", "--run", run),
        ):
            result = project.run(*step)
            self.assertEqual(result.code, 0, result.text)
            if "--dry-run" in step:
                self.assertEqual(result.payload["dryRun"], [])
        project.finish()
        project.report()
        self.assert_once(call, int(shown))

    def later(self, hours):
        """The state and the board as they are that many hours later."""
        project = self.project
        for name in ("posting.json", "settled.json"):
            if (path := project.state / name).is_file():
                rows = json.loads(path.read_text())
                for row in rows:
                    row["at"] = ago(hours)
                path.write_text(json.dumps(rows))
        for action in project.fake.actions:
            action["date"] = ago(hours)

    def assert_new(self, call, pictures=0):
        """The same words are posted as a new comment."""
        posted, uploaded = len(self.comments()), len(self.uploads())
        result = self.project.write(*call)
        self.assertEqual(result.code, 0, result.text)
        self.assertNotIn("alreadyPosted", result.payload)
        self.assertEqual((len(self.comments()), len(self.uploads())), (posted + 1, uploaded + pictures))

    def test_the_same_words_are_posted_again_after_a_repeated_step_found_them(self):
        call = self.testing_move()
        self.lose(call=call)
        self.assert_once(call)
        self.project.fake.actions.append(comment("a1", 1, "m-sam", "It is still wrong, please fix", -0.1))
        self.assert_new(call, pictures=1)

    def test_a_plain_comment_is_posted_again_after_a_repeated_step_found_it(self):
        call = ("comment", "1", str(self.note))
        self.lose()
        self.assert_once(call, pictures=0)
        self.assert_new(call)

    @parametrize("checked", [False, True])
    def test_a_comment_that_only_check_found_stops_no_later_one(self, checked):
        for hours, answered in ((72, False), (25, False), (3, True)):
            self.reset()
            project = self.project
            self.lose()
            if checked:
                project.report()
                project.finish()
            self.later(hours)
            if answered:
                project.fake.actions.append(comment("a1", 1, "m-sam", "It is still wrong, please fix", 1))
            self.assertEqual(project.report()["owner"], [])
            self.assert_new(("comment", "1", str(self.note)))

    def test_an_answer_within_the_run_that_lost_the_comment_makes_no_second_one(self):
        project, call = self.project, ("comment", "1", str(self.note))
        with self.patch.context() as still:
            still.setattr(project.mods.state, "end_lease", lambda *_: False)
            self.lose()
        project.fake.actions.append(comment("a1", 1, "m-sam", "Thanks", -0.1))
        self.assertEqual(project.run(*call, "--dry-run").payload["dryRun"], [])
        self.assert_once(call, pictures=0)

    def test_a_comment_that_shows_during_the_upload_is_not_posted_again(self):
        project, call = self.project, ("comment", "1", str(self.note), "--image", self.shot())
        self.lose(lands=False, call=call)
        sent = json.loads((project.state / "posting.json").read_text())[0]["text"]
        board = project.mods.api.transport

        def transport(request):
            if urlsplit(request.full_url).path.endswith("/attachments"):
                project.fake.reply("/cards/card1/actions/comments", sent)
            return board(request)

        with self.patch.context() as late:
            late.setattr(api, "transport", transport)
            result = project.write(*call)
        self.assertEqual(result.code, 0, result.text)
        self.assertEqual(result.payload["comment"], "act-1")
        self.assertEqual(self.comments(), [])

    def test_a_comment_that_never_landed_is_posted_by_the_step_again(self):
        call = ("comment", "1", str(self.note), "--image", self.shot())
        self.lose(lands=False, call=call)
        again = self.project.write(*call)
        self.assertEqual(again.code, 0, again.text)
        self.assertNotIn("alreadyPosted", again.payload)
        self.assertEqual(len(self.comments()), 1)

    @parametrize(
        "call, broken, lands, uploads",
        [
            (("move", "1", "done", "--proof", "a.png", "--shows", "The new list"), "PUT 1", True, 2),
            (("move", "1", "doing", "--proof", "a.png"), "PUT 1", False, 2),
            (("comment", "1", "note.txt", "--image", "a.png"), "POST 2", False, 2),
            (("comment", "1", "note.txt", "--image", "a.png", "b.png"), "POST 2", False, 3),
            (("upload", "1", "a.png"), "POST 1", True, 2),
        ],
    )
    def test_a_repeated_step_may_upload_its_pictures_again_as_the_guide_says(self, call, broken, lands, uploads):
        """An upload has no words to know it by, so the guide tells the agent to look for the extra one."""
        guide = (ADD_ON / "references/state.md").read_text()
        self.assertIn("each try may have uploaded its own copy", guide)
        self.assertIn("`detach` each one that no comment shows", guide)
        self.shot()
        self.shot("b.png")
        call = tuple(str(self.tmp / word) if word.endswith((".png", ".txt")) else word for word in call)
        board, (method, place), seen = self.project.mods.api.transport, broken.split(), []

        def transport(request):
            seen.extend([method] if request.get_method() == method else [])
            fails = request.get_method() == method and len(seen) == int(place)
            reply = board(request) if lands or not fails else None
            return api.Reply(502, {}, b"gateway") if fails else reply

        with self.patch.context() as failing:
            failing.setattr(api, "transport", transport)
            self.assertEqual(self.project.write(*call).code, 1)
        again = self.project.write(*call)
        self.assertEqual(again.code, 0, again.text)
        self.assertNotIn("alreadyPosted", again.payload)
        self.assertEqual(len(self.uploads()), uploads)

    def test_a_comment_that_was_deleted_is_posted_again(self):
        project = self.project
        self.lose()
        project.report()
        project.fake.actions.clear()
        again = project.write("comment", "1", str(self.note))
        self.assertEqual(again.payload["comment"], "act-2", again.text)

    def test_the_same_words_with_another_picture_stop_with_a_message(self):
        self.lose(call=("comment", "1", str(self.note), "--image", self.shot()))
        other = self.project.write("comment", "1", str(self.note), "--image", self.shot("b.png"))
        self.assertEqual(other.code, 1, other.text)
        self.assertIn("other pictures (a.png)", str(other.payload["error"]))
        self.assertEqual((len(self.comments()), len(self.uploads())), (1, 1))

    def test_the_same_words_on_another_card_and_after_a_good_answer_are_posted(self):
        project = self.project
        project.fake.cards.append(make_card(2, "#2 Card", "l-doing"))
        self.lose()
        for _ in range(2):
            result = project.write("comment", "2", str(self.note))
            self.assertEqual(result.code, 0, result.text)
            self.assertNotIn("alreadyPosted", result.payload)
        self.assertEqual(len(self.comments()), 3)
