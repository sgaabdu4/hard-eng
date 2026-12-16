"""A stale pin that the branch added or moved is repaired in this PR; only a pin that the merge base already holds is a baseline repair."""

import json
from pathlib import Path

import pytest
from conftest import commit, git
from dependency_bump import repair_commands
from freshness import Stale, failure_text
from project_files import keeping
from test_freshness import freshness_gate
from test_freshness_cutoff import named

HERE = "in this PR."
BASELINE = "in a separate PR first (baseline repair)."
OLD = "1.0.0"
MOVED = "0.9.0"
SUBMODULE = ".agents/skill-sources/skill-a"
PINNED = "a" * 40
EARLIER = "b" * 40
TARGET = "c" * 40
OFFICIAL_COPY = ".agents/skills/a/references/official/a/SOURCE.json"

LOCKS = {
    "bun": (
        "bun.lock",
        (
            '{\n  "packages": {\n'
            '    "left-pad": ["left-pad@<v>", "", {}, "sha512-x"],\n'
            '    "is-odd": ["is-odd@3.0.1", "", {}, "sha512-y"],\n  }\n}\n'
        ),
    ),
    "dart": (
        "pubspec.lock",
        (
            'packages:\n  http:\n    dependency: "direct main"\n    source: hosted\n'
            '    version: "<v>"\n  lints:\n    dependency: "direct dev"\n'
            '    source: hosted\n    version: "6.0.0"\nsdks:\n  dart: ">=3.0.0 <4.0.0"\n'
        ),
    ),
    "uv": (
        "uv.lock",
        (
            'version = 1\n\n[[package]]\nname = "httpx"\nversion = "<v>"\n\n'
            '[[package]]\nname = "pytest"\nversion = "9.1.1"\n'
        ),
    ),
    "poetry": (
        "poetry.lock",
        (
            '[[package]]\nname = "httpx"\nversion = "<v>"\n\n'
            '[[package]]\nname = "pytest"\nversion = "9.1.1"\n'
        ),
    ),
    "deno": (
        "deno.lock",
        (
            '{\n  "version": "4",\n  "specifiers": {\n'
            '    "jsr:@std/assert@1": "<v>"\n  }\n}\n'
        ),
    ),
}
NAMES = {
    "bun": "left-pad",
    "dart": "http",
    "uv": "httpx",
    "poetry": "httpx",
    "deno": "jsr:@std/assert",
}


def project(root: Path, tool: str) -> Path:
    """Files the repair step of each tool reads, and the report the gate leaves."""
    report = root / "freshness.report"
    report.write_text(f"demo v0.1.0\n└── {NAMES[tool]} v{OLD} (latest: v2.0.0)\n")
    (root / "pyproject.toml").write_text(
        '[project]\nname = "demo"\ndependencies = ["httpx>=1.0"]\n'
    )
    return report


def branch_repo(
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    base_text: str | None,
    head: tuple[str, str],
) -> str:
    """The merge base holds `base_text` in the lock (none when None); the branch commits the head lock when Git tracks a change to it."""
    git(root, "init", "-q")
    git(root, "config", "user.email", "test@example.com")
    git(root, "config", "user.name", "Test")
    lock, text = head
    if base_text is not None:
        (root / lock).write_text(base_text)
    (root / "README.md").write_text("demo\n")
    commit(root, "point")
    git(root, "switch", "-q", "-c", "base")
    (root / "base.txt").write_text("base\n")
    base = commit(root, "base")
    git(root, "switch", "-q", "-")
    (root / lock).write_text(text)
    if git(root, "status", "--porcelain", "--", lock):
        commit(root, "head")
    return base


def message(
    root: Path,
    tool: str,
    stale: list[Stale],
    base: str | None,
    monkeypatch: pytest.MonkeyPatch,
) -> str:
    report = project(root, tool)
    with keeping("references"):
        named(root, base or "", monkeypatch)
        failing = {name for name, _, _ in stale}
        return failure_text(tool, freshness_gate(tool), report, root, stale, failing)


@pytest.mark.parametrize("tool", sorted(LOCKS))
@pytest.mark.parametrize(
    ("base_version", "form"),
    [(OLD, BASELINE), (MOVED, HERE), (None, HERE)],
)
def test_each_tool_names_this_pr_for_a_pin_the_branch_added_or_moved(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    tool: str,
    base_version: str | None,
    form: str,
) -> None:
    lock, template = LOCKS[tool]
    base_text = None if base_version is None else template.replace("<v>", base_version)
    base = branch_repo(
        tmp_path, monkeypatch, base_text, (lock, template.replace("<v>", OLD))
    )
    text = message(tmp_path, tool, [(NAMES[tool], OLD, "2.0.0")], base, monkeypatch)
    assert text.endswith(form)
    assert (BASELINE in text) == (form == BASELINE)


def test_a_submodule_pin_on_the_merge_base_is_a_baseline_repair_and_a_moved_one_is_not(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    git(tmp_path, "init", "-q")
    git(tmp_path, "config", "user.email", "test@example.com")
    git(tmp_path, "config", "user.name", "Test")
    git(
        tmp_path, "update-index", "--add", "--cacheinfo", f"160000,{PINNED},{SUBMODULE}"
    )
    git(tmp_path, "commit", "-qm", "point")
    git(tmp_path, "switch", "-q", "-c", "base")
    (tmp_path / "base.txt").write_text("base\n")
    base = commit(tmp_path, "base")
    git(tmp_path, "switch", "-q", "-")
    report = tmp_path / "freshness.report"
    report.write_text("")
    with keeping("references"):
        named(tmp_path, base, monkeypatch)
        held = failure_text(
            "git",
            freshness_gate("git"),
            report,
            tmp_path,
            [(SUBMODULE, PINNED, TARGET)],
            {SUBMODULE},
        )
        moved = failure_text(
            "git",
            freshness_gate("git"),
            report,
            tmp_path,
            [(SUBMODULE, EARLIER, TARGET)],
            {SUBMODULE},
        )
    assert held.endswith(BASELINE)
    assert moved.endswith(HERE)


def test_a_mixed_failure_names_both_steps_and_the_bump_reads_both(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    lock, template = LOCKS["bun"]
    base = branch_repo(
        tmp_path,
        monkeypatch,
        template.replace("<v>", MOVED),
        (lock, template.replace("<v>", OLD)),
    )
    stale: list[Stale] = [("left-pad", OLD, "2.0.0"), ("is-odd", "3.0.1", "4.0.0")]
    text = message(tmp_path, "bun", stale, base, monkeypatch)
    assert (
        "Run `bun update --latest --minimum-release-age=172800 --ignore-scripts left-pad` in this PR. "
        "Run `bun update --latest --minimum-release-age=172800 --ignore-scripts is-odd` "
        "in a separate PR first (baseline repair)."
    ) in text
    assert repair_commands("Outdated direct dependencies: " + text) == [
        "bun update --latest --minimum-release-age=172800 --ignore-scripts left-pad",
        "bun update --latest --minimum-release-age=172800 --ignore-scripts is-odd",
    ]


def test_with_no_named_base_every_pin_is_a_baseline_repair(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    lock, template = LOCKS["uv"]
    branch_repo(tmp_path, monkeypatch, None, (lock, template.replace("<v>", OLD)))
    text = message(tmp_path, "uv", [("httpx", OLD, "2.0.0")], None, monkeypatch)
    assert text.endswith(BASELINE)


def test_an_official_copy_pin_on_the_merge_base_is_a_baseline_repair_and_a_moved_one_is_not(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    record = tmp_path / OFFICIAL_COPY
    record.parent.mkdir(parents=True)
    record.write_text(json.dumps({"repo": "example/a", "commit": PINNED}))
    (tmp_path / "official_skills.py").write_text("print('synced')\n")
    base = branch_repo(tmp_path, monkeypatch, None, ("README.md", "demo\n"))
    report = tmp_path / "freshness.report"
    report.write_text("")
    with keeping("references"):
        named(tmp_path, base, monkeypatch)
        texts = [
            failure_text(
                "git",
                freshness_gate("git"),
                report,
                tmp_path,
                [(OFFICIAL_COPY, pinned, TARGET)],
                {OFFICIAL_COPY},
            )
            for pinned in (PINNED, EARLIER)
        ]
    assert texts[0].endswith(BASELINE)
    assert texts[1].endswith(HERE)


REAL_BUN_LOCK = (
    '{\n  "lockfileVersion": 1,\n  "workspaces": {\n    "": {\n'
    '      "dependencies": {\n        "is-odd": "<v>",\n      },\n    },\n  },\n'
    '  "packages": {\n'
    '    "is-odd": ["is-odd@<v>", "", { "dependencies": { "is-number": "^4.0.0" } }, '
    '"sha512-OTii=="],\n  }\n}\n'
)
REAL_UV_LOCK = (
    'version = 1\nrequires-python = ">=3.11"\n\n'
    '[[package]]\nname = "pyyaml"\nversion = "6.0.1"\n'
    'source = { registry = "https://pypi.org/simple" }\n'
)


@pytest.mark.parametrize(
    ("tool", "lock", "base_text", "row", "form"),
    [
        pytest.param(
            "bun",
            "bun.lock",
            REAL_BUN_LOCK.replace("<v>", "2.0.0"),
            ("is-odd", "4.0.0", "5.0.0"),
            HERE,
            id="bun-dependency-range",
        ),
        pytest.param(
            "uv",
            "uv.lock",
            REAL_UV_LOCK,
            ("PyYAML", "6.0.1", "6.0.2"),
            BASELINE,
            id="uv-display-name",
        ),
    ],
)
def test_real_lock_lines_give_the_pin_of_the_named_package(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    tool: str,
    lock: str,
    base_text: str,
    row: Stale,
    form: str,
) -> None:
    base = branch_repo(tmp_path, monkeypatch, base_text, (lock, base_text))
    (tmp_path / "pyproject.toml").write_text('[project]\nname = "demo"\n')
    report = tmp_path / "freshness.report"
    report.write_text(f"demo v0.1.0\n└── {row[0]} v{row[1]} (latest: v{row[2]})\n")
    with keeping("references"):
        named(tmp_path, base, monkeypatch)
        text = failure_text(
            tool, freshness_gate(tool), report, tmp_path, [row], {row[0]}
        )
    assert text.endswith(form)


def test_an_untracked_lock_keeps_the_baseline_repair(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (tmp_path / ".gitignore").write_text("pubspec.lock\n")
    lock, template = LOCKS["dart"]
    base = branch_repo(
        tmp_path, monkeypatch, None, (lock, template.replace("<v>", OLD))
    )
    text = message(tmp_path, "dart", [("http", OLD, "2.0.0")], base, monkeypatch)
    assert text.endswith(BASELINE)
