"""Write a generated web project and run the whole-project scan on it: `uv run python tests/scan_project.py`."""

import argparse
import hashlib
import json
import random
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

HOOKS = Path(__file__).resolve().parents[1] / ".hooks"
WORDS = [
    "account",
    "order",
    "invoice",
    "panel",
    "ticket",
    "report",
    "booking",
    "member",
    "folder",
    "signal",
]
CLASSES = [
    "flex",
    "gap-4",
    "p-4",
    "mt-2",
    "text-sm",
    "bg-red-500",
    "rounded-lg",
    "w-full",
    "card",
    "stack",
]
JOURNEY = 'import { expect, test } from "@playwright/test";\n\n'
GATES: dict[str, dict[str, object]] = {
    "shipping": {
        "base": "main",
        "checks": ["hard-eng"],
        "ui_paths": ["src/screens/**", "src/ui/**"],
        "ui_library": ["src/ui/**"],
        "environments": ["local", "staging"],
        "ci_seconds": 180,
        "pre_push_seconds": 180,
        "delivery": [],
    }
}
WORKFLOW = """name: Staging E2E
on: [workflow_dispatch]
env:
  E2E_BASE_URL: https://staging.example.test
jobs:
  staging-e2e:
    runs-on: ubuntu-latest
    steps:
      - run: npx playwright test
"""
SETTINGS = {
    "hard-eng.gates.json": json.dumps(GATES),
    ".github/workflows/e2e.yml": WORKFLOW,
    "package.json": '{"scripts": {"e2e": "playwright test"}}',
    "app/pubspec.yaml": "name: app\ndependencies:\n  flutter:\n    sdk: flutter\n",
    "src/theme/tokens.css": ":root {\n  --ink: #101010;\n  --gap: 8px;\n}\n",
    "src/ui/Card.tsx": "export const Card = () => <div />;\n",
    "playwright.config.ts": 'export default { testDir: "e2e", use: { baseURL: "https://staging.example.test" } };\n',
    "environments/local.json": '{"apiUrl": "http://localhost:8787"}',
    "environments/staging.json": '{"apiUrl": "https://staging.example.test"}',
}


def pick(rng: random.Random, words: list[str], count: int = 1) -> str:
    return " ".join(rng.choice(words) for _ in range(count))


def script_block(rng: random.Random, n: int) -> str:
    word = pick(rng, WORDS)
    return rng.choice(
        [
            f'export function {word}{n}(input: string): string {{\n  // Trim the {word} "name" before use.\n  const clean = input.replace(/["\'`/]+/g, "-").trim();\n  return `${{clean}}/{word}?id=${{encodeURIComponent(clean)}}`;\n}}\n',
            f'export const {word}Labels{n} = {{\n  open: "Open the {word}",\n  closed: \'Closed {word} {n}\', /* shown in the list */\n  link: "https://docs.example.test/{word}/{n}",\n}};\n',
            f'export async function load{word}{n}(client: Client) {{\n  const reply = await client.from("{word}s").select("id, name").eq("id", {n});\n  if (reply.error) throw new Error(`No {word}: ${{reply.error.message}}`);\n  return reply.data.map((row) => ({{ id: row.id, name: row.name ?? "none" }}));\n}}\n',
            f'const limit{n} = Number(process.env.{word.upper()}_LIMIT ?? "{n}");\nexport const within{n} = (count: number) => count / 2 < limit{n};\n'
            if n % 35 == 0
            else f"export const total{n} = (items: number[]) =>\n  items.reduce((sum, item) => sum + item / {n + 1}, 0);\n",
        ]
    )


def screen_block(rng: random.Random, n: int) -> str:
    return raw_screen(rng, n) if n % 40 == 0 else clean_screen(rng, n)


def clean_screen(rng: random.Random, n: int) -> str:
    word = pick(rng, WORDS)
    return f"""export function {word.title()}{n}({{ items, open }}: Props) {{
  const label = open ? "Close the {word}" : `Open ${{items.length}} {word}s`;
  // The list keeps the server's order.
  const rows = items.filter((item) => item.count / {n + 1} > 1 && item.name !== "{word}");
  return (
    <Card title="{word} summary" tone="quiet">
      {{/* The {word} list */}}
      <Stack>
        {{rows.map((item) => (
          <Row key={{item.id}} aria-label="{word}">{{item.label}}</Row>
        ))}}
      </Stack>
      <Link to={{`/{word}/${{items[0].id}}`}}>Your {word} {n}</Link>
      <Button onPress={{() => open('{word}')}}>{{label}}</Button>
    </Card>
  );
}}
"""


def raw_screen(rng: random.Random, n: int) -> str:
    word, classes = pick(rng, WORDS), pick(rng, CLASSES, 4)
    colour = f"#{rng.randrange(0x1000000):06x}" if n % 80 == 0 else "var(--ink)"
    return f"""export function {word.title()}{n}({{ items, open }}: Props) {{
  const tone = open ? "{pick(rng, CLASSES, 2)}" : "";
  return (
    <section className="{classes}" style={{{{ color: "{colour}" }}}}>
      {{/* The {word} list */}}
      <h2 title="{word} summary">Your {word} {n}</h2>
      <ul className={{`stack ${{tone}} {pick(rng, CLASSES)}`}}>
        {{items.map((item) => (
          <li key={{item.id}} aria-label="{word}">{{item.label}}</li>
        ))}}
      </ul>
      <button onClick={{() => open("https://staging.example.test/{word}")}}>Show</button>
    </section>
  );
}}
"""


def unit_block(rng: random.Random, n: int) -> str:
    word = pick(rng, WORDS)
    clock = {0: "Date.now()", 1: f"new Date({n})"}.get(n % 30, f"{n} / 2")
    row = 'page.locator("li").nth(2)' if n % 45 == 0 else f'screen.getByText("{word}")'
    return f"""describe("{word} {n}", () => {{
  it("keeps the {word}'s name", async () => {{
    const row = {row};
    const made = {{ at: {clock}, name: `{word}-${{row}}` }};
    // The name holds one dash.
    expect(made.name.split("-")).toHaveLength(2);
    expect(made.at).toBeTruthy();
  }});
}});
"""


def journey_block(rng: random.Random, n: int) -> str:
    word = pick(rng, WORDS)
    change = f'await auth.updatePassword("{word}", "next");' if n % 20 == 0 else ""
    wait = "await page.waitForTimeout(500);" if n % 25 == 0 else ""
    return f"""test("opens the {word} {n}", async ({{ page }}) => {{
  await page.goto("https://staging.example.test/{word}");
  try {{
    {change}
    await page.getByRole("button", {{ name: /{word}/i }}).click();
    {wait}
    await expect(page.locator("li").first()).toHaveText("{word}");
  }} finally {{
    // Leave the page.
    await page.goto(`/sign-out?from={word}`);
  }}
}});
"""


def python_block(rng: random.Random, n: int) -> str:
    word = pick(rng, WORDS)
    return f'''def {word}_{n}(value: str) -> dict[str, object]:
    """Return the {word} row."""
    # Keep the {word} key first.
    name = f"{word}-{{value!r}}"
    return {{"{word}": name, 'count': {n}, "link": "https://docs.example.test/{word}"}}
'''


def python_test_block(rng: random.Random, n: int) -> str:
    word = pick(rng, WORDS)
    now = "datetime.now()" if n % 30 == 0 else f"datetime(2026, 1, {n % 27 + 1})"
    return f'def test_{word}_{n}() -> None:\n    """The {word} holds."""\n    made = {now}\n    assert {{"{word}": made.year}}["{word}"] > 1  # a year\n'


def dart_block(rng: random.Random, n: int) -> str:
    word = pick(rng, WORDS)
    return f"""/// The {word} card.
class {word.title()}{n} extends StatelessWidget {{
  Widget build(BuildContext context) {{
    final label = '{word} ${{items[{n}]['name']}} left';
    return Text(label, key: const Key("{word}")); // one line
  }}
}}
"""


def dart_test_block(rng: random.Random, n: int) -> str:
    word = pick(rng, WORDS)
    now = "DateTime.now()" if n % 30 == 0 else f"DateTime({2000 + n})"
    return f"""testWidgets('{word} {n} opens', (tester) async {{
  final made = {now}; // the start
  await tester.pumpWidget(App(label: '{word} ${{made.year}}'));
  expect(find.text("{word}"), findsOneWidget);
}});
"""


def style_block(rng: random.Random, n: int) -> str:
    word = pick(rng, WORDS)
    colour = f"#{rng.randrange(0x1000000):06x}" if n % 40 == 0 else "var(--ink)"
    return f'/* The {word} box */\n.{word}-{n} {{\n  color: {colour};\n  padding: var(--gap);\n  background: url("/{word}.svg");\n}}\n'


Kind = tuple[str, str, Callable[[random.Random, int], str], float]
SOURCES: list[Kind] = [
    ("src/screens/{}.tsx", 'import { useState } from "react";\n\n', screen_block, 0.4),
    ("src/lib/{}.ts", 'import type { Client } from "./types";\n\n', script_block, 0.3),
    ("src/screens/{}.css", "", style_block, 0.1),
    ("server/{}.py", '"""Server rows."""\n\n', python_block, 0.1),
    ("app/lib/{}.dart", "import 'package:flutter/material.dart';\n\n", dart_block, 0.1),
]
TESTS: list[Kind] = [
    ("src/lib/{}.test.ts", 'import { it } from "vitest";\n\n', unit_block, 0.5),
    ("e2e/{}.spec.ts", JOURNEY, journey_block, 0.2),
    ("tests/test_{}.py", "from datetime import datetime\n\n", python_test_block, 0.15),
    ("app/test/{}_test.dart", "void main() {\n", dart_test_block, 0.15),
]


def write_project(root: Path, sources: int, tests: int) -> None:
    """The same files for the same counts; no two files hold the same text."""
    rng = random.Random(7)
    files = dict(SETTINGS)
    for kinds, count in ((SOURCES, sources), (TESTS, tests)):
        for path, head, block, share in kinds:
            for number in range(round(count * share)):
                parts = range(number, number + rng.randint(4, 12))
                body = "\n".join(block(rng, part) for part in parts)
                tail = "}\n" if head.endswith("{\n") else ""
                name = path.format(f"{WORDS[number % 10]}_{number}")
                files[name] = f"{head}{body}{tail}"
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    subprocess.run(["git", "init", "-q", "-b", "main"], cwd=root, check=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sources", type=int, default=2000)
    parser.add_argument("--tests", type=int, default=1000)
    parser.add_argument("--root", type=Path, help="scan this folder instead")
    parser.add_argument("--out", type=Path, help="write every finding to this file")
    args = parser.parse_args()
    sys.path.insert(0, str(HOOKS))
    from whole_project import RuleTimes, whole_blocks

    with tempfile.TemporaryDirectory() as folder:
        root = args.root or Path(folder)
        if args.root is None:
            write_project(root, args.sources, args.tests)
        times = RuleTimes()
        found = "\n".join(whole_blocks(root, times=times)) + "\n"
    print(times.line())
    if args.out:
        args.out.write_text(found)
    digest = hashlib.sha256(found.encode()).hexdigest()
    print(f"{found.count(chr(10))} lines, sha256 {digest}")


if __name__ == "__main__":
    main()
