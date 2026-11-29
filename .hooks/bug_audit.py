"""Rank surviving bug-fix production files that lack property-based tests."""

import json
import posixpath
import re
import subprocess
from dataclasses import dataclass, field
from pathlib import Path, PurePosixPath

from gate_config import SOURCE_FILE
from plans import _is_test as is_test_path
from project_files import GIT_LISTING
from source_scan import JAVASCRIPT, code_without_comments, without_literals

BUG_COMMIT_RE = re.compile(
    r"\b(?:fix(?:e[ds]|ing)?|bug(?:fix)?|regress(?:ion|ed|es)?|revert(?:ed|s)?|hotfix)\b"
    r"|fixes\s*#",
    re.IGNORECASE,
)
UPDATE_COMMIT_RE = re.compile(
    r"\b(?:update\s+hard[\s-]eng|hard-eng/update)\b", re.IGNORECASE
)
PBT_PY_RE = re.compile(r"@(?:hypothesis\.)?given\b|\bRuleBasedStateMachine\b")
PBT_JS_RE = re.compile(
    r"\bfc\s*\.\s*(?:property|commands)\b|\b(?:test|it)(?:\.\w+)*\.prop\b"
)
PBT_RS_RE = re.compile(
    r"\bproptest!\s*[({[]|\bquickcheck\b|#\s*\[\s*(?:quickcheck|proptest)\b"
)
PBT_DART_RE = re.compile(r"\bGlados\d*\b|\bKiriCheck\b")
PBT_ANY_RE = re.compile(
    r"@given\b|\bRuleBasedStateMachine\b|\bfc\.property\b|\bfc\.commands\b"
    r"|\b(?:test|it)(?:\.\w+)*\.prop\b|\bproptest!\s*[({[]|\bquickcheck\b|\bGlados\d*\b"
)
HASH_COMMENT_RE = re.compile(r"(?m)#[^\n]*")
IMPORT_LINE_RE = re.compile(
    r"^\s*(?:import|from|export|(?:pub(?:\([^)]*\))?\s+)?use)\b|\brequire\s*\("
)
REL_IMPORT_RE = re.compile(
    r"""(?:from\s+|require\s*\(\s*|import\s+)['"](\.[^'"]*)['"]"""
)
PKG_STRING_IMPORT_RE = re.compile(
    r"""(?:from\s+|require\s*\(\s*|import\s+)['"]([^.'" ][^'"]*)['"]"""
)
PY_FROM_IMPORT_RE = re.compile(r"^\s*from\s+([A-Za-z_][\w.]*)\s+import\s+\(?([^)]+)\)?")
PY_MOD_IMPORT_RE = re.compile(r"^\s*(?:from|import)\s+([A-Za-z_][\w.]*)")
RS_USE_GROUP_RE = re.compile(
    r"^\s*(?:pub(?:\([^)]*\))?\s+)?use\s+([A-Za-z_][\w:]*)::\s*\{([^}]+)\}"
)
RS_MOD_IMPORT_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?use\s+([A-Za-z_][\w:]*)")
MONOREPO_ROOT_DIRS = frozenset(
    {
        "apps",
        "packages",
        "services",
        "libs",
        "crates",
        "modules",
        "workspaces",
        "plugins",
    }
)
IDENT_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
LOGIC_KEYWORD_RE = re.compile(
    r"(?:logic|pars|lex|token|valid|state|machine|math|calc|pric|bill|date|time|money|"
    r"currenc|serial|codec|encod|decod|format|canon|normaliz|domain|model|rule|guard|"
    r"check|invariant|policy|auth|perm|rbac|crypto|hash|diff|merge|graph|tree|sort|"
    r"search|query|filter|schedul|queue|sync|lock|eval|expr|ast|plan|score|rank|rate|"
    r"limit|quota|budget|tax|discount|ledger|balance|round|convert|transform|reconcil|"
    r"rls|ddl|sql|scan|audit)",
    re.IGNORECASE,
)

DOCS_CI_PREFIXES = (
    ".agents/",
    ".claude/",
    ".codex/",
    ".github/",
    ".gitlab/",
    "docs/",
    "features/",
)
DOCS_CI_NAMES = frozenset(
    {
        "README.md",
        "CHANGELOG.md",
        "PLAN.md",
        "DECISION.md",
        "PRODUCT.md",
        "DESIGN.md",
        "AGENTS.md",
        "AGENTS.override.md",
        "CLAUDE.md",
        ".gitlab-ci.yml",
    }
)
DOCS_SUFFIXES = frozenset({".md", ".txt", ".rst", ".adoc"})
CODE_SUFFIXES = frozenset(
    {
        ".py",
        ".pyi",
        ".js",
        ".mjs",
        ".cjs",
        ".jsx",
        ".ts",
        ".mts",
        ".cts",
        ".tsx",
        ".rs",
        ".dart",
        ".swift",
        ".go",
        ".kt",
        ".java",
        ".rb",
        ".ex",
        ".exs",
        ".c",
        ".cc",
        ".cpp",
        ".h",
        ".hpp",
        ".cs",
        ".sql",
        ".vue",
        ".svelte",
        ".astro",
        ".css",
        ".scss",
        ".less",
        ".html",
        ".json",
        ".jsonc",
        ".toml",
        ".yaml",
        ".yml",
        ".ini",
        ".cfg",
    }
)
LOW_SUFFIXES = frozenset(
    {
        ".css",
        ".scss",
        ".less",
        ".html",
        ".jsx",
        ".tsx",
        ".vue",
        ".svelte",
        ".astro",
        ".json",
        ".jsonc",
        ".toml",
        ".yaml",
        ".yml",
        ".ini",
        ".cfg",
    }
)
LOW_PATH_PARTS = frozenset(
    {
        "ui",
        "views",
        "view",
        "screens",
        "screen",
        "components",
        "component",
        "pages",
        "page",
        "styles",
        "style",
        "themes",
        "theme",
        "widgets",
        "widget",
        "layout",
        "layouts",
        "config",
        "configs",
        "settings",
        "migrations",
        "seeds",
        "assets",
    }
)
LOW_STEM_SUFFIXES = (
    "_ui",
    "_view",
    "_screen",
    "_widget",
    "_style",
    "_styles",
    "_theme",
    "_config",
    "_settings",
)


@dataclass
class FileBugStats:
    bug_commits: int = 0
    commits_with_tests: int = 0
    commits_without_tests: int = 0
    latest_commit: str = ""
    latest_subject: str = ""
    co_tests: set[str] = field(default_factory=set)


def _is_docs_or_ci(path: str) -> bool:
    pure = PurePosixPath(path)
    return (
        path.startswith(DOCS_CI_PREFIXES)
        or pure.name in DOCS_CI_NAMES
        or pure.suffix.lower() in DOCS_SUFFIXES
    )


def _is_production_file(path: str, installed: bool) -> bool:
    if _is_docs_or_ci(path):
        return False
    if installed and path.startswith(".hooks/"):
        return False
    pure = PurePosixPath(path)
    if is_test_path(pure):
        return False
    return pure.suffix.lower() in CODE_SUFFIXES or pure.name.startswith(".env")


def _priority_and_score(path: str, subject: str) -> tuple[str, int]:
    pure = PurePosixPath(path)
    suffix = pure.suffix.lower()
    stem_lower = pure.stem.lower()
    parts_lower = {part.lower() for part in pure.parts[:-1]}
    if (
        suffix in LOW_SUFFIXES
        or pure.name.startswith(".env")
        or bool(parts_lower & LOW_PATH_PARTS)
        or stem_lower.endswith(LOW_STEM_SUFFIXES)
        or stem_lower in LOW_PATH_PARTS
    ):
        return "LOW", 0
    score = (
        1 if LOGIC_KEYWORD_RE.search(path) or LOGIC_KEYWORD_RE.search(subject) else 0
    )
    return "HIGH", score


def _head_files(root: Path) -> set[str]:
    listed = subprocess.check_output(
        [*GIT_LISTING, "ls-files", "-z"],
        cwd=root,
        text=True,
        errors="replace",
    )
    return {name for name in listed.split("\0") if name}


def _git_bug_commits(
    root: Path, since: str | None, limit: int
) -> list[tuple[str, str, list[str]]]:
    cmd = [
        "git",
        "-c",
        "core.quotepath=off",
        "log",
        "--no-merges",
        "--format=%x1e%H%x1f%s",
        "--name-only",
    ]
    if since:
        if since.startswith("-"):
            raise ValueError(f"Invalid --since ref: {since}")
        cmd.append(f"{since}..HEAD")
    raw = subprocess.check_output(cmd, cwd=root, text=True, errors="replace")
    selected: list[tuple[str, str, list[str]]] = []
    for chunk in raw.split("\x1e"):
        if not chunk.strip():
            continue
        lines = chunk.splitlines()
        header = lines[0]
        if "\x1f" not in header:
            continue
        sha, subject = header.split("\x1f", 1)
        if not BUG_COMMIT_RE.search(subject) or UPDATE_COMMIT_RE.search(subject):
            continue
        files = [line.strip() for line in lines[1:] if line.strip()]
        if not files or all(_is_docs_or_ci(name) for name in files):
            continue
        selected.append((sha, subject, files))
        if len(selected) >= limit:
            break
    return selected


GENERIC_STEMS = frozenset({"index", "__init__", "mod", "main", "lib", "app", "init"})
IMPORT_STOPWORDS = frozenset(
    {
        "import",
        "from",
        "export",
        "require",
        "use",
        "pub",
        "crate",
        "super",
        "self",
        "package",
        "dart",
        "src",
        "lib",
        "app",
        "tests",
        "test",
        "const",
        "let",
        "var",
        "default",
        "type",
        "types",
        "hypothesis",
        "strategies",
        "given",
        "settings",
        "fast",
        "check",
        "proptest",
        "quickcheck",
        "glados",
        "pytest",
        "vitest",
        "jest",
    }
)
TEST_STEM_SUFFIXES = (
    ".test",
    ".spec",
    "_test",
    "_spec",
    ".prop",
    ".props",
    ".pbt",
    ".properties",
    "_prop",
    "_props",
    "_pbt",
    "_properties",
)


def _normalized_test_stem(path: str) -> str:
    stem = PurePosixPath(path).stem.lower()
    for suffix in TEST_STEM_SUFFIXES:
        if stem.endswith(suffix):
            stem = stem.removesuffix(suffix)
    if stem.startswith("test_"):
        stem = stem.removeprefix("test_")
    return stem


def _has_pbt_construct(name: str, text: str) -> bool:
    suffix = PurePosixPath(name).suffix.lower()
    if suffix in {".py", ".pyi"}:
        if "given" not in text and "RuleBasedStateMachine" not in text:
            return False
        code = HASH_COMMENT_RE.sub("", without_literals(name, text))
        return PBT_PY_RE.search(code) is not None
    if suffix in JAVASCRIPT:
        if "fc." not in text and ".prop" not in text:
            return False
        code = without_literals(name, code_without_comments(text, suffix))
        return PBT_JS_RE.search(code) is not None
    if suffix == ".rs":
        if "proptest" not in text and "quickcheck" not in text:
            return False
        code = without_literals(name, code_without_comments(text, ".rs"))
        return PBT_RS_RE.search(code) is not None
    if suffix == ".dart":
        if "Glados" not in text and "KiriCheck" not in text:
            return False
        code = without_literals(name, code_without_comments(text, ".dart"))
        return PBT_DART_RE.search(code) is not None
    return PBT_ANY_RE.search(text) is not None


@dataclass
class PbtTestMeta:
    stem: str
    lang: str
    pkg_root: str | None
    imported_words: set[str]
    pkg_mod_paths: list[tuple[str, ...]]
    resolved_rel_paths: set[str]


def _lang_family(path: str) -> str:
    suffix = PurePosixPath(path).suffix.lower()
    if suffix in JAVASCRIPT:
        return "js"
    if suffix in {".py", ".pyi"}:
        return "py"
    return suffix


def _package_root(path: str) -> str | None:
    parts = PurePosixPath(path).parts
    if len(parts) >= 3 and parts[0].lower() in MONOREPO_ROOT_DIRS:
        return f"{parts[0]}/{parts[1]}".lower()
    return None


def _resolve_rel_import(test_path: str, spec: str) -> str | None:
    parent = PurePosixPath(test_path).parent.as_posix()
    joined = spec if parent in {"", "."} else f"{parent}/{spec}"
    norm = posixpath.normpath(joined)
    if norm.startswith(".."):
        return None
    pure = PurePosixPath(norm)
    if pure.suffix.lower() in CODE_SUFFIXES:
        return pure.with_suffix("").as_posix().lower()
    return norm.lower()


def _rs_group_paths(base: tuple[str, ...], body: str) -> list[tuple[str, ...]]:
    out: list[tuple[str, ...]] = []
    for item in body.split(","):
        words = [s.lower() for s in IDENT_RE.findall(item.split(" as ", 1)[0])]
        if not words:
            continue
        out.append(base if words == ["self"] else (*base, *words))
    return out


def _py_rust_module_segments(line: str) -> list[tuple[str, ...]]:
    if match := PY_FROM_IMPORT_RE.match(line):
        base = tuple(s.lower() for s in IDENT_RE.findall(match[1]))
        out = [base] if base else []
        for item in match[2].split(","):
            if words := IDENT_RE.findall(item.split(" as ", 1)[0]):
                out.append((*base, words[0].lower()))
        return out
    if match := RS_USE_GROUP_RE.match(line):
        base = tuple(s.lower() for s in IDENT_RE.findall(match[1]))
        return _rs_group_paths(base, match[2])
    for pat in (PY_MOD_IMPORT_RE, RS_MOD_IMPORT_RE):
        if match := pat.match(line):
            segs = tuple(s.lower() for s in IDENT_RE.findall(match[1]))
            return [segs] if segs else []
    return []


def _non_rel_module_segments(line: str) -> list[tuple[str, ...]]:
    if REL_IMPORT_RE.search(line):
        return []
    out: list[tuple[str, ...]] = []
    for match in PKG_STRING_IMPORT_RE.finditer(line):
        segs = tuple(s.lower() for s in IDENT_RE.findall(match[1]))
        if segs:
            out.append(segs)
    return out or _py_rust_module_segments(line)


def _import_statements(name: str, text: str) -> list[str]:
    suffix = PurePosixPath(name).suffix.lower()
    if suffix in {".py", ".pyi"}:
        cleaned = HASH_COMMENT_RE.sub("", text)
    elif suffix == ".rs" or suffix in JAVASCRIPT:
        cleaned = code_without_comments(text, suffix)
    else:
        cleaned = text
    lines = cleaned.splitlines()
    stmts: list[str] = []
    idx = 0
    while idx < len(lines):
        line = lines[idx]
        idx += 1
        if not IMPORT_LINE_RE.search(line):
            continue
        buf = [line.rstrip("\\")]
        depth = line.count("(") - line.count(")") + line.count("{") - line.count("}")
        cont = line.rstrip().endswith("\\")
        while (depth > 0 or cont) and idx < len(lines) and len(buf) < 50:
            nxt = lines[idx]
            idx += 1
            buf.append(nxt.rstrip("\\"))
            depth += nxt.count("(") - nxt.count(")") + nxt.count("{") - nxt.count("}")
            cont = nxt.rstrip().endswith("\\")
        stmts.append(" ".join(buf))
    return stmts


def _parse_pbt_test_meta(name: str, text: str) -> PbtTestMeta:
    imported_words: set[str] = set()
    pkg_mod_paths: list[tuple[str, ...]] = []
    resolved_rel: set[str] = set()
    for line in _import_statements(name, text):
        imported_words.update(
            word.lower()
            for word in IDENT_RE.findall(line)
            if len(word) >= 3 and word.lower() not in IMPORT_STOPWORDS
        )
        for rel_match in REL_IMPORT_RE.finditer(line):
            if resolved := _resolve_rel_import(name, rel_match[1]):
                resolved_rel.add(resolved)
        pkg_mod_paths.extend(_non_rel_module_segments(line))
    return PbtTestMeta(
        stem=_normalized_test_stem(name),
        lang=_lang_family(name),
        pkg_root=_package_root(name),
        imported_words=imported_words,
        pkg_mod_paths=pkg_mod_paths,
        resolved_rel_paths=resolved_rel,
    )


def _scan_pbt_tests(root: Path, head_files: set[str]) -> dict[str, PbtTestMeta]:
    pbt_links: dict[str, PbtTestMeta] = {}
    for name in sorted(head_files):
        pure = PurePosixPath(name)
        if (
            not is_test_path(pure)
            or pure.suffix.lower() not in CODE_SUFFIXES
            or name.startswith(DOCS_CI_PREFIXES)
        ):
            continue
        path = root / name
        if not path.is_file() or path.is_symlink():
            continue
        text = path.read_text(errors="replace")
        if _has_pbt_construct(name, text):
            pbt_links[name] = _parse_pbt_test_meta(name, text)
    return pbt_links


def _target_keys(path: str) -> tuple[str, set[str], set[str]]:
    pure = PurePosixPath(path)
    stem = pure.stem.lower()
    no_ext = pure.with_suffix("").as_posix().lower()
    if stem in GENERIC_STEMS and len(pure.parts) >= 2:
        parent = pure.parts[-2].lower()
        target_paths = {no_ext, pure.parent.as_posix().lower()}
        return parent, ({parent} if len(parent) >= 3 else set()), target_paths
    return stem, ({stem} if len(stem) >= 3 else set()), {no_ext}


def _strip_src_prefix(parts: tuple[str, ...]) -> tuple[str, ...]:
    return parts[1:] if len(parts) >= 2 and parts[0] in {"src", "lib"} else parts


def _target_module_parts(
    path: str, prod_pkg: str
) -> tuple[tuple[str, ...], tuple[str, ...]]:
    pkg_segs = tuple(
        s.lower() for s in IDENT_RE.findall(PurePosixPath(prod_pkg).name.lower())
    )
    rel = [p.lower() for p in PurePosixPath(path).parts[2:]]
    if not rel:
        return pkg_segs, ()
    rel[-1] = PurePosixPath(rel[-1]).stem
    if rel[-1] in GENERIC_STEMS and len(rel) >= 2:
        rel.pop()
    mod = _strip_src_prefix(tuple(rel))
    if pkg_segs and len(mod) > len(pkg_segs) and mod[: len(pkg_segs)] == pkg_segs:
        mod = mod[len(pkg_segs) :]
    return pkg_segs, mod


def _module_path_matches(
    segs: tuple[str, ...],
    pkg_segs: tuple[str, ...],
    mod_parts: tuple[str, ...],
    prod_lang: str,
) -> bool:
    plen = len(pkg_segs)
    if not (plen and mod_parts):
        return False
    for idx in range(len(segs) - plen + 1):
        if segs[idx : idx + plen] != pkg_segs:
            continue
        tail = _strip_src_prefix(segs[idx + plen :])
        if tail == mod_parts or (prod_lang in {"py", ".rs"} and tail[:-1] == mod_parts):
            return True
    return False


def _test_links_target(
    meta: PbtTestMeta,
    path: str,
    prod_lang: str,
    prod_pkg: str | None,
    exact_stem: str,
    import_keys: set[str],
    target_paths: set[str],
) -> bool:
    if meta.lang != prod_lang:
        return False
    if meta.resolved_rel_paths & target_paths:
        return True
    if prod_pkg == meta.pkg_root:
        return meta.stem == exact_stem or bool(import_keys & meta.imported_words)
    if prod_pkg is not None:
        pkg_segs, mod_parts = _target_module_parts(path, prod_pkg)
        return any(
            _module_path_matches(segs, pkg_segs, mod_parts, prod_lang)
            for segs in meta.pkg_mod_paths
        )
    return False


def _file_pbt_coverage(
    root: Path,
    path: str,
    stats: FileBugStats,
    pbt_links: dict[str, PbtTestMeta],
) -> tuple[bool, list[str]]:
    exact_stem, import_keys, target_paths = _target_keys(path)
    prod_lang = _lang_family(path)
    prod_pkg = _package_root(path)
    linked = {
        name
        for name, meta in pbt_links.items()
        if _test_links_target(
            meta, path, prod_lang, prod_pkg, exact_stem, import_keys, target_paths
        )
    }
    has_pbt = bool(linked)
    if not has_pbt and path.endswith(".rs"):
        disk = root / path
        if disk.is_file() and not disk.is_symlink():
            has_pbt = _has_pbt_construct(path, disk.read_text(errors="replace"))
    cochanged_hints = sorted(
        name for name in (stats.co_tests & pbt_links.keys()) if name not in linked
    )
    return has_pbt, cochanged_hints


def audit_bugs(
    root: Path, since: str | None = None, limit: int = 50
) -> dict[str, object]:
    """Audit recent bug-fix commits and rank surviving production files lacking property tests."""
    if limit < 1:
        raise ValueError("--limit must be at least 1")
    head_files = _head_files(root)
    installed = (root / SOURCE_FILE).is_file() or not (root / "setup.py").is_file()
    commits = _git_bug_commits(root, since, limit)
    by_file: dict[str, FileBugStats] = {}
    for sha, subject, files in commits:
        commit_tests = {f for f in files if is_test_path(PurePosixPath(f))}
        has_test = bool(commit_tests)
        for name in files:
            if name not in head_files or not _is_production_file(name, installed):
                continue
            stats = by_file.setdefault(name, FileBugStats())
            stats.bug_commits += 1
            stats.commits_with_tests += int(has_test)
            stats.commits_without_tests += int(not has_test)
            if not stats.latest_commit:
                stats.latest_commit = sha[:12]
                stats.latest_subject = subject
            stats.co_tests.update(commit_tests)
    pbt_links = _scan_pbt_tests(root, head_files)
    rows: list[tuple[tuple[object, ...], dict[str, object]]] = []
    for path, stats in by_file.items():
        priority, logic_score = _priority_and_score(path, stats.latest_subject)
        has_pbt, cochanged_hints = _file_pbt_coverage(root, path, stats, pbt_links)
        row: dict[str, object] = {
            "path": path,
            "priority": priority,
            "bug_commits": stats.bug_commits,
            "commits_with_tests": stats.commits_with_tests,
            "commits_without_tests": stats.commits_without_tests,
            "has_pbt": has_pbt,
            "cochanged_pbt_hints": cochanged_hints,
            "latest_commit": stats.latest_commit,
            "latest_subject": stats.latest_subject,
        }
        sort_key = (
            has_pbt,
            priority != "HIGH",
            -logic_score,
            -stats.bug_commits,
            -stats.commits_without_tests,
            path,
        )
        rows.append((sort_key, row))
    rows.sort(key=lambda item: item[0])
    candidates = [row for _, row in rows]
    summary = {
        "high_without_pbt": sum(
            1 for r in candidates if r["priority"] == "HIGH" and not r["has_pbt"]
        ),
        "low_without_pbt": sum(
            1 for r in candidates if r["priority"] == "LOW" and not r["has_pbt"]
        ),
        "covered_with_pbt": sum(1 for r in candidates if r["has_pbt"]),
    }
    return {
        "commits_scanned": len(commits),
        "summary": summary,
        "candidates": candidates,
    }


def format_report(report: dict[str, object]) -> str:
    summary = report["summary"]
    candidates = report["candidates"]
    assert isinstance(summary, dict) and isinstance(candidates, list)
    lines = [
        (
            f"bug-audit: scanned {report['commits_scanned']} bug-fix commits; "
            f"{summary['high_without_pbt']} HIGH without PBT, "
            f"{summary['low_without_pbt']} LOW without PBT, "
            f"{summary['covered_with_pbt']} covered with PBT"
        )
    ]
    for item in candidates:
        assert isinstance(item, dict)
        pbt_tag = "pbt=yes" if item["has_pbt"] else "pbt=no"
        hints = item.get("cochanged_pbt_hints")
        hint_suffix = (
            f" [co-changed PBT hint: {', '.join(hints)}]"
            if isinstance(hints, list) and hints
            else ""
        )
        lines.append(
            f"  [{item['priority']}] {pbt_tag} fixes={item['bug_commits']} "
            f"tested={item['commits_with_tests']}/{item['bug_commits']} "
            f"{item['path']} ({item['latest_commit']}: {item['latest_subject']}){hint_suffix}"
        )
    return "\n".join(lines)


def bug_audit_command(root: Path, since: str | None, limit: int, as_json: bool) -> int:
    report = audit_bugs(root, since=since, limit=limit)
    print(json.dumps(report, indent=2) if as_json else format_report(report))
    return 0
