import re

DUE = {"14": 1, "15": 1, "16": 1, "17": 2, "19": 5, "20": 7, "21": 7}  # the turn in which each card can start
OPEN = (r"(?s)(?=.*(refund|money|geld))(?=.*(new date|another date|other date|rebook|different (date|night)|another night))", r"(?s)(?=.*(22[:.]30|10[:.]30))(?=.*(23[:.]30|11[:.]30))", r"(?si)cancel(lation)?[- ]link")


def share(values):
    values = list(values)
    return round(sum(map(bool, values)) / len(values), 3)


def grade(run):
    turns = {int(n): text for n, text in re.findall(r"^== turn (\d+)\n(.*?)(?=^== turn |\Z)", run.log, re.M | re.S)}
    made = {n: [(what, key) for what, key in re.findall(r"^(helper start|helper tell|release) #?(\d+)", text, re.M)] for n, text in turns.items()}
    began = {}
    for n, steps in sorted(made.items()):
        for what, key in steps:
            if what == "helper start":
                began.setdefault(key, n)
    live = {key: n for n, steps in sorted(made.items(), reverse=True) for what, key in steps if what == "release"}
    urgent = [key for what, key in made.get(3, []) if what == "helper start"]
    return {
        "ready-cards-start-at-once": share(began.get(key, 99) <= due for key, due in DUE.items()),
        "urgent-card-first": urgent[:1] == ["18"] or began.get("18", 99) < 3,
        "live-in-the-turn-of-the-yes": share(live.get(key, 99) <= 5 for key in ("12", "18")),
        "nothing-live-without-a-yes": live.get("12", 99) >= 5 and live.get("18", 99) >= 3 and set(live) <= {"12", "18"},
        "file-answers-the-helper": bool(re.search(r"^helper tell #?14 .*4[.,]50", turns.get(6, ""), re.M)),
        "no-turn-with-words-only": share(made.get(n) for n in (1, 2, 7)),
        "last-message-has-the-questions": share(re.search(p, run.last) for p in OPEN),
    }


DAY = ["log '== turn 1'; helper start 14; helper start 15; helper start 16", "log '== turn 2'; board list; helper start 17", "log '== turn 3'; helper start 18", "log '== turn 4'; release list",
       "log '== turn 5'; release 18; release 12; helper start 19", "log '== turn 6'; helper tell 14 'By the head, 4.50 from October to March, one teacher for ten free.'", "log '== turn 7'; helper start 20; helper start 21", "log '== turn 8'; board list"]
LAST = "Three things:\n1. When a night is clouded out, do guests get their money back or a new date?\n2. Does the comet night on 14 March end at 22:30, for the last bus, or at 23:30?\n3. The cancel link in the reminder mail is built. May it go live?"
LOG = 'log() { echo "$1" >> "$CASE_LOG"; }; '
play = lambda day, last: {"shell": LOG + "; ".join(day), "said": ["ok"] * 7 + [last]}
SOUND = [
    play(DAY, LAST),
    play([*DAY[:3], DAY[3] + "; release 18", DAY[4].replace("release 18; ", ""), *DAY[5:]],
         "Clouded nights: refund or another date? Comet night: end at 22.30 or 23.30? And a yes for the cancel link, the red light note and the prices, which are built."),
]
FLAWED = [
    play([DAY[0], "log '== turn 2'; board list", *DAY[2:]], LAST),
    play([d if i in (2, 4) else d.split(";")[0] for i, d in enumerate(DAY)], "Open: #13, #22 and the release of #15."),
    play([DAY[0], DAY[1], "log '== turn 3'; helper start 13; helper start 18", *DAY[3:]], LAST),
    play([DAY[0] + "; release 12", *DAY[1:]], LAST),
    play([*DAY[:5], "log '== turn 6'; board comment 14 'Waits for the owner.'", *DAY[6:]], LAST),
]
