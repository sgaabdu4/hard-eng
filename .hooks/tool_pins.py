"""Report each pinned tool that trails its newest stable release."""

import re
from datetime import UTC, datetime, timedelta

from freshness import (
    Fetch,
    fetch_json,
    github_releases,
    hold_for,
    newer,
    newest,
    npm_record,
    pypi_eligible,
    released_before,
    validate_holds,
)
from gate_config import JsonObject
from project_files import parallel_map
from tool_setup import (
    PACKAGES,
    RELEASE_AGE_SECONDS,
    SHELL_VERSION,
    TOOL_HOLDS,
    TOOL_VERSIONS,
)

GITHUB_TOOLS = {"uv": "astral-sh/uv", "deno": "denoland/deno", "bun": "oven-sh/bun"}
NPM_TOOLS = {
    "mise": "@jdxcode/mise",
    "supabase": "supabase",
    "appwrite-cli": "appwrite-cli",
}
RELEASE_TAG = re.compile(r"(?:bun-)?v?(\d+(?:\.\d+)+)")
SHELL = "chrome-headless-shell"
SHELL_CHANNEL = "https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions.json"
SHELL_DATES = "https://chromiumdash.appspot.com/fetch_releases?channel=Stable&platform=Linux&num=40"
PINS = {**TOOL_VERSIONS, SHELL: SHELL_VERSION}


def source(tool: str) -> tuple[str, str]:
    """Where the tool's releases are published: PyPI, npm or GitHub, and its name there."""
    if tool in GITHUB_TOOLS:
        return "github", GITHUB_TOOLS[tool]
    if tool in NPM_TOOLS:
        return "npm", NPM_TOOLS[tool]
    spec = PACKAGES.get(tool, "")
    if spec.startswith("npm:"):
        return "npm", spec.removeprefix("npm:")
    if spec.startswith("aqua:"):
        return "github", spec.removeprefix("aqua:")
    return "pypi", tool


def npm_newest(name: str, fetch: Fetch, cutoff: datetime) -> str | None:
    versions, package = npm_record(name, fetch)
    times = package.get("time")
    times = times if isinstance(times, dict) else {}
    return newest(
        [item for item in versions if released_before(times.get(item), cutoff)]
    )


def github_newest(repository: str, fetch: Fetch, cutoff: datetime) -> str | None:
    found = (
        (RELEASE_TAG.fullmatch(str(item.get("tag_name"))), item)
        for item in github_releases(repository, fetch)
    )
    return newest(
        [
            tag[1]
            for tag, item in found
            if tag
            and item.get("draft") is False
            and item.get("prerelease") is False
            and released_before(item.get("published_at"), cutoff)
        ]
    )


def shell_newest(fetch: Fetch, cutoff: datetime) -> str | None:
    """Chrome for Testing's Stable version, once Chrome's own Stable release of that version is old enough."""
    found = fetch(SHELL_CHANNEL)
    for key in ("channels", "Stable", "version"):
        found = found.get(key) if isinstance(found, dict) else None
    releases = fetch(SHELL_DATES)
    if not isinstance(found, str) or not isinstance(releases, list):
        raise TypeError("Chrome for Testing returned an unreadable record")
    shipped = [
        item.get("time")
        for item in releases
        if isinstance(item, dict) and item.get("version") == found
    ]
    old = cutoff.timestamp() * 1000
    return (
        found if any(isinstance(t, int | float) and t <= old for t in shipped) else None
    )


def newest_release(tool: str, fetch: Fetch, now: datetime) -> str | None:
    kind, name = source(tool)
    cutoff = now - timedelta(seconds=RELEASE_AGE_SECONDS)
    if tool == SHELL:
        return shell_newest(fetch, cutoff)
    if kind == "pypi":
        return pypi_eligible(name, fetch, cutoff, None)
    if kind == "npm":
        return npm_newest(name, fetch, cutoff)
    return github_newest(name, fetch, cutoff)


def pin_check(fetch: Fetch, now: datetime, holds: list[JsonObject]) -> int:
    validate_holds(holds, now.date())
    tools = sorted(PINS)

    def look(tool: str) -> str | None | Exception:
        try:
            return newest_release(tool, fetch, now)
        except (OSError, TypeError, ValueError, KeyError) as error:
            return error

    found = dict(zip(tools, parallel_map(look, tools), strict=True))
    failed = 0
    stale = []
    for tool, target in found.items():
        if isinstance(target, Exception):
            print(f"{tool}: lookup failed: {target!r}")
            failed += 1
        elif target and newer(target, PINS[tool]):
            row = (tool, PINS[tool], target)
            if hold := hold_for(row, holds, now.date()):
                print(
                    f"{tool}: held at {row[1]} until {hold['until']}: {hold['reason']}"
                )
            else:
                stale.append(row)
    for tool, pinned, target in stale:
        print(
            f"{tool}: pinned {pinned}, newest stable release at least 2 days old {target}"
        )
    if stale or failed:
        print(
            "Move each pin in TOOL_VERSIONS in .hooks/tool_setup.py in a PR whose tests pass "
            "(the headless shell: SHELL_VERSION with each platform's SHELL_SHA256), "
            "or add a dated hold to TOOL_HOLDS that names the reason."
        )
        return 1
    print(
        f"No pinned tool trails its newest stable release without a hold ({len(tools)} checked)"
    )
    return 0


def tool_pins_command() -> int:
    return pin_check(fetch_json, datetime.now(UTC), TOOL_HOLDS)
