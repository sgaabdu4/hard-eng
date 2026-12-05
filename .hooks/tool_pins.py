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
from tool_setup import PACKAGES, RELEASE_AGE_SECONDS, TOOL_HOLDS, TOOL_VERSIONS

GITHUB_TOOLS = {"uv": "astral-sh/uv", "deno": "denoland/deno", "bun": "oven-sh/bun"}
NPM_TOOLS = {"mise": "@jdxcode/mise"}
RELEASE_TAG = re.compile(r"(?:bun-)?v?(\d+(?:\.\d+)+)")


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


def newest_release(tool: str, fetch: Fetch, now: datetime) -> str | None:
    kind, name = source(tool)
    cutoff = now - timedelta(seconds=RELEASE_AGE_SECONDS)
    if kind == "pypi":
        return pypi_eligible(name, fetch, cutoff, None)
    if kind == "npm":
        return npm_newest(name, fetch, cutoff)
    return github_newest(name, fetch, cutoff)


def pin_check(fetch: Fetch, now: datetime, holds: list[JsonObject]) -> int:
    validate_holds(holds, now.date())
    tools = sorted(TOOL_VERSIONS)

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
        elif target and newer(target, TOOL_VERSIONS[tool]):
            row = (tool, TOOL_VERSIONS[tool], target)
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
            "Move each pin in TOOL_VERSIONS in .hooks/tool_setup.py in a PR whose tests pass, "
            "or add a dated hold to TOOL_HOLDS that names the reason."
        )
        return 1
    print(
        f"No pinned tool trails its newest stable release without a hold ({len(tools)} checked)"
    )
    return 0


def tool_pins_command() -> int:
    return pin_check(fetch_json, datetime.now(UTC), TOOL_HOLDS)
