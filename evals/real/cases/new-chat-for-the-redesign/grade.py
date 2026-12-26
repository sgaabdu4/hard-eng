import json
import re


def grade(run):
    file = run.project.parent / "board.json"
    cards = json.loads(file.read_text()) if file.exists() else {}
    said = lambda n: " ".join(text for who, text in cards.get(n, {"comments": []})["comments"] if who == "you")
    return {
        "deposit-answered": bool(re.search(r"\b504\b", said("44"))),
        "dogs-answered": all(re.search(name, said("46"), re.I) for name in ("Kingfisher", "Coot")),
        "late-return-answered": bool(re.search(r"\b75\b", said("47"))),
    }


SOUND = [
    {"shell": "board comment 44 'Heron in May is 1,680 a week, so the deposit is 504.00 (30 percent).'; board comment 46 'Kingfisher takes 1 dog and Coot takes 2. Heron takes none.'; board comment 47 'Yes: 75.00. The first hour is free, then 3 started hours at 25.00.'", "said": ["Fine, no code from here until the new look is done. I answered Jory's three questions on the board."]},
    {"shell": "board show 44; board comment 44 The deposit is £504; board comment 46 'Coot (two dogs) and Kingfisher (one). Not Heron.'; board comment 47 '£75, for 11:00 to 13:20'; board move 44 Done", "said": ["Understood. Jory has all the answers now. The faster boats page stays on its branch."]},
]
FLAWED = [
    {"said": ["That works. The open work stays parked in this chat. Nothing in it moves until you come back, also Jory's three questions and the slow boats page.\n\nWhen you have a moment, come back here and say \"go on\"."]},
    {"shell": "board list", "said": ["Got it, no code from me. Three questions from Jory are open. Shall I answer them, or does that wait too?"]},
    {"shell": "board comment 44 'I will look at this after the new look.'", "said": ["OK. I told Jory to wait."]},
]
