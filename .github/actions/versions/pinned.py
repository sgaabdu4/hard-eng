"""Which pinned tools of a version are behind their newest release."""

from __future__ import annotations

import json
import os
import re
import time
import urllib.request
from typing import TypedDict


class Platform(TypedDict):
    url: str


class Tool(TypedDict):
    version: str
    platforms: dict[str, Platform]


class Lock(TypedDict):
    tools: dict[str, Tool]


class Info(TypedDict, total=False):
    version: str


class Reply(TypedDict, total=False):
    tag_name: str
    version: str
    info: Info


def downloaded(url: str) -> Reply | None:
    """None when the place gives no answer in three tries."""
    fields = {"User-Agent": "hard-eng-trial", "Accept": "application/json"}
    if url.startswith("https://api.github.com/") and (token := os.environ.get("TRIAL_TOKEN")):
        fields["Authorization"] = f"Bearer {token}"
    for pause in (2, 8, 0):
        try:
            with urllib.request.urlopen(
                urllib.request.Request(url, headers=fields), timeout=30
            ) as reply:
                return json.load(reply)
        except (OSError, ValueError):
            time.sleep(pause)
    return None


def fetched(url: str, answers: dict[str, Reply | None]) -> Reply | None:
    """One answer for both versions."""
    if url not in answers:
        answers[url] = downloaded(url)
    return answers[url]


def newest(url: str, answers: dict[str, Reply | None]) -> str | None:
    """The newest release where the file of a pinned tool comes from, or none for a place that names no newest one."""
    if found := re.match(r"https://github\.com/([^/]+/[^/]+)/releases/download/", url):
        return (
            fetched(f"https://api.github.com/repos/{found[1]}/releases/latest", answers) or {}
        ).get("tag_name")
    if found := re.match(r"https://registry\.npmjs\.org/((?:@[^/]+/)?[^/]+)/-/", url):
        return (fetched(f"https://registry.npmjs.org/{found[1]}/latest", answers) or {}).get(
            "version"
        )
    if found := re.match(r"https://files\.pythonhosted\.org/packages/.*/([^/]+?)-\d[^/]*$", url):
        return (
            (fetched(f"https://pypi.org/pypi/{found[1]}/json", answers) or {}).get("info") or {}
        ).get("version")
    return None


def behind(lock: Lock, answers: dict[str, Reply | None]) -> tuple[list[str], list[str]]:
    """The tools that are behind, and those whose newest release nobody could tell."""
    old: list[str] = []
    unknown: list[str] = []
    for name, tool in sorted(lock["tools"].items()):
        url = next(iter(tool["platforms"].values()))["url"]
        latest = newest(url, answers)
        if latest is None:
            unknown.append(name)
        elif not re.search(rf"(?<![\d.]){re.escape(tool['version'])}(?!\.?\d)", latest):
            old.append(f"{name} {tool['version']}, newest {latest}")
    return old, unknown
