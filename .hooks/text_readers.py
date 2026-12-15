"""HE-NO-TEXT-WALLS: the sentence measure that screen text and written PR text share, and the readers of a screen language and of written PR Markdown, which return the text parts and never count."""

from __future__ import annotations

import json
import os
import re
import subprocess
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from collections.abc import Callable
    from typing import TypedDict

    class Block(TypedDict):
        line: int
        lines: list[int]
        kind: str
        name: str
        parts: list[object]
        clamp: int | None
        tap: bool
        user: bool

    class FileBlocks(TypedDict):
        path: str
        error: str | None
        blocks: list[Block]


SLOT = ""
WORD = re.compile(r"\S+")
HAS_LETTER_OR_DIGIT = re.compile(r"[^\W_]")
CLOSERS = "\"')]}”’»"
OPENERS = "\"'“‘("
SENTENCE_ENDS = (".", "!", "?", "…")
CJK_ENDS = ("。", "！", "？")
SENTENCE_TAILS = CLOSERS + "".join(SENTENCE_ENDS + CJK_ENDS)
ABBREVIATIONS = frozenset(
    ("e.g.", "i.e.", "etc.", "vs.", "mr.", "mrs.", "ms.", "dr.", "st.", "no.")
    + ("approx.", "incl.", "min.", "max.", "a.m.", "p.m.")
)
DOTTED = re.compile(r"^(?:[^\W\d_]\.)+$")
CJK = re.compile(r"[぀-ヿ㐀-䶿一-鿿]+")
CJK_END = re.compile(r"([。！？])")
SENTENCE_WORDS = 20
PARAGRAPH_SENTENCES = 4
LIST_MARKS = frozenset(("-", "*", "+"))
BLOCK_STARTS = ("|", ">", "![")
RAW_TAGS = frozenset(("pre", "script", "style", "textarea"))
BLOCK_FIRSTS = "-*+|><!0123456789"
CODE_INDENT = 4
HOOKS = Path(__file__).resolve().parent
LIMIT = 120
JS_MANIFEST = '{"private": true, "dependencies": {"oxc-parser": "0.158.0"}}\n'
NEEDS_BUN = (
    "HE-NO-TEXT-WALLS: reading the changed TSX or JSX screens needs Bun. Install Bun, "
    "or in CI add an oven-sh/setup-bun step before the check"
)
INSTALL_FAILED = (
    "HE-NO-TEXT-WALLS: installing the {kind} reader failed: {error}. "
    "Run the check once with network access"
)
NEEDS_DART = (
    "HE-NO-TEXT-WALLS: reading the changed Flutter screens needs the Dart SDK 3.11 or newer "
    "once, to build its reader. Install Dart or Flutter, or in CI add the Dart SDK before the check"
)
LABELS = {"js": "TSX and JSX", "dart": "Dart"}
READY = {"js": "node_modules/oxc-parser/package.json", "dart": "reader.exe"}
READ_FAILED = "HE-NO-TEXT-WALLS: the {kind} reader failed: {error}"


def word_weight(token: str) -> int:
    if SLOT in token:
        return 1
    if not HAS_LETTER_OR_DIGIT.search(token):
        return 0
    runs = CJK.findall(token)
    if not runs:
        return 1
    rest = HAS_LETTER_OR_DIGIT.search(CJK.sub("", token))
    return sum((len(run) + 1) // 2 for run in runs) + bool(rest)


def ends_sentence(token: str, following: str | None) -> bool:
    core = token.rstrip(CLOSERS)
    if core.endswith(CJK_ENDS):
        return True
    if not core.endswith(SENTENCE_ENDS):
        return False
    if following is None:
        return True
    if core.lower() in ABBREVIATIONS or DOTTED.match(core):
        return False
    head = following.lstrip(CLOSERS + OPENERS)[:1]
    return head == SLOT or head.isupper() or head.isdigit() or not head.isalpha()


def sentence_spans(tokens: list[str]) -> list[tuple[int, int]]:
    """The word count and first token index of each sentence; only a token that ends in a stop or a closer can end one."""
    spans: list[tuple[int, int]] = []
    if not tokens:
        return spans
    current = start = 0
    last = len(tokens) - 1
    wide = CJK.search(" ".join(tokens)) is not None
    for index, token in enumerate(tokens):
        if wide:
            current += word_weight(token)
        elif SLOT in token or HAS_LETTER_OR_DIGIT.search(token):
            current += 1
        if (
            current
            and token[-1] in SENTENCE_TAILS
            and ends_sentence(token, tokens[index + 1] if index < last else None)
        ):
            spans.append((current, start))
            current, start = 0, index + 1
    if current:
        spans.append((current, start))
    return spans


def measure_line(text: str) -> tuple[int, int, int]:
    spans = sentence_spans(WORD.findall(text))
    words = longest = 0
    for count, _ in spans:
        words += count
        longest = max(longest, count)
    return words, len(spans), longest


def _block_kind(line: str) -> str:
    """`list` for a stripped line that opens a list item, `tag` for an HTML tag, `other` for a table row, quote or picture, else empty."""
    head = line.split(None, 1)[0]
    if head in LIST_MARKS or (head[-1:] in ".)" and head[:-1].isdigit()):
        return "list"
    if line[0] == "<":
        name = line[1:].split(">", 1)[0].split(None, 1)[:1]
        return "tag" if name and name[0].strip("/").replace("-", "").isalnum() else ""
    return "other" if line.startswith(BLOCK_STARTS) else ""


def _columns(raw: str) -> int:
    """The width of a line's leading blanks, with each tab out to the next multiple of 4."""
    wide = raw.expandtabs(4)
    return len(wide) - len(wide.lstrip(" "))


def _heading_or_break(line: str) -> bool:
    marks = len(line) - len(line.lstrip("#"))
    if 0 < marks <= 6 and line[marks : marks + 1] in ("", " ", "\t"):
        return True
    bare = line.replace(" ", "").replace("\t", "")
    return len(bare) >= 3 and bare[0] in "-*_" and set(bare) == {bare[0]}


def _underline(line: str) -> bool:
    """A setext heading underline or a table delimiter row, which make the lines above a heading or a table header."""
    return set(line) in ({"="}, {"-"}) or (
        "|" in line and "-" in line and set(line) <= set("-|: ")
    )


def _stays(
    block: str, raw: str, line: str, ends: tuple[bool, bool], content: int
) -> bool:
    """Whether a line stays in the open block: a list keeps lines at its text column and lazy lines, but not a sibling item or a line after a gap, heading or form line; a quote, table or tag keeps all but a heading or break; indented code keeps indented lines. `ends` is (heading or break, gap or standalone line)."""
    heading, breaks_list = ends
    if block == "list":
        if _columns(raw) >= content:
            return True
        sibling = line[0] in BLOCK_FIRSTS and _block_kind(line) == "list"
        return not (sibling or breaks_list)
    if block == "code":
        return raw[:1] == "\t" or len(raw) - len(raw.lstrip(" ")) >= CODE_INDENT
    return block == "tag" or (block == "other" and not heading)


def _opened(raw: str, line: str, code: bool) -> tuple[str, int, str]:
    """The block a line opens, a list item's text column, and a raw HTML block's closing tag; `closed` for a raw block that closes on its own line."""
    kind = _block_kind(line) if line[0] in BLOCK_FIRSTS and not code else ""
    if kind == "list":
        wide = raw.expandtabs(4)
        start = _columns(wide) + len(line.split(None, 1)[0])
        pad = _columns(wide[start:])
        return kind, start + (pad if 0 < pad <= CODE_INDENT else 1), ""
    name = line[1:].lower().split(">", 1)[0].split(None, 1)[:1] if kind == "tag" else []
    if name and name[0] in RAW_TAGS:
        end = f"</{name[0]}>"
        return ("closed" if end in line.lower() else "raw"), 0, end
    return kind or ("code" if code else ""), 0, ""


def _paragraphs(visible: str, own_line: Callable[[str], bool]) -> list[str]:
    """Each paragraph of prose, joined, since a soft line break does not end a sentence. A heading, break or `own_line` line stands alone and ends any block; a quote, table or tag runs to the next blank line, a `<pre>`, `<script>`, `<style>` or `<textarea>` to its closing tag, indented code to the next shallower line, and a list on through blank lines while its lines are indented to the item's text."""
    paragraphs: list[str] = []
    lines: list[str] = []
    block = ""
    gap = False
    content = 0
    raw_end = ""
    for raw in [*visible.split("\n"), ""]:
        line = raw.strip()
        if block == "raw":
            block = "" if raw_end in line.lower() else "raw"
            continue
        if not line:
            if lines:
                paragraphs.append(" ".join(lines))
            lines = []
            block = "list" if block == "list" else ""
            gap = True
            continue
        after_gap, gap = gap, False
        indented = len(raw) - len(raw.lstrip(" ")) >= CODE_INDENT or raw[:1] == "\t"
        heading = line[0] in "#-*_" and _heading_or_break(line)
        single = heading or own_line(line)
        if block and _stays(block, raw, line, (heading, after_gap or single), content):
            continue
        if lines and line[0] in "=-|:" and _underline(line):
            lines = []
            block = "other" if "|" in line else ""
            continue
        block, content, raw_end = (
            ("", 0, "") if single else _opened(raw, line, indented and not lines)
        )
        if single or block:
            if lines:
                paragraphs.append(" ".join(lines))
            lines = []
            block = "" if block == "closed" else block
            continue
        lines.append(line)
    return paragraphs


def _unmarked(text: str) -> str:
    if "*" not in text and "_" not in text:
        return text
    return " ".join(word.strip("*_") for word in text.split(" "))


def _tick_run(text: str, start: int) -> int:
    return len(text) - start - len(text[start:].lstrip("`"))


def _plain(paragraph: str) -> str:
    """The paragraph with no emphasis marks, and each inline code span as one word that SLOT marks, so it can start a sentence and its contents never end one; a backslash-escaped backtick opens no span."""
    out: list[str] = []
    done = scan = 0
    while (start := paragraph.find("`", scan)) >= 0:
        if paragraph[start - 1 : start] == "\\":
            scan = start + 1
            continue
        width = _tick_run(paragraph, start)
        end = start + width
        while (end := paragraph.find("`", end)) >= 0 and _tick_run(
            paragraph, end
        ) != width:
            end += _tick_run(paragraph, end)
        if end < 0:
            scan = start + width
            continue
        code = paragraph[start + width : end].strip(" ").replace(" ", SLOT)
        out += [_unmarked(paragraph[done:start]), f"{SLOT}`{code}`"]
        done = scan = end + width
    return "".join([*out, _unmarked(paragraph[done:])])


def _words(paragraph: str) -> list[str]:
    """The words of a paragraph, split after each CJK sentence end outside code."""
    plain = _plain(paragraph)
    if "。" not in plain and "！" not in plain and "？" not in plain:
        return plain.split()
    return [
        part
        for word in plain.split()
        for part in ([word] if SLOT in word else CJK_END.sub(r"\1 ", word).split())
    ]


def markdown_prose(visible: str, own_line: Callable[[str], bool]) -> list[list[str]]:
    """The words of each prose paragraph of visible Markdown; lists, tables, headings, quotes, tags, indented code and each stripped line that `own_line` names are skipped."""
    return [_words(paragraph) for paragraph in _paragraphs(visible, own_line)]


def tool_folder() -> Path:
    from tool_setup import persistent_tool_folder

    return persistent_tool_folder()


def install_js(staging: Path) -> None:
    from text_reader_programs import JS_READER

    environment = dict(os.environ)
    environment.setdefault(
        "BUN_INSTALL_CACHE_DIR", str(tool_folder() / "bun" / "cache")
    )
    (staging / "package.json").write_text(JS_MANIFEST)
    (staging / "bun.lock").write_bytes((HOOKS / "text_walls.bun.lock").read_bytes())
    (staging / "reader.mjs").write_text(JS_READER)
    done = subprocess.run(
        ["bun", "install", "--frozen-lockfile", "--ignore-scripts"],
        cwd=staging,
        env=environment,
        capture_output=True,
        text=True,
        timeout=LIMIT,
        check=False,
    )
    if done.returncode:
        raise ValueError(
            INSTALL_FAILED.format(kind=LABELS["js"], error=done.stderr.strip())
        )


def compile_dart(staging: Path) -> None:
    import shutil

    from dart_coverage import run_dart
    from text_reader_programs import DART_READER

    if shutil.which("dart") is None:
        raise ValueError(NEEDS_DART)
    for suffix in ("yaml", "lock"):
        name = f"dart_declarations.pubspec.{suffix}"
        target = "pubspec." + suffix
        (staging / target).write_bytes((HOOKS / name).read_bytes())
    (staging / "reader.dart").write_text(DART_READER)
    resolve = ["pub", "get", "--enforce-lockfile"]
    try:
        try:
            run_dart([*resolve, "--offline"], staging, LIMIT)
        except ValueError:
            run_dart(resolve, staging, LIMIT)
        run_dart(["compile", "exe", "reader.dart", "-o", "reader.exe"], staging, 600)
    except ValueError as error:
        raise ValueError(READ_FAILED.format(kind="Dart", error=error)) from error


def reader_folder(
    prefix: str, parts: list[bytes], build: Callable[[Path], None]
) -> Path:
    """The folder with an installed reader, built once for each pin and program."""
    import hashlib

    digest = hashlib.sha256()
    for part in parts:
        digest.update(hashlib.sha256(part).digest())
    root = tool_folder() / "text-readers"
    folder = root / f"{prefix}-{digest.hexdigest()[:12]}"
    if (folder / READY[prefix]).is_file():
        return folder
    import fcntl
    import shutil
    import tempfile

    root.mkdir(parents=True, exist_ok=True)
    with (root / "install.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if not (folder / READY[prefix]).is_file():
            shutil.rmtree(folder, ignore_errors=True)
            staging = Path(tempfile.mkdtemp(prefix=".staging-", dir=root))
            try:
                build(staging)
                staging.rename(folder)
            except (subprocess.SubprocessError, OSError) as error:
                shutil.rmtree(staging, ignore_errors=True)
                raise ValueError(
                    INSTALL_FAILED.format(kind=LABELS[prefix], error=error)
                ) from error
            except BaseException:
                shutil.rmtree(staging, ignore_errors=True)
                raise
    return folder


def run_reader(
    command: list[str], folder: Path, query: dict[str, object], kind: str
) -> list[FileBlocks]:
    try:
        done = subprocess.run(
            command,
            cwd=folder,
            input=json.dumps(query),
            capture_output=True,
            text=True,
            timeout=LIMIT,
            check=True,
        )
        files: list[FileBlocks] = json.loads(done.stdout)["files"]
    except subprocess.CalledProcessError as error:
        raise ValueError(
            READ_FAILED.format(kind=kind, error=error.stderr.strip())
        ) from error
    except (subprocess.SubprocessError, OSError, ValueError, KeyError) as error:
        raise ValueError(READ_FAILED.format(kind=kind, error=error)) from error
    return files


def read(kind: str, query: dict[str, object]) -> list[FileBlocks]:
    """One reader process reads every file of the query."""
    import shutil

    from text_reader_programs import DART_READER, JS_READER

    if kind == "dart":
        import platform

        folder = reader_folder(
            "dart",
            [
                (HOOKS / "dart_declarations.pubspec.yaml").read_bytes(),
                (HOOKS / "dart_declarations.pubspec.lock").read_bytes(),
                DART_READER.encode(),
                f"{platform.system()} {platform.machine()}".encode(),
            ],
            compile_dart,
        )
        return run_reader([str(folder / "reader.exe")], folder, query, "Dart")
    if kind != "js":
        raise ValueError(READ_FAILED.format(kind=kind, error="no such reader"))
    if shutil.which("bun") is None:
        raise ValueError(NEEDS_BUN)
    folder = reader_folder(
        "js",
        [
            JS_MANIFEST.encode(),
            (HOOKS / "text_walls.bun.lock").read_bytes(),
            JS_READER.encode(),
        ],
        install_js,
    )
    return run_reader(["bun", str(folder / "reader.mjs")], folder, query, "TSX and JSX")
