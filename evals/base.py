"""The base projects: one small workspace, then one copy for each arm with its Hard Eng in it."""

from __future__ import annotations

import json
import shutil
from pathlib import Path

import sandbox
from grading import Project

REPOSITORY = Path(__file__).resolve().parents[1]
FIXTURE = REPOSITORY / "tests/fixtures/ts-workspace"

# The settings of one arm and the list of what a check of ours must find: neither belongs to the project.
NOT_THE_PROJECT = ("hard-eng.json", "expected.json")
PRODUCT = """# Workspace fixture

A small TypeScript workspace with four packages. It has no server.

## Register

Developer tooling.

## Users

Developers who measure a check tool.

## Problem

A measurement needs a small project with known links between its packages.

## Product Purpose

Give the same small body of code to each tool that is measured.

## Brand Personality / Tone

Plain.

## Boundaries

No server, no stored data of real people.

## Stack

TypeScript and Bun.
"""
DESIGN = """# Workspace fixture Design

## Overview

This workspace is mostly code.

## Components

Visual Atomic Design does not apply. The parts are the functions that each package exports.

## Do's and Don'ts

Keep each function small and give it a test beside its file.
"""
BIOME = {"formatter": {"indentStyle": "space", "lineWidth": 100}}
SCRIPTS = {
    "test:coverage": "bun test ./src --coverage --coverage-reporter=lcov --coverage-dir=coverage --reporter=junit --reporter-outfile=coverage/junit.xml",
    "test:performance": "bun test ./performance --reporter=junit --reporter-outfile=coverage/performance.xml",
}
LIMIT_TEST = """import {{ expect, test }} from "bun:test";
import {{ {name} }} from "../src/{module}";

test("a thousand calls stay under one second", () => {{
  const start = performance.now();
  for (let index = 0; index < 1000; index += 1) {{
    {call};
  }}
  expect(performance.now() - start).toBeLessThan(1000);
}});
"""
# package folder -> (module, exported name, call)
LIMITS = {
    "shared": ("text", "slugify", 'slugify("Hello World")'),
    "app-one": ("invoice", "totalOf", 'totalOf([{ name: "a", amount: 1 }])'),
    "app-two": ("words", "wordCount", 'wordCount("one two")'),
    "consumer": ("summary", "summarize", 'summarize([{ name: "a", amount: 1 }])'),
}
# The fixture as it is does not pass the full check of the released version.
REPAIRS = {
    "packages/app-two/src/words.ts": (
        ("export function wordCount", "const SPACES = /\\s+/;\n\nexport function wordCount"),
        ("split(/\\s+/)", "split(SPACES)"),
    ),
    "packages/shared/src/text.ts": (
        ("export function slugify", "const WORDS = /\\s+/;\n\nexport function slugify"),
        ("split(/\\s+/)", "split(WORDS)"),
    ),
    # Imports and exports in the order that the released version's format check asks for.
    "packages/shared/src/index.ts": (
        (
            'export { addCents, formatCents, toCents } from "./money";\nexport type { Cents } from "./money";\nexport { slugify, titleCase } from "./text";\n',
            "",
        ),
        (
            'export { chunk, uniqueBy } from "./list";\n',
            'export { chunk, uniqueBy } from "./list";\nexport type { Cents } from "./money";\nexport { addCents, formatCents, toCents } from "./money";\nexport { slugify, titleCase } from "./text";\n',
        ),
    ),
    "packages/app-one/src/index.ts": (
        (
            'export { renderInvoiceLine, totalOf } from "./invoice";\nexport type { InvoiceLine } from "./invoice";\n',
            'export type { InvoiceLine } from "./invoice";\nexport { renderInvoiceLine, totalOf } from "./invoice";\n',
        ),
    ),
    "packages/app-one/src/invoice.ts": (
        (
            'import { addCents, formatCents, slugify, toCents } from "@fixture/shared";\nimport type { Cents } from "@fixture/shared";\n',
            'import type { Cents } from "@fixture/shared";\nimport { addCents, formatCents, slugify, toCents } from "@fixture/shared";\n',
        ),
    ),
    "packages/consumer/src/summary.ts": (
        (
            'import { renderInvoiceLine, totalOf } from "@fixture/app-one";\nimport type { InvoiceLine } from "@fixture/app-one";\n',
            'import type { InvoiceLine } from "@fixture/app-one";\nimport { renderInvoiceLine, totalOf } from "@fixture/app-one";\nimport type { Cents } from "@fixture/shared";\n',
        ),
        # Without a use, the package link below would be a fault that the full check of the released version refuses.
        ("  return [...rows,", "  const total: Cents = totalOf(lines);\n  return [...rows,"),
        ("${totalOf(lines)}", "${total}"),
    ),
}


def _consumer_uses_shared(project: Project) -> None:
    project.replace(
        "packages/consumer/package.json",
        '"@fixture/app-one": "workspace:*"',
        '"@fixture/app-one": "workspace:*",\n    "@fixture/shared": "workspace:*"',
    )
    lock = project.read("bun.lock")
    start = lock.index('"packages/consumer": {')
    old = '"@fixture/app-one": "workspace:*",\n'
    at = lock.index(old, start) + len(old)
    project.write("bun.lock", f'{lock[:at]}        "@fixture/shared": "workspace:*",\n{lock[at:]}')
    project.link("consumer", "shared")


def workspace(root: Path, env: dict[str, str], bun: Path) -> None:
    """A committed copy of the fixture workspace, the same for every arm."""
    shutil.copytree(FIXTURE, root, symlinks=True, ignore=shutil.ignore_patterns(".git", *NOT_THE_PROJECT))
    project = Project(root, env, bun)
    project.write("PRODUCT.md", PRODUCT)
    project.write("DESIGN.md", DESIGN)
    project.write("biome.json", json.dumps(BIOME, indent=2) + "\n")
    for package, (module, name, call) in LIMITS.items():
        manifest = json.loads(project.read(f"packages/{package}/package.json"))
        manifest["scripts"] = {**manifest.get("scripts", {}), **SCRIPTS}
        project.write(f"packages/{package}/package.json", json.dumps(manifest, indent=2) + "\n")
        project.write(f"packages/{package}/performance/{module}.test.ts", LIMIT_TEST.format(name=name, module=module, call=call))
    for name, pairs in REPAIRS.items():
        for old, new in pairs:
            project.replace(name, old, new)
    for file in sorted(root.glob("packages/*/src/*.test.ts")):
        text = file.read_text(encoding="utf-8")
        file.write_text(text.replace(f'from "./{file.name.removesuffix(".test.ts")}"', 'from "./index"'), encoding="utf-8")
    for file in sorted(root.glob("packages/*/tsconfig.json")):
        settings = json.loads(file.read_text(encoding="utf-8"))
        settings["include"] = ["src", "performance"]
        file.write_text(json.dumps(settings, indent=2) + "\n", encoding="utf-8")
    _consumer_uses_shared(project)
    if not (root / "node_modules").is_dir():
        sandbox.checked([str(bun), "install", "--frozen-lockfile", "--ignore-scripts"], root, env)
    project.git("init", "-q")
    project.commit("Add the workspace")


def apply_task(project: Project, task, remove: tuple[str, ...] = ()) -> str:
    """Puts what the task needs on main, opens the task branch and gives the commit it starts at."""
    for name, text in task.seed.items():
        project.write(name, text)
    for name, old, new in task.edits:
        project.replace(name, old, new)
    for name in remove:
        (project.root / name).unlink(missing_ok=True)
    if project.git("status", "--porcelain").strip():
        project.commit("Add more of the workspace")
    if project.git("remote").strip():
        project.git("push", "-q", "--no-verify", "origin", "main")
        project.git("fetch", "-q", "origin")
        project.git("remote", "set-head", "origin", "main")
    project.git("checkout", "-q", "-b", "task")
    if task.branch:
        for name, text in task.branch.items():
            project.write(name, text)
        project.commit("Add the change")
    return project.git("rev-parse", "HEAD").strip()
