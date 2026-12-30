"""The privacy check refuses a phone number in any usual spelling and lets ordinary text pass."""

import time

from fakes import make_card, modules
from harness import Case, parametrize

TRELLO = modules()
TrelloError, holds_secret = TRELLO.api.TrelloError, TRELLO.api.holds_secret
CONFIG = TRELLO.config.Config("sample", "shared", None, {}, {}, 15, 24, 6, 72, ())
NUMBERS = (
    "07700 900123",
    "(020) 7946 0123",
    "07700 900123:",
    "07700  900123",
    "07700     900123",
    "07700\u00a0900123",
    "07700\u202f900\u202f123",
    "07700\u2009900123",
    "07700\t900123",
    "07700.900.123",
    "07700-900123",
    "07700\u2013900123",
    "07700\u2011900123",
    "07700/900123",
    "020/7946 0123",
    "(07700) 900123",
    "[020] 7946 0123",
    "020 (7946) 0123",
    "+44 7700 900123",
    "+44 (0) 20 7946 0123",
    "0044 20 7946 0123",
    "07700\u200b900123",
    "077\u200d00 900\u2060123",
    "07700\u00ad900123",
    "07700 - 900123",
    "07700 900123!",
    "07700 900123)",
    "07700 900123.",
    "07700900123",
    "(212) 555-0123",
    "+1-212-555-0199",
    "212.555.0142",
    "+1.212.555.0142",
    "tel:+442079460123",
    "\uff10\uff17\uff17\uff10\uff10\uff19\uff10\uff10\uff11\uff12\uff13",
    "2026-01-02 07700 900123",
    "12:30 07700 900123",
    "\u00a3500 020 7946 0123",
    "version 2.1 07700 900123",
    "https://example.invalid/123456789 07700 900123",
    "https://example.invalid/call?tel=07700900123",
    "https://example.invalid/07700900123",
    "https://wa.me/447700900123",
    "version 07700.900.123",
    "07700 900123 \u00a350",
    "212 555 0142 $5",
    "https://07700900123",
    "https://example.invalid,07700900123",
    "https://example.invalid;07700 900123",
    "https://example.invalid/a,07700 900123",
    "https://example.invalid/a|07700900123|",
    "https://example.invalid/a\u201407700900123",
    "https://example.invalid/a\u202607700900123",
    "**https://example.invalid/a**07700900123",
    "https://example.invalid/tel:+447700900123",
    "https://example.invalid/call-07700900123",
    "https://example.invalid/phone=07700900123",
    "https://example.invalid/phoneNumber/447700900123",
    "44.0.7700.900123",
    "https://example.invalid/%28020%29%2079460123",
    "https://example.invalid/212-555-0142",
    "https://example.invalid/call/447700900123",
    "https://example.invalid/Phone/x/447700900123",
    "https://www.wa.me/447700900123",
    "https://www.whatsapp.com/447700900123",
    "https://t.me/447700900123",
    "https://chats.viber.com/447700900123",
    "version 212.555.0142",
    "Edge 212.555.0142",
    "on the edge 212.555.0142",
    "build 1.212.555.0142",
    "release\n212.555.0142",
    "Safari 639.980.123",
    "v0.7700900123",
    "$2125550142",
    "\u00a37700900123",
    "INR 7700900123",
    "GBP 447700900123",
    "2125550142 USD",
    "639 980 123 EUR",
    "639 980 123 \u20ac",
    "0639 980  123 EUR",
    "$1 212 555 014",
    "\u20ac50 639 980 123",
    "$20 447 700 900 123",
    "\u211607700900123",
    "\u212107700900123",
    "\u212207700900123",
    "Tel\u200b07700900123",
    "me\u00ad07700900123",
    "Tel\ufe0f07700900123",
    "#\u200b07700900123",
    "\uff08020\uff09\u30007946 0123",
    "100%2125550142",
    "50%212 555 0142",
    "07700\r900123",
    "07700%20900123",
    "tel:%28020%29%2079460123",
    "0161-2012-12-12",
    "201-12-12-2012",
    "1-800-10-10-2000",
    "01.12.1945.678",
    "+1  212  5550 142",
    "Edge 212.555-0142",
    "on the edge 212.555-0142",
    "release 212.555 0142",
    "Edge 1.212.555-0142",
    "version 20.7946.0123",
    "Edge 44.20.7946.0123",
    "build 44.7700.900123",
    "release 34.639.98.01.23",
    "Edge 33.1.99.00.12.34",
    "v 20.7946 0123",
    "https://example.invalid/whatsapp/447700900123",
    "https://example.invalid/sms/447700900123",
    "https://example.invalid/mobile/447700900123",
    "https://example.invalid/dial/447700900123",
    "https://example.invalid/callto/447700900123",
    "https://example.invalid/telephone/447700900123",
    "https://example.invalid/phones/447700900123",
    "https://example.invalid/calls/447700900123",
    "https://example.invalid/chat/447700900123",
    "https://example.invalid/customers/2125550142",
    "https://example.invalid/users/447700900123/notes",
    "https://example.invalid/fax/447700900123",
    "https://example.invalid/contacts/447700900123",
    "https://example.invalid/contact/447700900123",
    "https://example.invalid/number/447700900123",
    "https://example.invalid/phone-number/447700900123",
    "https://zalo.me/447700900123",
    "https://signal.me/447700900123",
    "https://wa.link/447700900123",
    "https://truecaller.com/447700900123",
    "https://phone.example.invalid/447700900123",
    "https://call.example.invalid/447700900123",
    "https://tel.example.invalid/447700900123",
    "https://sms.example.invalid/447700900123",
    "https://example.invalid/a%2307700900123",
    "https://example.invalid/?q=%2307700900123",
    "tel:%2307700900123",
    "https://example.invalid/?q=%4107700900123",
    "1:20 7946 0123",
    "Tel 1:20 7946 01 23",
    "line 2:12 555 0142",
    "5 EUR 639 980 000",
    "\uff0307700900123",
    "\ufe5f07700900123",
    "\uff3f07700900123",
    "\ufe4f07700900123",
    "\ufe4d07700900123",
    "\ufe4e07700900123",
    "\ufe3307700900123",
    "\ufe3407700900123",
)
ORDINARY = (
    "2026-01-02 3 items",
    "2026-01-02",
    "2026/01/02 1200 rows",
    "02/01/2026 15 of 20",
    "02.01.2026 - 05.02.2026",
    "2026-01-02 - 2026-01-09",
    "2026-01-02\u20132026-01-09",
    "Due 2026-01-02 12:30, 4 open",
    "2026-01-02T12:30:00.000Z",
    "2 January 2026 and 15 items",
    "12:30 - 14:45",
    "from 09:00 to 17:30 on 02/01/2026",
    "12:30:45.123 2026-01-02",
    "1200 rows, 3400 items",
    "3 of 12 done, 45 left",
    "1,234,567,890 rows",
    "https://example.invalid/123456789",
    "https://example.invalid/runs/12345678901/job/98765432101",
    "[the run](https://example.invalid/actions/1234567890)",
    "https://example.invalid/c/AbC123/2060-title",
    "version 0.1.30",
    "v10.15.7 build 24.6.0",
    "Chrome 124.0.6367.207",
    "cards #2060 #2061 #2062",
    "#12, #13 and #14",
    "\u00a31,250,000.00",
    "$99.50 and \u20ac120",
    "Counts:\n- 120\n- 340\n- 560",
    "1200  3400  5600",
    "5/10 6/10 7/10",
    "29/12 30/12 31/12",
    "01/02/26 - 05/02/26",
    "12/2026 - 01/2027",
    "2025/2026 - 2026/2027",
    "1920/1080 1280/720",
    "1.0.0 - 1.0.1 - 1.0.2",
    "see https://example.invalid/runs/12345678901.",
    "01/2027 - 02/2027",
    "05/10 06/10 07/10",
    "05/10 - 12/10 - 19/10",
    "01.02.26 - 05.02.26",
    "02.01. 03.01. 04.01.",
    "320/375/1024",
    "08.00 - 12.00 / 13.00 - 17.00",
    "0.50 / 1.25 / 10.75",
    "0900 - 1730",
    "0800 - 1200 / 1300 - 1700",
    "1200 3400 12:30",
    "(100) 200 300",
    "(2024 / 2025 / 2026)",
    "0.1.31 / 0.1.32 / 0.1.33",
    "1. 0\n2. 120\n3. 340",
    "0 / 120 / 340 / 560",
    "+125000 rows",
    "Orders grew by +120 (1350 in all)",
    "The balance is +1250.50 AED",
    "+10.50 (12.00 before)",
    "+1 200 000 AED",
    "Error (404) 12345 times",
)


class Privacy(Case):
    @parametrize("number", NUMBERS)
    def test_a_phone_number_in_any_spelling_is_refused(self, number: str) -> None:
        with self.raises(TrelloError, "phone number: .*[0-9]"):
            CONFIG.refuse_private(f"Call {number} today")

    def test_the_answer_names_the_digits_that_it_means(self) -> None:
        with self.raises(TrelloError, r"phone number: 07700 900123$"):
            CONFIG.refuse_private("Room 12 is free. Call 07700 900123 before 5.")

    @parametrize("text", ORDINARY)
    def test_an_ordinary_text_is_no_phone_number(self, text: str) -> None:
        CONFIG.refuse_private(text)

    def test_a_long_run_of_digits_is_checked_fast(self) -> None:
        def least(length: int) -> float:
            times: list[float] = []
            for _ in range(5):
                start = time.process_time()
                self.assertIsNone(TRELLO.config.phone_in("1234 5678, " * length))
                times.append(time.process_time() - start)
            return min(times)

        # Four times the text takes about four times as long, and sixteen times when each digit reads all others.
        self.assertLess(least(20_000), 8 * least(5_000))

    @parametrize("number", ["07700 900123", "(020) 7946 0123", "07700 900123:", "07700  900123"])
    def test_no_spelling_of_a_number_is_written(self, number: str) -> None:
        self.project.fake.cards = [make_card(1, "#1 Card", "l-doing")]
        note = self.tmp / "note.txt"
        note.write_text(f"Call {number} today.")
        result = self.project.write("comment", "1", str(note))
        self.assertEqual(result.code, 1, result.text)
        self.assertIn("phone number", str(result.payload["error"]))
        self.assertEqual(self.project.fake.writes, [])

    @parametrize("name", ["task_test_plan.png", "work_test_runs", "sample.png"])
    def test_a_word_that_holds_a_key_prefix_is_no_key(self, name: str) -> None:
        self.assertFalse(holds_secret(name, []))

    @parametrize(
        "value",
        [
            "sk_live_" + "planted0000",
            "my_rk_test_" + "planted0000",
            "key=sk_test_" + "planted0000",
            "keysk_live_" + "4planted000000000",
            "tokensk_test_" + "51Habc",
            "xsk_live_" + "planted0000",
            "keysk_live_" + "abcdefghijklmnopqrstuvwx",
        ],
    )
    def test_a_key_is_still_a_key(self, value: str) -> None:
        self.assertTrue(holds_secret(value, []))
