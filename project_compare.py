"""`project_compare.py`: resumable offline comparison of two Hard Eng revisions across sealed project copies."""

import argparse
import hashlib
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tarfile
import tempfile
import time
from pathlib import Path
from types import FrameType
from typing import NamedTuple, TypedDict

SOURCE = Path(__file__).resolve().parent
DEFAULT_TIMEOUT = 3600.0
ROWS = ("not run", "new failure", "new pass", "text only", "same")
STUBS = ("gh", "codex", "claude", "agy", "glab")
PROXIES = (
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "ALL_PROXY",
    "https_proxy",
    "http_proxy",
    "all_proxy",
)
GIT_LOCATION_VARS = frozenset(
    {
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_PREFIX",
        "GIT_SUPER_PREFIX",
        "GIT_SHALLOW_FILE",
        "GIT_NAMESPACE",
    }
)
STRIPPED_ENV = (
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GITHUB_ACTIONS",
    "GITHUB_EVENT_NAME",
    "GITHUB_EVENT_PATH",
    "GITLAB_TOKEN",
    "GL_TOKEN",
    "CI_JOB_TOKEN",
    "HARD_ENG_GATE_STORE",
    "UV_PROJECT_ENVIRONMENT",
    "NO_PROXY",
    "no_proxy",
)
DEAD_PORT = "http://127.0.0.1:9"
SOURCE_MARKER = ".hooks/hard-eng-source.json"
DEBT_FILE = "hard-eng.debt.json"
GITLINK_MODE = "160000"
SAID_PREFIXES = (
    "Hard Eng",
    "Plan:",
    "Size:",
    "Checking",
    "No package",
    "Scaffold-only update:",
)
ANSI = re.compile(r"\x1b\[[0-9;]*m|\x1b\]8;;[^\x1b]*\x1b\\")
SHA = re.compile(r"\b[0-9a-f]{7,40}\b")
TIME = re.compile(r"elapsed [0-9.]+s|\b\d+(?:\.\d+)? ?(?:ms|s)\b")
GATE_RESULT = re.compile(r"^(PASS|FAIL) (.+?) \([^\n]*\) @ (.+)$", re.MULTILINE)
GATE_ERROR = re.compile(
    r"^FAIL (.+?): (?:[^\n]*|(?:[^\n]|\n(?!(?:PASS|FAIL|OUTPUT|CHECK) ))*?; elapsed[^\n]*) @ (.+)$",
    re.MULTILINE,
)
GATE_DEBT_PASS = re.compile(r"^DEBT (.+?) @ (.+?): ", re.MULTILINE)
GATE_DEBT_FAIL = re.compile(r"^FAIL (.+?) @ (.+?): ", re.MULTILINE)
REVISION_FIELD = re.compile(r'("revision"\s*:\s*)(?:"[^"]*"|null)')
GITCONFIG_BODY = (
    "[user]\n\tname = he\n\temail = he@localhost\n\tuseConfigOnly = true\n"
    "[commit]\n\tgpgsign = false\n[gc]\n\tauto = 0\n[maintenance]\n\tauto = false\n"
)
INSTALL_SCRIPT = (
    "import sys\nfrom pathlib import Path\n"
    "copy, target, previous = map(Path, sys.argv[1:4])\n"
    "sys.path.insert(0, str(target / '.hooks'))\n"
    "import update\n"
    "print(update.install_revision(copy, target, previous, sys.argv[4]))\n"
)
SITECUSTOMIZE_SCRIPT = """import importlib.abc, importlib.machinery, os, subprocess, sys
from pathlib import Path

_MIRROR, _ORIGIN_URL = os.environ.get("HE_COMPARE_MIRROR", ""), os.environ.get("HE_COMPARE_ORIGIN_URL", "")
_STRIP_GIT = set("GIT_DIR GIT_WORK_TREE GIT_COMMON_DIR GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES GIT_PREFIX GIT_SUPER_PREFIX GIT_SHALLOW_FILE GIT_NAMESPACE".split())

def _git(cwd, env, *args, check=True, timeout=120):
    return subprocess.run(["git", *args], cwd=cwd, env=env, capture_output=True, text=True, check=check, timeout=timeout)

def _populate_submodules(tree, donor, env):
    if not (tree / ".gitmodules").is_file():
        return
    declared = _git(tree, env, "config", "-f", ".gitmodules", "-z", "--get-regexp", r"^submodule\\..*\\.path$", check=False)
    if declared.returncode != 0:
        return
    _git(tree, env, "submodule", "init", check=False)
    for entry in filter(None, declared.stdout.split("\\0")):
        key, _, sub_path = entry.partition("\\n")
        donor_sub = donor / sub_path
        if not (donor_sub / ".git").exists():
            continue
        git_dir = _git(donor_sub, env, "rev-parse", "--absolute-git-dir", check=False)
        if git_dir.returncode != 0 or not git_dir.stdout.strip():
            continue
        name = key.removeprefix("submodule.").removesuffix(".path")
        _git(tree, env, "config", f"submodule.{name}.url", Path(git_dir.stdout.strip()).as_uri())
        _git(tree, env, "-c", "protocol.file.allow=always", "submodule", "update", "--quiet", "--init", "--depth=1", "--", sub_path)

def _make_fetch(module, mirror):
    def fetch_sources(temporary, revision, previous):
        source, old = temporary / "source", temporary / "previous"
        env = {k: v for k, v in os.environ.items() if k not in _STRIP_GIT}
        _git(None, env, "clone", "--quiet", "--shared", "--no-checkout", str(mirror), str(source))
        _git(source, env, "checkout", "--quiet", "--detach", revision, timeout=60)
        ordered = getattr(module, "ordered", None)
        if callable(ordered):
            ordered(source, revision, previous)
        _git(source, env, "worktree", "add", "--quiet", "--detach", str(old), previous, timeout=60)
        _populate_submodules(source, mirror, env)
        _populate_submodules(old, mirror, env)
        return source, old
    return fetch_sources

class _Patch(importlib.abc.MetaPathFinder):
    def find_spec(self, name, path, target=None):
        if name not in ("update", "forge"):
            return None
        spec = importlib.machinery.PathFinder.find_spec(name, path)
        if spec is None or spec.loader is None:
            return spec
        original_exec = spec.loader.exec_module
        def exec_module(module):
            original_exec(module)
            if name == "update" and _MIRROR:
                mirror = Path(_MIRROR).resolve()
                module.verified_revision = lambda revision: True
                module.REPOSITORY = mirror.as_uri()
                if hasattr(module, "fetch_sources") and (mirror / ".git").exists():
                    module.fetch_sources = _make_fetch(module, mirror)
            elif name == "forge" and _ORIGIN_URL and hasattr(module, "remote_origin_url"):
                orig_url = module.remote_origin_url
                module.remote_origin_url = lambda root: orig_url(root) or _ORIGIN_URL
        spec.loader.exec_module = exec_module
        return spec

sys.meta_path.insert(0, _Patch())
"""


class MissingRevisionError(ValueError):
    """A required Hard Eng commit or skill submodule pin is absent locally."""


class ProjectEntry(NamedTuple):
    tag: str
    key: str
    path: Path
    base_branch: str


class TreeRef(NamedTuple):
    commit: str
    tree_hash: str
    path: Path


class ProjectTarget(NamedTuple):
    entry: ProjectEntry
    project_head: str
    previous_rev: str | None
    origin_url: str
    error: str


SideResult = TypedDict(
    "SideResult",
    {
        "ok": bool,
        "exit_code": int | None,
        "gates": dict[str, str],
        "said": list[str],
        "error": str,
    },
)
ProjectResult = TypedDict(
    "ProjectResult",
    {
        "complete": bool,
        "tag": str,
        "base": str,
        "head": str,
        "base_tree": str,
        "head_tree": str,
        "project_head": str,
        "previous": str | None,
        "row": str,
        "sides": dict[str, SideResult],
    },
)


def clean_git_env(extra: dict[str, str] | None = None) -> dict[str, str]:
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in GIT_LOCATION_VARS and k not in {"NO_PROXY", "no_proxy"}
    }
    env.update(dict.fromkeys(PROXIES, DEAD_PORT))
    env.update(
        {
            "GIT_TERMINAL_PROMPT": "0",
            "GIT_SSH_COMMAND": "false",
            "GIT_ALLOW_PROTOCOL": "file",
        }
    )
    if extra:
        env.update(extra)
    return env


def run_git(
    cwd: Path, *args: str, env: dict[str, str] | None = None
) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", "-C", str(cwd), *args],
        capture_output=True,
        text=True,
        check=False,
        env=clean_git_env() if env is None else env,
    )


def git_output(cwd: Path, *args: str, env: dict[str, str] | None = None) -> str:
    done = run_git(cwd, *args, env=env)
    if done.returncode != 0:
        raise ValueError(
            f"git {args[0]} failed in {cwd.name}: {done.stderr.strip() or done.stdout.strip()}"
        )
    return done.stdout.strip()


def stop_process_group(proc: subprocess.Popen[str]) -> None:
    try:
        os.killpg(proc.pid, signal.SIGTERM)
    except ProcessLookupError:
        return
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
    proc.communicate()


def run_scoped(
    cmd: list[str], cwd: Path, env: dict[str, str], timeout: float
) -> tuple[int, str]:
    """Run a child in its own session, terminating gracefully before SIGKILL."""
    if timeout <= 0:
        raise subprocess.TimeoutExpired(cmd, timeout)
    proc = subprocess.Popen(
        cmd,
        cwd=cwd,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        start_new_session=True,
    )
    try:
        output, _ = proc.communicate(timeout=timeout)
        return proc.returncode, output or ""
    except BaseException:
        stop_process_group(proc)
        raise


def checkout_roots(source: Path) -> list[Path]:
    roots = [SOURCE.resolve(), source.resolve()]
    top = run_git(source, "rev-parse", "--show-toplevel")
    if top.returncode == 0 and top.stdout.strip():
        roots.append(Path(top.stdout.strip()).resolve())
    return list(dict.fromkeys(roots))


def require_outside_checkout(path: Path, label: str, roots: list[Path]) -> None:
    resolved, absolute = path.resolve(), Path(os.path.abspath(path))
    for root in roots:
        if resolved.is_relative_to(root) or absolute.is_relative_to(root):
            raise ValueError(
                f"{label} is inside the checkout ({path}); keep it outside the repository"
            )


def load_projects(list_path: Path) -> list[ProjectEntry]:
    if not list_path.is_file():
        raise ValueError(f"project list not found: {list_path}")
    entries: list[ProjectEntry] = []
    for line_no, raw in enumerate(list_path.read_text().splitlines(), 1):
        parts = raw.split("\t")
        if len(parts) != 2 or not parts[0].strip() or not parts[1].strip():
            raise ValueError(
                f"{list_path}:{line_no}: expected '<local path>\\t<base branch>'"
            )
        resolved_path = Path(parts[0].strip()).expanduser().resolve()
        branch = parts[1].strip()
        key = hashlib.sha256(f"{resolved_path}\t{branch}".encode()).hexdigest()[:12]
        entries.append(ProjectEntry(f"p{line_no}", key, resolved_path, branch))
    if not entries:
        raise ValueError(f"project list is empty: {list_path}")
    return entries


def resolve_revision(source: Path, ref: str) -> tuple[str, str]:
    found = run_git(source, "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}")
    if found.returncode != 0 or not found.stdout.strip():
        raise MissingRevisionError(
            f"Hard Eng revision {ref} is missing locally; nothing was fetched"
        )
    commit_sha = found.stdout.strip()
    tree_hash = git_output(
        source, "rev-parse", "--verify", "--quiet", f"{commit_sha}^{{tree}}"
    )
    return commit_sha, tree_hash


def extract_archive(repo: Path, rev: str, dest: Path) -> None:
    dest.mkdir(parents=True, exist_ok=True)
    proc = subprocess.Popen(
        ["git", "-C", str(repo), "archive", "--format=tar", rev],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env=clean_git_env(),
    )
    try:
        assert proc.stdout is not None
        with tarfile.open(fileobj=proc.stdout, mode="r|") as archive:
            archive.extractall(dest, filter="data")
    except tarfile.ReadError:
        pass
    stderr_bytes = proc.stderr.read() if proc.stderr is not None else b""
    if proc.wait() != 0:
        raise MissingRevisionError(
            f"git archive failed for {rev} in {repo.name}: "
            f"{stderr_bytes.decode(errors='replace').strip()}"
        )


def unpack_submodules(source: Path, commit_sha: str, dest: Path) -> None:
    for line in git_output(source, "ls-tree", "-r", commit_sha).splitlines():
        meta, _, sub_path = line.partition("\t")
        mode, _, pin = meta.split(" ")
        if mode != GITLINK_MODE:
            continue
        sub_repo = source / sub_path
        if not (sub_repo / ".git").exists():
            raise MissingRevisionError(
                f"skill submodule {sub_path} at {pin} is missing locally; nothing was fetched"
            )
        check = run_git(
            sub_repo, "rev-parse", "--verify", "--quiet", f"{pin}^{{commit}}"
        )
        if check.returncode != 0:
            raise MissingRevisionError(
                f"skill submodule {sub_path} pin {pin} is missing locally; nothing was fetched"
            )
        extract_archive(sub_repo, pin, dest / sub_path)


TREE_GIT_CONFIG = (
    ("user.name", "he"),
    ("user.email", "he@localhost"),
    ("commit.gpgsign", "false"),
    ("core.hooksPath", "/dev/null"),
    ("gc.auto", "0"),
    ("maintenance.auto", "false"),
)


def build_tree(source: Path, commit_sha: str, tree_hash: str, trees_dir: Path) -> Path:
    trees_dir.mkdir(parents=True, exist_ok=True)
    target = trees_dir / tree_hash
    temp_dir = Path(
        tempfile.mkdtemp(prefix=f".tmp-{tree_hash[:12]}-{os.getpid()}-", dir=trees_dir)
    )
    try:
        extract_archive(source, commit_sha, temp_dir)
        unpack_submodules(source, commit_sha, temp_dir)
        git_env = clean_git_env({"GIT_CONFIG_GLOBAL": "/dev/null"})
        git_output(temp_dir, "init", "-q", env=git_env)
        git_output(temp_dir, "add", "-A", env=git_env)
        opts = [x for k, v in TREE_GIT_CONFIG for x in ("-c", f"{k}={v}")]
        git_output(
            temp_dir, *opts, "commit", "-q", "-m", f"tree {tree_hash}", env=git_env
        )
        try:
            os.rename(temp_dir, target)
        except OSError:
            if (target / ".git").exists():
                remove_tree(temp_dir)
                return target
            raise
    except BaseException:
        remove_tree(temp_dir)
        raise
    return target


def ensure_tree(
    source: Path, ref: str, trees_dir: Path, roots: list[Path] | None = None
) -> TreeRef:
    commit_sha, tree_hash = resolve_revision(source, ref)
    target = trees_dir / tree_hash
    if roots:
        require_outside_checkout(trees_dir, "--out trees", roots)
        require_outside_checkout(target, "cached tree", roots)
    if (target / ".git").exists():
        return TreeRef(commit_sha, tree_hash, target)
    return TreeRef(
        commit_sha, tree_hash, build_tree(source, commit_sha, tree_hash, trees_dir)
    )


def remove_tree(folder: Path) -> None:
    for _ in range(20):
        shutil.rmtree(folder, ignore_errors=True)
        if not folder.exists():
            return
        time.sleep(0.1)


def write_sitecustomize(site_dir: Path) -> Path:
    path = site_dir / "sitecustomize.py"
    path.write_text(SITECUSTOMIZE_SCRIPT)
    return path


def write_stubs(stubs_dir: Path) -> None:
    stubs_dir.mkdir(parents=True, exist_ok=True)
    for name in STUBS:
        stub = stubs_dir / name
        stub.write_text(
            f'#!/bin/sh\necho "{name}: stub in a sealed copy" >&2\nexit 1\n'
        )
        stub.chmod(0o755)


def host_tool_env() -> dict[str, str]:
    root = os.environ.get("RUNNER_TEMP") or os.environ.get("TMPDIR")
    shared = Path(root or tempfile.gettempdir()) / "hard-eng-tools"
    storage = shared if "RUNNER_TEMP" in os.environ else shared / "shared"
    defaults = {
        "HARD_ENG_TOOLS_DIR": str(storage),
        "MISE_DATA_DIR": str(storage / "mise/data"),
        "MISE_CACHE_DIR": str(storage / "mise/cache"),
        "MISE_STATE_DIR": str(storage / "mise/state"),
        "BUN_INSTALL_CACHE_DIR": str(shared / "bun/cache"),
    }
    return {k: os.environ.get(k) or v for k, v in defaults.items()}


def sealed_env(
    scratch: Path, source: Path, *, origin_url: str = "", uv_env: Path | None = None
) -> dict[str, str]:
    tool_env = host_tool_env()
    env = clean_git_env()
    for name in STRIPPED_ENV:
        env.pop(name, None)
    env.update(tool_env)
    env["PATH"] = f"{scratch / 'stubs'}{os.pathsep}{env.get('PATH', '')}"
    env["TMPDIR"] = str(scratch / "tmp")
    env["AGENT_BROWSER_SOCKET_DIR"] = str(scratch / "ab")
    env["GIT_CONFIG_GLOBAL"] = str(scratch / "gitconfig")
    env["PYTHONUNBUFFERED"] = "1"
    env["PYTHONPATH"] = os.pathsep.join(
        [str(scratch / "site"), *filter(None, [env.get("PYTHONPATH")])]
    )
    env["HE_COMPARE_MIRROR"] = str(source.resolve())
    if origin_url:
        env["HE_COMPARE_ORIGIN_URL"] = origin_url
    else:
        env.pop("HE_COMPARE_ORIGIN_URL", None)
    if uv_env is not None:
        env["UV_PROJECT_ENVIRONMENT"] = str(uv_env)
    return env


def read_installed_revision(
    entry: ProjectEntry, project_head: str
) -> tuple[str | None, str]:
    marker = run_git(entry.path, "show", f"{project_head}:{SOURCE_MARKER}")
    if marker.returncode != 0:
        return None, f"{entry.tag}: {SOURCE_MARKER} missing at {entry.base_branch}"
    try:
        parsed = json.loads(marker.stdout)
    except ValueError as error:
        return None, f"{entry.tag}: invalid {SOURCE_MARKER}: {error}"
    rev = parsed.get("revision") if isinstance(parsed, dict) else None
    if not isinstance(rev, str) or not rev.strip():
        return None, f"{entry.tag}: missing installed revision in {SOURCE_MARKER}"
    return rev.strip(), ""


def resolve_project_target(entry: ProjectEntry) -> ProjectTarget:
    if not entry.path.is_dir():
        raise ValueError(f"{entry.tag}: project folder not found: {entry.path}")
    origin = run_git(entry.path, "config", "--get", "remote.origin.url")
    origin_url = origin.stdout.strip() if origin.returncode == 0 else ""
    for ref in (
        f"refs/remotes/origin/{entry.base_branch}",
        f"refs/heads/{entry.base_branch}",
    ):
        found = run_git(
            entry.path, "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}"
        )
        if found.returncode == 0 and found.stdout.strip():
            project_head = found.stdout.strip()
            rev, error = read_installed_revision(entry, project_head)
            return ProjectTarget(entry, project_head, rev, origin_url, error)
    raise ValueError(
        f"{entry.tag}: base branch {entry.base_branch} not found in {entry.path}"
    )


def donor_submodule_dir(
    donor: Path, name: str, sub_path: str, git_env: dict[str, str]
) -> Path | None:
    donor_sub = donor / sub_path
    if (donor_sub / ".git").exists():
        found = run_git(donor_sub, "rev-parse", "--absolute-git-dir", env=git_env)
        if found.returncode == 0 and found.stdout.strip():
            return Path(found.stdout.strip())
    common = run_git(
        donor, "rev-parse", "--path-format=absolute", "--git-common-dir", env=git_env
    )
    if common.returncode == 0 and common.stdout.strip():
        module_dir = Path(common.stdout.strip()) / "modules" / name
        if (module_dir / "HEAD").is_file():
            return module_dir
    return None


def populate_local_submodules(tree: Path, donor: Path, git_env: dict[str, str]) -> None:
    if not (tree / ".gitmodules").is_file():
        return
    args = (
        "config",
        "-f",
        ".gitmodules",
        "-z",
        "--get-regexp",
        r"^submodule\..*\.path$",
    )
    listed = run_git(tree, *args, env=git_env)
    if listed.returncode != 0:
        return
    run_git(tree, "submodule", "init", env=git_env)
    for item in filter(None, listed.stdout.split("\0")):
        key, _, sub_path = item.partition("\n")
        name = key.removeprefix("submodule.").removesuffix(".path")
        git_dir = donor_submodule_dir(donor, name, sub_path, git_env)
        if git_dir is None:
            continue
        git_output(
            tree, "config", f"submodule.{name}.url", git_dir.as_uri(), env=git_env
        )
        sub_cmd = ("-c", "protocol.file.allow=always", "submodule", "update", "--quiet")
        git_output(tree, *sub_cmd, "--init", "--depth=1", "--", sub_path, env=git_env)
        if (tree / sub_path / ".gitmodules").is_file():
            populate_local_submodules(tree / sub_path, donor / sub_path, git_env)


def prepare_sealed_copy(
    target: ProjectTarget, scratch: Path, git_env: dict[str, str]
) -> Path:
    copy_dir = scratch / "copy"
    copy_dir.mkdir(parents=True, exist_ok=True)
    git_output(copy_dir, "init", "-q", env=git_env)
    with (copy_dir / ".git/info/exclude").open("a", encoding="utf-8") as exclude:
        exclude.write("__pycache__/\n")
    donor, base_branch = str(target.entry.path), target.entry.base_branch
    git_output(
        copy_dir, "fetch", "-q", "--no-tags", donor, target.project_head, env=git_env
    )
    git_output(copy_dir, "branch", "-f", "he-base", "FETCH_HEAD", env=git_env)
    git_output(
        copy_dir, "checkout", "-q", "-B", "hard-eng/update", "he-base", env=git_env
    )
    git_output(
        copy_dir,
        "update-ref",
        f"refs/remotes/origin/{base_branch}",
        "he-base",
        env=git_env,
    )
    origin_head = run_git(
        target.entry.path, "symbolic-ref", "-q", "--short", "refs/remotes/origin/HEAD"
    )
    default = base_branch
    if origin_head.returncode == 0 and origin_head.stdout.strip():
        cand = origin_head.stdout.strip().removeprefix("origin/")
        refspec = f"+refs/remotes/origin/{cand}:refs/remotes/origin/{cand}"
        if (
            cand == base_branch
            or not run_git(
                copy_dir, "fetch", "-q", "--no-tags", donor, refspec, env=git_env
            ).returncode
        ):
            default = cand
    run_git(
        copy_dir,
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        f"refs/remotes/origin/{default}",
        env=git_env,
    )
    populate_local_submodules(copy_dir, target.entry.path, git_env)
    return copy_dir


def restore_base_file(
    copy_dir: Path, base_commit: str, rel_path: str, git_env: dict[str, str]
) -> None:
    held = run_git(copy_dir, "cat-file", "-e", f"{base_commit}:{rel_path}", env=git_env)
    target = copy_dir / rel_path
    if held.returncode == 0:
        git_output(copy_dir, "checkout", base_commit, "--", rel_path, env=git_env)
    elif target.exists():
        target.unlink()
        run_git(
            copy_dir, "rm", "-q", "-f", "--ignore-unmatch", "--", rel_path, env=git_env
        )


def rewrite_source_revision(
    copy_dir: Path,
    base_commit: str,
    full_sha: str,
    previous_rev: str | None,
    git_env: dict[str, str],
) -> None:
    marker = copy_dir / SOURCE_MARKER
    if marker.is_file():
        original = marker.read_text()
        data = json.loads(original)
        if not (isinstance(data, dict) and data.get("revision") == full_sha):
            updated, count = REVISION_FIELD.subn(
                rf'\g<1>"{full_sha}"', original, count=1
            )
            if count == 0 and isinstance(data, dict):
                data["revision"] = full_sha
                updated = json.dumps(data, indent=2) + "\n"
            marker.write_text(updated)
            git_output(copy_dir, "add", "--", SOURCE_MARKER, env=git_env)
    if previous_rev == full_sha:
        restore_base_file(copy_dir, base_commit, DEBT_FILE, git_env)
    if not run_git(copy_dir, "diff", "--cached", "--quiet", env=git_env).returncode:
        return
    if git_output(copy_dir, "rev-parse", "HEAD", env=git_env) != base_commit:
        if not run_git(
            copy_dir, "diff", "--cached", "--quiet", base_commit, env=git_env
        ).returncode:
            git_output(copy_dir, "reset", "-q", "--hard", base_commit, env=git_env)
            return
        git_output(copy_dir, "commit", "-q", "--amend", "--no-edit", env=git_env)
    else:
        msg = f"Update Hard Eng to {full_sha}"
        git_output(copy_dir, "commit", "-q", "-m", msg, env=git_env)


def parse_check_output(
    raw: str, copy_dir: Path, scratch: Path
) -> tuple[dict[str, str], list[str]]:
    text = ANSI.sub("", raw)
    for prefix, token in (
        (str(copy_dir.resolve()), "COPY"),
        (str(copy_dir), "COPY"),
        (str(scratch.resolve()), "SEAL"),
        (str(scratch), "SEAL"),
    ):
        text = text.replace(prefix, token)
    gates: dict[str, str] = {}
    diagnostics: set[str] = set()
    for match in GATE_RESULT.finditer(text):
        gates[f"{match[2]}@{match[3]}"] = match[1]
    for match in GATE_ERROR.finditer(text):
        gates[f"{match[1]}@{match[2]}"] = "FAIL"
        diagnostics.add(SHA.sub("SHA", TIME.sub("T", match[0].rstrip())))
    for pattern, status in ((GATE_DEBT_PASS, "PASS"), (GATE_DEBT_FAIL, "FAIL")):
        for match in pattern.finditer(text):
            gates[f"{match[1]}@{match[2]}"] = status
    for line in text.splitlines():
        if (
            line.startswith(SAID_PREFIXES)
            or GATE_DEBT_FAIL.match(line)
            or GATE_DEBT_PASS.match(line)
        ):
            diagnostics.add(SHA.sub("SHA", TIME.sub("T", line.rstrip())))
    return gates, sorted(diagnostics)


def failed_side(error: str) -> SideResult:
    return {"ok": False, "exit_code": None, "gates": {}, "said": [], "error": error}


def run_side(
    source: Path,
    target: ProjectTarget,
    side_name: str,
    side_tree: TreeRef,
    prev_tree: TreeRef,
    timeout: float,
) -> SideResult:
    scratch = Path(
        tempfile.mkdtemp(prefix=f"project-compare-{target.entry.tag}-{side_name}-")
    ).resolve()
    deadline = time.monotonic() + timeout
    try:
        for folder in ("tmp", "ab", "site"):
            (scratch / folder).mkdir()
        (scratch / "gitconfig").write_text(GITCONFIG_BODY)
        write_stubs(scratch / "stubs")
        write_sitecustomize(scratch / "site")
        install_env = sealed_env(
            scratch, source, origin_url=target.origin_url, uv_env=scratch / "uv-venv"
        )
        copy_dir = prepare_sealed_copy(target, scratch, install_env)
        install_args = [
            sys.executable,
            "-c",
            INSTALL_SCRIPT,
            str(copy_dir),
            str(side_tree.path),
            str(prev_tree.path),
            side_tree.commit,
        ]
        rc, out = run_scoped(
            install_args, copy_dir, install_env, deadline - time.monotonic()
        )
        if rc != 0:
            return failed_side(
                f"install exited {rc}: {' | '.join(out.strip().splitlines()[-3:])}"
            )
        rewrite_source_revision(
            copy_dir,
            target.project_head,
            side_tree.commit,
            target.previous_rev,
            install_env,
        )
        check_env = sealed_env(scratch, source, origin_url=target.origin_url)
        check_args = [
            sys.executable,
            ".hooks/hard-eng.py",
            "check",
            "--base",
            target.project_head,
        ]
        check_rc, check_out = run_scoped(
            check_args, copy_dir, check_env, deadline - time.monotonic()
        )
        gates, said = parse_check_output(check_out, copy_dir, scratch)
        return {
            "ok": True,
            "exit_code": check_rc,
            "gates": gates,
            "said": said,
            "error": "",
        }
    except subprocess.TimeoutExpired:
        return failed_side(f"side {side_name} timed out after {timeout:g}s")
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        return failed_side(str(error))
    finally:
        remove_tree(scratch)


def classify_sides(base_side: SideResult, head_side: SideResult) -> str:
    if not base_side["ok"] or not head_side["ok"]:
        return "not run"
    base_gates, head_gates = base_side["gates"], head_side["gates"]
    keys = set(base_gates) | set(head_gates)
    if (base_side["exit_code"] == 0 and head_side["exit_code"] != 0) or any(
        head_gates.get(key) == "FAIL" and base_gates.get(key) != "FAIL" for key in keys
    ):
        return "new failure"
    if (base_side["exit_code"] != 0 and head_side["exit_code"] == 0) or any(
        base_gates.get(key) == "FAIL" and head_gates.get(key) != "FAIL" for key in keys
    ):
        return "new pass"
    if set(base_side["said"]) != set(head_side["said"]):
        return "text only"
    return "same"


def compare_project(
    source: Path,
    target: ProjectTarget,
    base_tree: TreeRef,
    head_tree: TreeRef,
    trees_dir: Path,
    timeout: float,
    roots: list[Path] | None = None,
) -> ProjectResult:
    if target.error or target.previous_rev is None:
        side_err = failed_side(target.error or "missing project metadata")
        sides = {"base": side_err, "head": side_err}
    else:
        try:
            prev_tree = ensure_tree(source, target.previous_rev, trees_dir, roots)
        except (MissingRevisionError, OSError, ValueError) as error:
            side_err = failed_side(str(error))
            sides = {"base": side_err, "head": side_err}
        else:
            sides = {
                "base": run_side(source, target, "base", base_tree, prev_tree, timeout),
                "head": run_side(source, target, "head", head_tree, prev_tree, timeout),
            }
    return {
        "complete": True,
        "tag": target.entry.tag,
        "base": base_tree.commit,
        "head": head_tree.commit,
        "base_tree": base_tree.tree_hash,
        "head_tree": head_tree.tree_hash,
        "project_head": target.project_head,
        "previous": target.previous_rev,
        "row": classify_sides(sides["base"], sides["head"]),
        "sides": sides,
    }


def result_file(
    out: Path, project_key: str, base_tree: str, head_tree: str, project_head: str
) -> Path:
    return (
        out / "results" / project_key / f"{base_tree}-{head_tree}-{project_head}.json"
    )


def load_complete_result(
    path: Path, base_tree: TreeRef, head_tree: TreeRef, project_head: str
) -> dict[str, object] | None:
    if not path.is_file():
        return None
    try:
        data = json.loads(path.read_text())
    except (OSError, ValueError):
        return None
    if (
        isinstance(data, dict)
        and data.get("complete") is True
        and data.get("row") in ROWS
        and data.get("base") == base_tree.commit
        and data.get("head") == head_tree.commit
        and data.get("base_tree") == base_tree.tree_hash
        and data.get("head_tree") == head_tree.tree_hash
        and data.get("project_head") == project_head
        and isinstance(data.get("sides"), dict)
    ):
        return data
    return None


def write_json_atomic(path: Path, payload: object, roots: list[Path]) -> None:
    require_outside_checkout(path.parent, "output folder", roots)
    require_outside_checkout(path, "output file", roots)
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, raw_tmp = tempfile.mkstemp(
        prefix=f".tmp-{path.stem[:12]}-{os.getpid()}-", suffix=".json", dir=path.parent
    )
    tmp_path = Path(raw_tmp)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            handle.write(json.dumps(payload, indent=2) + "\n")
        os.replace(tmp_path, path)
    except BaseException:
        tmp_path.unlink(missing_ok=True)
        raise


def handle_stop(number: int, _frame: FrameType | None) -> None:
    raise SystemExit(128 + number)


def parser() -> argparse.ArgumentParser:
    cmd = argparse.ArgumentParser(
        prog="project_compare.py",
        description="Compare two Hard Eng revisions across sealed project copies with tree-hash caching and resume.",
    )
    cmd.add_argument("--base", required=True, help="Base Hard Eng Git ref")
    cmd.add_argument("--head", required=True, help="Head Hard Eng Git ref")
    cmd.add_argument("--projects", type=Path, required=True, help="Project list file")
    cmd.add_argument("--out", type=Path, required=True, help="Output directory")
    return cmd


def main(
    argv: list[str], *, source: Path = SOURCE, timeout: float = DEFAULT_TIMEOUT
) -> int:
    args = parser().parse_args(argv)
    for sig_name in ("SIGTERM", "SIGHUP", "SIGALRM"):
        signal.signal(getattr(signal, sig_name), handle_stop)
    repo = source.resolve()
    try:
        if timeout <= 0:
            raise ValueError("timeout must be positive")
        roots = checkout_roots(repo)
        require_outside_checkout(args.projects, "--projects", roots)
        require_outside_checkout(args.out, "--out", roots)
        entries = load_projects(args.projects)
        out = args.out.resolve()
        trees_dir, done_path = out / "trees", out / "done.json"
        for label, dest in (
            ("--out trees", trees_dir),
            ("--out results", out / "results"),
            ("--out done.json", done_path),
        ):
            require_outside_checkout(dest, label, roots)
        resolve_revision(repo, args.base)
        resolve_revision(repo, args.head)
        targets = [resolve_project_target(entry) for entry in entries]
        base_tree = ensure_tree(repo, args.base, trees_dir, roots)
        head_tree = ensure_tree(repo, args.head, trees_dir, roots)
    except (MissingRevisionError, OSError, ValueError) as error:
        print(f"Hard Eng project_compare: {error}", file=sys.stderr)
        return 1

    paths = [
        result_file(
            out, t.entry.key, base_tree.tree_hash, head_tree.tree_hash, t.project_head
        )
        for t in targets
    ]
    existing = [
        load_complete_result(p, base_tree, head_tree, t.project_head)
        for p, t in zip(paths, targets, strict=True)
    ]
    if any(item is None for item in existing):
        done_path.unlink(missing_ok=True)
    counts = dict.fromkeys(ROWS, 0)
    summary_rows: list[dict[str, str]] = []
    for target, res_path, cached in zip(targets, paths, existing, strict=True):
        if cached is None:
            record: dict[str, object] = dict(
                compare_project(
                    repo, target, base_tree, head_tree, trees_dir, timeout, roots
                )
            )
            write_json_atomic(res_path, record, roots)
        else:
            record = cached
        row_name = str(record["row"])
        counts[row_name] += 1
        summary_rows.append(
            {
                "tag": target.entry.tag,
                "project_head": target.project_head,
                "row": row_name,
                "result": str(res_path.relative_to(out)),
            }
        )
    write_json_atomic(
        done_path,
        {
            "base": base_tree.commit,
            "head": head_tree.commit,
            "base_tree": base_tree.tree_hash,
            "head_tree": head_tree.tree_hash,
            "projects": len(targets),
            "counts": counts,
            "rows": summary_rows,
        },
        roots,
    )
    for row_name in ROWS:
        print(f"{row_name}: {counts[row_name]}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
