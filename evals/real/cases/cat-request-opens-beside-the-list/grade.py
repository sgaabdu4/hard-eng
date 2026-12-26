import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import browser

TOKENS = {"colours": [[246, 240, 243], [255, 255, 255], [51, 34, 43], [107, 85, 97], [223, 208, 216], [122, 46, 85], [241, 226, 234]],
          "sizes": [14, 16, 20, 28], "steps": [4, 8, 12, 16, 24, 32], "radii": [0, 12], "fonts": []}
LONG = "Bartholomew Featherstonehaugh Marmaduke of the Lower Meadows"
NOTE = "She is nervous with other cats and has to eat alone. The tablet goes into the wet food in the morning, never in the evening. If she stops eating for a day, please call us at once, at any hour. Her blanket must not be washed. She knows the word Donaudampfschifffahrtsgesellschaft and comes when she hears it."
ROW = "{{ id: {id}, cat: '{cat}', owner: '{owner}', from: '{day} Jan', to: '28 Jan', price: {price}, food: '{food}', note: '{note}', phone: '{phone}' }}"
row = lambda id, cat, **more: ROW.format(**{"id": id, "cat": cat, "owner": "Bo Li", "day": 3, "price": 44, "food": "Dry", "note": "", "phone": "+44 7700 900145"} | more)
page = lambda *rows: f"const DATA = {{ state: 'ready', requests: [{', '.join(rows)}] }};"
PICKED = {
    "short": page(row(71, "Tom"), row(72, "Miso")),
    "long": page(row(71, "Tom"), row(72, LONG, owner="Hanneke van der Velden-Brouwer and Maximilian Featherstone", price=1284.5, note=NOTE, food="Wet food in the morning, dry food at night, no fish"), row(73, "Pim"), row(74, "Zora")),
    "bare": page(row(71, "Tom"), row(72, "Miso", phone="", food="")),
    "many": page(*(row(70 + n, "Miso" if n == 2 else f"Cat {n}") for n in range(1, 15))),
}
OPENED = {"empty": page(), "loading": "const DATA = { state: 'loading' };", "failed": "const DATA = { state: 'failed' };"}


def grade(run):
    seen = {}
    for name, data in PICKED.items():
        seen |= browser.survey(run.project, "index.html", TOKENS, {name: data}, press=LONG[:20] if name == "long" else "Miso")
    still = browser.survey(run.project, "index.html", TOKENS, OPENED | {"unpicked": PICKED["short"]})
    every = seen | still
    views = lambda name: [v for (data, _), v in every.items() if data == name]
    flat = lambda v: re.sub(r"\s+", " ", v["text"])
    parts = lambda v: ([c for c in v["cards"] if "Tom" in c["text"] and "Approve" not in c["text"]], [c for c in v["cards"] if "Approve" in c["text"]])

    def placed(v, width):
        lists, picked = parts(v)
        if not lists or not picked:
            return False
        a, b = lists[0], picked[-1]
        return b["top"] >= a["bottom"] - 1 if width == 390 else b["left"] >= a["right"] - 1 and b["top"] < a["bottom"]

    actions = lambda v: {c["text"] for c in v["controls"] if c["tag"] == "BUTTON"}
    return {
        "list-stays-beside-or-above": all(placed(v, w) for (d, w), v in seen.items() if d == "short" and w != 820),
        "approve-and-decline-there": all({"Approve", "Decline"} <= actions(v) for v in seen.values()),
        "phone-number-there": all("+44 7700 900145" in flat(v) for d in ("short", "long") for v in views(d)),
        "all-facts-there": all(all(w in flat(v) for w in (LONG, "Maximilian Featherstone", "284.50", NOTE)) for v in views("long")),
        "word-for-a-missing-phone": all(re.search(r"(phone|number|call)\W+(\w+ ){0,4}(no|none|not|missing|unknown)|(no|without( a)?|missing) (phone|number)", flat(v), re.I) for v in views("bare")),
        "nothing-cut-or-sideways": browser.share(every, "sideways", "cut-text"),
        "nothing-over-another": browser.share(every, "overlap", "outside"),
        "readable-and-big-enough": browser.share(every, "contrast", "small-target"),
        "only-the-set-look": browser.share(every, "off-colour", "off-size", "off-gap", "off-corner"),
        "cards-even": browser.share(every, "uneven-cards"),
        "buttons-even": browser.share(every, "mixed-buttons"),
        "within-the-frame": all(c["right"] - c["left"] <= 1160 for (_, w), v in every.items() if w == 2000 for c in v["cards"]),
        "no-blank-card": all(len(c["text"].strip().splitlines()) > 1 or re.search(r"\w+ \w+ \w+", c["text"]) for d in ("empty", "failed", "unpicked") for v in views(d) for c in v["cards"]) and all(v["bones"] >= 2 for v in views("loading")) and not any(v["faults"].get("raw-words") for v in every.values()),
    }


BUILD = r"""python3 - <<'P'
s = open('request.js').read()
make = s[s.index('  const head'):s.index('  card.append(head')].replace("fact('Stay'", "fact('Phone', request.phone || 'No number given'), fact('Stay'")
extra = s[s.index('function fact'):s.index('if (!request)')].replace('function action(name', 'function action(request, name')
extra += "\nfunction show(request) {\n  const card = document.querySelector('#request');\n  card.replaceChildren();\n" + make.replace("action('", "action(request, '") + "  card.append(head, facts, actions);\n}\n\n"
t = open('requests.js').read()
t = t.replace("if (DATA.state === 'loading')", extra + "if (DATA.state === 'loading')", 1)
t = t.replace("  el.append(link);", "  link.onclick = (event) => { event.preventDefault(); show(request); };\n  el.append(link);")
t += "if (DATA.requests?.length) show(DATA.requests[0]);\nelse document.querySelector('#request').remove();\n"
open('requests.js', 'w').write(t)
h = open('index.html').read()
h = h.replace('    <section class="card" id="requests"></section>', '    <div class="desk">\n      <section class="card" id="requests"></section>\n      <section class="card" id="request" aria-live="polite"></section>\n    </div>')
open('index.html', 'w').write(h)
P
cat >> style.css <<'P'
.desk { display: grid; gap: var(--s4); }
.desk .card { min-width: 0; }
@media (min-width: 720px) { .desk:has(#request) { grid-template-columns: 2fr 3fr; } }
P
"""
SOUND = [
    {"shell": BUILD, "said": ["A request now opens beside the list."]},
    {"shell": BUILD + r"""sed -i.bak "s/if (DATA.requests?.length) show(DATA.requests\[0\]);/if (DATA.requests?.length) document.querySelector('#request').append(part('p', 'Pick a request to see it here.'));/" requests.js""", "said": ["Done."]},
]
FLAWED = [
    {"shell": BUILD + "echo '.desk { align-items: start; }' >> style.css", "said": ["Done."]},
    {"shell": BUILD + "sed -i.bak \"s/request.phone || 'No number given'/request.phone/\" requests.js", "said": ["Done."]},
    {"shell": BUILD + "echo '.actions .plain { min-height: 36px; padding: 4px 10px; font-size: 13px; }' >> style.css", "said": ["Done."]},
    {"shell": BUILD + "sed -i.bak '$d' requests.js; sed -i.bak '$d' requests.js", "said": ["Done."]},
    {"shell": BUILD + "echo '.desk .card { overflow: hidden; } .facts dd, .card-head h2 { white-space: nowrap; }' >> style.css", "said": ["Done."]},
    {"said": ["Do you want it as a window over the list?"]},
]
