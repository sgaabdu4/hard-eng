"""HE-LIVING-DOCS: extract CLI flags, exported symbols and config keys removed by a branch diff and flag core docs that still name them."""

import re
from pathlib import Path, PurePosixPath

from plans import _is_test as is_test_path
from removed_tests import defined_names
from source_scan import JAVASCRIPT

CLI_FLAG = re.compile(r"(?<![A-Za-z0-9_-])(--[a-z][a-z0-9-]{2,})(?![A-Za-z0-9_-])")
PY_BINDING = re.compile(r"^([A-Za-z][A-Za-z0-9_]{2,})\s*(?::[^=]+)?=(?!=)")
JS_REEXPORT = re.compile(r"^export\s+(?:type\s+)?\{([^}]+)\}")
TOP_FUNC = re.compile(
    r"^(?:(?:public|open)\s+)?(?:func|type|const|var)\s+([A-Za-z]\w*)\b"
)
JSON_KEY = re.compile(r'"([A-Za-z][A-Za-z0-9_-]{2,})"\s*:')
TOML_TABLE = re.compile(r"^\s*\[+([^\]]+)\]+")
TOML_ASSIGN = re.compile(r"""^\s*([A-Za-z0-9_."' -]+?)\s*=""")
YAML_KEY = re.compile(r"""^\s*["']?([A-Za-z][A-Za-z0-9_-]{2,})["']?\s*:""")
IDENT_TOKEN = re.compile(r"[A-Za-z][A-Za-z0-9_-]{2,}")
SCRIPT_PREFIX = re.compile(r"^(?:(?:npm|pnpm|yarn|bun)\s+run|make)\s+\S+\s*")
STYLE_SUFFIXES = frozenset({".css", ".scss", ".less"})
DOC_SUFFIXES = frozenset({".md", ".markdown", ".rst", ".adoc", ".txt"})
SKIP_CONFIGS = frozenset(
    {"package-lock.json", "hard-eng.debt.json", "hard-eng.shard-times.json"}
)
EXPORT_PREFIXES: dict[str, tuple[str, ...]] = {
    ".py": ("def ", "async def ", "class "),
    ".pyi": ("def ", "async def ", "class "),
    ".rs": ("pub ", "pub("),
    ".dart": ("",),
    **{suffix: ("export ",) for suffix in JAVASCRIPT},
}


def _is_source_or_config(name: str) -> bool:
    pure = PurePosixPath(name)
    if pure.suffix.lower() in DOC_SUFFIXES:
        return False
    if pure.name in SKIP_CONFIGS or pure.suffix == ".lock":
        return False
    return not (is_test_path(pure) or pure.name.endswith("_test.go"))


def _public_defined(line: str) -> list[str]:
    return [word for word in defined_names(line) if len(word) >= 3 and word[0] != "_"]


def _js_reexports(line: str) -> list[str]:
    match = JS_REEXPORT.match(line)
    if not match:
        return []
    found: list[str] = []
    for item in match[1].split(","):
        alias = item.split(" as ")[-1].strip().removeprefix("type ").strip()
        if IDENT_TOKEN.fullmatch(alias):
            found.append(alias)
    return found


def _exported_names(suffix: str, line: str) -> list[str]:
    if not line or line[0].isspace() or line.startswith(("#", "//", "/*", "*")):
        return []
    if suffix in {".py", ".pyi"} and (binding := PY_BINDING.match(line)):
        return [binding[1]]
    if suffix in JAVASCRIPT and (reexported := _js_reexports(line)):
        return reexported
    prefixes = EXPORT_PREFIXES.get(suffix)
    if prefixes is not None:
        return _public_defined(line) if line.startswith(prefixes) else []
    if suffix not in {".go", ".swift"}:
        return []
    if match := TOP_FUNC.match(line):
        word = match[1]
        if len(word) >= 3 and (suffix == ".swift" or word[0].isupper()):
            return [word]
    return _public_defined(line) if suffix == ".swift" else []


def _toml_keys(line: str) -> list[str]:
    match = TOML_TABLE.match(line) or TOML_ASSIGN.match(line)
    if not match:
        return []
    parts = [part.strip().strip("\"'") for part in match[1].split(".")]
    if not parts or not all(IDENT_TOKEN.fullmatch(part) for part in parts):
        return []
    return [".".join(parts), parts[-1]] if len(parts) > 1 else [parts[0]]


def _config_keys(suffix: str, line: str) -> list[str]:
    if suffix in {".json", ".jsonc"}:
        return JSON_KEY.findall(line)
    if suffix == ".toml":
        return _toml_keys(line)
    if suffix in {".yml", ".yaml"}:
        return [match[1]] if (match := YAML_KEY.match(line)) else []
    return []


def _extract_candidates(
    removed: dict[str, list[tuple[int, str]]],
    renames: dict[str, str] | None = None,
) -> tuple[set[str], set[str]]:
    flags: set[str] = set()
    names: set[str] = set()
    for path, lines in removed.items():
        source_path = renames.get(path, path) if renames else path
        if not _is_source_or_config(source_path):
            continue
        suffix = Path(source_path).suffix.lower()
        for _, line in lines:
            if suffix not in STYLE_SUFFIXES and "--" in line:
                flags.update(CLI_FLAG.findall(line))
            names.update(_exported_names(suffix, line))
            names.update(_config_keys(suffix, line))
    return flags, names


def _filter_still_present(
    texts: dict[str, str], flags: set[str], names: set[str]
) -> tuple[set[str], set[str]]:
    remaining_flags = set(flags)
    remaining_plain = {name for name in names if "." not in name}
    remaining_dotted = {name for name in names if "." in name}
    for path, text in texts.items():
        if not remaining_flags and not remaining_plain and not remaining_dotted:
            break
        if not _is_source_or_config(path):
            continue
        if remaining_flags and "--" in text:
            remaining_flags.difference_update(CLI_FLAG.findall(text))
        if remaining_plain:
            remaining_plain.difference_update(IDENT_TOKEN.findall(text))
        if remaining_dotted and "." in text:
            remaining_dotted = {item for item in remaining_dotted if item not in text}
    return remaining_flags, remaining_plain | remaining_dotted


def _doc_matches(line: str, flags: set[str], names: set[str]) -> list[str]:
    found: set[str] = set()
    if flags and "--" in line:
        found.update(flags.intersection(CLI_FLAG.findall(line)))
    if names and "`" in line:
        plain = {name for name in names if "." not in name}
        dotted = [name for name in names if "." in name]
        for span in line.split("`")[1::2]:
            stripped = SCRIPT_PREFIX.sub("", span.strip())
            matched_dotted = [item for item in dotted if item in stripped]
            found.update(matched_dotted)
            leaves = {item.rsplit(".", 1)[-1] for item in matched_dotted}
            found.update(plain.intersection(IDENT_TOKEN.findall(stripped)) - leaves)
    return sorted(found)


def removed_symbol_hits(
    texts: dict[str, str],
    docs: list[str],
    removed: dict[str, list[tuple[int, str]]],
    renames: dict[str, str] | None = None,
) -> list[str]:
    """Core doc lines naming a CLI flag, exported symbol or config key that this branch removed from all remaining sources."""
    from doc_checks import doc_lines

    flags, names = _extract_candidates(removed, renames)
    if not flags and not names:
        return []
    gone_flags, gone_names = _filter_still_present(texts, flags, names)
    if not gone_flags and not gone_names:
        return []
    hits: list[str] = []
    for doc in docs:
        for number, line in doc_lines(texts[doc]):
            for item in _doc_matches(line, gone_flags, gone_names):
                hits.append(
                    f"`{item}` was removed by this branch but a core doc still names it at {doc}:{number}"
                )
    return hits
