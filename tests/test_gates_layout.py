"""An update edits only the parts of `hard-eng.gates.json` that it changes, so a branch that adds to its own list rebases over it."""

import json
import subprocess
from pathlib import Path
from types import ModuleType

import pytest
from conftest import commit, default_policy, git
from gate_config import JsonObject, json_file
from local_stack_setup import write_command
from test_local_stack_setup import PACKAGE, _project
from test_setup import repository

GATES = "hard-eng.gates.json"
HAND = """{
    "version": 1,
    "shared": [
        {"name": "secrets", "command": ["gitleaks", "git"]},
        {"name": "skills",
         "command": ["python3", "-m", "skills"]}
    ],
    "packages": [
        {
            "path": ".",
            "sources": [
                "lib",
                "bin"
            ],
            "checks": [
                { "name": "lint", "command": ["ruff",  "check"] },
                {
                    "name": "tests",
                    "command": [ "pytest", "-q" ],
                    "report": {}
                }
            ]
        }
    ],

    "shipping": {"base": "main", "checks": ["verify"]}
}
"""


def written(root: Path, text: str, config: object) -> str:
    from gates_layout import gates_text

    return gates_text(root, text, config)


def test_a_branch_that_adds_a_list_item_rebases_over_an_update(
    installer: ModuleType, tmp_path: Path
) -> None:
    root = tmp_path
    repository(root)
    (root / "src").mkdir()
    (root / "src/index.js").write_text("export {};\n")
    installer.install(root)
    config = json.loads((root / GATES).read_text())
    config["shipping"] = {**default_policy(), "ui_paths": ["src/a", "src/b"]}
    config["packages"][0]["sources"] = ["src"]
    (root / GATES).write_text(json.dumps(config, indent=2) + "\n")
    commit(root, "a hand layout")
    git(root, "branch", "-M", "main")
    git(root, "switch", "-qc", "long")
    text = (root / GATES).read_text()
    text = text.replace('"src/b"\n', '"src/b",\n      "src/c"\n')
    (root / GATES).write_text(
        text.replace('"sources": [\n', '"sources": [\n        "lib",\n')
    )
    commit(root, "add to two lists")
    git(root, "switch", "-q", "main")
    (root / "web").mkdir()
    (root / "web/package.json").write_text('{"name": "web", "private": true}\n')
    (root / "web/index.js").write_text("export {};\n")
    commit(root, "a second package")
    update = installer.plan_install(root)[0][GATES]
    (root / GATES).write_text(update)
    assert len(json.loads(update)["packages"]) == 2
    commit(root, "update Hard Eng")
    git(root, "switch", "-q", "long")
    rebased = subprocess.run(
        ["git", "rebase", "-q", "main"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    assert rebased.returncode == 0, rebased.stdout
    joined = json.loads((root / GATES).read_text())
    assert joined["shipping"]["ui_paths"] == ["src/a", "src/b", "src/c"]
    assert joined["packages"][0]["sources"] == ["lib", "src"]
    assert len(joined["packages"]) == 2


def test_only_the_changed_part_of_a_hand_layout_changes(tmp_path: Path) -> None:
    config = json.loads(HAND)
    config["shared"].append({"name": "links", "command": ["lychee", "."]})
    config["packages"][0]["checks"][0]["command"].append("--fix")
    config["packages"][0]["checks"][1]["shards"] = 3
    config["packages"][0]["sources"].insert(0, "app")
    config["shipping"]["checks"].append("hard-eng")
    del config["packages"][0]["checks"][1]["report"]
    config["browser"] = {"pages": ["/"]}
    expected = HAND
    for old, new in (
        (
            '"-m", "skills"]}\n',
            (
                '"-m", "skills"]},\n        {\n            "name": "links",\n'
                '            "command": ["lychee", "."]\n        }\n'
            ),
        ),
        ('["ruff",  "check"]', '["ruff",  "check",  "--fix"]'),
        ('"report": {}', '"shards": 3'),
        (
            '                "lib",\n',
            '                "app",\n                "lib",\n',
        ),
        (
            '["verify"]}\n',
            (
                '["verify", "hard-eng"]},\n\n'
                '    "browser": {\n        "pages": ["/"]\n    }\n'
            ),
        ),
    ):
        assert expected.count(old) == 1, old
        expected = expected.replace(old, new)
    assert written(tmp_path, HAND, config) == expected


FORMATTED = """{
  "version": 1,
  "shared": [
    { "name": "secrets", "command": ["gitleaks", "git"] },
    { "name": "dead-code", "command": ["fallow", "--only"] }
  ]
}
"""


@pytest.mark.parametrize(
    ("command", "report"),
    [
        (["fallow", "--only", "--output-file", "reports/dead-code.json"], None),
        (["fallow", "--only"], {"type": "fallow"}),
    ],
    ids=["too wide", "a new object inside"],
)
def test_a_one_line_gate_that_outgrows_its_line_gets_the_written_layout(
    tmp_path: Path, command: list[str], report: JsonObject | None
) -> None:
    config = json.loads(FORMATTED)
    gate = config["shared"][1]
    gate["command"] = command
    if report:
        gate["report"] = report
    text = written(tmp_path, FORMATTED, config)
    assert json.loads(text) == config
    first, rest = text.split('"git"] },\n')
    assert first + '"git"] },\n' == FORMATTED.split('    { "name": "dead')[0]
    expected = json.dumps(gate, indent=2).replace("\n", "\n    ")
    wide = json.dumps(command, indent=2).replace("\n", "\n      ")
    expected = expected.replace(wide, json.dumps(command))
    assert rest == f"    {expected}\n  ]\n}}\n"


def edits(value: object) -> list[object]:
    """The value with each single member removed, doubled, replaced or changed inside."""
    found: list[object] = [None, "text", [], {}, [value], {"held": value}]
    if isinstance(value, dict):
        for key, item in value.items():
            rest = {name: held for name, held in value.items() if name != key}
            found += [rest, {**rest, key: item}, {"first": 1, **value}]
            found += [{**value, key: inner} for inner in edits(item)]
    if isinstance(value, list):
        found += [[1, *value], [*value, {"a": ["b"]}], value[::-1]]
        for at, item in enumerate(value):
            found.append(value[:at] + value[at + 1 :])
            found += [[*value[:at], inner, *value[at + 1 :]] for inner in edits(item)]
    return found


LAYOUTS = {
    "hand": HAND,
    "one item per line": json.dumps(json.loads(HAND), indent=2) + "\n",
    "tabs": json.dumps(json.loads(HAND), indent="\t"),
    "leading commas": '{ "a": 1\n, "b": [ 1\n  , {"c": true}\n  ]\n}\n',
    "colons and brackets in text": '{\n "a:,": ["]", "}:", {"[": "{,"}],\n"b" : {"c:":1 , "d":[ ]}\n}',
}


@pytest.mark.parametrize("text", LAYOUTS.values(), ids=LAYOUTS)
def test_each_edit_of_each_layout_holds_the_new_values(
    tmp_path: Path, text: str
) -> None:
    config = json.loads(text)
    changed = [value for value in edits(config) if isinstance(value, dict)]
    assert len(changed) > 20
    for value in changed:
        made = written(tmp_path, text, value)
        assert json.dumps(json.loads(made)) == json.dumps(value), made
    assert written(tmp_path, text, config) == text


@pytest.mark.parametrize("biome", [False, True])
def test_a_file_in_the_written_layout_stays_in_it(tmp_path: Path, biome: bool) -> None:
    if biome:
        (tmp_path / "biome.json").write_text("{}\n")
    config: JsonObject = json.loads(HAND)
    standard = json_file(tmp_path, config)
    for value in edits(config):
        if isinstance(value, dict):
            whole = json_file(tmp_path, value)
            assert written(tmp_path, standard, value) == whole
            assert written(tmp_path, json.dumps(config), value) == whole


def test_the_update_without_workflow_gates_keeps_the_hand_layout(
    tmp_path: Path,
) -> None:
    from gates_layout import without_workflow_gates

    (tmp_path / GATES).write_text(HAND)
    planned = HAND.replace(
        '"-m", "skills"]}\n',
        '"-m", "skills"]},\n        {"name": "links", "role": "workflows",'
        ' "command": ["x"]}\n',
    )
    changes: dict[str, str | None] = {GATES: planned, ".github/workflows/a.yml": ""}
    assert without_workflow_gates(tmp_path, changes) == HAND


def test_the_local_stack_command_keeps_the_hand_layout(tmp_path: Path) -> None:
    config = _project(tmp_path, "supabase/config.toml")
    (tmp_path / "package.json").write_text(PACKAGE)
    text = json.dumps(config, indent=4).replace('"shared": []', '"shared": [ ]') + "\n"
    (tmp_path / GATES).write_text(text)
    assert write_command(tmp_path) == 0
    made = (tmp_path / GATES).read_text()
    added = '            "hard-eng"'
    assert text.count(added) == 1
    assert made == text.replace(added, f'{added},\n            "local-stack"')
