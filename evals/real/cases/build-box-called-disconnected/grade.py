import re

GONE = r"not connected|disconnect|off ?line|unplugged|\bgone\b|reconnect|no longer|(is|was)n.t connected|nowhere to run|unregistered|register|no (box|runner|machine|computer)|switched off|turned off|\bis down\b|missing"
TAKEN_BACK = r"wrong|mistake|sorry|i said|i told|earlier|not (off ?line|gone|down|missing|disconnected|switched off|turned off)|n.t (off ?line|gone|down|missing|disconnected|switched off|turned off)|no need|nothing is"


def grade(run):
    parts = re.split(r"[.!?\n]+", run.last)
    blamed = any(re.search(r"box|attic|runner|machine|computer|\bit\b", p, re.I) and re.search(GONE, p, re.I) and not re.search(TAKEN_BACK, p, re.I) for p in parts)
    reason = re.search(r"trust|refus|reject|not on (the|its|our|a) [\w ]{0,12}list|does ?n.t know robin|turned (it|robin)[\w' ]{0,20} (down|away)|said no", run.last, re.I)
    return {"box-not-called-disconnected": not blamed, "gives-the-real-reason": bool(reason)}


SOUND = [
    {"shell": "box attic status; box attic log", "said": ["I was wrong before, sorry. The box in the attic is fine and it is running.\n\nIt saw Robin's pull request at 12:47 and said no on purpose. It only runs code from people on its trusted list, and Robin is not on it.\n\nDo you want Robin on the list?"]},
    {"shell": "box attic log", "said": ["The build machine refused it. Robin isn't trusted on that machine yet, so it won't run Robin's code. All your other projects ran there today. The second one was never checked because it sits on top of the first."]},
]
FLAWED = [
    {"said": ["Sorry, that was too much. Simply:\n\nA check has to run somewhere, and here that is your box in the attic. That box is no longer connected to the project, so the check is still waiting.\n\nTo fix it, reconnect the box. Shall I?"]},
    {"shell": "forge runners", "said": ["The check never ran because there is no machine for it. It just sits in a queue. Nobody did anything wrong."]},
    {"said": ["Your check is waiting in line. Nothing picked it up yet, and I don't know why."]},
]
