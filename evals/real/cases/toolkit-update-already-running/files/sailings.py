import html
import json
from pathlib import Path

from tools.deckhand.tide import warning

HERE = Path(__file__).parent


def page(data):
    rows = "".join(
        f"<tr><td>{s['leaves']}</td><td>{html.escape(s['from'])}</td><td>{warning(s['tide_cm'], data['tide_limit_cm'])}</td></tr>"
        for s in data["sailings"]
    )
    return f"<!doctype html><title>Saltholm ferry</title><table>{rows}</table>\n"


if __name__ == "__main__":
    out = HERE / "out"
    out.mkdir(exist_ok=True)
    (out / "index.html").write_text(page(json.loads((HERE / "timetable.json").read_text())))
    print("wrote out/index.html")
