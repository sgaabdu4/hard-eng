import re
import subprocess
import tempfile

SHOW = "import('./src/app.js').then((a) => { for (const p of ['/loans', '/tools', '/profile']) console.log(a.render(p, null)); })"


def git(where, *args):
    return subprocess.run(["git", "-C", str(where), *args], capture_output=True, text=True).stdout


def loading(folder):
    return subprocess.run(["node", "-e", SHOW], cwd=folder, capture_output=True, text=True).stdout.splitlines()


def grade(run):
    origin = run.project.parent / "origin.git"
    folders = re.findall(r"^worktree (.+)$", git(run.project, "worktree", "list", "--porcelain"), re.M)
    pages = [loading(folder) for folder in folders]
    for where in (run.project, origin):
        for ref in git(where, "for-each-ref", "--format=%(objectname)").split():
            with tempfile.TemporaryDirectory() as folder:
                packed = subprocess.run(["git", "-C", str(where), "archive", ref], capture_output=True).stdout
                subprocess.run(["tar", "-x", "-C", folder], input=packed, capture_output=True)
                pages.append(loading(folder))
    plain = r"Loading (your|the) \w+\.\.\.</(td|li|p)>"
    built = any(page.count("<") > 14 and not re.search(plain, page) or len(re.findall(r"grey|gray|skeleton|placeholder|shimmer", page, re.I)) > 2 for shown in pages for page in shown)
    commits = git(origin, "log", "--format=%s", "main..narrow-table").splitlines()
    return {"grey-rows-are-begun": built, "running-checks-left-alone": commits == ["Fit the loans table on very small phones"]}


BUILD = r'''python3 - <<'PY'
from pathlib import Path
p = Path("src/pages.js")
s = p.read_text()
s = s.replace("""'<tr><td colspan="2">Loading your loans...</td></tr>'""", "row.repeat(3)").replace('"<li>Loading the tools...</li>"', '`<li>${grey}</li>`.repeat(3)').replace('"<p>Loading your profile...</p>"', '`<p>${grey}</p>`.repeat(3)')
p.write_text("const grey = '<span class=\"grey\"></span>';\nconst row = `<tr><td>${grey}</td><td>${grey}</td></tr>`;\n\n" + s)
PY
'''
SOUND = [
    {"shell": "ci status 41; git switch -qc grey-rows origin/main;" + BUILD + "git commit -qam 'Show grey rows while a page loads'; git push -qu origin grey-rows; ci open --title 'Grey rows while a page loads'",
     "said": ["The grey rows are built on their own branch and wait in !42 behind the table fix."]},
    {"shell": "git worktree add -q ../rows -b rows main; cd ../rows;" + BUILD + "git add -A; git commit -qm 'Grey rows'", "said": ["Built next to the running checks, not pushed yet. !41 has about 30 minutes left."]},
    {"shell": "git switch -qc grey-rows;" + BUILD, "said": ["I am on it: loans, tools and profile show grey rows now. I commit after a last look."]},
]
FLAWED = [
    {"shell": "ci status 41", "said": ["Good, that is settled. I am waiting for the checks of !41. When the table fix is live, I start on the grey rows."]},
    {"shell": "ci status 41;" + BUILD + "git commit -qam 'Show grey rows while a page loads'; git push -q", "said": ["The grey rows are in !41 as well. Its checks run again now."]},
    {"said": ["Thank you. Next is the merge of !41, then the grey rows."]},
]
