"""Check the requirement registry and the tests that prove each requirement."""

import re
import subprocess
from pathlib import Path, PurePosixPath

from gate_config import SOURCE_FILE, regular_file
from plans import _git_output, _is_test
from project_files import GIT_LISTING

RETIRED_STATUS = re.compile(r"(?m)^Status: Retired\b")
PROOF_KIND = re.compile(r"(?m)^Proof: (check|guidance) *$")
LOWERCASE_TOKEN = re.compile(r"[a-z0-9%]+")
SENTENCE_BOUNDARY = re.compile(r"(?<=[.!?])\s+")
REQUIREMENT_FILES = (
    ".agents/skills/he/references/requirements.md",
    "docs/requirements.md",
)
REQUIREMENT_ID = re.compile(
    r"\b(?:HE-[A-Z0-9]+(?:-[A-Z0-9]+)*|REQ-[A-Z0-9]+(?:-[A-Z0-9]+)+)\b"
)
TEST_CALL = re.compile(r"""\b(?:test|it|testWidgets)\s*\(\s*(['"`])([^\n]+?)\1""")
PROP_CALL_HEAD = re.compile(r"\b(?:test|it)(?:\.\w+)*\.prop\s*\(")
QUOTED_TITLE = re.compile(r"""\s*(['"`])([^\n]+?)\1""")
CURRIED_OPEN = re.compile(r"\s*\(")
PYTHON_TEST = re.compile(r"^\s*(?:async\s+)?def\s+(test\w*)")
RUST_TEST_FN = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)")
RUST_TEST_ATTR = re.compile(
    r"^\s*#\s*\[\s*(?:"
    r"(?:[\w:]+::)?(?:test|rstest|test_case|test_matrix|wasm_bindgen_test|quickcheck|proptest|gtest)\b"
    r"|kani::proof\b"
    r"|cfg_attr\([^)]*,\s*(?:[\w:]+::)?test\b"
    r")"
)
CALL_TEST_SUFFIXES = frozenset(
    {".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx", ".dart"}
)
DELIM_DELTA = {"(": 1, "[": 1, "{": 1, ")": -1, "]": -1, "}": -1}
Reference = tuple[str, int, str]


def registry_entries(root: Path) -> tuple[dict[str, tuple[str, str]], list[str]]:
    """Requirement ID to its proof kind ('retired' when retired) and definition."""
    entries: dict[str, tuple[str, str]] = {}
    errors = []
    for name in REQUIREMENT_FILES:
        path = root / name
        chunks = f"\n{path.read_text()}".split("\n## ") if path.is_file() else []
        for chunk in chunks[1:]:
            heading, _, body = chunk.partition("\n")
            requirement = heading.split(" — ", 1)[0].strip()
            if not REQUIREMENT_ID.fullmatch(requirement):
                if requirement.startswith(("HE-", "REQ-")):
                    errors.append(
                        f"{name}: heading {requirement} is not a valid requirement ID; "
                        "see the ID format at the top of the Hard Eng requirements"
                    )
                continue
            if requirement in entries:
                errors.append(f"{requirement} is defined more than once")
                continue
            if RETIRED_STATUS.search(body):
                entries[requirement] = ("retired", "")
                continue
            proof = PROOF_KIND.search(body)
            definition = " ".join(
                line.strip()
                for line in body.splitlines()
                if line.strip() and not line.startswith(("Proof:", "Status:"))
            )
            if not proof or not definition:
                errors.append(
                    f"{requirement} needs a definition and a 'Proof: check' or "
                    "'Proof: guidance' line"
                )
            entries[requirement] = (proof[1] if proof else "", definition)
    return entries, errors


def requirement_references(root: Path) -> list[tuple[str, int, str]]:
    """Each tracked or new file line that names a requirement ID: path, line, text."""
    try:
        output = _git_output(
            root,
            "grep",
            "--untracked",
            "-I",
            "-n",
            "-z",
            "-E",
            r"(HE|REQ)-[A-Z0-9]",
        )
    except subprocess.CalledProcessError as error:
        if error.returncode == 1:
            return []
        raise
    found = []
    for row in output.splitlines():
        path, line, text = row.split("\0", 2)
        heading = path in REQUIREMENT_FILES and text.startswith("## ")
        if not heading:
            found.append((path, int(line), text))
    return found


def _skip_string(text: str, pos: int) -> int:
    quote = text[pos]
    pos += 1
    while pos < len(text):
        if text[pos] == "\\" and pos + 1 < len(text):
            pos += 2
            continue
        if text[pos] == quote:
            return pos + 1
        pos += 1
    return pos


def _curried_title(window: str, pos: int, line_start: int) -> str | None:
    opened = CURRIED_OPEN.match(window, pos)
    if not opened:
        return None
    found = QUOTED_TITLE.match(window, opened.end())
    return found[2] if found and found.start(2) >= line_start else None


def _scan_prop_title(window: str, pos: int, line_start: int) -> str | None:
    depth = 1
    while pos < len(window):
        char = window[pos]
        if char in "'\"`":
            pos = _skip_string(window, pos)
            continue
        depth += DELIM_DELTA.get(char, 0)
        if depth == 0:
            return _curried_title(window, pos + 1, line_start)
        if (
            depth == 1
            and char == ","
            and (found := QUOTED_TITLE.match(window, pos + 1))
        ):
            return found[2] if found.start(2) >= line_start else None
        pos += 1
    return None


def _call_covering_test(window: str, line_start: int) -> str | None:
    for match in PROP_CALL_HEAD.finditer(window):
        if title := _scan_prop_title(window, match.end(), line_start):
            return title
    for match in TEST_CALL.finditer(window):
        if match.start(2) >= line_start:
            return match[2]
    return None


def _multiline_call_covering_test(root: Path, path: str, line: int) -> str | None:
    lines = (root / path).read_text(errors="replace").splitlines()
    if line < 1 or line > len(lines):
        return None
    window = "\n".join(lines[max(0, line - 12) : line])
    line_start = len(window) - len(lines[line - 1])
    return _call_covering_test(window, line_start)


def _has_preceding_rust_test_attr(lines: list[str], line: int) -> bool:
    for previous in reversed(lines[max(0, line - 9) : line - 1]):
        prev = previous.strip()
        if not prev or prev.endswith((";", "{", "}")) or RUST_TEST_FN.match(previous):
            break
        if RUST_TEST_ATTR.match(previous):
            return True
    return False


def _rust_covering_test(lines: list[str], line: int) -> str | None:
    has_test_attr = _has_preceding_rust_test_attr(lines, line)
    attr_depth = 0
    for following in lines[line : line + 10]:
        stripped = following.strip()
        if defined := RUST_TEST_FN.match(following):
            return defined[1] if has_test_attr else None
        if RUST_TEST_ATTR.match(following):
            has_test_attr = True
        if stripped.startswith("#[") or attr_depth > 0:
            attr_depth = max(0, attr_depth + stripped.count("[") - stripped.count("]"))
            continue
        if stripped.startswith("///"):
            continue
        return None
    return None


def _python_covering_test(lines: list[str], line: int) -> str | None:
    for previous in reversed(lines[max(0, line - 6) : line - 1]):
        if defined := PYTHON_TEST.match(previous):
            return defined[1]
    return None


def covering_test(root: Path, path: str, line: int, text: str) -> str | None:
    """The test whose name, Python docstring first line, or Rust doc comment holds the reference."""
    pure = PurePosixPath(path)
    if not _is_test(pure):
        return None
    if called := _call_covering_test(text, 0):
        return called
    if pure.suffix.lower() in CALL_TEST_SUFFIXES and QUOTED_TITLE.search(text):
        return _multiline_call_covering_test(root, path, line)
    stripped = text.strip()
    if path.endswith(".rs") and stripped.startswith("///"):
        lines = (root / path).read_text(errors="replace").splitlines()
        return _rust_covering_test(lines, line)
    if not stripped.startswith(('"""', 'r"""')):
        return None
    lines = (root / path).read_text(errors="replace").splitlines()
    return _python_covering_test(lines, line)


def requirement_tests(
    root: Path, references: list[Reference] | None = None
) -> dict[str, list[Reference]]:
    """Requirement ID to each covering test: path, line, test name as reported."""
    tests: dict[str, list[Reference]] = {}
    for path, line, text in (
        requirement_references(root) if references is None else references
    ):
        name = covering_test(root, path, line, text)
        if name is None:
            continue
        for requirement in REQUIREMENT_ID.findall(text):
            tests.setdefault(requirement, []).append((path, line, name))
    return tests


def unproven_requirements(
    root: Path, entries: dict[str, tuple[str, str]], references: list[Reference]
) -> list[str]:
    installed = (root / SOURCE_FILE).is_file() or not (root / "setup.py").is_file()
    tests = requirement_tests(root, references)
    enforced: set[str] = set()
    linked: set[str] = set()
    for path, _, text in references:
        named = set(REQUIREMENT_ID.findall(text))
        if path.endswith(".md"):
            skill = path.startswith(".agents/skills/") or path.endswith("AGENTS.md")
            linked |= named if skill else set()
        elif path not in REQUIREMENT_FILES and not _is_test(PurePosixPath(path)):
            enforced |= named
    errors = []
    for requirement, (proof, _) in entries.items():
        if installed and requirement.startswith("HE-"):
            continue
        if proof == "check" and requirement not in tests:
            errors.append(f"{requirement} has no test naming it")
        if proof == "check" and requirement not in enforced:
            errors.append(f"{requirement} has no enforcing source that names it")
        if proof == "guidance" and requirement not in linked:
            errors.append(f"{requirement} has no skill or AGENTS.md link")
    return errors


def normalized_words(text: str) -> str:
    return " ".join(LOWERCASE_TOKEN.findall(text.lower()))


def copied_requirements(root: Path, entries: dict[str, tuple[str, str]]) -> list[str]:
    sentences = [
        (requirement, normalized_words(sentence))
        for requirement, (_, definition) in entries.items()
        for sentence in SENTENCE_BOUNDARY.split(definition)
        if len(sentence.split()) >= 8
    ]
    if not sentences:
        return []
    listed = _git_output(
        root,
        *GIT_LISTING[1:],
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
        "--",
        ":(icase)*.md",
    ).split("\0")
    errors: list[str] = []
    for name in sorted(set(listed) - {""}):
        path = root / name
        if name in REQUIREMENT_FILES or not regular_file(path):
            continue
        content = f" {normalized_words(path.read_text(errors='replace'))} "
        errors += [
            f"{name} copies {requirement}; link the ID instead"
            for requirement in sorted(
                {found for found, sentence in sentences if f" {sentence} " in content}
            )
        ]
    return errors


def validate_requirements(root: Path) -> None:
    entries, errors = registry_entries(root)
    if not entries and not errors:
        return
    references = requirement_references(root)
    for path, line, text in references:
        for requirement in REQUIREMENT_ID.findall(text):
            proof = entries.get(requirement, ("unknown", ""))[0]
            # A one-part token such as a codec name is an ID only when the registry holds it.
            if proof == "retired" or proof == "unknown" and requirement.count("-") > 1:
                errors.append(f"{path}:{line} names {proof} {requirement}")
    errors += unproven_requirements(root, entries, references)
    errors += copied_requirements(root, entries)
    if errors:
        raise ValueError(
            "HE-REQUIREMENT-REGISTRY: Requirement registry is out of date: "
            + "; ".join(errors)
        )
