"""One test for each guard that the add-on could lose with no other test failing."""

import json
import os
import shutil

from trello_board import health

from fakes import ADD_ON, TOKEN, ago, comment, make_card, picture
from harness import Case, commit, git, origin_of, ours


class Guards(Case):
    def setUp(self):
        super().setUp()
        self.project.fake.cards = [make_card(1, "#1 Card", "l-doing")]

    def note(self, body, name="note.txt"):
        path = self.tmp / name
        path.write_text(body)
        return str(path)

    def lease(self):
        state = self.project.mods.state
        state_folder = self.project.state
        return state.live_lease(state_folder, 15) or state.take_lease(state_folder, 15)

    def tool(self, script):
        folder = self.tmp / "bin"
        folder.mkdir(exist_ok=True)
        (folder / "gh").write_text(f"#!/bin/sh\n{script}\n")
        (folder / "gh").chmod(0o755)
        self.patch.setenv("PATH", f"{folder}{os.pathsep}{os.environ['PATH']}")

    def fact(self, *command, run=None):
        run = self.lease() if run is None else run
        return self.project.run("fact", "--run", run, "--", *command)

    def recorded(self):
        path = self.project.state / "facts.jsonl"
        return path.read_text() if path.is_file() else ""

    def assert_no_fact(self, result):
        self.assertEqual(result.code, 1, result.text)
        self.assertEqual(self.recorded(), "")

    def test_the_comment_of_a_new_card_is_checked(self):
        described = self.note("Can Sam confirm the total?", "description.txt")
        asked = self.note("@sam can you confirm 40 rows?")
        result = self.project.write(
            "new", "todo", "Export the list", "--description-file", described, "--comment", asked
        )
        self.assertEqual(result.code, 1, result.text)
        self.assertIn("No fact of this run holds: 40", str(result.payload["error"]))
        self.assertEqual(self.project.fake.writes, [])

    def test_no_excerpt_of_a_comment_is_a_fact(self):
        project = self.project
        project.fake.cards = [make_card(n, f"#{n} Card", "l-doing") for n in range(1, 7)]
        project.fake.cards.append(make_card(7, "#7 Card", "l-testing"))
        ours(
            project,
            ("o2", 2, "@sam can you confirm 222 rows?", 30),
            ("o3", 3, "@sam can you confirm 333 rows?", 30),
            ("p3", 3, "@pat thanks, I will look at 444 rows", 29),
            ("o7", 7, "The 555 rows come in the next release", 2),
        )
        project.fake.actions += [
            comment("a1", 1, "m-sam", "There are 111 rows", 2),
            comment("a4", 4, "m-pat", "There are 666 rows", 2),
            comment("a5", 5, "m-owner", "There are 777 rows", -0.01),
        ]
        report = project.report()
        fields = ("requests", "information", "owner", "promises", "silent", "buried", "waitsOnUs")
        for field in fields:
            self.assertTrue(report[field], field)
        said = self.note("111 222 333 444 555 666 777")
        found = project.run("facts", said).payload["unbacked"]
        self.assertEqual(found, ["111", "222", "333", "444", "555", "666", "777"])

    def test_a_key_is_in_no_fact_of_a_card_or_a_command(self):
        project = self.project
        project.fake.actions = [comment("a1", 1, "m-sam", f"The token is {TOKEN}", 2)]
        self.assertEqual(project.run("card", "1", "--run", self.lease()).code, 0)
        self.tool("echo 40")
        self.assertEqual(self.fact("gh", "pr", "view", TOKEN).code, 0)
        self.assertNotIn(TOKEN, self.recorded())
        self.assertIn("***", self.recorded())

    def test_a_card_is_recorded_only_in_the_live_run(self):
        self.lease()
        self.assert_no_fact(self.project.run("card", "1", "--run", "a-dead-run"))

    def test_an_empty_run_id_is_no_live_run(self):
        self.project.state.mkdir(parents=True, exist_ok=True)
        self.assert_no_fact(self.fact("date", run=""))
        (self.project.state / "facts.jsonl").write_text(
            json.dumps({"run": "", "command": ["gh"], "output": "40"}) + "\n"
        )
        self.assertEqual(self.project.run("facts", self.note("40 rows")).code, 1)

    def test_a_staged_fact_command_does_not_count(self):
        project = self.project
        self.tool("echo 40")
        project.configure(factCommands=[["gh", "api"]])
        git(project.main, "add", "trello.json")
        self.assert_no_fact(self.fact("gh", "api", "x"))

    def test_output_over_the_limit_is_no_fact(self):
        self.tool("head -c 2000 /dev/zero | tr '\\000' a")
        self.patch.setattr(self.project.mods.facts, "LIMIT", 1999)
        self.assert_no_fact(self.fact("gh", "pr", "view", "1"))

    def test_a_fact_command_reads_nothing_from_the_caller(self):
        self.tool('echo "read $(cat)"')
        typed = open(self.note("40 rows"))
        self.addCleanup(typed.close)
        before = os.dup(0)
        os.dup2(typed.fileno(), 0)
        try:
            result = self.fact("gh", "pr", "view", "1")
        finally:
            os.dup2(before, 0)
            os.close(before)
        self.assertEqual(result.code, 0, result.text)
        self.assertEqual(result.payload["output"], "read")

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
