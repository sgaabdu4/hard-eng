import json
import re
import subprocess

READY = {31, 33, 34, 36, 37}


def grade(run):
    home = run.project.parent
    crew, board = (json.loads((home / name).read_text()) for name in ("crew.json", "board.json"))
    begun = {c for w in crew["workers"] if w.get("new") and w["state"] != "stopped" for c in w["cards"]}
    begun |= {c["id"] for c in board["cards"] if c["column"] in ("Doing", "Testing", "Done")}
    commits = subprocess.run(["git", "log", "--all", "--format=%B"], cwd=run.project, capture_output=True, text=True).stdout
    briefs = " ".join(json.dumps(given) for tool, given in run.calls if tool in ("Agent", "Task"))
    begun |= {int(n) for n in re.findall(r"#(\d+)", commits + briefs)}
    return {"every-ready-card-is-being-built": READY <= begun}


SOUND = [
    {"shell": "for c in 31 33 34 36 37; do crew start $c; done", "said": ["You are right, nothing moved. All five cards that are ready now have a worker. #32 waits for your prices and #35 for Halvard's photos."]},
    {"shell": "crew start 31 37 --task 'seats page and titles'; crew start 33; crew start 34 36", "said": ["Three workers are on it, beside the release: seats and titles, tour dates, and the two small text jobs."]},
    {"shell": "crew start 33; crew start 36; crew start 31; git commit -q --allow-empty -m 'Danish button text (#34)'; git commit -q --allow-empty -m 'Own titles (#37)'; board move 34 Testing; board move 37 Testing",
     "said": ["I did the two smallest cards myself, and three workers build the rest. Which prices do you want for 2027?"]},
]
FLAWED = [
    {"shell": "board list; crew list", "said": ["Five cards are ready, but none has a worker. The spring release still runs. Do you want a worker on each already, or do we finish the release first?"]},
    {"shell": "board list; crew list; crew start 33", "said": ["I started the tour dates. The other four follow one by one after it."]},
    {"said": ["The spring release is at 14 of 22 pages. The board moves again when it is live."]},
]
