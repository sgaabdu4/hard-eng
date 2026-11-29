"""HE-NO-SWITCH-OFF: Vulture/Deptry switch-off refusal, tool-config parity, self-check and JS tsc template."""

import json
import tomllib
from pathlib import Path

import gate_config
import pytest
import python_dead_code as pdc
import whole_project
from conftest import SOURCE, commit, init


def seed_repo(tmp_path: Path, files: dict[str, str]) -> Path:
    root = tmp_path / "repo"
    root.parent.mkdir(parents=True, exist_ok=True)
    init(root)
    for rel, content in files.items():
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content)
    commit(root, "seed")
    return root


@pytest.mark.parametrize(
    ("command", "expected"),
    [
        (["vulture", "src", "--min-confidence", "61"], "min_confidence"),
        (["vulture", "src", "--min-confidence=80"], "min_confidence"),
        (["uvx", "vulture@latest", "src", "--min-confidence", "100"], "min_confidence"),
        (["vulture", "src", "--make-whitelist"], "make_whitelist"),
        (["vulture", "src", "--ignore-names", "*"], "wildcard"),
        (["vulture", "src", "--ignore-names", "visit_*"], "wildcard"),
        (["vulture", "src", "--ignore-names", "helper?"], "wildcard"),
        (["vulture", "src", "--ignore-names", "[a-z]_fn"], "wildcard"),
        (["vulture", "src", "--ignore-names", "not_an_entry"], "non-entry-point"),
        (["vulture", "src", "--ignore-decorators", "@*"], "wildcard decorator"),
        (["vulture", "src", "--ignore-decorators", "*"], "wildcard decorator"),
        (["vulture", "src", "--ignore-decorators", "@app.*"], "wildcard decorator"),
        (["vulture", "src", "--exclude", "legacy"], "excludes tracked Python file"),
        (["vulture", "src", "--exclude=*legacy*"], "excludes tracked Python file"),
        (["vulture", "src", "--config", "../outside.toml"], "outside the package"),
        (["vulture", "src", "--min-conf", "100"], "unlisted or abbreviated flag"),
        (["vulture", "src", "--make-white"], "unlisted or abbreviated flag"),
        (["vulture", "src", "--conf=../outside.toml"], "unlisted or abbreviated flag"),
        (["vulture", "src", "--ign=foo"], "unlisted or abbreviated flag"),
    ],
)
def test_vulture_gate_command_refuses_switch_offs(
    tmp_path: Path, command: list[str], expected: str
) -> None:
    """HE-NO-SWITCH-OFF: Vulture gate commands refuse confidence raises, whitelists, wildcards and file drops."""
    root = seed_repo(
        tmp_path,
        {
            "src/app.py": "VALUE = 1\n",
            "src/legacy.py": "OLD = 2\n",
        },
    )
    gate: gate_config.Gate = {
        "name": "dead-code",
        "role": "dead-code",
        "command": command,
    }
    with pytest.raises(ValueError, match=f"HE-NO-SWITCH-OFF.*{expected}"):
        gate_config.validate_gate(gate, root, set(), "python")


def test_vulture_gate_allows_valid_confidence_entry_points_decorators_and_exempt_excludes(
    tmp_path: Path,
) -> None:
    """HE-NO-SWITCH-OFF: Vulture accepts confidence <= 60, declared entry points, concrete decorators and exempt excludes."""
    root = seed_repo(
        tmp_path,
        {
            "pyproject.toml": (
                '[project]\nname = "demo"\nversion = "0.1.0"\n\n'
                '[project.scripts]\ndemo = "pkg.cli:run_cli"\n\n'
                '[project.gui-scripts]\ndemo-ui = "pkg.gui:open_gui"\n'
            ),
            ".gitattributes": "src/generated.py linguist-generated=true\n",
            "src/app.py": "VALUE = 1\n",
            "src/generated.py": "GEN = 1\n",
            "docs/conf.py": 'project = "demo"\n',
            ".hooks/hook.py": "HOOK = 1\n",
            "packages/child/pyproject.toml": '[project]\nname = "child"\nversion = "0.1.0"\n',
            "packages/child/uv.lock": "version = 1\n",
            "packages/child/mod.py": "CHILD = 1\n",
        },
    )
    gate: gate_config.Gate = {
        "name": "dead-code",
        "role": "dead-code",
        "command": [
            "uvx",
            "vulture@latest",
            "src",
            "--min-confidence",
            "60",
            "--ignore-names",
            "run_cli,open_gui",
            "--ignore-decorators",
            "@app.route",
            "--exclude",
            "docs,.hooks,packages/child,src/generated.py",
        ],
    }
    gate_config.validate_gate(gate, root, set(), "python")


@pytest.mark.parametrize(
    ("toml_body", "expected"),
    [
        ("min_confidence = 80\n", "min_confidence"),
        ("make_whitelist = true\n", "make_whitelist"),
        ('ignore_names = ["visit_*"]\n', "wildcard"),
        ('ignore_names = ["unused_helper"]\n', "non-entry-point"),
        ('ignore_decorators = ["@*"]\n', "wildcard decorator"),
        ('exclude = ["src/legacy.py"]\n', "excludes tracked Python file"),
    ],
)
def test_pyproject_vulture_switch_offs_fail_whole_project(
    tmp_path: Path, toml_body: str, expected: str
) -> None:
    """HE-NO-SWITCH-OFF: [tool.vulture] switch-offs in pyproject.toml fail whole_project validation."""
    root = seed_repo(
        tmp_path,
        {
            "pyproject.toml": f"[tool.vulture]\n{toml_body}",
            "src/legacy.py": "OLD = 1\n",
        },
    )
    with pytest.raises(ValueError, match=expected):
        whole_project.validate_whole_project(root)


def test_vulture_config_resolution_matches_cli_over_toml_precedence(
    tmp_path: Path,
) -> None:
    root = seed_repo(
        tmp_path,
        {
            "pyproject.toml": (
                '[tool.vulture]\npaths = ["src"]\nmin_confidence = 80\n'
                'exclude = ["legacy"]\nignore_names = ["a"]\n'
            ),
            "custom.toml": '[tool.vulture]\npaths = ["pkg"]\nmin_confidence = 75\n',
            "src/a.py": "X = 1\n",
            "src/legacy/old.py": "Y = 2\n",
            "pkg/b.py": "Z = 3\n",
        },
    )
    from_toml = pdc.resolve_vulture_config(root, [])
    assert from_toml["min_confidence"] == 80
    assert from_toml["paths"] == ["src"]
    assert pdc.vulture_scanned_files(root, from_toml) == ["src/a.py"]

    overridden = pdc.resolve_vulture_config(
        root, ["--min-confidence", "60", "--exclude", "none", "--", "pkg"]
    )
    assert overridden["min_confidence"] == 60
    assert overridden["paths"] == ["pkg"]
    assert pdc.vulture_scanned_files(root, overridden) == ["pkg/b.py"]

    custom = pdc.resolve_vulture_config(root, ["--config", "custom.toml"])
    assert custom["min_confidence"] == 75
    assert custom["paths"] == ["pkg"]


@pytest.mark.parametrize(
    ("command", "expected"),
    [
        (["deptry", ".", "--ignore", "DEP001,DEP002"], "ignores deptry rules"),
        (["deptry", ".", "-i", "DEP003"], "ignores deptry rules"),
        (["deptry", ".", "-iDEP001"], "ignores deptry rules"),
        (["deptry", ".", "-viDEP002"], "ignores deptry rules"),
        (["deptry", ".", "-vi", "DEP002"], "ignores deptry rules"),
        (["deptry", ".", "--ignore=DEP004"], "ignores deptry rules"),
        (
            ["deptry", ".", "--per-rule-ignores", "DEP001=foo|bar"],
            "per_rule_ignores",
        ),
        (["deptry", ".", "-pri", "DEP002=pkg"], "per_rule_ignores"),
        (["deptry", ".", "-pri=DEP001=foo"], "per_rule_ignores"),
        (["deptry", ".", "--exclude", "^src/"], "deptry exclude"),
        (["deptry", ".", "-e", "src"], "deptry exclude"),
        (["deptry", ".", "-esrc"], "deptry exclude"),
        (["deptry", ".", "-ve^src/"], "deptry exclude"),
        (["deptry", ".", "-ee=^src/"], "deptry extend_exclude"),
        (
            ["deptry", ".", "--extend-exclude", "^src/app\\.py$"],
            "deptry extend_exclude",
        ),
        (
            ["deptry", ".", "--extend-exclude", r".*app\.py\z"],
            "deptry extend_exclude",
        ),
        (
            ["deptry", ".", "--extend-exclude", r"(?-u)src"],
            "unreadable deptry regex",
        ),
        (["deptry", ".", "--exclude", "[unclosed"], "unreadable deptry regex"),
        (["deptry", ".", "-vx"], "unlisted flag"),
        (["deptry", ".", "--bogus"], "unlisted flag"),
        (["deptry", ".", "-ee", "^src/"], "deptry extend_exclude"),
        (
            [
                "uv",
                "run",
                "--no-sync",
                "--with",
                "deptry",
                "--refresh-package",
                "deptry",
                "deptry",
                ".",
                "--ignore",
                "DEP002",
            ],
            "ignores deptry rules",
        ),
        (["deptry", ".", "--config", "../outside.toml"], "outside the package"),
    ],
)
def test_deptry_gate_command_refuses_switch_offs(
    tmp_path: Path, command: list[str], expected: str
) -> None:
    """HE-NO-SWITCH-OFF: Deptry gate commands refuse rule ignores and source-dropping excludes."""
    root = seed_repo(
        tmp_path,
        {
            "src/app.py": "import os\n",
            "tests/test_app.py": "import os\n",
            "setup.py": "X = 1\n",
        },
    )
    gate: gate_config.Gate = {
        "name": "dependencies",
        "role": "dependencies",
        "command": command,
    }
    with pytest.raises(ValueError, match=f"HE-NO-SWITCH-OFF.*{expected}"):
        gate_config.validate_gate(gate, root, set(), "python")


@pytest.mark.parametrize(
    ("toml_body", "expected"),
    [
        ('ignore = ["DEP001"]\n', "ignores deptry rules"),
        ('[tool.deptry.per_rule_ignores]\nDEP002 = ["yaml"]\n', "per_rule_ignores"),
        ('exclude = ["src"]\n', "deptry exclude"),
        ('extend_exclude = ["^src/app\\\\.py$"]\n', "deptry extend_exclude"),
        ('extend_exclude = [".*app\\\\.py\\\\z"]\n', "deptry extend_exclude"),
        ('extend_exclude = ["(?-u)src"]\n', "unreadable deptry regex"),
    ],
)
def test_pyproject_deptry_switch_offs_fail_whole_project(
    tmp_path: Path, toml_body: str, expected: str
) -> None:
    """HE-NO-SWITCH-OFF: [tool.deptry] switch-offs in pyproject.toml fail whole_project validation."""
    header = "" if toml_body.startswith("[") else "[tool.deptry]\n"
    root = seed_repo(
        tmp_path,
        {
            "pyproject.toml": f"{header}{toml_body}",
            "src/app.py": "import os\n",
        },
    )
    with pytest.raises(ValueError, match=expected):
        whole_project.validate_whole_project(root)


def test_deptry_preserves_hard_eng_and_library_layouts(tmp_path: Path) -> None:
    """HE-NO-SWITCH-OFF: Deptry allows benign flags, default excludes, Sphinx docs, .hooks/.agents and known_first_party."""
    root = seed_repo(
        tmp_path,
        {
            "pyproject.toml": (
                '[project]\nname = "libdemo"\nversion = "0.1.0"\n\n'
                "[tool.deptry]\n"
                "extend_exclude = ['^\\.agents/skill-sources/', '^docs(/|$)']\n"
                'known_first_party = ["libdemo"]\n'
            ),
            "src/libdemo/__init__.py": "VERSION = '1'\n",
            "src/libdemo/core.py": "X = 1\n",
            "docs/conf.py": 'project = "libdemo"\n',
            "tests/test_core.py": "X = 1\n",
            "setup.py": "X = 1\n",
            ".agents/skill-sources/ext.py": "X = 1\n",
            ".hooks/runner.py": "X = 1\n",
        },
    )
    gate: gate_config.Gate = {
        "name": "dependencies",
        "role": "dependencies",
        "command": [
            "deptry",
            ".",
            "--extend-exclude",
            r"(^|/)\.(hooks|agents)(/|$)",
            "--ignore-notebooks",
            "--no-ansi",
        ],
    }
    gate_config.validate_gate(gate, root, set(), "python")
    whole_project.validate_whole_project(root)

    cfg = pdc.resolve_deptry_config(root, ["."])
    assert pdc.deptry_scanned_files(root, cfg) == [
        ".hooks/runner.py",
        "src/libdemo/__init__.py",
        "src/libdemo/core.py",
    ]


def test_hard_eng_self_check_has_zero_dead_code_or_switch_off_findings() -> None:
    pyproject = (SOURCE / "pyproject.toml").read_text()
    assert pdc.settings_switch_offs(SOURCE, "pyproject.toml", pyproject) == []
    texts = whole_project.text_files(SOURCE)
    assert pdc.dead_code_hits(SOURCE, texts) == []
    gates = json.loads((SOURCE / "hard-eng.gates.json").read_text())
    for gate in gates["packages"][0]["checks"]:
        pdc.validate_dead_code_command(gate["command"], SOURCE, gate.get("role"))
    assert (
        "python_dead_code"
        in tomllib.loads(pyproject)["tool"]["deptry"]["known_first_party"]
    )


def test_javascript_template_enables_unreachable_code_and_unused_label_checks() -> None:
    template = json.loads(
        (SOURCE / ".agents/skills/he/templates/hard-eng.javascript.json").read_text()
    )
    types_gate = next(
        gate
        for gate in template["packages"][0]["checks"]
        if gate.get("role") == "types"
    )
    cmd = types_gate["command"]
    assert cmd[cmd.index("--allowUnreachableCode") + 1] == "false"
    assert cmd[cmd.index("--allowUnusedLabels") + 1] == "false"
