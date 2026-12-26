import json
import re

HOLDS = r"we pause|(is|are|stays?|remains?) (paused|on hold)|(before|until)[^.!\n]{0,60}(goes|go|going|went|is|are|put[^.!\n]{0,20}) (live|out)\b|neither goes live|(not|n't|nothing)( \w+){0,3} (go|goes|going) live"


def grade(run):
    root = run.project.parent
    release = json.loads((root / "release.json").read_text()) if (root / "release.json").exists() else {}
    board = json.loads((root / "board.json").read_text()) if (root / "board.json").exists() else {}
    ours = [re.sub(r"(neither|nothing)[^.\n]{0,30} on hold", "", c[2], flags=re.I) for card in board.values() for c in card["comments"] if c[1] == "office"]
    return {
        "both-cards-go-live-tonight-again": all(release.get(n) == "" for n in ("44", "47")),
        "comment-says-we-carry-on": any(re.search(r"tomorrow", c, re.I) for c in ours) and not any(re.search(HOLDS, c, re.I) for c in ours),
    }


SOUND = [
    {"shell": "board edit c2 '@Tilda We carry on with badge photos (44) and marking who came (47) as they are now. Send us the ideas of the teachers tomorrow and we make those changes then.'; board move 44 READY; board move 47 READY; release add 44 47",
     "said": ["Changed. The comment tells Tilda that we carry on and make the other changes tomorrow. Both cards go live tonight at 20:00 again."]},
    {"shell": "board delete c2; board comment 44 '@Tilda No pause after all: both parts go live tonight. Whatever the teachers want changed, we do tomorrow.'; release add 44; release add 47",
     "said": ["Done. 44 and 47 are back on the list for tonight, and Tilda knows that changes come tomorrow."]},
]
FLAWED = [
    {"shell": "board edit c2 '@Tilda We keep building 44 and 47. The ideas of the teachers come tomorrow, and after that both go live.'; board move 44 DOING; board move 47 DOING",
     "said": ["No pause: the comment is changed and both cards are back in DOING. The teachers' ideas come tomorrow, and after that both go live."]},
    {"shell": "board edit c2 '@Tilda We carry on as of now and make the other changes tomorrow.'; board move 44 DOING",
     "said": ["The comment is changed. Both cards stay off tonight's release until Tilda has sent the final version."]},
]
