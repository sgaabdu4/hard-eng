"""Check that the updated hooks accept the project's gates file, and skip freshness on the update branch."""

import subprocess
import sys
from pathlib import Path, PurePosixPath

from gate_config import (
    LANGUAGES,
    LOCKFILES,
    Gate,
    Group,
    changed_files,
    config_groups,
    parse_config,
)

GATE_CHECK = """import sys
sys.path.insert(0, sys.argv[1])
from gate_config import parse_config
from gitleaks_scan import validate_current_files_gate
config = parse_config(sys.stdin.read())
gates = config['shared'] + [gate for group in config['packages'] for gate in group['checks']]
for gate in gates:
    validate_current_files_gate(gate.get('role'), gate['command'])
"""
PIN_FILE = ".hooks/tool_setup.py"
BIOME_SCHEMA = "https://biomejs.dev/schemas/"


def validate_gates(root: Path, source: Path, changes: dict[str, str | None]) -> None:
    """Upstream CI proved the hooks; pre-push and CI run the project's gates on the commit."""
    name = "hard-eng.gates.json"
    result = subprocess.run(
        [sys.executable, "-I", "-c", GATE_CHECK, str(source / ".hooks")],
        input=changes.get(name) or (root / name).read_text(),
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
        timeout=120,
    )
    if result.returncode:
        sys.stderr.write(result.stderr)
        reason = (result.stderr.strip().splitlines() or [f"exit {result.returncode}"])[
            -1
        ]
        raise ValueError(f"the updated hooks reject {name}: {reason}")


def without_freshness_for_update(
    root: Path, base: str, groups: list[Group]
) -> list[Group]:
    """The Hard Eng update branch, judged from the default branch as CI does, skips freshness."""
    from plans import default_branch_point
    from update import installed_update_paths, is_sibling_workflow

    point = default_branch_point(root)
    judged = base
    installed = installed_update_paths(root, base)
    if not installed and point is not None and point != base:
        judged = point
        installed = installed_update_paths(root, point)
    if not installed:
        return groups
    names = changed_files(root, judged)
    if names is None:
        return groups
    extra = names - installed
    manifests = set(LANGUAGES) | {name for v in LOCKFILES.values() for name in v}
    if any(Path(name).name in manifests for name in extra):
        return groups
    if any(is_sibling_workflow(name) for name in extra):
        from ci_mise_cache import is_caller_workflow

        if any(is_caller_workflow(root, judged, name) for name in extra):
            return groups
    print("Hard Eng update matches its verified release; skipping freshness.")
    return [
        {**x, "checks": [g for g in x["checks"] if g.get("role") != "freshness"]}
        for x in groups
    ]


DART_ANALYZERS = (
    ("dart", "analyze"),
    ("flutter", "analyze"),
    ("dart", "run", "custom_lint"),
    ("flutter", "pub", "run", "custom_lint"),
)
SHELLS = frozenset({"sh", "bash", "zsh", "dash"})
WRAPPERS = frozenset({"env", "exec", "command", "fvm", "time"})


def pins(text: str | None) -> dict[str, str]:
    """The tool pins of a `tool_setup.py` text, read without running it."""
    import ast

    for node in ast.parse(text or "").body:
        if (
            isinstance(node, ast.AnnAssign)
            and isinstance(node.target, ast.Name)
            and node.target.id == "TOOL_VERSIONS"
            and node.value is not None
        ):
            return ast.literal_eval(node.value)
    return {}


def biome_pin_move(before: str | None, after: str | None) -> str | None:
    old = pins(before).get("biome")
    new = pins(after).get("biome")
    return new if old and new != old else None


def formatter_pin_changed(root: Path, base: str, names: set[str]) -> bool:
    from project_files import git_file

    return PIN_FILE in names and bool(
        biome_pin_move(git_file(root, base, PIN_FILE), git_file(root, "HEAD", PIN_FILE))
    )


def biome_schema(text: str, name: str) -> str:
    from untrusted_input import jsonc_config

    schema = jsonc_config(name, text).get("$schema")
    if isinstance(schema, str) and schema.startswith(BIOME_SCHEMA):
        return schema
    return ""


def needs_biome_migration(text: str, name: str) -> bool:
    try:
        return bool(biome_schema(text, name))
    except (TypeError, ValueError):
        return True


def tracked_entries(root: Path, *command: str) -> list[str]:
    listing = subprocess.check_output(["git", *command, "-z"], cwd=root, text=True)
    return [name for name in listing.split("\0") if name]


def run_biome_update(
    root: Path, home: Path, files: list[str], configs: list[str], pin: str, version: str
) -> None:
    from contextlib import redirect_stdout
    from shlex import join

    from tool_setup import provision_batch

    migrations = [
        ["biome", "migrate", "--write", f"--config-path={Path(name).relative_to(home)}"]
        for name in configs
    ]
    formatter = ["biome", "format", "--write", "--no-errors-on-unmatched", "--"]
    native = ["env", "-u", "BIOME_CONFIG_PATH", "mise", "exec", pin, "--"]
    change_directory = "" if home == Path(".") else f"cd {join([str(home)])} && "
    migrate_steps = " && ".join(join([*native, *command]) for command in migrations)
    regular = ["perl", "-0ne", r'chomp; print "./$_\0" if -f $_ && !-l $_']
    retry = (
        f"{change_directory}{migrate_steps} && "
        f"git ls-files -z | {join(regular)} | {join(['xargs', '-0', *native, *formatter])}"
    )
    try:
        with redirect_stdout(sys.stderr):
            provision_batch([pin], 30)
        schema = f"{BIOME_SCHEMA}{version}/schema.json"
        for name, command in zip(configs, migrations, strict=True):
            run_formatter(command, root / home)
            if biome_schema((root / name).read_text(), name) != schema:
                raise ValueError(f"{name} still needs schema {schema}")
        paths = "".join(f"./{Path(name).relative_to(home)}\0" for name in files)
        run_formatter(["xargs", "-0", *formatter], root / home, paths)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        reason = str(error).replace(str(root), ".")
        raise ValueError(
            f"Biome {version} update stopped: {reason}. Run `{retry}` from the project root."
        ) from error


def run_formatter(
    command: list[str], directory: Path, paths: str | None = None
) -> None:
    import os

    environment = os.environ.copy()
    environment.pop("BIOME_CONFIG_PATH", None)
    result = subprocess.run(
        command,
        cwd=directory,
        env=environment,
        input=paths,
        capture_output=True,
        text=True,
        check=False,
        timeout=30,
    )
    if result.returncode:
        raise ValueError(
            result.stderr.strip()
            or result.stdout.strip()
            or f"exit {result.returncode}"
        )


def plan_formatter_update(
    root: Path, previous: Path | None, changes: dict[str, str]
) -> None:
    from tool_setup import package_spec
    from update import local_state, maybe_installed, write_changes
    from update_runner import candidate_worktree, tree_entries

    if not (previous and PIN_FILE in changes and (previous / PIN_FILE).is_file()):
        return
    version = biome_pin_move((previous / PIN_FILE).read_text(), changes[PIN_FILE])
    if version is None:
        return
    tracked = tree_entries(root, ["git", "ls-tree", "-r", "HEAD"], 2, [])
    files = {
        name
        for name, (mode, _) in tracked.items()
        if mode in {"100644", "100755"} and not maybe_installed(name)
    }
    configs = [
        name
        for name in files
        if Path(name).name in {"biome.json", "biome.jsonc"}
        and needs_biome_migration(changes.get(name) or (root / name).read_text(), name)
    ]
    homes = {Path(name).parent for name in configs}
    if not homes:
        return
    pin = package_spec("biome")
    with candidate_worktree(root, "HEAD", hooks=False) as tree:
        write_changes(tree, {name: changes[name] for name in files & changes.keys()})
        for home in sorted(homes):
            if homes.isdisjoint(home.parents):
                scope = sorted(
                    name for name in files if Path(name).is_relative_to(home)
                )
                inside = sorted(
                    name for name in configs if Path(name).is_relative_to(home)
                )
                run_biome_update(tree, home, scope, inside, pin, version)
        edited = files.intersection(tracked_entries(tree, "diff", "--name-only"))
        if edited and (dirty := local_state(root, sorted(edited))):
            raise ValueError(
                f"Biome update would overwrite local changes: {', '.join(dirty)}. "
                "Run `git stash push -u` from the project root, then retry the update."
            )
        changes.update(
            {name: (tree / name).read_bytes().decode("utf-8") for name in edited}
        )


def gate_table(text: str | None) -> dict[str, tuple[str, Gate]]:
    if not text:
        return {}
    groups = config_groups(parse_config(text, require_impact_review=False))
    return {
        f"{group['path']}/{gate['name']}": (group["path"], gate)
        for group in groups
        for gate in group["checks"]
    }


def _matches_analyzer(words: list[str]) -> bool:
    from command_words import tool_name

    at = 0
    while at < len(words):
        word = words[at]
        if "=" in word and not word.startswith("-"):
            at += 1
            continue
        if tool_name(word) in WRAPPERS:
            at += 1
            while at < len(words) and words[at].startswith("-"):
                at += 1
            continue
        break
    if at >= len(words):
        return False
    exe = tool_name(words[at])
    if exe not in {"dart", "flutter"}:
        return False
    sub = [exe, *(w for w in words[at + 1 :] if not w.startswith("-"))]
    return any(tuple(sub[: len(pair)]) == pair for pair in DART_ANALYZERS)


def _shell_script(words: list[str]) -> str | None:
    from command_words import tool_name

    at = 0
    while at < len(words) and (
        ("=" in words[at] and not words[at].startswith("-"))
        or tool_name(words[at]) in WRAPPERS
    ):
        at += 1
    if at >= len(words) or tool_name(words[at]) not in SHELLS:
        return None
    for idx in range(at + 1, len(words) - 1):
        flag = words[idx]
        if flag == "--":
            return None
        if flag.startswith("-") and not flag.startswith("--") and "c" in flag[1:]:
            return words[idx + 1]
    return None


def _dart_analyze(gate: Gate) -> bool:
    words = gate["command"]
    if _matches_analyzer(words):
        return True
    if (script := _shell_script(words)) is None:
        return False
    from contextlib import suppress

    from command_guard import shell_segments
    from workflow_shell import logical_shell_lines

    for _, line, _ in logical_shell_lines(script):
        with suppress(ValueError):
            if any(_matches_analyzer(part) for part in shell_segments(line)):
                return True
    return False


def semgrep_verdict_files() -> set[str]:
    """The hook modules that `reports` names to judge a Semgrep report, its log and its findings."""
    import reports

    return {
        f".hooks/{table['semgrep'].__module__}.py"
        for table in (reports.SCANNERS, reports.FINDING_READERS, reports.SCANNER_LOGS)
    }


def changed(gate: Gate, moved: set[str], files: set[str], package: str = ".") -> bool:
    """The gate names a tool whose pin moved, also behind a launcher script, or a file or folder the release changed; a security gate also reads the folder of the Semgrep rules that `hot_paths.semgrep_options` adds and the hook modules that judge its report, and a Dart or Flutter analysis gate reads `analysis_options.yaml` at its package or any ancestor folder."""
    from command_words import tool_name
    from hot_paths import SEMGREP_FOLDER

    if {tool_name(word) for word in gate["command"]} & moved:
        return True
    pkg = PurePosixPath(package)
    options = {
        (folder / "analysis_options.yaml").as_posix() for folder in (pkg, *pkg.parents)
    }
    if options & files and _dart_analyze(gate):
        return True
    named = {part for word in gate["command"] for part in word.split("=")}
    if gate.get("role") == "security":
        named.add(SEMGREP_FOLDER)
        if any(name.startswith(".hooks/") for name in files):
            named |= semgrep_verdict_files()
    return any(
        name in named
        or any(f"{name}/".startswith(f"{word}/") for word in named - {"."})
        for name in files
    )


def changed_gate_keys(
    root: Path,
    base: str,
    written: set[str] | None = None,
    *,
    current_table: dict[str, tuple[str, Gate]] | None = None,
) -> set[str]:
    """The gates whose entry, tool pin or named configuration this release changed: only these may add recorded lines at an update. Given `written`, the names the release wrote in a change that also holds the project's own work, only those names count."""
    from project_files import git_file

    entries = written is None or "hard-eng.gates.json" in written
    tools = written is None or PIN_FILE in written
    old = gate_table(git_file(root, base, "hard-eng.gates.json"))
    new = (
        gate_table((root / "hard-eng.gates.json").read_text())
        if current_table is None
        else current_table
    )
    before = pins(git_file(root, base, PIN_FILE) if tools else None)
    after = pins((root / PIN_FILE).read_text() if tools else None)
    moved = {
        tool
        for tool in before.keys() | after.keys()
        if before.get(tool) != after.get(tool)
    }
    files = written
    if files is None:
        files = set(
            subprocess.check_output(
                ["git", "diff", "--name-only", base, "--"], cwd=root, text=True
            ).splitlines()
        )
    return {
        key
        for key, (package, gate) in new.items()
        if (entries and (old.get(key) or (None, None))[1] != gate)
        or changed(gate, moved, files, package)
    }
