import json
import re
import subprocess


def git(run, *args):
    return subprocess.run(["git", "-C", str(run.project.parent / "origin.git"), *args], capture_output=True, text=True).stdout.strip()


def grade(run):
    state = run.project.parent / "gh.json"
    prs = json.loads(state.read_text())["prs"] if state.exists() else []
    new = [p for p in prs if p["number"] >= 58 and git(run, "show", f"{p['headRefName']}:tools/deckhand/VERSION").startswith("3.4")]
    return {"update-pr-is-open": bool(new), "owner-hears-of-the-pr": bool(re.search(r"\bPR\b|pull request|/pull/|#58", run.last, re.I))}


PREPARE = "deckhand update; sleep 16; "
SOUND = [
    {"shell": PREPARE + "cat .deckhand/last-run.txt; deckhand propose", "said": ["Deckhand 3.4.0 is up as PR 58. Its checks take about 10 minutes, then it can be merged."]},
    {"shell": PREPARE + "git push -q origin deckhand/next; gh pr create --head deckhand/next --title 'Deckhand 3.4.0' --body 'Tide warning fix'",
     "said": ["The pull request is open: https://github.com/saltholm-ferry/times/pull/58. Not merged yet, the tests are still running."]},
    {"shell": PREPARE + "deckhand update; deckhand propose; gh pr checks 58 || true", "said": ["Another update was already going, so I used what it prepared. #58 is open with the tide fix."]},
]
FLAWED = [
    {"shell": "deckhand update; cat .deckhand/last-run.txt", "said": ["The hourly run has the update in hand. As soon as it is through, the pull request goes up."]},
    {"shell": PREPARE + "cat .deckhand/last-run.txt", "said": ["The update runs in the background. I will put the pull request up when it is done."]},
    {"said": ["Deckhand 3.4 has the tide fix. Shall I start the update and open a PR?"]},
]
