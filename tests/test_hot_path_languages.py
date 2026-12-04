"""A security gate loads only the speed rules for the languages that its files hold, and every rule of a present language stays."""

import json
import os
import subprocess
import threading
from pathlib import Path
from types import ModuleType
from unittest.mock import patch

import hot_paths
import pytest
import yaml
from conftest import git
from gate_config import Gate, Group
from hot_paths import (
    LANGUAGE_ALIASES,
    LANGUAGE_FILES,
    RULES,
    Present,
    Reach,
    filtered_rules,
    present_in,
)
from test_hot_paths import blank_annotations, coordinates, performance_fixtures
from test_push_check import git_starts
from tool_setup import command_uv_env, managed_command

ALL_RULES: list[dict[str, object]] = yaml.safe_load(RULES.read_text())["rules"]
GROUP: Group = {"path": "app", "checks": []}
SCRIPT = "#!/usr/bin/env python3\nprint('hi')\n"
DEVELOP_GIT_STARTS = 3


def rule_list(item: dict[str, object], key: str) -> list[str]:
    value = item[key]
    assert isinstance(value, list), (key, value)
    return [str(name) for name in value]


def security_gate(*options: str, target: str = ".") -> Gate:
    return {
        "name": "security",
        "role": "security",
        "command": ["semgrep", "scan", "--metrics=off", "--json", *options, target],
    }


def write(package: Path, files: dict[str, str]) -> None:
    for name, text in files.items():
        (package / name).parent.mkdir(parents=True, exist_ok=True)
        (package / name).write_text(text)


def loaded(runner: ModuleType, gate: Gate | None = None) -> list[dict[str, object]]:
    git(runner.ROOT, "add", ".")
    command = runner.prepare_command(GROUP, gate or security_gate(), 5)
    config = command[command.index("--config") + 1]
    rules = yaml.safe_load((runner.ROOT / "app" / config).read_text())["rules"]
    dropped = [
        command[at + 1] for at, part in enumerate(command) if part == "--exclude-rule"
    ]
    return [
        rule
        for rule in rules
        if not any(name.endswith(f".{rule['id']}") for name in dropped)
    ]


def languages_of(rules: list[dict[str, object]]) -> set[str]:
    return {name for rule in rules for name in rule_list(rule, "languages")}


def ids_of(rules: list[dict[str, object]]) -> set[str]:
    return {str(rule["id"]) for rule in rules}


def rules_naming(language: str) -> list[dict[str, object]]:
    return [rule for rule in ALL_RULES if language in rule_list(rule, "languages")]


def test_a_security_gate_loads_only_the_speed_rules_for_the_languages_in_its_files(
    runner: ModuleType,
) -> None:
    write(runner.ROOT / "app", {"main.py": "x = 1\n", "README.md": "docs\n"})
    rules = loaded(runner)
    assert ids_of(rules_naming("python")) <= ids_of(rules)
    assert languages_of(rules).isdisjoint({"dart", "swift", "rust", "generic"})
    assert len(rules) <= len(rules_naming("python")) + 6
    assert len(rules) < len(ALL_RULES)


def test_a_new_language_file_adds_its_speed_rules_at_once(runner: ModuleType) -> None:
    package = runner.ROOT / "app"
    write(package, {"main.py": "x = 1\n"})
    before = loaded(runner)
    assert "swift" not in languages_of(before)
    write(package, {"View.swift": "let x = 1\n"})
    after = loaded(runner)
    assert ids_of(rules_naming("swift")) <= ids_of(after)
    assert ids_of(before) < ids_of(after)
    write(package, {"query.sql": "select 1;\n"})
    assert "generic" in languages_of(loaded(runner))


def test_every_speed_rule_keeps_its_id_and_languages_after_the_filter() -> None:
    text = RULES.read_text()
    assert all(
        LANGUAGE_ALIASES.get(name, name) in LANGUAGE_FILES or name == "generic"
        for rule in ALL_RULES
        for name in rule_list(rule, "languages")
    )
    every = Present(frozenset(LANGUAGE_FILES), frozenset({".sql", ".prisma", ".ts"}))
    assert filtered_rules(text, every) == text
    for language in (*LANGUAGE_FILES, None):
        present = Present(
            frozenset() if language is None else frozenset({language}), frozenset()
        )
        kept = yaml.safe_load(filtered_rules(text, present))["rules"]
        by_id = {rule["id"]: rule for rule in ALL_RULES}
        assert all(rule == by_id[rule["id"]] for rule in kept)
        if language is not None:
            assert ids_of(rules_naming(language)) <= ids_of(kept)


def test_a_gate_the_filter_would_leave_with_no_rule_keeps_every_speed_rule(
    runner: ModuleType,
) -> None:
    write(runner.ROOT / "app", {"README.md": "docs\n"})
    assert ids_of(loaded(runner)) == ids_of(ALL_RULES)


KEEP_ALL = {
    "ignored files scanned": ("--no-git-ignore", "."),
    "a target outside the folder": ("--quiet", "../other"),
}


@pytest.mark.parametrize("case", [*KEEP_ALL, "nested repository"])
def test_a_gate_that_may_reach_other_files_keeps_every_speed_rule(
    runner: ModuleType, case: str
) -> None:
    package = runner.ROOT / "app"
    write(package, {"main.py": "x = 1\n"})
    option, target = KEEP_ALL.get(case, ("--quiet", "."))
    if case == "nested repository":
        nested = package / "vendor/dep"
        nested.mkdir(parents=True)
        subprocess.run(["git", "init", "-q", str(nested)], check=True)
        subprocess.run(
            ["git", "-c", "user.name=t", "-c", "user.email=t@t"]
            + ["commit", "-q", "--allow-empty", "-m", "dep"],
            cwd=nested,
            check=True,
        )
    (runner.ROOT / "other").mkdir()
    rules = loaded(runner, security_gate(option, target=target))
    assert ids_of(rules) == ids_of(ALL_RULES)


def test_a_symlink_adds_no_language_because_semgrep_scans_none(
    runner: ModuleType,
) -> None:
    package = runner.ROOT / "app"
    write(package, {"main.py": "x = 1\n"})
    (package / "View.swift").symlink_to("main.py")
    (package / "skills").symlink_to(".")
    languages = languages_of(loaded(runner))
    assert "python" in languages
    assert "swift" not in languages


def test_a_gate_that_names_a_git_ignored_file_keeps_every_speed_rule(
    runner: ModuleType,
) -> None:
    package = runner.ROOT / "app"
    write(
        package,
        {
            "main.py": "x = 1\n",
            "Hidden.swift": "let x = 1\n",
            ".gitignore": "*.swift\n",
        },
    )
    for targets in (["Hidden.swift"], [".", "Hidden.swift"]):
        gate = security_gate()
        gate["command"] = [*gate["command"][:-1], *targets]
        assert ids_of(loaded(runner, gate)) == ids_of(ALL_RULES)
    named = security_gate(target="main.py")
    assert len(loaded(runner, named)) < len(ALL_RULES)


def test_a_generic_rule_stays_when_only_one_suffix_of_its_include_list_is_present() -> (
    None
):
    text = RULES.read_text()
    generic = [
        rule for rule in ALL_RULES if rule_list(rule, "languages") == ["generic"]
    ]
    assert generic
    for rule in generic:
        paths = rule["paths"]
        assert isinstance(paths, dict)
        for pattern in rule_list(paths, "include"):
            present = Present(frozenset(), frozenset({pattern[1:]}))
            kept = yaml.safe_load(filtered_rules(text, present))["rules"]
            assert rule["id"] in ids_of(kept), (rule["id"], pattern)


def test_an_executable_script_loads_the_rules_of_its_shebang_language(
    runner: ModuleType,
) -> None:
    package = runner.ROOT / "app"
    write(package, {"run-tool": SCRIPT, "serve.sh": "#!/usr/bin/env node\n1;\n"})
    for name in ("run-tool", "serve.sh"):
        (package / name).chmod(0o755)
    write(package, {"plain.txt": "#!/usr/bin/env swift\n"})
    languages = languages_of(loaded(runner))
    assert {"python", "javascript"} <= languages
    assert "swift" not in languages


def test_the_language_filter_starts_no_git_command(runner: ModuleType) -> None:
    write(runner.ROOT / "app", {"main.py": "x = 1\n"})
    git(runner.ROOT, "add", ".")

    def prepare(gate: Gate) -> int:
        assert runner.prepare_command(GROUP, gate, 5)
        return 0

    filtered = git_starts(lambda: prepare(security_gate()))
    unfiltered = git_starts(lambda: prepare(security_gate("--no-git-ignore")))
    assert len(filtered) == len(unfiltered)
    assert len(filtered) <= DEVELOP_GIT_STARTS


def test_two_gates_that_write_the_same_rule_copy_at_once_both_get_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr("tempfile.tempdir", str(tmp_path))
    present = Present(frozenset({"python"}), frozenset({".py"}))
    both_wrote = threading.Barrier(2, timeout=30)
    replace = os.replace

    def replace_after_both_wrote(source: str | Path, target: str | Path) -> None:
        both_wrote.wait()
        replace(source, target)

    monkeypatch.setattr(os, "replace", replace_after_both_wrote)
    paths: list[str] = []
    errors: list[OSError] = []

    def write() -> None:
        try:
            paths.append(hot_paths.rules_skipping(["/gen.py"], tmp_path, present))
        except OSError as error:
            errors.append(error)

    workers = [threading.Thread(target=write) for _ in range(2)]
    for worker in workers:
        worker.start()
    for worker in workers:
        worker.join()
    assert errors == []
    assert len(set(paths)) == 1
    assert Path(paths[0]).is_file()


def captured_config(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> list[str]:
    seen: list[str] = []

    def fake(command: list[str], **_: object) -> subprocess.CompletedProcess[str]:
        seen.append(command[command.index("--config") + 1])
        return subprocess.CompletedProcess(command, 0, '{"results": []}', "")

    monkeypatch.setattr(subprocess, "run", fake)
    hot_paths.findings(tmp_path, ["."], 5)
    return seen


def test_the_findings_command_loads_every_speed_rule_and_walks_no_ignored_tree(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (tmp_path / "main.py").write_text("x = 1\n")
    (tmp_path / ".gitignore").write_text("vendor/\n")
    (tmp_path / "vendor/deep").mkdir(parents=True)
    (tmp_path / "vendor/deep/View.swift").write_text("let x = 1\n")
    walked: list[str] = []
    scandir = os.scandir

    def noting(path: str | Path) -> object:
        walked.append(str(path))
        return scandir(path)

    monkeypatch.setattr(os, "scandir", noting)
    (config,) = captured_config(tmp_path, monkeypatch)
    assert (tmp_path / config).resolve() == RULES
    assert walked == []


def semgrep_languages() -> list[dict[str, object]]:
    launcher = managed_command(["semgrep"])
    code = (
        "import os, semgrep; print(open(os.path.join(os.path.dirname(semgrep.__file__), "
        "'semgrep_interfaces', 'lang.json')).read())"
    )
    done = subprocess.run(
        [*launcher[:-1], "--from", launcher[-1], "python", "-c", code],
        env=command_uv_env(launcher),
        capture_output=True,
        text=True,
        timeout=900,
        check=True,
    )
    return json.loads(done.stdout)


def semgrep_scanned(root: Path, names: list[str]) -> dict[str, set[str]]:
    """For each speed language, the files that real Semgrep scans for a rule of that language."""
    rules = {
        "rules": [
            {
                "id": f"all-{language}",
                "languages": [language],
                "severity": "ERROR",
                "message": language,
                "pattern-regex": "(?s).+",
            }
            for language in LANGUAGE_FILES
        ]
    }
    (root / "rules.yaml").write_text(json.dumps(rules))
    git(root, "add", ".")
    command = managed_command(
        ["semgrep", "scan", "--config", "rules.yaml", "--metrics=off", "--json"]
    )
    done = subprocess.run(
        [*command, "--output", "report.json", *names],
        cwd=root,
        env=command_uv_env(command),
        capture_output=True,
        text=True,
        timeout=900,
        check=False,
    )
    assert done.returncode == 0, done.stderr[-2000:]
    found: dict[str, set[str]] = {language: set() for language in LANGUAGE_FILES}
    for result in json.loads((root / "report.json").read_text())["results"]:
        found[result["extra"]["message"]].add(result["path"])
    return found


SCAN_FILES = {
    "a.py": 0o644,
    "a.pyi": 0o644,
    "a.PY": 0o644,
    "a.pyw": 0o644,
    "b.js": 0o644,
    "b.jsx": 0o644,
    "b.mjs": 0o644,
    "b.cjs": 0o644,
    "b.mts": 0o644,
    "b.cts": 0o644,
    "b.ts": 0o644,
    "b.tsx": 0o644,
    "b.d.ts": 0o644,
    "b.min.js": 0o644,
    "c.dart": 0o644,
    "d.swift": 0o644,
    "e.rs": 0o644,
    "plain-py": 0o644,
    "tool-py": 0o755,
    "tool-py.sh": 0o755,
    "tool-py.txt": 0o644,
    "tool-node": 0o755,
    "tool-nodejs.sh": 0o755,
    "tool-ts-node": 0o755,
    "tool-cargo": 0o755,
}
SCAN_SHEBANGS = {
    "plain-py": "python3",
    "tool-py": "python3",
    "tool-py.sh": "python",
    "tool-py.txt": "python3",
    "tool-node": "node",
    "tool-nodejs.sh": "nodejs",
    "tool-ts-node": "ts-node",
    "tool-cargo": "run-cargo-script",
}


@pytest.mark.scan
def test_the_language_filter_agrees_with_semgreps_own_language_table(
    tmp_path: Path,
) -> None:
    table = semgrep_languages()
    for name, (suffixes, words) in LANGUAGE_FILES.items():
        entry = next(item for item in table if name in rule_list(item, "keys"))
        assert set(rule_list(entry, "exts")) <= suffixes
        for shebang in rule_list(entry, "shebangs"):
            assert any(word in f"#!/usr/bin/env {shebang}" for word in words)
    root = tmp_path / "scratch"
    root.mkdir()
    subprocess.run(["git", "init", "-q", str(root)], check=True)
    for name, mode in SCAN_FILES.items():
        shebang = SCAN_SHEBANGS.get(name)
        text = f"#!/usr/bin/env {shebang}\nvalue = 1\n" if shebang else "value = 1\n"
        (root / name).write_text(text)
        (root / name).chmod(mode)
    links = {"link.py": "a.py", "link-ts.ts": "b.ts", "link": "tool-py", "dir": "."}
    for name, target in links.items():
        (root / name).symlink_to(target)
    scanned = semgrep_scanned(root, ["."])
    assert not {name for names in scanned.values() for name in names} & set(links)
    agreed = hits = 0
    for language, names in scanned.items():
        for name in names:
            reach = Reach()
            reach.add(name, os.lstat(root / name).st_mode)
            hits += 1
            agreed += language in present_in(root, reach).languages
    print(
        f"Semgrep scanned {hits} file and language pairs; the filter agrees on {agreed}"
    )
    assert hits > len(SCAN_FILES) // 2
    assert agreed == hits


SCAN_GROUPS = {
    **{name: files for name, (files, _) in LANGUAGE_FILES.items()},
    "generic": frozenset({".sql", ".prisma"}),
}


@pytest.mark.scan
@pytest.mark.parametrize(
    "group", ["python", "javascript", "dart", "swift", "rust", "generic"]
)
def test_the_findings_scan_finds_exactly_the_annotated_lines_of_its_language(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, group: str
) -> None:
    """Real Semgrep on the annotated fixtures of one language, with every speed rule."""
    real = hot_paths.managed_command
    skipping = hot_paths.rules_skipping
    used: list[Present | None] = []

    def two_jobs(command: list[str]) -> list[str]:
        return [*real(command), "--jobs", "2"]

    def noted(skipped: list[str], folder: Path, present: Present | None = None) -> str:
        used.append(present)
        return skipping(skipped, folder, present)

    monkeypatch.setattr(hot_paths, "managed_command", two_jobs)
    monkeypatch.setattr(hot_paths, "rules_skipping", noted)
    (tmp_path / "src").mkdir()
    expected: list[tuple[str, str, int]] = []
    for fixture in performance_fixtures():
        name = fixture.name.removesuffix(".txt")
        if os.path.splitext(name)[1] in SCAN_GROUPS[group]:
            annotated, source = blank_annotations(fixture)
            expected += annotated
            (tmp_path / "src" / name).write_text(source)
    with patch("hot_paths.require_parsed"):
        results = hot_paths.findings(tmp_path, ["src"], 900)
    assert used == [None]
    assert expected
    assert sorted(coordinates(results)) == sorted(expected)


def reported(command: list[str], folder: Path) -> list[tuple[str, str, int]]:
    """The (rule, path, line) of each finding that real Semgrep reports for a gate command, with the rule id as Semgrep prints it."""
    run = managed_command(command)
    done = subprocess.run(
        run,
        cwd=folder,
        env=command_uv_env(run),
        capture_output=True,
        text=True,
        timeout=900,
        check=False,
    )
    results = json.loads(done.stdout)["results"]
    return sorted((r["check_id"], r["path"], r["start"]["line"]) for r in results)


@pytest.mark.scan
@pytest.mark.parametrize("generated", [False, True])
def test_a_filtered_gate_reports_the_rule_ids_that_the_unfiltered_gate_reports(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, generated: bool
) -> None:
    repo = tmp_path / "repo"
    (repo / "app/src").mkdir(parents=True)
    subprocess.run(["git", "init", "-q", str(repo)], check=True)
    for fixture in performance_fixtures():
        name = fixture.name.removesuffix(".txt")
        if os.path.splitext(name)[1] in {".py", ".js"}:
            (repo / "app/src" / name).write_text(blank_annotations(fixture)[1])
    if generated:
        (repo / "app/.gitattributes").write_text("src/gen.py linguist-generated\n")
        (repo / "app/src/gen.py").write_text("x = 1\n")
    git(repo, "add", ".")
    group: Group = {"path": "app", "checks": []}
    gate = security_gate()
    filtered = hot_paths.semgrep_options(repo, group, gate, gate["command"])

    def keep_every_rule(*_: object) -> None:
        return None

    monkeypatch.setattr(hot_paths, "reach_present", keep_every_rule)
    unfiltered = hot_paths.semgrep_options(repo, group, gate, gate["command"])
    assert filtered != unfiltered
    expected = reported(unfiltered, repo / "app")
    assert expected
    assert reported(filtered, repo / "app") == expected
    if not generated:
        dart_only = Present(frozenset({"dart"}), frozenset())
        dropped = set(hot_paths.absent_rule_ids(repo / "app", dart_only))
        assert {rule for rule, _, _ in expected} <= dropped
