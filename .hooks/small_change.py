"""The two forms of change that the size rule reads by content: a pure rename with the import lines that follow it, and a test line that follows a changed text."""

import os
import posixpath
import re
import subprocess
import sys
from collections.abc import Iterable, Iterator
from itertools import pairwise
from pathlib import Path, PurePosixPath

from change_size import _is_protected
from comments import (
    DIFF,
    DIFF_HUNK_HEADER,
    IMPORT,
    JAVASCRIPT,
    header_path,
    import_or_empty,
)
from generated_marks import generated_sources
from plans import _git_output, _is_test

MAX_RENAMES = 3
READ_BY_NAME = {
    "__init__",
    "__main__",
    "admin",
    "apple-icon",
    "apps",
    "asgi",
    "conftest",
    "default",
    "error",
    "favicon",
    "forbidden",
    "global-error",
    "global-not-found",
    "icon",
    "index",
    "instrumentation",
    "instrumentation-client",
    "lambda_function",
    "layout",
    "lib",
    "loading",
    "main",
    "manage",
    "manifest",
    "mdx-components",
    "middleware",
    "mod",
    "models",
    "not-found",
    "opengraph-image",
    "page",
    "proxy",
    "robots",
    "route",
    "settings",
    "setup",
    "sitecustomize",
    "sitemap",
    "tasks",
    "template",
    "twitter-image",
    "unauthorized",
    "urls",
    "usercustomize",
    "wsgi",
}
READ_BY_FOLDER = {"api", "app", "commands", "functions", "pages", "routes"}
PLAIN_MODES = {"100644", "100755"}
PYTHON_FROM = re.compile(r"(\s*from\s+)(\.*)([\w.]*)(\s+import\s+)(.+)")
PYTHON_IMPORT = re.compile(r"(\s*import\s+)([\w.]+)((?:\s+as\s+\w+)?\s*)")
COMMENT_MARK = re.compile(r"#|//|/\*|<!--|^\s*\*")
QUOTED = re.compile(r""""([^"\\]*)"|'([^'\\]*)'""")
SPECIFIER_PLACE = re.compile(
    r"(?:\bfrom|^\s*import|\brequire\s*\(|\bimport\s*\(|^\s*export)\s*$"
)
TEXT = re.compile(
    r""""((?:\\.|[^"\\])*)"|'((?:\\.|[^'\\])*)'|`((?:\\.|[^`\\])*)`|>([^<>{}"'`]+)(?=</)"""
)
MARKUP = {".astro", ".htm", ".html", ".jsx", ".svelte", ".tsx", ".vue"}
OPEN_TAG = r"<([A-Za-z][\w.-]*)(?:[^<>]|=>)*"
ELEMENT_TEXT = re.compile(OPEN_TAG + r">$")
# A `{` in the tag before the attribute can open code, such as a handler that assigns `label="admin"`.
SEEN_ATTRIBUTE = re.compile(
    r"<([A-Za-z][\w.-]*)(?:[^<>{}]|=>)*"
    r"""\s(?:alt|aria-label|label|placeholder|title)=["']$"""
)
DART_TEXT = re.compile(r"""(?<![\w.])Text\(\s*["']$""")
# After a text that is shown as it is; an operator or a method makes it a value.
DART_TEXT_END = re.compile(r"\s*[,)]")
# A line that wants something to be absent passes with each new word.
WANTS_ABSENT = re.compile(
    r"!|\b0\b|\bnot|[a-z]Not|\bstate:|(?i:\bno\b|false|null|none|nothing|undefined|never|empty|absent|falsy|query|hidden|removed|detached)"
)
CODE_USERS = {
    ".astro",
    ".cjs",
    ".cts",
    ".dart",
    ".js",
    ".jsx",
    ".mjs",
    ".mts",
    ".py",
    ".pyi",
    ".svelte",
    ".ts",
    ".tsx",
    ".vue",
}
SHOWN_CODE = {"example", "examples", "stories"}
MANIFESTS = (
    "package.json",
    "pubspec.yaml",
    "pyproject.toml",
    "Pipfile",
    "requirements*.txt",
    "requirements/*.txt",
    "setup.cfg",
    "setup.py",
)
# An element such as `option` also sends its text as its value, so it is not here.
SEEN_ELEMENTS = {
    "a",
    "b",
    "button",
    "caption",
    "dd",
    "div",
    "dt",
    "em",
    "figcaption",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "i",
    "label",
    "legend",
    "li",
    "p",
    "small",
    "span",
    "strong",
    "summary",
    "td",
    "text",
    "th",
}
ATTRIBUTE_ELEMENTS = SEEN_ELEMENTS | {"img", "input", "textarea"}
# Also a text in backticks, which can hold lines that look like code.
BLOCK_COMMENT = re.compile(
    r"/\*.*?\*/|<!--.*?-->|\"\"\".*?\"\"\"|'''.*?'''|`(?:\\.|[^`\\])*`", re.DOTALL
)


def _names_code_by_import(name: str) -> bool:
    path = PurePosixPath(name)
    stem = path.name.partition(".")[0]
    return not (
        _is_test(path)
        or _is_protected(path)
        or READ_BY_FOLDER.intersection(path.parts[:-1])
        or ".config" in path.suffixes
        or not stem
        or stem.startswith(("_", "+"))
        or stem in READ_BY_NAME
        or (path.suffix in {".py", ".pyi"} and stem in sys.stdlib_module_names)
    )


def _held(root: Path, ref: str, names: list[str]) -> dict[str, tuple[str, str]]:
    listed = _git_output(root, "ls-tree", "-z", ref, "--", *names).split("\0")
    entries = (entry.partition("\t") for entry in listed if entry)
    return {name: (meta.split()[0], meta.split()[2]) for meta, _, name in entries}


def _on_disk(root: Path, names: list[str]) -> dict[str, tuple[str, str]] | None:
    """The files of `names` that the disk holds under exactly that name; a disk that ignores case also answers to another one."""
    present = [
        name
        for name in names
        if ((root / name).is_file() or (root / name).is_symlink())
        and (root / name).name in os.listdir((root / name).parent)
    ]
    if any((root / name).is_symlink() for name in present):
        return None
    if not present:
        return {}
    blobs = _git_output(root, "hash-object", "--", *present).split()
    return {
        name: ("100755" if (root / name).stat().st_mode & 0o100 else "100644", blob)
        for name, blob in zip(present, blobs, strict=True)
    }


def _pairs(
    root: Path, point: str, revision: str | None, moved: list[str]
) -> dict[str, str] | None:
    """Old name to new name when `moved` holds only files renamed with no change, in one folder, with the same suffixes."""
    old = _held(root, point, moved)
    if len(old) * 2 != len(moved):
        return None
    new = _on_disk(root, moved) if revision is None else _held(root, revision, moved)
    if new is None or len(new) != len(old) or old.keys() & new.keys():
        return None
    pairs: dict[str, str] = {}
    for name, held in old.items():
        path = PurePosixPath(name)
        same = [
            other
            for other, found in new.items()
            if found == held
            and PurePosixPath(other).parent == path.parent
            and PurePosixPath(other).suffixes == path.suffixes
        ]
        if len(same) != 1 or held[0] not in PLAIN_MODES:
            return None
        pairs[name] = same[0]
        del new[same[0]]
    return pairs


def _stem(name: str) -> str:
    return PurePosixPath(name).name.partition(".")[0].casefold()


def _beside(root: Path, revision: str | None, pairs: dict[str, str]) -> bool:
    """Whether another file or folder beside a renamed file has its old or new name, so that an import can load another one; a test file is not one that an import of that name loads."""
    for old, new in pairs.items():
        folder, stems = posixpath.dirname(new), (_stem(old), _stem(new))
        listed = (
            os.listdir(root / folder)
            if revision is None
            else _git_output(
                root, "ls-tree", "-z", "--name-only", f"{revision}:{folder}"
            ).split("\0")
        )
        together = {
            PurePosixPath(other).name
            for first, other in pairs.items()
            if (_stem(first), _stem(other)) == stems
        }
        if any(
            _stem(name) in stems
            and name not in together
            and not _is_test(PurePosixPath(folder, name))
            for name in listed
        ):
            return True
    return False


def _hides_import(root: Path, point: str, new: str) -> bool:
    """Whether the new name of a file is that of a declared package or, in Python, of a module that the project imports or holds in any folder: an import could then load another one."""
    stem = PurePosixPath(new).name.partition(".")[0]
    manifests = [f":(glob)**/{name}" for name in MANIFESTS]
    declared = subprocess.run(
        ["git", "grep", "-qwF", "-e", stem, point, "--", *manifests],
        cwd=root,
        capture_output=True,
        check=False,
    )
    if declared.returncode != 1:
        return True
    if not new.endswith((".py", ".pyi")) or not stem.isidentifier():
        return False
    held = _git_output(root, "ls-tree", "-r", "-z", "--name-only", point).split("\0")
    if any(
        path.suffix in {".py", ".pyi"}
        and not _is_test(path)
        and stem in (*path.parts[:-1], path.name.partition(".")[0])
        for path in map(PurePosixPath, held)
    ):
        return True
    pattern = f"^[[:space:]]*(from|import)[[:space:]]+{stem}([[:space:].,]|$)"
    found = subprocess.run(
        ["git", "grep", "-qE", pattern, point, "--", "*.py", "*.pyi"],
        cwd=root,
        capture_output=True,
        check=False,
    )
    return found.returncode != 1


def _module_parts(user: str, dots: str, module: str) -> tuple[str, ...]:
    parts = tuple(filter(None, module.split(".")))
    if not dots:
        return parts
    base = PurePosixPath(user).parents
    return (*base[len(dots) - 1].parts, *parts) if len(dots) <= len(base) else ()


def _is_above(folder: tuple[str, ...], user: str) -> bool:
    return PurePosixPath(user).parts[: len(folder)] == folder


def _is_module(user: str, dots: str, module: str, name: str) -> bool:
    wanted = _module_parts(user, dots, module)
    path = PurePosixPath(name).with_suffix("")
    if not wanted or path.parts[-len(wanted) :] != wanted:
        return False
    above = path.parts[: -len(wanted)]
    if dots:
        return not above
    if above in ((), ("src",)) or PurePosixPath(user).parent == path.parent:
        return True
    return len(wanted) > 1 and _is_above(above, user)


def _python_follows(user: str, line: str, edited: str, old: str, new: str) -> bool:
    before, after = PYTHON_IMPORT.fullmatch(line), PYTHON_IMPORT.fullmatch(edited)
    if before and after:
        return (
            before[1] == after[1]
            and before[3] == after[3]
            and _is_module(user, "", before[2], old)
            and _is_module(user, "", after[2], new)
        )
    before, after = PYTHON_FROM.fullmatch(line), PYTHON_FROM.fullmatch(edited)
    if not before or not after or before.group(1, 2, 4) != after.group(1, 2, 4):
        return False
    dots, module = before[2], before[3]
    if before[5] == after[5]:
        return _is_module(user, dots, module, old) and _is_module(
            user, dots, after[3], new
        )
    names, edited_names = before[5].split(","), after[5].split(",")
    if module != after[3] or len(names) != len(edited_names):
        return False
    differ = [
        (a.split(), b.split())
        for a, b in zip(names, edited_names, strict=True)
        if a != b
    ]
    if len(differ) != 1:
        return False
    first, second = differ[0]
    return (
        first[1:] == second[1:]
        and _is_module(user, dots, f"{module}.{first[0]}", old)
        and _is_module(user, dots, f"{module}.{second[0]}", new)
    )


def _is_target(user: str, specifier: str, name: str) -> bool:
    path = PurePosixPath(name)
    found = [path]
    if path.suffix in JAVASCRIPT:
        found.append(path.with_suffix(""))
    dart = user.endswith(".dart")
    alias = specifier.startswith(("@/", "~/"))
    if specifier.startswith(".") or (dart and ":" not in specifier):
        joined = posixpath.normpath(posixpath.join(posixpath.dirname(user), specifier))
        return any(joined == str(target) for target in found)
    if alias:
        wanted = PurePosixPath(specifier[2:]).parts
    elif dart and specifier.startswith("package:") and "/" in specifier:
        wanted = ("lib", *PurePosixPath(specifier.partition("/")[2]).parts)
    else:
        return False
    return any(
        target.parts[-len(wanted) :] == wanted
        and _is_above(above := target.parts[: -len(wanted)], user)
        and (not alias or above[-1:] in ((), ("src",)))
        for target in found
    )


def _quoted_follows(user: str, line: str, edited: str, old: str, new: str) -> bool:
    before, after = list(QUOTED.finditer(line)), list(QUOTED.finditer(edited))
    if len(before) != 1 or len(after) != 1:
        return False
    first, second = before[0], after[0]
    was, now = first[first.lastindex or 0], second[second.lastindex or 0]
    if "package:" in was + now and was.partition("/")[0] != now.partition("/")[0]:
        return False
    return (
        line[: first.start()] == edited[: second.start()]
        and line[first.end() :] == edited[second.end() :]
        and SPECIFIER_PLACE.search(line[: first.start()]) is not None
        and _is_target(user, was, old)
        and _is_target(user, now, new)
    )


def _follows(user: str, line: str, edited: str, pair: tuple[str, str]) -> bool:
    """Whether `edited` is the import line `line` of `user` with only the module of a renamed file repointed."""
    if user.endswith((".py", ".pyi")):
        return pair[0].endswith((".py", ".pyi")) and _python_follows(
            user, line, edited, *pair
        )
    return _quoted_follows(user, line, edited, *pair)


def _diff(root: Path, point: str, revision: str | None, names: list[str]) -> str:
    target = [point] if revision is None else [point, revision]
    return subprocess.check_output(
        [*DIFF, *target, "--", *(f":(literal){name}" for name in names)], cwd=root
    ).decode(errors="replace")


def _text(root: Path, revision: str | None, name: str) -> str:
    held = (
        (root / name).read_bytes()
        if revision is None
        else subprocess.check_output(
            ["git", "show", f"{revision}:{name}"], cwd=root, stderr=subprocess.DEVNULL
        )
    )
    return held.decode(errors="replace")


def _live_lines(root: Path, revision: str | None, name: str) -> set[str]:
    """The lines of a changed file that no block comment and no text over several lines holds."""
    text = _text(root, revision, name)
    # An odd mark, such as one in a line comment, hides where a text starts and ends.
    if text.count("`") % 2:
        return set()
    return {line.removesuffix("\r") for line in BLOCK_COMMENT.sub("", text).split("\n")}


def _hunks(diff: str) -> Iterator[tuple[str, list[str], list[str]]]:
    """Each hunk of a zero-context diff: its file, its removed lines and its added lines, split only where Git splits them."""
    name = ""
    hunk: tuple[list[str], list[str]] | None = None
    for line in diff.split("\n"):
        if line.startswith("diff --git "):
            if hunk:
                yield name, *hunk
            hunk = None
        elif DIFF_HUNK_HEADER.match(line):
            if hunk:
                yield name, *hunk
            hunk = ([], [])
        elif hunk is None:
            if line.startswith(("+++ ", "--- ")) and line[4:] != "/dev/null":
                name = header_path(line[4:])
        elif line[:1] in ("-", "+"):
            hunk[line[:1] == "+"].append(line[1:].removesuffix("\r"))
    if hunk:
        yield name, *hunk


def _naming(lines: list[str], stems: Iterable[str]) -> list[str]:
    """The import lines, or their closing lines, that hold the name of a renamed file: no other line can follow it, and a big edit has very many others."""
    return [
        line
        for line in lines
        if any(stem in line for stem in stems)
        and (IMPORT.search(line) or line.lstrip().startswith("}"))
    ]


def _followed_lines(
    diff: str, pairs: dict[str, str]
) -> tuple[dict[str, int], list[tuple[str, str, str]]]:
    """Per file the lines that only repoint an import at a renamed file, and each of them with its file and the old name that it follows; an indented line stays in its hunk, so it cannot change its block."""
    olds, news = (
        {PurePosixPath(name).name.split(".")[0] for name in side}
        for side in (pairs, pairs.values())
    )
    hunks = [
        (user, _naming(removed, olds), _naming(added, news))
        for user, removed, added in _hunks(diff)
    ]
    left: dict[str, list[tuple[int, str]]] = {}
    for at, (user, _, added) in enumerate(hunks):
        left.setdefault(user, []).extend((at, edited) for edited in added)
    counts: dict[str, int] = {}
    followed: list[tuple[str, str, str]] = []
    for at, (user, removed, _) in enumerate(hunks):
        for line in removed:
            moves = not line[:1].isspace()
            found = next(
                (
                    (place, pair[0])
                    for place, (there, edited) in enumerate(left[user])
                    if moves or there == at
                    for pair in pairs.items()
                    if _follows(user, line, edited, pair)
                ),
                None,
            )
            if found:
                _, edited = left[user].pop(found[0])
                counts[user] = counts.get(user, 0) + 1
                followed.append((found[1], user, edited))
    return counts, followed


def _is_running_code(path: PurePosixPath) -> bool:
    return (
        path.suffix in CODE_USERS
        and ".stories" not in path.suffixes
        and not SHOWN_CODE.intersection(path.parts[:-1])
        and not _is_test(path)
    )


def _has_app_user(
    root: Path, revision: str | None, old: str, followed: list[tuple[str, str, str]]
) -> bool:
    """Whether code that is no test, no story, no example and no comment imports the renamed file."""
    return any(
        name == old
        and _is_running_code(PurePosixPath(user))
        and (
            user.endswith((".py", ".pyi"))
            or not COMMENT_MARK.search(QUOTED.split(edited)[0])
        )
        and edited in _live_lines(root, revision, user)
        for name, user, edited in followed
    )


def _are_own_packages(
    root: Path, revision: str | None, followed: list[tuple[str, str, str]]
) -> bool:
    """Whether each `package:` import of a renamed file names the package of that file, as its pubspec.yaml does."""
    named = {
        (old, edited.partition("package:")[2].partition("/")[0])
        for old, _, edited in followed
        if "package:" in edited
    }
    return all(
        any(
            line.startswith("name:")
            and line[5:].partition("#")[0].strip(" \t\r'\"") == package
            for line in _text(
                root, revision, f"{old.rpartition('lib/')[0]}pubspec.yaml"
            ).split("\n")
        )
        for old, package in named
    )


def without_renames(
    root: Path,
    point: str,
    revision: str | None,
    names: set[str],
    moved: list[str],
    counts: list[str],
) -> tuple[set[str], list[str], int] | None:
    """`names` and `counts` with each pure rename and the import lines that follow it left out, and the number of renames; None when a path of `moved` is not part of such a rename."""
    if len(moved) % 2 or len(moved) > 2 * MAX_RENAMES:
        return None
    if not all(map(_names_code_by_import, moved)):
        return None
    entries = [entry.split("\t", 2) for entry in counts if entry]
    binary = {name for added, _, name in entries if added == "-"}
    users = sorted(names.difference(moved, binary))
    if not users or binary.intersection(moved):
        return None
    try:
        pairs = _pairs(root, point, revision, moved)
        if (
            not pairs
            or generated_sources(root, moved)
            or _beside(root, revision, pairs)
            or any(_hides_import(root, point, new) for new in pairs.values())
        ):
            return None
        lines, followed = _followed_lines(_diff(root, point, revision, users), pairs)
        if not all(_has_app_user(root, revision, old, followed) for old in pairs):
            return None
        if not _are_own_packages(root, revision, followed):
            return None
    except (subprocess.CalledProcessError, OSError):
        return None
    left = {name: (int(a), int(r)) for a, r, name in entries if name not in binary}
    for name, count in lines.items():
        if name in left and not _is_protected(PurePosixPath(name)):
            gained, lost = left[name]
            left[name] = gained - count, lost - count
    done = {name for name in lines if left.get(name) == (0, 0)}
    rest = [
        "\t".join((*map(str, left[name]), name)) if name in left else "\t".join(entry)
        for entry in entries
        if (name := entry[2]) not in done.union(moved)
    ]
    return names.difference(moved, done), rest, len(pairs)


def _code_texts(line: str) -> Iterator[re.Match[str]]:
    """Each quoted or element text of the line up to a comment."""
    at = 0
    for found in TEXT.finditer(line):
        if COMMENT_MARK.search(line[at : found.start()]):
            return
        yield found
        at = found.end(found.lastindex or 0)


def _texts(line: str) -> tuple[str, list[str]]:
    """The line with each quoted or element text cut out, and those texts; a text in a comment stays in the line."""
    kept: list[str] = []
    texts: list[str] = []
    at = 0
    for found in _code_texts(line):
        start, end = found.span(found.lastindex or 0)
        kept.append(line[at:start])
        texts.append(line[start:end])
        at = end
    return "\0".join([*kept, line[at:]]), texts


def _changed_texts(line: str, edited: str) -> set[tuple[str, str]] | None:
    """The texts that differ between two lines that are otherwise equal; None when more than a text differs."""
    (frame, texts), (edited_frame, edited_texts) = _texts(line), _texts(edited)
    if frame != edited_frame or len(texts) != len(edited_texts):
        return None
    return {(a, b) for a, b in zip(texts, edited_texts, strict=True) if a != b}


def _loose(text: str) -> bool:
    """A text that can match more than itself: empty, blank or with a placeholder, as `{name}` or the `$name` of Dart."""
    named = (a == "$" and (b == "_" or b.isalpha()) for a, b in pairwise(text))
    return not text.strip() or "{" in text or any(named)


def _seen_texts(suffix: str, line: str, wanted: set[str]) -> set[str]:
    """The texts of `wanted` that stand where a person sees them: in an element, in an attribute such as `title`, or in a Dart `Text`."""
    seen: set[str] = set()
    for found in _code_texts(line):
        # Each search reads the line up to the text, so a long line is searched only for these.
        if found[found.lastindex or 0] not in wanted:
            continue
        before = line[: found.start() + 1]
        if suffix == ".dart":
            shown = bool(
                DART_TEXT.search(before) and DART_TEXT_END.match(line, found.end())
            )
        elif suffix not in MARKUP:
            shown = False
        elif found.lastindex == 4:
            element = ELEMENT_TEXT.search(before)
            shown = element is not None and element[1].lower() in SEEN_ELEMENTS
        else:
            element = SEEN_ATTRIBUTE.search(before)
            shown = element is not None and element[1].lower() in ATTRIBUTE_ELEMENTS
        if shown:
            seen.add(found[found.lastindex or 0])
    return seen


def _label_changes(suffix: str, line: str, edited: str) -> set[tuple[str, str]]:
    """The text changes from `line` to `edited` when nothing else differs and each changed text stands once, where a person sees it; else none."""
    changes = _changed_texts(line, edited)
    if not changes:
        return set()
    texts = _texts(line)[1]
    seen = _seen_texts(suffix, line, {a for a, _ in changes if texts.count(a) == 1})
    return changes if all(a in seen for a, _ in changes) else set()


def _made_texts(
    root: Path, point: str, revision: str | None, names: list[str]
) -> set[tuple[str, str]]:
    """The changed labels of `names`, without one that can match more than itself; none when a changed line of `names` is not only such a label, because that line can change what the value of the label means."""
    if not names:
        return set()
    made: set[tuple[str, str]] = set()
    for name, removed, added in _hunks(_diff(root, point, revision, names)):
        if len(removed) != len(added):
            return set()
        for line, edited in zip(removed, added, strict=True):
            changes = _label_changes(PurePosixPath(name).suffix, line, edited)
            if not changes:
                return set()
            if edited in _live_lines(root, revision, name):
                made |= changes
    return {(a, b) for a, b in made if not (_loose(a) or _loose(b))}


def unfollowed_test(
    root: Path,
    point: str,
    revision: str | None,
    tests: list[str],
    names: set[str],
) -> str | None:
    """The first of `tests` that loses a line which is no import, no empty line and no line replaced in place by the same line with a text that the change also makes where a person sees it."""
    wanted: list[tuple[str, set[tuple[str, str]]]] = []
    for name, removed, added in _hunks(_diff(root, point, revision, tests)):
        edits = added if len(removed) == len(added) else [None] * len(removed)
        for line, edited in zip(removed, edits, strict=True):
            if import_or_empty(line):
                continue
            changes = None if edited is None else _changed_texts(line, edited)
            if not changes or WANTS_ABSENT.search(_texts(line)[0]):
                return name
            wanted.append((name, changes))
    if not wanted:
        return None
    others = sorted(name for name in names if not _is_test(PurePosixPath(name)))
    made = _made_texts(root, point, revision, others)
    return next((name for name, changes in wanted if not changes <= made), None)
