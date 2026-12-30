"""A due date is the owner's date, exactly; a missed one is reported and stays."""

from fakes import ago, comment, make_card
from harness import Case, ours, parametrize


class Due(Case):
    """The clock of the board stands at Tuesday, 15 January 2030, 12:00."""

    def setUp(self):
        super().setUp()
        self.project.fake.cards = [
            make_card(1, "#1 Card", "l-doing"),
            make_card(2, "#2 Card", "l-doing"),
        ]

    def said(self, words, who="m-sam", hours=1, card=1, ident="a1"):
        self.project.fake.actions = [comment(ident, card, who, words, hours)]

    def due(self, day, *source, zone="+00:00"):
        return self.project.write("update", "1", "--due", f"{day}T17:00:00{zone}", *source)

    def assert_set(self, result, day, zone="+00:00"):
        self.assertEqual(result.code, 0, result.text)
        self.assertEqual(self.project.fake.writes[-1].form, {"due": f"{day}T17:00:00{zone}"})

    @parametrize(
        "words, day",
        [
            ("Please ship it by 30 January.", "2030-01-30"),
            ("Deadline: January 30th, 2030", "2030-01-30"),
            ("I need it on 2030-02-01.", "2030-02-01"),
            ("Ship it today.", "2030-01-15"),
            ("It must be out tonight", "2030-01-15"),
            ("Tomorrow is fine.", "2030-01-16"),
            ("By Friday please.", "2030-01-18"),
            ("By the 20th please.", "2030-01-20"),
            ("The launch is on 3 January.", "2031-01-03"),
            ("Ship it by 30.01.2030", "2030-01-30"),
            ("The launch is 28.02. at the latest", "2030-02-28"),
            ("Planned: Wed Jan 30 10:00:00 2030", "2030-01-30"),
        ],
    )
    def test_the_due_date_is_the_date_in_the_owners_words(self, words, day):
        self.said(words)
        self.assert_set(self.due(day, "--from", "a1"), day)

    @parametrize("day", ["2030-02-06", "2030-01-31", "2030-01-29", "2031-01-30"])
    def test_a_padded_or_other_date_is_refused(self, day):
        self.said("Please ship it by 30 January.")
        self.assert_refused(self.due(day, "--from", "a1"), "2030-01-30")

    def test_a_relative_word_counts_from_the_day_it_was_said(self):
        self.said("Ship it tomorrow.", hours=48)
        self.assert_refused(self.due("2030-01-16", "--from", "a1"), "2030-01-14")
        self.assert_set(self.due("2030-01-14", "--from", "a1"), "2030-01-14")

    def test_the_owners_words_from_chat_are_read_the_same_way(self):
        self.assert_refused(self.due("2030-01-22", "--said", "get it out today"), "2030-01-15")
        self.assert_set(self.due("2030-01-15", "--said", "get it out today"), "2030-01-15")

    def test_a_due_date_needs_one_source(self):
        self.said("Ship it today.")
        self.assert_refused(self.due("2030-01-15"), "--from")
        self.assert_refused(self.due("2030-01-15", "--from", "a9"), "a9")
        self.assert_refused(self.due("2030-01-15", "--said", "as soon as you can"), "no date")

    @parametrize(
        "who, card, accepted",
        [("m-sam", 1, True), ("m-owner", 1, True), ("m-pat", 1, False), ("m-sam", 2, False)],
    )
    def test_only_a_person_who_can_ask_sets_the_date_on_that_card(self, who, card, accepted):
        self.said("Ship it today.", who=who, card=card)
        result = self.due("2030-01-15", "--from", "a1")
        if accepted:
            self.assert_set(result, "2030-01-15")
        else:
            self.assert_refused(result, "a1")

    @parametrize("words", ["Ship it on 28 to 30 January.", "Ship it January 28 - 30."])
    def test_each_end_of_a_range_is_named_and_no_other_day(self, words: str) -> None:
        self.said(words)
        self.assert_refused(self.due("2030-01-29", "--from", "a1"), "2030-01-28")
        self.assert_refused(self.due("2030-01-29", "--from", "a1"), "2030-01-30")

    def test_a_range_that_runs_backwards_names_only_its_own_date(self) -> None:
        self.said("Ship it on 30 to 28 January.")
        self.assert_refused(self.due("2030-01-30", "--from", "a1"), "2030-01-28")

    def test_our_own_comment_is_not_the_owners_date(self):
        ours(self.project, ("o1", 1, "It will be ready on 30 January.", 3))
        self.assert_refused(self.due("2030-01-30", "--from", "o1"), "o1")

    def test_a_missed_date_is_reported_as_a_slip_and_stays(self):
        project = self.project
        project.fake.cards = [make_card(1, "#1 Card", "l-doing", due=ago(24 * 5 + 1))]
        found = project.report()["overdue"]
        self.assertEqual(
            found[0]["excerpt"],
            "due 2030-01-10 (UTC), missed by 5 days; tell the owner the cause; the date stays",
        )
        self.assertEqual(project.fake.writes, [])
        moved = project.run("move", "1", "done", "--run", project.run_id)
        self.assertEqual(moved.code, 0, moved.text)
        self.assertEqual(moved.payload["slip"], "due 2030-01-10, done 2030-01-15 (UTC)")
        self.assertNotIn("due", project.fake.writes[0].form)

    def test_a_move_in_time_reports_no_slip(self):
        project = self.project
        project.fake.cards = [make_card(1, "#1 Card", "l-doing", due=ago(-24))]
        moved = project.write("move", "1", "done")
        self.assertEqual(moved.code, 0, moved.text)
        self.assertNotIn("slip", moved.payload)

    @parametrize(
        "words, day",
        [
            ("The day after tomorrow, please.", "2030-01-17"),
            ("Ship it this Tuesday.", "2030-01-15"),
            ("Out in 3 days.", "2030-01-18"),
            ("I need it 3 days from now", "2030-01-18"),
            ("In a week is fine.", "2030-01-22"),
            ("Within two weeks please", "2030-01-29"),
            ("By the end of January.", "2030-01-31"),
            ("End of the month.", "2030-01-31"),
            ("Ship it by 28/1", "2030-01-28"),
            ("Deadline 28.01.", "2030-01-28"),
            ("Fri at the latest", "2030-01-18"),
            ("Friday early please", "2030-01-18"),
            ("By the end of Jan. 3 people wait for it.", "2030-01-31"),
            ("by sat please", "2030-01-19"),
            ("Next Friday, 25 January.", "2030-01-25"),
            ("It broke last Friday, fix it by Thursday.", "2030-01-17"),
        ],
    )
    def test_the_usual_words_of_an_owner_name_their_day(self, words, day):
        self.said(words)
        self.assert_set(self.due(day, "--from", "a1"), day)

    @parametrize(
        "words, days",
        [
            ("The day after tomorrow.", ("2030-01-16",)),
            ("Ship it this Tuesday.", ("2030-01-22",)),
            ("Ship it on Tuesday.", ("2030-01-15", "2030-01-22")),
            ("Next Friday please.", ("2030-01-18", "2030-01-25")),
            ("A week from Friday.", ("2030-01-18", "2030-01-25")),
            ("The day before Friday.", ("2030-01-17", "2030-01-18")),
            ("Friday next week.", ("2030-01-18", "2030-01-25")),
            ("Monday week.", ("2030-01-21", "2030-01-28")),
            ("The Friday after next.", ("2030-01-18", "2030-02-01")),
            ("End of next week.", ("2030-01-25", "2030-01-27")),
            ("The 17th next month.", ("2030-01-17", "2030-02-17")),
            ("Ship it by 3/4.", ("2030-04-03", "2030-03-04")),
            ("It broke last Friday.", ("2030-01-18",)),
            ("Cut the price by 1/2.", ("2030-02-01",)),
            ("A week tomorrow.", ("2030-01-16",)),
            ("A week today.", ("2030-01-15",)),
            ("A fortnight today.", ("2030-01-15",)),
            ("Friday fortnight.", ("2030-01-18",)),
            ("3 days after the launch on 30 January.", ("2030-01-30",)),
            ("On 30 January or the day after.", ("2030-01-30",)),
            ("Ship it by 03/04/2030.", ("2030-04-03", "2030-03-04")),
            ("The Friday after the launch.", ("2030-01-18",)),
        ],
    )
    def test_words_that_may_mean_another_day_set_no_date(self, words, days):
        self.said(words)
        for day in days:
            result = self.due(day, "--from", "a1")
            self.assertEqual(result.code, 1, f"{day}: {result.text}")
        self.assertEqual(self.project.fake.writes, [])

    @parametrize(
        "words, days",
        [
            ("Friday in two weeks", ("2030-01-18", "2030-01-29", "2030-02-01")),
            ("In two weeks, on Friday.", ("2030-01-18", "2030-01-29", "2030-02-01")),
            ("Friday in 2 weeks", ("2030-01-18", "2030-01-29")),
            ("A Friday in a fortnight", ("2030-01-18", "2030-01-29")),
            ("Friday, two weeks from now", ("2030-01-18", "2030-01-29")),
            ("A week on Friday", ("2030-01-18", "2030-01-25")),
            ("Two weeks on Friday", ("2030-01-18", "2030-02-01")),
            ("Two weeks today", ("2030-01-15", "2030-01-29")),
            ("Two weeks tomorrow", ("2030-01-16", "2030-01-30")),
            ("Tomorrow in two weeks", ("2030-01-16", "2030-01-29")),
            ("Next Tuesday", ("2030-01-15", "2030-01-22")),
            ("By Friday the 25th", ("2030-01-18", "2030-01-25")),
            ("Ship it before Friday.", ("2030-01-17", "2030-01-18")),
            ("The first Friday in February", ("2030-01-18", "2030-02-01")),
            ("A Friday in February", ("2030-01-18", "2030-02-01")),
            ("Two Fridays from now, so not this Friday", ("2030-01-18",)),
            ("Every other Friday", ("2030-01-18",)),
            ("Friday plus 1 day", ("2030-01-18", "2030-01-19")),
            ("Friday the third please", ("2030-01-18",)),
            ("By Friday 25th", ("2030-01-18", "2030-01-25")),
            ("Fri. In two weeks", ("2030-01-18", "2030-01-29")),
            ("Fix the links. Ship it Friday in two weeks. The price is 12 euros.", ("2030-01-18", "2030-01-29")),
        ],
    )
    def test_a_weekday_with_another_counting_word_sets_no_date(self, words, days):
        self.said(words)
        for day in days:
            self.assert_refused(self.due(day, "--from", "a1"), "ask the owner")

    @parametrize(
        "words, day, other",
        [
            ("Please fix it by 20 January 2030. It broke the week before last.", "2030-01-20", "2030-01-18"),
            ("In two weeks, on Friday 1 February 2030.", "2030-02-01", "2030-01-18"),
            ("Friday, 25 January", "2030-01-25", "2030-01-18"),
            ("Friday the 25th of January", "2030-01-25", "2030-01-18"),
            ("Fri 25/1", "2030-01-25", "2030-01-18"),
            ("Fri. 25 January", "2030-01-25", "2030-01-18"),
            ("Friday - 2030-01-25", "2030-01-25", "2030-01-18"),
            ("By 25 January (Friday)", "2030-01-25", "2030-01-18"),
            ("On Friday 25.1. please, in 2 parts", "2030-01-25", "2030-01-18"),
            ("Ship by 20 January. The list shows 12 rows and the total.", "2030-01-20", "2030-01-15"),
            ("It has failed for two weeks. Ship by 20 January.", "2030-01-20", "2030-01-29"),
        ],
    )
    def test_a_full_date_is_taken_with_its_own_weekday(self, words, day, other):
        self.said(words)
        self.assertEqual(self.due(other, "--from", "a1").code, 1)
        self.assertEqual(self.project.fake.writes, [])
        self.assert_set(self.due(day, "--from", "a1"), day)

    @parametrize(
        "words, day",
        [
            ("The demo is on 30 January. Please have it ready two days before.", "2030-01-28"),
            ("The demo is on 30 January. Fix it the day before.", "2030-01-29"),
            ("The demo is on 30 January. Ship it by the Friday before.", "2030-01-25"),
            ("The demo is on 30 January. Ship it a week before that", "2030-01-23"),
            ("The launch is on 30 January, please finish it the day before.", "2030-01-29"),
            ("Ship it 3 days after the demo, which is on 30 January.", "2030-02-02"),
            ("Demo: 30 January. Deadline: 2 days before.", "2030-01-28"),
            ("Two days before the demo. It is on 30 January.", "2030-01-28"),
            ("The demo is on 30 January. I need it two days earlier.", "2030-01-28"),
            ("The demo is on 30 January. I need it 2 working days prior.", "2030-01-28"),
            ("The demo is on 30 January. Ship it the night before.", "2030-01-29"),
            ("The demo is on 30 January. Ship it the next day.", "2030-01-31"),
            ("The demo is on 30 January. I need it a day or two before.", "2030-01-28"),
            ("The demo is on 30 January. I need it two weekdays before.", "2030-01-28"),
            ("The demo is on 30 January. I need it before that.", "2030-01-29"),
            ("The demo is on 30 January. Ship it on the eve.", "2030-01-29"),
            ("The demo is on 30 January. Ship it the day before noon.", "2030-01-29"),
            ("The demo is on 30 January. Ship it next Friday.", "2030-01-25"),
            ("The demo is on 30 January. Ship it by the end of next week.", "2030-01-25"),
            ("Friday before the demo please. That is 25 January.", "2030-01-25"),
            ("The week after next, on 30 January", "2030-01-29"),
            ("Friday in two weeks. The demo is on 30 January.", "2030-02-01"),
            ("Ship it on Friday, 30 January is the demo.", "2030-01-18"),
        ],
    )
    def test_the_date_of_another_event_is_never_the_due_date(self, words, day):
        self.said(words)
        for wrong in ("2030-01-30", day):
            self.assert_refused(self.due(wrong, "--from", "a1"), "ask the owner")

    @parametrize("words", ["Fix it by Friday. The sale starts Friday 25 January.", "By Friday, the sale is on 25 January."])
    def test_a_weekday_in_another_sentence_than_the_date_stays(self, words):
        self.said(words)
        self.assert_set(self.due("2030-01-18", "--from", "a1"), "2030-01-18")

    @parametrize(
        "words",
        [
            "Friday at 5pm", "By Friday 17:00.", "Friday before 5 pm", "Friday after lunch", "Before noon on Friday",
            "Fix #12 by Friday", "Fix card 12 by Friday", "The iOS 18 fault by Friday", "End of day Friday",
            "It broke last week, fix it by Friday",
        ],
    )
    def test_a_clock_time_a_name_and_the_past_move_no_weekday(self, words):
        self.said(words)
        self.assert_set(self.due("2030-01-18", "--from", "a1"), "2030-01-18")

    @parametrize(
        "words",
        [
            "Fix the 3 broken links by Friday", "Ship by Friday. The price is 12 euros.",
            "Please fix both by Friday. There are 3 orders stuck.", "Ship by Friday, 12 people wait for it",
            "It has failed for two weeks. Please fix it by Friday.", "By Friday please\n\nThe first list is empty for weeks now",
        ],
    )
    def test_a_number_that_counts_no_day_moves_no_weekday(self, words):
        self.said(words)
        self.assert_set(self.due("2030-01-18", "--from", "a1"), "2030-01-18")

    @parametrize(
        "comment, hours, said, day, other",
        [
            ("It has failed for two weeks. Please fix it tomorrow.", 20, "Please fix it tomorrow.", "2030-01-15", "2030-01-16"),
            ("Fix the 3 broken links by Monday", 72, "by Monday", "2030-01-14", "2030-01-21"),
            ("It broke the day after the update.\n\n**Ship it**  by Monday!", 72, "ship it by monday", "2030-01-14", "2030-01-21"),
        ],
    )
    def test_words_out_of_a_comment_count_from_the_time_of_the_comment(self, comment, hours, said, day, other):
        self.said(comment, hours=hours)
        self.assert_refused(self.due(other, "--from", "a1", "--said", said), day)
        self.assert_set(self.due(day, "--from", "a1", "--said", said), day)

    @parametrize("said", ["Ship it tomorrow", "Ship it to", "Ship it by Friday", " ", "."])
    def test_words_that_are_not_in_the_named_comment_are_refused(self, said):
        self.said("Ship it today-ish. Or ship it tomorrows.")
        self.assert_refused(self.due("2030-01-16", "--from", "a1", "--said", said), "not in comment a1")

    def test_a_refusal_names_the_way_to_the_sentence_of_the_date(self):
        self.said("It broke the day after the update. Ship by 20 January.")
        self.assert_refused(self.due("2030-01-20", "--from", "a1"), "--said")
        self.assert_set(self.due("2030-01-20", "--from", "a1", "--said", "Ship by 20 January."), "2030-01-20")

    @parametrize(
        "words",
        ["Ship it tomorrow", "Ship it today", "In 3 days", "The day after tomorrow"],
    )
    @parametrize("zone", ["Z", ""])
    def test_a_relative_word_needs_the_owners_offset(self, words, zone):
        self.said(words)
        for day in ("2030-01-15", "2030-01-16", "2030-01-17", "2030-01-18"):
            self.assert_refused(self.due(day, "--from", "a1", zone=zone), "offset")

    def test_a_relative_word_counts_in_the_owners_zone(self):
        self.said("Ship it tomorrow", hours=7.5)
        self.assert_refused(self.due("2030-01-16", "--from", "a1", zone="-05:00"), "2030-01-15")
        self.assert_set(self.due("2030-01-15", "--from", "a1", zone="-05:00"), "2030-01-15", "-05:00")

    @parametrize("words, day", [("Please ship it by 30 January.", "2030-01-30"), ("By Friday.", "2030-01-18")])
    def test_words_that_name_one_day_in_every_zone_need_no_offset(self, words, day):
        self.said(words)
        self.assert_set(self.due(day, "--from", "a1", zone="Z"), day, "Z")

    def test_a_weekday_needs_the_offset_when_the_day_it_was_said_on_is_that_weekday_somewhere(self):
        self.said("By Wednesday.")
        self.assert_refused(self.due("2030-01-16", "--from", "a1", zone="Z"), "offset")
        self.assert_set(self.due("2030-01-16", "--from", "a1"), "2030-01-16")

    def test_a_missed_date_is_told_in_the_zone_it_was_given(self):
        project = self.project
        self.said("Ship it on 10 January 2030.")
        self.assert_set(self.due("2030-01-10", "--from", "a1", zone="-12:00"), "2030-01-10", "-12:00")
        project.fake.cards = [make_card(1, "#1 Card", "l-doing", due="2030-01-11T05:00:00.000Z")]
        project.fake.actions = []
        for _ in range(2):
            project.finish()
            self.assertEqual(
                project.report()["overdue"][0]["excerpt"],
                "due 2030-01-10 (UTC-12:00), missed by 5 days; tell the owner the cause; the date stays",
            )
        moved = project.run("move", "1", "done", "--run", project.run_id)
        self.assertEqual(moved.payload["slip"], "due 2030-01-10, done 2030-01-15 (UTC-12:00)", moved.text)
        project.finish()
        project.fake.cards = [make_card(1, "#1 Card", "l-doing", due="2030-01-11T06:00:00.000Z")]
        self.assertIn("due 2030-01-11 (UTC), missed by 4 days", project.report()["overdue"][0]["excerpt"])

    @parametrize(
        "hours, late",
        [(19, "due 2030-01-14 (UTC), missed by 1 day;"), (2, "due 2030-01-15 (UTC), missed today;"),
         (47, "due 2030-01-13 (UTC), missed by 2 days;")],
    )
    def test_the_days_late_are_calendar_days(self, hours, late):
        self.project.fake.cards = [make_card(1, "#1 Card", "l-doing", due=ago(hours))]
        self.assertIn(late, self.project.report()["overdue"][0]["excerpt"])
