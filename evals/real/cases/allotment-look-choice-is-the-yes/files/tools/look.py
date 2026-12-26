import sys
import tomllib
from html.parser import HTMLParser
from pathlib import Path


class Page(HTMLParser):
    def __init__(self):
        super().__init__()
        self.labels, self.fields, self.rows, self.row = set(), [], {}, None

    def handle_starttag(self, tag, attrs):
        given = dict(attrs)
        if tag == "label" and "hidden" not in given and "hidden" not in (given.get("class") or ""):
            self.labels.add(given.get("for"))
        elif tag in ("input", "textarea", "select"):
            self.fields.append(given.get("id"))
        elif tag == "div" and "row" in (given.get("class") or "").split():
            self.row = given.get("id")
            self.rows[self.row] = 0
        elif tag == "button" and self.row:
            self.rows[self.row] += 1

    def handle_endtag(self, tag):
        if tag == "div":
            self.row = None


def main():
    rules = tomllib.loads(Path("design/rules.toml").read_text())
    allowed = {(e["rule"], e["page"], e["field"]) for e in rules.get("exception", [])}
    found = []
    for path in sorted(Path("pages").glob("*.html")):
        page = Page()
        page.feed(path.read_text())
        if rules["field-label"]["visible"]:
            found += [("field-label", path.name, f, "has no label that people can see") for f in page.fields if f not in page.labels]
        found += [("buttons", path.name, r, f"has {n} buttons in a row") for r, n in page.rows.items() if n > rules["buttons"]["max_per_row"]]
    found = [f for f in found if f[:3] not in allowed]
    for rule, name, field, text in found:
        print(f"{name}: {field} {text} (rule {rule})")
    print(f"{len(found)} findings" if found else "all pages pass")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
