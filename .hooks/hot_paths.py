"""HE-HOT-PATH: Hard Eng's Semgrep rules join every security gate; `hot-paths` lists findings."""

import functools
import hashlib
import json
import math
import os
import re
import stat
import subprocess
import tempfile
from collections import Counter
from pathlib import Path, PurePosixPath
from typing import NamedTuple, TypedDict

import gate_schedule
from gate_config import (
    SOURCE_FILE,
    Gate,
    Group,
    listed_names,
    nonproduction_source,
)
from generated_marks import generated_sources
from source_scan import code_step, code_without_comments
from tool_setup import command_uv_env, managed_command

Place = TypedDict("Place", {"line": int, "col": int})
Span = TypedDict("Span", {"path": str, "start": Place, "end": Place})

RULES = (
    Path(__file__).resolve().parents[1] / ".agents/skills/he/semgrep/performance.yaml"
)
PYTHON_RULES = RULES.with_name("python.yaml")
GLOB_SPECIAL = re.compile(r"[][*?]")
EXCLUDED_LIST = "&excluded [\n"
EXCLUDED_ITEMS = re.compile(r"^( +)exclude:\n( +)(?=- )", re.MULTILINE)
BREAK = r"\s*"
NEEDED_BREAK = r"\s+"
FRAME = r"(?:setImmediate|requestAnimationFrame|requestIdleCallback|queueMicrotask)"
JS_SUFFIXES = {".js", ".jsx", ".mjs", ".cjs", ".ts", ".tsx", ".mts", ".cts"}
JS_FORMS = re.compile(
    "|".join(
        [
            rf"(?<![\w$.]){FRAME}{BREAK}\(",
            rf"(?<![\w$])(?:window|globalThis|self|global){BREAK}\.{BREAK}{FRAME}{BREAK}\(",
            rf"(?<![\w$.])process{BREAK}\.{BREAK}nextTick(?![\w$])",
            rf"(?<![\w$.])Promise{BREAK}\.{BREAK}resolve{BREAK}\({BREAK}\){BREAK}\.{BREAK}then(?![\w$])",
            rf"(?<![\w$.])await{NEEDED_BREAK}Promise{BREAK}\.{BREAK}resolve{BREAK}\({BREAK}\)",
            rf"(?<![\w$.])await{NEEDED_BREAK}null(?![\w$])",
        ]
    ),
    re.DOTALL,
)
JS_TIMEOUT = re.compile(
    rf"(?<![\w$.])(?:(?:window|globalThis|self|global){BREAK}\.{BREAK})?setTimeout{BREAK}\(",
    re.DOTALL,
)
PROMISE_TIMER_ESM = re.compile(
    r"import\s*(?:[A-Za-z_$][\w$]*\s*,\s*)?\{([^}]*)\}\s*from\s*[\"'](?:node:)?timers/promises[\"']",
    re.DOTALL,
)
PROMISE_TIMER_CJS = re.compile(
    r"^(?:const|let|var)\s*\{([^}]*)\}\s*=\s*require\s*\(\s*[\"'](?:node:)?timers/promises[\"']\s*\)",
    re.DOTALL | re.MULTILINE,
)
PROMISE_TIMER_ESM_BINDING = re.compile(
    r"(?<![\w$])setTimeout(?:\s+as\s+([A-Za-z_$][\w$]*))?(?![\w$])"
)
PROMISE_TIMER_CJS_BINDING = re.compile(
    r"(?<![\w$])setTimeout(?:\s*:\s*([A-Za-z_$][\w$]*))?(?![\w$])"
)
SHORT_NUMBER = re.compile(r"(?:\d+(?:\.\d*)?|\.\d+)")
GENERIC = r"(?:<[^()]*>)?"
DART_FORMS = re.compile(
    "|".join(
        [
            rf"(?<![\w$.])scheduleMicrotask{BREAK}\(",
            rf"(?<![\w$.])Timer{BREAK}\.{BREAK}run(?![\w$])",
            rf"(?<![\w$.])Future{BREAK}{GENERIC}{BREAK}\(",
            rf"(?<![\w$.])Future{BREAK}{GENERIC}{BREAK}\.{BREAK}microtask(?![\w$])",
            rf"(?<![\w$.])await{NEEDED_BREAK}null(?![\w$])",
        ]
    ),
    re.DOTALL,
)
DART_DELAY = re.compile(
    rf"(?<![\w$.])(?:Future{BREAK}{GENERIC}{BREAK}\.{BREAK}delayed|Timer){BREAK}\(",
    re.DOTALL,
)
SHORT_DURATION = re.compile(
    r"(?:const\s+)?Duration\s*(?:\.\s*zero|\(\s*\)|\(\s*(?:milliseconds|microseconds)\s*:\s*(?:\d|1[0-6])\s*\))"
)
CLOSERS = {"(": ")", "[": "]", "{": "}"}
CONTEXT_LINES = 3

# A per-rule wall clock fails a slow or loaded machine; the whole-scan limit still ends a runaway scan.
RULE_CLOCK = "0"


def findings(root: Path, targets: list[str], timeout: float) -> list[dict[str, object]]:
    reach = walked_files(root, targets)
    rules = rules_skipping([], root, None if reach.mixed else present_in(root, reach))
    command = managed_command(["semgrep", "scan", "--config", rules, "--metrics=off"])
    try:
        result = subprocess.run(
            [*command, "--quiet", "--json", "--timeout", RULE_CLOCK, *targets],
            cwd=root,
            env=command_uv_env(command),
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
    except subprocess.TimeoutExpired as error:
        raise ValueError(f"HE-HOT-PATH scan ran over {timeout:.0f}s") from error
    try:
        report = json.loads(result.stdout)
    except json.JSONDecodeError as error:
        raise ValueError(
            "HE-HOT-PATH scan failed: Semgrep gave no report. If the text below says uv "
            "cannot write its cache or reach the package index, run the same "
            "`python3 .hooks/hard-eng.py hot-paths` command where it can; in an agent "
            f"sandbox, ask approval to run it outside the sandbox. Output: {result.stderr[-500:]}"
        ) from error
    require_parsed(report.get("errors", []), root)
    return report["results"]


def call_arguments(text: str, start: int, suffix: str) -> list[str] | None:
    """The top-level arguments of the call whose text begins after its open bracket, or None when the text ends first."""
    arguments: list[str] = []
    depth, begin, index = 0, start, start
    templates: list[int] = []
    while index < len(text):
        char = text[index]
        if (end := code_step(text, index, suffix, templates)) is not None:
            index = end
            continue
        if char in CLOSERS:
            depth += 1
        elif char in CLOSERS.values():
            if depth == 0 and not templates:
                arguments.append(text[begin:index])
                return arguments
            depth -= 1
        elif char == "," and depth == 0 and not templates:
            arguments.append(text[begin:index])
            begin = index + 1
        index += 1
    return None


def promise_timer_names(source: str) -> set[str]:
    names: set[str] = set()
    for pattern, binding in (
        (PROMISE_TIMER_ESM, PROMISE_TIMER_ESM_BINDING),
        (PROMISE_TIMER_CJS, PROMISE_TIMER_CJS_BINDING),
    ):
        for block in pattern.findall(source):
            for match in binding.finditer(block):
                names.add(match[1] or "setTimeout")
    return names


def short_javascript_delay(arguments: list[str] | None) -> bool:
    if arguments is None or len(arguments) < 2:
        return True
    delay = arguments[1].strip()
    return bool(SHORT_NUMBER.fullmatch(delay)) and float(delay) < 17


def short_promise_delay(arguments: list[str] | None) -> bool:
    if arguments is None or not arguments:
        return True
    delay = arguments[0].strip()
    if delay in {"", "undefined"}:
        return True
    return bool(SHORT_NUMBER.fullmatch(delay)) and float(delay) < 17


def short_dart_delay(arguments: list[str] | None) -> bool:
    return arguments is None or bool(SHORT_DURATION.fullmatch(arguments[0].strip()))


def hidden_js_timeout(text: str, suffix: str, promise_names: set[str]) -> str | None:
    for call in JS_TIMEOUT.finditer(text):
        unqualified = "." not in call[0]
        checker = (
            short_promise_delay
            if unqualified and "setTimeout" in promise_names
            else short_javascript_delay
        )
        if checker(call_arguments(text, call.end(), suffix)):
            return " ".join(call[0].split())
    for name in sorted(promise_names - {"setTimeout"}):
        alias_calls = re.compile(rf"(?<![\w$.]){re.escape(name)}{BREAK}\(", re.DOTALL)
        for call in alias_calls.finditer(text):
            if short_promise_delay(call_arguments(text, call.end(), suffix)):
                return " ".join(call[0].split())
    return None


def hidden_deferral(text: str, suffix: str, file_text: str | None = None) -> str | None:
    """The first zero-delay or next-frame call that the text holds, as the text spells it."""
    dart = suffix == ".dart"
    forms = DART_FORMS if dart else JS_FORMS
    cleaned = code_without_comments(text, suffix)
    if found := forms.search(cleaned):
        return " ".join(found[0].split())
    if dart:
        for call in DART_DELAY.finditer(cleaned):
            if short_dart_delay(call_arguments(cleaned, call.end(), suffix)):
                return " ".join(call[0].split())
        return None
    full = cleaned if file_text is None else code_without_comments(file_text, suffix)
    return hidden_js_timeout(cleaned, suffix, promise_timer_names(full))


def span_text(lines: list[str], span: Span) -> str:
    """The unread lines with 3 lines around them: a call can start before the gap and end after it."""
    first = max(span["start"]["line"] - 1 - CONTEXT_LINES, 0)
    return "\n".join(lines[first : span["end"]["line"] + CONTEXT_LINES])


def refuse_hidden_deferrals(spans: list[Span], root: Path) -> None:
    """HE-HOT-PATH: a zero-delay or next-frame call in a part Semgrep could not read fails like one it read."""
    judged = [
        span
        for span in spans
        if Path(span["path"]).suffix in {*JS_SUFFIXES, ".dart"}
        and not span["path"].startswith(".agents/")
        and not nonproduction_source(Path(span["path"]))
    ]
    names = sorted({span["path"] for span in judged})
    generated = generated_sources(root, names) if names else set()
    found = []
    for span in judged:
        name = span["path"]
        if name in generated:
            continue
        lines = (root / name).read_text(errors="replace").splitlines()
        full = "\n".join(lines)
        if form := hidden_deferral(span_text(lines, span), Path(name).suffix, full):
            found.append(f"{name}:{span['start']['line']} ({form})")
    if found:
        raise ValueError(
            "HE-HOT-PATH: Semgrep could not read this code, and it holds a zero-delay or next-frame call: "
            + "; ".join(found)
            + ". Change that code until Semgrep reads it, then fix the call at its cause: run the work from the event, listener or animation that owns it."
        )


def require_parsed(errors: list[dict[str, object]], root: Path | None = None) -> None:
    """Fail on scan errors except files Semgrep parsed only in part; print those gaps, and fail on a timer call inside one."""
    spans = [
        kind[1]
        for kind in (error.get("type") for error in errors)
        if isinstance(kind, list) and kind[0] == "PartialParsing"
    ]
    if len(spans) != len(errors):
        raise ValueError(f"Semgrep reports scan errors: {str(errors)[:1000]}")
    for span in (span for gaps in spans for span in gaps):
        print(f"Semgrep partly scanned {span['path']}:{span['start']['line']}")
    if root is not None:
        refuse_hidden_deferrals([span for gaps in spans for span in gaps], root)


def describe(result: dict[str, object]) -> str:
    start, extra = result["start"], result["extra"]
    assert isinstance(start, dict) and isinstance(extra, dict)
    return f"{result['path']}:{start['line']} {extra['message']}"


SQL_SKIP_DIRS = frozenset(
    {
        ".git",
        ".agents",
        ".hooks",
        ".venv",
        "venv",
        "node_modules",
        "coverage",
        ".hard-eng",
    }
)


def _walk_sql_files(root: Path, paths: list[str] | None) -> list[str]:
    base = root.resolve()
    candidates: set[str] = set()
    for raw in paths or ["."]:
        target = (base / raw).resolve()
        if not target.is_relative_to(base) or not target.exists():
            continue
        items = [target] if target.is_file() else target.rglob("*.sql")
        for item in items:
            if not item.is_file() or item.is_symlink() or item.suffix != ".sql":
                continue
            rel = item.relative_to(base)
            if SQL_SKIP_DIRS & set(rel.parts) or nonproduction_source(rel):
                continue
            candidates.add(rel.as_posix())
    return sorted(candidates)


def sql_rls_results(root: Path, paths: list[str] | None) -> list[dict[str, object]]:
    sql_files = _walk_sql_files(root, paths)
    if not sql_files:
        return []
    from supabase_rls import RLS_AUTH_HEADER, rls_hits_for_files

    all_sql = _walk_sql_files(root, None)
    skipped = generated_sources(root, all_sql) if (root / ".git").exists() else set()
    ordered = [
        (name, (root / name).read_text(errors="replace"))
        for name in all_sql
        if name not in skipped
    ]
    wanted = {name for name in sql_files if name not in skipped}
    return [
        {
            "check_id": "uncached-rls-auth-sql",
            "path": name,
            "start": {"line": line, "col": 1},
            "extra": {"message": f"{RLS_AUTH_HEADER} ({call})"},
        }
        for name, line, call in rls_hits_for_files(ordered, wanted=wanted)
    ]


def scan_all(root: Path, timeout: float = 600, paths: list[str] | None = None) -> int:
    """List every finding in the named files, else the whole repository."""
    results = [*findings(root, paths or ["."], timeout), *sql_rls_results(root, paths)]
    for result in results:
        print(describe(result))
    print(f"HE-HOT-PATH: {len(results)} findings")
    return 1 if results else 0


def unowned_paths(names: list[str], generated: set[str]) -> list[str]:
    """Generated files, as their highest folder that holds nothing else."""
    files: Counter[PurePosixPath] = Counter()
    made: Counter[PurePosixPath] = Counter()
    for name in names:
        for folder in PurePosixPath(name).parents[:-1]:
            files[folder] += 1
            made[folder] += name in generated
    paths = set()
    for name in generated:
        folders = [
            folder
            for folder in PurePosixPath(name).parents[:-1]
            if made[folder] == files[folder]
        ]
        paths.add(f"{folders[-1]}/" if folders else name)
    return sorted(paths)


def git_prefix(directory: Path) -> str:
    """The folder's path from the Git root, which Semgrep anchors excludes to."""
    result = subprocess.run(
        ["git", "rev-parse", "--show-prefix"],
        cwd=directory,
        capture_output=True,
        text=True,
        check=False,
    )
    return result.stdout.strip() if result.returncode == 0 else ""


LANGUAGE_FILES: dict[str, tuple[frozenset[str], tuple[str, ...]]] = {
    "python": (frozenset({".py", ".pyi"}), ("python",)),
    "javascript": (frozenset(JS_SUFFIXES), ("node", "js")),
    "typescript": (frozenset(JS_SUFFIXES), ("node", "js")),
    "dart": (frozenset({".dart"}), ()),
    "swift": (frozenset({".swift"}), ()),
    "rust": (frozenset({".rs"}), ("run-cargo-script",)),
}
LANGUAGE_ALIASES = {"py": "python", "js": "javascript", "ts": "typescript"}
RULE_START = "\n  - id: "
SHEBANG_BYTES = 256
ANCHOR = re.compile(r"&([\w-]+)")
ALIAS = re.compile(r"\*([\w-]+)")


class Present(NamedTuple):
    languages: frozenset[str]
    suffixes: frozenset[str]


class RuleBlock(NamedTuple):
    text: str
    languages: tuple[str, ...] | None
    suffixes: frozenset[str] | None
    defines: frozenset[str]
    uses: frozenset[str]


class Reach:
    """The regular files that a scan can reach, and whether a symlink or nested repository sits in range."""

    def __init__(self) -> None:
        self.names: list[str] = []
        self.suffixes: set[str] = set()
        self.heads: list[str] = []
        self.mixed = False

    def add(self, name: str, mode: int) -> None:
        if stat.S_ISREG(mode):
            suffix = os.path.splitext(name)[1].lower()
            self.names.append(name)
            self.suffixes.add(suffix)
            if not suffix or mode & 0o111:
                self.heads.append(name)
        elif stat.S_ISLNK(mode) or stat.S_ISDIR(mode):
            self.mixed = True


def scanned_files(directory: Path) -> Reach:
    """The files that Git lists in a folder, read from the one listing that the scan already makes."""
    reach = Reach()
    base = f"{directory}/"
    for name in listed_names(directory):
        try:
            mode = os.lstat(base + name).st_mode
        except OSError:
            continue
        reach.add(name, mode)
    return reach


def walk_files(reach: Reach, path: str, name: str) -> None:
    with os.scandir(path) as entries:
        for entry in entries:
            child = entry.name if name == "." else f"{name}/{entry.name}"
            mode = entry.stat(follow_symlinks=False).st_mode
            if entry.name == ".git":
                reach.mixed = reach.mixed or name != "."
            elif stat.S_ISDIR(mode):
                walk_files(reach, entry.path, child)
            else:
                reach.add(child, mode)


def walked_files(root: Path, targets: list[str]) -> Reach:
    """The files below the named targets, read without Git."""
    reach = Reach()
    for target in targets:
        name = os.path.normpath(target)
        if os.path.isabs(name) or name.split("/")[0] == "..":
            reach.mixed = True
            continue
        try:
            path = os.path.join(root, name)
            mode = os.lstat(path).st_mode
            if stat.S_ISDIR(mode):
                walk_files(reach, path, name)
            else:
                reach.add(name, mode)
        except OSError:
            reach.mixed = True
    return reach


def present_in(directory: Path, reach: Reach) -> Present:
    """The speed languages of the reachable files: by suffix, and by a shebang line in an executable or extensionless file."""
    found = {
        language
        for language, (known, _) in LANGUAGE_FILES.items()
        if known & reach.suffixes
    }
    for name in reach.heads:
        if len(found) == len(LANGUAGE_FILES):
            break
        try:
            with open(directory / name, "rb") as handle:
                line = handle.readline(SHEBANG_BYTES)
        except OSError:
            continue
        if line.startswith(b"#!"):
            text = line.decode(errors="replace").lower()
            found.update(
                language
                for language, (_, words) in LANGUAGE_FILES.items()
                if any(word in text for word in words)
            )
    return Present(frozenset(found), frozenset(reach.suffixes))


def reach_present(directory: Path, reach: Reach, command: list[str]) -> Present | None:
    """What the scan holds, or None when every rule must stay: it scans ignored files, reaches outside the folder, or a symlink or nested repository sits in range."""
    if reach.mixed:
        return None
    found = _semgrep_scan_args(command, directory)
    base = directory.resolve()
    if found.no_git_ignore or any(
        not (base / target).resolve().is_relative_to(base) for target in found.targets
    ):
        return None
    return present_in(directory, reach)


def field_values(lines: list[str], key: str) -> list[str] | None:
    """The values of one field of a rule block, in `[a, b]` form or as a `- a` list; None when the field is missing or not a list."""
    for number, line in enumerate(lines):
        stripped = line.strip()
        if not stripped.startswith(f"{key}:"):
            continue
        rest = stripped.removeprefix(f"{key}:").strip()
        if rest.startswith("["):
            items = rest.strip("[]").split(",")
        else:
            items = []
            for follow in lines[number + 1 :]:
                if not follow.strip().startswith("- "):
                    break
                items.append(follow.strip()[2:])
        values = [item.strip().strip("\"'") for item in items if item.strip()]
        return values or None
    return None


def include_suffixes(lines: list[str]) -> frozenset[str] | None:
    """The suffixes that a rule's `paths.include` lists, or None when it lists anything else or nothing."""
    patterns = field_values(lines, "include")
    if patterns is None or not all(
        pattern.startswith("*.") and not GLOB_SPECIAL.search(pattern[1:])
        for pattern in patterns
    ):
        return None
    return frozenset(pattern[1:].lower() for pattern in patterns)


@functools.lru_cache(maxsize=2)
def rule_blocks(text: str) -> tuple[str, tuple[RuleBlock, ...]]:
    head, *parts = text.split(RULE_START)
    blocks = []
    for part in parts:
        lines = part.split("\n")
        languages = field_values(lines, "languages")
        blocks.append(
            RuleBlock(
                part,
                None if languages is None else tuple(languages),
                include_suffixes(lines),
                frozenset(ANCHOR.findall(part)),
                frozenset(ALIAS.findall(part)),
            )
        )
    return head, tuple(blocks)


def wanted(block: RuleBlock, present: Present) -> bool:
    """A rule stays when one of its languages occurs in the files; a rule of a language that this table does not name stays always."""
    if block.languages is None:
        return True
    for name in block.languages:
        language = LANGUAGE_ALIASES.get(name, name)
        if language == "generic":
            if block.suffixes is None or block.suffixes & present.suffixes:
                return True
        elif language not in LANGUAGE_FILES or language in present.languages:
            return True
    return False


def filtered_rules(text: str, present: Present) -> str:
    """The rules text with only the rules for the present languages, plus each rule block that defines a YAML anchor that a kept block reuses; the whole text when no rule would stay."""
    head, blocks = rule_blocks(text)
    keep = [wanted(block, present) for block in blocks]
    if not any(keep) or all(keep):
        return text
    definers: dict[str, list[int]] = {}
    for number, block in enumerate(blocks):
        for name in block.defines:
            definers.setdefault(name, []).append(number)
    pending = [number for number, kept in enumerate(keep) if kept]
    while pending:
        number = pending.pop()
        for name in blocks[number].uses & definers.keys():
            earlier = [other for other in definers[name] if other < number]
            if earlier and not keep[earlier[-1]]:
                keep[earlier[-1]] = True
                pending.append(earlier[-1])
    return head + "".join(
        RULE_START + block.text
        for block, kept in zip(blocks, keep, strict=True)
        if kept
    )


def rules_skipping(
    skipped: list[str], directory: Path, present: Present | None = None
) -> str:
    """Hard Eng's rules with generated paths excluded, so registry packs still scan them, and only the rules for the languages that the scanned files hold."""
    if not skipped and present is None:
        return os.path.relpath(RULES, directory)
    source = RULES.read_text()
    text = source if present is None else filtered_rules(source, present)
    if not skipped and text is source:
        return os.path.relpath(RULES, directory)
    entries = [json.dumps(name) for name in skipped]
    text = text.replace(
        EXCLUDED_LIST,
        EXCLUDED_LIST + "".join(f"          {entry},\n" for entry in entries),
        1,
    )
    text = EXCLUDED_ITEMS.sub(
        lambda found: (
            found[1]
            + "exclude:\n"
            + "".join(f"{found[2]}- {entry}\n" for entry in entries)
            + found[2]
        ),
        text,
    )
    target = Path(tempfile.gettempdir()) / "hard-eng-rules"
    target.mkdir(exist_ok=True)
    target /= hashlib.sha256(text.encode()).hexdigest()[:16] + ".yaml"
    if not target.exists():
        partial = target.with_suffix(f".{os.getpid()}")
        partial.write_text(text)
        os.replace(partial, target)
    return str(target)


def installed_paths(root: Path) -> list[str]:
    """Folders Hard Eng installed at the repository root, as its install record lists them; an older record lists no skills."""
    marker = root / SOURCE_FILE
    if not marker.is_file():
        return []
    try:
        record: object = json.loads(marker.read_text())
    except (OSError, ValueError):
        record = None
    skills = record.get("skills") if isinstance(record, dict) else None
    names: list[object] = skills if isinstance(skills, list) else []
    return [
        ".hooks/",
        *(
            f".agents/skills/{name}/"
            for name in names
            if isinstance(name, str) and "/" not in name
        ),
    ]


def semgrep_jobs() -> int:
    """Scale Semgrep's default worker count with CPU cores and available memory."""
    return gate_schedule.semgrep_job_budget(
        os.cpu_count() or 2, gate_schedule.available_memory_bytes()
    )


def scaled_semgrep_jobs(command: list[str]) -> list[str]:
    """Upgrade the template default `--jobs 2` without overriding custom job counts."""
    jobs = str(semgrep_jobs())
    scaled: list[str] = []
    index = 0
    while index < len(command):
        part = command[index]
        if part == "--jobs" and index + 1 < len(command) and command[index + 1] == "2":
            scaled.extend(["--jobs", jobs])
            index += 2
            continue
        scaled.append(f"--jobs={jobs}" if part == "--jobs=2" else part)
        index += 1
    return scaled


SEMGREP_VALUE_OPTIONS = frozenset(
    {
        "--config",
        "-c",
        "--jobs",
        "-j",
        "--output",
        "-o",
        "--timeout",
        "--exclude",
        "--include",
        "--exclude-rule",
        "--severity",
        "--lang",
        "-l",
        "--max-memory",
        "--max-target-bytes",
        "--metrics",
        "--baseline-commit",
        "--timeout-threshold",
        "--interfile-timeout",
        "--max-lines-per-finding",
        "--max-chars-per-line",
        "--exclude-product",
    }
)
NARROW_SEMGREP_OPTIONS = frozenset(
    {
        "--include",
        "--exclude",
        "--severity",
        "--lang",
        "-l",
        "--baseline-commit",
        "--exclude-minified-files",
        "--exclude-product",
    }
)
SEMGREP_DEFAULT_MAX_TARGET_BYTES = 1_000_000
STANDARD_SEMGREP_PACKS = frozenset(
    {"p/python", "p/javascript", "p/typescript", "p/react", "p/nextjs"}
)
SCANNABLE_SUFFIXES = frozenset(
    {
        ".py",
        ".pyi",
        *JS_SUFFIXES,
        ".html",
        ".htm",
        ".vue",
        ".svelte",
        ".dart",
        ".swift",
        ".rs",
        ".sql",
        ".prisma",
        ".plist",
    }
)


def _semgrep_scan_index(command: list[str]) -> int:
    index = command.index("scan") if "scan" in command else 0
    if not index or Path(command[index - 1]).name.split("@")[0] != "semgrep":
        return 0
    return index


def _normalize_semgrep_config(value: str, directory: Path) -> str:
    if value == "auto" or value.startswith(("p/", "r/", "s/", "http://", "https://")):
        return value
    return str((directory / value).resolve())


class _SemgrepArgs(NamedTuple):
    configs: set[str]
    targets: list[str]
    excluded_rules: set[str]
    narrowed: bool
    max_target_bytes: float | None
    no_git_ignore: bool


def _parse_max_target_bytes(value: str) -> float | None:
    text = value.strip()
    if not text or not text.isascii() or not text.isdecimal():
        return None
    limit = int(text)
    return math.inf if limit == 0 else float(limit)


def _semgrep_scan_args(command: list[str], directory: Path) -> _SemgrepArgs:
    start = _semgrep_scan_index(command)
    configs: set[str] = set()
    targets: list[str] = []
    excluded_rules: set[str] = set()
    narrowed = False
    max_target_bytes: float | None = float(SEMGREP_DEFAULT_MAX_TARGET_BYTES)
    no_git_ignore = False
    args = command[start + 1 :] if start else []
    index = 0
    while index < len(args):
        part = args[index]
        if part == "--":
            targets.extend(args[index + 1 :])
            break
        if not part.startswith("-") or part == "-":
            targets.append(part)
            index += 1
            continue
        flag, has_eq, value = part.partition("=")
        take_next = (
            not has_eq
            and flag in SEMGREP_VALUE_OPTIONS
            and index + 1 < len(args)
            and not args[index + 1].startswith("-")
        )
        value = args[index + 1] if take_next else value
        index += 2 if take_next else 1
        if flag in {"--config", "-c"}:
            configs.add(_normalize_semgrep_config(value, directory))
        elif flag == "--exclude-rule":
            excluded_rules.add(value)
        elif flag == "--max-target-bytes":
            if max_target_bytes is not None:
                max_target_bytes = (
                    _parse_max_target_bytes(value) if (has_eq or take_next) else None
                )
        elif flag == "--no-git-ignore":
            no_git_ignore = True
        elif flag in NARROW_SEMGREP_OPTIONS:
            narrowed = True
    return _SemgrepArgs(
        configs, targets, excluded_rules, narrowed, max_target_bytes, no_git_ignore
    )


def _child_covers_semgrep(parent: _SemgrepArgs, child: Group, child_dir: Path) -> bool:
    if parent.max_target_bytes is None:
        return False
    for gate in child["checks"]:
        if gate.get("role") != "security":
            continue
        found = _semgrep_scan_args(gate["command"], child_dir)
        if (
            found.targets == ["."]
            and not found.narrowed
            and parent.configs <= found.configs
            and found.excluded_rules <= parent.excluded_rules
            and found.max_target_bytes is not None
            and found.max_target_bytes >= parent.max_target_bytes
            and (not parent.no_git_ignore or found.no_git_ignore)
        ):
            return True
    return False


def _covered_semgrep_children(
    root: Path, base: Path, parent: _SemgrepArgs, groups: list[Group]
) -> list[Path]:
    matches = sorted(
        {
            child_dir
            for child in groups
            if (child_dir := (root / child["path"]).resolve()) != base
            and child_dir.is_relative_to(base)
            and _child_covers_semgrep(parent, child, child_dir)
        }
    )
    return [
        child
        for child in matches
        if not any(other != child and child.is_relative_to(other) for other in matches)
    ]


def _standard_configs_only(configs: set[str], root: Path) -> bool:
    security_dir = str((root / ".agents/skills/he/security").resolve())
    return all(
        config in STANDARD_SEMGREP_PACKS or config == security_dir for config in configs
    )


def _has_scannable_files(
    root: Path,
    directory: Path,
    names: list[str],
    excluded: tuple[str, ...],
    configs: set[str],
) -> bool:
    known_only = _standard_configs_only(configs, root)
    for name in names:
        if any(name.startswith(prefix) for prefix in excluded):
            continue
        if known_only and Path(name).suffix not in SCANNABLE_SUFFIXES:
            continue
        try:
            if (directory / name).stat().st_size > 0:
                return True
        except OSError:
            continue
    return False


def _semgrep_child_excludes(
    root: Path,
    directory: Path,
    gate: Gate,
    names: list[str],
    installed: list[str],
    prefix: str,
    every: list[Group] | None,
    selected: list[Group] | None,
) -> list[str] | None:
    if not every:
        return []
    base = directory.resolve()
    parent = _semgrep_scan_args(gate["command"], base)
    covered = _covered_semgrep_children(root, base, parent, every)
    if not covered:
        return []
    chosen = set(
        covered
        if selected is None
        else _covered_semgrep_children(root, base, parent, selected)
    )
    installed_prefixes = tuple(installed) if base == root.resolve() else ()
    prefixes = tuple(
        child.relative_to(base).as_posix().rstrip("/") + "/" for child in covered
    )
    if not _has_scannable_files(
        root, directory, names, (*installed_prefixes, *prefixes), parent.configs
    ):
        if set(covered) <= chosen:
            return None
        covered = [child for child in covered if child in chosen]
        kept = tuple(
            child.relative_to(base).as_posix().rstrip("/") + "/" for child in covered
        )
        if not covered or not _has_scannable_files(
            root, directory, names, (*installed_prefixes, *kept), parent.configs
        ):
            return []
    return [
        "--exclude=/"
        + GLOB_SPECIAL.sub(
            r"\\\g<0>",
            prefix + child.relative_to(base).as_posix().rstrip("/") + "/",
        )
        for child in covered
    ]


def semgrep_options(
    root: Path,
    group: Group,
    gate: Gate,
    command: list[str],
    every: list[Group] | None = None,
    selected: list[Group] | None = None,
) -> list[str]:
    """Add Hard Eng's rules to security scans, skip generated files and covered child packages, scale default jobs, give each rule no clock of its own."""
    directory = root / group["path"]
    if gate.get("role") == "security" and "p/python" in command:
        index = command.index("p/python") + 1
        command = [
            *command[:index],
            "--config",
            os.path.relpath(PYTHON_RULES, directory),
            "--exclude-rule",
            "python.lang.security.insecure-hash-algorithms.insecure-hash-algorithm-sha1",
            *command[index:],
        ]
    index = _semgrep_scan_index(command)
    if not index:
        return command
    if gate.get("role") == "security":
        reach = scanned_files(directory)
        names = reach.names
        unowned = unowned_paths(names, generated_sources(directory, names))
        prefix = git_prefix(directory)
        skipped = [
            "/" + GLOB_SPECIAL.sub(r"\\\g<0>", prefix + name) for name in unowned
        ]
        installed_list = installed_paths(root)
        child_excludes = _semgrep_child_excludes(
            root, directory, gate, names, installed_list, prefix, every, selected
        )
        if child_excludes is None:
            return []
        installed = [f"--exclude=/{name}" for name in installed_list]
        rules = [
            "--config",
            rules_skipping(
                skipped, directory, reach_present(directory, reach, command)
            ),
            *installed,
            *child_excludes,
        ]
        # --strict fails valid code Semgrep parses only in part; the report check prints those gaps.
        rest = [part for part in command[index + 1 :] if part != "--strict"]
        command = [*command[: index + 1], *rules, *rest]
    if "--timeout" not in command:
        command = [
            *command[: index + 1],
            "--timeout",
            RULE_CLOCK,
            *command[index + 1 :],
        ]
    return scaled_semgrep_jobs(command)
