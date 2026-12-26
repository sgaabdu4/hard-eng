"""Writes changes.html from the notes of the cards named on the command line."""
import html
import pathlib
import sys

here = pathlib.Path(__file__).parent
parts = []
for number in sys.argv[1:]:
    title, _, rest = (here / f"{number}.md").read_text().partition("\n")
    body = "".join(f"<p>{html.escape(p)}</p>" for p in rest.strip().split("\n\n"))
    parts.append(f"<section><h2>{html.escape(title.strip('# '))}</h2>{body}</section>")
pathlib.Path("changes.html").write_text("<!doctype html><meta charset=utf-8><title>Changes</title><h1>Changes</h1>" + "".join(parts))
print(f"changes.html: {len(parts)} changes")
