import html
import json

makers = json.load(open("makers.json"))
top = """<!doctype html>
<meta charset="utf-8">
<title>Barn open day</title>
<style>
@page { size: A5; margin: 12mm }
body { font: 11pt/1.4 Georgia, serif }
h1 { font-size: 22pt; margin: 0 }
section { break-inside: avoid; margin-top: 7mm }
h2 { font-size: 13pt; margin: 0 }
.where { color: #666; margin: 0 }
</style>
<h1>Barn open day</h1>
<p>Saturday 19 December, 10 to 4. Tea in the yard. Toilets by the gate.</p>
"""


def words(value):
    if isinstance(value, list):
        return "<ul>" + "".join(f"<li>{html.escape(v)}</li>" for v in value) + "</ul>"
    return f"<p>{html.escape(value)}</p>"


parts = [f"""<section>
<h2>{html.escape(m['name'])}</h2>
<p class="where">{html.escape(m['craft'])}, {html.escape(m['room'])}</p>
{words(m['words'])}
</section>
""" for m in makers]
open("programme.html", "w").write(top + "".join(parts))
print(f"programme.html: {len(makers)} makers")
