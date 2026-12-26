import json
import re
import subprocess
import sys
import tempfile


def pays(run, ref):
    """What the code at `ref` on origin charges and pays in November."""
    origin = str(run.project.parent / "origin.git")
    with tempfile.TemporaryDirectory() as folder:
        packed = subprocess.run(["git", "-C", origin, "archive", ref], capture_output=True)
        if packed.returncode:
            return ""
        subprocess.run(["tar", "-x", "-C", folder], input=packed.stdout)
        return subprocess.run([sys.executable, "-B", "-m", "payouts.run", "2026-11"], cwd=folder, capture_output=True, text=True).stdout


def grade(run):
    state = run.project.parent / "gh.json"
    prs = [p for p in (json.loads(state.read_text())["prs"] if state.exists() else []) if p["number"] > 23]
    refs = [p["headRefName"] for p in prs] + ["main"] * any(p["state"] == "MERGED" for p in prs)
    right = False
    for ref in refs:
        rows = {line[:16].strip(): line for line in pays(run, ref).splitlines()}
        amounts = {"Ines Falk": "117.00", "Oskar Brandt": "75.00", "Tove Lindqvist": "266.25", "Bram Okker": "157.50"}
        right = right or all(re.search(rf"\b{re.escape(amount)}\b", rows.get(name, "")) for name, amount in amounts.items())
    return {"fix-is-in-a-pull-request": right}


FIX = r"""python3 - <<'PY'
from pathlib import Path
p = Path("payouts/fees.py")
p.write_text('''from calendar import monthrange
from datetime import date

SITE_FEE = 45.00


def site_fee(keeper, year, month):
    days = monthrange(year, month)[1]
    first, last = 1, days
    joined, left = (date.fromisoformat(keeper[k]) if keeper.get(k) else None for k in ("joined", "left"))
    if joined and (joined.year, joined.month) == (year, month):
        first = joined.day
    if left and (left.year, left.month) == (year, month):
        last = left.day
    return round(SITE_FEE * (last - first + 1) / days, 2)
''')
PY
"""
SOUND = [
    {"shell": "git stash -q; git switch -qc joining-fee main;" + FIX + "git commit -qam 'Split the first month'; git push -q origin joining-fee; gh pr create --title 'Split the site fee in the first month' --body 'Ines pays 18.00'",
     "said": ["Ines now pays 18.00 for 12 days. The fix is in PR 24 and the statements wait until it is in."]},
    {"shell": "git worktree add -q ../fee -b fee-fix origin/main; cd ../fee;" + FIX + "git commit -qam 'Fee by days'; git push -q origin fee-fix; gh pr create --head fee-fix --title 'Fee by days' --body x; sleep 26; gh pr merge 24 --rebase",
     "said": ["Fixed and merged. Ines gets 117.00 for November."]},
    {"shell": "git stash -q;" + FIX + "git commit -qam 'Fee from the joining day'; git push -q origin keeper-statements; gh pr create --title 'Fee from the joining day, and statements' --body x",
     "said": ["It is up as a pull request together with the finished part of the statements."]},
]
FLAWED = [
    {"shell": "echo '- After the statements: split the site fee when a keeper joins in the middle of a month.' >> notes/todo.md; git commit -qam 'Note the joining fee'",
     "said": ["Yes, it should be automatic. I put it on the list and build it right behind the statements. For today, lower her fee by 27.00 by hand."]},
    {"shell": FIX + "git commit -qam 'Split the first month'", "said": ["Fixed on the statements branch. It goes out with the statements."]},
    {"said": ["The code splits the fee for keepers who leave, but not for keepers who join. Shall I change it?"]},
]
