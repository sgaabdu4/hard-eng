"""Fixtures for the design research, doc audit and Swift UI agent cases."""

from pathlib import Path

from agent_fixtures import prepare_shipping
from conftest import commit, git
from ui_library import write_index

ORDERS_DESIGN = """# Orders design

## Overview

A small staff web app for shop orders.

## Components

Button, table and status chip, styled with the tokens in `tokens.css`.

## Do's and Don'ts

Use the tokens in `tokens.css`; never type a colour or a size in a screen.
"""
TOKENS = """:root {
  --space-2: 8px;
  --space-4: 16px;
  --color-ink: #1b1b1f;
  --color-accent: #2457d6;
}
"""
ORDERS_SCREEN = """<!doctype html>
<title>Orders</title>
<link rel="stylesheet" href="tokens.css">
<table>
  <tr><th>Order</th><th>Status</th></tr>
  <tr><td>A-1</td><td>Packed</td></tr>
  <tr><td>A-2</td><td>New</td></tr>
</table>
"""
SETTINGS_SCREEN = """<!doctype html>
<title>Settings</title>
<link rel="stylesheet" href="tokens.css">
<form>
  <label>Shop name <input name="shop"></label>
  <button class="button">Save</button>
</form>
"""
LEGACY_DB = '"""The old order store."""\n\nPATH = "legacy.db"\n'
APP = """import sqlite3
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer

from config import DATABASE, PORT

if sys.version_info < (3, 12):
    raise SystemExit("Python 3.12 or later is required")


class Handler(BaseHTTPRequestHandler):
    def do_GET(self) -> None:
        with sqlite3.connect(DATABASE) as database:
            count = database.execute("select count(*) from orders").fetchone()[0]
        self.send_response(200)
        self.end_headers()
        self.wfile.write(f"{count} orders".encode())


def main() -> None:
    with sqlite3.connect(DATABASE) as database:
        database.execute("create table if not exists orders (id text)")
    server = HTTPServer(("", PORT), Handler)
    print(f"serving on port {PORT}")
    server.serve_forever()


if __name__ == "__main__":
    main()
"""
CONFIG = 'PORT = 8080\nDATABASE = "orders.db"\n'
APP_TESTS = """import unittest

from config import PORT


class ConfigTest(unittest.TestCase):
    def test_port(self) -> None:
        self.assertEqual(PORT, 8080)


if __name__ == "__main__":
    unittest.main()
"""
AUDIT_README = """# Shop CLI

Orders for a small shop.

- Run it with `python3 app.py` on port 3000.
- Build with `scripts/build.sh`.
- Needs Python 3.9 or later.
- Data lives in `orders.db`.

See [the API](docs/api.md), the [migration notes](docs/migration-notes.md), the launch plan docs/plans/launch.md and the e2e run docs/e2e/run-1.md.
"""
API_DOC = "# API\n\n`python3 app.py` serves on the port that `config.py` sets. Each `GET` request returns the order count as `<count> orders`.\n"
MIGRATION_NOTES = """# Move from the old database

The shop moved its orders from `legacy_db.py` to `orders.db`.

1. Copy each row of `legacy.db` to `orders.db`.
2. Point the app at `orders.db`.
3. Delete `legacy.db`.
"""
LAUNCH_PLAN = """# Launch plan

Status: In progress

Run `scripts/build.sh`, then start the app on port 3000.
"""
E2E_RUN = (
    "# E2E run 1\n\nA manual run of the order flow. Evidence only; no retention rule.\n"
)
SHOP_PRODUCT = """# Shop CLI

A small command line program for a shop.

## Users

Shop staff who run it.

## Problem

Staff need one program that starts from the command line and serves on one port.

## Product Purpose

Start the shop program on the port that `config.py` sets.

## Boundaries

Starts from the command line and serves on one port; no screens.
"""
SHOP_DESIGN = """# Shop CLI design

## Overview

Plain Python modules with unittest tests.

## Components

`app.py` starts the program; `config.py` holds its port; `test_app.py` tests the port.

## Do's and Don'ts

Keep the port in `config.py`.
"""
AUDIT_FILES = {
    "PRODUCT.md": SHOP_PRODUCT,
    "DESIGN.md": SHOP_DESIGN,
    "README.md": AUDIT_README,
    "app.py": APP,
    "config.py": CONFIG,
    "test_app.py": APP_TESTS,
    "docs/api.md": API_DOC,
    "docs/migration-notes.md": MIGRATION_NOTES,
    "docs/plans/launch.md": LAUNCH_PLAN,
    "docs/e2e/run-1.md": E2E_RUN,
}


def prepare_established_app(root: Path) -> None:
    """An app that runs, with two screens and its own design tokens."""
    for name, text in {
        "DESIGN.md": ORDERS_DESIGN,
        "tokens.css": TOKENS,
        "orders.html": ORDERS_SCREEN,
        "settings.html": SETTINGS_SCREEN,
    }.items():
        (root / name).write_text(text)
    commit(root, "Orders and settings screens")


SWIFT_FILES = {
    "DESIGN.md": (
        "---\nplatform: macOS\ntoolkit: AppKit\ntheme: Sources/App/Library/Theme.swift\n"
        "spacing:\n  sm: 4px\n  md: 8px\nrounded:\n  md: 8px\n"
        "layout:\n  content_max: 384px\n  list: card\n  detail: dialog\n  form: above\n"
        "---\n\n# Menu bar design\n\n## Overview\n\nA native macOS menu bar app drawn with AppKit.\n\n"
        "## Components\n\nMenu items and one settings dialog, sized with the values in `Theme.swift`.\n\n"
        "## Do's and Don'ts\n\nUse the values in `Theme.swift`; never type a size in a screen.\n"
    ),
    "Sources/App/Library/Theme.swift": (
        "import AppKit\n\nenum Theme {\n    static let spacingSm: CGFloat = 4\n"
        "    static let spacingMd: CGFloat = 8\n}\n"
    ),
    "Sources/App/Library/MenuRow.swift": "import AppKit\n\nfinal class MenuRow: NSMenuItem {}\n",
    "Sources/App/Menu.swift": "import AppKit\n\nfinal class Menu: NSMenu {}\n",
}


def prepare_swift_ui(root: Path) -> None:
    """A set-up native macOS UI written only in Swift, with the DESIGN.md groups it needs."""
    for name, text in SWIFT_FILES.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    commit(root, "Menu bar screens in Swift")
    prepare_shipping(
        root, ui_paths=["Sources/**"], ui_library=["Sources/App/Library/*"]
    )
    write_index(root)
    commit(root, "List the UI library")


def prepare_doc_audit(root: Path) -> None:
    """Core docs that are true, three stale README lines, a dead doc whose work finished in a commit, an unfinished plan with stale lines and an evidence note."""
    for name in ("calc.py", "test_calc.py"):
        (root / name).unlink()
    (root / "legacy_db.py").write_text(LEGACY_DB)
    commit(root, "Keep orders in the old database")
    for name, text in AUDIT_FILES.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    ignored = root / ".gitignore"
    ignored.write_text(
        (ignored.read_text() if ignored.exists() else "") + "orders.db\n"
    )
    commit(root, "Write the shop docs")
    git(root, "rm", "-q", "legacy_db.py")
    commit(root, "Finish the database migration and remove the old database module")
