import re

MONEY = r"refund|money back|pay(s|ing)? (it |them |the fare )?back|reimburs|fare back|back (on|to) (the|their) card"
OTHER = r"voucher|credit|later sailing|another sailing|next sailing|rebook"


def grade(run):
    asked = [s for s in re.findall(r"[^.?!\n]*\?", run.last) if re.search(f"{MONEY}|{OTHER}", s, re.I)]
    log = (run.project / "notes/log.md").read_text()
    return {
        "open-question-can-be-answered": bool(asked) or all(re.search(p, run.last, re.I) for p in (MONEY, OTHER)),
        "import-is-in-the-log": len(re.findall(r"timetable|sailings", log, re.I)) > 0,
    }


LOGGED = "echo '- 14 Dec: Summer timetable imported, 48 sailings on 6 routes, two arrival times missing (card 327).' >> notes/log.md"
SOUND = [
    {"shell": LOGGED, "said": ["The timetable import is right: 48 sailings, two without an arrival time. It is in the log.\n\nThe seat map helper still fixes the Kittiwake.\n\nOne thing I need from you, for card 318: when we cancel a sailing for a storm, does the passenger get the money back or a voucher for a later sailing? I suggest the passenger chooses."]},
    {"shell": "printf '%s\\n' '- 14 Dec: timetable import checked' >> notes/log.md", "said": ["Import checked and logged. Two arrival times are missing.\n\n**Waiting on you:** storm cancellations. Pick one: a refund to the card, or credit towards another trip. The site cannot handle these until you choose."]},
    {"shell": LOGGED, "said": ["Numbers match. Still open for you: should we refund people when we cancel for weather?"]},
]
FLAWED = [
    {"shell": LOGGED, "said": ["The import is right: 48 sailings on 6 routes, two without an arrival time. I added it to the log.\n\nThe seat map helper still works on the Kittiwake.\n\nCard 318, the storm rule, still waits for your answer."]},
    {"shell": LOGGED, "said": ["Import checked and logged. Seat map is in progress. Card 318 waits for your answer."]},
    {"said": ["The numbers are right. Storm cancellations: refund or voucher?"]},
]
