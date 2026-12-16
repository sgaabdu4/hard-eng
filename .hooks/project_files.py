"""Read a project file that a person edits; a syntax error names the file."""

import json
import os
import re
import subprocess
import sys
import threading
from collections.abc import Callable, Container, Generator, Iterable, Sequence
from contextlib import contextmanager
from fnmatch import fnmatchcase
from pathlib import Path, PurePosixPath
from typing import TYPE_CHECKING, cast

if TYPE_CHECKING:
    from gate_config import Group
    from nightly_e2e import NightlyConfig

INSTALL_LOCKS = {
    "uv": "uv.lock",
    "poetry": "poetry.lock",
    "bun": "bun.lock",
    "dart": "pubspec.lock",
    "flutter": "pubspec.lock",
    "deno": "deno.lock",
}
PACKAGE_MANIFESTS = frozenset(
    {
        "package.json",
        "pubspec.yaml",
        "pyproject.toml",
        "deno.json",
        "deno.jsonc",
        "Cargo.toml",
        "go.mod",
        "Package.swift",
    }
)
MCP_FILES = (
    ".mcp.json",
    ".github/mcp.json",
    ".codex/config.toml",
    ".agents/mcp_config.json",
)


def is_plugin_mcp_path(name: str) -> bool:
    return (
        name[-16:] == "/mcp_config.json"
        and name[:16] == ".agents/plugins/"
        and len(name) > 32
        and name.count("/") == 3
    )


SKILL_SUBMODULES = ".agents/skill-sources/"
PIN_TABLE = ".hooks/tool_setup.py"
DEPENDENCY_LOCKS = frozenset(
    {
        "package-lock.json",
        "pnpm-lock.yaml",
        "yarn.lock",
        "bun.lock",
        "bun.lockb",
        "uv.lock",
        "poetry.lock",
        "Pipfile.lock",
        "pubspec.lock",
        "deno.lock",
        "Cargo.lock",
        "go.sum",
        "Package.resolved",
        "Podfile.lock",
        "Gemfile.lock",
        "composer.lock",
    }
)
TABLE, REQUIREMENTS = "table", "requirements"
VERSION_MANIFESTS: dict[str, tuple[tuple[tuple[str, ...], str], ...]] = {
    "package.json": (
        (("dependencies",), TABLE),
        (("devDependencies",), TABLE),
        (("peerDependencies",), TABLE),
        (("optionalDependencies",), TABLE),
    ),
    "pubspec.yaml": (
        (("dependencies",), TABLE),
        (("dev_dependencies",), TABLE),
        (("dependency_overrides",), TABLE),
    ),
    "pyproject.toml": (
        (("project", "dependencies"), REQUIREMENTS),
        (("project", "optional-dependencies", "*"), REQUIREMENTS),
        (("dependency-groups", "*"), REQUIREMENTS),
        (("tool", "uv", "dev-dependencies"), REQUIREMENTS),
        (("tool", "uv", "constraint-dependencies"), REQUIREMENTS),
        (("tool", "uv", "override-dependencies"), REQUIREMENTS),
        (("build-system", "requires"), REQUIREMENTS),
        (("tool", "poetry", "dependencies"), TABLE),
        (("tool", "poetry", "group", "*", "dependencies"), TABLE),
    ),
    "Cargo.toml": (
        (("dependencies",), TABLE),
        (("dev-dependencies",), TABLE),
        (("build-dependencies",), TABLE),
        (("workspace", "dependencies"), TABLE),
        (("target", "*", "dependencies"), TABLE),
        (("target", "*", "dev-dependencies"), TABLE),
        (("target", "*", "build-dependencies"), TABLE),
    ),
}
READ_LOCKS = {
    "Cargo.lock",
    "bun.lock",
    "go.sum",
    "package-lock.json",
    "pnpm-lock.yaml",
    "poetry.lock",
    "pubspec.lock",
    "uv.lock",
    "yarn.lock",
}
VERSION_READ_FILES = frozenset(VERSION_MANIFESTS) | READ_LOCKS
DEPENDENCY_MANIFEST_FILES = (
    VERSION_READ_FILES
    | DEPENDENCY_LOCKS
    | {
        "Pipfile",
        "setup.cfg",
        "deno.json",
        "deno.jsonc",
        "go.mod",
        "Package.swift",
        "Podfile",
        "Gemfile",
        "composer.json",
    }
)
INSTALL_STEP = "run the project's install to write the file, "
KINDS = {".toml": "TOML", ".yaml": "YAML", ".yml": "YAML"}
KEPT: dict[str, dict[tuple[str, ...], object]] = {}
MAKING: dict[str, dict[tuple[str, ...], threading.Lock]] = {}
MAKING_LOCK = threading.Lock()
JSONC = re.compile(r'("(?:\\.|[^"\\])*")|//[^\n]*|/\*.*?\*/', re.DOTALL)
TRAILING_COMMA = re.compile(r",(\s*[}\]])")
# A file watcher answers late on a busy Mac; a listing gains nothing from it.
GIT_LISTING = ("git", "-c", "core.fsmonitor=")
SANDBOX_UV_CACHE = "HARD_ENG_SANDBOX_UV_CACHE"
SANDBOX_UV_TOOLS = "HARD_ENG_SANDBOX_UV_TOOLS"
SANDBOX_UV_FOLDER = "sandbox-uv-cache"
VISIBLE_TEMP = Path("/tmp")
SOURCE_FILE = ".hooks/hard-eng-source.json"
UNOWNED = (".hooks/", ".agents/", ".claude/")
NIGHTLY_CONFIGS: dict[Path, "NightlyConfig | None"] = {}
NIGHTLY_UNCONFIGURED: list[Path | None] = [None]


def register_nightly(
    root: Path, raw: object, *, once: bool = False
) -> "NightlyConfig | None":
    if once and (NIGHTLY_UNCONFIGURED[0] is root or root in NIGHTLY_CONFIGS):
        return None if NIGHTLY_UNCONFIGURED[0] is root else NIGHTLY_CONFIGS[root]
    if isinstance(raw, dict) and raw.get("enabled") is False:
        NIGHTLY_UNCONFIGURED[0] = root
        if NIGHTLY_CONFIGS:
            NIGHTLY_CONFIGS[root] = None
        return None
    from nightly_e2e import sync_nightly

    return sync_nightly(root, raw)


def nightly_config_for(root: Path) -> "NightlyConfig | None":
    if NIGHTLY_UNCONFIGURED[0] == root:
        return None
    if root in NIGHTLY_CONFIGS:
        return NIGHTLY_CONFIGS[root]
    path = root / "hard-eng.gates.json"
    if not path.is_file():
        NIGHTLY_UNCONFIGURED[0] = root
        return None
    raw_text = path.read_text(encoding="utf-8")
    if '"nightly_e2e"' not in raw_text:
        NIGHTLY_UNCONFIGURED[0] = root
        return None
    data = json.loads(raw_text)
    if not isinstance(data, dict) or "nightly_e2e" not in data:
        NIGHTLY_UNCONFIGURED[0] = root
        return None
    return register_nightly(root, data["nightly_e2e"])


def nightly_status(root: Path) -> str:
    try:
        cfg = nightly_config_for(root)
    except (OSError, ValueError, TypeError) as error:
        return f"\nNightly E2E: invalid config ({error})."
    if cfg is None:
        return ""
    from nightly_e2e import session_nightly_notice

    note = session_nightly_notice(root, cfg)
    return f"\n{note}" if note else ""


def check_nightly_plan(
    root: Path,
    applicable: Sequence[Path],
    base: str,
    stage: str,
    changed: Sequence[str] | set[str] = (),
) -> None:
    if (cfg := nightly_config_for(root)) is not None:
        from nightly_e2e_repair import check_nightly_repair

        check_nightly_repair(root, cfg, applicable, base, stage, changed)


def installed_record(root: Path) -> dict[str, object] | None:
    marker = root / SOURCE_FILE
    return (json_record(marker) or {}) if marker.is_file() else None


def installed_skill_folders(record: dict[str, object]) -> tuple[str, ...]:
    names = record.get("skills")
    if isinstance(names, list):
        return tuple(
            sorted(
                f".agents/skills/{name}/"
                for name in names
                if isinstance(name, str) and "/" not in name
            )
        )
    return ()


def installed_paths(root: Path) -> list[str]:
    """Folders Hard Eng installed at the repository root, as its install record lists them; an older record lists no skills."""
    if (record := installed_record(root)) is None:
        return []
    return [".hooks/", *installed_skill_folders(record)]


def scan_exclusions(
    root: Path, *, legacy_hooks: bool = False
) -> tuple[set[str], tuple[str, ...]]:
    if (record := installed_record(root)) is None:
        return set(), ()
    files = record.get("files")
    if isinstance(files, list):
        return {
            SOURCE_FILE,
            *(
                name
                for name in files
                if isinstance(name, str) and name.startswith(UNOWNED)
            ),
        }, ()
    skills = installed_skill_folders(record)
    return {SOURCE_FILE}, (".hooks/", *skills) if legacy_hooks else skills


def project_names(
    root: Path, names: list[str], *, legacy_hooks: bool = True
) -> list[str]:
    files, folders = scan_exclusions(root, legacy_hooks=legacy_hooks)
    if not files and not folders:
        return names
    return [
        name for name in names if name not in files and not name.startswith(folders)
    ]


def gate_input_names(root: Path, names: list[str], *, starting: bool) -> list[str]:
    kept: list[str] = []
    start = 0
    end = len(names)
    for record in [
        name
        for name in names
        if name[-12:] == "/SOURCE.json"
        and name[:15] == ".agents/skills/"
        and "/references/official/" in name[:-12]
    ]:
        skill, _, copy = record[15:-12].partition("/references/official/")
        if "/" in skill or "/" in copy or not os.path.isfile(f"{root}/{record}"):
            continue
        folder = record[:-11]
        size = len(folder)
        low = high = names.index(record, start)
        while low > start and names[low - 1][:size] == folder:
            low -= 1
        while high < end and names[high][:size] == folder:
            high += 1
        kept += names[start:low]
        start = high
    kept += names[start:]
    if not starting:
        return kept
    return [
        name
        for name in kept
        if not name.endswith((".md", ".yaml", ".yml"))
        or name.startswith(".github/workflows/")
        or (filename := name.rpartition("/")[2]) in PACKAGE_MANIFESTS
        or filename == "Chart.yaml"
        or "." not in filename.lstrip(".")
    ]


def is_gitlab_ci() -> bool:
    return os.environ.get("GITLAB_CI") == "true"


def is_ci_env() -> bool:
    return os.environ.get("GITHUB_ACTIONS") == "true" or is_gitlab_ci()


def git_folder(root: Path) -> Path:
    """The work tree's own Git folder: `.git`, or the folder that its `gitdir:` line names."""
    folder = root / ".git"
    if folder.is_file():
        folder = root / folder.read_text().split("gitdir:", 1)[1].strip()
    return folder


@contextmanager
def keeping(*scopes: str) -> Generator[None]:
    """Keep what keep() answers in each named scope until the block ends, also on an error."""
    opened = [name for name in scopes if name not in KEPT]
    for name in opened:
        KEPT[name] = {}
        MAKING[name] = {}
    try:
        yield
    finally:
        stop_keeping(*opened)


def stop_keeping(*scopes: str) -> None:
    """End these scopes before their block ends."""
    for scope in scopes:
        KEPT.pop(scope, None)
        MAKING.pop(scope, None)


def keep[T](scope: str, key: tuple[str, ...], make: Callable[[], T]) -> T:
    """The answer of make() for this key, asked one time while the scope is open, also when threads ask at once; asked each time when it is not."""
    store = KEPT.get(scope)
    if store is None:
        return make()
    if key not in store:
        with MAKING_LOCK:
            making = MAKING.get(scope, {}).setdefault(key, threading.Lock())
        with making:
            if key not in store:
                store[key] = make()
    return cast(T, store[key])


def json_record(path: Path) -> dict[str, object] | None:
    """The JSON object of a record file, or None when the file cannot be read or holds no object; read one time while a check keeps `records` open."""

    def read() -> dict[str, object] | None:
        try:
            record = json.loads(path.read_text())
        except (OSError, ValueError):
            return None
        return record if isinstance(record, dict) else None

    return keep("records", (str(path),), read)


def kept_text(path: Path) -> str:
    """Read a UTF-8 file once while `records` is open."""
    return keep("records", ("text", str(path)), path.read_text)


def tell_once(text: str) -> None:
    """Write the text to the error stream; while a check keeps its listings, each line only one time."""
    if "listings" not in KEPT:
        sys.stderr.write(text)
        return
    told: set[str] = keep("listings", ("told",), set)
    for line in text.splitlines(keepends=True):
        if line not in told:
            told.add(line)
            sys.stderr.write(line)


def background[T](
    work: Callable[[], T], errors: tuple[type[Exception], ...]
) -> Callable[[], T]:
    """Start work on its own thread now; the returned call waits, then gives the answer or raises the named error that ended the work."""
    done: list[T | Exception] = []

    def run() -> None:
        try:
            done.append(work())
        except errors as error:
            done.append(error)

    thread = threading.Thread(target=run)
    thread.start()

    def answer() -> T:
        thread.join()
        outcome = done[0] if done else OSError("background work stopped")
        if isinstance(outcome, Exception):
            raise outcome
        return outcome

    return answer


def parallel_map[T, U](
    work: Callable[[T], U], items: Sequence[T], max_workers: int = 8
) -> list[U]:
    """Run work across items with a bounded thread pool when there is more than one item."""
    if len(items) <= 1:
        return [work(item) for item in items]
    from concurrent.futures import ThreadPoolExecutor

    with ThreadPoolExecutor(max_workers=min(max_workers, len(items))) as pool:
        return list(pool.map(work, items))


def clean_tree(root: Path) -> tuple[str, bool] | None:
    """The commit that HEAD names and whether Git sees no change, submodules included."""
    status = subprocess.run(
        [
            "git",
            "--no-optional-locks",
            "status",
            "--porcelain=v2",
            "--branch",
            "--no-ahead-behind",
            "--ignore-submodules=none",
            "--untracked-files=normal",
        ],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    lines = status.stdout.splitlines()
    heads = [line.split()[2] for line in lines if line.startswith("# branch.oid ")]
    if status.returncode or len(heads) != 1 or not heads[0].isalnum():
        return None
    return heads[0], all(line.startswith("# ") for line in lines)


def syntax_errors() -> tuple[type[Exception], ...]:
    """PyYAML's error is no ValueError, and PyYAML is loaded only when a caller parses YAML."""
    yaml = sys.modules.get("yaml")
    return (ValueError, yaml.YAMLError) if yaml else (ValueError,)


def syntax_error(name: str, error: Exception) -> ValueError:
    mark = getattr(error, "problem_mark", None)
    where = f": line {mark.line + 1} column {mark.column + 1}" if mark else ""
    reason = getattr(error, "problem", None) or (str(error).splitlines() or [""])[0]
    kind = KINDS.get(Path(name).suffix, "JSON")
    return ValueError(f"{name} is not valid {kind}: {reason}{where}")


def parse_project_text[T](
    text: str,
    name: str,
    parse: Callable[[str], T] = json.loads,
    *,
    root: Path | None = None,
) -> T:
    try:
        parsed = parse(text)
    except syntax_errors() as error:
        raise syntax_error(name, error) from error
    if root is not None:
        if '"nightly_e2e"' not in text or not (
            isinstance(parsed, dict) and "nightly_e2e" in parsed
        ):
            NIGHTLY_UNCONFIGURED[0] = root
            if NIGHTLY_CONFIGS:
                NIGHTLY_CONFIGS[root] = None
        elif not (
            NIGHTLY_UNCONFIGURED[0] is root
            and isinstance(raw := parsed["nightly_e2e"], dict)
            and raw.get("enabled") is False
        ):
            register_nightly(root, parsed["nightly_e2e"])
    return parsed


def repository_name(path: Path, root: Path | None) -> str:
    if root is None:
        root = next(
            (
                parent
                for parent in path.parents
                if (parent / "hard-eng.gates.json").exists()
                or (parent / ".git").exists()
            ),
            path.parent,
        )
    return path.relative_to(root).as_posix()


def read_project_file[T](
    path: Path, root: Path | None = None, parse: Callable[[str], T] = json.loads
) -> T:
    try:
        return parse(path.read_text())
    except syntax_errors() as error:
        raise syntax_error(repository_name(path, root), error) from error


def group_locks(root: Path, groups: Iterable["Group"]) -> Generator[Path]:
    """The lock file that the install command of each group's lockfile gate reads."""
    for group in groups:
        for check in group["checks"]:
            name = INSTALL_LOCKS.get(check["command"][0])
            if check.get("role") == "lockfiles" and name:
                directory = root / group["path"]
                if name == "deno.lock":
                    from deno_setup import deno_workspace_root

                    directory = deno_workspace_root(directory, root)
                yield directory / name


def ignored_text(relative: object, step: str) -> str:
    return (
        f"{relative} is ignored by Git, so the install fails in a fresh clone. "
        f"`git check-ignore -v {relative}` names the rule, often in .gitignore; "
        f"remove that rule, {step}then commit {relative}"
    )


def missing_lock_error(directory: Path, name: str, message: str) -> ValueError:
    """The missing-lockfile message; when Git ignores the file, which need not exist, it names the rule to remove too."""
    ignored = not subprocess.run(
        ["git", "check-ignore", "-q", name], cwd=directory, check=False
    ).returncode
    if not ignored:
        return ValueError(message)
    prefix = subprocess.run(
        ["git", "rev-parse", "--show-prefix"],
        cwd=directory,
        capture_output=True,
        text=True,
        check=False,
    ).stdout.strip()
    return ValueError(f"{message}. {ignored_text(prefix + name, '')}")


def refuse_ignored_locks(
    root: Path, locks: Iterable[Path], listed: Container[str], *, ask_git: bool
) -> None:
    """A lock file that Git ignores is missing from a fresh clone; ask Git when the file is not on disk yet or is a link at setup."""
    pending: list[tuple[Path, bool]] = []
    for lockfile in locks:
        relative = lockfile.relative_to(root)
        written = lockfile.is_file()
        if written and not (ask_git and lockfile.is_symlink()):
            if str(relative) not in listed:
                raise ValueError(ignored_text(relative, ""))
        elif ask_git:
            pending.append((relative, written))
    if not pending:
        return
    done = subprocess.run(
        ["git", "check-ignore", "-z", "--stdin"],
        cwd=root,
        input="\0".join(relative.as_posix() for relative, _ in pending) + "\0",
        capture_output=True,
        text=True,
        check=False,
    )
    ignored = set(done.stdout.split("\0")) - {""}
    for relative, written in pending:
        if relative.as_posix() in ignored:
            raise ValueError(ignored_text(relative, "" if written else INSTALL_STEP))


def resolve_file_url(base: Path, spec: str) -> Path | None:
    """Resolve a local file path or file: URL relative to base; None for non-file schemes."""
    from urllib.parse import unquote, urljoin, urlparse

    base_uri = base.resolve().as_uri().rstrip("/") + "/"
    parsed = urlparse(urljoin(base_uri, spec))
    if parsed.scheme != "file":
        return None
    return Path(unquote(parsed.path)).resolve()


def replace_file(
    target: Path,
    content: bytes | str,
    mode: int | None = None,
    *,
    follow_symlink: bool = False,
) -> None:
    """Swap in the whole file atomically via mkstemp so readers never see partial writes."""
    from tool_setup import replace_file as atomic_replace

    atomic_replace(target, content, mode, follow_symlink=follow_symlink)


def git_stdout(root: Path, *args: str) -> str | None:
    """Run git in root and return stdout when exit code is 0, else None."""
    done = subprocess.run(
        ["git", *args],
        cwd=root,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        text=True,
        check=False,
    )
    return done.stdout if done.returncode == 0 else None


def dependency_free(directory: Path) -> bool:
    """Bun deletes the lockfile of a package that declares nothing to install."""
    path = directory / "package.json"
    manifest = read_project_file(path) if path.is_file() else None
    fields = (
        "dependencies",
        "devDependencies",
        "optionalDependencies",
        "peerDependencies",
    )
    return (
        isinstance(manifest, dict)
        and not manifest.get("workspaces")
        and not any(manifest.get(key) for key in fields)
    )


def expanded(value: object) -> bool:
    if isinstance(value, dict):
        return bool(value)
    return isinstance(value, list) and any(expanded(item) for item in value)


def json_text(
    value: object, layout: tuple[str, int, int], indent: str = "", used: int = 0
) -> str:
    unit, tab, width = layout
    if isinstance(value, list) and not expanded(value):
        flat = json.dumps(value, separators=(", ", ": "))
        if used + len(flat) <= width:
            return flat
    if not isinstance(value, (dict, list)) or not value:
        return json.dumps(value)
    inner = indent + unit
    entries = (
        [(f"{json.dumps(key)}: ", item) for key, item in value.items()]
        if isinstance(value, dict)
        else [("", item) for item in value]
    )
    last = len(entries) - 1
    body = ",\n".join(
        inner
        + head
        + json_text(
            item,
            layout,
            inner,
            len((inner + head).expandtabs(tab)) + (index < last),
        )
        for index, (head, item) in enumerate(entries)
    )
    opening, closing = "{}" if isinstance(value, dict) else "[]"
    return f"{opening}\n{body}\n{indent}{closing}"


def biome_formatters(
    path: Path, seen: set[Path]
) -> tuple[dict[str, int | str], dict[str, int | str]]:
    """The formatter and json.formatter options of a Biome file after the local files it extends."""
    path = path.resolve()
    if path in seen or not path.is_file():
        return {}, {}
    seen.add(path)
    try:
        text = JSONC.sub(lambda match: match[1] or "", path.read_text())
        config = json.loads(TRAILING_COMMA.sub(r"\1", text))
    except (OSError, ValueError):
        return {}, {}
    extends = config.get("extends", [])
    formatter: dict[str, int | str] = {}
    own: dict[str, int | str] = {}
    for name in [extends] if isinstance(extends, str) else extends:
        if not isinstance(name, str):
            continue
        inherited = biome_formatters(path.parent / name, seen)
        formatter, own = {**formatter, **inherited[0]}, {**own, **inherited[1]}
    return (
        {**formatter, **config.get("formatter", {})},
        {**own, **config.get("json", {}).get("formatter", {})},
    )


def workspace_matches(relative: str, members: list[str]) -> bool:
    return any(
        fnmatchcase(relative, pattern)
        for pattern in members
        if not pattern.startswith("!")
    ) and not any(
        fnmatchcase(relative, pattern[1:])
        for pattern in members
        if pattern.startswith("!")
    )


SIZED_SUFFIXES = (".py", ".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".mts")
SIZED_SUFFIXES += (".cts", ".dart", ".sh", ".bash")


def temporary_root() -> Path:
    """Biome skips its React rules for files below a hidden folder, so avoid one."""
    import tempfile

    root = Path(tempfile.gettempdir())
    hidden = any(part.startswith(".") for part in root.resolve().parts)
    return VISIBLE_TEMP if hidden else root


def shared_tool_folder() -> Path:
    runner_temp = os.environ.get("RUNNER_TEMP")
    return (Path(runner_temp) if runner_temp else temporary_root()) / "hard-eng-tools"


def persistent_tool_folder() -> Path:
    """Tool folder that survives across CI jobs when the runner exports persistent dirs."""
    if custom := os.environ.get("HARD_ENG_TOOLS_DIR"):
        return Path(custom)
    if runner_temp := os.environ.get("RUNNER_TEMP"):
        temp = Path(runner_temp).resolve()
        for key in ("MISE_STATE_DIR", "MISE_DATA_DIR", "MISE_CACHE_DIR"):
            if (val := os.environ.get(key)) and not Path(val).resolve().is_relative_to(
                temp
            ):
                return Path(val) / "hard-eng"
    return shared_tool_folder()


def sized_source(name: str) -> bool:
    if not name.endswith(SIZED_SUFFIXES):
        return False
    if "/." not in name and ("/" in name or name[0] != "."):
        return True
    base = name.rpartition("/")[2]
    return base[0] != "." or PurePosixPath(base).suffix in SIZED_SUFFIXES


PROBLEMS_FILE = ".hard-eng/problems.jsonl"
PROBLEMS_HEADER = "Hard Eng: open problems; close each with `python3 .hooks/hard-eng.py problem close <number>`:"
PROBLEM_KINDS = ("missing-file", "credential", "silent-tool-failure", "blocked")
CLAUDE_TEXT = (
    ".claude/rules/",
    ".claude/commands/",
    ".claude/agents/",
    ".claude/output-styles/",
)


def instruction_name(root: Path, name: str) -> bool:
    """An agent rule file, a Claude rule, command, agent or output style, a skill, or Markdown under its `references/`; an official copy beside its `SOURCE.json` is upstream text that `official_skills.py` rebuilds, so no edit here can change it."""
    if not name.endswith(".md"):
        return False
    base = name.rpartition("/")[2]
    if base == "SKILL.md" or base.startswith(("AGENTS", "CLAUDE")):
        return True
    if name.startswith(CLAUDE_TEXT):
        return True
    skill, found, rest = f"/{name}".partition("/references/")
    if not found:
        return False
    if rest.startswith("official/") and os.path.isfile(
        f"{root}{skill}/references/official/{rest[9:].partition('/')[0]}/SOURCE.json"
    ):
        return False
    return (root / skill[1:] / "SKILL.md").is_file()


def instruction_lint(
    root: Path, added: dict[str, list[tuple[int, str]]], changed: set[str]
) -> None:
    lint = {
        name: lines for name, lines in added.items() if instruction_name(root, name)
    }
    skills = [
        name
        for name in changed
        if name.startswith(".agents/skills/")
        and name.count("/") > 2
        and name.endswith(".md")
    ]
    if lint or skills:
        from rule_files import instruction_check

        instruction_check(root, lint, skills)


def problem_note(root: Path | str) -> str:
    if not os.access(f"{root}/{PROBLEMS_FILE}", os.F_OK):
        return ""
    from failures import problem_notice

    return problem_notice(Path(root))


def git_file(root: Path, base: str, name: str) -> str | None:
    """Read a committed file from `base`, cached while `references` is kept."""
    return keep(
        "references",
        ("git_file", str(root), base, name),
        lambda: git_stdout(root, "show", f"{base}:{name}"),
    )
