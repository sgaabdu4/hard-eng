"""A change whose every file is a lock file, a manifest with only version values moved, a moved skill submodule pin or a Marionette-only MCP pin move needs no plan from anyone; anything more keeps the plan rule."""

import json
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import change_size
import dependency_versions
import plans
import pytest
import ship_actions
import ship_scope
import ship_status
import tool_pins
from conftest import SOURCE, commit, git, init
from gate_config import DEBT_FILE, SOURCE_FILE
from shipping import Shipment, ShippingError
from test_push_check import project, push_input, stub_snapshot, update_line
from test_push_text_checks import push_check
from test_submodule_sync import allow_file_protocol
from tool_setup import SHELL_VERSION, TOOL_VERSIONS

PACKAGE = {
    "name": "app",
    "version": "1.0.0",
    "scripts": {"test": "vitest"},
    "dependencies": {"left-pad": "^1.0.0"},
    "devDependencies": {"vitest": "1.0.0"},
    "overrides": {"semver": "7.5.0", "tough-cookie": {"psl": "1.8.0"}},
    "resolutions": {"minimist": "1.2.5"},
    "pnpm": {"overrides": {"glob": "10.0.0"}},
}
PUBSPEC = """name: app
version: 1.0.0
environment:
  sdk: ^3.5.0
dependencies:
  http: ^1.1.0
  path:
    version: ^1.8.0
dev_dependencies:
  test: ^1.24.0
"""
PYPROJECT = """[project]
name = "app"
version = "1.0.0"
dependencies = ["httpx>=0.27", "rich[jupyter]==13.0; python_version >= '3.12'"]

[dependency-groups]
dev = ["pytest==8.0"]
"""
CARGO = """[package]
name = "app"
version = "0.1.0"

[dependencies]
serde = { version = "1.0", features = ["derive"] }
anyhow = "1.0"
"""
BASE = {
    "package.json": json.dumps(PACKAGE, indent=2) + "\n",
    "pubspec.yaml": PUBSPEC,
    "pyproject.toml": PYPROJECT,
    "Cargo.toml": CARGO,
    "src/app.py": "VALUE = 1\n",
    ".mcp.json": json.dumps(
        {
            "mcpServers": {
                "marionette": {
                    "command": "dart",
                    "args": ["run", "marionette_mcp@1.9.0"],
                }
            }
        },
        indent=2,
    )
    + "\n",
}
LOCKS = ("bun.lock", "bun.lockb", "pubspec.lock", "uv.lock", "Cargo.lock")
Edit = tuple[str, str, str]

BUMPS: dict[str, list[Edit]] = {
    "npm": [
        ("package.json", '"^1.0.0"', '"^1.0.1"'),
        ("package.json", '"vitest": "1.0.0"', '"vitest": "1.1.0"'),
        ("bun.lock", "", ""),
    ],
    "npm overrides beside dependencies": [
        ("package.json", '"^1.0.0"', '"^1.0.1"'),
        ("package.json", '"semver": "7.5.0"', '"semver": "7.5.1"'),
        ("bun.lock", "", ""),
    ],
    "yarn resolutions beside dependencies": [
        ("package.json", '"^1.0.0"', '"^1.0.1"'),
        ("package.json", '"minimist": "1.2.5"', '"minimist": "1.2.6"'),
        ("bun.lock", "", ""),
    ],
    "pnpm overrides beside dependencies": [
        ("package.json", '"^1.0.0"', '"^1.0.1"'),
        ("package.json", '"glob": "10.0.0"', '"glob": "10.0.1"'),
        ("bun.lock", "", ""),
    ],
    "nested npm overrides leaf": [
        ("package.json", '"psl": "1.8.0"', '"psl": "1.8.1"'),
        ("bun.lock", "", ""),
    ],
    "pub": [
        ("pubspec.yaml", "http: ^1.1.0", "http: ^1.2.0"),
        ("pubspec.yaml", "version: ^1.8.0", "version: ^1.9.0"),
        ("pubspec.lock", "", ""),
    ],
    "uv": [
        ("pyproject.toml", "httpx>=0.27", "httpx>=0.28"),
        ("pyproject.toml", "rich[jupyter]==13.0", "rich[jupyter]==13.1"),
        ("pyproject.toml", "pytest==8.0", "pytest==8.1"),
        ("uv.lock", "", ""),
    ],
    "cargo": [
        ("Cargo.toml", 'version = "1.0"', 'version = "1.1"'),
        ("Cargo.toml", 'anyhow = "1.0"', 'anyhow = "1.2"'),
        ("Cargo.lock", "", ""),
    ],
    "lock only": [("uv.lock", "", "")],
    "pinned MCP package": [
        (".mcp.json", "marionette_mcp@1.9.0", "marionette_mcp@2.0.1"),
        ("uv.lock", "", ""),
    ],
}
NEAR_MISSES: dict[str, list[Edit]] = {
    "binary lock": [
        ("package.json", '"^1.0.0"', '"^1.0.1"'),
        ("bun.lockb", "", ""),
    ],
    "added package": [
        (
            "package.json",
            '"left-pad": "^1.0.0"',
            '"left-pad": "^1.0.0",\n    "is-odd": "^3.0.0"',
        ),
        ("bun.lock", "", ""),
    ],
    "added overrides key": [
        (
            "package.json",
            '"semver": "7.5.0"',
            '"semver": "7.5.0",\n    "is-odd": "3.0.0"',
        ),
        ("bun.lock", "", ""),
    ],
    "removed overrides key": [
        ("package.json", '"semver": "7.5.0",\n    ', ""),
        ("bun.lock", "", ""),
    ],
    "renamed overrides key": [
        ("package.json", '"semver": "7.5.0"', '"semver-next": "7.5.0"'),
        ("bun.lock", "", ""),
    ],
    "overrides version replaced by an object": [
        ("package.json", '"semver": "7.5.0"', '"semver": {".": "7.5.0"}'),
        ("bun.lock", "", ""),
    ],
    "added script": [
        (
            "package.json",
            '"test": "vitest"',
            '"test": "vitest",\n    "lint": "biome check"',
        ),
        ("bun.lock", "", ""),
    ],
    "source file beside the bump": [
        ("pyproject.toml", "httpx>=0.27", "httpx>=0.28"),
        ("uv.lock", "", ""),
        ("src/app.py", "VALUE = 1", "VALUE = 2"),
    ],
    "added feature": [
        ("Cargo.toml", 'features = ["derive"]', 'features = ["derive", "rc"]'),
        ("Cargo.lock", "", ""),
    ],
    "own version": [
        ("pubspec.yaml", "version: 1.0.0", "version: 1.1.0"),
        ("pubspec.lock", "", ""),
    ],
    "package swapped by an alias": [
        ("package.json", '"left-pad": "^1.0.0"', '"left-pad": "npm:pad-left@^1.0.0"'),
        ("bun.lock", "", ""),
    ],
    "git source": [
        (
            "Cargo.toml",
            'anyhow = "1.0"',
            'anyhow = { git = "https://example.invalid/anyhow" }',
        ),
        ("Cargo.lock", "", ""),
    ],
    "MCP change that is not a version": [
        (".mcp.json", '"command": "dart"', '"command": "/usr/local/bin/dart"'),
        ("uv.lock", "", ""),
    ],
    "removed package": [
        ("pyproject.toml", '"httpx>=0.27", ', ""),
        ("uv.lock", "", ""),
    ],
}


def lock_bytes(name: str, version: int) -> bytes:
    """A binary lock gets bytes that are not UTF-8, as a real `bun.lockb` has."""
    text = lock_text(version).encode()
    return b"\xff\xfe" + text if name.endswith(".lockb") else text


def lock_text(version: int) -> str:
    """Enough lock lines that the change is not small, so only the bump rule can waive the plan."""
    return "".join(f"package-{line} = {version}.{line}\n" for line in range(30))


def changed_project(tmp_path: Path, edits: list[Edit]) -> tuple[Path, str]:
    root = tmp_path / "repo"
    init(root)
    for name, text in BASE.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    for name in LOCKS:
        (root / name).write_bytes(lock_bytes(name, 1))
    base = commit(root, "base")
    for name, old, new in edits:
        path = root / name
        if name in LOCKS:
            path.write_bytes(lock_bytes(name, 2))
            continue
        text = path.read_text()
        assert text.count(old) == 1, (name, old)
        path.write_text(text.replace(old, new))
    return root, base


@pytest.mark.parametrize("ecosystem", BUMPS)
def test_a_version_only_bump_needs_no_plan_from_anyone(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, ecosystem: str
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root, base = changed_project(tmp_path, BUMPS[ecosystem])
    assert plans.validate_plans(root, base=base) == "Complete"


@pytest.mark.parametrize("notes", [(), ("README.md", "PRODUCT.md", "DESIGN.md")])
def test_a_version_only_bump_needs_no_plan_at_push(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    runner: ModuleType,
    notes: tuple[str, ...],
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root, base = changed_project(tmp_path, BUMPS["npm"])
    for name in notes:
        (root / name).write_text("# Renamed\n")
    git(root, "switch", "-qc", "feature")
    commit(root, "bump")
    assert push_check(runner, root, monkeypatch, base=base.strip()) == 0


def pass_review(root: Path, head: str) -> None:
    ship_actions.pass_review(
        Shipment(
            root=root,
            plan=None,
            pr_url="https://github.com/fixture/project/pull/1",
            repository="fixture/project",
            remote="origin",
            remote_url="",
            branch="feature",
            head_sha=head,
            base="main",
            merged_sha=None,
            delivery_target="Merge",
        )
    )


@pytest.mark.parametrize(
    ("edits", "takes"),
    [
        ([("bun.lock", "", "")], True),
        (BUMPS["npm"], True),
        (NEAR_MISSES["removed package"], False),
    ],
    ids=["lock only", "manifest and lock", "removed package"],
)
def test_ship_takes_a_version_only_bump_with_no_plan_or_review(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, edits: list[Edit], takes: bool
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root, _ = changed_project(tmp_path, edits)
    git(root, "switch", "-qc", "feature")
    head = commit(root, "bump").strip()
    if not takes:
        with pytest.raises(ShippingError, match="a big change needs a plan"):
            ship_scope.delivery_scope(root, None, [], True)
        return
    assert ship_scope.delivery_scope(root, None, [], True) == (None, "Merge")
    pass_review(root, head)
    record = json.loads((root / ".git/hard-eng/ship/1.json").read_text())
    assert (record["head"], record["result"]) == (head, "passed")
    assert ship_status.reviewed(root, head)


def test_a_bump_that_drops_recorded_findings_needs_no_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root, _ = changed_project(tmp_path, BUMPS["npm"])
    record = root / DEBT_FILE
    record.write_text('{"version": 1}\n')
    git(root, "add", DEBT_FILE)
    git(root, "commit", "-qm", "record", "--", DEBT_FILE)
    base = git(root, "rev-parse", "HEAD").strip()
    record.write_text("{}\n")
    assert plans.validate_plans(root, base=base, stage="Complete") == "Complete"


@pytest.mark.parametrize(
    "beside", ["docs/guide.md", "AGENTS.md", "AGENTS.override.md", "PLAN.md"]
)
def test_markdown_beside_a_bump_other_than_a_root_note_keeps_the_plan_check(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, beside: str
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root, base = changed_project(tmp_path, BUMPS["npm"])
    (root / beside).parent.mkdir(exist_ok=True)
    (root / beside).write_text("# Notes\n")
    with pytest.raises(ValueError, match="PLAN"):
        plans.validate_plans(root, base=base, stage="Complete")


@pytest.mark.parametrize("miss", NEAR_MISSES)
def test_a_bump_that_adds_removes_or_touches_more_still_needs_a_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, miss: str
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root, base = changed_project(tmp_path, NEAR_MISSES[miss])
    with pytest.raises(ValueError, match="applicable PLAN.md"):
        plans.validate_plans(root, base=base)


def npm_entry(
    version: str,
    host: str = "registry.npmjs.org",
    digest: str = "AAAA",
    name: str = "left-pad",
    tarball: str | None = None,
    scheme: str = "https",
    path: str | None = None,
) -> str:
    url = f"{scheme}://{host}/{path or name}/-/{name}-{tarball or version}.tgz"
    return (
        f'    "node_modules/{name}": {{\n'
        f'      "version": "{version}",\n'
        f'      "resolved": "{url}",\n'
        f'      "integrity": "sha512-{digest}=="\n'
        "    }"
    )


def npm_lock(
    version: str, host: str = "registry.npmjs.org", digest: str = "AAAA"
) -> str:
    return npm_locks(npm_entry(version, host, digest))


def npm_locks(*entries: str) -> str:
    return (
        '{\n  "lockfileVersion": 3,\n  "packages": {\n'
        + ",\n".join(entries)
        + "\n  }\n}\n"
    )


def bun_lock(version: str, registry: str = "", digest: str = "AAAA") -> str:
    return (
        '{\n  "lockfileVersion": 1,\n  "packages": {\n'
        f'    "left-pad": ["left-pad@{version}", "{registry}", {{}}, "sha512-{digest}=="],\n'
        "  }\n}\n"
    )


CRATES = "registry+https://github.com/rust-lang/crates.io-index"
FILES = "files.pythonhosted.org"


def cargo_lock(
    version: str,
    checksum: str,
    other: str = "c",
    source: str = CRATES,
    dep: str = "",
) -> str:
    return "version = 4\n\n" + "\n".join(
        (
            cargo_package("anyhow", version, checksum, source, dep),
            cargo_package("log", "0.4.22", other, CRATES),
        )
    )


def cargo_package(
    name: str, version: str, checksum: str, source: str, dep: str = ""
) -> str:
    deps = f'dependencies = [\n "log {dep}",\n]\n' if dep else ""
    return (
        f'[[package]]\nname = "{name}"\nversion = "{version}"\n'
        f'source = "{source}"\nchecksum = "{checksum * 64}"\n{deps}'
    )


def uv_lock(
    version: str,
    index: str = "pypi.org",
    digest: str = "a",
    floor: str = ">=0",
    hosts: tuple[str, str] = (FILES, FILES),
    tag: str = "py3",
) -> str:
    """A real uv entry: the file URL folders, size and upload time move with each release; the floor may be a bare number."""
    folder, size, day = ("3d/fe", 19093, 22) if digest == "a" else ("31/dd", 19114, 23)
    sdist, wheel = (
        f"https://{host}/packages/{folder}/{digest * 60}/httpx-{version}"
        for host in hosts
    )
    stamp = f'size = {size}, upload-time = "2026-11-{day}T08:57:28.481Z"'
    return (
        "version = 1\n\n[package.metadata]\n"
        f'requires-dist = [{{ name = "httpx", specifier = "{floor}" }}]\n'
        '\n[[package]]\nname = "httpx"\n'
        f'version = "{version}"\n'
        f'source = {{ registry = "https://{index}/simple" }}\n'
        f'sdist = {{ url = "{sdist}.tar.gz", hash = "sha256:{digest * 64}", {stamp} }}\n'
        "wheels = [\n"
        f'    {{ url = "{wheel}-{tag}-none-any.whl", hash = "sha256:{digest * 64}", {stamp} }},\n'
        "]\n"
    )


def poetry_lock(
    version: str,
    digest: str,
    content: str,
    build: str = "",
    wheel: str = "",
    python: str = "^3.11",
) -> str:
    return (
        "# This file is automatically @generated by Poetry 1.8.3 and should not be changed by hand.\n\n"
        f'[[package]]\nname = "httpx"\nversion = "{version}"\noptional = false\n'
        'python-versions = ">=3.8"\nfiles = [\n'
        f'    {{file = "httpx-{version}{build}-py3-none-any.whl", hash = "sha256:{(wheel or digest) * 64}"}},\n'
        f'    {{file = "httpx-{version}.tar.gz", hash = "sha256:{digest * 64}"}},\n'
        "]\n\n[metadata]\n"
        f'lock-version = "2.0"\npython-versions = "{python}"\ncontent-hash = "{content * 64}"\n'
    )


def pnpm_lock(
    version: str, digest: str = "AAAA", host: str = "registry.npmjs.org"
) -> str:
    tarball = f"https://{host}/left-pad/-/left-pad-{version}.tgz"
    return (
        "lockfileVersion: '9.0'\n\nimporters:\n\n  .:\n    dependencies:\n"
        f"      left-pad:\n        specifier: ^1.3.0\n        version: {version}\n\n"
        f"packages:\n\n  left-pad@{version}:\n"
        f"    resolution: {{integrity: sha512-{digest}==, tarball: {tarball}}}\n"
    )


def yarn_lock(
    version: str, digest: str = "a", host: str = "registry.yarnpkg.com"
) -> str:
    return (
        "# yarn lockfile v1\n\n\nleft-pad@^1.3.0:\n"
        f'  version "{version}"\n'
        f'  resolved "https://{host}/left-pad/-/left-pad-{version}.tgz#{digest * 40}"\n'
        f"  integrity sha512-{digest.upper() * 4}==\n"
    )


def deno_lock(version: str) -> str:
    return json.dumps(
        {"version": "4", "specifiers": {"npm:left-pad@1": version}}, indent=2
    )


def go_sum(version: str, digest: str, other: str = "C") -> str:
    lines = [
        ("github.com/pkg/errors", version, digest),
        ("golang.org/x/sync", "v0.8.0", other),
    ]
    return "".join(
        f"{module} {tag}{suffix} h1:{hash_ * 43}=\n"
        for module, tag, hash_ in lines
        for suffix in ("", "/go.mod")
    )


def pubspec_lock(
    version: str,
    digest: str,
    url: str = "https://pub.dev",
    source: str = "hosted",
    quotes: str = '"',
) -> str:
    return (
        'packages:\n  http:\n    dependency: "direct main"\n    description:\n'
        f"      name: http\n      sha256: {quotes}{digest * 64}{quotes}\n"
        f'      url: "{url}"\n    source: {source}\n'
        f'    version: "{version}"\nsdks:\n  dart: ">=3.5.0 <4.0.0"\n'
    )


LOCK_BUMPS: dict[str, tuple[str, str, str]] = {
    "npm": ("package-lock.json", npm_lock("1.3.0"), npm_lock("1.3.1", digest="BBBB")),
    "bun": ("bun.lock", bun_lock("1.3.0"), bun_lock("1.3.1", digest="BBBB")),
    "cargo": ("Cargo.lock", cargo_lock("1.0.86", "a"), cargo_lock("1.0.89", "b")),
    "uv": ("uv.lock", uv_lock("0.28.0"), uv_lock("0.28.1", digest="b")),
    "uv floor from a bare number": (
        "uv.lock",
        uv_lock("0.28.0"),
        uv_lock("0.28.1", digest="b", floor=">=0.28.1"),
    ),
    "pub": ("pubspec.lock", pubspec_lock("1.2.1", "a"), pubspec_lock("1.2.2", "b")),
    "pub hash gains quotes": (
        "pubspec.lock",
        pubspec_lock("1.2.1", "a", quotes=""),
        pubspec_lock("1.2.2", "1"),
    ),
    "pub hash loses quotes": (
        "pubspec.lock",
        pubspec_lock("1.2.1", "1"),
        pubspec_lock("1.2.2", "b", quotes=""),
    ),
    "go": ("go.sum", go_sum("v0.9.1", "A"), go_sum("v0.9.2", "B")),
    "pnpm": ("pnpm-lock.yaml", pnpm_lock("1.3.0"), pnpm_lock("1.3.1", "BBBB")),
    "yarn": ("yarn.lock", yarn_lock("1.3.0"), yarn_lock("1.3.1", "b")),
    "poetry, with its content hash": (
        "poetry.lock",
        poetry_lock("0.28.0", "a", "c"),
        poetry_lock("0.28.1", "b", "d"),
    ),
}
LOCK_MISSES: dict[str, tuple[str, str, str]] = {
    "npm source at the same version": (
        "package-lock.json",
        npm_lock("1.3.0"),
        npm_lock("1.3.0", host="registry.example.invalid"),
    ),
    "npm hash at the same version": (
        "package-lock.json",
        npm_lock("1.3.0"),
        npm_lock("1.3.0", digest="BBBB"),
    ),
    "npm source with a bump": (
        "package-lock.json",
        npm_lock("1.3.0"),
        npm_lock("1.3.1", host="registry.example.invalid", digest="BBBB"),
    ),
    "bun registry at the same version": (
        "bun.lock",
        bun_lock("1.3.0"),
        bun_lock("1.3.0", registry="https://registry.example.invalid/"),
    ),
    "cargo checksum at the same version": (
        "Cargo.lock",
        cargo_lock("1.0.86", "a"),
        cargo_lock("1.0.86", "b"),
    ),
    "uv index at the same version": (
        "uv.lock",
        uv_lock("0.28.0"),
        uv_lock("0.28.0", index="pypi.example.invalid"),
    ),
    "pub hash at the same version": (
        "pubspec.lock",
        pubspec_lock("1.2.1", "a"),
        pubspec_lock("1.2.1", "b"),
    ),
    "pub hash gains quotes at the same version": (
        "pubspec.lock",
        pubspec_lock("1.2.1", "a", quotes=""),
        pubspec_lock("1.2.1", "1"),
    ),
    "pub hash loses quotes at the same version": (
        "pubspec.lock",
        pubspec_lock("1.2.1", "1"),
        pubspec_lock("1.2.1", "b", quotes=""),
    ),
    "pub version that changes its quotes with a bump": (
        "pubspec.lock",
        pubspec_lock("1.2.1", "a"),
        pubspec_lock("1.2.2", "b").replace('version: "1.2.2"', "version: 1.2.2"),
    ),
    "npm package added": (
        "package-lock.json",
        npm_lock("1.3.0"),
        npm_locks(npm_entry("1.3.0"), npm_entry("3.0.1", name="is-odd")),
    ),
    "npm tarball moves while its version stays": (
        "package-lock.json",
        npm_lock("1.3.0"),
        npm_locks(npm_entry("1.3.0", digest="BBBB", tarball="1.3.1")),
    ),
    "npm second package hash at the same version": (
        "package-lock.json",
        npm_locks(npm_entry("1.3.0"), npm_entry("3.0.1", name="is-odd")),
        npm_locks(
            npm_entry("1.3.1", digest="BBBB"),
            npm_entry("3.0.1", digest="CCCC", name="is-odd"),
        ),
    ),
    "cargo second package checksum at the same version": (
        "Cargo.lock",
        cargo_lock("1.0.86", "a"),
        cargo_lock("1.0.89", "b", other="d"),
    ),
    "go second module hash at the same version": (
        "go.sum",
        go_sum("v0.9.1", "A"),
        go_sum("v0.9.2", "B", other="D"),
    ),
    "npm package removed": (
        "package-lock.json",
        npm_locks(npm_entry("1.3.0"), npm_entry("3.0.1", name="is-odd")),
        npm_lock("1.3.0"),
    ),
    "npm scheme with a bump": (
        "package-lock.json",
        npm_lock("1.3.0"),
        npm_locks(npm_entry("1.3.1", digest="BBBB", scheme="http")),
    ),
    "npm address host with a bump": (
        "package-lock.json",
        npm_locks(npm_entry("1.3.0", host="127.0.0.1")),
        npm_locks(npm_entry("1.3.1", host="198.51.100.2", digest="BBBB")),
    ),
    "npm hyphenated host with a bump": (
        "package-lock.json",
        npm_locks(npm_entry("1.3.0", host="cdn1.0-good.example")),
        npm_locks(npm_entry("1.3.1", host="cdn1.0-evil.example", digest="BBBB")),
    ),
    "npm registry path with a bump": (
        "package-lock.json",
        npm_lock("1.3.0"),
        npm_locks(npm_entry("1.3.1", digest="BBBB", path="@evil/left-pad")),
    ),
    "uv index host with a bump": (
        "uv.lock",
        uv_lock("0.28.0"),
        uv_lock("0.28.1", digest="b", index="pypi.example.invalid"),
    ),
    "uv sdist host with a bump": (
        "uv.lock",
        uv_lock("0.28.0"),
        uv_lock("0.28.1", digest="b", hosts=("files.example.invalid", FILES)),
    ),
    "uv wheel host with a bump": (
        "uv.lock",
        uv_lock("0.28.0"),
        uv_lock("0.28.1", digest="b", hosts=(FILES, "files.example.invalid")),
    ),
    "bun registry beside a bump": (
        "bun.lock",
        bun_lock("1.3.0", registry="https://registry.npmjs.org/"),
        bun_lock("1.3.1", registry="https://registry.example.invalid/", digest="BBBB"),
    ),
    "pnpm tarball host with a bump": (
        "pnpm-lock.yaml",
        pnpm_lock("1.3.0"),
        pnpm_lock("1.3.1", "BBBB", host="registry.example.invalid"),
    ),
    "yarn host with a bump": (
        "yarn.lock",
        yarn_lock("1.3.0"),
        yarn_lock("1.3.1", "b", host="registry.example.invalid"),
    ),
    "cargo source with a bump": (
        "Cargo.lock",
        cargo_lock("1.0.86", "a"),
        cargo_lock("1.0.89", "b", source="git+https://example.invalid/anyhow"),
    ),
    "pub url with a bump": (
        "pubspec.lock",
        pubspec_lock("1.2.1", "a"),
        pubspec_lock("1.2.2", "b", url="https://pub.example.invalid"),
    ),
    "pub source with a bump": (
        "pubspec.lock",
        pubspec_lock("1.2.1", "a"),
        pubspec_lock("1.2.2", "b", source="git"),
    ),
    "poetry content hash at the same version": (
        "poetry.lock",
        poetry_lock("0.28.0", "a", "c"),
        poetry_lock("0.28.0", "a", "d"),
    ),
    "poetry wheel build tag at the same version": (
        "poetry.lock",
        poetry_lock("0.28.0", "a", "c", build="-1"),
        poetry_lock("0.28.0", "a", "d", build="-2", wheel="b"),
    ),
    "cargo registry index path with a bump": (
        "Cargo.lock",
        cargo_lock(
            "1.0.86", "a", source="registry+https://example.invalid/index-1.0.git"
        ),
        cargo_lock(
            "1.0.89", "b", source="registry+https://example.invalid/index-2.0.git"
        ),
    ),
    "uv wheel tag with a bump": (
        "uv.lock",
        uv_lock("0.28.0", tag="py2.py3"),
        uv_lock("0.28.1", digest="b", tag="py3"),
    ),
    "uppercase scheme host with a bump": (
        "package-lock.json",
        npm_locks(npm_entry("1.3.0", host="10.0.0.1", scheme="HTTPS")),
        npm_locks(npm_entry("1.3.1", host="10.0.0.2", digest="BBBB", scheme="HTTPS")),
    ),
    "uv dotted wheel build tag with a bump": (
        "uv.lock",
        uv_lock("0.28.0", tag="1.0-py3"),
        uv_lock("0.28.1", digest="b", tag="1.1-py3"),
    ),
    "poetry dotted wheel build tag with a bump": (
        "poetry.lock",
        poetry_lock("0.28.0", "a", "c", build="-1.0"),
        poetry_lock("0.28.1", "b", "d", build="-1.1"),
    ),
    "cargo checksum with a changed dependency version": (
        "Cargo.lock",
        cargo_lock("1.0.86", "a", dep="0.4.22"),
        cargo_lock("1.0.86", "b", dep="0.4.23"),
    ),
    "poetry content hash with only a python constraint move": (
        "poetry.lock",
        poetry_lock("0.28.0", "a", "c", python="^3.11"),
        poetry_lock("0.28.0", "a", "d", python="^3.12"),
    ),
    "a lock the rule does not read": (
        "deno.lock",
        deno_lock("1.3.0"),
        deno_lock("1.3.1"),
    ),
}


def lock_change(tmp_path: Path, name: str, before: str, after: str) -> tuple[Path, str]:
    root = tmp_path / "repo"
    init(root)
    (root / "src").mkdir()
    (root / "src/app.py").write_text("VALUE = 1\n")
    (root / name).write_text(before)
    base = commit(root, "base")
    (root / name).write_text(after)
    return root, base


@pytest.mark.parametrize("kind", LOCK_BUMPS)
def test_a_lock_bump_with_its_urls_and_hashes_needs_no_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, kind: str
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root, base = lock_change(tmp_path, *LOCK_BUMPS[kind])
    assert plans.validate_plans(root, base=base) == "Complete"


@pytest.mark.parametrize("kind", LOCK_MISSES)
def test_a_lock_change_beyond_versions_needs_a_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, kind: str
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root, base = lock_change(tmp_path, *LOCK_MISSES[kind])
    with pytest.raises(ValueError, match="applicable PLAN.md"):
        plans.validate_plans(root, base=base)


def test_ship_keeps_the_plan_and_review_for_a_lock_source_change(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root, _ = lock_change(tmp_path, *LOCK_MISSES["npm source at the same version"])
    git(root, "switch", "-qc", "feature")
    head = commit(root, "source").strip()
    with pytest.raises(ShippingError, match="a big change needs a plan"):
        ship_scope.delivery_scope(root, None, [], True)
    assert not ship_status.reviewed(root, head)
    with pytest.raises(ValueError, match="review"):
        pass_review(root, head)


def test_an_unread_lock_says_it_always_needs_a_plan(tmp_path: Path) -> None:
    root, base = lock_change(tmp_path, *LOCK_MISSES["a lock the rule does not read"])
    assert change_size.size_verdict(root, point=base.strip()) == (
        False,
        "it changes deno.lock, which always needs a plan",
    )


def test_a_bump_pushes_with_no_challenge_record(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = project(tmp_path, pre_push_mutation_seconds=0.0)
    (root / "package.json").write_text(BASE["package.json"])
    (root / "bun.lock").write_text(lock_text(1))
    base = commit(root, "base").strip()
    git(root, "switch", "-qc", "feature")
    (root / "package.json").write_text(BASE["package.json"].replace("^1.0.0", "^1.0.1"))
    (root / "bun.lock").write_text(lock_text(2))
    revision = commit(root, "bump").strip()
    hard_eng = stub_snapshot(monkeypatch, tmp_path)
    push_input(monkeypatch, update_line("feature", revision, base))
    assert ship_actions.pre_push(root) == 0
    hard_eng.assert_called_once()
    assert not (root / ".git/hard-eng/challenge").exists()


@pytest.mark.parametrize("source_too", [False, True])
def test_a_skill_submodule_move_beside_a_bump_needs_no_plan_unless_a_source_file_moves_too(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, source_too: bool
) -> None:
    allow_file_protocol(monkeypatch)
    upstream = tmp_path / "upstream"
    init(upstream)
    (upstream / "SKILL.md").write_text("one\n")
    first = commit(upstream, "one").strip()
    (upstream / "SKILL.md").write_text("two\n")
    second = commit(upstream, "two").strip()
    root, _ = changed_project(tmp_path, [])
    pin = ".agents/skill-sources/skill-a"
    git(root, "submodule", "add", "-q", str(upstream), pin)
    git(root, "-C", pin, "checkout", "-q", first)
    base = commit(root, "pin the skill").strip()
    git(root, "-C", pin, "checkout", "-q", second)
    git(root, "add", pin)
    (root / "uv.lock").write_bytes(lock_bytes("uv.lock", 2))
    if source_too:
        (root / "src/app.py").write_text("VALUE = 2\n")
    if source_too:
        with pytest.raises(ValueError, match="applicable PLAN.md"):
            plans.validate_plans(root, base=base)
    else:
        assert plans.validate_plans(root, base=base) == "Complete"


@pytest.mark.parametrize(
    "changed",
    [
        {".vscode/settings.json"},
        {".gitignore"},
        {"package.json", ".vscode/settings.json"},
        {"package.json", "src/app.py"},
    ],
)
def test_a_change_with_a_file_that_holds_no_pin_reads_no_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, changed: set[str]
) -> None:
    """Only a change whose every file may hold a pin pays for the read of its old text."""
    read = Mock(return_value=True)
    monkeypatch.setattr(dependency_versions, "versions_only", read)
    assert not change_size.dependency_bump_needs_no_plan(tmp_path, "HEAD", changed)
    read.assert_not_called()


PIN_FILES = (
    ".hooks/tool_setup.py",
    ".github/hard-eng.yml",
    ".github/workflows/hard-eng.yml",
)


def pin_project(tmp_path: Path, installed: bool) -> tuple[Path, str]:
    """Hard Eng's pin table and workflows beside a lock file large enough that only the bump rule can waive the plan."""
    root = tmp_path / "repo"
    init(root)
    for name in PIN_FILES:
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text((SOURCE / name).read_text())
    (root / "uv.lock").write_text(lock_text(1))
    if installed:
        (root / SOURCE_FILE).write_text("{}\n")
    base = commit(root, "base")
    (root / "uv.lock").write_text(lock_text(2))
    return root, base


def moved_pins(root: Path) -> None:
    mise = TOOL_VERSIONS["mise"]
    rows = [
        ("mise", mise, mise + ".1"),
        ("uv", TOOL_VERSIONS["uv"], TOOL_VERSIONS["uv"] + ".1"),
        (tool_pins.SHELL, SHELL_VERSION, SHELL_VERSION + ".1"),
    ]
    tool_pins.move_pins(root, rows, lambda url: "0" * 64)


def test_a_tool_pin_bump_in_hard_eng_needs_no_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root, base = pin_project(tmp_path, installed=False)
    moved_pins(root)
    assert git(root, "diff", "--name-only").split() == sorted([*PIN_FILES, "uv.lock"])
    assert plans.validate_plans(root, base=base) == "Complete"


@pytest.mark.parametrize(
    "miss",
    ["installed project", "table value that is no pin", "workflow line", "added pin"],
)
def test_a_pin_file_change_beyond_the_pins_still_needs_a_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, miss: str
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root, base = pin_project(tmp_path, installed=miss == "installed project")
    moved_pins(root)
    zizmor = f'    "zizmor": "{TOOL_VERSIONS["zizmor"]}",'
    edits = {
        "table value that is no pin": (PIN_FILES[0], '"uv": "uv",', '"uv": "uvx",'),
        "workflow line": (PIN_FILES[2], "timeout-minutes: 5", "timeout-minutes: 6"),
        "added pin": (PIN_FILES[0], zizmor, f'{zizmor}\n    "zizmorx": "1.0",'),
    }
    if miss in edits:
        name, old, new = edits[miss]
        text = (root / name).read_text()
        assert text.count(old) == 1, (name, old)
        (root / name).write_text(text.replace(old, new))
    with pytest.raises(ValueError, match="applicable PLAN.md"):
        plans.validate_plans(root, base=base)
