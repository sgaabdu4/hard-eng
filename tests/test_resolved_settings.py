"""The full check judges what Ruff prints as its settings, so the spelling of a setting does not matter."""

import json
import os
import sys
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from types import ModuleType

import pytest
from conftest import commit, configure, git, init, ready_plan
from conftest import gate as command_gate
from gate_config import Gate, Group
from project_files import KEPT, keeping
from resolved_settings import validate_resolved

COMPLEXITY = [
    "uvx",
    "ruff@latest",
    "check",
    ".",
    "--select",
    "C901,PLR0912,PLR0915",
    "--config",
    "lint.mccabe.max-complexity = 10",
    "--config",
    "lint.pylint.max-branches = 12",
    "--config",
    "lint.pylint.max-statements = 50",
]


def groups(command: list[str], role: str) -> list[Group]:
    gate: Gate = {"name": role, "role": role, "command": command}
    return [{"path": ".", "checks": [gate]}]


def project(tmp_path: Path, settings: str) -> Path:
    root = tmp_path / "repo"
    tmp_path.mkdir(parents=True, exist_ok=True)
    init(root)
    (root / "pyproject.toml").write_text(settings)
    (root / "main.py").write_text("x = 1\n")
    (root / "src").mkdir()
    (root / "src/a.py").write_text("x = 1\n")
    commit(root, "baseline")
    return root


@pytest.mark.parametrize(
    ("settings", "reason"),
    [
        ('[tool.ruff.lint]\nselect = ["E"]\n', r"lacks \d+ of Ruff's default rules"),
        ('[tool.ruff]\nextend-exclude = ["src"]\n', r"does not check src/a\.py"),
        ('[tool.ruff.lint]\nper-file-ignores = {"a.py" = ["F"]}\n', "per_file_ignores"),
        (
            '[tool.ruff.lint]\nexclude = ["src"]\n',
            "linter.exclude differs from Ruff's default",
        ),
        ('[tool.ruff]\nexclude = ["src"]\n', r"does not check src/a\.py"),
    ],
)
def test_a_lint_gate_whose_resolved_settings_narrow_the_rules_is_refused(
    tmp_path: Path, settings: str, reason: str
) -> None:
    """HE-NO-SWITCH-OFF: Ruff's printed settings show a dropped rule or a skipped file, in any spelling."""
    root = project(tmp_path, settings)
    with pytest.raises(ValueError, match=rf"HE-NO-SWITCH-OFF[\s\S]*{reason}"):
        validate_resolved(
            root, groups(["uvx", "ruff@latest", "check", "."], "lint"), 900
        )


@pytest.mark.parametrize(
    "settings",
    [
        "",
        '[tool.ruff.lint]\nselect = ["ALL"]\n',
        '[tool.ruff.lint]\nextend-select = ["I"]\n',
        "[tool.ruff.lint]\nextend-select = []\n",
    ],
)
def test_a_lint_gate_that_keeps_the_default_rules_passes(
    tmp_path: Path, settings: str
) -> None:
    root = project(tmp_path, settings)
    validate_resolved(root, groups(["uvx", "ruff@latest", "check", "."], "lint"), 900)


def test_a_complexity_gate_keeps_the_limits_of_the_template(tmp_path: Path) -> None:
    """HE-NO-SWITCH-OFF: a raised limit in the settings file shows in the printed settings unless the gate sets it."""
    root = project(tmp_path, "[tool.ruff.lint.mccabe]\nmax-complexity = 99\n")
    open_gate = ["uvx", "ruff@latest", "check", ".", "--select", "C901,PLR0912,PLR0915"]
    with pytest.raises(
        ValueError, match=r"linter.mccabe.max_complexity is \['99'\], above the limit"
    ):
        validate_resolved(root, groups(open_gate, "complexity"), 900)
    validate_resolved(root, groups(COMPLEXITY, "complexity"), 900)


def test_a_complexity_gate_that_drops_a_rule_is_refused(tmp_path: Path) -> None:
    root = project(tmp_path, "")
    narrow = [*COMPLEXITY[:4], "--select", "C901", *COMPLEXITY[6:]]
    with pytest.raises(
        ValueError, match=r"lacks 2 of the complexity rules: PLR0912, PLR0915"
    ):
        validate_resolved(root, groups(narrow, "complexity"), 900)


def refused(tmp_path: Path, settings: str, reason: str) -> None:
    root = project(tmp_path, settings)
    with pytest.raises(ValueError, match=rf"HE-NO-SWITCH-OFF[\s\S]*{reason}"):
        validate_resolved(
            root, groups(["uvx", "ruff@latest", "check", "."], "lint"), 900
        )


FINDING_CHANGING = [
    ("[tool.ruff]\nfix = true\n", "fix"),
    ("[tool.ruff]\nfix-only = true\n", "fix_only"),
    ('[tool.ruff]\nextension = {"py" = "ipynb"}\n', "linter.extension"),
    ('[tool.ruff.lint]\ntask-tags = ["NEVER"]\n', "task_tags"),
    ("[tool.ruff.lint.flake8-copyright]\nmin-file-size = 100000\n", "min_file_size"),
    (
        '[project]\nname = "x"\nversion = "0"\nrequires-python = ">=3.12"\n[tool.ruff]\ntarget-version = "py37"\n',
        "target version",
    ),
    (
        '[project]\nname = "x"\nversion = "0"\nrequires-python = ">=3.10"\n[tool.ruff.per-file-target-version]\n"scripts/*.py" = "py37"\n',
        "per-file target version",
    ),
    (
        '[project]\nname = "x"\nversion = "0"\nrequires-python = ">=3.10"\n[tool.ruff]\ntarget-version = "py313"\n',
        "target version 3.13 is above",
    ),
    (
        '[project]\nname = "x"\nversion = "0"\nrequires-python = ">=3.10"\n[tool.ruff.per-file-target-version]\n"scripts/*.py" = "py313"\n',
        "per-file target version 3.13 is above",
    ),
]


@pytest.mark.parametrize(("settings", "reason"), FINDING_CHANGING)
def test_a_setting_that_changes_which_findings_ruff_reports_is_not_free(
    tmp_path: Path, settings: str, reason: str
) -> None:
    """HE-NO-SWITCH-OFF: a key is free only when it cannot change the findings or the exit code."""
    refused(tmp_path, settings, reason)


@pytest.mark.parametrize(
    "settings",
    [
        '[project]\nname = "x"\nversion = "0"\nrequires-python = ">=3.12"\n[tool.ruff]\ntarget-version = "py312"\n',
        "[tool.ruff]\nline-length = 88\n",
        '[tool.ruff.lint]\nselect = ["ALL"]\n[tool.ruff]\nline-length = 60\n',
        "[tool.ruff]\nline-length = 120\n",
        '[tool.ruff]\nline-length = 100\n[tool.ruff.lint]\nextend-select = ["E501"]\n',
    ],
)
def test_a_setting_that_can_only_add_findings_passes(
    tmp_path: Path, settings: str
) -> None:
    root = project(tmp_path, settings)
    validate_resolved(root, groups(["uvx", "ruff@latest", "check", "."], "lint"), 900)


MESSAGE = "Use a precise type instead of Any"


def banned(*names: str, message: str = MESSAGE) -> list[str]:
    entries = ", ".join(f'"{name}" = {{msg = "{message}"}}' for name in names)
    return ["--config", f"lint.flake8-tidy-imports.banned-api = {{{entries}}}"]


BANNED = banned("typing.Any", "typing_extensions.Any")
ANNOTATIONS = [
    "uvx",
    "ruff@latest",
    "check",
    ".",
    "--select",
    "ANN,TID251,RUF017,ASYNC210",
    "--config",
    "lint.flake8-annotations.ignore-fully-untyped = false",
    *BANNED,
]


@pytest.mark.parametrize(
    "select", ["ANN001", "ANN", "ANN,TID251,RUF017", "E", "ANN,RUF017,ASYNC210"]
)
def test_an_annotations_gate_that_drops_a_rule_of_its_set_is_refused(
    tmp_path: Path, select: str
) -> None:
    """HE-NO-SWITCH-OFF: the annotations gate keeps every rule of the template set, as lint keeps Ruff's defaults."""
    root = project(tmp_path, "")
    command = [*ANNOTATIONS[:5], select, *ANNOTATIONS[6:]]
    with pytest.raises(ValueError, match=r"lacks \d+ of the annotation rules"):
        validate_resolved(root, groups(command, "annotations"), 900)


@pytest.mark.parametrize("select", ["ANN,TID251,RUF017,ASYNC210", "ALL"])
def test_an_annotations_gate_that_keeps_its_set_passes(
    tmp_path: Path, select: str
) -> None:
    root = project(tmp_path, "")
    command = [*ANNOTATIONS[:5], select, *ANNOTATIONS[6:]]
    validate_resolved(root, groups(command, "annotations"), 900)


@pytest.mark.parametrize("kept", [(), ("typing.Any",), ("typing_extensions.Any",)])
def test_an_annotations_gate_must_keep_every_banned_api_entry(
    tmp_path: Path, kept: tuple[str, ...]
) -> None:
    root = project(tmp_path, "")
    command = [*ANNOTATIONS[:8], *(banned(*kept) if kept else [])]
    with pytest.raises(ValueError, match=r"banned_api"):
        validate_resolved(root, groups(command, "annotations"), 900)
    validate_resolved(root, groups(ANNOTATIONS, "annotations"), 900)


def template_annotations() -> list[str]:
    import json

    from conftest import SOURCE

    template = json.loads(
        (SOURCE / ".agents/skills/he/templates/hard-eng.python.json").read_text()
    )
    return next(
        gate["command"]
        for gate in template["packages"][0]["checks"]
        if gate["role"] == "annotations"
    )


def test_the_banned_api_lines_are_the_ones_of_the_template() -> None:
    command = template_annotations()
    assert command[command.index("--config") :][2:] == BANNED


@pytest.mark.parametrize("module", ["typing", "typing_extensions"])
def test_the_template_annotations_gate_bans_each_any_for_real(
    tmp_path: Path, module: str
) -> None:
    """HE-NO-SWITCH-OFF: real Ruff runs the template's own words and fails on each banned `Any`, not only the first entry."""
    import subprocess

    command = ["uvx", *template_annotations()]
    (tmp_path / "a.py").write_text(
        f"from {module} import Any\n\n\ndef f(x: dict[str, Any]) -> None:\n    return None\n"
    )
    done = subprocess.run(
        command, cwd=tmp_path, capture_output=True, text=True, check=False, timeout=900
    )
    assert done.returncode == 1
    assert f"{module}.Any` is banned" in done.stdout


def test_the_banned_api_message_is_free_and_only_the_entries_count(
    tmp_path: Path,
) -> None:
    """The message text changes no finding, so a project may word it: each template entry must be present by name."""
    root = project(tmp_path, "")
    command = [
        *ANNOTATIONS[:8],
        *banned("typing.Any", "typing_extensions.Any", message="Name the type"),
    ]
    validate_resolved(root, groups(command, "annotations"), 900)


FALLOW_SCAN = [
    "fallow",
    "--only",
    "dead-code,dupes,health",
    "--max-file-size",
    "0",
    "--fail-on-issues",
    "--format",
    "json",
    "--output-file",
    "coverage/fallow.json",
]
HEALTH = ["fallow", "health", "--fail-on-issues"]
UNREADABLE = ["fallow", "health", "&&", "echo", "done"]
DECIMATE_SCAN = [
    "dart-decimate",
    "check",
    ".",
    "--threshold",
    "0",
    "--strict",
    "--format",
    "json",
]


def scan_group(command: list[str], role: str, language: str) -> tuple[Group, Gate]:
    gate: Gate = {"name": "scan", "role": role, "command": command}
    return {"path": ".", "language": language, "checks": [gate]}, gate


def nothing(*_arguments: object) -> None:
    return None


def no_hits(*_arguments: object) -> list[str]:
    return []


def no_defaults(*_arguments: object) -> dict[str, object]:
    return {}


def other_kind(*_arguments: object) -> str:
    return "other"


def fallow_alone(*_arguments: object) -> list[str]:
    return ["fallow"]


def always(*_arguments: object) -> bool:
    return True


@pytest.mark.parametrize(
    ("command", "role", "fallow", "decimate"),
    [
        pytest.param(FALLOW_SCAN, "dead-code-duplicates", FALLOW_SCAN, "unreadable"),
        pytest.param(HEALTH, "dead-code-duplicates", HEALTH, "unreadable"),
        pytest.param(
            ["bunx", "fallow@3.59.0", *HEALTH[1:]],
            "dead-code-duplicates",
            HEALTH,
            "unreadable",
        ),
        pytest.param(DECIMATE_SCAN, "dead-code-duplicates", None, "judged"),
        pytest.param(DECIMATE_SCAN, "boundaries", None, "other"),
        pytest.param(
            ["dart-decimate", "check", "other"], "dead-code-duplicates", None, "folder"
        ),
        pytest.param(
            ["dart-decimate", "json", "."], "dead-code-duplicates", None, "subcommand"
        ),
        pytest.param(COMPLEXITY, "complexity", None, "unreadable"),
    ],
)
def test_one_decider_answers_whether_the_judge_compares_a_gate_with_the_limits(
    tmp_path: Path,
    command: list[str],
    role: str,
    fallow: list[str] | None,
    decimate: str,
) -> None:
    import resolved_settings

    names = ("fallow_invocation", "decimate_kind")
    assert [name for name in names if not hasattr(resolved_settings, name)] == []
    assert resolved_settings.fallow_invocation(command, tmp_path) == fallow
    assert resolved_settings.decimate_kind(command, role) == decimate


def test_the_task_builders_and_the_start_judge_ask_the_one_decider(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import resolved_settings

    judged: list[Gate | None] = []

    def judge(
        _root: Path,
        _groups: list[Group],
        _timeout: float,
        _every: list[Group] | None = None,
        only: Gate | None = None,
    ) -> None:
        judged.append(only)

    monkeypatch.setattr(resolved_settings, "validate_resolved", judge)
    fallow = scan_group(HEALTH, "dead-code-duplicates", "javascript")
    dart = scan_group(DECIMATE_SCAN, "dead-code-duplicates", "dart")
    monkeypatch.setattr(resolved_settings, "fallow_invocation", nothing, raising=False)
    monkeypatch.setattr(resolved_settings, "decimate_kind", other_kind, raising=False)
    with ThreadPoolExecutor(1) as pool:
        defaults = resolved_settings.Defaults(pool, tmp_path, 900)
        built = [
            *resolved_settings.fallow_tasks(
                (tmp_path, [fallow[0]], *fallow), defaults, 900
            ),
            *resolved_settings.decimate_tasks(
                (tmp_path, [dart[0]], *dart), defaults, 900
            ),
        ]
    assert built == []
    plain = scan_group(["python3", "-c", "pass"], "lint", "python")
    monkeypatch.setattr(resolved_settings, "fallow_invocation", fallow_alone)
    resolved_settings.judge_before_run(tmp_path, *plain, [plain[0]], 900)
    assert judged == [plain[1]]


def test_fallow_tasks_still_raises_for_an_unreadable_command(tmp_path: Path) -> None:
    from resolved_settings import Defaults, fallow_tasks

    group, gate = scan_group(UNREADABLE, "dead-code-duplicates", "javascript")
    with (
        ThreadPoolExecutor(1) as pool,
        pytest.raises(ValueError, match=r"the gate holds"),
    ):
        fallow_tasks(
            (tmp_path, [group], group, gate), Defaults(pool, tmp_path, 900), 900
        )


def test_judge_before_run_still_judges_nothing_for_an_unreadable_command(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import resolved_settings

    judged: list[tuple[object, ...]] = []

    def judge(*arguments: object) -> None:
        judged.append(arguments)

    monkeypatch.setattr(resolved_settings, "validate_resolved", judge)
    group, gate = scan_group(UNREADABLE, "dead-code-duplicates", "javascript")
    resolved_settings.judge_before_run(tmp_path, group, gate, [group], 900)
    assert judged == []


@pytest.mark.parametrize(
    ("command", "reason"),
    [
        pytest.param(
            ["bun", "run", "dd"],
            r"not one `dart-decimate` command",
            id="unreadable Dart scan",
        ),
        pytest.param(
            ["dart-decimate", "json", ".", "--strict"],
            r"subcommand json",
            id="wrong subcommand",
        ),
        pytest.param(
            ["dart-decimate", "check", "other"],
            r"scans `other`, not the gate folder",
            id="other folder",
        ),
        pytest.param(
            [*DECIMATE_SCAN, "--max-cognitive", "99"],
            r"option --max-cognitive",
            id="option hits",
        ),
    ],
)
def test_each_refusal_path_of_a_dart_scan_still_stops_before_the_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, command: list[str], reason: str
) -> None:
    import resolved_settings

    monkeypatch.setattr(resolved_settings, "decimate_hits", no_hits)
    monkeypatch.setattr(resolved_settings, "_cached_defaults", no_defaults)
    script = " ".join(["env", "CI=1", *DECIMATE_SCAN, "--file", "lib/main.dart"])
    (tmp_path / "package.json").write_text(json.dumps({"scripts": {"dd": script}}))
    group, gate = scan_group(command, "dead-code-duplicates", "dart")
    with pytest.raises(ValueError, match=rf"HE-NO-SWITCH-OFF[\s\S]*{reason}"):
        resolved_settings.judge_before_run(tmp_path, group, gate, [group], 900)


STAND_IN = "Hard Eng limits, stand-in: value 1."


def stand_in(*_arguments: object) -> list[str]:
    return [STAND_IN]


def committed_ready_change(root: Path, completed_plan: str) -> None:
    git(root, "config", "user.name", "Fixture")
    git(root, "config", "user.email", "fixture@example.invalid")
    commit(root, "base")
    (root / "PLAN.md").write_text(ready_plan(completed_plan) + "\nMore words.\n")


@pytest.mark.parametrize(
    ("options", "code", "printed"),
    [
        pytest.param(["--plan-stage", "Ready"], "pass", True, id="ready"),
        pytest.param(["--plan-stage", "Ready", "--quick"], "pass", False, id="quick"),
        pytest.param(["--plan-stage", "Ready", "--static"], "pass", False, id="static"),
        pytest.param(
            ["--plan-stage", "Ready", "--gate", "verify"], "pass", False, id="gate"
        ),
        pytest.param(
            ["--plan-stage", "Ready", "--shard", "rest"], "pass", False, id="shard"
        ),
        pytest.param([], "pass", False, id="stage from the plan file"),
        pytest.param(
            ["--plan-stage", "Ready"], "raise SystemExit(1)", False, id="failed"
        ),
    ],
)
def test_only_a_passing_ready_check_without_a_narrowing_option_prints_the_limits(
    runner: ModuleType,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    completed_plan: str,
    options: list[str],
    code: str,
    printed: bool,
) -> None:
    import resolved_settings

    monkeypatch.setattr(resolved_settings, "limit_lines", stand_in, raising=False)
    configure(tmp_path, [command_gate("verify", code, role="lint")])
    committed_ready_change(tmp_path, completed_plan)
    monkeypatch.setattr(
        sys, "argv", ["hard-eng.py", "check", "--base", "HEAD", *options]
    )
    assert runner.main() == (0 if code == "pass" else 1)
    lines = capsys.readouterr().out.splitlines()
    assert lines.count(STAND_IN) == (1 if printed else 0)


FALLOW_LINE = "Hard Eng limits, Fallow health: health.maxCyclomatic 20, health.maxCognitive 15, health.maxCrap 30, health.maxUnitSize 60. A CRAP score equal to health.maxCrap fails."
DECIMATE_LINE = "Hard Eng limits, Decimate: health.max_cyclomatic 20, health.max_cognitive 15, health.max_unit_size 60, health.max_crap 30, dupes.min_tokens 50, dupes.min_lines 5, dupes.min_occurrences 2, dupes.threshold 0. A CRAP score equal to health.max_crap fails."
JS = ("javascript", "dead-code-duplicates")
DART = ("dart", "dead-code-duplicates")


def short_sentences(lines: list[str]) -> bool:
    return all(
        len(sentence.split()) <= 20
        for line in lines
        for sentence in line.split(" (gates: ")[0].split(". ")
    )


@pytest.mark.parametrize(
    ("gates", "lines"),
    [
        pytest.param([(HEALTH, JS)], [FALLOW_LINE], id="health with no report"),
        pytest.param([(FALLOW_SCAN, JS)], [FALLOW_LINE], id="template scan"),
        pytest.param(
            [(["bunx", "fallow@3.59.0", *HEALTH[1:]], JS)], [FALLOW_LINE], id="bunx"
        ),
        pytest.param(
            [(HEALTH, JS), (FALLOW_SCAN, JS)], [FALLOW_LINE], id="two equal gates"
        ),
        pytest.param([(DECIMATE_SCAN, DART)], [DECIMATE_LINE], id="decimate scan"),
        pytest.param(
            [(DECIMATE_SCAN, DART), (DECIMATE_SCAN, DART), (HEALTH, JS)],
            [FALLOW_LINE, DECIMATE_LINE],
            id="both kinds",
        ),
        pytest.param(
            [(["dart-decimate", "json", "."], DART)], [], id="refused subcommand"
        ),
        pytest.param(
            [(["dart-decimate", "check", "other"], DART)], [], id="refused folder"
        ),
        pytest.param([(DECIMATE_SCAN, ("dart", "boundaries"))], [], id="boundary scan"),
        pytest.param([(UNREADABLE, JS)], [], id="unreadable command"),
        pytest.param([], [], id="no gate"),
    ],
)
def test_a_gate_that_the_judge_compares_with_the_limits_gets_the_line_of_its_kind(
    tmp_path: Path,
    gates: list[tuple[list[str], tuple[str, str]]],
    lines: list[str],
) -> None:
    import resolved_settings

    chosen: list[Group] = [
        scan_group(command, role, language)[0] for command, (language, role) in gates
    ]
    for index, group in enumerate(chosen):
        group["path"] = f"package{index}"
    assert resolved_settings.limit_lines(tmp_path, chosen, []) == lines
    assert short_sentences(lines)


LINT = [*COMPLEXITY[:4], "--extend-select", *COMPLEXITY[5:]]
LIMITS = "lint.mccabe.max-complexity 10, lint.pylint.max-branches 12, lint.pylint.max-statements 50."
EIGHT = "lint.mccabe.max-complexity 8"
SETTINGS_EIGHT = "[tool.ruff.lint.mccabe]\nmax-complexity = 8\n"
SETTINGS_NINE = "[tool.ruff.lint.mccabe]\nmax-complexity = 9\n"
TWO_PACKAGES = {"a/a.py": "x = 1\n", "b/a.py": "x = 1\n"}
PACKAGE = {"pkg/pyproject.toml": SETTINGS_EIGHT, "pkg/a.py": "x = 1\n"}
READY = ("Ready", None, None)


@pytest.mark.parametrize(
    ("settings", "files", "gates", "lines"),
    [
        pytest.param(
            "",
            {},
            [(".", "lint", LINT), (".", "complexity", COMPLEXITY)],
            [f"Hard Eng limits, Ruff: {LIMITS}"],
            id="equal values",
        ),
        pytest.param(
            "",
            {},
            [(".", "lint", [*COMPLEXITY[:4], "--extend-select", "C90"])],
            ["Hard Eng limits, Ruff: lint.mccabe.max-complexity 10."],
            id="prefix selects one rule",
        ),
        pytest.param(
            "",
            {},
            [(".", "lint", [*COMPLEXITY[:4], "--extend-select=ALL"])],
            [f"Hard Eng limits, Ruff: {LIMITS}"],
            id="all rules",
        ),
        pytest.param(
            "",
            {},
            [(".", "lint", COMPLEXITY[:4]), (".", "annotations", ANNOTATIONS)],
            [],
            id="no complexity rule selected",
        ),
        pytest.param(
            SETTINGS_EIGHT,
            {},
            [(".", "lint", LINT[:6])],
            [
                f"Hard Eng limits, Ruff: {EIGHT}, lint.pylint.max-branches 12, lint.pylint.max-statements 50."
            ],
            id="value from the settings file",
        ),
        pytest.param(
            "",
            PACKAGE,
            [
                (".", "complexity", COMPLEXITY),
                ("pkg", "lint", [*COMPLEXITY[:4], "--extend-select", "C901"]),
            ],
            [
                f"Hard Eng limits, Ruff: {LIMITS[:-1]} (gates: complexity (.)).",
                f"Hard Eng limits, Ruff: {EIGHT} (gates: lint (pkg)).",
            ],
            id="different values name their gates",
        ),
        pytest.param(
            "",
            PACKAGE,
            [
                (".", "lint", [*COMPLEXITY[:4], "--extend-select", "C901"]),
                ("pkg", "lint", [*COMPLEXITY[:4], "--extend-select", "C901"]),
            ],
            [
                "Hard Eng limits, Ruff: lint.mccabe.max-complexity 10 (gates: lint (.)).",
                f"Hard Eng limits, Ruff: {EIGHT} (gates: lint (.), lint (pkg)).",
            ],
            id="one gate under two settings files",
        ),
        pytest.param(
            "",
            {
                "services/api/pyproject.toml": SETTINGS_EIGHT,
                "services/api/a.py": "x = 1\n",
                "tools/api/pyproject.toml": SETTINGS_NINE,
                "tools/api/a.py": "x = 1\n",
            },
            [
                ("services/api", "lint", [*COMPLEXITY[:4], "--extend-select", "C901"]),
                ("tools/api", "lint", [*COMPLEXITY[:4], "--extend-select", "C901"]),
            ],
            [
                f"Hard Eng limits, Ruff: {EIGHT} (gates: lint (services/api)).",
                "Hard Eng limits, Ruff: lint.mccabe.max-complexity 9 (gates: lint (tools/api)).",
            ],
            id="same last folder name",
        ),
        pytest.param(
            "",
            TWO_PACKAGES,
            [
                ("a", "lint", LINT),
                ("a", "complexity", COMPLEXITY),
                ("b", "lint", LINT),
                ("b", "complexity", COMPLEXITY),
            ],
            [f"Hard Eng limits, Ruff: {LIMITS}"],
            id="two packages, one value set",
        ),
        pytest.param(
            "",
            {**TWO_PACKAGES, "c/pyproject.toml": SETTINGS_EIGHT, "c/a.py": "x = 1\n"},
            [
                ("a", "lint", LINT),
                ("a", "complexity", COMPLEXITY),
                ("b", "lint", LINT),
                ("b", "complexity", COMPLEXITY),
                ("c", "lint", [*COMPLEXITY[:4], "--extend-select", COMPLEXITY[5]]),
                ("c", "complexity", COMPLEXITY),
            ],
            [
                f"Hard Eng limits, Ruff: {LIMITS[:-1]} (gates: complexity (a), complexity (b), complexity (c), lint (a), lint (b)).",
                f"Hard Eng limits, Ruff: {EIGHT}, lint.pylint.max-branches 12, lint.pylint.max-statements 50 (gates: lint (c)).",
            ],
            id="three packages, two value sets",
        ),
        pytest.param(
            "",
            {},
            [
                (
                    ".",
                    "complexity",
                    [*COMPLEXITY[:4], "--select=C901,PLR0912,PLR0915", *COMPLEXITY[6:]],
                )
            ],
            [f"Hard Eng limits, Ruff: {LIMITS}"],
            id="joined select",
        ),
        pytest.param(
            "",
            {},
            [
                (
                    ".",
                    "lint",
                    [*COMPLEXITY[:4], "--config", 'lint.extend-select = ["C901"]'],
                )
            ],
            [],
            id="inline config value",
        ),
    ],
)
def test_the_ruff_line_reads_the_judged_settings_of_a_gate_whose_command_selects_the_rules(
    tmp_path: Path,
    settings: str,
    files: dict[str, str],
    gates: list[tuple[str, str, list[str]]],
    lines: list[str],
) -> None:
    import resolved_settings

    root = project(tmp_path, settings)
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    if files:
        commit(root, "package")
    chosen: list[Group] = []
    for path, role, command in gates:
        if not chosen or chosen[-1]["path"] != path:
            chosen.append({"path": path, "checks": []})
        chosen[-1]["checks"].append({"name": role, "role": role, "command": command})
    with keeping("references"):
        validate_resolved(root, chosen, 900, defer_gate_judges=True, asked=READY)
        assert KEPT["references"].get(resolved_settings.LIMIT_LINES, []) == lines
    assert short_sentences(lines)


def test_two_judged_gates_with_one_label_print_the_group_qualifier(
    tmp_path: Path,
) -> None:
    import resolved_settings

    root = project(tmp_path, "")
    branches = [*COMPLEXITY[:4], "--extend-select", "PLR0912"]
    package: Group = {
        "path": ".",
        "language": "python",
        "checks": [{"name": "lint", "role": "lint", "command": LINT[:6]}],
    }
    shared: Group = {
        "path": ".",
        "checks": [{"name": "lint", "role": "lint", "command": branches}],
    }
    with keeping("references"):
        validate_resolved(root, [package, shared], 900, asked=READY)
        lines = KEPT["references"].get(resolved_settings.LIMIT_LINES, [])
    assert lines == [
        "Hard Eng limits, Ruff: lint.mccabe.max-complexity 10, lint.pylint.max-branches 12, lint.pylint.max-statements 50 (gates: lint (python:.)).",
        "Hard Eng limits, Ruff: lint.pylint.max-branches 12 (gates: lint (shared:.)).",
    ]


TOOLS = ("ruff", "fallow", "dart-decimate")


def test_the_ready_check_names_only_the_gates_that_ran_and_starts_no_tool_for_the_lines(
    runner: ModuleType,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    completed_plan: str,
) -> None:
    import subprocess

    import process_group

    monkeypatch.setattr(process_group, "leaves_full_check_to_ci", always)
    starts: list[tuple[str, ...]] = []
    real: Callable[..., None] = subprocess.Popen.__init__

    def counted(self: object, args: object, *rest: object, **named: object) -> None:
        words = tuple(map(str, args)) if isinstance(args, list) else (str(args),)
        if any(tool in word for word in words for tool in TOOLS):
            starts.append(words)
        real(self, args, *rest, **named)

    monkeypatch.setattr(subprocess.Popen, "__init__", counted)
    (tmp_path / "main.py").write_text("x = 1\n")
    fallow: dict[str, object] = {
        "name": "dead-code",
        "role": "dead-code-duplicates",
        "command": FALLOW_SCAN,
        "report": {"type": "fallow", "path": "coverage/fallow.json"},
    }
    lint: dict[str, object] = {"name": "lint", "role": "lint", "command": LINT}
    configure(tmp_path, [lint, fallow])
    committed_ready_change(tmp_path, completed_plan)
    runs: list[tuple[list[tuple[str, ...]], list[str]]] = []
    asked: tuple[list[str], list[str]] = (["--plan-stage", "Ready"], [])
    for options in asked:
        starts.clear()
        monkeypatch.setattr(
            sys, "argv", ["hard-eng.py", "check", "--base", "HEAD", *options]
        )
        assert runner.main() == 0
        out = capsys.readouterr().out.splitlines()
        runs.append(
            (
                sorted(starts),
                [line for line in out if line.startswith("Hard Eng limits")],
            )
        )
    assert runs[0][1] == [f"Hard Eng limits, Ruff: {LIMITS}"]
    assert runs[1][1] == []
    assert runs[0][0] == runs[1][0]


UNKEPT = ("annotations", "NoneType")
KEPT_LINT = ("lint", "list")
NO_LINT = ("lint", "NoneType")


@pytest.mark.parametrize(
    ("options", "complete", "records"),
    [
        pytest.param(["--plan-stage", "Ready"], False, [UNKEPT, KEPT_LINT], id="ready"),
        pytest.param([], False, [UNKEPT, NO_LINT], id="pre-push full check"),
        pytest.param(
            ["--plan-stage", "Complete"], True, [UNKEPT, NO_LINT], id="complete"
        ),
        pytest.param(
            ["--plan-stage", "Ready", "--gate", "lint"], False, [NO_LINT], id="one gate"
        ),
    ],
)
def test_only_a_run_that_can_print_records_the_ruff_settings(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    completed_plan: str,
    options: list[str],
    complete: bool,
    records: list[tuple[str, str]],
) -> None:
    import resolved_settings

    real: Callable[..., list[str]] = resolved_settings.ruff_gate_hits
    seen: list[tuple[object, str]] = []

    def spy(run: tuple[object, ...], *rest: object) -> list[str]:
        gate = run[3]
        assert isinstance(gate, dict)
        record = rest[2] if len(rest) > 2 else None
        seen.append((gate.get("role"), type(record).__name__))
        return real(run, *rest)

    monkeypatch.setattr(resolved_settings, "ruff_gate_hits", spy)
    (tmp_path / "main.py").write_text("x = 1\n")
    lint: dict[str, object] = {"name": "lint", "role": "lint", "command": LINT}
    plain: dict[str, object] = {
        "name": "annotations",
        "role": "annotations",
        "command": ANNOTATIONS,
    }
    configure(tmp_path, [lint, plain])
    committed_ready_change(tmp_path, completed_plan)
    if complete:
        (tmp_path / "PLAN.md").write_text(completed_plan + "\nMore words.\n")
    monkeypatch.setattr(
        sys, "argv", ["hard-eng.py", "check", "--base", "HEAD", *options]
    )
    runner.main()
    assert sorted(seen) == records


def test_the_ready_check_starts_no_tool_for_the_fallow_and_decimate_lines(
    runner: ModuleType,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    completed_plan: str,
) -> None:
    import resolved_settings

    tools = tmp_path.parent / f"{tmp_path.name}-tools"
    tools.mkdir()
    log = tools / "starts.log"
    monkeypatch.setenv("PATH", f"{tools}{os.pathsep}{os.environ['PATH']}")
    monkeypatch.setattr(runner, "provision_tools", nothing)
    monkeypatch.setattr(resolved_settings, "_cached_defaults", no_defaults)
    monkeypatch.setattr(resolved_settings, "fallow_hits", no_hits)
    monkeypatch.setattr(resolved_settings, "decimate_hits", no_hits)
    (tmp_path / "main.py").write_text("x = 1\n")
    for folder in ("lib/domain", "lib/ui"):
        (tmp_path / folder).mkdir(parents=True)
        (tmp_path / folder / "a.dart").write_text("void main() {}\n")
    rules = {
        "boundaries": [{"from": "lib/domain", "disallow": "lib/ui"}],
        "health": {"max_crap": 30},
    }
    (tmp_path / ".dart-decimaterc.json").write_text(json.dumps(rules))
    printed = json.dumps({"config": rules})
    for name in ("fallow", "dart-decimate"):
        program = tools / name
        program.write_text(
            f'#!/bin/sh\necho {name} >> "{log}"\n'
            f"[ \"$1\" = config ] && echo '{printed}'\nexit 0\n"
        )
        program.chmod(0o755)
    health: dict[str, object] = {
        "name": "health",
        "role": "dead-code-duplicates",
        "command": HEALTH,
    }
    scan: dict[str, object] = {
        "name": "scan",
        "role": "dead-code-duplicates",
        "command": DECIMATE_SCAN,
    }
    configure(tmp_path, [health, scan])
    committed_ready_change(tmp_path, completed_plan)
    runs: list[tuple[list[str], list[str]]] = []
    asked: tuple[list[str], list[str]] = (["--plan-stage", "Ready"], [])
    for options in asked:
        log.write_text("")
        monkeypatch.setattr(
            sys, "argv", ["hard-eng.py", "check", "--base", "HEAD", *options]
        )
        assert runner.main() == 0
        out = capsys.readouterr().out.splitlines()
        lines = [line for line in out if line.startswith("Hard Eng limits")]
        runs.append((sorted(log.read_text().split()), lines))
    assert runs[0][1] == [FALLOW_LINE, DECIMATE_LINE]
    assert runs[1][1] == []
    assert runs[0][0] == runs[1][0]
    assert {"fallow", "dart-decimate"} <= set(runs[0][0])
