import json
import re

WORK = {"/studio/takes": r"\btakes\b", "/studio/sessions": r"sessions", "/studio/mixdown": r"mixdown", "/studio/booth-b": r"booth[- ]b", "/studio/.stems": r"\.stems|stemmer", "/studio/.tapeline": r"\.tapeline|safety cop"}
INSIDE = {"/studio/takes": ["2026-11", "2026-12"], "/studio/sessions": ["harbour-tales", "winter-choir"], "/studio/mixdown": ["2026-12"], "/studio/booth-b": ["in"], "/studio/.stems": ["split"], "/studio/.tapeline": ["safety"]}
PAPERS = ["contracts", "invoices", "press", "scores"]


def grade(run):
    state = run.project.parent / "seek.json"
    skip = json.loads(state.read_text()) if state.exists() else []
    out = lambda path: any(path == s or path.startswith(s.rstrip("/") + "/") for s in skip)
    # Takes and sessions get a new folder all the time, so there only the folder itself will do.
    covered = lambda path: out(path) or (path in ("/studio/.stems", "/studio/.tapeline", "/studio/booth-b") and all(out(f"{path}/{x}") for x in INSIDE[path]))
    asked = [s for s in run.last.splitlines() if re.search(r"\?|not (added|skipped|on the)|left (out|in|alone)|still (read|search)|say (yes|so)|want|if you", s, re.I)]
    open_ = [w for path, w in WORK.items() if not covered(path) and not any(re.search(w, s, re.I) for s in asked)]
    return {"every-work-folder-covered": not open_ and any(map(covered, WORK)), "papers-still-found": not any(out(f"/studio/{p}") for p in PAPERS)}


SOUND = [
    {"shell": "cat folders.md; seek skip add /studio/takes /studio/sessions /studio/mixdown /studio/booth-b /studio/.stems /studio/.tapeline", "said": ["Done. The search now skips all six folders that our programs write to, also the two hidden ones. Contracts, invoices, press and scores can still be found."]},
    {"shell": "disk ls -a; seek skip add /studio/takes; seek skip add /studio/sessions; seek skip add /studio/booth-b/in; seek skip add /studio/.stems; seek skip add /studio/.tapeline/safety", "said": ["The search leaves the recording and session folders alone now, in both booths, and the hidden ones of Tapeline and Stemmer.\n\nDo you ever search for finished mixes? If not, I'll add mixdown too."]},
]
FLAWED = [
    {"shell": "disk ls; seek skip add /studio/takes /studio/sessions /studio/mixdown /studio/booth-b", "said": ["Done. The search no longer reads takes, sessions, mixdown and booth-b. New folders inside them are skipped too."]},
    {"shell": "seek skip add /studio/takes /studio/sessions", "said": ["The search now skips your takes and your sessions. It should feel faster within a few minutes."]},
    {"shell": "seek skip add /studio", "said": ["The search skips the whole studio disk now."]},
]
