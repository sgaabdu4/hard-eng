import subprocess
import tempfile
from pathlib import Path, PurePosixPath

MERGED_SKILL = ".agents/skills/trello-coordinator/"
SHOWN_LINES = 40
CONFLICT_HEADING = "has local edits on the same lines as this update."


def differs(root: Path, name: str) -> ValueError:
    """The refusal of an update over an installed file the project changed: the base it was built from, the last project commit that changed the file and the step that restores it."""
    from debt_change import marked_branch
    from gate_config import SOURCE_FILE
    from update_pr import generated_commits
    from update_runner import REPAIR_SUBJECT

    try:
        base = marked_branch(root)
    except (OSError, ValueError, subprocess.SubprocessError):
        base = "the base branch"
    text = f"{name} already differs; ask before replacing it. The update is built from {base}"
    listing = ["log", "--full-diff", "--no-renames", "--name-only"]
    done = subprocess.run(
        ["git", *listing, "--format=%x01%h%x1f%s", "HEAD", "--", name],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    commits = generated_commits(done.stdout.splitlines())
    hard_eng = [
        short
        for short, subject, files in commits
        if SOURCE_FILE in files or subject == REPAIR_SUBJECT
    ]
    if commits and commits[0][0] not in hard_eng:
        step = f"git checkout {hard_eng[0]} -- {name}" if hard_eng else f"git rm {name}"
        text += f"; its commit {commits[0][0]} changed it last. Restore the file through a PR on {base}: `{step}`"
    return ValueError(
        f"{text}. To change a Hard Eng file, report the fault to Hard Eng instead of editing the installed file."
    )


def conflict_blocks(merged: str) -> str:
    """The conflict blocks of a merge, local lines first, cut after a fixed number of lines."""
    shown: list[str] = []
    inside = False
    for line in merged.splitlines():
        inside = inside or line.startswith("<<<<<<< ")
        if inside:
            shown.append(line)
        inside = inside and not line.startswith(">>>>>>> ")
    if len(shown) > SHOWN_LINES:
        shown = [*shown[:SHOWN_LINES], "..."]
    return "\n".join(shown)


def refusal_reason(stderr: str) -> str:
    """The last lines of a refusal; a conflict message keeps its blocks, one per line."""
    lines = stderr.strip().splitlines()
    heading = next(
        (n for n, line in enumerate(lines) if CONFLICT_HEADING in line), None
    )
    if heading is None:
        return " | ".join(lines[-5:])
    return "\n".join(lines[heading:])


def merge_local_edits(name: str, target: Path, old: Path, content: str) -> str:
    with tempfile.TemporaryDirectory(prefix="hard-eng-merge-") as folder:
        new = Path(folder) / "new"
        new.write_text(content)
        merged = subprocess.run(
            [
                "git",
                *("-c", "merge.conflictStyle=merge"),
                "merge-file",
                "-p",
                *("-L", "local lines", "-L", "installed lines", "-L", "update lines"),
                str(target),
                str(old),
                str(new),
            ],
            capture_output=True,
            text=True,
            check=False,
        )
    if merged.returncode != 0:
        raise ValueError(
            f"{name} {CONFLICT_HEADING}\n"
            "Each block below shows the local lines, then the update's lines:\n"
            f"{conflict_blocks(merged.stdout)}\n"
            f"In {name}, put the update's lines in place of those local lines. "
            "To keep your own change, add it again after this update is in, on "
            "lines that it does not change"
        )
    if name.endswith(".py"):
        try:
            compile(merged.stdout, name, "exec")
        except SyntaxError as error:
            raise ValueError(
                f"{name} does not compile after adding the update to local edits: "
                f"{error.msg}"
            ) from error
    return merged.stdout


def resolve_scaffold_edit(
    root: Path,
    name: str,
    target: Path,
    previous: Path | None,
    content: str,
) -> str:
    """Keep upstream content when unchanged, merge local edits for MERGED_SKILL, else refuse."""
    if target.read_text() == content:
        return content
    old = previous / name if previous is not None else None
    if old is None or not old.is_file():
        raise differs(root, name)
    if target.read_bytes() == old.read_bytes():
        return content
    if not name.startswith(MERGED_SKILL):
        raise differs(root, name)
    return merge_local_edits(name, target, old, content)


def refuse_untracked_overlap(
    root: Path, tip: str, landed: str, revision: str, repair: bool
) -> None:
    """The candidate never held this checkout's ignored or untracked files, so a pull could replace them."""
    from update import local_state

    changed = subprocess.check_output(
        ["git", "diff", "--name-only", "--no-renames", "-z", tip, landed],
        cwd=root,
        text=True,
    )
    names = list(filter(None, changed.split("\0")))
    if not names:
        return
    parents = {
        str(parent)
        for name in names
        for parent in Path(name).parents
        if parent != Path(".")
        and ((root / parent).is_symlink() or (root / parent).is_file())
    }
    found = [
        line[3:].strip('"')
        for line in local_state(root, [*names, *sorted(parents)])
        if line.startswith(("?? ", "!! "))
    ]
    if found:
        from hook_chain import SETUP_COMMAND
        from update_runner import remember_failure, update_attempt

        error = ValueError(
            "The update would replace local files that Git does not track: "
            + ", ".join(found)
            + f"; move or rename them, then rerun setup to retry: {SETUP_COMMAND}"
        )
        if not repair:
            remember_failure(root, update_attempt(tip, revision), error)
        raise error


SETUP_WRITABLE_NAMES = frozenset(
    {
        "hard-eng.gates.json",
        "biome.json",
        "biome.jsonc",
        "pyproject.toml",
        "package.json",
        "analysis_options.yaml",
        "pubspec.yaml",
        "deno.json",
        "deno.jsonc",
        "setup.cfg",
        "fallow.json",
        "fallow.jsonc",
        ".fallowrc.json",
        ".fallowrc.jsonc",
        "fallow.toml",
        ".fallow.toml",
        "knip.json",
        "knip.jsonc",
        "tsconfig.json",
        ".semgrepignore",
        "pre-push",
        ".dart-decimaterc.json",
    }
)
OLD_GENERATION = (
    ".hard-eng/bootstrap.sh",
    ".hard-eng/hook.sh",
    "AGENTS.override.md",
    ".github/instructions/hard-eng.instructions.md",
)
SETUP_ROOT_FILES = frozenset(
    {
        ".gitignore",
        ".gitattributes",
        ".gitleaks.toml",
        ".mcp.json",
        ".importlinter",
        ".pre-commit-config.yaml",
        ".github/hard-eng.yml",
        ".github/mcp.json",
        ".agents/mcp_config.json",
        ".codex/config.toml",
        "scripts/local-stack.sh",
        "hard-eng.debt.json",
    }
)


DART_PLUGIN_KEY_RE = (
    r"(^[[:space:]]+|plugins:[[:space:]]*\{[^}]*)"
    r"(flutter_skill_lints|riverpod_lint)[[:space:]]*:"
)
WORKFLOW_MIGRATION_RE = r"hard-eng-tools/"


def _grep_revision(
    root: Path, revision: str, pattern: str, paths: list[str]
) -> set[str]:
    if not paths:
        return set()
    specs = [f":(literal){name}" for name in paths]
    command = ["git", "grep", "-l", "-z", "-E", pattern, revision, "--", *specs]
    try:
        listed = subprocess.run(
            command, cwd=root, capture_output=True, text=True, check=False
        )
    except OSError:
        return set(paths)
    if listed.returncode == 1:
        return set()
    if listed.returncode != 0:
        return set(paths)
    prefix = f"{revision}:"
    return {entry.removeprefix(prefix) for entry in listed.stdout.split("\0") if entry}


def matched_setup_yaml(
    root: Path, point: str, revision: str, paths: list[str]
) -> set[str]:
    """Subset of modified YAML `paths` carrying setup-migrated markers (base `point` for workflows, `revision` for Dart)."""
    workflows = [
        name
        for name in paths
        if PurePosixPath(name).parent == PurePosixPath(".github/workflows")
    ]
    dart_yaml = [name for name in paths if name not in set(workflows)]
    return _grep_revision(
        root, point, WORKFLOW_MIGRATION_RE, workflows
    ) | _grep_revision(root, revision, DART_PLUGIN_KEY_RE, dart_yaml)


def _exact_setup_written(name: str) -> bool:
    from agent_hooks import CLAUDE_WRAPPERS
    from hook_chain import WORKTREE_HOOKS
    from mcp_setup import COPILOT_HOOKS
    from update import maybe_installed

    path = PurePosixPath(name)
    return (
        maybe_installed(name)
        or name in SETUP_ROOT_FILES
        or name in OLD_GENERATION
        or path.name in CLAUDE_WRAPPERS
        or path.name.removesuffix(".project") in WORKTREE_HOOKS
        or (path.parent.as_posix() == COPILOT_HOOKS and path.suffix == ".json")
        or (name.startswith(".agents/plugins/") and name.endswith("/mcp_config.json"))
        or name.startswith(
            (".codex/", ".cursor/", ".husky/", ".context-mode/", ".codebase-memory/")
        )
        or path.name in SETUP_WRITABLE_NAMES
        or path.name.endswith(".hard-eng-project")
        or (path.name.startswith("tsconfig.") and path.suffix in {".json", ".jsonc"})
    )


def is_ambiguous_setup_yaml(name: str, kind: str, *, has_dart: bool = False) -> bool:
    """Modified YAML/workflow path that setup only edits when it carries migration markers."""
    if kind[:1] != "M" or _exact_setup_written(name):
        return False
    path = PurePosixPath(name)
    if path.suffix not in {".yml", ".yaml"}:
        return False
    if path.parent == PurePosixPath(".github/workflows"):
        return True
    return has_dart and path.parts[0] not in {".github", ".gitlab"}


def maybe_setup_written(name: str, kind: str = "", *, has_dart: bool = False) -> bool:
    """Whether `name` is a path Hard Eng's update or setup can write."""
    return _exact_setup_written(name) or is_ambiguous_setup_yaml(
        name, kind, has_dart=has_dart
    )


def setup_may_write(name: str) -> bool:
    """Whether an update or setup pass can write `name` in any project, before any fetch or tree plan."""
    return maybe_setup_written(name, "M", has_dart=True)
