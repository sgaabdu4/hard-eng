"""Every tool Hard Eng starts runs one exact version from one table."""

import hashlib
import json
import re
import subprocess
from collections.abc import Callable
from datetime import UTC, date, datetime, timedelta
from pathlib import Path
from types import ModuleType
from urllib.parse import quote

import browser_engine
import ci_jobs
import freshness
import https_open
import pytest
import tool_pins
import tool_setup
import yaml
from conftest import SOURCE, WORKFLOW_TEMPLATE
from gate_config import Group, JsonObject
from test_apple_jobs import flutter_app, generated, migrate
from test_swift import generated_workflow
from tool_setup import (
    MANAGED_PYTHON_SCANNERS,
    PACKAGES,
    SHELL_SHA256,
    SHELL_VERSION,
    TOOL_HOLDS,
    TOOL_VERSIONS,
)

type Flags = dict[str, bool]
type Releases = dict[str, tuple[float, Flags]]

NOW = datetime(2026, 12, 5, 12, 0, tzinfo=UTC)
PYTHON_TOOLS = sorted(MANAGED_PYTHON_SCANNERS | {"skylos"})
FLOATING = re.compile(r"@latest|--exclude-newer|bun_args|minimum-release-age")
PLAIN: Flags = {}


def stamp(age_days: float) -> str:
    return (NOW - timedelta(days=age_days)).isoformat()


def bumped(version: str) -> str:
    head, _, last = version.rpartition(".")
    return f"{head}.{int(last) + 1}"


RELEASE_PAGES = {"uv": "astral-sh/uv", "deno": "denoland/deno", "bun": "oven-sh/bun"}


def release_source(tool: str) -> tuple[str, str]:
    """Where each table tool publishes its releases, and the URL the check reads."""
    spec = PACKAGES.get(tool, "")
    if tool in RELEASE_PAGES or spec.startswith("aqua:"):
        page = RELEASE_PAGES.get(tool) or spec.removeprefix("aqua:")
        return "github", f"https://api.github.com/repos/{page}/releases?per_page=30"
    if tool in tool_pins.NPM_TOOLS or spec.startswith("npm:"):
        name = tool_pins.NPM_TOOLS.get(tool) or spec.removeprefix("npm:")
        return "npm", f"https://registry.npmjs.org/{quote(name, safe='@')}"
    return "pypi", f"https://pypi.org/pypi/{tool}/json"


def record(tool: str, releases: Releases) -> object:
    """The reply of the tool's release source, in the shape that source really sends."""
    kind = release_source(tool)[0]
    if kind == "pypi":
        return {
            "releases": {
                version: [
                    {
                        "upload_time_iso_8601": stamp(age),
                        "yanked": flags.get("yanked", False),
                    }
                ]
                for version, (age, flags) in releases.items()
            }
        }
    if kind == "npm":
        return {
            "versions": dict.fromkeys(releases, True),
            "time": {version: stamp(age) for version, (age, _) in releases.items()},
        }
    prefix = "bun-v" if tool == "bun" else "v"
    return [
        {
            "tag_name": prefix + version,
            "published_at": stamp(age),
            "draft": flags.get("draft", False),
            "prerelease": flags.get("prerelease", False),
        }
        for version, (age, flags) in releases.items()
    ]


def replies(
    extra: dict[str, Releases] | None = None,
    shell: tuple[str, float | None] = (SHELL_VERSION, 30),
) -> Callable[[str], object]:
    """Every table tool sits on its pin, 30 days old, plus the extra releases named; the shell's Stable channel names its version, shipped that many days ago (None: not in Chrome's release list)."""
    extra = extra or {}
    by_url: dict[str, object] = {
        release_source(tool)[1]: record(
            tool, {TOOL_VERSIONS[tool]: (30, PLAIN), **extra.get(tool, {})}
        )
        for tool in TOOL_VERSIONS
    }
    version, age = shell
    by_url[tool_pins.SHELL_CHANNEL] = {"channels": {"Stable": {"version": version}}}
    by_url[tool_pins.SHELL_DATES] = [
        {"version": "1.0.0.1", "time": 0},
        *(
            [
                {
                    "version": version,
                    "time": (NOW - timedelta(days=age)).timestamp() * 1000,
                }
            ]
            if age is not None
            else []
        ),
    ]

    def fetch(url: str) -> object:
        return by_url[url]

    return fetch


def test_the_table_names_every_started_tool() -> None:
    started = (
        set(PACKAGES)
        | MANAGED_PYTHON_SCANNERS
        | {"skylos", "mise", "bun", "supabase", "appwrite-cli", "mcp-server-appwrite"}
    )
    assert started <= set(TOOL_VERSIONS)
    assert set(TOOL_VERSIONS) <= started
    assert all(
        re.fullmatch(r"\d[\w.+-]*", version) for version in TOOL_VERSIONS.values()
    )


def pinned_scanner_command(tool: str) -> list[str]:
    """Every spelling of the scanner command becomes the one exact pinned command."""
    pinned = ["uvx", f"{tool}@{TOOL_VERSIONS[tool]}", "check", "src"]
    for command in (
        [tool, "check", "src"],
        ["uvx", tool, "check", "src"],
        ["uvx", f"{tool}@latest", "check", "src"],
    ):
        assert tool_setup.managed_command(command) == pinned
    return pinned


@pytest.mark.parametrize("tool", PYTHON_TOOLS)
def test_a_python_scanner_runs_its_exact_version(tool: str) -> None:
    assert pinned_scanner_command(tool)[1] == f"{tool}@{TOOL_VERSIONS[tool]}"


def started_installs(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, names: list[str]
) -> list[str]:
    """The tool names that provision_tools hands to mise, as mise receives them."""
    monkeypatch.setenv("RUNNER_TEMP", str(tmp_path / "runner"))
    monkeypatch.delenv("MISE_DATA_DIR", raising=False)
    received: list[list[str]] = []

    def collect(batch: list[str], *_: object) -> None:
        received.append(batch)

    def skip(*_: object) -> None:
        return None

    monkeypatch.setattr(tool_setup, "provision_pinned", collect)
    monkeypatch.setattr(tool_setup, "bun_node", skip)
    groups: list[Group] = [
        {"path": ".", "checks": [{"name": name, "command": [name]} for name in names]}
    ]
    tool_setup.provision_tools(tmp_path, groups, 30, offline=False)
    return [spec for batch in received for spec in batch]


def built_for_workflows() -> list[str]:
    template = WORKFLOW_TEMPLATE.read_text()
    own = (SOURCE / ".github/workflows/hard-eng.yml").read_text()
    canary = (SOURCE / ".github/workflows/canary.yml").read_text()
    return [template, own, canary]


def test_no_started_tool_takes_a_floating_version(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    import browser
    import ci_setup
    import gitlab_ci

    started: list[str] = []
    for tool in PYTHON_TOOLS:
        started.append(pinned_scanner_command(tool)[1])
    packages = [tool_setup.package_spec(name) for name in sorted(PACKAGES)]
    installs = started_installs(monkeypatch, tmp_path, sorted(PACKAGES))
    assert sorted(installs) == sorted(packages)
    started += installs
    batches: list[list[str]] = []

    def collect(batch: list[str], *_: object, **__: object) -> None:
        batches.append(batch)

    def missing() -> None:
        return None

    monkeypatch.setattr(tool_setup, "provision_batch", collect)
    monkeypatch.setattr(browser_engine, "agent_browser", missing)
    with pytest.raises(ValueError, match="not on PATH"):
        browser.ensure_tool()
    assert batches == [[tool_setup.package_spec("agent-browser")]]
    started += batches[0]
    for text in built_for_workflows():
        assert re.findall(r"uv@([\w.+-]+)", text) == [TOOL_VERSIONS["uv"]] * len(
            re.findall(r"uv@", text)
        )
        launcher = re.findall(r"\[:lower:\]'\)@([\w.+-]+)", text)
        assert launcher and set(launcher) == {TOOL_VERSIONS["mise"]}
        assert "uv@latest" not in text
        bun = re.findall(
            r"bun-version: \$\{\{ steps\.impact\.outputs\.bun \|\| '([^']+)'|bun-version: (\S+)",
            text,
        )
        assert bun and {pin or plain for pin, plain in bun} == {TOOL_VERSIONS["bun"]}
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    assert ci_jobs.bootstrap_bun(ci_setup.BOOTSTRAP_TOOLS) == TOOL_VERSIONS["bun"]
    line = gitlab_ci.IMPACT_TOOLS_LINE.format(
        uv=TOOL_VERSIONS["uv"], bun=TOOL_VERSIONS["bun"]
    )
    assert f"uv@{TOOL_VERSIONS['uv']}" in line and "latest" not in line
    script = gitlab_ci._script_block("", "", "")
    assert f"MISE_VERSION=v{TOOL_VERSIONS['mise']} " in script
    assert "command -v mise" not in script
    assert not [spec for spec in started if FLOATING.search(spec)]


def test_a_check_makes_no_release_lookup(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    import browser

    def lookup(*_: object, **__: object) -> None:
        raise AssertionError("A pinned tool needs no release lookup")

    def no_process(*_: object, **__: object) -> subprocess.CompletedProcess[str]:
        raise AssertionError("Building a pinned command starts no process")

    def lookup_free(*_: object, **__: object) -> None:
        return None

    def no_tool() -> None:
        return None

    assert not hasattr(ci_jobs, "bun_releases")
    assert not hasattr(tool_setup, "scanner_version")
    monkeypatch.setattr(freshness, "fetch_json", lookup)
    monkeypatch.setattr(https_open, "open_https", lookup)
    monkeypatch.setattr(tool_setup.subprocess, "run", no_process)
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    for tool in PYTHON_TOOLS:
        tool_setup.managed_command([tool, "check"])
        tool_setup.managed_command(["uvx", f"{tool}@latest", "check"])
    assert ci_jobs.bootstrap_bun(["uv@x"]) == TOOL_VERSIONS["bun"]
    started_installs(monkeypatch, tmp_path, [*PYTHON_TOOLS, *sorted(PACKAGES)])
    monkeypatch.setenv("RUNNER_TEMP", str(tmp_path / "runner"))
    monkeypatch.setattr(tool_setup, "provision_batch", lookup_free)
    monkeypatch.setattr(browser_engine, "agent_browser", no_tool)
    with pytest.raises(ValueError, match="not on PATH"):
        browser.ensure_tool()
    assert not list((tmp_path / "runner").rglob("scanner-versions.json"))


UNSTABLE_FLAGS: dict[str, dict[str, bool]] = {
    "pypi": {"yanked": True},
    "github": {"prerelease": True},
    "npm": {},
}


@pytest.mark.parametrize("tool", sorted(set(TOOL_VERSIONS) - {"tsgo"}))
def test_a_trailing_pin_fails_unless_held(
    tool: str, capsys: pytest.CaptureFixture[str]
) -> None:
    pinned = TOOL_VERSIONS[tool]
    newer, later = bumped(pinned), bumped(bumped(pinned))
    stable: Releases = {newer: (3.0, PLAIN)}
    assert tool_pins.pin_check(replies(), NOW, []) == 0
    assert tool_pins.pin_check(replies({tool: stable}), NOW, []) == 1
    out = capsys.readouterr().out
    assert tool in out and pinned in out and newer in out
    young: Releases = {newer: (1.0, PLAIN)}
    assert tool_pins.pin_check(replies({tool: young}), NOW, []) == 0
    preview: Releases = {newer + "rc1": (3.0, PLAIN)}
    assert tool_pins.pin_check(replies({tool: preview}), NOW, []) == 0
    flags = UNSTABLE_FLAGS[release_source(tool)[0]]
    flagged: Releases = {newer: (3.0, flags)}
    expected = 1 if not flags else 0
    assert tool_pins.pin_check(replies({tool: flagged}), NOW, []) == expected
    if release_source(tool)[0] == "github":
        draft: Releases = {newer: (3.0, {"draft": True})}
        assert tool_pins.pin_check(replies({tool: draft}), NOW, []) == 0
    hold: JsonObject = {
        "package": tool,
        "version": newer,
        "reason": "test",
        "until": "2026-12-12",
    }
    assert tool_pins.pin_check(replies({tool: stable}), NOW, [hold]) == 0
    both: Releases = {**stable, later: (3.0, PLAIN)}
    assert tool_pins.pin_check(replies({tool: both}), NOW, [hold]) == 1


def test_a_trailing_shell_pin_fails_once_its_stable_release_is_old_enough(
    capsys: pytest.CaptureFixture[str],
) -> None:
    newer = bumped(SHELL_VERSION)
    assert tool_pins.pin_check(replies(), NOW, []) == 0
    assert tool_pins.pin_check(replies(shell=(newer, 3.0)), NOW, []) == 1
    out = capsys.readouterr().out
    assert f"chrome-headless-shell: pinned {SHELL_VERSION}" in out and newer in out
    assert "SHELL_SHA256" in out
    assert tool_pins.pin_check(replies(shell=(newer, 1.0)), NOW, []) == 0
    assert tool_pins.pin_check(replies(shell=(newer, None)), NOW, []) == 0
    older = "158.0.8127.91"
    assert tool_pins.pin_check(replies(shell=(older, 3.0)), NOW, []) == 0


def test_a_preview_pin_trails_only_a_stable_release() -> None:
    assert TOOL_VERSIONS["tsgo"] == "7.0.0-dev.20260707.2"
    assert tool_pins.pin_check(replies(), NOW, []) == 0
    preview: Releases = {"7.0.0-dev.29990101.1": (3.0, PLAIN)}
    assert tool_pins.pin_check(replies({"tsgo": preview}), NOW, []) == 0
    stable: Releases = {"7.0.0": (3.0, PLAIN)}
    assert tool_pins.pin_check(replies({"tsgo": stable}), NOW, []) == 1


def test_the_semgrep_pin_waits_on_a_dated_hold_for_the_parser_bug(
    capsys: pytest.CaptureFixture[str],
) -> None:
    freshness.validate_holds(TOOL_HOLDS, date(2026, 12, 12))
    hold = next(item for item in TOOL_HOLDS if item["package"] == "semgrep")
    assert TOOL_VERSIONS["semgrep"] == "1.187.0"
    assert hold["version"] == "1.189.0"
    assert "semgrep/semgrep#12131" in str(hold["reason"])
    newest: Releases = {"1.189.0": (3.0, PLAIN)}
    now = datetime(2026, 12, 12, 12, 0, tzinfo=UTC)
    assert tool_pins.pin_check(replies({"semgrep": newest}), now, TOOL_HOLDS) == 0
    assert "semgrep: held at 1.187.0" in capsys.readouterr().out
    later = datetime(2026, 12, 27, 12, 0, tzinfo=UTC)
    assert tool_pins.pin_check(replies({"semgrep": newest}), later, TOOL_HOLDS) == 1


def test_a_workflow_at_an_old_pin_moves_to_the_table_pins(
    installer: ModuleType, tmp_path: Path
) -> None:
    root, plain, _ = generated(installer, tmp_path)
    older = (
        plain.replace("@" + TOOL_VERSIONS["mise"] + '"', '@2026.1.1"')
        .replace("uv@" + TOOL_VERSIONS["uv"], "uv@0.1.0")
        .replace("|| '" + TOOL_VERSIONS["bun"] + "'", "|| '1.0.0'")
    )
    assert older != plain
    config = installer.gate_config(root)
    assert migrate(root, older, config) == {".github/workflows/hard-eng.yml": plain}
    assert migrate(root, plain, config) == {}


def test_the_pin_check_runs_daily_in_this_repository_only(
    installer: ModuleType, tmp_path: Path
) -> None:
    import ci_setup

    workflow = yaml.safe_load((SOURCE / ".github/workflows/tool-pins.yml").read_text())
    events = workflow.get("on", workflow.get(True))
    assert events["schedule"][0]["cron"]
    assert "workflow_dispatch" in events
    steps = [step for job in workflow["jobs"].values() for step in job["steps"]]
    assert any("hard-eng.py tool-pins" in str(step.get("run", "")) for step in steps)
    root = tmp_path / "app"
    flutter_app(root)
    config = installer.gate_config(root)
    generated_workflow(root, config)
    changes: dict[str, str] = {}
    ci_setup.configure_ci(root, SOURCE, config, changes)
    assert sorted(changes) == [".github/workflows/hard-eng.yml"]


def test_a_project_tool_version_is_kept(tmp_path: Path) -> None:
    import ci_setup

    assert tool_setup.managed_command(["uvx", "ruff@0.6.0", "check"]) == [
        "uvx",
        "ruff@0.6.0",
        "check",
    ]
    (tmp_path / "package.json").write_text(json.dumps({"packageManager": "bun@1.1.0"}))
    group: Group = {"path": ".", "language": "javascript", "checks": []}
    assert "bun@1.1.0" in ci_setup.impact_tools(tmp_path, [group])
    assert ci_jobs.bootstrap_bun(["uv@x", "bun@1.1.0"]) == "1.1.0"
    (tmp_path / "package.json").write_text(json.dumps({"packageManager": "bun@latest"}))
    tools = ci_setup.impact_tools(tmp_path, [group])
    assert f"bun@{TOOL_VERSIONS['bun']}" in tools and "bun@latest" not in tools
    own_step = (
        "          mise --no-config install uv@0.11.28 &&\n"
        "          mise --no-config exec uv@0.11.28 -- uv run pytest\n"
    )
    assert ci_jobs.migrate_tool_pins(own_step) == own_step
    own_check = (
        "      - name: Python checks\n"
        "        run: |\n"
        "          mise --no-config install uv@0.11.28 &&\n"
        "          mise --no-config exec uv@0.11.28 -- uv run --no-project --with pyyaml"
        ' python .hooks/hard-eng.py check --base "$BASE_SHA"\n'
    )
    assert ci_jobs.migrate_tool_pins(own_check) == own_check
    floating = own_check.replace("uv@0.11.28", "uv@latest")
    assert ci_jobs.migrate_tool_pins(floating) == own_check.replace(
        "uv@0.11.28", f"uv@{TOOL_VERSIONS['uv']}"
    )


def pin_repository(tmp_path: Path) -> Path:
    """A copy of this repository's pin table and workflows."""
    root = tmp_path / "repo"
    for source in [
        SOURCE / tool_pins.PIN_TABLE,
        *sorted(SOURCE.glob(".github/**/*.yml")),
    ]:
        target = root / source.relative_to(SOURCE)
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(source.read_text())
    return root


def changed_lines(before: str, after: str) -> list[tuple[str, str]]:
    return [
        (old, new)
        for old, new in zip(before.splitlines(), after.splitlines(), strict=True)
        if old != new
    ]


def unused_archive(url: str) -> str:
    raise AssertionError(f"no shell archive is due: {url}")


def test_the_bump_moves_each_trailing_pin_in_the_table_and_the_workflows(
    tmp_path: Path,
) -> None:
    root = pin_repository(tmp_path)
    before = {path: path.read_text() for path in root.rglob("*") if path.is_file()}
    mise, skylos = TOOL_VERSIONS["mise"], TOOL_VERSIONS["skylos"]
    due: dict[str, Releases] = {
        "mise": {bumped(mise): (3.0, PLAIN)},
        "skylos": {bumped(skylos): (3.0, PLAIN)},
    }
    rows, failed = tool_pins.stale_pins(replies(due), NOW, [])
    assert failed == []
    moved = tool_pins.move_pins(root, rows, unused_archive)
    assert moved == [
        f"{tool_pins.PIN_TABLE}: mise {mise} -> {bumped(mise)}",
        f"{tool_pins.PIN_TABLE}: skylos {skylos} -> {bumped(skylos)}",
    ]
    table = root / tool_pins.PIN_TABLE
    assert changed_lines(before[table], table.read_text()) == [
        (f'    "mise": "{mise}",', f'    "mise": "{bumped(mise)}",'),
        (f'    "skylos": "{skylos}",', f'    "skylos": "{bumped(skylos)}",'),
    ]
    workflows = [path for path in before if path.suffix == ".yml"]
    assert workflows
    for path in workflows:
        text = path.read_text()
        launcher = re.findall(r"\[:lower:\]'\)@([\w.+-]+)", before[path])
        assert re.findall(r"\[:lower:\]'\)@([\w.+-]+)", text) == [bumped(mise)] * len(
            launcher
        )
        assert all(mise not in new for _, new in changed_lines(before[path], text))


def test_the_bump_moves_the_shell_pin_with_the_hash_of_each_platform_archive(
    tmp_path: Path,
) -> None:
    root = pin_repository(tmp_path)
    table = root / tool_pins.PIN_TABLE
    before = table.read_text()
    newer = bumped(SHELL_VERSION)
    rows, _ = tool_pins.stale_pins(replies(shell=(newer, 3.0)), NOW, [])
    asked: list[str] = []

    def archive(url: str) -> str:
        asked.append(url)
        return hashlib.sha256(url.encode()).hexdigest()

    assert tool_pins.move_pins(root, rows, archive) == [
        f"{tool_pins.PIN_TABLE}: chrome-headless-shell {SHELL_VERSION} -> {newer}"
    ]
    assert len(asked) == len(SHELL_SHA256) and all(newer in url for url in asked)
    after = table.read_text()
    assert len(changed_lines(before, after)) == 1 + len(SHELL_SHA256)
    assert f'SHELL_VERSION = "{newer}"' in after
    for url in asked:
        assert f'": "{hashlib.sha256(url.encode()).hexdigest()}",' in after


def test_a_missing_platform_archive_moves_no_pin(tmp_path: Path) -> None:
    root = pin_repository(tmp_path)
    before = {path: path.read_text() for path in root.rglob("*") if path.is_file()}
    due: dict[str, Releases] = {"mise": {bumped(TOOL_VERSIONS["mise"]): (3.0, PLAIN)}}
    rows = tool_pins.stale_pins(
        replies(due, shell=(bumped(SHELL_VERSION), 3.0)), NOW, []
    )[0]

    def archive(url: str) -> str:
        if "mac-x64" in url:
            raise OSError("404 Not Found")
        return "0" * 64

    with pytest.raises(OSError, match="404"):
        tool_pins.move_pins(root, rows, archive)
    assert {path: path.read_text() for path in before} == before


def test_a_held_pin_moves_nothing_and_a_failed_lookup_is_named(tmp_path: Path) -> None:
    pinned = TOOL_VERSIONS["skylos"]
    due: dict[str, Releases] = {"skylos": {bumped(pinned): (3.0, PLAIN)}}
    hold: JsonObject = {
        "package": "skylos",
        "version": bumped(pinned),
        "reason": "test",
        "until": "2026-12-12",
    }
    assert tool_pins.stale_pins(replies(due), NOW, [hold]) == ([], [])
    answers = replies()

    def broken(url: str) -> object:
        if "skylos" in url:
            raise OSError("no network")
        return answers(url)

    rows, failed = tool_pins.stale_pins(broken, NOW, [])
    assert rows == [] and len(failed) == 1 and failed[0].startswith("skylos: ")
