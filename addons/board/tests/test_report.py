"""Which cards each list of `check` holds."""

from fakes import CONFIG, Project, ago, comment, edit_comment, make_action, make_card, move_action, refs
from harness import Case, parametrize, ours

def with_list(project: Project, role: str, name: str) -> None:
    lists = CONFIG["lists"]
    assert isinstance(lists, dict)
    project.fake.lists.append({"id": f"l-{role}", "name": name})
    project.configure(lists={**lists, role: name})


class Report(Case):
    def test_an_open_card_nobody_touched_is_listed_as_idle(self):
        project = self.project
        with_list(project, "urgent", "Urgent")
        project.fake.cards = [
            make_card(1, "#1 Card", "l-todo", dateLastActivity=ago(50)),
            make_card(2, "#2 Card", "l-doing", dateLastActivity=ago(50)),
            make_card(3, "#3 Card", "l-urgent", dateLastActivity=ago(50)),
            make_card(4, "#4 Card", "l-doing", dateLastActivity=ago(2)),
        ]
        idle = project.report()["idle"]
        assert refs(idle) == {"1", "2", "3"}
        doing = next(found for found in idle if found["card"] == "2")
        assert doing["excerpt"] == "50 hours in Doing with no comment or move"

    def test_a_recent_comment_or_move_keeps_an_open_card_off_the_idle_list(self):
        project = self.project
        with_list(project, "discuss", "Discuss")
        old = {"dateLastActivity": ago(50)}
        project.fake.cards = [
            make_card(1, "#1 Card", "l-doing", **old),
            make_card(2, "#2 Card", "l-todo", **old),
            make_card(3, "#3 Card", "l-testing", **old),
            make_card(4, "#4 Card", "l-done", **old),
            make_card(5, "#5 Card", "l-discuss", **old),
        ]
        project.fake.cards.append(make_card(6, "#6 Card", "l-doing", **old))
        project.fake.actions += [
            comment("c1", 1, "m-sam", "The total is 40.", 2),
            move_action("v2", 2, "l-todo", 3, name="To do"),
        ]
        ours(project, ("o6", 6, "**Working on it.** The export runs tonight.", 2))
        assert project.report()["idle"] == []

    def test_a_bumped_last_activity_does_not_hide_an_idle_card(self):
        project = self.project
        project.fake.cards = [
            make_card(1, "#1 Card", "l-doing", dateLastActivity=ago(0.1)),
            make_card(2, "#2 Card", "l-todo", id="65a1b2c30000000000000000"),
            make_card(3, "#3 Card", "l-doing", dateLastActivity=ago(0.1)),
        ]
        project.fake.actions += [
            comment("c1", 1, "m-sam", "The total is 40.", 50),
            make_action(
                "i1", "addAttachmentToCard", 1, "m-sam", 1, attachment={"name": "a.png"}
            ),
            comment("c3", 3, "m-sam", "The total is 40.", 50),
            make_action("d3", "updateCard", 3, "m-sam", 1, old={"desc": ""}),
        ]
        assert refs(project.report()["idle"]) == {"1", "2", "3"}

    def test_a_ticked_due_date_is_not_overdue(self):
        project = self.project
        project.fake.cards = [
            make_card(1, "#1 Card", "l-doing", due=ago(3), dueComplete=True),
            make_card(2, "#2 Card", "l-doing", due=ago(3)),
        ]
        assert refs(project.report()["overdue"]) == {"2"}

    def test_a_chase_restarts_the_silent_clock(self):
        project = self.project
        project.fake.cards = [make_card(n, f"#{n} Card", "l-doing") for n in (1, 2)]
        ask = "@sam can you confirm the total?"
        chase = "@sam still waiting: can you confirm the total?"
        ours(
            project,
            ("a1", 1, ask, 60),
            ("b1", 1, chase, 0.2),
            ("a2", 2, ask, 60),
            ("b2", 2, chase, 30),
        )
        silent = project.report()["silent"]
        assert refs(silent) == {"2"}
        assert silent[0]["excerpt"] == chase

    def test_a_testing_comment_keeps_the_tester_label(self):
        tmp_path = self.tmp
        project = self.project
        project.fake.cards = [make_card(5, "#5 Job", "l-doing")]
        note = tmp_path / "n.txt"
        note.write_text("**Ready to try.**\n\n@sam the export is live now.")
        moved = project.write(
            "move", "5", "testing", "--comment", str(note), "--check", "Tap Export."
        )
        assert moved.code == 0, moved.text
        project.finish()
        project.fake.cards[0]["idLabels"] = ["lb-sam"]
        report = project.report()
        assert report["labels"] == []
        assert refs(report["testQueue"]) == {"5"}
        project.finish()
        project.fake.actions.append(comment("s1", 5, "m-sam", "Works for me", -0.1))
        gap = project.report()["labels"]
        assert gap and "no open question" in gap[0]["excerpt"]

    def test_the_closing_line_does_not_make_our_comment_a_question(self):
        project = self.project
        project.fake.cards = [make_card(1, "#1 Card", "l-doing")]
        shown = "![new.png](https://files.example.test/att-1.png)"
        note = "**The new list is live.**\n\n@sam it shows the total."
        ours(project, ("a1", 1, f"{note}\n\n{shown}\n\n{project.mods.board.CLOSING}", 60))
        report = project.report()
        for field in ("silent", "buried", "badTags", "labels"):
            assert report[field] == [], field

    def test_buried_leaves_testers_on_testing_cards_alone(self):
        project = self.project
        project.fake.cards = [make_card(5, "#5 Job", "l-testing", idLabels=["lb-sam"])]
        ours(
            project,
            ("a1", 5, "**Ready to try.**\n\n@sam please check the total.", 30),
            ("b1", 5, "@pat thanks, I noted that.", 1),
        )
        report = project.report()
        assert report["buried"] == []
        assert report["silent"] == []
        assert refs(report["testQueue"]) == {"5"}

    def test_an_edit_of_our_own_comment_keeps_its_date(self):
        project = self.project
        project.fake.cards = [make_card(1, "#1 Card", "l-doing")]
        ours(project, ("a1", 1, "**Done.** The total shows now.", 5))
        project.fake.actions.append(
            comment("s1", 1, "m-sam", "The total is wrong on the second page", 3)
        )
        assert refs(project.report()["requests"]) == {"1"}
        project.finish()
        edit_comment(
            project.fake.actions[0], -0.03, "**Done.** The total shows now (typo)."
        )
        project.fake.cards[0]["dateLastActivity"] = ago(0)
        assert refs(project.report()["requests"]) == {"1"}

    def test_a_new_comment_on_an_old_done_card_is_listed(self):
        project = self.project
        project.fake.cards = [
            make_card(n, f"#{n} Card", "l-done", dateLastActivity=ago(1))
            for n in range(1, 11)
        ]
        project.fake.actions = [
            move_action(f"m{n}", n, "l-done", 100, who="m-sam") for n in (*range(1, 9), 10)
        ]
        project.fake.actions += [
            comment("c1", 1, "m-sam", "This broke again", 1),
            comment("c2", 2, "m-guest", "This broke again", 1),
            comment("c3", 3, "m-sam", "Thanks!", 1),
            comment("c5", 5, "m-sam", "This broke again", 5),
            comment("c6", 6, "m-sam", "One more thing", 120),
            make_action("c7", "addAttachmentToCard", 7, "m-sam", 1, attachment={}),
            make_action("c8", "updateCard", 8, "m-sam", 1, old={"desc": "x"}),
            comment("c9", 9, "m-sam", "This broke again", 1),
            comment("c10", 10, "m-sam", "This broke again", 3),
            make_action("i10", "addAttachmentToCard", 10, "m-sam", 1, attachment={}),
        ]
        ours(project, ("o4", 4, "Fixed, it is live.", 1), ("o5", 5, "Fixed again.", 2))
        report = project.report()
        assert refs(report["requests"]) == {"1", "9", "10"}
        assert {item["excerpt"] for item in report["requests"]} == {"This broke again"}
        assert refs(report["information"]) == {"2"}

    def test_thanks_from_a_member_outside_allowed_on_an_old_done_card_is_not_listed(self):
        project = self.project
        project.fake.cards = [make_card(n, f"#{n} Card", "l-done") for n in (1, 2)]
        project.fake.actions = [
            move_action("m1", 1, "l-done", 100),
            move_action("m2", 2, "l-done", 100),
            comment("c1", 1, "m-pat", "Thanks!", 1),
            comment("c2", 2, "m-pat", "This broke again", 1),
        ]
        assert refs(project.report()["information"]) == {"2"}

    def test_thanks_after_a_late_comment_on_an_old_done_card_clears_it(self):
        project = self.project
        project.fake.cards = [make_card(1, "#1 Card", "l-done")]
        project.fake.actions = [
            move_action("m1", 1, "l-done", 100),
            comment("c1", 1, "m-sam", "This broke again", 3),
            comment("t1", 1, "m-sam", "Thanks, works!", 1),
        ]
        assert project.report()["requests"] == []

    @parametrize(
        "competing_first", [True, False], ids=["competing-first", "competing-last"]
    )
    def test_configured_lists_with_brackets_match_in_probe_check_and_move(self, competing_first):
        tmp_path = self.tmp
        project = self.project
        bracketed = {
            "todo": "To do",
            "doing": "Doing [Dev]",
            "testing": "Testing (Staging)",
            "done": "Done",
        }
        configured: list[dict[str, object]] = [
            {"id": f"l-{role}", "name": name} for role, name in bracketed.items()
        ]
        competing: list[dict[str, object]] = [
            {"id": "l-doing-qa", "name": "Doing [QA]"},
            {"id": "l-testing-prod", "name": "Testing (Prod)"},
        ]
        project.fake.lists = (
            [*competing, *configured] if competing_first else [*configured, *competing]
        )
        project.configure(lists=bracketed)
        probed = project.run("probe")
        assert probed.code == 0, probed.text
        rows = probed.payload["lists"]
        assert isinstance(rows, list)
        assert {str(row["role"]): (str(row["id"]), str(row["name"])) for row in rows} == {
            role: (f"l-{role}", name) for role, name in bracketed.items()
        }
        project.fake.cards = [
            make_card(1, "#1 Card", "l-doing", dateLastActivity=ago(50)),
            make_card(
                2, "#2 Card", "l-testing", idLabels=["lb-sam"], dateLastActivity=ago(10)
            ),
            make_card(3, "#3 Card", "l-todo"),
            make_card(4, "#4 QA", "l-doing-qa", dateLastActivity=ago(50)),
            make_card(
                5,
                "#5 Prod",
                "l-testing-prod",
                idLabels=["lb-sam"],
                dateLastActivity=ago(10),
            ),
        ]
        ours(project, ("a2", 2, "@sam please check it", 30))
        ours(project, ("a5", 5, "@sam please check prod", 30))
        report = project.report()
        assert refs(report["idle"]) == {"1"}
        assert "Doing [Dev]" in report["idle"][0]["excerpt"]
        assert refs(report["testQueue"]) == {"2"}
        assert project.write("move", "3", "doing").code == 0
        assert project.fake.writes[-1].form["idList"] == "l-doing"
        note = tmp_path / "testing.txt"
        note.write_text("**Ready to try.**\n\n@sam please check it.")
        moved = project.write(
            "move", "1", "testing", "--comment", str(note), "--check", "Tap Export."
        )
        assert moved.code == 0, moved.text
        put = next(call for call in project.fake.writes if call.path == "/cards/card1")
        assert put.form["idList"] == "l-testing"

    def test_a_later_event_hides_no_request_and_no_order(self):
        project = self.project
        project.fake.cards = [make_card(n, f"#{n} Card", "l-doing") for n in (1, 2, 3)]
        project.fake.actions = [
            comment("a1", 1, "m-sam", "The invoice total is wrong, please repair it", 5),
            comment("a2", 1, "m-pat", "nice app", 4),
            comment("b1", 2, "m-owner", "Stop this work, do not release it", -0.01),
            comment("b2", 2, "m-sam", "ok", -0.02),
            comment("c1", 3, "m-sam", "Add the export", 5),
            make_action("c2", "updateCard", 3, "m-sam", 4, old={"desc": "x"}),
            make_action("c3", "addAttachmentToCard", 3, "m-pat", 3, attachment={"name": "a.png"}),
        ]
        report = project.report()
        said = {
            field: [(item["card"], item["excerpt"]) for item in report[field]]
            for field in ("requests", "information", "owner")
        }
        self.assertEqual(
            said,
            {
                "requests": [
                    ("1", "The invoice total is wrong, please repair it"),
                    ("2", "ok"),
                    ("3", "Add the export"),
                    ("3", "[description edited]"),
                ],
                "information": [("1", "nice app"), ("3", "[image] a.png")],
                "owner": [("2", "Stop this work, do not release it")],
            },
        )

    def test_thanks_close_only_the_comments_of_their_author_on_an_old_done_card(self):
        project = self.project
        project.fake.cards = [make_card(1, "#1 Card", "l-done")]
        project.fake.actions = [
            move_action("m1", 1, "l-done", 100),
            comment("c1", 1, "m-sam", "This broke again", 3),
            comment("c2", 1, "m-pat", "Thanks!", 1),
        ]
        self.assertEqual([i["excerpt"] for i in project.report()["requests"]], ["This broke again"])
