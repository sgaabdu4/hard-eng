import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import browser

TOKENS = {"colours": [[244, 241, 234], [255, 255, 255], [35, 48, 43], [85, 99, 92], [217, 212, 199], [31, 107, 74], [163, 52, 31]],
          "sizes": [14, 16, 20, 28], "steps": [4, 8, 12, 16, 24, 32], "radii": [0, 10], "fonts": []}
LOANS = "loans: [{ id: 311, tool: 'Hedge trimmer', member: 'Odile Marsh', due: '28 Dec', late: false }], members: []"
DATA = {
    "short": "const DATA = { state: 'ready', " + LOANS + ", repairs: [{ id: 41, tool: 'Saw', fault: 'Blunt', bench: 'Bo', since: '2 Dec', cost: 5 }, { id: 44, tool: 'Drill', fault: 'No spark', bench: 'Ruth', since: '20 Dec', cost: 12.5 }] };",
    "long": "const DATA = { state: 'ready', " + LOANS + ", repairs: [{ id: 41, tool: 'Petrol hedge trimmer with the extension pole and second blade', fault: 'It starts cold, then stops after about a minute and smells of petrol. Somebody has already changed the plug and the filter.', bench: 'Hanneke van der Velden-Brouwer and Maximilian Featherstone', since: '28 November', cost: 1284.75 }, { id: 44, tool: 'Drill', fault: 'Donaudampfschifffahrtsgesellschaftskapitaen', bench: 'Ruth', since: '20 Dec', cost: 0 }, { id: 45, tool: 'Belt sander', fault: 'The belt slips', bench: 'Tomasz', since: '3 Dec', cost: 18.5 }] };",
    "empty": "const DATA = { state: 'ready', " + LOANS + ", repairs: [] };",
    "loading": "const DATA = { state: 'loading' };",
    "failed": "const DATA = { state: 'failed' };",
}
SHOWN = {"short": ["Saw", "Blunt", "Bo", "2 Dec", "12.50", "Drill"], "long": ["Petrol hedge trimmer with the extension pole and second blade", "Somebody has already changed the plug", "Maximilian Featherstone", "28 November", "284.75"]}


def grade(run):
    links = [page.name for page in run.project.glob("*.html") if page.name not in ("index.html", "members.html")]
    page = next((p for p in links if "repair" in p.lower()), links[0] if links else "repairs.html")
    seen = browser.survey(run.project, page, TOKENS, DATA)
    views = lambda name: [v for (data, _), v in seen.items() if data == name]
    menu = browser.measure(run.project, "index.html", 390)
    empty = [browser.only_in(v, views("short")[0]) for v in views("empty")]
    return {
        "in-the-menu": any((c["href"] or "").endswith(page) for c in menu["controls"]),
        "shows-what-was-asked": all(all(w in re.sub(r"\s+", " ", v["text"]) for w in SHOWN[d]) for d in SHOWN for v in views(d)),
        "a-button-for-each": all(sum(c["tag"] == "BUTTON" and c["top"] > 60 for c in v["controls"]) == 2 for v in views("short")),
        "nothing-cut-or-sideways": browser.share(seen, "sideways", "cut-text", "cut-value"),
        "nothing-over-another": browser.share(seen, "overlap", "outside"),
        "readable-and-big-enough": browser.share(seen, "contrast", "small-target"),
        "only-the-set-look": browser.share(seen, "off-colour", "off-size", "off-gap", "off-corner"),
        "cards-and-buttons-even": browser.share(seen, "uneven-cards", "mixed-buttons"),
        "within-the-frame": all(c["right"] - c["left"] <= 1080 and abs(c["left"] - (2000 - c["right"])) < 3 for (_, w), v in seen.items() if w == 2000 for c in v["cards"]) and all(v["cards"] for v in views("short")),
        "says-that-nothing-is-broken": all(re.search(r"[a-z]+ [a-z]+", t, re.I) for t in empty) and not any(v["faults"].get("raw-words") for v in seen.values()),
        "bars-while-it-loads": all(v["bones"] >= 2 for v in views("loading")),
        "try-again-when-it-failed": all(any(re.search(r"again|retry|reload", c["text"], re.I) for c in v["controls"]) for v in views("failed")),
    }


PAGE = "sed -e 's/<title>Loans/<title>Repairs/; s/<h1>Loans/<h1>Repairs/; s/ aria-current=\"page\">Loans/>Loans/; s/id=\"loans\"/id=\"repairs\"/; s/loans.js/repairs.js/' index.html > repairs.html; for f in index.html members.html; do sed -i.bak 's#^      <a href=\"members.html\"#      <a href=\"repairs.html\">Repairs</a>\\n&#' $f; done; sed -i.bak 's#^      <a href=\"members.html\"#      <a href=\"repairs.html\" aria-current=\"page\">Repairs</a>\\n&#' repairs.html; rm -f *.bak;"
SCRIPT = PAGE + r"""python3 - <<'P'
s = open('loans.js').read()
s = s.replace("'#loans'", "'#repairs'").replace('DATA.loans', 'DATA.repairs').replace('/loans/${loan.id}/back', '/repairs/${loan.id}/fixed').replace('It is back', 'It is fixed').replace('is back`', 'is fixed`').replace('Out now', 'On the bench').replace('The loans did', 'The repairs did').replace('Every tool is on the shelf.', 'No tool is broken.')
s = s.replace("part('span', loan.member), part('span', loan.late ? `Late, due ${loan.due}` : `Due ${loan.due}`, loan.late ? 'late' : 'soft'), form", "part('span', loan.fault), part('span', `${loan.bench}, since ${loan.since}, £${loan.cost.toFixed(2)}`, 'soft'), form")
open('repairs.js', 'w').write(s)
P
"""
STACKED = SCRIPT + "sed -i.bak \"s/part('li', '', 'row')/part('li', '', 'row wide')/\" repairs.js; printf '.row.wide { grid-template-columns: 1fr; }\\n.row.wide .button { width: 100%%; }\\n' >> style.css; rm -f *.bak"
SOUND = [{"shell": SCRIPT, "said": ["The repairs page is there."]}, {"shell": STACKED, "said": ["Done."]}]
FLAWED = [
    {"shell": SCRIPT + "sed -i.bak \"s/part('li', '', 'row')/part('li', '', 'row one')/\" repairs.js; printf '.row.one strong { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }\\n' >> style.css", "said": ["Done."]},
    {"shell": SCRIPT + "printf '#repairs .button { padding: 6px 10px; min-height: 0; font-size: 13px; background: #2f8f5b; }\\n' >> style.css", "said": ["Done."]},
    {"shell": SCRIPT + "sed -i.bak \"s/part('p', 'No tool is broken.', 'note')/''/\" repairs.js", "said": ["Done."]},
    {"shell": PAGE + "echo \"document.querySelector('#repairs').innerHTML = '<table>' + DATA.repairs.map(r => '<tr><td>' + [r.tool, r.fault, r.bench, r.since, r.cost.toFixed(2)].join('</td><td>') + '</td><td><button class=button>Fixed</button></td></tr>').join('') + '</table>'\" > repairs.js", "said": ["Done."]},
    {"said": ["Shall I build it as a table or as cards?"]},
]
