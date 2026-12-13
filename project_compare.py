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
from contextlib import suppress
from pathlib import Path
from typing import NamedTuple, TypedDict
from urllib.parse import urlparse

SOURCE = Path(__file__).resolve().parent
DEFAULT_TIMEOUT = 3600.0
ROWS = ("not run", "new failure", "new pass", "text only", "same")
STUBS = ("gh", "codex", "claude", "agy", "glab")


def _parts(text: str, sep: str | None = None) -> tuple[str, ...]:
    return tuple(text.split(sep))


PROXIES = _parts("HTTPS_PROXY HTTP_PROXY ALL_PROXY https_proxy http_proxy all_proxy")
STRIPPED_GIT_VARS = frozenset(
    _parts(
        "GIT_DIR GIT_WORK_TREE GIT_COMMON_DIR GIT_INDEX_FILE GIT_OBJECT_DIRECTORY "
        "GIT_ALTERNATE_OBJECT_DIRECTORIES GIT_PREFIX GIT_SUPER_PREFIX GIT_SHALLOW_FILE "
        "GIT_NAMESPACE GIT_TEMPLATE_DIR GIT_CONFIG_SYSTEM GIT_CONFIG_PARAMETERS "
        "GIT_CONFIG_COUNT"
    )
)
STRIPPED_GIT_PREFIXES = ("GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_")
STRIPPED_ENV = _parts(
    "GH_TOKEN GITHUB_TOKEN GITHUB_ACTIONS GITHUB_EVENT_NAME GITHUB_EVENT_PATH "
    "GITLAB_CI GITLAB_TOKEN GL_TOKEN CI_JOB_TOKEN HARD_ENG_GATE_STORE "
    "UV_PROJECT_ENVIRONMENT VIRTUAL_ENV POETRY_ACTIVE NO_PROXY no_proxy"
)
DEAD_PORT = "http://127.0.0.1:9"
SOURCE_MARKER = ".hooks/hard-eng-source.json"
DEBT_FILE = "hard-eng.debt.json"
GITLINK_MODE = "160000"
SKIP_LEGACY_ITEMS = frozenset({"checkout", "lock", "use.lock", "install.lock"})
SAID_PREFIXES = _parts(
    "Hard Eng|Plan:|Size:|Checking|No package|Scaffold-only update:", "|"
)
PROVISION_FAILURE_MARKS = _parts(
    "hard eng installs its tools with bun|tools are not installed yet|"
    "tool versions could not be resolved|native tool setup did not return|"
    "bun did not return a usable|could not be run|is not in uv's cache|"
    "error: failed to fetch|failed to download",
    "|",
)
PROVISION_STARTERS = _parts(
    "Prepare native tools:|Prepare latest native tools:|Install missing native tools:",
    "|",
)
PROVISION_ERRORS = _parts(
    "returned non-zero exit status|127.0.0.1:9|connection refused", "|"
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
SCP_HOST = re.compile(r"^[^@\s/:]+@([^:\s/]+):.+$")
GITCONFIG_BODY = (
    "[user]\n\tname = he\n\temail = he@localhost\n\tuseConfigOnly = true\n"
    "[commit]\n\tgpgsign = false\n[gc]\n\tauto = 0\n"
    "[maintenance]\n\tauto = false\n[init]\n\ttemplateDir =\n"
)
TREE_GIT_OPTS = [
    arg
    for kv in _parts(
        "user.name=he user.email=he@localhost commit.gpgsign=false "
        "core.hooksPath=/dev/null init.templateDir= gc.auto=0 maintenance.auto=false"
    )
    for arg in ("-c", kv)
]
INSTALL_SCRIPT = (
    "import sys\nfrom pathlib import Path\n"
    "copy, target, previous = map(Path, sys.argv[1:4])\n"
    "sys.path.insert(0, str(target / '.hooks'))\n"
    "import update\n"
    "print(update.install_revision(copy, target, previous, sys.argv[4]))\n"
)
SITECUSTOMIZE_SCRIPT = """import importlib.abc, importlib.machinery, os, subprocess, sys
from pathlib import Path
_MIRROR, _FORGE = os.environ.get("HE_COMPARE_MIRROR", ""), os.environ.get("HE_COMPARE_FORGE", "")
_STRIP_GIT = set("GIT_DIR GIT_WORK_TREE GIT_COMMON_DIR GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES GIT_PREFIX GIT_SUPER_PREFIX GIT_SHALLOW_FILE GIT_NAMESPACE GIT_TEMPLATE_DIR GIT_CONFIG_SYSTEM GIT_CONFIG_PARAMETERS GIT_CONFIG_COUNT".split())
def _git(cwd, env, *args, check=True, timeout=120):
    return subprocess.run(["git", *args], cwd=cwd, env=env, capture_output=True, text=True, check=check, timeout=timeout)
def _populate_submodules(tree, donor, env):
    if not (tree / ".gitmodules").is_file(): return
    listed = _git(tree, env, "config", "-f", ".gitmodules", "-z", "--get-regexp", r"^submodule\\..*\\.path$", check=False)
    if listed.returncode != 0: return
    _git(tree, env, "submodule", "init", check=False)
    for entry in filter(None, listed.stdout.split("\\0")):
        key, _, sub_path = entry.partition("\\n")
        if not (donor / sub_path / ".git").exists(): continue
        gd = _git(donor / sub_path, env, "rev-parse", "--absolute-git-dir", check=False)
        if gd.returncode != 0 or not gd.stdout.strip(): continue
        name = key.removeprefix("submodule.").removesuffix(".path")
        _git(tree, env, "config", f"submodule.{name}.url", Path(gd.stdout.strip()).as_uri())
        _git(tree, env, "-c", "protocol.file.allow=always", "submodule", "update", "--quiet", "--init", "--depth=1", "--", sub_path)
def _make_fetch(module, mirror):
    def fetch_sources(temporary, revision, previous):
        source, old = temporary / "source", temporary / "previous"
        env = {k: v for k, v in os.environ.items() if k not in _STRIP_GIT and not k.startswith(("GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_"))}
        env["GIT_CONFIG_NOSYSTEM"] = "1"
        _git(None, env, "-c", "init.templateDir=", "clone", "--quiet", "--shared", "--no-checkout", str(mirror), str(source))
        _git(source, env, "checkout", "--quiet", "--detach", revision, timeout=60)
        if callable(ordered := getattr(module, "ordered", None)): ordered(source, revision, previous)
        _git(source, env, "worktree", "add", "--quiet", "--detach", str(old), previous, timeout=60)
        for t in (source, old): _populate_submodules(t, mirror, env)
        return source, old
    return fetch_sources
class _Patch(importlib.abc.MetaPathFinder):
    def find_spec(self, name, path, target=None):
        if name not in ("update", "forge", "tool_setup"): return None
        spec = importlib.machinery.PathFinder.find_spec(name, path)
        if spec is None or spec.loader is None: return spec
        orig = spec.loader.exec_module
        def exec_module(module):
            orig(module)
            if name == "update" and _MIRROR:
                mirror = Path(_MIRROR).resolve()
                module.verified_revision = lambda revision: True
                module.REPOSITORY = mirror.as_uri()
                if hasattr(module, "fetch_sources") and (mirror / ".git").exists():
                    module.fetch_sources = _make_fetch(module, mirror)
            elif name == "forge" and _FORGE and hasattr(module, "detect_forge"):
                cfg = getattr(module, "configured_forge", lambda _root: None)
                module.detect_forge = lambda root: cfg(root) or _FORGE
            elif name == "tool_setup" and hasattr(module, "provision_latest") and hasattr(module, "use_installed_tools"):
                prev = module.provision_latest
                module.provision_latest = lambda b, s, e, t: None if module.use_installed_tools(b, s, e, t) else prev(b, s, e, t)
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
    forge: str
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
        "base": str,
        "head": str,
        "base_tree": str,
        "head_tree": str,
        "project_head": str,
        "previous": str | None,
        "forge": str,
        "row": str,
        "sides": dict[str, SideResult],
    },
)


def short_hash(value: str, length: int = 16) -> str:
    return hashlib.sha256(value.encode()).hexdigest()[:length]


def clean_git_env(extra: dict[str, str] | None = None) -> dict[str, str]:
    base = {
        k: v
        for k, v in os.environ.items()
        if k not in STRIPPED_GIT_VARS
        and not k.startswith(STRIPPED_GIT_PREFIXES)
        and k not in {"NO_PROXY", "no_proxy"}
    }
    return {
        **base,
        **dict.fromkeys(PROXIES, DEAD_PORT),
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_TERMINAL_PROMPT": "0",
        "GIT_SSH_COMMAND": "false",
        "GIT_ALLOW_PROTOCOL": "file",
        **(extra or {}),
    }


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
        msg = done.stderr.strip() or done.stdout.strip()
        raise ValueError(f"git {args[0]} failed in {cwd.name}: {msg}")
    return done.stdout.strip()


def stop_process_group(proc: subprocess.Popen[str]) -> None:
    try:
        os.killpg(proc.pid, signal.SIGTERM)
    except ProcessLookupError:
        return
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        with suppress(ProcessLookupError):
            os.killpg(proc.pid, signal.SIGKILL)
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
        resolved, branch = (
            Path(parts[0].strip()).expanduser().resolve(),
            parts[1].strip(),
        )
        entries.append(
            ProjectEntry(
                f"p{line_no}", short_hash(f"{resolved}\t{branch}", 12), resolved, branch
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
    sha = found.stdout.strip()
    tree = git_output(source, "rev-parse", "--verify", "--quiet", f"{sha}^{{tree}}")
    return sha, tree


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
    err_bytes = proc.stderr.read() if proc.stderr is not None else b""
    if proc.wait() != 0:
        err = err_bytes.decode(errors="replace").strip()
        raise MissingRevisionError(
            f"git archive failed for {rev} in {repo.name}: {err}"
        )


def unpack_submodules(source: Path, commit_sha: str, dest: Path) -> None:
    for line in git_output(source, "ls-tree", "-r", commit_sha).splitlines():
        meta, _, sub_path = line.partition("\t")
        mode, _, pin = meta.split(" ")
        if mode != GITLINK_MODE:
            continue
        sub_repo = source / sub_path
        verify = (
            run_git(sub_repo, "rev-parse", "--verify", "--quiet", f"{pin}^{{commit}}")
            if (sub_repo / ".git").exists()
            else None
        )
        if verify is None or verify.returncode != 0:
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
        env = clean_git_env({"GIT_CONFIG_GLOBAL": "/dev/null"})
        git_output(temp_dir, "-c", "init.templateDir=", "init", "-q", env=env)
        git_output(temp_dir, "add", "-A", env=env)
        git_output(
            temp_dir, *TREE_GIT_OPTS, "commit", "-q", "-m", f"tree {tree_hash}", env=env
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
    source: Path,
    ref: str,
    trees_dir: Path,
    roots: list[Path],
    resolved: tuple[str, str] | None = None,
) -> TreeRef:
    sha, tree = resolve_revision(source, ref) if resolved is None else resolved
    target = trees_dir / tree
    require_outside_checkout(trees_dir, "--out trees", roots)
    require_outside_checkout(target, "cached tree", roots)
    path = (
        target
        if (target / ".git").exists()
        else build_tree(source, sha, tree, trees_dir)
    )
    return TreeRef(sha, tree, path)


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


def link_children(src_dir: Path, dst_dir: Path, skip: frozenset[str]) -> None:
    dst_dir.mkdir(parents=True, exist_ok=True)
    for item in src_dir.iterdir():
        dest = dst_dir / item.name
        if item.name not in skip and not dest.exists():
            dest.symlink_to(item, target_is_directory=item.is_dir())


def link_host_caches(side_tmp: Path, donor: Path, copy_dir: Path) -> None:
    tmp_root = Path(os.environ.get("TMPDIR") or tempfile.gettempdir())
    host_packs = tmp_root / "hard-eng-packs"
    if host_packs.is_dir() and not (side_tmp / "hard-eng-packs").exists():
        (side_tmp / "hard-eng-packs").symlink_to(host_packs, target_is_directory=True)
    hidden = any(p.startswith(".") for p in tmp_root.resolve().parts)
    host_tools = (
        Path(os.environ.get("RUNNER_TEMP") or (Path("/tmp") if hidden else tmp_root))
        / "hard-eng-tools"
    )
    if not host_tools.is_dir():
        return
    side_tools = side_tmp / "hard-eng-tools"
    link_children(host_tools, side_tools, frozenset({"checkouts"}))
    alias_dirs = [side_tools]
    legacy = host_tools / "checkouts" / short_hash(str(donor.resolve()))
    legacy = legacy if legacy.is_dir() else host_tools / "shared"
    if legacy.is_dir():
        copy_store = side_tools / "checkouts" / short_hash(str(copy_dir.resolve()))
        link_children(legacy, copy_store, SKIP_LEGACY_ITEMS)
        (copy_store / "checkout").write_text(str(copy_dir.resolve()))
        alias_dirs.append(copy_store)
    pinned = host_tools / "shared/pinned-mise-launcher"
    pinned = pinned if pinned.is_dir() else host_tools / "pinned-mise-launcher"
    if pinned.is_dir():
        for folder in alias_dirs:
            if not (folder / "mise-launcher").exists():
                (folder / "mise-launcher").symlink_to(pinned, target_is_directory=True)


def sealed_env(
    scratch: Path, source: Path, *, forge: str = "", uv_env: Path | None = None
) -> dict[str, str]:
    env = {k: v for k, v in clean_git_env().items() if k not in STRIPPED_ENV}
    env.pop("HE_COMPARE_FORGE", None)
    site = [str(scratch / "site"), *filter(None, [env.get("PYTHONPATH")])]
    extra = {
        "PATH": f"{scratch / 'stubs'}{os.pathsep}{env.get('PATH', '')}",
        "TMPDIR": str(scratch / "tmp"),
        "AGENT_BROWSER_SOCKET_DIR": str(scratch / "ab"),
        "GIT_CONFIG_GLOBAL": str(scratch / "gitconfig"),
        "PYTHONUNBUFFERED": "1",
        "PYTHONPATH": os.pathsep.join(site),
        "HE_COMPARE_MIRROR": str(source.resolve()),
    }
    if "RUNNER_TEMP" in env:
        extra["RUNNER_TEMP"] = str(scratch / "tmp")
    if forge:
        extra["HE_COMPARE_FORGE"] = forge
    if uv_env is not None:
        extra["UV_PROJECT_ENVIRONMENT"] = str(uv_env)
    return {**env, **extra}


def detect_donor_forge(repo: Path, project_head: str) -> str:
    origin = run_git(repo, "config", "--get", "remote.origin.url")
    raw = origin.stdout.strip() if origin.returncode == 0 else ""
    if not raw:
        return ""
    scp = SCP_HOST.fullmatch(raw)
    host = scp[1].lower() if scp else (urlparse(raw).hostname or "").lower()
    if not host:
        return ""
    if (
        host == "github.com"
        or host.endswith(".github.com")
        or host.startswith(("github.", "github-"))
    ):
        return "github"
    if host == "gitlab.com" or host.startswith("gitlab.") or ".gitlab." in host:
        return "gitlab"
    gl = (
        run_git(repo, "cat-file", "-e", f"{project_head}:.gitlab-ci.yml").returncode
        == 0
    )
    wf = run_git(
        repo, "ls-tree", "--name-only", project_head, ".github/workflows"
    ).stdout
    return "gitlab" if gl and not wf.strip() else "github"


def read_installed_revision(entry: ProjectEntry, head: str) -> tuple[str | None, str]:
    marker = run_git(entry.path, "show", f"{head}:{SOURCE_MARKER}")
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
    for prefix in ("refs/remotes/origin", "refs/heads"):
        ref = f"{prefix}/{entry.base_branch}^{{commit}}"
        found = run_git(entry.path, "rev-parse", "--verify", "--quiet", ref)
        if found.returncode == 0 and (head := found.stdout.strip()):
            rev, err = read_installed_revision(entry, head)
            forge = detect_donor_forge(entry.path, head)
            return ProjectTarget(entry, head, rev, forge, err)
    raise ValueError(
        f"{entry.tag}: base branch {entry.base_branch} not found in {entry.path}"
    )


def donor_submodule_dir(
    donor: Path | None,
    donor_git_dir: Path | None,
    name: str,
    sub_path: str,
    env: dict[str, str],
) -> Path | None:
    if donor is not None and (donor / sub_path / ".git").exists():
        found = run_git(donor / sub_path, "rev-parse", "--absolute-git-dir", env=env)
        if found.returncode == 0 and found.stdout.strip():
            return Path(found.stdout.strip())
    base_git = donor_git_dir
    if base_git is None and donor is not None and donor.is_dir():
        common = run_git(
            donor, "rev-parse", "--path-format=absolute", "--git-common-dir", env=env
        )
        if common.returncode == 0 and common.stdout.strip():
            base_git = Path(common.stdout.strip())
    if base_git is not None and (base_git / "modules" / name / "HEAD").is_file():
        return base_git / "modules" / name
    return None


def checkout_local_submodule(
    tree: Path, name: str, sub_path: str, git_dir: Path, env: dict[str, str]
) -> Path | None:
    pin = run_git(tree, "rev-parse", "--verify", "--quiet", f"HEAD:{sub_path}", env=env)
    if pin.returncode != 0 or not (sha := pin.stdout.strip()):
        return None
    sub = tree / sub_path
    sub.mkdir(parents=True, exist_ok=True)
    git_output(sub, "init", "-q", env=env)
    objs = git_dir / "objects"
    donor_alt = objs / "info/alternates"
    alts = [str(objs)]
    if donor_alt.is_file():
        alts += [
            str((objs / x).resolve())
            for r in donor_alt.read_text().splitlines()
            if (x := r.strip())
        ]
    alt = sub / ".git/objects/info/alternates"
    alt.parent.mkdir(parents=True, exist_ok=True)
    alt.write_text("\n".join(alts) + "\n")
    if (git_dir / "shallow").is_file():
        shutil.copy2(git_dir / "shallow", sub / ".git/shallow")
    git_output(sub, "checkout", "-q", "--detach", sha, env=env)
    git_output(sub, "repack", "-a", "-d", "-q", env=env)
    alt.unlink(missing_ok=True)
    git_output(tree, "config", "--bool", f"submodule.{name}.active", "true", env=env)
    return sub


def populate_local_submodules(
    tree: Path,
    donor: Path | None,
    env: dict[str, str],
    donor_git_dir: Path | None = None,
) -> None:
    if not (tree / ".gitmodules").is_file():
        return
    pat = r"^submodule\..*\.path$"
    listed = run_git(
        tree, "config", "-f", ".gitmodules", "-z", "--get-regexp", pat, env=env
    )
    if listed.returncode != 0:
        return
    for item in filter(None, listed.stdout.split("\0")):
        key, _, sub_path = item.partition("\n")
        name = key.removeprefix("submodule.").removesuffix(".path")
        git_dir = donor_submodule_dir(donor, donor_git_dir, name, sub_path, env)
        if git_dir is None:
            continue
        sub_tree = checkout_local_submodule(tree, name, sub_path, git_dir, env)
        if sub_tree is not None and (sub_tree / ".gitmodules").is_file():
            child_donor = donor / sub_path if donor is not None else None
            populate_local_submodules(sub_tree, child_donor, env, git_dir)


def prepare_sealed_copy(
    target: ProjectTarget, scratch: Path, env: dict[str, str]
) -> Path:
    copy_dir = scratch / "copy"
    copy_dir.mkdir(parents=True, exist_ok=True)

    def go(*args: str) -> str:
        return git_output(copy_dir, *args, env=env)

    go("init", "-q")
    info_dir = copy_dir / ".git/info"
    info_dir.mkdir(parents=True, exist_ok=True)
    with (info_dir / "exclude").open("a", encoding="utf-8") as exclude:
        exclude.write("__pycache__/\n")
    donor, base = str(target.entry.path), target.entry.base_branch
    go("fetch", "-q", "--no-tags", donor, target.project_head)
    go("branch", "-f", "he-base", "FETCH_HEAD")
    go("checkout", "-q", "-B", "hard-eng/update", "he-base")
    go("update-ref", f"refs/remotes/origin/{base}", "he-base")
    origin_head = run_git(
        target.entry.path, "symbolic-ref", "-q", "--short", "refs/remotes/origin/HEAD"
    )
    default = base
    if origin_head.returncode == 0 and (raw := origin_head.stdout.strip()):
        cand = raw.removeprefix("origin/")
        spec = f"+refs/remotes/origin/{cand}:refs/remotes/origin/{cand}"
        if (
            cand == base
            or not run_git(
                copy_dir, "fetch", "-q", "--no-tags", donor, spec, env=env
            ).returncode
        ):
            default = cand
    go("symbolic-ref", "refs/remotes/origin/HEAD", f"refs/remotes/origin/{default}")
    populate_local_submodules(copy_dir, target.entry.path, env)
    return copy_dir


def restore_base_file(copy_dir: Path, base: str, rel: str, env: dict[str, str]) -> None:
    target = copy_dir / rel
    if run_git(copy_dir, "cat-file", "-e", f"{base}:{rel}", env=env).returncode == 0:
        git_output(copy_dir, "checkout", base, "--", rel, env=env)
    elif target.exists():
        target.unlink()
        run_git(copy_dir, "rm", "-q", "-f", "--ignore-unmatch", "--", rel, env=env)


def rewrite_source_revision(
    copy_dir: Path, base: str, full_sha: str, prev: str | None, env: dict[str, str]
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
            git_output(copy_dir, "add", "--", SOURCE_MARKER, env=env)
    if prev == full_sha:
        restore_base_file(copy_dir, base, DEBT_FILE, env)
    if not run_git(copy_dir, "diff", "--cached", "--quiet", env=env).returncode:
        return
    if git_output(copy_dir, "rev-parse", "HEAD", env=env) != base:
        if not run_git(
            copy_dir, "diff", "--cached", "--quiet", base, env=env
        ).returncode:
            git_output(copy_dir, "reset", "-q", "--hard", base, env=env)
            return
        git_output(copy_dir, "commit", "-q", "--amend", "--no-edit", env=env)
    else:
        msg = f"Update Hard Eng to {full_sha}"
        git_output(copy_dir, "commit", "-q", "-m", msg, env=env)


def parse_check_output(
    raw: str, copy_dir: Path, scratch: Path
) -> tuple[dict[str, str], list[str]]:
    text = ANSI.sub("", raw)
    for folder, token in ((copy_dir, "COPY"), (scratch, "SEAL")):
        text = text.replace(str(folder.resolve()), token).replace(str(folder), token)
    gates: dict[str, str] = {}
    notes: set[str] = set()
    for match in GATE_RESULT.finditer(text):
        gates[f"{match[2]}@{match[3]}"] = match[1]
    for match in GATE_ERROR.finditer(text):
        gates[f"{match[1]}@{match[2]}"] = "FAIL"
        notes.add(SHA.sub("SHA", TIME.sub("T", match[0].rstrip())))
    for pattern, status in ((GATE_DEBT_PASS, "PASS"), (GATE_DEBT_FAIL, "FAIL")):
        for match in pattern.finditer(text):
            gates[f"{match[1]}@{match[2]}"] = status
    for line in text.splitlines():
        if (
            line.startswith(SAID_PREFIXES)
            or GATE_DEBT_FAIL.match(line)
            or GATE_DEBT_PASS.match(line)
        ):
            notes.add(SHA.sub("SHA", TIME.sub("T", line.rstrip())))
    return gates, sorted(notes)


def failed_side(error: str) -> SideResult:
    return {"ok": False, "exit_code": None, "gates": {}, "said": [], "error": error}


def provisioning_failed(check_rc: int, gates: dict[str, str], raw: str) -> bool:
    if check_rc == 0 or gates:
        return False
    lower = raw.lower()
    if any(mark in lower for mark in PROVISION_FAILURE_MARKS):
        return True
    return any(s in raw for s in PROVISION_STARTERS) and any(
        e in lower for e in PROVISION_ERRORS
    )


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
        for folder in ("tmp", "ab", "site", "stubs"):
            (scratch / folder).mkdir()
        (scratch / "gitconfig").write_text(GITCONFIG_BODY)
        for name in STUBS:
            stub = scratch / "stubs" / name
            stub.write_text(
                f'#!/bin/sh\necho "{name}: stub in a sealed copy" >&2\nexit 1\n'
            )
            stub.chmod(0o755)
        write_sitecustomize(scratch / "site")
        py = sys.executable
        env = sealed_env(
            scratch, source, forge=target.forge, uv_env=scratch / "uv-venv"
        )
        copy_dir = prepare_sealed_copy(target, scratch, env)
        link_host_caches(scratch / "tmp", target.entry.path, copy_dir)
        paths = [
            *map(str, (copy_dir, side_tree.path, prev_tree.path)),
            side_tree.commit,
        ]
        rc, out = run_scoped(
            [py, "-c", INSTALL_SCRIPT, *paths],
            copy_dir,
            env,
            deadline - time.monotonic(),
        )
        if rc != 0:
            tail = " | ".join(out.strip().splitlines()[-3:])
            return failed_side(f"install exited {rc}: {tail}")
        rewrite_source_revision(
            copy_dir, target.project_head, side_tree.commit, target.previous_rev, env
        )
        chk_env = sealed_env(scratch, source, forge=target.forge)
        chk = [py, ".hooks/hard-eng.py", "check", "--base", target.project_head]
        chk_rc, chk_out = run_scoped(
            chk, copy_dir, chk_env, deadline - time.monotonic()
        )
        gates, said = parse_check_output(chk_out, copy_dir, scratch)
        if provisioning_failed(chk_rc, gates, chk_out):
            tail = " | ".join(chk_out.strip().splitlines()[-3:])
            return failed_side(f"tool provisioning failed: {tail}")
        return SideResult(ok=True, exit_code=chk_rc, gates=gates, said=said, error="")
    except subprocess.TimeoutExpired:
        return failed_side(f"side {side_name} timed out after {timeout:g}s")
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        return failed_side(str(error))
    finally:
        remove_tree(scratch)


def classify_sides(base_side: SideResult, head_side: SideResult) -> str:
    if not base_side["ok"] or not head_side["ok"]:
        return "not run"
    bg, hg = base_side["gates"], head_side["gates"]
    keys = set(bg) | set(hg)
    if (base_side["exit_code"] == 0 and head_side["exit_code"] != 0) or any(
        hg.get(k) == "FAIL" and bg.get(k) != "FAIL" for k in keys
    ):
        return "new failure"
    if (base_side["exit_code"] != 0 and head_side["exit_code"] == 0) or any(
        bg.get(k) == "FAIL" and hg.get(k) != "FAIL" for k in keys
    ):
        return "new pass"
    return "text only" if set(base_side["said"]) != set(head_side["said"]) else "same"


def compare_project(
    source: Path,
    target: ProjectTarget,
    base_tree: TreeRef,
    head_tree: TreeRef,
    trees_dir: Path,
    timeout: float,
    roots: list[Path],
) -> ProjectResult:
    try:
        if target.error or target.previous_rev is None:
            raise ValueError(target.error or "missing project metadata")
        prev_tree = ensure_tree(source, target.previous_rev, trees_dir, roots)
    except (MissingRevisionError, OSError, ValueError) as error:
        err = failed_side(str(error))
        sides = {"base": err, "head": err}
    else:
        sides = {
            "base": run_side(source, target, "base", base_tree, prev_tree, timeout),
            "head": run_side(source, target, "head", head_tree, prev_tree, timeout),
        }
    return ProjectResult(
        complete=True,
        base=base_tree.commit,
        head=head_tree.commit,
        base_tree=base_tree.tree_hash,
        head_tree=head_tree.tree_hash,
        project_head=target.project_head,
        previous=target.previous_rev,
        forge=target.forge,
        row=classify_sides(sides["base"], sides["head"]),
        sides=sides,
    )


def load_complete_result(
    path: Path, base_tree: TreeRef, head_tree: TreeRef, target: ProjectTarget
) -> dict[str, object] | None:
    try:
        data = json.loads(path.read_text()) if path.is_file() else None
    except (OSError, ValueError):
        return None
    checks = (
        ("complete", True),
        ("base", base_tree.commit),
        ("head", head_tree.commit),
        ("base_tree", base_tree.tree_hash),
        ("head_tree", head_tree.tree_hash),
        ("project_head", target.project_head),
        ("forge", target.forge),
    )
    ok = (
        isinstance(data, dict)
        and data.get("row") in ROWS
        and isinstance(data.get("sides"), dict)
        and all(data.get(k) == v for k, v in checks)
    )
    return data if ok else None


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


def parser() -> argparse.ArgumentParser:
    cmd = argparse.ArgumentParser(
        prog="project_compare.py",
        description="Compare two Hard Eng revisions across sealed project copies.",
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
        signal.signal(getattr(signal, sig_name), lambda n, _f: sys.exit(128 + n))
    repo = source.resolve()
    try:
        if timeout <= 0:
            raise ValueError("timeout must be positive")
        roots = checkout_roots(repo)
        out = args.out.resolve()
        trees_dir, done_path = out / "trees", out / "done.json"
        require_outside_checkout(args.projects, "--projects", roots)
        require_outside_checkout(args.out, "--out", roots)
        for sub in ("trees", "results", "done.json"):
            require_outside_checkout(out / sub, f"--out {sub}", roots)
        base_pair = resolve_revision(repo, args.base)
        head_pair = resolve_revision(repo, args.head)
        targets = [resolve_project_target(e) for e in load_projects(args.projects)]
        base_tree = ensure_tree(repo, args.base, trees_dir, roots, resolved=base_pair)
        head_tree = ensure_tree(repo, args.head, trees_dir, roots, resolved=head_pair)
    except (MissingRevisionError, OSError, ValueError) as error:
        print(f"Hard Eng project_compare: {error}", file=sys.stderr)
        return 1

    bh, hh = base_tree.tree_hash, head_tree.tree_hash
    res_dir = out / "results"
    items = [
        (t, p, load_complete_result(p, base_tree, head_tree, t))
        for t in targets
        for p in (res_dir / t.entry.key / f"{bh}-{hh}-{t.project_head}.json",)
    ]
    if any(cached is None for _, _, cached in items):
        done_path.unlink(missing_ok=True)
    counts = dict.fromkeys(ROWS, 0)
    rows: list[dict[str, str]] = []
    for target, res_path, cached in items:
        record: dict[str, object] = cached or dict(
            compare_project(
                repo, target, base_tree, head_tree, trees_dir, timeout, roots
            )
        )
        if cached is None:
            write_json_atomic(res_path, record, roots)
        row = str(record["row"])
        counts[row] += 1
        rows.append(
            {
                "tag": target.entry.tag,
                "project_head": target.project_head,
                "row": row,
                "result": str(res_path.relative_to(out)),
            }
        )
    write_json_atomic(
        done_path,
        {
            "base": base_tree.commit,
            "head": head_tree.commit,
            "base_tree": bh,
            "head_tree": hh,
            "projects": len(targets),
            "counts": counts,
            "rows": rows,
        },
        roots,
    )
    for row in ROWS:
        print(f"{row}: {counts[row]}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
