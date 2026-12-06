"""Carry a clean `challenge` review across proven safe commits or rebases, or settle answered findings in code."""

from __future__ import annotations

import ast
import json
import posixpath
import re
import subprocess
from collections import deque
from pathlib import Path, PurePosixPath
from typing import TYPE_CHECKING
from urllib.parse import unquote

from challenge import FINDING_START, RESETS, git_text, store, unanswered_findings
from change_size import _is_dependency_file, _is_protected, configured_packages
from dependency_graph import impact_inputs, owner_language
from plans import default_branch_point, is_documentation, is_plan_path
from rule_files import is_rule_file

if TYPE_CHECKING:
    from dart_pubspec import DartIndex
    from gate_config import Group
    from python_package_layout import PyLayout

REVIEW_INPUTS = frozenset(
    {
        "docs/requirements.md",
        ".agents/models.json",
        ".hooks/challenge.py",
        ".hooks/challenge_bundle.py",
        ".hooks/challenge_carry.py",
        ".hooks/challenge_host.py",
        ".hooks/models.py",
        ".gitlab-ci.yml",
        ".husky/pre-push",
    }
)
REVIEW_FOLDERS = (
    ".agents/skills/code-review/",
    ".claude/skills/code-review/",
    ".claude/rules/",
    ".github/workflows/",
)
REVIEW_REFERENCES = ".agents/skills/code-review/references/*.md"
HARD_ENG_ENTRY = ".hooks/hard-eng.py"
MESSAGES = "--format=%B%x00"
SUBMODULES = "--ignore-submodules=none"
RAW_DIFF = ("diff", "--raw", "--no-abbrev", "--no-renames", "--no-ext-diff", SUBMODULES)
REGULAR_MODES = frozenset({"000000", "100644", "100755"})
SPEC_DOCS = frozenset({"design.md", "ui-library.md"})
JS_SUFFIXES = frozenset({".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".mts", ".cts"})
ANALYZABLE_SUFFIXES = frozenset({".py", ".dart", ".rs", *JS_SUFFIXES})
HARNESS_FILES = frozenset({"conftest.py", "setup.py", "setup.cfg", "manage.py"})
BARREL_NAMES = frozenset(
    {
        "__init__.py",
        "index.js",
        "index.jsx",
        "index.ts",
        "index.tsx",
        "index.mjs",
        "index.cjs",
        "mod.rs",
        "lib.rs",
    }
)
JS_DYNAMIC_IMPORT = re.compile(r"\b(?:import|require)\s*\(\s*(?!['\"])")
CARRIED_MESSAGES = {
    "hard-eng-update": "the base gained only Hard Eng files.",
    "plan-only": "only plan or docs files changed.",
    "disjoint-rebase": "the branch change is unchanged and the base changes are disjoint.",
}


def linked_files(root: Path, point: str) -> set[str]:
    """The files that the rule files and the code-review references link to, read at the branch point."""
    import rule_files
    import update

    try:
        listing = git_text(
            root,
            "grep",
            "-I",
            "--no-color",
            "-n",
            "-e",
            "",
            point,
            "--",
            *sorted(update.RULE_FILES),
            REVIEW_REFERENCES,
        )
    except subprocess.CalledProcessError:
        return set()
    texts: dict[str, list[str]] = {}
    for row in listing.splitlines():
        name, _, text = row[len(point) + 1 :].split(":", 2)
        texts.setdefault(name, []).append(text)
    linked: set[str] = set()
    for name, lines in texts.items():
        for _, line in rule_files.prose_lines("\n".join(lines)):
            for target in rule_files.link_targets(line):
                if not rule_files.ELSEWHERE.match(target):
                    path = unquote(target).partition("#")[0]
                    linked.add(
                        posixpath.normpath(
                            posixpath.join(posixpath.dirname(name), path)
                        )
                    )
    return linked


def reads_review(name: str, linked: set[str]) -> bool:
    import agent_hooks
    import update

    kept = {*agent_hooks.HOOK_FILES.values(), agent_hooks.CODEX_RULES_FILE}
    return (
        name in REVIEW_INPUTS | update.RULE_FILES | kept | {HARD_ENG_ENTRY}
        or name.startswith(REVIEW_FOLDERS)
        or any(
            name == target or name.startswith(target.rstrip("/") + "/")
            for target in linked
        )
    )


def last_completed_review(root: Path, revision: str) -> tuple[str, dict[str, str]]:
    """The newest completed review of this branch since it was made, as its commit and record; empty when none exists."""
    try:
        branch = git_text(root, "symbolic-ref", "--short", "-q", "HEAD")
        entries = git_text(
            root, "reflog", "--format=%H%x00%gs", f"refs/heads/{branch}"
        ).splitlines()
    except subprocess.CalledProcessError:
        return "", {}
    for entry in entries:
        commit, _, subject = entry.partition("\0")
        if subject.startswith(RESETS):
            break
        done = store(root, commit).with_suffix(".json")
        record = json.loads(done.read_text()) if done.is_file() else {}
        if record and not record["outcome"].startswith("not done"):
            return (commit, record) if commit != revision else ("", {})
    return "", {}


def carry_source(root: Path, revision: str) -> tuple[str, dict[str, str]]:
    """The newest completed review of this branch since it was made, when it is clean and of an earlier head; else nothing."""
    commit, record = last_completed_review(root, revision)
    return (commit, record) if commit and record["outcome"] == "clean" else ("", {})


def change_of(root: Path, point: str, head: str) -> tuple[str, str]:
    """The change from a point to a head, file for file and blob for blob, and its commit messages."""
    return git_text(root, *RAW_DIFF, point, head), git_text(
        root, "log", MESSAGES, f"{point}..{head}"
    )


def same_change(root: Path, old: tuple[str, str], new: tuple[str, str]) -> bool:
    """Whether the change from one point to one head is, file for file and blob for blob, the change from the other, with the same commit messages."""
    return change_of(root, *old) == change_of(root, *new)


def rebased_head(
    root: Path, old: tuple[str, str], point: str, revision: str
) -> str | None:
    """The commit below `revision` that holds the change from `old`, after a rebase onto `point`; None when no commit does."""
    wanted = change_of(root, *old)
    for commit in git_text(root, "rev-list", f"{point}..{revision}").split()[1:]:
        if change_of(root, point, commit) == wanted:
            return commit
    return None


def carry_to(
    root: Path,
    record: dict[str, str],
    revision: str,
    point: str,
    source: str,
    *,
    reason: str = "hard-eng-update",
) -> dict[str, str]:
    """A clean review of the commit `source`, written as the review of `revision`, which covers the branch from `point`."""
    found = {
        **record,
        "revision": revision,
        "covers": point,
        "carried_from": source,
        "carried_reason": reason,
    }
    found.pop("settled_from", None)
    store(root, revision).with_suffix(".json").write_text(json.dumps(found))
    return found


def clean_start(
    root: Path,
    point: str,
    revision: str | None = None,
    common: Path | None = None,
) -> tuple[str | None, str]:
    """Where a plain `challenge` starts: the newest clean review of this branch when it covers the branch from `point`, or, after a rebase, its commit that holds the same change; else the branch point."""
    if not any(store(root, "", common=common).glob("*.json")):
        return None, point
    revision = revision or git_text(root, "rev-parse", "HEAD")
    head, record = carry_source(root, revision)
    covers = record.get("covers")
    if not (head and isinstance(covers, str)):
        return None, point
    try:
        if covers == point:
            git_text(root, "merge-base", "--is-ancestor", head, revision)
            return head, point
        git_text(root, "merge-base", "--is-ancestor", covers, point)
        start = rebased_head(root, (covers, head), point, revision)
    except subprocess.CalledProcessError:
        return None, point
    if start is None:
        return None, point
    carry_to(root, record, start, point, head)
    return start, point


def _raw_diff_entries(root: Path, start: str, end: str) -> list[tuple[str, str, str]]:
    """Each changed path between `start` and `end` as `(old_mode, new_mode, path)`."""
    raw = subprocess.run(
        ["git", *RAW_DIFF, "-z", start, end],
        cwd=root,
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    parts = raw.split("\0")
    entries: list[tuple[str, str, str]] = []
    index = 0
    while index + 1 < len(parts) and parts[index].startswith(":"):
        fields = parts[index][1:].split(" ")
        entries.append((fields[0], fields[1], parts[index + 1]))
        index += 2
    return entries


def is_safe_plan_or_doc(
    name: str, linked: set[str], packages: dict[str, Group]
) -> bool:
    """Whether `name` is a plan file or plain documentation Markdown that code gates already cover, never rule text, config, or JS site content."""
    if is_plan_path(Path(name)):
        return True
    posix = PurePosixPath(name)
    if posix.suffix.lower() != ".md" or is_rule_file(name):
        return False
    if posix.name.startswith(".") or any(
        part.startswith(".") for part in posix.parts[:-1]
    ):
        return False
    if posix.name.lower() in SPEC_DOCS or reads_review(name, linked):
        return False
    return is_documentation(Path(name), owner_language(packages, name))


def _plan_or_doc_only(root: Path, start: str, revision: str, point: str) -> bool:
    """Whether every change between `start` and `revision` is a regular-file plan or safe documentation edit."""
    entries = _raw_diff_entries(root, start, revision)
    if not entries or any(
        old_mode not in REGULAR_MODES or new_mode not in REGULAR_MODES
        for old_mode, new_mode, _ in entries
    ):
        return False
    names = [name for _, _, name in entries]
    if all(is_plan_path(Path(name)) for name in names):
        return True
    linked = linked_files(root, point)
    packages = configured_packages(root, revision=revision)
    return all(is_safe_plan_or_doc(name, linked, packages) for name in names)


def _is_analyzable_base_code(name: str) -> bool:
    posix = PurePosixPath(name)
    if posix.name.startswith(".") or any(
        part.startswith(".") for part in posix.parts[:-1]
    ):
        return False
    if (
        is_rule_file(name)
        or _is_protected(posix)
        or _is_dependency_file(posix)
        or posix.name in HARNESS_FILES
    ):
        return False
    return posix.suffix.lower() in ANALYZABLE_SUFFIXES


def _touches_ancestor_barrel(remaining_code: set[str], branch_code: set[str]) -> bool:
    branch_dirs = {
        parent for name in branch_code for parent in PurePosixPath(name).parents
    }
    return any(
        PurePosixPath(name).name in BARREL_NAMES
        and PurePosixPath(name).parent in branch_dirs
        for name in remaining_code
    )


def _touches_impact_inputs(
    packages: dict[str, Group], remaining: set[str], branch_code: set[str]
) -> bool:
    branch_pkgs: set[str] = set()
    for name in branch_code:
        matches = [path for path in packages if Path(name).is_relative_to(path)]
        if matches:
            branch_pkgs.add(max(matches, key=len))
    for pkg_path in branch_pkgs:
        try:
            prefixes = impact_inputs(packages[pkg_path])
        except ValueError:
            return True
        for name in remaining:
            rel = PurePosixPath(name)
            if any(rel == pref or rel.is_relative_to(pref) for pref in prefixes):
                return True
    return False


def _has_py_dynamic_import(tree: ast.Module) -> bool:
    for node in ast.walk(tree):
        if not isinstance(node, ast.Call):
            continue
        func = node.func
        if isinstance(func, ast.Name) and func.id in {"__import__", "import_module"}:
            return True
        if isinstance(func, ast.Attribute) and func.attr == "import_module":
            return True
    return False


def _batch_git_blobs(root: Path, rev: str, names: set[str]) -> dict[str, str]:
    """Read multiple blobs at `rev` in a single `git cat-file --batch` call."""
    if not names:
        return {}
    ordered = sorted(names)
    payload = "".join(f"{rev}:{name}\n" for name in ordered).encode()
    proc = subprocess.run(
        ["git", "cat-file", "--batch"],
        cwd=root,
        input=payload,
        capture_output=True,
        check=True,
    )
    out = proc.stdout
    pos = 0
    blobs: dict[str, str] = {}
    for name in ordered:
        nl = out.find(b"\n", pos)
        if nl < 0:
            break
        header = out[pos:nl].decode(errors="replace")
        pos = nl + 1
        parts = header.split()
        if len(parts) >= 3 and parts[1] == "blob":
            size = int(parts[2])
            blobs[name] = out[pos : pos + size].decode(errors="replace")
            pos += size + 1
    return blobs


def _python_file_imports(
    rel: str, text: str, strict: bool, py_layout: PyLayout | None
) -> set[str] | None:
    import bloat_audit

    if py_layout is None:
        return None
    if not strict:
        return bloat_audit._python_test_imports(rel, text, py_layout)
    try:
        tree = ast.parse(text)
    except SyntaxError:
        return None
    if _has_py_dynamic_import(tree):
        return None
    return bloat_audit._python_imports(rel, tree, py_layout)


def _extract_file_imports(
    rel: str,
    text: str,
    strict: bool,
    all_set: set[str],
    indexes: tuple[PyLayout | None, DartIndex | None],
) -> set[str] | None:
    import bloat_audit

    py_layout, dart_index = indexes
    suffix = PurePosixPath(rel).suffix.lower()
    if suffix == ".py":
        return _python_file_imports(rel, text, strict, py_layout)
    if suffix in JS_SUFFIXES:
        if strict and JS_DYNAMIC_IMPORT.search(text):
            return None
        return bloat_audit._js_imports(rel, text, all_set)
    if suffix == ".dart":
        return (
            None
            if dart_index is None
            else bloat_audit._dart_imports(rel, text, all_set, dart_index)
        )
    if suffix == ".rs":
        return bloat_audit._rust_imports(rel, text, all_set)
    return None


def _bfs(seeds: set[str], edges: dict[str, set[str]]) -> set[str]:
    seen = set(seeds)
    pending = deque(seeds)
    while pending:
        node = pending.popleft()
        for nxt in edges.get(node, ()):
            if nxt not in seen:
                seen.add(nxt)
                pending.append(nxt)
    return seen


def _imports_disjoint(
    root: Path,
    old: str,
    rebased: str,
    branch_code: set[str],
    remaining_code: set[str],
) -> bool:
    """Whether `remaining_code` and `branch_code` have no direct or transitive static import edge in either direction."""
    from python_package_layout import build_py_layout

    tracked = [
        name
        for name in subprocess.check_output(
            ["git", "ls-tree", "-r", "--name-only", "-z", rebased],
            cwd=root,
            text=True,
        ).split("\0")
        if name
    ]
    all_set = set(tracked) | remaining_code
    wanted_suffixes = {
        PurePosixPath(name).suffix.lower() for name in branch_code | remaining_code
    }
    if wanted_suffixes & JS_SUFFIXES:
        wanted_suffixes |= JS_SUFFIXES
    relevant = [
        name
        for name in tracked
        if PurePosixPath(name).suffix.lower() in wanted_suffixes
    ]
    py_files = [name for name in all_set if name.endswith(".py")]
    py_layout = (
        build_py_layout(root, py_files, repo_paths=tracked) if py_files else None
    )
    from dart_pubspec import load_dart_index

    dart_index: DartIndex | None = (
        load_dart_index(
            root,
            [name for name in tracked if PurePosixPath(name).name == "pubspec.yaml"],
        )
        if ".dart" in wanted_suffixes
        else None
    )
    indexes: tuple[PyLayout | None, DartIndex | None] = (py_layout, dart_index)
    strict_set = branch_code | remaining_code
    forward: dict[str, set[str]] = {}
    reverse: dict[str, set[str]] = {}
    for rel in relevant:
        path = root / rel
        if not path.is_file():
            continue
        targets = _extract_file_imports(
            rel, path.read_text(errors="replace"), rel in strict_set, all_set, indexes
        )
        if targets is None:
            return False
        forward[rel] = targets
        for target in targets:
            reverse.setdefault(target, set()).add(rel)
    for rel, old_text in _batch_git_blobs(root, old, remaining_code).items():
        targets = _extract_file_imports(rel, old_text, True, all_set, indexes)
        if targets is None:
            return False
        forward.setdefault(rel, set()).update(targets)
        for target in targets:
            reverse.setdefault(target, set()).add(rel)
    connected = _bfs(branch_code, forward) | _bfs(branch_code, reverse)
    return remaining_code.isdisjoint(connected)


def _base_carry_reason(root: Path, old: str, point: str, rebased: str) -> str | None:
    """`'hard-eng-update'`, `'disjoint-rebase'`, or None when base changes since `old` require a review."""
    import update

    entries = _raw_diff_entries(root, old, point)
    if not entries or any(
        old_mode not in REGULAR_MODES or new_mode not in REGULAR_MODES
        for old_mode, new_mode, _ in entries
    ):
        return None
    names = {name for _, _, name in entries}
    linked = linked_files(root, point)
    if any(reads_review(name, linked) for name in names):
        return None
    found = update.recorded_revisions(root, old)
    proven = (
        update.proven_installed(root, old, names, *found)
        if found is not None and found[0] != found[1]
        else set()
    )
    remaining = names - proven
    if not remaining:
        return "hard-eng-update"
    branch_names = {name for _, _, name in _raw_diff_entries(root, point, rebased)}
    if remaining & branch_names:
        return None
    packages = configured_packages(root, revision=rebased)
    remaining_docs = {
        name for name in remaining if is_safe_plan_or_doc(name, linked, packages)
    }
    remaining_code = remaining - remaining_docs
    if not all(_is_analyzable_base_code(name) for name in remaining_code):
        return None
    if not remaining_code:
        return "disjoint-rebase"
    branch_code = {
        name for name in branch_names if not is_safe_plan_or_doc(name, linked, packages)
    }
    if not all(
        PurePosixPath(name).suffix.lower() in ANALYZABLE_SUFFIXES
        for name in branch_code
    ):
        return None
    if _touches_ancestor_barrel(remaining_code, branch_code) or _touches_impact_inputs(
        packages, remaining, branch_code
    ):
        return None
    return (
        "disjoint-rebase"
        if _imports_disjoint(root, old, rebased, branch_code, remaining_code)
        else None
    )


def _settled_in_code(
    root: Path,
    revision: str,
    point: str,
    head: str,
    record: dict[str, str],
) -> dict[str, str]:
    """Settle a findings round as clean in code when only plan files changed since `head` and every cited finding is answered."""
    if record.get("covers") != point:
        return {}
    git_text(root, "merge-base", "--is-ancestor", head, revision)
    entries = _raw_diff_entries(root, head, revision)
    if not entries or any(
        old_mode not in REGULAR_MODES
        or new_mode not in REGULAR_MODES
        or not is_plan_path(Path(name))
        for old_mode, new_mode, name in entries
    ):
        return {}
    output = Path(record.get("output", ""))
    text = output.read_text(errors="replace") if output.is_file() else ""
    if not any(FINDING_START.match(line) for line in text.splitlines()):
        return {}
    if unanswered_findings(root, record, revision, point=point):
        return {}
    dest = store(root, revision)
    dest.parent.mkdir(parents=True, exist_ok=True)
    out_file = dest.with_suffix(".txt")
    out_file.write_text(
        f"Settled in code from the review by {record['reviewer']} at {head}: "
        "every finding is answered by a plan decline or Decision line and nothing else changed.\n"
        "VERDICT: clean\n"
    )
    settled: dict[str, str] = {
        "reviewer": record["reviewer"],
        "revision": revision,
        "outcome": "clean",
        "covers": point,
        "output": str(out_file),
        "closing": "yes",
        "settled_from": head,
    }
    if fresh := record.get("fresh"):
        settled["fresh"] = fresh
    if via := record.get("via"):
        settled["via"] = via
    dest.with_suffix(".json").write_text(json.dumps(settled))
    return settled


def _carry_clean(
    root: Path,
    revision: str,
    point: str,
    old: str,
    head: str,
    record: dict[str, str],
) -> dict[str, str]:
    if old == point:
        git_text(root, "merge-base", "--is-ancestor", head, revision)
        if _plan_or_doc_only(root, head, revision, point):
            return carry_to(root, record, revision, point, head, reason="plan-only")
        return {}
    git_text(root, "merge-base", "--is-ancestor", old, point)
    if same_change(root, (old, head), (point, revision)):
        rebased = revision
    else:
        start = rebased_head(root, (old, head), point, revision)
        if start is None or not _plan_or_doc_only(root, start, revision, point):
            return {}
        rebased = start
    if reason := _base_carry_reason(root, old, point, rebased):
        return carry_to(root, record, revision, point, head, reason=reason)
    return {}


def carried(root: Path, revision: str) -> dict[str, str]:
    """Carry a clean review across plan/docs-only commits, a Hard Eng update, or a disjoint-base rebase, or settle answered findings in code."""
    head, record = last_completed_review(root, revision)
    point = default_branch_point(root)
    old = record.get("covers")
    if not (head and point and isinstance(old, str)):
        return {}
    if git_text(root, "status", "--porcelain", "--untracked-files=all"):
        return {}
    try:
        if record["outcome"] == "findings":
            return _settled_in_code(root, revision, point, head, record)
        if record["outcome"] == "clean":
            return _carry_clean(root, revision, point, old, head, record)
    except subprocess.CalledProcessError:
        return {}
    return {}


def carry_note(record: dict[str, str]) -> str:
    """The carry or settle explanation line for `shown()`, or empty when `record` ran directly."""
    if source := record.get("carried_from"):
        reason = record.get("carried_reason", "hard-eng-update")
        why = CARRIED_MESSAGES.get(reason, CARRIED_MESSAGES["hard-eng-update"])
        return f"Carried from the clean review at {source}: {why}"
    if settled := record.get("settled_from"):
        return (
            f"Settled in code from the review at {settled}: "
            "every finding is answered in the plans and nothing else changed."
        )
    return ""
