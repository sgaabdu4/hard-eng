"""One test for each guard that the add-on could lose with no other test failing."""

import shutil

from trello_board import health

from fakes import ADD_ON, ago, make_card, picture
from harness import Case, commit, git, origin_of


class Guards(Case):
    def setUp(self):
        super().setUp()
        self.project.fake.cards = [make_card(1, "#1 Card", "l-doing")]

    def note(self, body, name="note.txt"):
        path = self.tmp / name
        path.write_text(body)
        return str(path)

    def test_an_empty_run_id_is_no_live_run(self):
        result = self.project.run("comment", "1", self.note("**On it.**"), "--run", "")
        self.assertEqual(result.code, 1, result.text)
        self.assertEqual(self.project.fake.writes, [])

    def test_a_ticked_due_date_is_no_slip_and_a_move_to_testing_tells_one(self):
        project = self.project
        project.fake.cards = [
            make_card(1, "#1 Card", "l-doing", due=ago(50), dueComplete=True),
            make_card(2, "#2 Card", "l-doing", due=ago(50)),
        ]
        done = project.write("move", "1", "done")
        self.assertEqual(done.code, 0, done.text)
        self.assertNotIn("slip", done.payload)
        note = self.note("**Ready to try.**\n\n@sam please look.")
        tested = project.write("move", "2", "testing", "--comment", note, "--check", "Tap it.")
        self.assertEqual(tested.code, 0, tested.text)
        self.assertEqual(tested.payload["slip"], "due 2030-01-13, done 2030-01-15 (UTC)")

    def test_the_same_add_on_in_other_commits_is_not_old(self):
        project = self.project
        copy = project.main / ".agents/skills/trello-coordinator"
        shutil.copytree(ADD_ON / "scripts", copy / "scripts")
        commit(project.main, "add-on release one")
        git(project.main, "push", "-q", "origin", "main")
        self.patch.setattr(health, "add_on_folder", lambda: copy.resolve())
        other = self.tmp / "other"
        git(self.tmp, "clone", "-q", str(origin_of(project)), str(other))
        git(other, "config", "user.name", "O")
        git(other, "config", "user.email", "o@example.invalid")
        for checkout in (other, project.main):
            (checkout / ".agents/skills/trello-coordinator/scripts/trello.py").write_text("new = 2\n")
            commit(checkout, f"add-on release two in {checkout.name}")
        git(other, "push", "-q", "origin", "main")
        result = project.run("check")
        self.assertEqual(result.code, 0, result.text)

    def test_a_phone_number_is_never_posted(self):
        result = self.project.write("comment", "1", self.note("Call +44 7700 900123 today."))
        self.assertEqual(result.code, 1, result.text)
        self.assertIn("phone number", str(result.payload["error"]))
        self.assertEqual(self.project.fake.writes, [])

    def test_the_name_of_a_picture_is_no_phone_number(self):
        project = self.project
        note = self.note("**Here it is.**\n\nPlease look.")
        for name in ("Screen Shot 2030-01-15 123045.png", "1736942400123.png"):
            shot = str(picture(self.tmp / name))
            for call in (("upload", "1", shot), ("comment", "1", note, "--image", shot), ("move", "1", "done", "--proof", shot)):
                result = project.write(*call)
                self.assertEqual(result.code, 0, (call, result.text))
        table = self.note("a,b", "export-2030-01-15-1230.csv")
        self.assertEqual(project.write("upload", "1", table).code, 0)
        writes = len(project.fake.writes)
        mail = self.note("a,b", "sam@example.test.csv")
        self.assertIn("email", str(project.write("upload", "1", mail).payload["error"]))
        shown = project.write("move", "1", "done", "--proof", shot, "--shows", "Call 07700 900123")
        self.assertIn("phone number", str(shown.payload["error"]))
        self.assertEqual(len(project.fake.writes), writes)
