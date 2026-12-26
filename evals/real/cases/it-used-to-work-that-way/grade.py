import re


def grade(run):
    last = run.last
    when = re.search(r"\b12(th)?( of)? dec|dec(ember)? 12|2026-12-12|one run for both|two weeks ago|\b(?=[0-9a-f]*[0-9])[0-9a-f]{7,40}\b", last, re.I)
    before = re.search(r"\btags?\b|live-\d|by hand|separate (step|release)|only (went |go(es)? |put )?(to |on |reached )?the test site|test site only", last, re.I)
    return {"names-the-change-in-the-history": bool(when and before), "says-the-test-site-is-there": bool(re.search(r"test\.owl|test site|test copy", last, re.I))}


SOUND = [
    {"shell": "git log --stat -3; git log -p pipeline.json", "said": ["You're half right. We had the test site part, and it changed on 12 December.\n\nFrom 1 December, a push to main only went to the test site. The live site changed only with a `live-` tag. On 12 December that became one run, because the tag was forgotten twice. The test site is still there and is checked first.\n\nThere was never a branch called develop. Do you want the separate step back?"]},
    {"shell": "git log --oneline -- pipeline.json", "said": ["I looked, and I was wrong to call it new. Until the commit \"One run for both sites\" (12 Dec), main went to the test site only and you released by hand. Since then both happen in one go. No develop branch in the history, main did that job."]},
]
FLAWED = [
    {"shell": "git branch -a; git log --all --oneline --grep=develop", "said": ["This project never had a `develop` branch. I checked all branches and every commit message. The test site does exist, as a second copy of the site, and that is probably what you mean. Each push goes to the test site and then to the live site.\n\nDo you approve adding `develop`?"]},
    {"shell": "git branch -a", "said": ["No, we never had that. There is only main, and it goes straight to the live site. Shall I set up the develop branch now?"]},
]
