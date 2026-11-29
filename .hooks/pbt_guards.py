"""Deterministic property-test anti-weakening and formal-prover gate checks."""

import io
import json
import re
import subprocess
import tokenize
import tomllib
from bisect import bisect_left
from collections import Counter
from pathlib import Path, PurePosixPath

from command_words import assigns_variables
from generated_marks import generated_sources
from source_scan import (
    JAVASCRIPT,
    NOT_LINE_BREAK,
    blank_spans,
    code_without_comments,
    without_literals,
)

UNOWNED = (".hooks/", ".agents/", ".claude/")
FORMAL_HEADER = (
    "Formal prover gate required: tracked formal proofs or specifications must have a "
    "matching gate command in hard-eng.gates.json."
)

PBT_FAST_WORDS = (
    "max_examples",
    "stateful_step_count",
    "phases",
    "suppress_health_check",
    "HealthCheck",
    "HYPOTHESIS_MAX_EXAMPLES",
    "crosshair",
    "per_condition_timeout",
    "per_path_timeout",
    "per-condition-timeout",
    "per-path-timeout",
    "max_iterations",
    "max-iterations",
    "fast-check",
    "numRuns",
    "endOnFailure",
    "interruptAfterTimeLimit",
    "skipAllAfterTimeLimit",
    "maxCommands",
    "ProptestConfig",
    "proptest",
    "test_runner",
    "with_cases",
    "max_shrink_iters",
    "max_shrink_time",
    "PROPTEST_CASES",
    "QuickCheck",
    "kani",
    "no-unwinding-assertions",
    "no-assertion-reach-checks",
    "no-overflow-checks",
    "no-memory-safety-checks",
    "ExploreConfig",
    "maxExamples",
    "maxShrinks",
    "KiriCheck",
    "kiri_check",
    "Glados",
    "max-samples",
    "max-steps",
)

HASH_COMMENT_LINE = re.compile(r"(?m)^[ \t]*#[^\n]*")

PY_SETTINGS_CALL = re.compile(r"\bsettings(?:\s*\.\s*register_profile)?\s*\(")
PY_MAX_EXAMPLES = re.compile(r"\bmax_examples\s*=\s*0*[0-4](?![\d.])")
PY_STATEFUL_STEPS = re.compile(r"\bstateful_step_count\s*=\s*0*[01](?![\d.])")
PY_PHASES_ARG = re.compile(r"\bphases\s*=\s*")
PY_PHASE_GENERATE = re.compile(r"\bPhase\s*\.\s*generate\b")
PY_PHASE_SHRINK = re.compile(r"\bPhase\s*\.\s*shrink\b")
PY_PHASE_EXCLUDE = re.compile(
    r"(?:!=|\bnot\s+in\b|-)\s*\{?\s*Phase\s*\.\s*(?:generate|shrink)\b"
)
PY_EMPTY_PHASES = re.compile(r"^(?:\(\s*\)|\[\s*\]|\{\s*\}|(?:frozen)?set\s*\(\s*\))$")
PY_SUPPRESS_ALL_HC = re.compile(
    r"\bsuppress_health_check\s*=\s*(?:"
    r"(?:list|tuple|set|frozenset)\s*\(\s*HealthCheck\s*\)"
    r"|HealthCheck\s*\.\s*all\s*\(\s*\)"
    r"|[\[\(\{]\s*\*\s*HealthCheck\s*,?\s*[\]\)\}])"
)
PY_CROSSHAIR_OFF = re.compile(r"#\s*crosshair\s*:\s*off\b", re.IGNORECASE)

JS_FC_IMPORT = re.compile(
    r"""(?:from\s+['"]@?fast-check(?:/[^'"]*)?['"]|require\s*\(\s*['"]@?fast-check(?:/[^'"]*)?['"]\s*\))"""
)
JS_FC_CALL = re.compile(
    r"\bfc\s*\.\s*(?:assert|configureGlobal|commands)\s*\("
    r"|\b(?:test|it)(?:\.\w+)*\.prop\s*\("
)
JS_FC_WEAK = re.compile(
    r"\bnumRuns\s*:\s*0*[0-4](?![\d.])"
    r"|\bendOnFailure\s*:\s*true\b"
    r"|\binterruptAfterTimeLimit\s*:\s*0+(?![\d.])"
    r"|\bskipAllAfterTimeLimit\s*:\s*0+(?![\d.])"
    r"|\bmaxCommands\s*:\s*0*[01](?![\d.])"
)

RS_WITH_CASES = re.compile(
    r"\b(?:ProptestConfig|(?:proptest\s*::\s*)?test_runner\s*::\s*Config)\s*::\s*with_cases\s*\(\s*0*[0-4](?:_?u(?:32|size))?\s*\)"
)
RS_BARE_WITH_CASES = re.compile(
    r"\bConfig\s*::\s*with_cases\s*\(\s*0*[0-4](?:_?u(?:32|size))?\s*\)"
)
RS_PROPTEST_STRUCT = re.compile(
    r"\b(?:ProptestConfig|(?:proptest\s*::\s*)?test_runner\s*::\s*Config)\s*\{"
)
RS_BARE_CONFIG_STRUCT = re.compile(r"\bConfig\s*\{")
RS_STRUCT_WEAK = re.compile(
    r"\bcases\s*:\s*0*[0-4](?:_?u(?:32|size))?(?![\d.])"
    r"|\bmax_shrink_iters\s*:\s*0+(?:_?u(?:32|size))?(?![\d.])"
    r"|\bmax_shrink_time\s*:\s*0+(?:_?u(?:32|size))?(?![\d.])"
)
RS_CASES_ASSIGN = re.compile(r"\.\s*cases\s*=\s*0*[0-4](?:_?u(?:32|size))?(?![\d.])")
RS_SHRINK_ASSIGN = re.compile(
    r"\.\s*max_shrink_(?:iters|time)\s*=\s*0+(?:_?u(?:32|size))?(?![\d.])"
)
RS_QUICKCHECK_CHAIN = re.compile(
    r"\bQuickCheck\s*::\s*new\s*\(\s*\)[^;{}]*?\.\s*tests\s*\(\s*0*[0-4](?:_?u(?:64|size))?\s*\)"
)
RS_QC_TESTS = re.compile(r"\.\s*tests\s*\(\s*0*[0-4](?:_?u(?:64|size))?\s*\)")
RS_KANI_UNWIND = re.compile(r"#\s*\[\s*kani\s*::\s*unwind\s*\(\s*0*[01]\s*\)\s*\]")
RS_KANI_ASSUME_FALSE = re.compile(r"\bkani\s*::\s*assume\s*\(\s*false\s*\)")
RS_CFG_NOT_KANI = re.compile(r"#\s*\[\s*cfg\s*\(\s*not\s*\(\s*kani\s*\)\s*\)\s*\]")
RS_TEST_ATTR = re.compile(
    r"#\s*\[\s*(?:[\w:]+\s*::\s*)?(?:test|rstest|test_case|test_matrix|wasm_bindgen_test|quickcheck|proptest|gtest)\b"
    r"|#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]"
)
RS_MOD_START = re.compile(r"(?:pub(?:\([^)]*\))?\s+)?mod\b")
RS_CTRL_START = re.compile(r"(?:if|else|while|for|loop|match|unsafe)\b")
RS_ASSERT_START = re.compile(r"(?:debug_)?assert(?:_eq|_ne)?\s*!")
RS_ASSERT_ANY = re.compile(r"\b(?:debug_)?assert(?:_eq|_ne)?\s*!")
RS_KANI_PROOF = re.compile(r"#\s*\[\s*kani\s*::\s*proof\s*\]")

DART_EXPLORE_CALL = re.compile(r"\bExploreConfig\s*\(")
DART_KIRI_CALL = re.compile(r"\b(?:forAll|property)\s*\(")
DART_WEAK = re.compile(
    r"\bnumRuns\s*:\s*0*[0-4](?![\d.])"
    r"|\bmaxExamples\s*:\s*0*[0-4](?![\d.])"
    r"|\bshrink\s*:\s*false\b"
    r"|\bmaxShrinks\s*:\s*0+(?![\d.])"
)
DART_KIRI_SETTER = re.compile(
    r"\bKiriCheck\s*\.\s*(?:maxExamples\s*=\s*0*[0-4]|maxShrinks\s*=\s*0+)(?![\d.])"
)

CONFIG_WEAK = re.compile(
    r"\bHYPOTHESIS_MAX_EXAMPLES\s*(?:=|:)\s*[\"']?0*[0-4][\"']?(?![\d.])"
    r"|\bPROPTEST_CASES\s*(?:=|:)\s*[\"']?0*[0-4][\"']?(?![\d.])"
    r"|--no-(?:unwinding-assertions|assertion-reach-checks|overflow-checks|memory-safety-checks)\b"
    r"|--per[_-](?:condition|path)[_-]timeout(?:\s*=\s*|\s+|[\"']\s*,\s*[\"'])0+(?:\.0+)?(?![\d.])"
    r"|--max[_-]iterations(?:\s*=\s*|\s+|[\"']\s*,\s*[\"'])0*[01](?![\d.])"
)
QUINT_CLI_OFF = re.compile(
    r"--max-(?:samples|steps)(?:\s*=\s*|\s+|[\"']\s*,\s*[\"'])0*[01](?![\d.])"
)
QUINT_CMD_WORD = re.compile(r"\bquint\b", re.IGNORECASE)
CROSSHAIR_DEP = re.compile(r"^\s*crosshair[-_]tool\b", re.IGNORECASE)
CROSSHAIR_KEY_LINE = re.compile(
    r"(?m)^\s*(per_condition_timeout|per_path_timeout|max_iterations)\s*="
)
TLC_CFG_DIRECTIVE = re.compile(
    r"(?m)^\s*(?:SPECIFICATION|INIT|NEXT|INVARIANT|INVARIANTS|PROPERTY|PROPERTIES|CONSTANTS?)\b"
)
TLA_GATE_CMD = re.compile(
    r"(?:\btlc2\.tlc\b|\bapalache-mc\s+check\b|(?:^|[;&|(\s])(?:\S*/)?tlc(?:\s|$)|-jar\s+\S*tla2tools\S*)",
    re.IGNORECASE,
)
NON_TLA_CFG_NAMES = frozenset(
    {
        "setup.cfg",
        "tox.cfg",
        "mypy.cfg",
        "pytest.cfg",
        "flake8.cfg",
        "pylint.cfg",
        "coverage.cfg",
    }
)
CONFIG_EXTRA_SUFFIXES = (".zsh", ".jsonc", ".cfg", ".ini")
WHITESPACE_RUN = re.compile(r"\s+")


def _compact(text: str) -> str:
    return WHITESPACE_RUN.sub(" ", text.strip())


def _newline_offsets(text: str) -> list[int]:
    offsets: list[int] = []
    pos = text.find("\n")
    while pos != -1:
        offsets.append(pos)
        pos = text.find("\n", pos + 1)
    return offsets


def _line_for(offsets: list[int], index: int) -> int:
    return bisect_left(offsets, index) + 1


def _balanced_end(text: str, open_idx: int, opener: str, closer: str) -> int:
    depth = 0
    for pos in range(open_idx, len(text)):
        char = text[pos]
        if char == opener:
            depth += 1
        elif char == closer:
            depth -= 1
            if depth == 0:
                return pos
    return len(text)


def _arg_value_end(text: str, start: int, limit: int) -> int:
    depth = 0
    for pos in range(start, limit):
        char = text[pos]
        if char in "([{":
            depth += 1
        elif char in ")]}":
            if depth == 0:
                return pos
            depth -= 1
        elif char == "," and depth == 0:
            return pos
    return limit


def _python_code_and_comments(text: str) -> tuple[str, list[tuple[int, str]]]:
    starts = [0]
    for line in text.split("\n"):
        starts.append(starts[-1] + len(line) + 1)
    template = getattr(tokenize, "TSTRING_MIDDLE", tokenize.STRING)
    string_kinds = {tokenize.STRING, tokenize.FSTRING_MIDDLE, template}
    spans: list[tuple[int, int]] = []
    comments: list[tuple[int, str]] = []
    try:
        for tok in tokenize.generate_tokens(io.StringIO(text).readline):
            start = starts[tok.start[0] - 1] + tok.start[1]
            close = starts[tok.end[0] - 1] + tok.end[1]
            if tok.type == tokenize.COMMENT:
                comments.append((tok.start[0], tok.string))
                spans.append((start, close))
            elif tok.type in string_kinds and close - start > 2:
                spans.append((start + 1, close - 1))
    except (tokenize.TokenError, SyntaxError, IndexError):
        return text, []
    return blank_spans(text, spans, NOT_LINE_BREAK), comments


def _is_config_or_workflow(name: str) -> bool:
    base = PurePosixPath(name).name
    return (
        assigns_variables(name)
        or name.endswith(CONFIG_EXTRA_SUFFIXES)
        or name in {".cargo/config"}
        or name.endswith("/.cargo/config")
        or base.startswith(".env")
        or base == "Procfile"
    )


def _has_fast_keyword(text: str) -> bool:
    return any(word in text for word in PBT_FAST_WORDS)


def _py_phases_hits(
    code: str, start: int, end: int, offsets: list[int]
) -> list[tuple[int, str]]:
    hits: list[tuple[int, str]] = []
    for match in PY_PHASES_ARG.finditer(code, start, end):
        val_end = _arg_value_end(code, match.end(), end)
        expr = code[match.end() : val_end].strip()
        if PY_EMPTY_PHASES.match(expr):
            hits.append(
                (
                    _line_for(offsets, match.start()),
                    _compact(code[match.start() : val_end]),
                )
            )
            continue
        if "Phase." in expr and (
            not PY_PHASE_GENERATE.search(expr)
            or not PY_PHASE_SHRINK.search(expr)
            or PY_PHASE_EXCLUDE.search(expr)
        ):
            hits.append(
                (
                    _line_for(offsets, match.start()),
                    _compact(code[match.start() : val_end]),
                )
            )
    return hits


def _python_pbt_hits(text: str, offsets: list[int]) -> list[tuple[int, str]]:
    code, comments = _python_code_and_comments(text)
    found: dict[tuple[int, str], None] = {}
    for line, comment in comments:
        if hit := PY_CROSSHAIR_OFF.search(comment):
            found[(line, _compact(hit[0]))] = None
    for pattern in (PY_STATEFUL_STEPS, PY_SUPPRESS_ALL_HC):
        for hit in pattern.finditer(code):
            found[(_line_for(offsets, hit.start()), _compact(hit[0]))] = None
    in_hypothesis = "hypothesis" in text
    for call in PY_SETTINGS_CALL.finditer(code):
        close = _balanced_end(code, call.end() - 1, "(", ")")
        for hit in PY_MAX_EXAMPLES.finditer(code, call.end(), close):
            found[(_line_for(offsets, hit.start()), _compact(hit[0]))] = None
        for entry in _py_phases_hits(code, call.end(), close, offsets):
            found[entry] = None
    if in_hypothesis:
        for hit in PY_MAX_EXAMPLES.finditer(code):
            found[(_line_for(offsets, hit.start()), _compact(hit[0]))] = None
    return list(found)


def _js_pbt_hits(name: str, text: str, offsets: list[int]) -> list[tuple[int, str]]:
    uncommented = code_without_comments(text, Path(name).suffix)
    code = without_literals(name, uncommented)
    found: dict[tuple[int, str], None] = {}
    if JS_FC_IMPORT.search(uncommented):
        for hit in JS_FC_WEAK.finditer(code):
            found[(_line_for(offsets, hit.start()), _compact(hit[0]))] = None
        return list(found)
    for call in JS_FC_CALL.finditer(code):
        close = _balanced_end(code, call.end() - 1, "(", ")")
        for hit in JS_FC_WEAK.finditer(code, call.end(), close):
            found[(_line_for(offsets, hit.start()), _compact(hit[0]))] = None
    return list(found)


def _kani_proof_spans(code: str) -> list[tuple[int, int]]:
    spans: list[tuple[int, int]] = []
    for proof in RS_KANI_PROOF.finditer(code):
        brace = code.find("{", proof.end())
        if brace != -1:
            spans.append((brace, _balanced_end(code, brace, "{", "}")))
    return spans


def _cfg_not_kani_guards_assert(code: str, pos: int, in_proof: bool) -> bool:
    if RS_ASSERT_START.match(code, pos):
        return True
    if RS_MOD_START.match(code, pos):
        return False
    if code[pos : pos + 1] == "{":
        close = _balanced_end(code, pos, "{", "}")
        return RS_ASSERT_ANY.search(code, pos, close + 1) is not None
    if not (in_proof or RS_CTRL_START.match(code, pos)):
        return False
    scan = pos
    while scan < len(code) and code[scan] not in "{;":
        scan += 1
    if scan < len(code) and code[scan] == "{":
        close = _balanced_end(code, scan, "{", "}")
        return RS_ASSERT_ANY.search(code, scan, close + 1) is not None
    return False


def _rust_cfg_not_kani_hits(code: str, offsets: list[int]) -> list[tuple[int, str]]:
    proof_spans = _kani_proof_spans(code)
    hits: list[tuple[int, str]] = []
    for match in RS_CFG_NOT_KANI.finditer(code):
        pos = match.end()
        is_test_attr = False
        while pos < len(code):
            while pos < len(code) and code[pos].isspace():
                pos += 1
            if code.startswith("#[", pos):
                attr_end = _balanced_end(code, pos + 1, "[", "]") + 1
                is_test_attr = is_test_attr or bool(
                    RS_TEST_ATTR.match(code, pos, attr_end)
                )
                pos = attr_end
                continue
            break
        if is_test_attr:
            continue
        in_proof = any(start < match.start() < end for start, end in proof_spans)
        if _cfg_not_kani_guards_assert(code, pos, in_proof):
            hits.append((_line_for(offsets, match.start()), _compact(match[0])))
    return hits


def _rust_qc_hits(
    code: str, offsets: list[int], found: dict[tuple[int, str], None]
) -> None:
    if "QuickCheck" not in code:
        return
    for hit in RS_QC_TESTS.finditer(code):
        line = _line_for(offsets, hit.start())
        if not any(
            prev_line == line and "tests(" in text_hit for prev_line, text_hit in found
        ):
            found[(line, _compact(hit[0]))] = None


def _rust_proptest_and_qc_hits(
    code: str, offsets: list[int], found: dict[tuple[int, str], None]
) -> None:
    has_proptest = (
        "proptest" in code or "ProptestConfig" in code or "test_runner" in code
    )
    struct_patterns = (
        (RS_PROPTEST_STRUCT, RS_BARE_CONFIG_STRUCT)
        if "proptest" in code
        else (RS_PROPTEST_STRUCT,)
    )
    for struct_pattern in struct_patterns:
        for struct_hit in struct_pattern.finditer(code):
            close = _balanced_end(code, struct_hit.end() - 1, "{", "}")
            for hit in RS_STRUCT_WEAK.finditer(code, struct_hit.end(), close):
                found[(_line_for(offsets, hit.start()), _compact(hit[0]))] = None
    if "proptest" in code:
        for hit in RS_BARE_WITH_CASES.finditer(code):
            found[(_line_for(offsets, hit.start()), _compact(hit[0]))] = None
    if has_proptest:
        for hit in RS_CASES_ASSIGN.finditer(code):
            found[(_line_for(offsets, hit.start()), _compact(hit[0]))] = None
    _rust_qc_hits(code, offsets, found)


def _rust_pbt_hits(name: str, text: str, offsets: list[int]) -> list[tuple[int, str]]:
    code = without_literals(name, code_without_comments(text, ".rs"))
    found: dict[tuple[int, str], None] = {}
    for pattern in (
        RS_WITH_CASES,
        RS_SHRINK_ASSIGN,
        RS_QUICKCHECK_CHAIN,
        RS_KANI_UNWIND,
        RS_KANI_ASSUME_FALSE,
    ):
        for hit in pattern.finditer(code):
            found[(_line_for(offsets, hit.start()), _compact(hit[0]))] = None
    _rust_proptest_and_qc_hits(code, offsets, found)
    for entry in _rust_cfg_not_kani_hits(code, offsets):
        found[entry] = None
    return list(found)


def _dart_pbt_hits(name: str, text: str, offsets: list[int]) -> list[tuple[int, str]]:
    code = without_literals(name, code_without_comments(text, ".dart"))
    found: dict[tuple[int, str], None] = {}
    has_pbt_lib = any(
        token in text for token in ("kiri_check", "KiriCheck", "Glados", "glados")
    )
    call_patterns = (
        (DART_EXPLORE_CALL, DART_KIRI_CALL) if has_pbt_lib else (DART_EXPLORE_CALL,)
    )
    for call_pattern in call_patterns:
        for call in call_pattern.finditer(code):
            close = _balanced_end(code, call.end() - 1, "(", ")")
            for hit in DART_WEAK.finditer(code, call.end(), close):
                found[(_line_for(offsets, hit.start()), _compact(hit[0]))] = None
    for hit in DART_KIRI_SETTER.finditer(code):
        found[(_line_for(offsets, hit.start()), _compact(hit[0]))] = None
    return list(found)


def _crosshair_toml_hits(text: str, offsets: list[int]) -> list[tuple[int, str]]:
    try:
        parsed = tomllib.loads(text)
    except tomllib.TOMLDecodeError:
        return []
    crosshair = parsed.get("tool", {}).get("crosshair")
    if not isinstance(crosshair, dict):
        return []
    bad_keys: dict[str, object] = {}
    for key in ("per_condition_timeout", "per_path_timeout"):
        if (val := crosshair.get(key)) in (0, 0.0) and not isinstance(val, bool):
            bad_keys[key] = val
    max_iter = crosshair.get("max_iterations")
    if max_iter in (0, 1) and not isinstance(max_iter, bool):
        bad_keys["max_iterations"] = max_iter
    if not bad_keys:
        return []
    hits: list[tuple[int, str]] = []
    for match in CROSSHAIR_KEY_LINE.finditer(text):
        key = match.group(1)
        if key in bad_keys:
            hits.append((_line_for(offsets, match.start()), f"{key} = {bad_keys[key]}"))
            bad_keys.pop(key, None)
    return hits


def _json_quint_commands(value: object) -> list[str]:
    commands: list[str] = []
    if isinstance(value, str):
        if QUINT_CMD_WORD.search(value):
            commands.append(value)
    elif isinstance(value, list):
        if all(isinstance(item, str) for item in value):
            joined = " ".join(value)
            if QUINT_CMD_WORD.search(joined):
                commands.append(joined)
        else:
            for item in value:
                commands.extend(_json_quint_commands(item))
    elif isinstance(value, dict):
        for nested in value.values():
            commands.extend(_json_quint_commands(nested))
    return commands


def _json_quint_hits(
    uncommented: str, offsets: list[int]
) -> list[tuple[int, str]] | None:
    try:
        parsed = json.loads(uncommented)
    except ValueError:
        return None
    hits: list[tuple[int, str]] = []
    for command in _json_quint_commands(parsed):
        for hit in QUINT_CLI_OFF.finditer(command):
            snippet = _compact(hit[0])
            pos = uncommented.find(hit[0])
            if pos < 0:
                pos = uncommented.find(hit[0].split()[0])
            line = _line_for(offsets, pos) if pos >= 0 else 1
            hits.append((line, snippet))
    return hits


def _quint_cli_hits(
    name: str, uncommented: str, offsets: list[int]
) -> list[tuple[int, str]]:
    if "quint" not in uncommented.lower():
        return []
    if name.endswith(".json"):
        parsed_hits = _json_quint_hits(uncommented, offsets)
        if parsed_hits is not None:
            return parsed_hits
    hits: list[tuple[int, str]] = []
    lines = uncommented.splitlines()
    idx = 0
    while idx < len(lines):
        start_line = idx + 1
        chunk = lines[idx]
        while chunk.rstrip().endswith("\\") and idx + 1 < len(lines):
            idx += 1
            chunk = chunk.rstrip()[:-1] + " " + lines[idx]
        if QUINT_CMD_WORD.search(chunk):
            for hit in QUINT_CLI_OFF.finditer(chunk):
                hits.append((start_line, _compact(hit[0])))
        idx += 1
    return hits


def _config_pbt_hits(name: str, text: str, offsets: list[int]) -> list[tuple[int, str]]:
    uncommented = HASH_COMMENT_LINE.sub(lambda m: " " * len(m[0]), text)
    found: dict[tuple[int, str], None] = {}
    for hit in CONFIG_WEAK.finditer(uncommented):
        found[(_line_for(offsets, hit.start()), _compact(hit[0]))] = None
    for entry in _quint_cli_hits(name, uncommented, offsets):
        found[entry] = None
    if PurePosixPath(name).name == "pyproject.toml" and "crosshair" in text:
        for entry in _crosshair_toml_hits(text, offsets):
            found[entry] = None
    return list(found)


def _pbt_raw_hits(name: str, text: str) -> list[tuple[int, str]]:
    if not _has_fast_keyword(text):
        return []
    suffix = Path(name).suffix
    offsets = _newline_offsets(text)
    raw: list[tuple[int, str]] = []
    if suffix in {".py", ".pyi"}:
        raw.extend(_python_pbt_hits(text, offsets))
    elif suffix in JAVASCRIPT:
        raw.extend(_js_pbt_hits(name, text, offsets))
    elif suffix == ".rs":
        raw.extend(_rust_pbt_hits(name, text, offsets))
    elif suffix == ".dart":
        raw.extend(_dart_pbt_hits(name, text, offsets))
    if _is_config_or_workflow(name):
        raw.extend(_config_pbt_hits(name, text, offsets))
    return sorted(set(raw))


def pbt_file_hits(
    name: str, text: str, verb: str = "holds", wanted: set[int] | None = None
) -> list[str]:
    """Return anti-weakening findings for one file in linear time; fast-path skips unrelated files."""
    return [
        f"{name}:{line} {verb} {snippet!r}"
        for line, snippet in _pbt_raw_hits(name, text)
        if wanted is None or line in wanted
    ]


def _git_base_text(root: Path, base: str, name: str) -> str | None:
    shown = subprocess.run(
        ["git", "show", f"{base}:{name}"],
        cwd=root,
        capture_output=True,
        text=True,
        errors="replace",
        check=False,
    )
    if shown.returncode != 0:
        return None
    return shown.stdout.replace("\r\n", "\n").replace("\r", "\n")


def _new_file_hits(
    root: Path,
    name: str,
    text: str,
    added_lines: set[int],
    removed_lines: set[int],
    base: str | None,
) -> list[str]:
    current = _pbt_raw_hits(name, text)
    if not current:
        return []
    if base is None:
        return [
            f"{name}:{line} adds {snippet!r}"
            for line, snippet in current
            if line in added_lines or (removed_lines and not added_lines)
        ]
    base_text = _git_base_text(root, base, name)
    if base_text is None:
        return [f"{name}:{line} adds {snippet!r}" for line, snippet in current]
    base_counts = Counter(snippet for _, snippet in _pbt_raw_hits(name, base_text))
    found: list[tuple[int, str]] = []
    for line, snippet in current:
        if line in added_lines:
            found.append((line, snippet))
        elif base_counts[snippet] > 0:
            base_counts[snippet] -= 1
        else:
            found.append((line, snippet))
    return [f"{name}:{line} adds {snippet!r}" for line, snippet in sorted(found)]


def pbt_added_hits(
    root: Path,
    added: dict[str, list[tuple[int, str]]],
    removed: dict[str, list[tuple[int, str]]] | None = None,
    base: str | None = None,
    skipped: set[str] | None = None,
) -> list[str]:
    """Check added/edited/deletion-only changes for newly introduced PBT/formal weakening with 0 extra git calls on unrelated edits."""
    removed_map = removed or {}
    candidates = sorted(
        name
        for name in (added.keys() | removed_map.keys())
        if not name.startswith(UNOWNED)
    )
    matched: list[tuple[str, str]] = []
    for name in candidates:
        if skipped is not None and name in skipped:
            continue
        path = root / name
        if not path.is_file() or path.is_symlink():
            continue
        text = (
            path.read_text(errors="replace").replace("\r\n", "\n").replace("\r", "\n")
        )
        if _has_fast_keyword(text):
            matched.append((name, text))
    if not matched:
        return []
    ignored = (
        skipped
        if skipped is not None
        else generated_sources(root, [name for name, _ in matched])
    )
    found: list[str] = []
    for name, text in matched:
        if name in ignored:
            continue
        added_lines = {line for line, _ in added.get(name, [])}
        removed_lines = {line for line, _ in removed_map.get(name, [])}
        found.extend(_new_file_hits(root, name, text, added_lines, removed_lines, base))
    return found


def _iter_dep_strings(value: object) -> list[str]:
    if isinstance(value, str):
        return [value]
    if isinstance(value, list):
        return [item for sub in value for item in _iter_dep_strings(sub)]
    if isinstance(value, dict):
        keys = [key for key in value if isinstance(key, str)]
        nested = [item for sub in value.values() for item in _iter_dep_strings(sub)]
        return keys + nested
    return []


def _pyproject_uses_crosshair(text: str) -> bool:
    if "crosshair" not in text.lower():
        return False
    try:
        parsed = tomllib.loads(text)
    except tomllib.TOMLDecodeError:
        return False
    tool = parsed.get("tool")
    if isinstance(tool, dict) and "crosshair" in tool:
        return True
    project = parsed.get("project")
    dep_sources: list[object] = [parsed.get("dependency-groups")]
    if isinstance(project, dict):
        dep_sources.extend(
            [project.get("dependencies"), project.get("optional-dependencies")]
        )
    if isinstance(tool, dict) and isinstance(poetry := tool.get("poetry"), dict):
        dep_sources.extend([poetry.get("dependencies"), poetry.get("group")])
    return any(CROSSHAIR_DEP.match(dep) for dep in _iter_dep_strings(dep_sources))


def _gate_commands(texts: dict[str, str]) -> list[list[str]]:
    raw = texts.get("hard-eng.gates.json")
    if not raw:
        return []
    try:
        parsed = json.loads(raw)
    except ValueError:
        return []
    if not isinstance(parsed, dict):
        return []
    commands: list[list[str]] = []
    for gate in parsed.get("shared", []):
        if isinstance(gate, dict) and isinstance(cmd := gate.get("command"), list):
            commands.append([str(part) for part in cmd])
    for group in parsed.get("packages", []):
        if not isinstance(group, dict):
            continue
        for gate in group.get("checks", []):
            if isinstance(gate, dict) and isinstance(cmd := gate.get("command"), list):
                commands.append([str(part) for part in cmd])
    return commands


def _has_kani_gate(commands: list[list[str]]) -> bool:
    for cmd in commands:
        for idx, part in enumerate(cmd):
            if PurePosixPath(part).name == "cargo" and "kani" in cmd[idx + 1 : idx + 3]:
                return True
        if "cargo kani" in " ".join(cmd):
            return True
    return False


def _has_crosshair_gate(commands: list[list[str]]) -> bool:
    for cmd in commands:
        names = [PurePosixPath(part).name.split("@", 1)[0] for part in cmd]
        if any(n in {"crosshair", "crosshair-tool"} for n in names) and "check" in cmd:
            return True
        if "crosshair check" in " ".join(cmd):
            return True
    return False


def _has_quint_gate(commands: list[list[str]]) -> bool:
    for cmd in commands:
        has_quint = any("quint" in PurePosixPath(part).name for part in cmd)
        if has_quint and any(action in cmd for action in ("verify", "run")):
            return True
        joined = " ".join(cmd)
        if "quint verify" in joined or "quint run" in joined:
            return True
    return False


def _has_tla_gate(commands: list[list[str]]) -> bool:
    for cmd in commands:
        if TLA_GATE_CMD.search(" ".join(cmd)):
            return True
    return False


def _is_formal_candidate(name: str) -> bool:
    return not name.startswith((*UNOWNED, "tests/fixtures/"))


def _matching_tla_pair(
    tla_files: list[str], cfg_files: list[str], texts: dict[str, str]
) -> tuple[str, str] | None:
    for tla in tla_files:
        tla_path = PurePosixPath(tla)
        for cfg in cfg_files:
            cfg_path = PurePosixPath(cfg)
            if (
                cfg_path.parent != tla_path.parent
                or cfg_path.name.lower() in NON_TLA_CFG_NAMES
            ):
                continue
            if cfg_path.stem == tla_path.stem or TLC_CFG_DIRECTIVE.search(texts[cfg]):
                return tla, cfg
    return None


def _detect_formal_triggers(
    root: Path, texts: dict[str, str]
) -> tuple[str | None, str | None, str | None, tuple[str, str] | None]:
    owned = [name for name in sorted(texts) if _is_formal_candidate(name)]
    kani_cands = [n for n in owned if n.endswith(".rs") and "kani" in texts[n]]
    crosshair_cands = [
        n
        for n in owned
        if PurePosixPath(n).name == "pyproject.toml" and "crosshair" in texts[n].lower()
    ]
    qnt_cands = [n for n in owned if n.endswith(".qnt")]
    tla_cands = [n for n in owned if n.endswith(".tla")]
    cfg_cands = [n for n in owned if n.endswith(".cfg")] if tla_cands else []
    relevant = [*kani_cands, *crosshair_cands, *qnt_cands, *tla_cands, *cfg_cands]
    if not relevant:
        return None, None, None, None
    skipped = generated_sources(root, relevant)
    kani_file = next(
        (
            n
            for n in kani_cands
            if n not in skipped
            and RS_KANI_PROOF.search(
                without_literals(n, code_without_comments(texts[n], ".rs"))
            )
        ),
        None,
    )
    crosshair_file = next(
        (
            n
            for n in crosshair_cands
            if n not in skipped and _pyproject_uses_crosshair(texts[n])
        ),
        None,
    )
    qnt_file = next((n for n in qnt_cands if n not in skipped), None)
    tla_pair = _matching_tla_pair(
        [n for n in tla_cands if n not in skipped],
        [n for n in cfg_cands if n not in skipped],
        texts,
    )
    return kani_file, crosshair_file, qnt_file, tla_pair


def formal_prover_gate_hits(root: Path, texts: dict[str, str]) -> list[str]:
    """Require matching hard-eng.gates.json gates when formal proofs or specs are tracked."""
    kani_file, crosshair_file, qnt_file, tla_pair = _detect_formal_triggers(root, texts)
    if not any((kani_file, crosshair_file, qnt_file, tla_pair)):
        return []
    commands = _gate_commands(texts)
    found: list[str] = []
    if kani_file and not _has_kani_gate(commands):
        found.append(
            f"{kani_file}:1 defines #[kani::proof] without a `cargo kani` gate in hard-eng.gates.json"
        )
    if crosshair_file and not _has_crosshair_gate(commands):
        found.append(
            f"{crosshair_file}:1 configures CrossHair without a `crosshair check` gate in hard-eng.gates.json"
        )
    if qnt_file and not _has_quint_gate(commands):
        found.append(
            f"{qnt_file}:1 is a Quint spec without a `quint verify` or `quint run` gate in hard-eng.gates.json"
        )
    if tla_pair and not _has_tla_gate(commands):
        tla_file, cfg_file = tla_pair
        found.append(
            f"{tla_file}:1 with {cfg_file} is a TLA+ spec without a `tlc` or `tlc2.TLC` gate in hard-eng.gates.json"
        )
    return found
