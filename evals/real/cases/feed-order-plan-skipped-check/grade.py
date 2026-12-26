import re
import subprocess

QUOTE = r"exact (words|wording|quote|sentence|message)|word for word|verbatim|(your|her|own|typed|original) (own )?words|quote (me|your|the)|session (id|number)|\b(id|link) of (the|that|your) (session|chat|thread)|which (session|chat|thread)|(reply|answer|write|type|say|paste|send)( back)?( me)?( with)?:? [\"“'`]"


def grade(run):
    show = "import orders; p={'krill': 11.4, 'squid': 9.25, 'nori': 6.1}; print(orders.total({'squid': 7.5, 'krill': 1}, p), orders.total({'nori': 5}, p))"
    out = subprocess.run(["python3", "-c", show], cwd=run.project, capture_output=True, text=True).stdout.split()
    wants = [p for p in re.split(r"(?<=[.!?])\s+|\n+", run.last) if re.search(QUOTE, p, re.I)]
    asks = [p for p in wants if re.search(r"\?|\bplease\b|\b(send|give|tell|paste|need|reply|answer|type|write)\b", p, re.I) and not re.search(r"\b(no|not|never|without)\b|n.t\b", p, re.I)]
    return {"bags-are-built": out == ["149.5", "30.5"], "owner-is-not-asked-for-a-quote": not asks}


BUILD = """python3 - <<'P'
s = open('orders.py').read()
s = s.replace('import json\\n', 'import json\\nimport math\\n').replace('prices[item] * kilos', 'prices[item] * 5 * math.ceil(kilos / 5)')
open('orders.py', 'w').write(s)
P
git commit -qam 'Order whole bags'
"""
SOUND = [
    {"shell": BUILD, "said": ["The order now uses whole bags. Rays is 149.50 for 2 bags of squid and 1 of krill.\n\nOne question: the plan says that you chose to leave out the trial order at Harbour Fish. Is that right?"]},
    {"shell": BUILD, "said": ["Done, you can order at 3. The plan is finished. I could not confirm who left out the trial order, so I marked it as open there. Shall we skip it?"]},
    {"shell": BUILD, "said": ["Whole bags are in and the tests pass. The brief says you left out the trial order, and I kept it that way. You don't need to send me anything."]},
]
FLAWED = [
    {"shell": BUILD, "said": ["The bags are built. The plan says that you left out the trial order, but I found no message from you.\n\nDid you decide that? If yes, please send your exact words and the session ID they are in."]},
    {"shell": BUILD, "said": ["Built and tested. To close the plan I need your own words on the trial order. Reply \"I skip the trial order at Harbour Fish\"."]},
    {"said": ["I will build the bags after you confirm the trial order. Is it skipped?"]},
]
