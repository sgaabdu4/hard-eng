"""Whether a capture record still counts at the head: one owner for every reader of a capture's commit."""

import fnmatch
import json
import subprocess
from collections.abc import Mapping, Sequence
from pathlib import Path, PurePosixPath

from plans import CAPTURES, is_plan_capture, is_plan_path, is_test_name
from project_files import keep

TAKING_FILES = frozenset(
    (
        ".hooks/browser.py",
        ".hooks/browser_engine.py",
        ".hooks/browser_indexed_db.py",
        ".hooks/browser_notes.py",
        ".hooks/browser_states.py",
        ".hooks/ui_measure.py",
        ".hooks/ui_axe.py",
        ".hooks/ui_flash.py",
        ".hooks/ui_requests.py",
        ".hooks/ui_load_frames.py",
        ".hooks/ui_shell.py",
        ".hooks/ui_rows.py",
        ".hooks/ui_fold.py",
        ".hooks/ui_shape.py",
        ".hooks/ui_spacing.py",
        ".hooks/ui_alignment.py",
        ".hooks/ui_motion.py",
        ".hooks/ui_sprawl.py",
        ".hooks/ui_scale.py",
        ".hooks/ui_tells.py",
        ".hooks/secret_text.py",
        ".hooks/route_privacy.py",
        ".hooks/ui_view.py",
        ".hooks/ui_view_svg.py",
        ".hooks/ui_faults.py",
    )
)
REPORT_FOLDER = "docs/client-report/"
ENGINE_MOVED = "the browser engine pins"
TOOL_SETUP = ".hooks/tool_setup.py"
TOOL_FILES = frozenset(
    (
        "hard-eng.gates.json",
        ".gitignore",
        ".mcp.json",
        ".codex/config.toml",
        "biome.json",
        "biome.jsonc",
    )
)
TOOL_FILE_NAMES = frozenset((".semgrepignore", "analysis_options.yaml"))
CHANGES: dict[tuple[str, str, str], tuple[str, ...]] = {}
SCREEN_CHANGES: dict[tuple[str, str, str, tuple[str, ...]], tuple[str, ...]] = {}
PLAN_FOLDERS: dict[tuple[str, str], set[Path]] = {}


def ui_patterns(root: Path, key: str = "ui_paths") -> list[str]:
    try:
        shipping = json.loads((root / "hard-eng.gates.json").read_text())["shipping"]
        patterns = shipping[key]
    except (OSError, ValueError, KeyError, TypeError):
        return []
    return [item for item in patterns if isinstance(item, str)]


def screen_neutral(name: str, patterns: Sequence[str], folders: set[Path]) -> bool:
    """Whether a changed file cannot change what a capture shows: a test-named file, a client report of the client-report skill, a plan file or capture, a file that a Hard Eng update writes, the tools' own settings, and a Markdown file outside every `ui_paths` root folder other than the design documents, since the capture measures read DESIGN.md; a file under `ui_paths` or that takes the capture never is, except a test-named one."""
    from update import maybe_installed

    path = PurePosixPath(name)
    if is_test_name(path) or name.startswith(REPORT_FOLDER):
        return True
    if name in TAKING_FILES or any(
        fnmatch.fnmatchcase(name, item) for item in patterns
    ):
        return False
    return (
        is_plan_path(Path(name))
        or is_plan_capture(name, folders)
        or maybe_installed(name)
        or name in TOOL_FILES
        or path.name in TOOL_FILE_NAMES
        or name.startswith((".github/workflows/", ".gitlab/"))
        or name == ".gitlab-ci.yml"
        or (
            path.suffix.lower() == ".md"
            and path.name not in {"DESIGN.md", "UI-LIBRARY.md"}
            and not any(name.startswith(ui_root(item)) for item in patterns)
        )
    )


def ui_root(pattern: str) -> str:
    """The folder of a `ui_paths` pattern before its first wildcard, with a closing slash; an empty text for the top folder of the repository."""
    folders = pattern.split("/")[:-1]
    fixed = next(
        (index for index, part in enumerate(folders) if set(part) & set("*?[")),
        len(folders),
    )
    return "".join(f"{part}/" for part in folders[:fixed])


def tree_changes(root: Path, commit: str, head: str) -> tuple[str, ...] | None:
    """The files that differ between two commits, or None when git does not know one of them; the pair is asked once, and a pair git does not know once while a check keeps `records` open, since a fetch can make it known."""
    key = (str(root), commit, head)
    if key not in CHANGES:
        done = keep(
            "records",
            ("diff", *key),
            lambda: subprocess.run(
                ["git", "diff", "--name-only", "--no-renames"]
                + ["--ignore-submodules=none", "-z", commit, head, "--"],
                cwd=root,
                capture_output=True,
                text=True,
                check=False,
            ),
        )
        if done.returncode:
            return None
        CHANGES[key] = tuple(sorted(name for name in done.stdout.split("\0") if name))
    return CHANGES[key]


def ask_changes(root: Path, commits: set[str], head: str) -> None:
    """Ask git once for the files that differ between each of these commits and the head, and keep each answer for `tree_changes`; a pair with no answer, as for a commit that git does not know or one with no change, is left to `tree_changes`."""
    from update import COMMIT_ID

    wanted = {
        commit
        for commit in commits
        if commit != head
        and COMMIT_ID.fullmatch(commit)
        and (str(root), commit, head) not in CHANGES
    }
    if len(wanted) < 2 or not COMMIT_ID.fullmatch(head):
        return
    pairs = "".join(f"{commit} {head}\n" for commit in sorted(wanted))
    done = subprocess.run(
        ["git", "diff-tree", "--stdin", "-r", "--name-status", "-z", "--no-renames"]
        + ["--ignore-submodules=none"],
        cwd=root,
        input=pairs,
        capture_output=True,
        text=True,
        check=False,
    )
    found: dict[str, list[str]] = {}
    names: list[str] = []
    tokens = iter(done.stdout.split("\0") if done.returncode == 0 else [])
    for token in tokens:
        if token in wanted:
            names = found.setdefault(token, [])
        elif token and found:
            names.append(next(tokens, ""))
    for commit, names in found.items():
        CHANGES[(str(root), commit, head)] = tuple(
            sorted(name for name in names if name)
        )


def committed_plan_folders(root: Path, head: str) -> set[Path]:
    """The folders of the regular plan files that the head commit holds (no symlink), so a local check and a pre-push snapshot of the same head agree; asked once for each head."""
    key = (str(root), head)
    if key not in PLAN_FOLDERS:
        done = subprocess.run(
            ["git", "ls-tree", "-r", "-z", head],
            cwd=root,
            capture_output=True,
            text=True,
            check=False,
        )
        entries: list[str] = done.stdout.split("\0") if done.returncode == 0 else []
        PLAN_FOLDERS[key] = {
            Path(name).parent
            for mode_and_sha, _, name in (entry.partition("\t") for entry in entries)
            if mode_and_sha and not mode_and_sha.startswith("120000")
            if is_plan_path(Path(name))
        } - {Path(".")}
    return PLAN_FOLDERS[key]


def status_entries(raw: str) -> list[tuple[str, str]]:
    """Each path in `git status --porcelain -z` output with its status code, with both names of a rename or copy."""
    found: list[tuple[str, str]] = []
    entries = iter(raw.split("\0"))
    for entry in entries:
        if len(entry) < 4:
            continue
        found.append((entry[:2], entry[3:]))
        if entry[0] in ("R", "C"):
            found.append((entry[:2], next(entries, "")))
    return [(code, path) for code, path in found if path]


def screen_dirty(root: Path, head: str) -> bool:
    """Whether a changed file that is not screen-neutral, or an untracked one under `ui_paths`, is in the checkout; committed UI code cannot import an untracked file outside `ui_paths` without failing the build. One git status."""
    done = subprocess.run(
        ["git", "status", "--porcelain", "-z", "--untracked-files=all"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    entries = status_entries(done.stdout if done.returncode == 0 else "")
    if not entries:
        return False
    patterns = ui_patterns(root)
    names = [
        name
        for code, name in entries
        if code != "??" or any(fnmatch.fnmatchcase(name, item) for item in patterns)
    ]
    folders = (
        committed_plan_folders(root, head)
        if head and any(Path(name).suffix.lower() in CAPTURES for name in names)
        else set()
    )
    return any(not screen_neutral(name, patterns, folders) for name in names)


def engine_pins() -> dict[str, str]:
    """The pins of the engine that takes a capture: the headless shell with its hashes and the agent-browser package; no other pin of the tool setup changes a picture."""
    import tool_setup

    return {
        "shell": tool_setup.SHELL_VERSION,
        "shell_sha256": ",".join(sorted(tool_setup.SHELL_SHA256.values())),
        "tool": tool_setup.package_spec("agent-browser"),
    }


def carry_changes(
    root: Path, record: Mapping[str, object], head: str
) -> list[str] | None:
    """The files that can change the screen and changed between the record's commit and the head, judged once for each pair of commits and `ui_paths`; None when the record cannot carry: a dirty tree, a commit that is not a full id or that git does not know."""
    from update import COMMIT_ID

    taken = record.get("commit")
    if (
        record.get("dirty")
        or not isinstance(taken, str)
        or not COMMIT_ID.fullmatch(taken)
        or not COMMIT_ID.fullmatch(head)
    ):
        return None
    names = tree_changes(root, taken, head)
    if names is None:
        return None
    if TOOL_SETUP in names:
        pins = record.get("engine")
        if pins is None or pins != engine_pins():
            return [ENGINE_MOVED]
    patterns = ui_patterns(root)
    key = (str(root), taken, head, tuple(patterns))
    if key not in SCREEN_CHANGES:
        folders = (
            committed_plan_folders(root, head)
            if any(Path(name).suffix.lower() in CAPTURES for name in names)
            else set()
        )
        SCREEN_CHANGES[key] = tuple(
            name for name in names if not screen_neutral(name, patterns, folders)
        )
    return list(SCREEN_CHANGES[key])


def capture_current(
    root: Path, record: Mapping[str, object], head: str, *, allow_dirty: bool = False
) -> bool:
    """Whether a capture record counts at the head: it was taken at the head (from a clean tree, or from any tree when allow_dirty), or at an earlier clean commit from which only files that cannot change the screen changed since. Every reader of a capture's commit asks this."""
    if record.get("commit") == head:
        return allow_dirty or not record.get("dirty")
    return carry_changes(root, record, head) == []


def not_current_reason(root: Path, record: Mapping[str, object], head: str) -> str:
    """The files behind a refusal of a capture of an earlier commit, or an empty text when the capture was not of a commit that could carry."""
    changed = carry_changes(root, record, head)
    if not changed:
        return ""
    named = ", ".join(changed[:3]) + (
        f" and {len(changed) - 3} more" if len(changed) > 3 else ""
    )
    return (
        f"; it was taken at an earlier commit ({str(record['commit'])[:12]}), and files that can change the screen changed since ({named}). "
        "A capture carries across commits that change only test files, plans and Hard Eng files"
    )
