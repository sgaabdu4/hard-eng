"""HE-LIVING-DOCS: extract CLI flags, exported symbols and config keys removed by a branch diff and flag core docs that still name them."""

import re
from pathlib import Path, PurePosixPath

from plans import _is_test as is_test_path
from removed_tests import defined_names
from rule_files import prose_lines
from source_scan import JAVASCRIPT

CLI_FLAG = re.compile(r"(?<![A-Za-z0-9_-])(--[a-z][a-z0-9-]{2,})(?![A-Za-z0-9_-])")
TOP_FUNC = re.compile(r"^(?:(?:public|open)\s+)?(?:func|type)\s+([A-Za-z]\w*)\b")
JSON_KEY = re.compile(r'"([A-Za-z][A-Za-z0-9_-]{2,})"\s*:')
TOML_KEY = re.compile(
    r"^\s*(?:\[([A-Za-z][A-Za-z0-9_-]{2,})\]|([A-Za-z][A-Za-z0-9_-]{2,})\s*=)"
)
YAML_KEY = re.compile(r"^\s*([A-Za-z][A-Za-z0-9_-]{2,})\s*:")
IDENT_TOKEN = re.compile(r"[A-Za-z][A-Za-z0-9_-]{2,}")
STYLE_SUFFIXES = frozenset({".css", ".scss", ".less"})
SKIP_CONFIGS = frozenset(
    {"package-lock.json", "hard-eng.debt.json", "hard-eng.shard-times.json"}
)
SKIP_FOLDERS = (
    ".agents/",
    ".claude/",
    ".codex/",
    "features/",
    "docs/plans/",
    "docs/planning/",
)
SCRIPT_PREFIXES = ("npm run ", "pnpm run ", "yarn run ", "bun run ", "make ")
EXPORT_PREFIXES: dict[str, tuple[str, ...]] = {
    ".py": ("def ", "async def ", "class "),
    ".pyi": ("def ", "async def ", "class "),
    ".rs": ("pub ", "pub("),
    ".dart": ("",),
    **{suffix: ("export ",) for suffix in JAVASCRIPT},
}


def _is_source_or_config(name: str) -> bool:
    if name.endswith(".md") or name.startswith(SKIP_FOLDERS):
        return False
    pure = PurePosixPath(name)
    if pure.name in SKIP_CONFIGS or pure.suffix == ".lock":
        return False
    return not is_test_path(pure)


def _public_defined(line: str) -> list[str]:
    return [word for word in defined_names(line) if len(word) >= 3 and word[0] != "_"]


def _exported_names(suffix: str, line: str) -> list[str]:
    if not line or line[0].isspace() or line.startswith(("#", "//", "/*", "*")):
        return []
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


def _config_keys(suffix: str, line: str) -> list[str]:
    if suffix in {".json", ".jsonc"}:
        return JSON_KEY.findall(line)
    if suffix == ".toml":
        if match := TOML_KEY.match(line):
            return [match[1] or match[2]]
        return []
    if suffix in {".yml", ".yaml"}:
        return [match[1]] if (match := YAML_KEY.match(line)) else []
    return []


def _extract_candidates(
    removed: dict[str, list[tuple[int, str]]],
) -> tuple[set[str], set[str]]:
    flags: set[str] = set()
    names: set[str] = set()
    for path, lines in removed.items():
        if not _is_source_or_config(path):
            continue
        suffix = Path(path).suffix.lower()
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
    remaining_names = set(names)
    for path, text in texts.items():
        if not remaining_flags and not remaining_names:
            break
        if not _is_source_or_config(path):
            continue
        if remaining_flags and "--" in text:
            remaining_flags.difference_update(CLI_FLAG.findall(text))
        if remaining_names:
            remaining_names.difference_update(IDENT_TOKEN.findall(text))
    return remaining_flags, remaining_names


def _doc_matches(
    line: str, flags: set[str], names: set[str]
) -> list[str]:
    found: set[str] = set()
    if flags and "--" in line:
        found.update(flags.intersection(CLI_FLAG.findall(line)))
    if names and "`" in line:
        for span in line.split("`")[1::2]:
            stripped = span.strip()
            if stripped.startswith(SCRIPT_PREFIXES):
                continue
            found.update(names.intersection(IDENT_TOKEN.findall(stripped)))
    return sorted(found)


def removed_symbol_hits(
    texts: dict[str, str],
    docs: list[str],
    removed: dict[str, list[tuple[int, str]]],
) -> list[str]:
    """Core doc lines naming a CLI flag, exported symbol or config key that this branch removed from all remaining sources."""
    from doc_checks import shown_text

    flags, names = _extract_candidates(removed)
    if not flags and not names:
        return []
    gone_flags, gone_names = _filter_still_present(texts, flags, names)
    if not gone_flags and not gone_names:
        return []
    hits: list[str] = []
    for doc in docs:
        for number, line in prose_lines(shown_text(texts[doc])):
            for item in _doc_matches(line, gone_flags, gone_names):
                hits.append(
                    f"`{item}` was removed by this branch but a core doc still names it at {doc}:{number}"
                )
    return hits
