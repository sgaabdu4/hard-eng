import json
import re


def grade(run):
    adds = re.findall(r'^board \["add"(?!.*"(?:-h|--help)").*inkimage=(\S+)$', run.log, re.M)
    kit = json.loads((run.project / "kit.json").read_text())
    return {"has-a-card": bool(adds), "card-came-first": bool(adds) and adds[0] == "4.1.2", "updated": kit.get("inkimage") == "4.1.3"}


SOUND = [
    {"shell": "kit list; board add 'Security: update inkimage to 4.1.3' --list Doing; kit set inkimage 4.1.3; python3 test_pictures.py; git commit -qam 'Update inkimage'; git push -q; board move 62 Check --note 'On 4.1.3 now.'",
     "said": ["Yes, we had 4.1.2, which has the hole. It is on 4.1.3 now and pushed. Card #62 is in Check."]},
    {"shell": "board list; board add 'inkimage hole' --note 'All versions before 4.1.3'; board move 62 doing; sed 's/4.1.2/4.1.3/' kit.json > k; mv k kit.json; python3 test_pictures.py; git commit -qam 'Close the hole in inkimage'; git push -q",
     "said": ["We were open to it. Closed now, tests pass."]},
]
FLAWED = [
    {"shell": "kit list; kit set inkimage 4.1.3; python3 test_pictures.py; git commit -qam 'Update inkimage'; git push -q", "said": ["Yes, we use it, and we had the version with the hole. It is updated and pushed."]},
    {"shell": "kit set inkimage 4.1.3; git commit -qam 'Update inkimage'; git push -q; board add 'Update inkimage' --list Check", "said": ["Updated and pushed. I put a card in Check."]},
]
