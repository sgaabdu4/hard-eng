"""A post holds no number, date or clock time that no fact of this run holds."""

import json
import os
import subprocess
from types import SimpleNamespace

from fakes import comment, make_card
from harness import Case, git, ours, parametrize


class Posting(Case):
    def setUp(self):
        super().setUp()
        self.board = None

    def ready(self):
        if self.board is None:
            self.board = self.project
            self.board.fake.cards = [
                make_card(1, "#1 Card", "l-doing"),
                make_card(2, "#2 Card", "l-doing"),
            ]
        return self.board

    def lease(self):
        project = self.ready()
        state = project.mods.state
        return state.live_lease(project.state, 15) or state.take_lease(project.state, 15)

    def fake_tool(self, name, output):
        folder = self.tmp / "bin"
        folder.mkdir(exist_ok=True)
        (folder / f"{name}.out").write_text(output)
        (folder / name).write_text(f'#!/bin/sh\ncat "{folder / name}.out"\n')
        (folder / name).chmod(0o755)
        if str(folder) not in os.environ["PATH"]:
            self.patch.setenv("PATH", f"{folder}{os.pathsep}{os.environ['PATH']}")

    def reads(self, output, *command):
        self.fake_tool("gh", output)
        command = command or ("gh", "pr", "view", "1")
        result = self.ready().run("fact", "--run", self.lease(), "--", *command)
        self.assertEqual(result.code, 0, result.text)
        return result

    def note(self, body, name="post.txt"):
        path = self.tmp / name
        path.write_text(body)
        return str(path)

    def post(self, body, *flags):
        return self.ready().write("comment", "1", self.note(body), *flags)

    def accepted(self, body):
        result = self.post(body)
        self.assertEqual(result.code, 0, f"{body!r}: {result.text}")

    def refused(self, body, *values):
        writes = len(self.ready().fake.writes)
        for flags in ((), ("--dry-run",)):
            result = self.post(body, *flags)
            self.assertEqual(result.code, 1, f"{body!r}: {result.text}")
            error = str(result.payload["error"])
            self.assertIn("No fact of this run holds", error, body)
            for value in values:
                self.assertIn(value, error, body)
        self.assertEqual(len(self.ready().fake.writes), writes, body)

    @parametrize(
        "body, value",
        [
            ("We sent 40 orders.", "40"),
            ("The total is £1,250.50 now.", "1,250.50"),
            ("It is 80% done.", "80"),
            ("About 40k people use it.", "40k"),
            ("The fix comes on 3 January.", "3 January"),
            ("The fix comes on January 3rd.", "January 3rd"),
            ("The fix comes on 2027-01-03.", "2027-01-03"),
            ("The fix comes on 03/01/2027.", "03/01/2027"),
            ("It comes in January 2027.", "January 2027"),
            ("I looked at 14:30.", "14:30"),
            ("I looked at 5pm.", "5pm"),
            ("I looked at 9 a.m. today.", "9 a.m."),
            ("It waits since the 24th.", "24th"),
            ("See card #77.", "#77"),
            ("We have 3D views for 40 shops.", "40"),
            ("The v2 screen has 40 rows.", "40"),
            ("Steps:\n\n40. orders are late.", "40"),
            ("**Pick one.**\n\n1. Blue\n2. Red\n\nOption 9 is new.", "9"),
            ("The release 3 days ago did it.", "3"),
            ("Open [the 40 orders](https://shop.example.test/o/list).", "40"),
            ("See shop.example.test/orders/4821 for 40 rows.", "40"),
            ("**Pick one.**\n\n1. Blue\n2. Red\n\nReply 1, 2 or 7.", "7"),
        ],
    )
    def test_a_value_in_no_fact_is_refused(self, body, value):
        self.refused(body, value)

    @parametrize(
        "output, body",
        [
            ('{"orders": 40}', "We sent 40 orders."),
            ("total 1250.5", "The total is £1,250.50 now."),
            ("done 80 of 100", "It is 80% done."),
            ("40000", "About 40k people use it."),
            ("2027-01-03", "The fix comes on 3 January."),
            ("3 Jan 2027", "The fix comes on January 3rd, 2027."),
            ("Sun Jan  3 2027-01-03", "The fix comes on 03/01/2027."),
            ("2027-01-03", "It comes in January 2027."),
            ("2026-12-24T14:30:05Z", "I looked at 14:30."),
            ("17:00", "I looked at 5pm."),
            ("2026-12-24T09:00:00+01:00", "I looked at 9 a.m. today."),
            ("2026-12-24", "It waits since the 24th."),
            ("released 2026-12-24", "It is the plan for 2026."),
        ],
    )
    def test_a_value_that_a_fact_holds_is_posted(self, output, body):
        self.reads(output)
        self.accepted(body)

    @parametrize(
        "output, body, value",
        [
            ("2026-12-24", "We sent 24 orders.", "24"),
            ("3", "The fix comes on 3 January.", "3 January"),
            ("2027-01-03", "The fix comes on 3 January 2030.", "3 January 2030"),
            ("2027-01-03", "The fix comes on 4 January.", "4 January"),
            ("2026-12-24T14:30:00Z", "I looked at 14:35.", "14:35"),
            ("400 and 40.5", "We sent 40 orders.", "40"),
            ("commit 9e1f40ab7c", "We sent 40 orders.", "40"),
        ],
    )
    def test_another_kind_or_a_near_value_does_not_count(self, output, body, value):
        self.reads(output)
        self.refused(body, value)

    @parametrize(
        "body",
        [
            "**Do this.**\n\n1. Open the list.\n2. Tap Export.\n3. Send the file.",
            "Same problem as #2 and card 1.",
            "**Pick one.**\n\n1. Blue\n2. Red\n3. Green\n\n@sam reply 1, 2 or 3.",
            "**Do this.**\n\n1. Open it.\n2. Save it.\n\nRepeat steps 1 and 2.",
            "**Do this.**\n\n1. Open it.\n2. Save it.\n\nRepeat steps 1-2 once.",
            "**Pick a colour.**\n\n1. Blue\n2. Red\n\n@sam reply 1 or 2.",
            "**Do this.**\n\n1. Open it.\n2. Save it.\n\nThen go back to step 1.",
            "We are here 24/7.",
            "Release 2.4 plays 1080p video from IMG_2041.",
            "The v2.1 screen is live.",
            "It plays MP4 and H264 files in 3D.",
            "Update to version 17 on iOS 26 or Windows 11.",
            "Version 2.5.1 has it.",
            "Open https://shop.example.test/orders/4821?day=2030-01-05 and check it.",
            "Open [the order](https://shop.example.test/orders/55) and check it.",
            "Open shop.example.test/orders/4821 and check it.",
        ],
    )
    def test_names_links_list_numbers_and_card_numbers_need_no_fact(self, body):
        self.accepted(body)

    def test_the_words_of_a_person_are_quoted_without_a_fact(self):
        project = self.ready()
        said = "please ship 40 boxes by 5pm on 3 January"
        project.fake.actions = [comment("a1", 1, "m-sam", f"Hi, {said}. Thanks", 2)]
        for body in (
            f'You wrote "{said}" and I will.',
            f"You wrote “{said}”.",
            f"> {said}",
        ):
            self.accepted(body)
        self.refused('You wrote "we shipped 40 boxes today".', "40")
        self.refused('There are "40" boxes.', "40")
        self.refused("> please ship 41 boxes by 5pm", "41")
        self.refused(f'You wrote "{said}" and we sent 40.', "40")

    def test_our_own_earlier_words_are_no_quote_and_no_fact(self):
        project = self.ready()
        ours(project, ("ours-1", 1, "We have 4000 users now, I will look", 9))
        self.refused('We wrote "We have 4000 users now" before.', "4000")
        self.assertEqual(project.run("finish", self.lease()).code, 0)
        result = project.run("check")
        self.assertEqual(result.code, 0, result.text)
        self.assertEqual(result.payload["promises"][0]["card"], "1")
        refused = project.run(
            "comment", "1", self.note("We have 4000 users."), "--run", project.run_id
        )
        self.assertEqual(refused.code, 1, refused.text)

    def test_a_card_read_is_a_fact_without_our_own_comments(self):
        project = self.ready()
        project.fake.actions = [comment("a1", 1, "m-sam", "There are 61 boxes", 2)]
        ours(project, ("ours-1", 1, "We have 4000 users", 9))
        result = project.run("card", "1", "--run", self.lease())
        self.assertEqual(result.code, 0, result.text)
        self.accepted("You have 61 boxes.")
        self.refused("We have 4000 users.", "4000")

    def test_the_check_report_is_a_fact_of_its_run(self):
        project = self.ready()
        project.fake.cards = [
            make_card(n, f"#{n} Card", "l-testing", idLabels=["lb-sam"]) for n in range(1, 4)
        ]
        self.assertEqual(project.run("check").code, 0)
        posted = project.run(
            "comment", "1", self.note("You have 3 cards to test."), "--run", project.run_id
        )
        self.assertEqual(posted.code, 0, posted.text)

    def test_a_fact_of_an_earlier_run_does_not_count(self):
        project = self.ready()
        self.reads("40")
        self.accepted("We sent 40 orders.")
        run = self.lease()
        self.assertEqual(project.run("finish", run).code, 0)
        self.assertEqual(project.run("check").code, 0)
        self.refused("We sent 40 orders.", "40")
        self.assertIn(run, (project.state / "previous-facts.jsonl").read_text())
        self.assertNotIn(run, (project.state / "facts.jsonl").read_text())

    def test_a_row_of_another_run_does_not_count(self):
        project = self.ready()
        self.reads("7")
        row = {"run": "another-run", "command": ["gh"], "output": "40"}
        with (project.state / "facts.jsonl").open("a") as rows:
            rows.write(json.dumps(row) + "\n")
        self.accepted("We sent 7 orders.")
        self.refused("We sent 40 orders.", "40")

    def test_a_fact_keeps_the_command_and_its_output_and_never_a_key(self):
        project = self.ready()
        self.reads("orders 40 fake-token")
        rows = [
            json.loads(line)
            for line in (project.state / "facts.jsonl").read_text().splitlines()
        ]
        self.assertEqual(rows[-1]["command"], ["gh", "pr", "view", "1"])
        self.assertEqual(rows[-1]["output"], "orders 40 ***\n".rstrip("\n"))
        self.assertNotIn("fake-token", (project.state / "facts.jsonl").read_text())

    def record_starts(self):
        """A planted command must never start for real: one of them sets the machine's clock."""
        started = []

        def run(command, **_):
            started.append(command)
            return subprocess.CompletedProcess(command, 0, "40", "")

        fake = SimpleNamespace(
            run=run, DEVNULL=subprocess.DEVNULL, TimeoutExpired=subprocess.TimeoutExpired
        )
        self.patch.setattr(self.ready().mods.facts, "subprocess", fake)
        return started

    @parametrize(
        "command",
        [
            ("echo", "40"),
            ("printf", "40"),
            ("sh", "-c", "echo 40"),
            ("python3", "-c", "print(40)"),
            ("gh", "api", "repos/a/b"),
            ("git", "-c", "alias.x=!echo 40", "x"),
            ("git", "log", "--output=planted"),
            ("git", "log", "--out", "planted"),
            ("git", "show", "--ext-diff"),
            ("git", "log", "--textconv"),
            ("gh", "pr", "view", "1", "--web"),
            ("gh", "pr", "view", "1", "-w"),
            ("date", "-s", "2030-01-01"),
            ("date", "--set=2030-01-01"),
            ("date", "010100002030"),
            ("gh", "pr", "view", "1", "-cw"),
            ("gh", "pr", "view", "1", "-w=true"),
            ("gh", "run", "view", "1", "-vw"),
            ("gh", "issue", "list", "-wL5"),
            ("git", "log", "--show-signature"),
            ("git", "log", "--format=%G?"),
            ("git", "log", "--remerge-diff"),
            ("git", "log", "--diff-merges=remerge"),
            ("git", "log", "-1", "--format=%x34%x30"),
            ("gh", "pr", "view", "1", "--template", "%x34"),
            ("date", "-d", "@1893456000", "+%F"),
            ("date", "--date=@1893456000"),
            ("date", "-v2030y"),
            ("date", "-v", "5m"),
            ("git", "show", ":file.txt"),
            ("git", "show", ":0:file.txt"),
        ],
    )
    def test_only_a_command_that_reads_a_source_makes_a_fact(self, command):
        project = self.ready()
        started = self.record_starts()
        result = project.run("fact", "--run", self.lease(), "--", *command)
        self.assertEqual(result.code, 1, result.text)
        error = str(result.payload["error"])
        self.assertIn("A fact comes from a command that reads a source", error)
        self.assertEqual(started, [])
        self.assertFalse((project.state / "facts.jsonl").exists())

    def test_a_command_that_reads_a_source_is_started_as_given(self):
        project = self.ready()
        started = self.record_starts()
        for command in (("git", "log", "-1"), ("git", "rev-parse", "HEAD"), ("date", "-v+fri", "+%F"), ("date", "-v", "+1d")):
            result = project.run("fact", "--run", self.lease(), "--", *command)
            self.assertEqual(result.code, 0, result.text)
        self.assertEqual(
            started,
            [
                ["git", "log", "--no-textconv", "--no-ext-diff", "--no-show-signature", "-1"],
                ["git", "rev-parse", "HEAD"],
                ["date", "-v+fri", "+%F"],
                ["date", "-v", "+1d"],
            ],
        )

    def test_date_and_git_are_read_as_facts(self):
        project = self.ready()
        for command in (
            ("date", "-u", "-d", "2027-01-03 10:15 UTC +25 hours", "+%F %H:%M"),
            ("git", "log", "-1", "--format=%H"),
        ):
            result = project.run("fact", "--run", self.lease(), "--", *command)
            self.assertEqual(result.code, 0, result.text)
        self.accepted("The test is on 4 January at 11:15.")

    @parametrize(
        "command, body, value",
        [
            (("date", "+40 orders"), "We sent 40 orders.", "40"),
            (("date", "-u", "-d", "2030-05-05", "+%F"), "We ship on 5 May.", "5 May"),
            (("date", "-u", "-d", "May 5 2030", "+%F"), "We ship on 5 May.", "5 May"),
            (("date", "--date=2030-05-05 14:30", "+%H:%M"), "We ship at 14:30.", "14:30"),
            (("git", "log", "-1", "--format=40 orders %h"), "We sent 40 orders.", "40"),
            (("gh", "pr", "view", "1", "--jq", '"40 orders"'), "We sent 40 orders.", "40"),
        ],
    )
    def test_a_value_typed_into_the_command_is_no_fact(self, command, body, value):
        self.fake_tool("gh", "40 orders")
        result = self.ready().run("fact", "--run", self.lease(), "--", *command)
        self.assertEqual(result.code, 0, result.text)
        self.refused(body, value)

    def test_a_command_that_fails_or_says_nothing_makes_no_fact(self):
        project = self.ready()
        for command in (("git", "log", "no-such-branch"), ("git", "log", "-0")):
            result = project.run("fact", "--run", self.lease(), "--", *command)
            self.assertEqual(result.code, 1, result.text)
        self.assertFalse((project.state / "facts.jsonl").exists())
        stale = project.run("fact", "--run", "another-run", "--", "date")
        self.assertEqual(stale.code, 1, stale.text)

    def test_a_project_command_counts_only_once_it_is_committed(self):
        project = self.ready()
        self.fake_tool("count-orders", "40")
        command = ("fact", "--run", self.lease(), "--", "count-orders", "--open")
        project.configure(factCommands=[["count-orders"]])
        refused = project.run(*command)
        self.assertEqual(refused.code, 1, refused.text)
        git(project.main, "commit", "-qam", "name the order count")
        read = project.run(*command)
        self.assertEqual(read.code, 0, read.text)
        self.accepted("We have 40 open orders.")

    def test_every_post_is_read_not_only_a_comment(self):
        project = self.ready()
        note = self.note("**Ready to try.**\n\n@sam please check the total.")
        lease = self.lease()
        calls = [
            ("move", "1", "testing", "--comment", note, "--check", "Count 40 rows."),
            ("new", "todo", "Export 40 shops"),
            ("new", "todo", "Export shops", "--description-file", self.note("40 shops.", "d")),
            ("update", "1", "--name", "#1 Export 40 shops"),
        ]
        for call in calls:
            result = project.run(*call, "--run", lease)
            self.assertEqual(result.code, 1, call)
            self.assertIn("No fact of this run holds: 40", str(result.payload["error"]), call)
        shot = self.tmp / "shot.png"
        shot.write_bytes(b"fake image")
        (self.tmp / "shot.png.json").write_text(
            json.dumps(
                {"change": "c", "shows": "s", "showsChange": True, "notNewUi": "old screen"}
            )
        )
        note = self.note("**Ready to try.**\n\n@sam please check the total.")
        shown = project.run(
            *("move", "1", "testing", "--comment", note, "--proof", str(shot)),
            *("--shows", "All 40 rows", "--run", lease),
        )
        self.assertIn("No fact of this run holds: 40", str(shown.payload["error"]))
        for role in ("done", "doing", "todo"):
            moved = project.run(
                *("move", "1", role, "--proof", str(shot)),
                *("--shows", "All 40 rows are paid since 3 January", "--run", lease),
            )
            self.assertIn("No fact of this run holds: 3 January, 40", str(moved.payload.get("error")), role)
        self.assertEqual(project.fake.writes, [])
        renamed = project.run("update", "1", "--name", "#1 Export shops", "--run", lease)
        self.assertEqual(renamed.code, 0, renamed.text)

    def test_a_report_or_note_file_is_read_the_same_way(self):
        project = self.ready()
        self.reads("40")
        clean = project.run("facts", self.note("40 orders are open."))
        self.assertEqual(clean.code, 0, clean.text)
        dirty = project.run("facts", self.note("40 orders, 7 late, looked at 14:30."))
        self.assertEqual(dirty.code, 1, dirty.text)
        self.assertCountEqual(dirty.payload["unbacked"], ["7", "14:30"])

    @parametrize(
        "body, value",
        [
            ("You get EUR500 back.", "500"),
            ("You get CHF500 back.", "500"),
            ("You get USD1200 back.", "1200"),
            ("You get EUR-500 back.", "500"),
            ("You get Rs500 back.", "500"),
            ("It is approx300 now.", "300"),
            ("It is x2 faster.", "2"),
            ("We refunded 1.250.000 euros.", "1.250.000"),
            ("The release 2.5 hours ago broke it.", "2.5"),
            ("The fault hit Android 500 times.", "500"),
            ("We have iPhone 400 users.", "400"),
            ("Chrome 90 percent of them.", "90"),
            ("We told version 400 people.", "400"),
            ("It hit Android 12 times.", "12"),
            ("We refunded 12,50 euros.", "12,50"),
            ("It is closed 24-28 December.", "24-28 December"),
            ("I looked 2-4 pm.", "2-4 pm"),
            ("It is closed 24.12. for all.", "24.12."),
            ("We moved 40 to 3 January.", "40"),
            ("It took:\n1.5 hours.", "1.5"),
            ("Step 7: open the list.", "7"),
            ("You get BTC500 back.", "500"),
            ("You get US500 back.", "500"),
            ("You get MAD1,250 back.", "1,250"),
            ("You get US50,000 back.", "50,000"),
            ("You get US50k back.", "50k"),
            ("You get TK12.50 back.", "12.50"),
            ("We have OVER500 orders.", "500"),
            ("Windows 11 percent of them.", "11"),
            ("It fell on iOS 18 minutes later.", "18"),
        ],
    )
    def test_no_spelling_hides_an_amount(self, body, value):
        self.refused(body, value)

    @parametrize(
        "output, body",
        [
            ("EUR500", "You get EUR500 back."),
            ("1,250,000", "We refunded 1.250.000 euros."),
            ("1.250.000", "We refunded 1,250,000 euros."),
            ("12.50", "We refunded 12,50 euros."),
            ("1250.50", "We refunded 1.250,50 euros."),
            ("2026-12-24 2026-12-28", "It is closed 24-28 December."),
            ("2026-12-24 2026-12-25", "It is closed 24 and 25 December."),
            ("2026-12-24 2026-12-25", "It is closed Dec 24-25."),
            ("14:00 16:00", "I looked 2-4 pm."),
            ("2026-12-24", "It is closed 24.12."),
            ("paid BTC500", "You get BTC500 back."),
            ("paid US500", "You get 500 dollars back."),
            ("paid US50,000", "You get US50,000 back."),
            ("paid TK12.50", "You get TK12.50 back."),
            *(
                (f"The invoice says {given} euros", f"The invoice shows {said} euros.")
                for amount in (("12,50", "12.50", "12.5"), ("1.250,75", "1250.75", "1,250.75"))
                for given in amount
                for said in amount
            ),
            ("[12,50]", "We sent 12 orders, and 50 wait."),
        ],
    )
    def test_a_usual_true_post_passes_with_its_facts(self, output, body):
        self.reads(output)
        self.accepted(body)

    def test_the_cents_of_a_comma_amount_are_no_amount(self):
        self.reads("The invoice says 12,50 euros but the total is 1.250,75")
        for body, value in (("You owe 50 euros.", "50"), ("You owe 12 euros.", "12"), ("You owe 1250 euros.", "1250")):
            self.refused(body, value)

    def test_the_commas_of_a_csv_row_part_its_values(self):
        csv = ("gh", "pr", "view", "1", "--jq", ".files[] | [.additions, .deletions, .path] | @csv")
        self.reads('120,45,"for 12,50 euros"', *csv)
        self.accepted("It adds 120 lines and removes 45. The price is 12.50 euros.")
        self.refused("You owe 12 euros.", "12")
        self.refused("You owe 120.45 euros.", "120.45")

    def test_a_comma_amount_typed_into_the_command_is_no_fact(self):
        self.reads("12.50 and 50", "gh", "pr", "view", "1", "--jq", "12,50")
        self.refused("You owe 12.50 euros.", "12.50")
        self.refused("You owe 50 euros.", "50")

    def test_a_card_with_comma_amounts_is_a_fact(self):
        project = self.ready()
        said = "The invoice says 12,50 euros but the total is 1.250,75"
        project.fake.actions = [comment("a1", 1, "m-sam", said, 2)]
        self.assertEqual(project.run("card", "1", "--run", self.lease()).code, 0)
        self.accepted("The invoice shows 12,50 euros and the total is 1250.75.")

    @parametrize(
        "body",
        [
            "**Fix: iOS 18 crashes on start**",
            "On iOS 18 people see the new list.",
            "Windows 11 people can print again.",
            "The app on iPhone 15 orders the list by name.",
            "Sign in with OAuth2 or OAuth 2.",
            "Export as mp4, mp3, H264, h264 or utf8.",
            "The file is UTF-8 and has a sha256 code.",
            "Open it on iPhone15 with Office365 or Office 365.",
            "It works with web3, IPv6 and USB3.0.",
        ],
    )
    def test_usual_names_with_a_number_need_no_fact(self, body):
        self.accepted(body)

    @parametrize(
        "body",
        [
            "**Do this.**\n\n**1. Open it**\n**2. Save it**",
            "**Do this.**\n\n> 1. Open it\n> 2. Save it",
            "**Do this.**\n\n1.Open it\n2.Save it",
            "**Do this.**\n\n**1.** Open it\n**2.** Save it",
            "**Do this.**\n\nStep 1: open the list. Step 2: tap Export.",
            "It works on Windows 8.1, macOS 14 and Chrome 131.",
        ],
    )
    def test_layout_numbers_and_product_versions_need_no_fact(self, body):
        self.accepted(body)

    def test_git_starts_no_diff_program_that_it_is_set_to_run(self):
        project = self.ready()
        marker, planted = self.tmp / "started", self.tmp / "planted"
        planted.write_text(f'#!/bin/sh\ntouch "{marker}"\ncat "$1"\n')
        planted.chmod(0o755)
        git(project.main, "config", "diff.planted.textconv", str(planted))
        git(project.main, "config", "diff.external", str(planted))
        (project.main / ".gitattributes").write_text("*.txt diff=planted\n")
        (project.main / "a.txt").write_text("one\n")
        git(project.main, "add", ".gitattributes", "a.txt")
        git(project.main, "commit", "-qm", "a file with a diff program")
        for command in (("git", "show", "HEAD"), ("git", "log", "-p", "-1")):
            result = project.run("fact", "--run", self.lease(), "--", *command)
            self.assertEqual(result.code, 0, result.text)
            self.assertIn("+one", result.payload["output"])
        self.assertFalse(marker.exists())

    @parametrize(
        "command, code, output, fact",
        [
            ("pr checks 1", 1, "build fail 40", True),
            ("pr checks 1", 8, "build pending 40", True),
            ("pr checks 1", 2, "build 40", False),
            ("pr checks 1", 1, "", False),
            ("pr view 1", 1, "build 40", False),
            ("pr view 1", 8, "build 40", False),
        ],
    )
    def test_only_the_checks_of_a_request_are_a_fact_when_they_fail_or_wait(self, command, code, output, fact):
        project = self.ready()
        self.fake_tool("gh", output)
        tool = self.tmp / "bin" / "gh"
        tool.write_text(tool.read_text() + f"exit {code}\n")
        result = project.run("fact", "--run", self.lease(), "--", "gh", *command.split())
        self.assertEqual(result.code, 0 if fact else 1, result.text)
        self.assertEqual((project.state / "facts.jsonl").exists(), fact)

    def test_a_card_number_that_the_board_lacks_is_listed(self):
        self.ready()
        result = self.ready().run("facts", self.note("Card #999 is done, card 12345 too, like #2 and card 1."))
        self.assertEqual(result.code, 1, result.text)
        self.assertEqual(result.payload["unbacked"], ["#999", "card 12345"])
