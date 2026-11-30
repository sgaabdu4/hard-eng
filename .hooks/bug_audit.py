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
from source_scan import (
    JAVASCRIPT,
    blank_spans,
    code_without_comments,
    scanned_spans,
    without_literals,
)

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
JS_IMPORT_STR_RE = re.compile(r"""(?:from\s+|import\s+)['"]([^.'" ][^'"]*)['"]""")
JS_REQUIRE_STR_RE = re.compile(
    r"""(?:(?<![.\w$])|(?<=\.\.\.))(?:module\s*\.\s*)?require\s*\(\s*['"]([^.'" ][^'"]*)['"]\s*\)"""
)
TS_TYPE_ONLY_STMT_RE = re.compile(
    r"^\s*(?:export\s+type\b|"
    r"""(?:export\s+)?import\s+type(?:\s*[*{]|\s+[\w$]+(?:\s+from\s*['"]|\s*=\s*require\s*\()))"""
)
TS_NAMED_ONLY_RE = re.compile(r"^\s*(?:import|export)\s*\{([^}]*)\}\s*from\b")
JS_IMPORT_BEFORE_STR_RE = re.compile(
    r"(?:(?<![.\w$])(?:from|import)|(?:(?<![.\w$])|(?<=\.\.\.))(?:module\s*\.\s*)?require\s*\()$"
)
JS_LINE_JOIN_PAIRS = (
    (re.compile(r"(?:(?<![.\w$])(?:from|import)|[(])\s*$"), re.compile(r"""^['"]""")),
    (
        re.compile(
            r"(?:^\s*|[=(,;:]\s*|\b(?:return|await|default)\s+|module\s*\.\s*)require\s*$"
        ),
        re.compile(r"^\("),
    ),
    (re.compile(r"(?<![=!<>])=\s*$"), re.compile(r"^(?:module\s*\.\s*)?require\b")),
)
JS_TAIL_BARE_KW_RE = re.compile(
    r"^\s*(?:(?:export\s+)?import(?:\s+type)?|export(?:\s+type)?|type|as)\s*$|(?:\*\s+as|[,*])\s*$"
)
JS_HEAD_CONT_RE = re.compile(
    r"""^(?:from(?:\s*$|\s*['"])|as(?:\s*$|\s+[\w$])|=(?![=>]))"""
)
JS_HEAD_STMT_RE = re.compile(
    r"^(?:const|let|var|function|class|return|if|for|while|switch|try|throw)\b"
)
PY_FROM_IMPORT_RE = re.compile(r"^\s*from\s+([A-Za-z_][\w.]*)\s+import\s+\(?([^)]+)\)?")
PY_MOD_IMPORT_RE = re.compile(r"^\s*(?:from|import)\s+([A-Za-z_][\w.]*)")
RS_USE_STMT_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?use\s+([^;]+)")
MONOREPO_ROOT_DIRS = frozenset(
    ("apps", "packages", "services", "libs", "crates", "modules", "workspaces")
    + ("plugins",)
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
    ("README.md", "CHANGELOG.md", "PLAN.md", "DECISION.md", "PRODUCT.md", "DESIGN.md")
    + ("AGENTS.md", "AGENTS.override.md", "CLAUDE.md", ".gitlab-ci.yml")
)
DOCS_SUFFIXES = frozenset({".md", ".txt", ".rst", ".adoc"})
CODE_SUFFIXES = frozenset(
    (".py", ".pyi", ".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx")
    + (".rs", ".dart", ".swift", ".go", ".kt", ".java", ".rb", ".ex", ".exs", ".c")
    + (".cc", ".cpp", ".h", ".hpp", ".cs", ".sql", ".vue", ".svelte", ".astro")
    + (".css", ".scss", ".less", ".html", ".json", ".jsonc", ".toml", ".yaml")
    + (".yml", ".ini", ".cfg")
)
LOW_SUFFIXES = frozenset(
    (".css", ".scss", ".less", ".html", ".jsx", ".tsx", ".vue", ".svelte", ".astro")
    + (".json", ".jsonc", ".toml", ".yaml", ".yml", ".ini", ".cfg")
)
LOW_PATH_PARTS = frozenset(
    ("ui", "views", "view", "screens", "screen", "components", "component", "pages")
    + ("page", "styles", "style", "themes", "theme", "widgets", "widget", "layout")
    + ("layouts", "config", "configs", "settings", "migrations", "seeds", "assets")
)
LOW_STEM_SUFFIXES = (
    "_ui",
    "_view",
    "_screen",
    "_widget",
    "_style",
    "_styles",
    "_theme",
) + ("_config", "_settings")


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
    ("import", "from", "export", "require", "use", "pub", "crate", "super", "self")
    + ("package", "dart", "src", "lib", "app", "tests", "test", "const", "let", "var")
    + ("default", "type", "types", "hypothesis", "strategies", "given", "settings")
    + ("fast", "check", "proptest", "quickcheck", "glados", "pytest", "vitest", "jest")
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
) + ("_prop", "_props", "_pbt", "_properties")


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
    js_pkg_imports: list[tuple[str, str]]
    resolved_rel_paths: set[str]
    uses_bun: bool = False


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


def _split_top_commas(text: str) -> list[str]:
    parts: list[str] = []
    depth, start = 0, 0
    for idx, ch in enumerate(text):
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth = max(0, depth - 1)
        elif ch == "," and depth == 0:
            parts.append(text[start:idx])
            start = idx + 1
    parts.append(text[start:])
    return parts


def _expand_rs_use_tree(base: tuple[str, ...], expr: str) -> list[tuple[str, ...]]:
    text = expr.strip()
    if not text:
        return []
    if "{" not in text:
        words = [s.lower() for s in IDENT_RE.findall(text.split(" as ", 1)[0])]
        if not words:
            return []
        return [base] if words == ["self"] and base else [(*base, *words)]
    open_idx, close_idx = text.find("{"), text.rfind("}")
    if close_idx <= open_idx:
        return []
    prefix = (*base, *(s.lower() for s in IDENT_RE.findall(text[:open_idx])))
    out: list[tuple[str, ...]] = []
    for item in _split_top_commas(text[open_idx + 1 : close_idx]):
        out.extend(_expand_rs_use_tree(prefix, item))
    return out


def _py_rust_module_segments(line: str) -> list[tuple[str, ...]]:
    if match := PY_FROM_IMPORT_RE.match(line):
        base = tuple(s.lower() for s in IDENT_RE.findall(match[1]))
        out = [base] if base else []
        for item in match[2].split(","):
            if words := IDENT_RE.findall(item.split(" as ", 1)[0]):
                out.append((*base, words[0].lower()))
        return out
    if match := RS_USE_STMT_RE.match(line):
        return _expand_rs_use_tree((), match[1])
    if match := PY_MOD_IMPORT_RE.match(line):
        segs = tuple(s.lower() for s in IDENT_RE.findall(match[1]))
        return [segs] if segs else []
    return []


def _is_ts_type_only_item(item: str) -> bool:
    parts = item.split()
    if not parts or parts[0] != "type":
        return False
    return (len(parts) == 2 and parts[1] != "as") or (
        len(parts) >= 4 and parts[2] == "as"
    )


def _is_ts_type_only_import(line: str) -> bool:
    if TS_TYPE_ONLY_STMT_RE.match(line):
        return True
    if match := TS_NAMED_ONLY_RE.match(line):
        items = [part.strip() for part in match[1].split(",") if part.strip()]
        return bool(items) and all(_is_ts_type_only_item(item) for item in items)
    return False


def _js_pkg_specifiers(line: str) -> list[tuple[str, str]]:
    out = [(m[1], "import") for m in JS_IMPORT_STR_RE.finditer(line)]
    out.extend((m[1], "require") for m in JS_REQUIRE_STR_RE.finditer(line))
    return out


def _clean_js_for_imports(text: str, suffix: str) -> str:
    no_comments = code_without_comments(text, suffix)
    spans: list[tuple[int, int]] = []
    prev_end = 0
    for is_comment, start, close, _ in scanned_spans(no_comments, suffix):
        last_code = prev_end + len(no_comments[prev_end:start].rstrip())
        prev_end = close
        if (
            is_comment
            or no_comments[start : start + 1] in {"`", "}"}
            or not JS_IMPORT_BEFORE_STR_RE.search(
                no_comments, max(0, last_code - 32), last_code
            )
        ):
            spans.append((start, close))
    return blank_spans(no_comments, spans)


def _clean_imports_text(name: str, text: str) -> tuple[str, bool]:
    suffix = PurePosixPath(name).suffix.lower()
    if suffix in {".py", ".pyi"}:
        return HASH_COMMENT_RE.sub("", text), False
    if suffix in JAVASCRIPT:
        return _clean_js_for_imports(text, suffix), True
    if suffix == ".rs":
        return code_without_comments(text, suffix), False
    return text, False


def _next_non_empty_lines(lines: list[str]) -> list[str]:
    nxt = [""] * len(lines)
    seen = ""
    for i in range(len(lines) - 1, -1, -1):
        nxt[i] = seen
        if stripped := lines[i].strip():
            seen = stripped
    return nxt


def _js_tail_continues(tail: str, next_ne: str) -> bool:
    if any(t.search(tail) and h.match(next_ne) for t, h in JS_LINE_JOIN_PAIRS):
        return True
    return bool(
        JS_HEAD_CONT_RE.match(next_ne)
        or (JS_TAIL_BARE_KW_RE.search(tail) and not JS_HEAD_STMT_RE.match(next_ne))
    )


def _line_continues(last_ne: str, next_ne: str, is_js: bool) -> bool:
    if last_ne.endswith("\\"):
        return True
    if not is_js or not next_ne:
        return False
    tail = last_ne.rsplit(";", 1)[-1]
    if not tail.strip() or '"' in tail or "'" in tail:
        return False
    return _js_tail_continues(tail, next_ne)


def _import_statements(name: str, text: str) -> list[str]:
    cleaned, is_js = _clean_imports_text(name, text)
    lines = cleaned.splitlines()
    next_ne = _next_non_empty_lines(lines) if is_js else []
    stmts: list[str] = []
    idx = 0
    while idx < len(lines):
        line = lines[idx]
        idx += 1
        if not IMPORT_LINE_RE.search(line):
            continue
        buf = [line.rstrip("\\")]
        depth = line.count("(") - line.count(")") + line.count("{") - line.count("}")
        last_ne = line.rstrip()
        while (
            (
                depth > 0
                or _line_continues(last_ne, next_ne[idx - 1] if is_js else "", is_js)
            )
            and idx < len(lines)
            and len(buf) < 50
        ):
            nxt = lines[idx]
            idx += 1
            buf.append(nxt.rstrip("\\"))
            depth += nxt.count("(") - nxt.count(")") + nxt.count("{") - nxt.count("}")
            if stripped := nxt.rstrip():
                last_ne = stripped
        stmts.append(" ".join(buf))
    return stmts


def _iter_import_units(name: str, text: str, lang: str) -> list[str]:
    stmts = _import_statements(name, text)
    if lang != "js":
        return stmts
    return [
        part
        for raw in stmts
        for chunk in raw.split(";")
        if (part := chunk.strip()) and not _is_ts_type_only_import(part)
    ]


def _collect_js_alias_words(
    specs: list[tuple[str, str]], imported_words: set[str]
) -> None:
    for spec, _ in specs:
        if not spec.startswith(("@/", "~/", "#", "src/")):
            continue
        pure = PurePosixPath(spec.lstrip("#@~").lstrip("/"))
        stem = (
            pure.stem.lower()
            if pure.suffix.lower() in CODE_SUFFIXES
            else pure.name.lower()
        )
        if stem == "index" and pure.parent.name:
            stem = pure.parent.name.lower()
        if len(stem) >= 3 and stem not in IMPORT_STOPWORDS:
            imported_words.add(stem)


def _parse_pbt_test_meta(name: str, text: str) -> PbtTestMeta:
    lang = _lang_family(name)
    imported_words: set[str] = set()
    pkg_mod_paths: list[tuple[str, ...]] = []
    js_pkg_imports: list[tuple[str, str]] = []
    resolved_rel: set[str] = set()
    for line in _iter_import_units(name, text, lang):
        for rel_match in REL_IMPORT_RE.finditer(line):
            if resolved := _resolve_rel_import(name, rel_match[1]):
                resolved_rel.add(resolved)
        if lang == "js":
            specs = _js_pkg_specifiers(line)
            js_pkg_imports.extend(specs)
            _collect_js_alias_words(specs, imported_words)
            continue
        imported_words.update(
            word.lower()
            for word in IDENT_RE.findall(line)
            if len(word) >= 3 and word.lower() not in IMPORT_STOPWORDS
        )
        if not REL_IMPORT_RE.search(line):
            pkg_mod_paths.extend(_py_rust_module_segments(line))
    return PbtTestMeta(
        stem=_normalized_test_stem(name),
        lang=lang,
        pkg_root=_package_root(name),
        imported_words=imported_words,
        pkg_mod_paths=pkg_mod_paths,
        js_pkg_imports=js_pkg_imports,
        resolved_rel_paths=resolved_rel,
    )


def _test_uses_bun(
    test_path: str, js_specs: list[tuple[str, str]], bun_dirs: set[str]
) -> bool:
    specs = {spec.strip().lower() for spec, _ in js_specs}
    if specs & {"bun:test", "bun"}:
        return True
    if not bun_dirs:
        return False
    if "" in bun_dirs:
        return True
    return any(
        anc.as_posix().lower() in bun_dirs
        for anc in PurePosixPath(test_path).parents
        if anc != PurePosixPath(".")
    )


def _scan_pbt_tests(
    root: Path, head_files: set[str], bun_dirs: set[str]
) -> dict[str, PbtTestMeta]:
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
            meta = _parse_pbt_test_meta(name, text)
            meta.uses_bun = _test_uses_bun(name, meta.js_pkg_imports, bun_dirs)
            pbt_links[name] = meta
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


def _strip_src_prefix(parts: tuple[str, ...], lang: str = "") -> tuple[str, ...]:
    roots = {"src"} if lang in {"py", "js"} else {"src", "lib"}
    return parts[1:] if len(parts) >= 2 and parts[0] in roots else parts


def _target_module_parts(
    path: str, prod_pkg: str, lang: str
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
    mod = _strip_src_prefix(tuple(rel), lang)
    if pkg_segs and len(mod) > len(pkg_segs) and mod[: len(pkg_segs)] == pkg_segs:
        mod = mod[len(pkg_segs) :]
    return pkg_segs, mod


@dataclass
class JsPkgManifest:
    name: str | None = None
    exports: dict[str, object] = field(default_factory=dict)


def _parse_exports_map(raw_exports: object) -> dict[str, object]:
    if isinstance(raw_exports, (str, list)):
        return {".": raw_exports}
    if not isinstance(raw_exports, dict) or not raw_exports:
        return {}
    if not any(isinstance(k, str) and k.startswith(".") for k in raw_exports):
        return {".": raw_exports}
    return {
        key.lower(): val
        for key, val in raw_exports.items()
        if isinstance(key, str) and (key == "." or key.startswith("./"))
    }


def _load_pkg_manifest(root: Path, prod_pkg: str) -> JsPkgManifest:
    pkg_json = root / prod_pkg / "package.json"
    if not pkg_json.is_file() or pkg_json.is_symlink():
        return JsPkgManifest()
    try:
        data = json.loads(pkg_json.read_text(errors="replace"))
    except ValueError:
        return JsPkgManifest()
    if not isinstance(data, dict):
        return JsPkgManifest()
    raw_name = data.get("name")
    name = (
        raw_name.strip().lower()
        if isinstance(raw_name, str) and raw_name.strip()
        else None
    )
    return JsPkgManifest(name=name, exports=_parse_exports_map(data.get("exports")))


def _resolve_export_leaf(value: str, prod_pkg: str, stem: str | None) -> str | None:
    if not value.startswith("./"):
        return None
    raw = value.replace("*", stem) if stem is not None else value
    if raw.endswith(".d.ts") or "*" in raw:
        return None
    rel = posixpath.normpath(raw)
    if rel == ".." or rel.startswith("../"):
        return None
    return f"{prod_pkg}/{rel}".lower()


def _resolve_export_cond(
    value: object,
    cond: str,
    prod_pkg: str,
    uses_bun: bool,
    stem: str | None = None,
) -> str | None:
    if isinstance(value, str):
        return _resolve_export_leaf(value, prod_pkg, stem)
    if isinstance(value, list):
        for sub in value:
            if found := _resolve_export_cond(sub, cond, prod_pkg, uses_bun, stem):
                return found
        return None
    if isinstance(value, dict):
        active = (
            {cond, "bun", "node-addons", "node", "default"}
            if uses_bun
            else {cond, "module-sync", "node-addons", "node", "default"}
        )
        for key, subval in value.items():
            if key in active and (
                found := _resolve_export_cond(subval, cond, prod_pkg, uses_bun, stem)
            ):
                return found
    return None


def _match_wildcard_key(pat: str, export_key: str) -> tuple[int, int, str] | None:
    if pat.count("*") != 1:
        return None
    pre, suf = pat.split("*", 1)
    if (
        len(export_key) < len(pre) + len(suf)
        or not export_key.startswith(pre)
        or not export_key.endswith(suf)
    ):
        return None
    end = len(export_key) - len(suf) if suf else len(export_key)
    return len(pre), len(suf), export_key[len(pre) : end]


def _resolve_exports_entry(
    export_key: str,
    cond: str,
    prod_pkg: str,
    exports: dict[str, object],
    uses_bun: bool,
) -> tuple[bool, str | None]:
    if export_key in exports:
        return True, _resolve_export_cond(exports[export_key], cond, prod_pkg, uses_bun)
    best: tuple[int, int, str, object] | None = None
    for pat, val in exports.items():
        if matched := _match_wildcard_key(pat, export_key):
            rank = (matched[0], matched[1])
            if best is None or rank > (best[0], best[1]):
                best = (rank[0], rank[1], matched[2], val)
    if best is None:
        return False, None
    return True, _resolve_export_cond(best[3], cond, prod_pkg, uses_bun, best[2])


def _export_norm_matches(norm_low: str, target: "ProdTarget") -> bool:
    if PurePosixPath(norm_low).suffix in CODE_SUFFIXES:
        return norm_low == target.path.lower()
    return norm_low.removesuffix("/index") in target.target_paths


def _split_js_spec(spec: str) -> tuple[str, str]:
    low = spec.strip().lower()
    parts = [p for p in low.split("/") if p]
    if low.startswith("@") and len(parts) >= 2:
        return f"{parts[0]}/{parts[1]}", "/".join(parts[2:])
    return (parts[0], "/".join(parts[1:])) if parts else ("", "")


def _js_pkg_name_matches(spec_pkg: str, prod_pkg: str, manifest: JsPkgManifest) -> bool:
    if spec_pkg.startswith("@"):
        return manifest.name is not None and spec_pkg == manifest.name
    if manifest.name is not None:
        return spec_pkg == manifest.name
    return spec_pkg == PurePosixPath(prod_pkg).name.lower()


@dataclass
class ProdTarget:
    path: str
    lang: str
    pkg: str | None
    exact_stem: str
    import_keys: set[str]
    target_paths: set[str]
    manifest: JsPkgManifest = field(default_factory=JsPkgManifest)


def _js_pkg_import_matches(
    spec: str,
    cond: str,
    mod_parts: tuple[str, ...],
    target: ProdTarget,
    uses_bun: bool,
) -> bool:
    if target.pkg is None:
        return False
    spec_pkg, raw_subpath = _split_js_spec(spec)
    if not _js_pkg_name_matches(spec_pkg, target.pkg, target.manifest):
        return False
    export_key = "." if not raw_subpath else f"./{raw_subpath}"
    matched_exports, resolved = _resolve_exports_entry(
        export_key, cond, target.pkg, target.manifest.exports, uses_bun
    )
    if matched_exports:
        return resolved is not None and _export_norm_matches(resolved, target)
    if not raw_subpath:
        return False
    sub_parts = _strip_src_prefix(
        tuple(p for p in raw_subpath.removesuffix("/index").split("/") if p), "js"
    )
    return sub_parts == mod_parts


def _py_rs_module_matches(
    segs: tuple[str, ...],
    pkg_segs: tuple[str, ...],
    mod_parts: tuple[str, ...],
    lang: str,
) -> bool:
    plen = len(pkg_segs)
    if not (plen and mod_parts):
        return False
    for idx in range(len(segs) - plen + 1):
        if segs[idx : idx + plen] != pkg_segs:
            continue
        tail = _strip_src_prefix(segs[idx + plen :], lang)
        if tail == mod_parts or tail[:-1] == mod_parts:
            return True
    return False


def _pkg_import_links_target(meta: PbtTestMeta, target: ProdTarget) -> bool:
    if target.pkg is None:
        return False
    pkg_segs, mod_parts = _target_module_parts(target.path, target.pkg, target.lang)
    if target.lang == "js":
        return any(
            _js_pkg_import_matches(spec, cond, mod_parts, target, meta.uses_bun)
            for spec, cond in meta.js_pkg_imports
        )
    return target.pkg != meta.pkg_root and any(
        _py_rs_module_matches(segs, pkg_segs, mod_parts, target.lang)
        for segs in meta.pkg_mod_paths
    )


def _test_links_target(meta: PbtTestMeta, target: ProdTarget) -> bool:
    if meta.lang != target.lang:
        return False
    if meta.resolved_rel_paths & target.target_paths:
        return True
    if target.pkg == meta.pkg_root and (
        meta.stem == target.exact_stem or bool(target.import_keys & meta.imported_words)
    ):
        return True
    return _pkg_import_links_target(meta, target)


def _file_pbt_coverage(
    root: Path,
    path: str,
    stats: FileBugStats,
    pbt_links: dict[str, PbtTestMeta],
    manifest_cache: dict[str, JsPkgManifest],
) -> tuple[bool, list[str]]:
    exact_stem, import_keys, target_paths = _target_keys(path)
    prod_lang = _lang_family(path)
    prod_pkg = _package_root(path)
    manifest = JsPkgManifest()
    if prod_lang == "js" and prod_pkg is not None:
        if prod_pkg not in manifest_cache:
            manifest_cache[prod_pkg] = _load_pkg_manifest(root, prod_pkg)
        manifest = manifest_cache[prod_pkg]
    target = ProdTarget(
        path=path,
        lang=prod_lang,
        pkg=prod_pkg,
        exact_stem=exact_stem,
        import_keys=import_keys,
        target_paths=target_paths,
        manifest=manifest,
    )
    linked = {
        name for name, meta in pbt_links.items() if _test_links_target(meta, target)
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
    bun_dirs = {
        "" if (par := PurePosixPath(f).parent.as_posix()) == "." else par.lower()
        for f in head_files
        if PurePosixPath(f).name in {"bun.lock", "bun.lockb"}
    }
    if (root / "bun.lock").is_file() or (root / "bun.lockb").is_file():
        bun_dirs.add("")
    pbt_links = _scan_pbt_tests(root, head_files, bun_dirs)
    manifest_cache: dict[str, JsPkgManifest] = {}
    rows: list[tuple[tuple[object, ...], dict[str, object]]] = []
    for path, stats in by_file.items():
        priority, logic_score = _priority_and_score(path, stats.latest_subject)
        has_pbt, cochanged_hints = _file_pbt_coverage(
            root, path, stats, pbt_links, manifest_cache
        )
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
