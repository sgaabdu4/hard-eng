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
    "NO_PROXY",
    "no_proxy",
)
DEAD_PORT = "http://127.0.0.1:9"
SOURCE_MARKER = ".hooks/hard-eng-source.json"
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
GATE_RESULT = re.compile(r"^(PASS|FAIL) (\S+) \([^\n]*\) @ (\S+)$", re.MULTILINE)
GATE_ERROR = re.compile(
    r"^FAIL (\S+?): (?:[^\n]*|(?:[^\n]|\n(?!(?:PASS|FAIL|OUTPUT|CHECK) ))*?; elapsed[^\n]*) @ (\S+)$",
    re.MULTILINE,
)
GATE_DEBT_FAIL = re.compile(r"^FAIL (\S+) @ (\S+): ", re.MULTILINE)
REVISION_FIELD = re.compile(r'("revision"\s*:\s*)(?:"[^"]*"|null)')
GITCONFIG_BODY = (
    "[user]\n\tname = he\n\temail = he@localhost\n\tuseConfigOnly = true\n"
    "[commit]\n\tgpgsign = false\n"
    "[gc]\n\tauto = 0\n"
    "[maintenance]\n\tauto = false\n"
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

_MIRROR = os.environ.get("HE_COMPARE_MIRROR", "")


def _git(cwd: Path | None, env: dict[str, str], *args: str, check: bool = True, timeout: int = 120):
    return subprocess.run(["git", *args], cwd=cwd, env=env, capture_output=True, text=True, check=check, timeout=timeout)


def _populate_submodules(tree: Path, donor: Path, env: dict[str, str]) -> None:
    if not (tree / ".gitmodules").is_file():
        return
    declared = _git(tree, env, "config", "-f", ".gitmodules", "-z", "--get-regexp", r"^submodule\\..*\\.path$", check=False)
    if declared.returncode != 0:
        return
    _git(tree, env, "submodule", "init", check=False)
    for entry in filter(None, declared.stdout.split("\\0")):
        key, _, sub_path = entry.partition("\\n")
        name = key.removeprefix("submodule.").removesuffix(".path")
        donor_sub = donor / sub_path
        if not (donor_sub / ".git").exists():
            continue
        git_dir = _git(donor_sub, env, "rev-parse", "--absolute-git-dir", check=False)
        if git_dir.returncode != 0 or not git_dir.stdout.strip():
            continue
        _git(tree, env, "config", f"submodule.{name}.url", Path(git_dir.stdout.strip()).as_uri())
        _git(tree, env, "-c", "protocol.file.allow=always", "submodule", "update", "--quiet", "--init", "--depth=1", "--", sub_path)


def _make_fetch(module: object, mirror: Path):
    def fetch_sources(temporary: Path, revision: str, previous: str) -> tuple[Path, Path]:
        source, old = temporary / "source", temporary / "previous"
        env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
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
        if name != "update" or not _MIRROR:
            return None
        spec = importlib.machinery.PathFinder.find_spec(name, path)
        if spec is None or spec.loader is None:
            return spec
        original_exec, mirror = spec.loader.exec_module, Path(_MIRROR).resolve()

        def exec_module(module):
            original_exec(module)
            module.verified_revision = lambda revision: True
            module.REPOSITORY = mirror.as_uri()
            if hasattr(module, "fetch_sources") and (mirror / ".git").exists():
                module.fetch_sources = _make_fetch(module, mirror)

        spec.loader.exec_module = exec_module
        return spec


sys.meta_path.insert(0, _Patch())
"""


class MissingRevisionError(ValueError):
    """A required Hard Eng commit or skill submodule pin is absent locally."""


class ProjectEntry(NamedTuple):
    tag: str
    path: Path
    base_branch: str


class TreeRef(NamedTuple):
    commit: str
    tree_hash: str
    path: Path


class ProjectTarget(NamedTuple):
    entry: ProjectEntry
    project_head: str
    source_ref: str | None
    previous_rev: str | None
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
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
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


def run_scoped(
    cmd: list[str], cwd: Path, env: dict[str, str], timeout: int
) -> tuple[int, str]:
    """Run a child in its own process group so timeouts kill grandchildren too."""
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
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        proc.communicate()
        raise


def checkout_roots(source: Path) -> list[Path]:
    roots = [SOURCE.resolve(), source.resolve()]
    top = run_git(source, "rev-parse", "--show-toplevel")
    if top.returncode == 0 and top.stdout.strip():
        roots.append(Path(top.stdout.strip()).resolve())
    return list(dict.fromkeys(roots))


def require_outside_checkout(path: Path, label: str, roots: list[Path]) -> None:
    resolved = path.resolve()
    absolute = Path(os.path.abspath(path))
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
        stripped = raw.strip()
        if not stripped or stripped.startswith("#"):
            continue
        parts = raw.split("\t")
        if len(parts) != 2 or not parts[0].strip() or not parts[1].strip():
            raise ValueError(
                f"{list_path}:{line_no}: expected '<local path>\\t<base branch>'"
            )
        entries.append(
            ProjectEntry(
                f"p{len(entries) + 1}", Path(parts[0].strip()), parts[1].strip()
            )
        )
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
        git_output(
            temp_dir,
            "-c",
            "user.name=he",
            "-c",
            "user.email=he@localhost",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "gc.auto=0",
            "-c",
            "maintenance.auto=false",
            "commit",
            "-q",
            "-m",
            f"tree {tree_hash}",
            env=git_env,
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


def ensure_tree(source: Path, ref: str, trees_dir: Path) -> TreeRef:
    commit_sha, tree_hash = resolve_revision(source, ref)
    target = trees_dir / tree_hash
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


def sealed_env(
    scratch: Path, source: Path, *, with_site: bool, uv_env: Path | None = None
) -> dict[str, str]:
    env = clean_git_env()
    for name in STRIPPED_ENV:
        env.pop(name, None)
    for name in PROXIES:
        env[name] = DEAD_PORT
    env["PATH"] = f"{scratch / 'stubs'}{os.pathsep}{env.get('PATH', '')}"
    env["TMPDIR"] = str(scratch / "tmp")
    env["AGENT_BROWSER_SOCKET_DIR"] = str(scratch / "ab")
    env["GIT_CONFIG_GLOBAL"] = str(scratch / "gitconfig")
    env["PYTHONUNBUFFERED"] = "1"
    if with_site:
        env["PYTHONPATH"] = os.pathsep.join(
            [str(scratch / "site"), *filter(None, [env.get("PYTHONPATH")])]
        )
        env["HE_COMPARE_MIRROR"] = str(source.resolve())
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
    fallback_key = (
        "missing-"
        + hashlib.sha256(
            f"{entry.tag}:{entry.path}:{entry.base_branch}".encode()
        ).hexdigest()[:12]
    )
    if not entry.path.is_dir():
        return ProjectTarget(
            entry, fallback_key, None, None, f"{entry.tag}: project folder not found"
        )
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
            return ProjectTarget(entry, project_head, ref, rev, error)
    return ProjectTarget(
        entry,
        fallback_key,
        None,
        None,
        f"{entry.tag}: base branch {entry.base_branch} not found",
    )


def prepare_sealed_copy(
    target: ProjectTarget, scratch: Path, git_env: dict[str, str]
) -> Path:
    copy_dir = scratch / "copy"
    copy_dir.mkdir(parents=True, exist_ok=True)
    assert target.source_ref is not None
    git_output(copy_dir, "init", "-q", env=git_env)
    with (copy_dir / ".git/info/exclude").open("a", encoding="utf-8") as exclude:
        exclude.write("__pycache__/\n")
    git_output(
        copy_dir,
        "fetch",
        "-q",
        "--no-tags",
        str(target.entry.path),
        f"+{target.source_ref}:refs/heads/he-base",
        env=git_env,
    )
    git_output(
        copy_dir, "checkout", "-q", "-B", "hard-eng/update", "he-base", env=git_env
    )
    git_output(
        copy_dir,
        "update-ref",
        f"refs/remotes/origin/{target.entry.base_branch}",
        "he-base",
        env=git_env,
    )
    origin_head = run_git(
        target.entry.path, "symbolic-ref", "-q", "--short", "refs/remotes/origin/HEAD"
    )
    if origin_head.returncode == 0 and origin_head.stdout.strip():
        default = origin_head.stdout.strip().removeprefix("origin/")
        if default != target.entry.base_branch:
            run_git(
                copy_dir,
                "fetch",
                "-q",
                "--no-tags",
                str(target.entry.path),
                f"+refs/remotes/origin/{default}:refs/remotes/origin/{default}",
                env=git_env,
            )
        run_git(
            copy_dir,
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            f"refs/remotes/origin/{default}",
            env=git_env,
        )
    return copy_dir


def rewrite_source_revision(
    copy_dir: Path, base_commit: str, full_sha: str, git_env: dict[str, str]
) -> None:
    marker = copy_dir / SOURCE_MARKER
    if not marker.is_file():
        return
    original = marker.read_text()
    data = json.loads(original)
    if isinstance(data, dict) and data.get("revision") == full_sha:
        return
    updated, count = REVISION_FIELD.subn(rf'\g<1>"{full_sha}"', original, count=1)
    if count == 0 and isinstance(data, dict):
        data["revision"] = full_sha
        updated = json.dumps(data, indent=2) + "\n"
    marker.write_text(updated)
    git_output(copy_dir, "add", "--", SOURCE_MARKER, env=git_env)
    if not run_git(copy_dir, "diff", "--cached", "--quiet", env=git_env).returncode:
        return
    if git_output(copy_dir, "rev-parse", "HEAD", env=git_env) != base_commit:
        git_output(copy_dir, "commit", "-q", "--amend", "--no-edit", env=git_env)
    else:
        git_output(
            copy_dir,
            "commit",
            "-q",
            "-m",
            f"Update Hard Eng to {full_sha}",
            env=git_env,
        )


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
    for match in GATE_RESULT.finditer(text):
        gates[f"{match[2]}@{match[3]}"] = match[1]
    for match in GATE_ERROR.finditer(text):
        gates[f"{match[1]}@{match[2]}"] = "FAIL"
    for match in GATE_DEBT_FAIL.finditer(text):
        gates[f"{match[1]}@{match[2]}"] = "FAIL"
    said = sorted(
        {
            SHA.sub("SHA", TIME.sub("T", line.rstrip()))
            for line in text.splitlines()
            if line.startswith(SAID_PREFIXES)
        }
    )
    return gates, said


def failed_side(error: str) -> SideResult:
    return {"ok": False, "exit_code": None, "gates": {}, "said": [], "error": error}


def run_side(
    source: Path,
    target: ProjectTarget,
    side_name: str,
    side_tree: TreeRef,
    prev_tree: TreeRef,
    timeout: int,
) -> SideResult:
    scratch = Path(
        tempfile.mkdtemp(prefix=f"project-compare-{target.entry.tag}-{side_name}-")
    ).resolve()
    try:
        for folder in ("tmp", "ab", "site"):
            (scratch / folder).mkdir()
        (scratch / "gitconfig").write_text(GITCONFIG_BODY)
        write_stubs(scratch / "stubs")
        write_sitecustomize(scratch / "site")
        install_env = sealed_env(
            scratch, source, with_site=False, uv_env=scratch / "uv-venv"
        )
        copy_dir = prepare_sealed_copy(target, scratch, install_env)
        rc, out = run_scoped(
            [
                sys.executable,
                "-c",
                INSTALL_SCRIPT,
                str(copy_dir),
                str(side_tree.path),
                str(prev_tree.path),
                side_tree.commit,
            ],
            copy_dir,
            install_env,
            timeout,
        )
        if rc != 0:
            tail = out.strip().splitlines()[-3:]
            return failed_side(f"install exited {rc}: {' | '.join(tail)}")
        rewrite_source_revision(
            copy_dir, target.project_head, side_tree.commit, install_env
        )
        check_rc, check_out = run_scoped(
            [
                sys.executable,
                ".hooks/hard-eng.py",
                "check",
                "--base",
                target.project_head,
            ],
            copy_dir,
            sealed_env(scratch, source, with_site=True),
            timeout,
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
        return failed_side(f"side {side_name} timed out after {timeout}s")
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
    timeout: int,
) -> ProjectResult:
    if target.error or target.previous_rev is None:
        side_err = failed_side(target.error or "missing project metadata")
        sides = {"base": side_err, "head": side_err}
    else:
        try:
            prev_tree = ensure_tree(source, target.previous_rev, trees_dir)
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


def result_file(out: Path, base_tree: str, head_tree: str, project_head: str) -> Path:
    return out / "results" / f"{base_tree}-{head_tree}-{project_head}.json"


def load_complete_result(
    path: Path, base_tree: str, head_tree: str, project_head: str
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
        and data.get("base_tree") == base_tree
        and data.get("head_tree") == head_tree
        and data.get("project_head") == project_head
        and isinstance(data.get("sides"), dict)
    ):
        return data
    return None


def write_json_atomic(path: Path, payload: object) -> None:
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
    cmd.add_argument("--source", type=Path, default=SOURCE, help="Hard Eng repository")
    cmd.add_argument("--timeout", type=int, default=3600, help="Per-side timeout (s)")
    return cmd


def main(argv: list[str]) -> int:
    args = parser().parse_args(argv)
    for sig_name in ("SIGTERM", "SIGHUP", "SIGALRM"):
        signal.signal(getattr(signal, sig_name), handle_stop)
    source = args.source.resolve()
    try:
        if args.timeout <= 0:
            raise ValueError("--timeout must be positive")
        roots = checkout_roots(source)
        require_outside_checkout(args.projects, "--projects", roots)
        require_outside_checkout(args.out, "--out", roots)
        entries = load_projects(args.projects)
        out = args.out.resolve()
        trees_dir = out / "trees"
        base_tree = ensure_tree(source, args.base, trees_dir)
        head_tree = ensure_tree(source, args.head, trees_dir)
    except (MissingRevisionError, OSError, ValueError) as error:
        print(f"Hard Eng project_compare: {error}", file=sys.stderr)
        return 1

    targets = [resolve_project_target(entry) for entry in entries]
    done_path = out / "done.json"
    existing = [
        load_complete_result(
            result_file(out, base_tree.tree_hash, head_tree.tree_hash, t.project_head),
            base_tree.tree_hash,
            head_tree.tree_hash,
            t.project_head,
        )
        for t in targets
    ]
    if any(item is None for item in existing):
        done_path.unlink(missing_ok=True)

    counts = dict.fromkeys(ROWS, 0)
    summary_rows: list[dict[str, str]] = []
    for target, cached in zip(targets, existing, strict=True):
        res_path = result_file(
            out, base_tree.tree_hash, head_tree.tree_hash, target.project_head
        )
        if cached is None:
            record: dict[str, object] = dict(
                compare_project(
                    source, target, base_tree, head_tree, trees_dir, args.timeout
                )
            )
            write_json_atomic(res_path, record)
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
    )
    for row_name in ROWS:
        print(f"{row_name}: {counts[row_name]}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
