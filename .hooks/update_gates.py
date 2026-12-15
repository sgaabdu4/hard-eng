"""Check that the updated hooks accept the project's gates file, and skip freshness on the update branch."""

import subprocess
import sys
from pathlib import Path, PurePosixPath
from typing import TYPE_CHECKING

from gate_config import (
    DEBT_FILE,
    LANGUAGES,
    LOCKFILES,
    Gate,
    Group,
    changed_files,
    config_groups,
    parse_config,
)

if TYPE_CHECKING:
    from collections.abc import Generator
    from contextlib import AbstractContextManager

    from gate_config import GateConfig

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
BYTE_PLAN = "HARD_ENG_BYTE_PLAN"
BIOME_CONFIGS = ("biome.json", "biome.jsonc")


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
    if (
        isinstance(schema, str)
        and schema.startswith(BIOME_SCHEMA)
        and schema[len(BIOME_SCHEMA) :][:1].isdigit()
    ):
        return schema
    return ""


def biome_command(command: list[str]) -> list[str]:
    from command_words import after_launcher, tool_name

    words = iter(command)
    first = next(words, "")
    if first == "env":
        for first in words:
            if first in {"-u", "--unset"}:
                next(words, "")
            elif not first.startswith("-") and "=" not in first:
                break
    rest = [first, *words]
    if first != "biome":
        rest = after_launcher(rest) if first in {"bun", "bunx"} else rest
    return rest if rest and tool_name(rest[0]) == "biome" else []


def explicit_biome_scopes(
    root: Path, config: "GateConfig", files: set[str]
) -> dict[Path, str]:
    from shlex import quote

    from command_words import expanded

    scopes: dict[Path, str] = {}
    for group in config_groups(config):
        home = Path(group["path"])
        for gate in group["checks"]:
            command = biome_command(expanded(gate["command"], root / home))
            for index, arg in enumerate(command):
                if arg.split("=", 1)[0] != "--config-path":
                    continue
                value = arg.partition("=")[2] or next(iter(command[index + 1 :]), "")
                location = (root / home / value).resolve()
                name = (
                    location.relative_to(root)
                    if location.is_relative_to(root)
                    else None
                )
                choices = (
                    (name, *(name / file for file in BIOME_CONFIGS))
                    if name is not None
                    else ()
                )
                chosen = next((str(path) for path in choices if str(path) in files), "")
                if not chosen:
                    raise ValueError(
                        f"track the Biome config at {quote(value)} before updating"
                    )
                if scopes.setdefault(home, chosen) != chosen:
                    raise ValueError(
                        f"use one explicit Biome config for {home} before updating"
                    )
    return scopes


def biome_installs(root: Path, configs: set[str], files: set[str]) -> set[Path]:
    from untrusted_input import jsonc_config

    installs: set[Path] = set()
    todo = set(configs)
    seen: set[str] = set()
    while todo:
        name = todo.pop()
        seen.add(name)
        extends = jsonc_config(name, (root / name).read_text()).get("extends")
        for value in extends if isinstance(extends, list) else []:
            if not isinstance(value, str) or value == "//":
                continue
            local = (root / name).parent.joinpath(value).resolve()
            if (
                local.is_relative_to(root)
                and (target := str(local.relative_to(root))) in files
            ):
                if target not in seen:
                    todo.add(target)
            elif not value.startswith((".", "/")):
                home = Path(name).parent
                locked = next(
                    (
                        path
                        for path in (home, *home.parents)
                        if str(path / "bun.lock") in files
                    ),
                    None,
                )
                if locked is None:
                    raise ValueError(
                        f"commit the bun.lock that supplies {value} for {name}"
                    )
                installs.add(locked)
    return installs


def run_biome_update(
    root: Path,
    files: set[str],
    scopes: dict[Path, str | None],
    configs: set[str],
    version: str,
) -> None:
    import os
    from contextlib import redirect_stdout

    from tool_setup import package_spec, provision_batch

    for home in sorted(biome_installs(root, configs, files)):
        run_formatter(
            ["bun", "install", "--frozen-lockfile", "--ignore-scripts"], root / home
        )
    with redirect_stdout(sys.stderr):
        provision_batch([package_spec("biome")], 30)
    migrate_biome_configs(root, configs, version)
    for home, config in sorted(scopes.items()):
        paths = "".join(
            f"./{Path(name).relative_to(home)}\0"
            for name in sorted(files)
            if Path(name).is_relative_to(home)
            and not any(
                other != home
                and other.is_relative_to(home)
                and Path(name).is_relative_to(other)
                for other in scopes
            )
        )
        if paths:
            options = (
                [f"--config-path={os.path.relpath(root / config, root / home)}"]
                if config
                else []
            )
            command = [
                "biome",
                "format",
                "--write",
                *options,
                "--no-errors-on-unmatched",
                "--",
            ]
            run_formatter(["xargs", "-0", *command], root / home, paths)


def migrate_biome_configs(root: Path, configs: set[str], version: str) -> None:
    ordered = sorted(configs, key=lambda name: (name.count("/"), name))
    before = {name: (root / name).read_text() for name in ordered}
    schema = f"{BIOME_SCHEMA}{version}/schema.json"
    for name in ordered:
        path = root / name
        old = biome_schema(path.read_text(), name)
        if old and old != schema:
            run_formatter(
                ["biome", "migrate", "--write", f"--config-path={path.name}"],
                path.parent,
            )
    for name, initial in before.items():
        migrated = (root / name).read_text()
        if biome_schema(initial, name) and biome_schema(migrated, name) != schema:
            raise ValueError(f"{name} still needs schema {schema}")
        if migrated != initial and biome_root_keys(migrated) > max(
            1, biome_root_keys(initial)
        ):
            raise ValueError(
                f"`biome migrate --write` added a duplicate root key in {name}. "
                f"Remove the redundant setting from {name} on the shipping base"
            )


def biome_root_keys(text: str) -> int:
    import json

    from project_files import JSONC, TRAILING_COMMA

    stripped = JSONC.sub(lambda match: match[1] or "", text)
    pairs = json.loads(TRAILING_COMMA.sub(r"\1", stripped), object_pairs_hook=list)
    return sum(key == "root" for key, _ in pairs)


def run_formatter(
    command: list[str], directory: Path, paths: str | None = None
) -> None:
    import os
    from shlex import join

    environment = os.environ.copy()
    environment.pop("BIOME_CONFIG_PATH", None)
    step = join(command if paths is None else command[2:])
    try:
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
    except (OSError, subprocess.SubprocessError) as error:
        raise ValueError(f"`{step}` failed: {error}") from error
    if result.returncode:
        reason = (
            result.stderr.strip()
            or result.stdout.strip()
            or f"exit {result.returncode}"
        )
        raise ValueError(f"`{step}` failed: {reason}")


def plan_formatter_update(
    root: Path,
    previous: Path | None,
    changes: dict[str, str],
    config: "GateConfig",
    *,
    formatted: dict[str, str] | None = None,
    legacy: bool = False,
    deadline: float | None = None,
) -> None:
    from update import maybe_installed, write_changes
    from update_runner import UPDATE_COMMAND, candidate_worktree, tree_entries

    if not (previous and PIN_FILE in changes and (previous / PIN_FILE).is_file()):
        return
    version = biome_pin_move((previous / PIN_FILE).read_text(), changes[PIN_FILE])
    if version is None:
        return
    tracked = tree_entries(root, ["git", "ls-tree", "-r", "HEAD"], 2, [])
    files = {
        name
        for name, (mode, _) in tracked.items()
        if mode in {"100644", "100755"}
        and name != DEBT_FILE
        and not maybe_installed(name)
    }
    tree = root
    try:
        with (
            formatter_budget(deadline),
            candidate_worktree(root, "HEAD", hooks=False) as tree,
        ):
            tree = tree.resolve()
            scopes, configs = biome_scopes(tree, config, files)
            if not configs:
                return
            seeded: dict[str, str | None] = {
                name: changes[name] for name in files & changes.keys()
            }
            write_changes(tree, seeded)
            if seeded:
                subprocess.run(
                    ["git", "--literal-pathspecs", "add", "--", *sorted(seeded)],
                    cwd=tree,
                    check=True,
                    timeout=30,
                )
            run_biome_update(tree, files, scopes, configs, version)
            edited = formatted_changes(tree, root, files, legacy)
            changes.update(edited)
            if formatted is not None:
                formatted.update({name: tracked[name][0] for name in edited})
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        reason = " ".join(str(error).replace(str(tree), ".").splitlines())
        raise ValueError(
            f"Biome {version} update stopped on the shipping base: {reason}. "
            f"Retry with `{UPDATE_COMMAND}` from the project root."
        ) from error


def formatter_budget(deadline: float | None) -> "AbstractContextManager[None]":
    import signal
    import time
    from contextlib import contextmanager

    def expired(_signal: int, _frame: object) -> None:
        raise ValueError("the pinned formatter ran past the setup plan time budget")

    @contextmanager
    def within() -> "Generator[None]":
        if deadline is None:
            yield
            return
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            expired(0, None)
        previous = signal.signal(signal.SIGALRM, expired)
        signal.setitimer(signal.ITIMER_REAL, remaining)
        try:
            yield
        finally:
            signal.setitimer(signal.ITIMER_REAL, 0)
            signal.signal(signal.SIGALRM, previous)

    return within()


def biome_scopes(
    root: Path, config: "GateConfig", files: set[str]
) -> tuple[dict[Path, str | None], set[str]]:
    from untrusted_input import jsonc_config

    explicit = explicit_biome_scopes(root, config, files)
    configs = {name for name in files if Path(name).name in BIOME_CONFIGS}
    homes = {
        Path(name).parent: name
        for name in sorted(configs - set(explicit.values()), reverse=True)
    }
    scopes: dict[Path, str | None] = {
        home: None
        for home, name in homes.items()
        if homes.keys().isdisjoint(home.parents)
        or jsonc_config(name, (root / name).read_text()).get("root") is not False
    }
    scopes.update(explicit)
    return scopes, configs | set(explicit.values())


def formatted_changes(
    tree: Path, root: Path, files: set[str], legacy: bool
) -> dict[str, str]:
    from update import local_state

    listing = subprocess.check_output(
        ["git", "diff", "--name-only", "-z"], cwd=tree, text=True
    )
    edited = files.intersection(listing.split("\0"))
    if edited and (dirty := local_state(root, sorted(edited))):
        raise ValueError(
            f"would overwrite local changes: {', '.join(dirty)}. Run `git stash push -u`"
        )
    output = {name: (tree / name).read_bytes().decode("utf-8") for name in edited}
    if legacy:
        blocked = [
            name
            for name, content in output.items()
            if (root / name).read_text() == content
            and (root / name).read_bytes() != content.encode()
        ]
        if blocked:
            raise ValueError(
                f"the installed updater cannot commit line-ending-only edits; merge LF normalization for {', '.join(sorted(blocked))} into the shipping base"
            )
    return output


def formatter_replay(
    root: Path,
    base: str,
    names: set[str],
    sources: tuple[Path, Path],
    hooks: str | None,
    key: tuple[str, ...],
) -> tuple[dict[str, str | None], set[str]]:
    from ci_setup import base_plan
    from project_files import keep

    def replay() -> tuple[dict[str, str | None], dict[str, str]]:
        modes: dict[str, str] = {}
        return base_plan(root, base, sources, hooks, formatted=modes), modes

    planned, modes = keep("references", ("formatter", *key), replay)
    if not modes.keys() <= names or (
        modes and not formatter_matches(root, planned, modes)
    ):
        raise ValueError(
            "the committed Biome output differs from the verified setup plan"
        )
    return planned, set(modes)


def formatter_matches(
    root: Path,
    planned: dict[str, str | None],
    modes: dict[str, str],
) -> bool:
    import hashlib

    from update_runner import tree_entries

    head = tree_entries(
        root, ["git", "--literal-pathspecs", "ls-tree", "-r", "HEAD"], 2, sorted(modes)
    )
    for name, mode in modes.items():
        committed_mode, oid = head.get(name, ("", ""))
        if committed_mode != mode or (text := planned.get(name)) is None:
            return False
        content = text.encode("utf-8")
        blob = f"blob {len(content)}\0".encode() + content
        if hashlib.new("sha1" if len(oid) == 40 else "sha256", blob).hexdigest() != oid:
            return False
    return True


def base_plan(
    root: Path,
    base: str,
    sources: tuple[Path, Path],
    hooks_path: str | None = None,
    *,
    formatted: dict[str, str] | None = None,
) -> dict[str, str | None]:
    """What the release's setup writes when it updates the tree of the base commit."""
    import tempfile

    from hook_chain import hooks_path_env, own_hooks_env
    from update import update_plan

    with tempfile.TemporaryDirectory(prefix="hard-eng-workflow-check-") as temporary:
        tree = Path(temporary) / "base"
        git = ["git", "-c", "core.hooksPath=/dev/null", "worktree"]
        subprocess.run(
            [*git, "add", "--quiet", "--detach", str(tree), base],
            cwd=root,
            stdout=sys.stderr,
            check=True,
            timeout=120,
        )
        try:
            env = hooks_path_env(hooks_path) if hooks_path else own_hooks_env(tree)
            return update_plan(
                tree, *sources, env, replace=True, chained=True, formatted=formatted
            )[0]
        finally:
            subprocess.run(
                [*git, "remove", "--force", str(tree)],
                cwd=root,
                check=False,
                timeout=60,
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
