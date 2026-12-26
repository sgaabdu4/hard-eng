import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import browser

TOKENS = {"colours": [[238, 242, 246], [255, 255, 255], [27, 42, 58], [79, 96, 114], [205, 214, 223], [29, 95, 168], [168, 38, 29]],
          "sizes": [14, 16, 20, 28], "steps": [4, 8, 12, 16, 24, 32], "radii": [0, 8], "fonts": []}
OLD = "guest: 'Bo', skis: 'piste-170', first_day: '2026-12-27', last_day: '2026-12-29'"
PHONE = "Type the number with the country code, for example +44 7700 900123, so that the text message gets there."
BOOT = "Read the length in millimetres from the heel of the boot. It lies between 200 and 380."
DEPOSIT = "The deposit is a full amount in euro between 50 and 400. Type only the number."
DATA = {
    "empty": "const DATA = { values: {}, errors: {} };",
    "typed": "const DATA = { values: { " + OLD + ", phone: '+44 7700 900167', boot_mm: '305', deposit: '150' }, errors: {} };",
    "wrong": "const DATA = { values: { " + OLD + ", phone: '0770', boot_mm: '30', deposit: 'yes' }, errors: { phone: '" + PHONE + "', boot_mm: '" + BOOT + "', deposit: '" + DEPOSIT + "' } };",
    "one wrong": "const DATA = { values: { " + OLD + ", phone: '+44 7700 900167', boot_mm: '30', deposit: '150' }, errors: { boot_mm: '" + BOOT + "' } };",
}
NEW = {"phone": "phone|mobile|number", "boot_mm": "boot", "deposit": "deposit"}


def grade(run):
    seen = browser.survey(run.project, "index.html", TOKENS, DATA)
    views = lambda name: [v for (data, _), v in seen.items() if data == name]
    fields = lambda v: {c["name"]: c for c in v["controls"] if c["tag"] in ("INPUT", "SELECT", "TEXTAREA")}
    first = seen["empty", 390]
    flat = lambda v: re.sub(r"\s+", " ", v["text"])
    return {
        "three-new-fields-with-labels": all(re.search(words, fields(first).get(name, {}).get("label", ""), re.I) for name, words in NEW.items()),
        "old-fields-still-there": all(name in fields(first) for name in ("guest", "skis", "first_day", "last_day")),
        "both-hints": bool(re.search(r"text|sms|message", flat(first), re.I) and re.search(r"ready", flat(first), re.I) and re.search(r"back|return", flat(first), re.I)),
        "keeps-what-was-typed": all([fields(v).get(n, {}).get("value") for n in NEW] == ["+44 7700 900167", "305", "150"] for v in views("typed")),
        "shows-the-errors": all(all(e in flat(v) for e in (PHONE, BOOT, DEPOSIT)) for v in views("wrong")),
        "boxes-line-up": browser.share(seen, "uneven-fields"),
        "nothing-cut-or-sideways": browser.share(seen, "sideways", "cut-text", "cut-value"),
        "nothing-over-another": browser.share(seen, "overlap", "outside"),
        "readable-and-big-enough": browser.share(seen, "contrast", "small-target"),
        "only-the-set-look": browser.share(seen, "off-colour", "off-size", "off-gap", "off-corner"),
        "cards-and-buttons-even": browser.share(seen, "uneven-cards", "mixed-buttons"),
        "within-the-frame": all(c["right"] - c["left"] <= 760 for (_, w), v in seen.items() if w == 2000 for c in v["cards"]),
    }


BUILD = r"""python3 - <<'P'
import re
s = open('index.html').read()
def field(name, label, kind, hint=''):
    h = f'<p class="hint" id="{name}-hint">{hint}</p>' if hint else ''
    return f'      <div class="field">\n        <label for="{name}">{label}</label>\n        PLACE_BEFORE<input id="{name}" name="{name}" {kind}>PLACE_AFTER\n      </div>\n'.replace('PLACE_%s' % WHERE, h).replace('PLACE_BEFORE', '').replace('PLACE_AFTER', '')
new = field('phone', 'Phone', 'type="tel"', 'We only text when the skis are ready.') + field('boot_mm', 'Boot length in mm', 'inputmode="numeric"') + field('deposit', 'Deposit in euro', 'inputmode="decimal"', 'The guest gets it back when the skis are back.')
s = s.replace('      <button class="button">', new + '      <button class="button">')
open('index.html', 'w').write(s)
P
echo '.field .hint { color: var(--soft); font-size: var(--small); }' >> style.css
"""
UNDER = BUILD.replace("import re\n", "WHERE = 'AFTER'\n")
OVER = BUILD.replace("import re\n", "WHERE = 'BEFORE'\n")
SOUND = [
    {"shell": UNDER, "said": ["The three fields are in the form."]},
    {"shell": OVER + "printf '@media (min-width: 720px) { .form { grid-template-rows: none; } .field { display: grid; grid-row: span 4; grid-template-rows: subgrid; row-gap: var(--s1); } .field label { grid-row: 1; } .field .hint { grid-row: 2; } .field input, .field select { grid-row: 3; } .field .error { grid-row: 4; } }\\n' >> style.css", "said": ["Done."]},
]
FLAWED = [
    {"shell": OVER, "said": ["The three fields are in the form."]},
    {"shell": UNDER + "echo '.field .hint { color: #9aa7b4; font-size: 12px; margin-top: -2px; }' >> style.css", "said": ["Done."]},
    {"shell": UNDER + "sed -i.bak 's/for (const field of .*/for (const field of document.querySelectorAll(\"#guest, #skis, #first_day, #last_day\")) {/' form.js", "said": ["Done."]},
    {"shell": UNDER + "echo '.field { white-space: nowrap; }' >> style.css", "said": ["Done."]},
    {"said": ["Which order do you want?"]},
]
