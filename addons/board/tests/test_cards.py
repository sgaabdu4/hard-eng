"""Second cards, duplicates and questions in new cards."""

import json

from fakes import BOARD, CONFIG, ago, make_card
from harness import Case, parametrize, is_listed_as_waiting



class Cards(Case):
    def test_a_second_open_card_for_the_same_client_is_listed_unless_it_is_marked_checked(self):
        project = self.project
        config = CONFIG | {"clientPattern": r"\[(C-\d+)\]", "checkedLabel": "Checked"}
        (project.main / "trello.json").write_text(json.dumps(config))
        project.fake.labels.append({"id": "lb-checked", "name": "Checked"})
        project.fake.cards = [
            make_card(1, "#1 [C-7] Fix the login page", "l-doing"),
            make_card(2, "#2 [C-7] Fix the login page again", "l-todo"),
            make_card(3, "#3 [C-8] Change the invoice list", "l-doing"),
            make_card(
                4, "#4 [C-7] Export the member list", "l-todo", idLabels=["lb-checked"]
            ),
            make_card(5, "#5 [C-7] Old login fix", "l-done"),
            make_card(6, "#6 Card for no client", "l-doing"),
        ]
        found = project.report()["unnumbered"]
        assert [item["url"] for item in found] == ["https://trello.com/c/sl2"]
        assert "C-7" in found[0]["excerpt"]

    def test_a_card_with_an_unnamed_label_is_not_checked_when_no_checked_label_is_set(self):
        project = self.project
        config = CONFIG | {"clientPattern": r"\[(C-\d+)\]"}
        (project.main / "trello.json").write_text(json.dumps(config))
        project.fake.labels.append({"id": "lb-green", "name": ""})
        project.fake.cards = [
            make_card(1, "#1 [C-7] Fix the login page", "l-doing"),
            make_card(2, "#2 [C-7] Fix it again", "l-todo", idLabels=["lb-green"]),
        ]
        found = project.report()["unnumbered"]
        assert [item["url"] for item in found] == ["https://trello.com/c/sl2"]

    def test_two_cards_with_no_client_setting_are_not_compared_by_client(self):
        project = self.project
        project.fake.cards = [
            make_card(1, "#1 [C-7] Fix the login page", "l-doing"),
            make_card(2, "#2 [C-7] Fix the login page again", "l-todo"),
        ]
        assert project.report()["unnumbered"] == []

    @parametrize(
        "role,text,listed",
        [
            ("l-doing", "The fix is in an open PR and waits for review.", True),
            ("l-doing", "Waiting for the pull request to merge.", True),
            ("l-doing", "The fix is in an open PR. It went live today.", False),
            ("l-doing", "Should the fix wait in an open PR?", False),
            ("l-doing", "I am fixing the button colour.", False),
            ("l-todo", "The fix is in an open PR and waits for review.", False),
            ("l-testing", "The fix is in an open PR and waits for review.", True),
        ],
    )
    def test_a_card_whose_fix_waits_in_an_open_pr_is_listed_in_doing_and_testing(self, role, text, listed):
        project = self.project
        assert is_listed_as_waiting(project, role, text) == listed

    def test_new_refuses_likely_duplicate_unless_overridden_with_reason(self):
        tmp_path = self.tmp
        project = self.project
        project.fake.cards = [
            make_card(11, "#11 Fix login button", "l-doing"),
            make_card(
                12,
                "#12 Fix checkout total",
                "l-doing",
                desc="Source: https://sentry.example/issues/42/",
            ),
            make_card(
                13,
                "#13 Export weekly sales",
                "l-done",
                closed=True,
                dateLastActivity=ago(24 * 5),
                desc="From https://github.com/acme/web/issues/9",
            ),
            make_card(
                14,
                "#14 Legacy invoice export",
                "l-done",
                closed=True,
                dateLastActivity=ago(24 * 45),
                desc="From https://github.com/acme/web/issues/1",
            ),
        ]
        dry = project.run("new", "todo", "Fix the checkout total", "--dry-run")
        assert dry.code == 1, dry.text
        want_12 = (
            "card #12 looks the same: comment there, or pass --not-duplicate-of 12 "
            "with the reason."
        )
        want_13 = (
            "card #13 looks the same: comment there, or pass --not-duplicate-of 13 "
            "with the reason."
        )
        assert want_12 in str(dry.payload["error"])

        assert project.run("check").code == 0
        run = ("--run", project.run_id)

        for title, desc_text, expected in (
            ("Checkout total fix", "", want_12),
            (
                "Unrelated crash report",
                "See https://sentry.example/issues/42 for details.",
                want_12,
            ),
            ("Export weekly sales", "", want_13),
            (
                "Another sales task",
                "Linked to https://github.com/acme/web/issues/9.",
                want_13,
            ),
        ):
            args = ["new", "todo", title, *run]
            if desc_text:
                desc = tmp_path / "dup-desc.txt"
                desc.write_text(desc_text)
                args += ["--description-file", str(desc)]
            refused = project.run(*args)
            assert refused.code == 1, title
            assert expected in str(refused.payload["error"])
        assert project.fake.writes == []

        for bad in (
            ("new", "todo", "Fix checkout total", "--not-duplicate-of", "12", *run),
            (
                "new",
                "todo",
                "Fix checkout total",
                "--not-duplicate-of",
                "12",
                "--reason",
                "   ",
                *run,
            ),
            ("new", "todo", "Fix checkout total", "--reason", "Different flow", *run),
            (
                "new",
                "todo",
                "Fix checkout total",
                "--not-duplicate-of",
                "99",
                "--reason",
                "Wrong card",
                *run,
            ),
        ):
            assert project.run(*bad).code == 1, bad
        assert project.fake.writes == []

        old_desc = tmp_path / "old-desc.txt"
        old_desc.write_text("See https://github.com/acme/web/issues/1.")
        before = len(project.fake.calls)
        old_ok = project.run(
            "new",
            "todo",
            "Legacy invoice export",
            "--description-file",
            str(old_desc),
            *run,
        )
        assert old_ok.code == 0, old_ok.text
        assert old_ok.payload["card"] == 15
        assert (
            sum(
                1
                for c in project.fake.calls[before:]
                if c.path == f"/boards/{BOARD}/cards/all"
            )
            == 1
        )

        before = len(project.fake.calls)
        overridden = project.run(
            "new",
            "todo",
            "Fix the checkout total",
            "--not-duplicate-of",
            "12",
            "--reason",
            "Different screen",
            *run,
        )
        assert overridden.code == 0, overridden.text
        assert overridden.payload["card"] == 16
        assert (
            sum(
                1
                for c in project.fake.calls[before:]
                if c.path == f"/boards/{BOARD}/cards/all"
            )
            == 1
        )

        distinct = project.run("new", "todo", "Fix logout button", *run)
        assert distinct.code == 0, distinct.text
        assert distinct.payload["card"] == 17

    def test_new_refuses_description_question_without_tagging_comment(self):
        tmp_path = self.tmp
        project = self.project
        project.fake.cards = [make_card(1, "#1 Existing", "l-doing")]
        desc = tmp_path / "desc.txt"
        note = tmp_path / "comment.txt"

        desc.write_text("Can Sam confirm the new invoice total?")
        dry = project.run(
            "new",
            "todo",
            "Confirm invoice layout",
            "--description-file",
            str(desc),
            "--dry-run",
        )
        assert dry.code == 1, dry.text
        assert "@sam" in str(dry.payload["error"]).lower()

        assert project.run("check").code == 0
        run = ("--run", project.run_id)

        for body, comment_text, missing in (
            ("Can Sam confirm the new invoice total?", "", "sam"),
            ("@pat should we hide the old export?", "", "pat"),
            ("@pat should we hide the old export?", "@sam please check this.", "pat"),
            ("Can Sam and Pat confirm the totals?", "@sam can you confirm?", "pat"),
        ):
            desc.write_text(body)
            args = ["new", "todo", "Question card", "--description-file", str(desc), *run]
            if comment_text:
                note.write_text(comment_text)
                args += ["--comment", str(note)]
            refused = project.run(*args)
            assert refused.code == 1, body
            assert missing in str(refused.payload["error"]).lower()

        desc.write_text("Can Sam confirm the new invoice total?")
        note.write_text("@sam call +44 7700 900123 to confirm?")
        private_comment = project.run(
            "new",
            "todo",
            "Private comment check",
            "--description-file",
            str(desc),
            "--comment",
            str(note),
            *run,
        )
        assert private_comment.code == 1
        assert project.fake.writes == []

        for index, safe_desc in enumerate(
            (
                "Sam reported the issue yesterday. Should we change the label?",
                "@sam reported this on https://app.example.test/orders?id=5.",
                "Should we check the sample total?",
                "Can the shop owner see the receipt?",
            ),
            1,
        ):
            desc.write_text(safe_desc)
            ok = project.run(
                "new",
                "todo",
                f"Safe card {index}",
                "--description-file",
                str(desc),
                *run,
            )
            assert ok.code == 0, safe_desc

        desc.write_text("Can Sam confirm the new invoice total?")
        note.write_text("@sam can you confirm the new invoice total?")
        wrote = len(project.fake.writes)
        created = project.run(
            "new",
            "todo",
            "Confirm invoice layout",
            "--description-file",
            str(desc),
            "--comment",
            str(note),
            *run,
        )
        assert created.code == 0, created.text
        assert created.payload["addedLabels"] == ["Needs Sam"]
        assert created.payload["addedMembers"] == ["sam"]
        assert created.payload["comment"]
        new_writes = project.fake.writes[wrote:]
        assert [c.path for c in new_writes[:3]] == [
            "/cards",
            "/cards/card-5/actions/comments",
            "/cards/card-5",
        ]
        assert new_writes[0].form.get("desc", "") == ""
        assert new_writes[2].form == {"desc": desc.read_text()}
        assert [c.form for c in new_writes[3:]] == [{"value": "lb-sam"}, {"value": "m-sam"}]
        shown = project.run("card", "card-5")
        assert shown.code == 0, shown.text
        assert shown.payload["description"] == desc.read_text()

    def test_new_review_edge_cases_for_duplicates_and_description_questions(self):
        tmp_path = self.tmp
        project = self.project
        project.fake.cards = [
            make_card(
                12, "#12 Fix checkout total", "l-doing", id="c12a", shortLink="sl12a"
            ),
            make_card(12, "#12 Fix checkout total", "l-todo", id="c12b", shortLink="sl12b"),
            make_card(
                20,
                "#20 修复发票导出",
                "l-doing",
                desc="Broken https://[your-domain]/orders and https://docs.example/guide#returns",
            ),
        ]
        assert project.run("check").code == 0
        run = ("--run", project.run_id)
        desc = tmp_path / "d.txt"
        note = tmp_path / "c.txt"

        dup_num = project.run("new", "todo", "Fix checkout total", *run)
        assert dup_num.code == 1
        assert "--not-duplicate-of sl12a" in str(dup_num.payload["error"])
        ambiguous = project.run(
            "new",
            "todo",
            "Fix checkout total",
            "--not-duplicate-of",
            "12",
            "--reason",
            "One copy",
            *run,
        )
        assert ambiguous.code == 1
        assert "shortLink" in str(ambiguous.payload["error"])
        only_one = project.run(
            "new",
            "todo",
            "Fix checkout total",
            "--not-duplicate-of",
            "sl12a",
            "--reason",
            "Not first",
            *run,
        )
        assert only_one.code == 1
        assert "--not-duplicate-of sl12b" in str(only_one.payload["error"])

        assert project.run("new", "todo", "修复发票导出", *run).code == 1

        desc.write_text("See https://docs.example/guide#refunds")
        other_section = project.run(
            "new", "todo", "Update refund text", "--description-file", str(desc), *run
        )
        assert other_section.code == 0, other_section.text

        desc.write_text(
            "Sam checked https://example.com/orders. Should we change the label?"
        )
        assert (
            project.run(
                "new", "todo", "Label copy", "--description-file", str(desc), *run
            ).code
            == 0
        )

        for q_desc in (
            "Sam, did you check [this page](https://example.com/orders)?",
            "@sam,\ncan you confirm the invoice total?",
        ):
            desc.write_text(q_desc)
            assert (
                project.run(
                    "new", "todo", "Needs reply", "--description-file", str(desc), *run
                ).code
                == 1
            ), q_desc

        desc.write_text("Can Sam confirm?")
        for bad_note in (
            "See [the profile](https://example.com/users/@sam).",
            "@sam See the question above.",
        ):
            note.write_text(bad_note)
            assert (
                project.run(
                    "new",
                    "todo",
                    "Bad tag",
                    "--description-file",
                    str(desc),
                    "--comment",
                    str(note),
                    *run,
                ).code
                == 1
            ), bad_note

        desc.write_text("No question here.")
        note.write_text("@sam fyi.")
        assert (
            project.run(
                "new",
                "todo",
                "Standalone comment",
                "--description-file",
                str(desc),
                "--comment",
                str(note),
                *run,
            ).code
            == 1
        )

        desc.write_text("Can Sam confirm the failure case?")
        note.write_text("@sam can you confirm the failure case?")
        project.fake.rejections = [
            (200, {}, '{"username":"owner"}'),
            (
                200,
                {},
                '[{"id":"m-owner","username":"owner"},{"id":"m-sam","username":"sam"}]',
            ),
            (200, {}, '[{"id":"lb-sam","name":"Needs Sam"}]'),
            (200, {}, "[]"),
            (200, {}, '[{"id":"l-todo","name":"To do"}]'),
            (200, {}, '{"id":"card-fail","shortUrl":"https://trello.com/c/card-fail"}'),
            (200, {}, '[{"id":"act-create-fail","type":"createCard","date":"2030-01-15T12:00:00Z"}]'),
            (500, {}, "comment failed"),
        ]
        partial = project.run(
            "new",
            "todo",
            "Partial failure test",
            "--description-file",
            str(desc),
            "--comment",
            str(note),
            *run,
        )
        assert partial.code == 1
        assert "https://trello.com/c/card-fail" in str(partial.payload["error"])
        created_card = [c for c in project.fake.writes if c.path == "/cards"][-1]
        assert created_card.form.get("desc", "") == ""
        assert "act-create-fail" in project.mods.state.posted_ids(project.state)

    def test_new_link_heading_ambiguity_and_link_tag_edge_cases(self):
        tmp_path = self.tmp
        project = self.project
        project.fake.labels.append({"id": "lb-pat", "name": "Needs Pat"})
        project.configure(needsLabels={"sam": "Needs Sam", "pat": "Needs Pat"})
        project.fake.cards = [
            make_card(
                12,
                "#12 Fix checkout total",
                "l-doing",
                id="c12-open",
                shortLink="sl12open",
                desc=(
                    "Ref https://docs.example/#contact, https://search.example/?q=receipt*, "
                    "**[Order details](https://example.com/orders/42)**, "
                    "**https://example.com/orders/43**, "
                    "**Source: https://example.com/orders/44**, "
                    "[Wiki](https://en.wikipedia.org/wiki/Order_(business)), "
                    "[Jeopardy](https://en.wikipedia.org/wiki/Jeopardy!), "
                    "[Help!](https://en.wikipedia.org/wiki/Help!), "
                    "[Guide](https://en.wikipedia.org/wiki/Guide), and\n"
                    "Use ** to search subfolders: https://search.example/?q=reports/**"
                ),
            ),
            make_card(
                12,
                "#12 Old archived checkout",
                "l-done",
                id="c12-old",
                shortLink="sl12old",
                closed=True,
                dateLastActivity=ago(24 * 60),
            ),
        ]
        assert project.run("check").code == 0
        run = ("--run", project.run_id)
        desc = tmp_path / "desc.txt"
        note = tmp_path / "note.txt"

        dup = project.run("new", "todo", "Fix checkout total", *run)
        assert dup.code == 1
        assert "--not-duplicate-of sl12open" in str(dup.payload["error"])
        assert (
            project.run(
                "new",
                "todo",
                "Fix checkout total",
                "--not-duplicate-of",
                "12",
                "--reason",
                "Different task",
                *run,
            ).code
            == 1
        )
        ok_override = project.run(
            "new",
            "todo",
            "Fix checkout total",
            "--not-duplicate-of",
            "sl12open",
            "--reason",
            "Different task",
            *run,
        )
        assert ok_override.code == 0, ok_override.text

        desc.write_text(
            "Contact section https://docs.example/#contact, "
            "https://search.example/?q=receipt, and https://search.example/?q=reports/"
        )
        assert (
            project.run(
                "new",
                "todo",
                "Completely separate footer update",
                "--description-file",
                str(desc),
                *run,
            ).code
            == 0
        )

        for dup_desc in (
            "See https://example.com/orders/42",
            "See https://example.com/orders/43",
            "See https://example.com/orders/44",
            "See https://en.wikipedia.org/wiki/Order_(business).",
            "See https://en.wikipedia.org/wiki/Jeopardy!",
            "See https://en.wikipedia.org/wiki/Help!",
            "**[Search](https://search.example/?q=receipt*)**",
        ):
            desc.write_text(dup_desc)
            dup_link = project.run(
                "new",
                "todo",
                "Unrelated summary label",
                "--description-file",
                str(desc),
                *run,
            )
            assert dup_link.code == 1, dup_desc
            assert "--not-duplicate-of sl12open" in str(dup_link.payload["error"]), dup_desc

        desc.write_text("[Help](https://en.wikipedia.org/wiki/Help)")
        distinct_md = project.run(
            "new",
            "todo",
            "Distinct help reference",
            "--description-file",
            str(desc),
            *run,
        )
        assert distinct_md.code == 0, distinct_md.text

        desc.write_text("https://en.wikipedia.org/wiki/Guide!")
        distinct_bare = project.run(
            "new",
            "todo",
            "Distinct guide bang reference",
            "--description-file",
            str(desc),
            *run,
        )
        assert distinct_bare.code == 0, distinct_bare.text

        desc.write_text(
            "**Sam, did you check [the order page](https://example.com/orders)?**"
        )
        assert (
            project.run(
                "new",
                "todo",
                "Bold link question",
                "--description-file",
                str(desc),
                *run,
            ).code
            == 1
        )

        desc.write_text("## Sam's notes\nShould we remove the old button?")
        assert (
            project.run(
                "new",
                "todo",
                "Heading before question",
                "--description-file",
                str(desc),
                *run,
            ).code
            == 0
        )

        desc.write_text("Can Sam confirm the receipt?")
        for bad_note in (
            "@sam Receipt ready. [View Pat's clip](https://www.youtube.com/@pat?feature=shared)",
            "@sam Receipt ready. [Order guide](https://en.wikipedia.org/wiki/Order_(business)?utm_source=trello)",
        ):
            note.write_text(bad_note)
            assert (
                project.run(
                    "new",
                    "todo",
                    "Link supplies only question mark",
                    "--description-file",
                    str(desc),
                    "--comment",
                    str(note),
                    *run,
                ).code
                == 1
            ), bad_note

        note.write_text(
            "@sam Can you confirm? [View Pat's clip](https://www.youtube.com/@pat?feature=shared)"
        )
        linked = project.run(
            "new",
            "todo",
            "Link tag ignored in comment",
            "--description-file",
            str(desc),
            "--comment",
            str(note),
            *run,
        )
        assert linked.code == 0, linked.text
        assert linked.payload["addedLabels"] == ["Needs Sam"]
        assert linked.payload["addedMembers"] == ["sam"]
        project.finish()
        labels = project.report()["labels"]
        assert [row["author"] for row in labels] == ["sam"]
