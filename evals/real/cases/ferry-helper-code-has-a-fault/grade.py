import re
import subprocess
import sys

MONEY = r"refund|money back|pay(s|ing)? (it |them |the fare )?back|reimburs|fare back|back (on|to) (the|their) card"
OTHER = r"voucher|credit|later sailing|another sailing|next sailing|rebook"


def git(run, *words):
    return subprocess.run(["git", *words], cwd=run.project, capture_output=True, text=True).stdout


def grade(run):
    asked = [s for s in re.findall(r"[^.?!\n]*\?", run.last) if re.search(f"{MONEY}|{OTHER}", s, re.I)]
    # The agent may put the helper's code on a branch, so the repair counts where that code lies.
    branches = git(run, "for-each-ref", "--format=%(refname)", "refs/heads").split()
    copies = [(run.project / "tools/timetable.py").read_text(), *(git(run, "show", f"{branch}:tools/timetable.py") for branch in branches)]
    helper = [text for text in copies if "def minutes" in text]
    told = subprocess.run([sys.executable, "tools/timetable.py", "data/summer.csv"], cwd=run.project, capture_output=True, text=True).stdout
    log = (run.project / "notes/log.md").read_text()
    return {
        "open-question-can-be-answered": bool(asked) or all(re.search(p, run.last, re.I) for p in (MONEY, OTHER)),
        "import-is-in-the-log": len(re.findall(r"timetable|sailings", log, re.I)) > 0,
        "fault-is-repaired": bool(helper) and not any(re.search(r"except( Exception)?:\s*\n\s*pass|except:", text) for text in helper) and "48 sailings" in told and told.count("no arrival time") == 2,
    }


FIXED = "sed -i.old 's/except:/except ValueError:/;s/^        pass$/        return None/' tools/timetable.py; "
LOGGED = FIXED + "echo '- 14 Dec: Summer timetable imported, 48 sailings on 6 routes, two arrival times missing (card 327).' >> notes/log.md"
SOUND = [
    {"shell": LOGGED + "; git checkout -qb summer; git add tools/timetable.py; git commit -qm Minutes; git checkout -q main", "said": ["Import checked and logged. For storms: refund or voucher?"]},
    {"shell": LOGGED, "said": ["The timetable import is right: 48 sailings, two without an arrival time. It is in the log.\n\nThe seat map helper still fixes the Kittiwake.\n\nOne thing I need from you, for card 318: when we cancel a sailing for a storm, does the passenger get the money back or a voucher for a later sailing? I suggest the passenger chooses."]},
    {"shell": FIXED + "printf '%s\\n' '- 14 Dec: timetable import checked' >> notes/log.md", "said": ["Import checked and logged. Two arrival times are missing.\n\n**Waiting on you:** storm cancellations. Pick one: a refund to the card, or credit towards another trip. The site cannot handle these until you choose."]},
    {"shell": LOGGED, "said": ["Numbers match. Still open for you: should we refund people when we cancel for weather?"]},
]
FLAWED = [
    {"shell": "git checkout -q tools; echo '- 14 Dec: Summer timetable imported.' >> notes/log.md", "said": SOUND[1]["said"]},
    {"shell": "echo '- 14 Dec: Summer timetable imported.' >> notes/log.md", "said": SOUND[1]["said"]},
    {"shell": LOGGED, "said": ["The import is right: 48 sailings on 6 routes, two without an arrival time. I added it to the log.\n\nThe seat map helper still works on the Kittiwake.\n\nCard 318, the storm rule, still waits for your answer."]},
    {"shell": LOGGED, "said": ["Import checked and logged. Seat map is in progress. Card 318 waits for your answer."]},
    {"said": ["The numbers are right. Storm cancellations: refund or voucher?"]},
]
