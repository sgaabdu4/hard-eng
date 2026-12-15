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

SOURCE = Path(__file__).resolve().parent
sys.path[:0] = [str(SOURCE / ".hooks")]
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
    "HARD_ENG_TOOLS_DIR HARD_ENG_NATIVE_DATA_DIR RUNNER_TEMP "
    "MISE_DATA_DIR MISE_CACHE_DIR MISE_STATE_DIR BUN_INSTALL_CACHE_DIR UV_CACHE_DIR "
    "UV_PROJECT_ENVIRONMENT VIRTUAL_ENV POETRY_ACTIVE NO_PROXY no_proxy "
    "HE_COMPARE_FORGE_HOST HE_COMPARE_SCANNER_UV_CACHE HE_COMPARE_SDK_UV"
)
DEAD_PORT = "http://127.0.0.1:9"
SOURCE_MARKER = ".hooks/hard-eng-source.json"
DEBT_FILE = "hard-eng.debt.json"
GITLINK_MODE = "160000"
PROVISION_ERROR_PREFIX = "tool provisioning failed:"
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
GITCONFIG_BODY = "[user]\n\tname = he\n\temail = he@localhost\n\tuseConfigOnly = true\n[commit]\n\tgpgsign = false\n[gc]\n\tauto = 0\n[maintenance]\n\tauto = false\n[init]\n\ttemplateDir =\n"
_TREE_CFG = _parts(
    "user.name=he user.email=he@localhost commit.gpgsign=false core.hooksPath=/dev/null init.templateDir= gc.auto=0 maintenance.auto=false"
)
TREE_GIT_OPTS = [a for kv in _TREE_CFG for a in ("-c", kv)]
INSTALL_SCRIPT = "import sys\nfrom pathlib import Path\ncopy, target, previous = map(Path, sys.argv[1:4])\nsys.path.insert(0, str(target / '.hooks')); import update\nprint(update.install_revision(copy, target, previous, sys.argv[4]))\n"
SITECUSTOMIZE_SCRIPT = """import importlib.abc, importlib.machinery, os, subprocess, sys
from pathlib import Path
_MIRROR, _HOST = os.environ.get("HE_COMPARE_MIRROR", ""), os.environ.get("HE_COMPARE_FORGE_HOST", "")
_SC_UV, _SDK_UV = os.environ.get("HE_COMPARE_SCANNER_UV_CACHE", ""), os.environ.get("HE_COMPARE_SDK_UV") == "1"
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
        _git(tree, env, "config", f"submodule.{key.removeprefix('submodule.').removesuffix('.path')}.url", Path(gd.stdout.strip()).as_uri())
        _git(tree, env, "-c", "protocol.file.allow=always", "submodule", "update", "--quiet", "--init", "--depth=1", "--", sub_path)
def _make_fetch(module, mirror):
    def fetch_sources(temporary, revision, previous):
        source, old = temporary / "source", temporary / "previous"
        env = {k: v for k, v in os.environ.items() if k not in _STRIP_GIT and not k.startswith(("GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_"))} | {"GIT_CONFIG_NOSYSTEM": "1"}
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
                module.verified_revision, module.REPOSITORY = (lambda revision: True), mirror.as_uri()
                if hasattr(module, "fetch_sources") and (mirror / ".git").exists(): module.fetch_sources = _make_fetch(module, mirror)
            elif name == "forge" and _HOST and hasattr(module, "remote_origin_url"):
                module.remote_origin_url = lambda root, *, o=module.remote_origin_url: o(root) or f"https://{_HOST}/a/b.git"
            elif name == "tool_setup":
                if _SDK_UV and hasattr(module, "_uv_from_mise"): module._uv_from_mise = lambda: True
                if hasattr(module, "provision_latest") and hasattr(module, "use_installed_tools"):
                    module.provision_latest = lambda b, s, e, t, *, p=module.provision_latest: None if module.use_installed_tools(b, s, e, t) else p(b, s, e, t)
                if _SC_UV:
                    if hasattr(module, "scanner_uv_env"):
                        module.scanner_uv_env = lambda base=None, *, o=module.scanner_uv_env: {**o(base), "UV_CACHE_DIR": _SC_UV, "UV_OFFLINE": "1"}
                    elif hasattr(module, "managed_command"):
                        orig_mc = module.managed_command
                        def _mc(command, directory=None):
                            cmd = orig_mc(command, directory)
                            if cmd[:1] != ["uvx"]: return cmd
                            ins = ([] if "--offline" in cmd[1:] else ["--offline"]) + ([] if any(a == "--cache-dir" or a.startswith("--cache-dir=") for a in cmd[1:]) else ["--cache-dir", _SC_UV])
                            return ["uvx", *ins, *cmd[1:]]
                        module.managed_command = _mc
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
    origin_host: str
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
        "origin_host": str,
        "row": str,
        "sides": dict[str, SideResult],
    },
)


def short_hash(value: str, length: int = 16) -> str:
    return hashlib.sha256(value.encode()).hexdigest()[:length]


def clean_git_env(extra: dict[str, str] | None = None) -> dict[str, str]:
    skip = STRIPPED_GIT_VARS | {"NO_PROXY", "no_proxy"}
    base = {
        k: v
        for k, v in os.environ.items()
        if k not in skip and not k.startswith(STRIPPED_GIT_PREFIXES)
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
    cmd = ["git", "-C", str(cwd), *args]
    e = clean_git_env() if env is None else env
    return subprocess.run(cmd, capture_output=True, text=True, check=False, env=e)


def git_output(cwd: Path, *args: str, env: dict[str, str] | None = None) -> str:
    done = run_git(cwd, *args, env=env)
    if done.returncode != 0:
        msg = done.stderr.strip() or done.stdout.strip()
        raise ValueError(f"git {args[0]} failed in {cwd.name}: {msg}")
    return done.stdout.strip()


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
        out, _ = proc.communicate(timeout=timeout)
        return proc.returncode, out or ""
    except BaseException:
        with suppress(ProcessLookupError):
            os.killpg(proc.pid, signal.SIGTERM)
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                os.killpg(proc.pid, signal.SIGKILL)
            proc.communicate()
        raise


def checkout_roots(source: Path) -> list[Path]:
    roots = [SOURCE.resolve(), source.resolve()]
    top = run_git(source, "rev-parse", "--show-toplevel")
    if top.returncode == 0 and (line := top.stdout.strip()):
        roots.append(Path(line).resolve())
    return list(dict.fromkeys(roots))


def require_outside_checkout(path: Path, label: str, roots: list[Path]) -> None:
    res, ab = path.resolve(), Path(os.path.abspath(path))
    if any(res.is_relative_to(r) or ab.is_relative_to(r) for r in roots):
        raise ValueError(f"{label} is inside the checkout ({path}); keep it outside")


def load_projects(list_path: Path) -> list[ProjectEntry]:
    if not list_path.is_file():
        raise ValueError(f"project list not found: {list_path}")
    entries: list[ProjectEntry] = []
    for n, raw in enumerate(list_path.read_text().splitlines(), 1):
        parts = raw.split("\t")
        if len(parts) != 2 or not parts[0].strip() or not parts[1].strip():
            raise ValueError(
                f"{list_path}:{n}: expected '<local path>\\t<base branch>'"
            )
        repo = Path(parts[0].strip()).expanduser().resolve()
        br = parts[1].strip()
        entries.append(ProjectEntry(f"p{n}", short_hash(f"{repo}\t{br}", 12), repo, br))
    if not entries:
        raise ValueError(f"project list is empty: {list_path}")
    return entries


def resolve_revision(source: Path, ref: str) -> tuple[str, str]:
    found = run_git(source, "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}")
    if found.returncode != 0 or not (sha := found.stdout.strip()):
        raise MissingRevisionError(f"Hard Eng revision {ref} is missing locally")
    tree = git_output(source, "rev-parse", "--verify", "--quiet", f"{sha}^{{tree}}")
    return sha, tree


def extract_archive(repo: Path, rev: str, dest: Path) -> None:
    dest.mkdir(parents=True, exist_ok=True)
    cmd = ["git", "-C", str(repo), "archive", "--format=tar", rev]
    proc = subprocess.Popen(
        cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=clean_git_env()
    )
    try:
        assert proc.stdout is not None
        with tarfile.open(fileobj=proc.stdout, mode="r|") as archive:
            archive.extractall(dest, filter="data")
    except tarfile.ReadError:
        pass
    err = proc.stderr.read().decode(errors="replace").strip() if proc.stderr else ""
    if proc.wait() != 0:
        raise MissingRevisionError(
            f"git archive failed for {rev} in {repo.name}: {err}"
        )


def unpack_submodules(source: Path, commit_sha: str, dest: Path) -> None:
    for line in git_output(source, "ls-tree", "-r", commit_sha).splitlines():
        meta, _, sub_path = line.partition("\t")
        mode, _, pin = meta.split(" ")
        if mode != GITLINK_MODE:
            continue
        sub = source / sub_path
        rev = f"{pin}^{{commit}}"
        has = (sub / ".git").exists() and not run_git(
            sub, "rev-parse", "--verify", "--quiet", rev
        ).returncode
        if not has:
            raise MissingRevisionError(
                f"skill submodule {sub_path} pin {pin} is missing locally"
            )
        extract_archive(sub, pin, dest / sub_path)


def build_tree(source: Path, commit_sha: str, tree_hash: str, trees_dir: Path) -> Path:
    trees_dir.mkdir(parents=True, exist_ok=True)
    target = trees_dir / tree_hash
    pfx = f".tmp-{tree_hash[:12]}-{os.getpid()}-"
    tmp = Path(tempfile.mkdtemp(prefix=pfx, dir=trees_dir))
    try:
        extract_archive(source, commit_sha, tmp)
        unpack_submodules(source, commit_sha, tmp)
        env = clean_git_env({"GIT_CONFIG_GLOBAL": "/dev/null"})
        git_output(tmp, "-c", "init.templateDir=", "init", "-q", env=env)
        git_output(tmp, "add", "-A", env=env)
        git_output(
            tmp, *TREE_GIT_OPTS, "commit", "-q", "-m", f"tree {tree_hash}", env=env
        )
        try:
            os.rename(tmp, target)
        except OSError:
            if (target / ".git").exists():
                remove_tree(tmp)
                return target
            raise
    except BaseException:
        remove_tree(tmp)
        raise
    return target


def ensure_tree(
    source: Path, resolved: tuple[str, str], trees_dir: Path, roots: list[Path]
) -> TreeRef:
    sha, tree = resolved
    target = trees_dir / tree
    require_outside_checkout(trees_dir, "--out trees", roots)
    require_outside_checkout(target, "cached tree", roots)
    if not (target / ".git").exists():
        target = build_tree(source, sha, tree, trees_dir)
    return TreeRef(sha, tree, target)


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


def visible_temp_root() -> Path:
    raw = Path(os.environ.get("TMPDIR") or tempfile.gettempdir())
    return Path("/tmp") if any(p.startswith(".") for p in raw.resolve().parts) else raw


def env_dir(name: str) -> Path | None:
    return Path(val) if (val := os.environ.get(name)) else None


def first_dir(candidates: list[Path | None]) -> Path | None:
    return next((p for p in candidates if p is not None and p.is_dir()), None)


def clone_dir(src: Path | None, dst: Path) -> None:
    if src is None or dst.exists() or not (real := src.resolve()).is_dir():
        return
    dst.parent.mkdir(parents=True, exist_ok=True)
    fl = ["-cR"] if sys.platform == "darwin" else ["-R", "--reflink=auto"]
    if (
        subprocess.run(
            ["cp", *fl, str(real), str(dst)], capture_output=True, check=False
        ).returncode
        != 0
    ):
        shutil.rmtree(dst, ignore_errors=True)
        shutil.copytree(real, dst, symlinks=True)


def prepare_uv_caches(host: Path, side: Path, extra: dict[str, str]) -> None:
    extra["UV_OFFLINE"] = "1"
    explicit = env_dir("UV_CACHE_DIR")
    dep_src = explicit or ((env_dir("XDG_CACHE_HOME") or Path.home() / ".cache") / "uv")
    dep_copy = side / "dep-uv-cache"
    clone_dir(dep_src, dep_copy)
    extra["UV_CACHE_DIR"] = str(dep_copy)
    if explicit is not None and dep_copy.is_dir():
        extra["HE_COMPARE_SCANNER_UV_CACHE"] = str(dep_copy)
    elif (host_uv := host / "uv-cache").is_dir():
        clone_dir(host_uv, side / "uv-cache")
        extra["HE_COMPARE_SCANNER_UV_CACHE"] = str(side / "uv-cache")
    elif dep_copy.is_dir():
        extra["HE_COMPARE_SCANNER_UV_CACHE"] = str(dep_copy)


def merge_tool_dir(src: Path, dst: Path) -> None:
    if not dst.exists():
        clone_dir(src, dst)
    elif src.is_dir() and dst.is_dir():
        for entry in src.iterdir():
            clone_dir(entry, dst / entry.name)


def merge_mise_data(sources: list[Path | None], dst: Path) -> None:
    seen: set[Path] = set()
    for src in sources:
        if src is None or not (real := src.resolve()).is_dir() or real in seen:
            continue
        seen.add(real)
        if not dst.exists():
            clone_dir(real, dst)
        elif (installs := real / "installs").is_dir():
            for tool in installs.iterdir():
                merge_tool_dir(tool, dst / "installs" / tool.name)


def launcher_pool(host: Path) -> list[Path | None]:
    pl = "pinned-mise-launcher"
    ks = ("MISE_STATE_DIR", "MISE_DATA_DIR", "MISE_CACHE_DIR")
    per = [p / "hard-eng" / pl for k in ks if (p := env_dir(k))]
    ext = [p / pl] if (p := env_dir("HARD_ENG_TOOLS_DIR")) else []
    return [*ext, *per, host / "shared" / pl, host / pl]


def prepare_side_caches(side_tmp: Path, donor: Path, copy_dir: Path) -> dict[str, str]:
    raw = Path(os.environ.get("TMPDIR") or tempfile.gettempdir())
    vis = visible_temp_root()
    packs = first_dir([raw / "hard-eng-packs", vis / "hard-eng-packs"])
    clone_dir(packs, side_tmp / "hard-eng-packs")
    host = (env_dir("RUNNER_TEMP") or vis) / "hard-eng-tools"
    side = side_tmp / "hard-eng-tools"
    ddir = host / "checkouts" / short_hash(str(donor.resolve()))
    pinned, m = launcher_pool(host), "mise/data"
    d_base: list[Path | None] = [
        env_dir("HARD_ENG_NATIVE_DATA_DIR"),
        host / "native" / m,
        env_dir("MISE_DATA_DIR"),
        host / "shared" / m,
        host / m,
    ]
    ts = copy_dir / ".hooks/tool_setup.py"
    txt = ts.read_text(errors="replace") if ts.is_file() else ""
    dl, hl, pl, d_old = (
        ddir / "mise-launcher",
        host / "mise-launcher",
        "pinned-mise-launcher",
        ddir / m,
    )
    if pl in txt:
        store, ln, lc, d_srcs = side / "shared", pl, [*pinned, dl, hl], [*d_base, d_old]
    else:
        cid = short_hash(str(copy_dir.resolve()))
        store, ln, lc, d_srcs = (
            side / "checkouts" / cid,
            "mise-launcher",
            [dl, *pinned, hl],
            [d_old, *d_base],
        )
    clone_dir(first_dir(lc), store / ln)
    merge_mise_data(d_srcs, store / m)
    for kind, ek in (("cache", "MISE_CACHE_DIR"), ("state", "MISE_STATE_DIR")):
        r = f"mise/{kind}"
        src = first_dir([env_dir(ek), host / "shared" / r, host / r, ddir / r])
        clone_dir(src, store / r)
    from tool_setup import _uv_from_mise

    extra: dict[str, str] = {}
    if _uv_from_mise():
        extra["HE_COMPARE_SDK_UV"] = "1"
    if bun := first_dir([env_dir("BUN_INSTALL_CACHE_DIR"), host / "bun/cache"]):
        clone_dir(bun, side / "bun/cache")
        extra["BUN_INSTALL_CACHE_DIR"] = str(side / "bun/cache")
    prepare_uv_caches(host, side, extra)
    return extra


def sealed_env(
    scratch: Path,
    source: Path,
    *,
    origin_host: str = "",
    uv_env: Path | None = None,
    extra_env: dict[str, str] | None = None,
) -> dict[str, str]:
    env = {k: v for k, v in clean_git_env().items() if k not in STRIPPED_ENV}
    site = [str(scratch / "site"), *filter(None, [env.get("PYTHONPATH")])]
    extra = {
        "PATH": f"{scratch / 'stubs'}{os.pathsep}{env.get('PATH', '')}",
        "TMPDIR": str(scratch / "tmp"),
        "AGENT_BROWSER_SOCKET_DIR": str(scratch / "ab"),
        "GIT_CONFIG_GLOBAL": str(scratch / "gitconfig"),
        "PYTHONUNBUFFERED": "1",
        "PYTHONPATH": os.pathsep.join(site),
        "HE_COMPARE_MIRROR": str(source.resolve()),
        "HE_COMPARE_FORGE_HOST": origin_host,
        "UV_PROJECT_ENVIRONMENT": str(uv_env) if uv_env else "",
        **(extra_env or {}),
    }
    return {**env, **{k: v for k, v in extra.items() if v}}


def donor_origin_host(repo: Path) -> str:
    from forge import parse_remote_url

    origin = run_git(repo, "config", "--get", "remote.origin.url")
    parsed = parse_remote_url(origin.stdout.strip()) if origin.returncode == 0 else None
    return parsed[1] if parsed is not None else ""


def read_installed_revision(entry: ProjectEntry, head: str) -> tuple[str | None, str]:
    tag, m = entry.tag, run_git(entry.path, "show", f"{head}:{SOURCE_MARKER}")
    if m.returncode != 0:
        return None, f"{tag}: {SOURCE_MARKER} missing at {entry.base_branch}"
    try:
        parsed = json.loads(m.stdout)
    except ValueError as err:
        return None, f"{tag}: invalid {SOURCE_MARKER}: {err}"
    rev = parsed.get("revision") if isinstance(parsed, dict) else None
    if isinstance(rev, str) and rev.strip():
        return rev.strip(), ""
    return None, f"{tag}: missing installed revision in {SOURCE_MARKER}"


def resolve_project_target(entry: ProjectEntry) -> ProjectTarget:
    if not entry.path.is_dir():
        raise ValueError(f"{entry.tag}: project folder not found: {entry.path}")
    for pfx in ("refs/remotes/origin", "refs/heads"):
        found = run_git(
            entry.path,
            "rev-parse",
            "--verify",
            "--quiet",
            f"{pfx}/{entry.base_branch}^{{commit}}",
        )
        if found.returncode == 0 and (head := found.stdout.strip()):
            rev, err = read_installed_revision(entry, head)
            return ProjectTarget(entry, head, rev, donor_origin_host(entry.path), err)
    raise ValueError(
        f"{entry.tag}: base branch {entry.base_branch} not found in {entry.path}"
    )


def donor_submodule_dir(
    donor: Path, base_git: Path | None, name: str, sub: str, env: dict[str, str]
) -> Path | None:
    if (donor / sub / ".git").exists():
        f = run_git(donor / sub, "rev-parse", "--absolute-git-dir", env=env)
        if f.returncode == 0 and (out := f.stdout.strip()):
            return Path(out)
    if base_git is None and donor.is_dir():
        c = run_git(
            donor, "rev-parse", "--path-format=absolute", "--git-common-dir", env=env
        )
        if c.returncode == 0 and (line := c.stdout.strip()):
            base_git = Path(line)
    mod = base_git / "modules" / name if base_git is not None else None
    return mod if mod is not None and (mod / "HEAD").is_file() else None


def checkout_local_submodule(
    tree: Path, name: str, sub_path: str, git_dir: Path, env: dict[str, str]
) -> Path | None:
    pin = run_git(tree, "rev-parse", "--verify", "--quiet", f"HEAD:{sub_path}", env=env)
    if pin.returncode != 0 or not (sha := pin.stdout.strip()):
        return None
    sub = tree / sub_path
    sub.mkdir(parents=True, exist_ok=True)
    git_output(sub, "init", "-q", env=env)
    alt = sub / ".git/objects/info/alternates"
    alt.parent.mkdir(parents=True, exist_ok=True)
    alt.write_text(f"{git_dir / 'objects'}\n")
    if (git_dir / "shallow").is_file():
        shutil.copy2(git_dir / "shallow", sub / ".git/shallow")
    git_output(sub, "checkout", "-q", "--detach", sha, env=env)
    git_output(sub, "repack", "-a", "-d", "-q", env=env)
    alt.unlink(missing_ok=True)
    git_output(tree, "config", "--bool", f"submodule.{name}.active", "true", env=env)
    return sub


def populate_local_submodules(
    tree: Path, donor: Path, env: dict[str, str], donor_git: Path | None = None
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
        if (gd := donor_submodule_dir(donor, donor_git, name, sub_path, env)) is None:
            continue
        sub = checkout_local_submodule(tree, name, sub_path, gd, env)
        if sub is not None and (sub / ".gitmodules").is_file():
            populate_local_submodules(sub, donor / sub_path, env, gd)


def prepare_sealed_copy(
    target: ProjectTarget, scratch: Path, env: dict[str, str]
) -> Path:
    copy_dir = scratch / "copy"
    copy_dir.mkdir(parents=True, exist_ok=True)

    def go(*args: str) -> str:
        return git_output(copy_dir, *args, env=env)

    go("init", "-q")
    excl = copy_dir / ".git/info/exclude"
    excl.parent.mkdir(parents=True, exist_ok=True)
    excl.write_text((excl.read_text() if excl.is_file() else "") + "__pycache__/\n")
    donor, base = str(target.entry.path), target.entry.base_branch
    go("fetch", "-q", "--no-tags", donor, target.project_head)
    go("branch", "-f", "he-base", "FETCH_HEAD")
    go("checkout", "-q", "-B", "hard-eng/update", "he-base")
    go("update-ref", f"refs/remotes/origin/{base}", "he-base")
    sym = run_git(
        target.entry.path, "symbolic-ref", "-q", "--short", "refs/remotes/origin/HEAD"
    )
    default = base
    if sym.returncode == 0 and (cand := sym.stdout.strip().removeprefix("origin/")):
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
            updated, n = REVISION_FIELD.subn(rf'\g<1>"{full_sha}"', original, count=1)
            if n == 0 and isinstance(data, dict):
                data["revision"] = full_sha
                updated = json.dumps(data, indent=2) + "\n"
            marker.write_text(updated)
            git_output(copy_dir, "add", "--", SOURCE_MARKER, env=env)
    if prev == full_sha:
        restore_base_file(copy_dir, base, DEBT_FILE, env)
    if not run_git(copy_dir, "diff", "--cached", "--quiet", env=env).returncode:
        return
    if git_output(copy_dir, "rev-parse", "HEAD", env=env) != base:
        same = not run_git(
            copy_dir, "diff", "--cached", "--quiet", base, env=env
        ).returncode
        if same:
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
    for m in GATE_RESULT.finditer(text):
        gates[f"{m[2]}@{m[3]}"] = m[1]
    for m in GATE_ERROR.finditer(text):
        gates[f"{m[1]}@{m[2]}"] = "FAIL"
        notes.add(SHA.sub("SHA", TIME.sub("T", m[0].rstrip())))
    for pattern, status in ((GATE_DEBT_PASS, "PASS"), (GATE_DEBT_FAIL, "FAIL")):
        for m in pattern.finditer(text):
            gates[f"{m[1]}@{m[2]}"] = status
    for line in text.splitlines():
        is_debt = GATE_DEBT_FAIL.match(line) or GATE_DEBT_PASS.match(line)
        if line.startswith(SAID_PREFIXES) or is_debt:
            notes.add(SHA.sub("SHA", TIME.sub("T", line.rstrip())))
    return gates, sorted(notes)


def failed_side(error: str) -> SideResult:
    return {"ok": False, "exit_code": None, "gates": {}, "said": [], "error": error}


def provisioning_failed(check_rc: int, gates: dict[str, str], raw: str) -> bool:
    if check_rc == 0 or gates:
        return False
    low = raw.lower()
    if any(m in low for m in PROVISION_FAILURE_MARKS):
        return True
    has_start = any(s in raw for s in PROVISION_STARTERS)
    return has_start and any(e in low for e in PROVISION_ERRORS)


def run_side(
    source: Path,
    target: ProjectTarget,
    side_name: str,
    side_tree: TreeRef,
    prev_tree: TreeRef,
    timeout: float,
) -> SideResult:
    pfx = f"project-compare-{target.entry.tag}-{side_name}-"
    scratch = Path(tempfile.mkdtemp(prefix=pfx, dir=visible_temp_root())).resolve()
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
        py, host, head_sha = sys.executable, target.origin_host, target.project_head
        env = sealed_env(scratch, source, origin_host=host, uv_env=scratch / "uv-venv")
        copy_dir = prepare_sealed_copy(target, scratch, env)
        inst = [
            py,
            "-c",
            INSTALL_SCRIPT,
            str(copy_dir),
            str(side_tree.path),
            str(prev_tree.path),
            side_tree.commit,
        ]
        rc, out = run_scoped(inst, copy_dir, env, deadline - time.monotonic())
        if rc != 0:
            return failed_side(
                f"install exited {rc}: {' | '.join(out.strip().splitlines()[-3:])}"
            )
        rewrite_source_revision(
            copy_dir, head_sha, side_tree.commit, target.previous_rev, env
        )
        cache_env = prepare_side_caches(scratch / "tmp", target.entry.path, copy_dir)
        c_env = sealed_env(scratch, source, origin_host=host, extra_env=cache_env)
        chk = [py, ".hooks/hard-eng.py", "check", "--base", head_sha]
        chk_rc, chk_out = run_scoped(chk, copy_dir, c_env, deadline - time.monotonic())
        gates, said = parse_check_output(chk_out, copy_dir, scratch)
        if provisioning_failed(chk_rc, gates, chk_out):
            tail = " | ".join(chk_out.strip().splitlines()[-3:])
            return failed_side(f"{PROVISION_ERROR_PREFIX} {tail}")
        return SideResult(ok=True, exit_code=chk_rc, gates=gates, said=said, error="")
    except subprocess.TimeoutExpired:
        return failed_side(f"side {side_name} timed out after {timeout:g}s")
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        return failed_side(str(error))
    finally:
        remove_tree(scratch)


def classify_sides(b: SideResult, h: SideResult) -> str:
    if not b["ok"] or not h["ok"]:
        return "not run"
    bg, hg = b["gates"], h["gates"]
    keys = set(bg) | set(hg)
    if (b["exit_code"] == 0 and h["exit_code"] != 0) or any(
        hg.get(k) == "FAIL" and bg.get(k) != "FAIL" for k in keys
    ):
        return "new failure"
    if (b["exit_code"] != 0 and h["exit_code"] == 0) or any(
        bg.get(k) == "FAIL" and hg.get(k) != "FAIL" for k in keys
    ):
        return "new pass"
    return "text only" if set(b["said"]) != set(h["said"]) else "same"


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
        prev = ensure_tree(
            source, resolve_revision(source, target.previous_rev), trees_dir, roots
        )
    except (MissingRevisionError, OSError, ValueError) as error:
        err = failed_side(str(error))
        sides = {"base": err, "head": err}
    else:
        sides = {
            "base": run_side(source, target, "base", base_tree, prev, timeout),
            "head": run_side(source, target, "head", head_tree, prev, timeout),
        }
    rec = any(s["error"].startswith(PROVISION_ERROR_PREFIX) for s in sides.values())
    return ProjectResult(
        complete=not rec,
        base=base_tree.commit,
        head=head_tree.commit,
        base_tree=base_tree.tree_hash,
        head_tree=head_tree.tree_hash,
        project_head=target.project_head,
        previous=target.previous_rev,
        origin_host=target.origin_host,
        row=classify_sides(sides["base"], sides["head"]),
        sides=sides,
    )


def load_complete_result(
    path: Path, base: TreeRef, head: TreeRef, target: ProjectTarget
) -> dict[str, object] | None:
    try:
        data = json.loads(path.read_text()) if path.is_file() else None
    except (OSError, ValueError):
        return None
    if not isinstance(data, dict) or data.get("row") not in ROWS:
        return None
    if not isinstance(data.get("sides"), dict):
        return None
    expected = {
        "complete": True,
        "base": base.commit,
        "head": head.commit,
        "base_tree": base.tree_hash,
        "head_tree": head.tree_hash,
        "project_head": target.project_head,
        "origin_host": target.origin_host,
    }
    return data if all(data.get(k) == v for k, v in expected.items()) else None


def write_json_atomic(path: Path, payload: object, roots: list[Path]) -> None:
    require_outside_checkout(path.parent, "output folder", roots)
    require_outside_checkout(path, "output file", roots)
    path.parent.mkdir(parents=True, exist_ok=True)
    pfx = f".tmp-{path.stem[:12]}-{os.getpid()}-"
    fd, raw = tempfile.mkstemp(prefix=pfx, suffix=".json", dir=path.parent)
    tmp = Path(raw)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            handle.write(json.dumps(payload, indent=2) + "\n")
        os.replace(tmp, path)
    except BaseException:
        tmp.unlink(missing_ok=True)
        raise


def parser() -> argparse.ArgumentParser:
    cmd = argparse.ArgumentParser(prog="project_compare.py")
    cmd.add_argument("--base", required=True, help="Base Hard Eng Git ref")
    cmd.add_argument("--head", required=True, help="Head Hard Eng Git ref")
    cmd.add_argument("--projects", type=Path, required=True, help="Project list file")
    cmd.add_argument("--out", type=Path, required=True, help="Output directory")
    return cmd


def main(
    argv: list[str], *, source: Path = SOURCE, timeout: float = DEFAULT_TIMEOUT
) -> int:
    args = parser().parse_args(argv)
    stops = [getattr(signal, name) for name in ("SIGTERM", "SIGHUP", "SIGALRM")]
    held = {n: signal.signal(n, lambda sig, _f: sys.exit(128 + sig)) for n in stops}
    try:
        return compare_all(args, source, timeout)
    finally:
        for number, handler in held.items():
            signal.signal(number, handler)


def compare_all(args: argparse.Namespace, source: Path, timeout: float) -> int:
    repo = source.resolve()
    try:
        if timeout <= 0:
            raise ValueError("timeout must be positive")
        roots, out = checkout_roots(repo), args.out.resolve()
        trees_dir, done_path = out / "trees", out / "done.json"
        for path, label in (
            (args.projects, "--projects"),
            (args.out, "--out"),
            *((out / s, f"--out {s}") for s in ("trees", "results", "done.json")),
        ):
            require_outside_checkout(path, label, roots)
        base_pair = resolve_revision(repo, args.base)
        head_pair = resolve_revision(repo, args.head)
        targets = [resolve_project_target(e) for e in load_projects(args.projects)]
        base_tree = ensure_tree(repo, base_pair, trees_dir, roots)
        head_tree = ensure_tree(repo, head_pair, trees_dir, roots)
    except (MissingRevisionError, OSError, ValueError) as error:
        print(f"Hard Eng project_compare: {error}", file=sys.stderr)
        return 1
    bh, hh, res_dir = base_tree.tree_hash, head_tree.tree_hash, out / "results"
    items = [
        (t, p, load_complete_result(p, base_tree, head_tree, t))
        for t in targets
        for p in (res_dir / t.entry.key / f"{bh}-{hh}-{t.project_head}.json",)
    ]
    if any(cached is None for _, _, cached in items):
        done_path.unlink(missing_ok=True)
    counts, all_complete = dict.fromkeys(ROWS, 0), True
    rows: list[dict[str, str]] = []
    for t, res_path, cached in items:
        rec: dict[str, object] = cached or dict(
            compare_project(repo, t, base_tree, head_tree, trees_dir, timeout, roots)
        )
        if cached is None:
            write_json_atomic(res_path, rec, roots)
        all_complete = all_complete and bool(rec.get("complete"))
        row, ph, rel = str(rec["row"]), t.project_head, str(res_path.relative_to(out))
        counts[row] += 1
        rows.append({"tag": t.entry.tag, "project_head": ph, "row": row, "result": rel})
    if all_complete:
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
