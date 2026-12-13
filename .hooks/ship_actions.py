"""Guard the mutations following verified PR delivery."""

import os
import plistlib
import posixpath
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from collections.abc import Callable, Generator, Iterator
from contextlib import contextmanager, nullcontext, suppress
from functools import partial
from pathlib import Path, PurePosixPath
from xml.parsers.expat import ExpatError

from challenge import known, shipping_note
from gate_config import Group
from generated_marks import GENERATOR_SUFFIXES, ONE_COMMIT
from merge_landing import (
    SENT,
    authorize_merge,
    merge_gitlab,
    prove_merged,
    request,
    send_merge,
    stage_proof,
)
from process_group import (
    STOP_SIGNAL,
    exit_when_stopped,
    policy_at,
    report_gate_edits,
)
from project_files import keeping
from push_text import (
    PUSH_REF,
    PUSH_TARGET,
    enforce_push_challenge,
    package_in_submodule,
    push_check,
    runner_text,
    spared,
    stopped_line,
    warn_push_budget,
    with_look_problem,
)
from ship_record import (
    common_directory,
    forget_ship,
    record_ship,
    require_stage_options,
)
from shipping import (
    FETCH_TIMEOUT,
    Shipment,
    ShippingError,
    ShippingPolicy,
    _pr_url,
    _pull,
    gh,
    git,
    load_policy,
    pushed_policy,
    reading_newer_policy_keys,
    verify,
)
from submodules import update_submodules
from tool_setup import DART_CACHE, TOOL_OWNER
from update import freshness_notice

OBJECT_ID = re.compile(r"[0-9a-f]{40}|[0-9a-f]{64}")

DERIVED_DATA = Path.home() / "Library/Developer/Xcode/DerivedData"


def remote_base(root: Path, branch: str | None) -> str | None:
    """The remote base revision, or None when the remote has no branches yet."""
    push_url = git(root, "remote", "get-url", "--push", "origin").strip()
    reference = f"refs/heads/{branch}" if branch else "HEAD"
    same_remote = bool(branch) and (
        git(root, "remote", "get-url", "origin").strip() == push_url
    )
    advertised: list[str] = (
        git(root, "ls-remote", "--heads", "origin", reference).split()
        if same_remote
        else []
    )
    if not advertised:
        if not git(root, "ls-remote", "--heads", push_url).strip():
            return None
        if same_remote:
            raise ShippingError(f"git query failed: {reference} not found")
        advertised = git(root, "ls-remote", "--exit-code", "origin", reference).split()
    if (
        len(advertised) != 2
        or advertised[1] != reference
        or OBJECT_ID.fullmatch(advertised[0]) is None
    ):
        raise ValueError("Cannot resolve the current remote base")
    revision = advertised[0]
    if not known(root, revision):
        fetch = ("fetch", "--no-tags", "--no-write-fetch-head", "origin", revision)
        git(root, *fetch, timeout=FETCH_TIMEOUT)
    return revision


def _cached_remote_base(
    root: Path, branch: str, cache: dict[str, str | None] | None
) -> str | None:
    if cache is None:
        return remote_base(root, branch)
    if branch not in cache:
        cache[branch] = remote_base(root, branch)
    return cache[branch]


def stop_number(code: int) -> int | None:
    """The signal that ended a check, from its exit code or its wait status."""
    sigs = (signal.SIGTERM, signal.SIGHUP)
    return next((int(n) for n in sigs if code in {128 + n, -n}), None)


def run_hard_eng(
    checkout: Path, arguments: list[str], environment: dict[str, str]
) -> int:
    """Run the snapshot's command in its own group so an interrupt stops every child first."""
    command = subprocess.Popen(
        [sys.executable, str(checkout / ".hooks/hard-eng.py"), *arguments],
        cwd=checkout,
        env=environment,
        start_new_session=True,
    )
    try:
        return command.wait()
    finally:
        if command.poll() is None:
            os.killpg(command.pid, signal.SIGTERM)
            with suppress(subprocess.TimeoutExpired):
                command.wait(timeout=10)
            with suppress(ProcessLookupError):
                os.killpg(command.pid, signal.SIGKILL)
            command.wait()


def snapshot_environment(root: Path) -> dict[str, str]:
    environment = os.environ.copy()
    kept = {"GIT_CONFIG_PARAMETERS", "GIT_CONFIG_COUNT"}
    for name in git(root, "rev-parse", "--local-env-vars").splitlines():
        if name not in kept:
            environment.pop(name, None)
    return environment


LOCAL_FILES = {".claude/settings.local.json", "CLAUDE.local.md"}
NATIVE_CONFIG_FILES = frozenset({"GoogleService-Info.plist", "google-services.json"})


def within_root(source: Path, root_resolved: Path) -> bool:
    """True when `source` exists and resolves inside `root_resolved`."""
    try:
        return source.resolve(strict=True).is_relative_to(root_resolved)
    except OSError:
        return False


def _local_files(root: Path, hooks_dir: str | None = None) -> list[tuple[str, bool]]:
    flags = ("--others", "--ignored", "--exclude-standard", "--directory")
    ignored = git(root, "ls-files", "-z", *flags)
    if not ignored:
        return []
    if hooks_dir is None:
        cmd = ("rev-parse", "--path-format=absolute", "--git-path", "hooks")
        hooks_dir = git(root, *cmd).strip()
    hooks, root_str = os.path.realpath(hooks_dir), str(root)
    found: list[tuple[str, bool]] = []
    for name in filter(None, ignored.split("\0")):
        source, base = f"{root_str}/{name}", name.rsplit("/", 1)[-1]
        is_dart = name.endswith(".dart")
        if name in LOCAL_FILES or (
            base.startswith(".env") and not is_dart and os.path.isfile(source)
        ):
            found.append((name, False))
        elif (
            (is_dart or base in NATIVE_CONFIG_FILES) and os.path.isfile(source)
        ) or os.path.realpath(source) == hooks:
            # Git ignores files inside a linked folder, not the link; Husky's folder holds only shims.
            found.append((name, True))
    return found


def local_files(root: Path) -> Iterator[tuple[str, bool]]:
    """Ignored paths of the main checkout that a new worktree gets: (name, copied)."""
    return iter(_local_files(root))


DIRECTIVE = re.compile(r"^[ \t]*(?:import|export|part)\s+([^;]*);", re.MULTILINE)
QUOTED = re.compile(r"""['"]([^'"]+)['"]""")
PACKAGE_NAME = re.compile(r"""^name:\s*["']?([^\s"']+)""", re.MULTILINE)


type LocalizationOutput = tuple[PurePosixPath | None, str] | None
type HookDiff = tuple[bool, set[str], set[str], str | None]


def written_by_generator(
    checkout: Path, name: str, mains: dict[Path, LocalizationOutput]
) -> bool:
    """A file that a tool of the project writes again; a link would let that tool write into the main checkout. `mains` holds each package's main gen-l10n file, read once."""
    path = PurePosixPath(name)
    if path.name.count(".") > 1 and not (
        path.name.startswith(".env") and not path.name.endswith(GENERATOR_SUFFIXES)
    ):
        return True
    for folder in path.parents:
        package = checkout / folder
        if (package / "l10n.yaml").is_file():
            if package not in mains:
                mains[package] = main_localization_file(package)
            main = mains[package]
            if main is None:
                return False
            output, file = main
            relative = path.relative_to(folder)
            stem, _, extension = file.partition(".")
            # gen-l10n writes `<stem>_<language>.<extension>` only for each bare language code.
            pat = rf"{re.escape(stem)}_[a-z]{{2,3}}\.{re.escape(extension)}"
            return output in (None, relative.parent) and (
                relative.name == file or re.fullmatch(pat, relative.name) is not None
            )
    return False


def main_localization_file(package: Path) -> LocalizationOutput:
    """The output folder and main file of gen-l10n; a python3 without PyYAML cannot read l10n.yaml, so the default name stands in any folder (None)."""
    from dart_boundaries import localization_file, localization_main

    try:
        main = localization_main(package)
    except ImportError:
        default = localization_file({})
        return None if default is None else (None, default.name)
    return None if main is None else (main.parent, main.name)


def dart_target(uri: str, folder: str, package: tuple[str, str] | None) -> str | None:
    """The project path that a Dart import names, or None for a library of another package."""
    if uri.startswith("package:"):
        name, _, rest = uri.removeprefix("package:").partition("/")
        if package is None or name != package[1]:
            return None
        return posixpath.normpath(posixpath.join(package[0], "lib", rest))
    if ":" in uri:
        return None
    return posixpath.normpath(posixpath.join(folder, uri))


def imported_files(checkout: Path, candidates: set[str]) -> set[str]:
    """The candidates that a Dart file of this commit imports, exports or takes as a part by path."""
    packages: dict[str, tuple[str, str] | None] = {}

    def package_of(folder: str) -> tuple[str, str] | None:
        if folder not in packages:
            pub = checkout / folder / "pubspec.yaml"
            hit = PACKAGE_NAME.search(pub.read_text()) if pub.is_file() else None
            packages[folder] = (
                (folder, hit.group(1))
                if hit
                else (
                    None
                    if folder == "."
                    else package_of(posixpath.dirname(folder) or ".")
                )
            )
        return packages[folder]

    found: set[str] = set()
    for name in filter(
        None, git(checkout, "ls-files", "-z", "--", "*.dart").split("\0")
    ):
        text = (checkout / name).read_text(errors="replace")
        folder = posixpath.dirname(name) or "."
        for directive in DIRECTIVE.findall(text):
            for uri in QUOTED.findall(directive):
                target = dart_target(uri, folder, package_of(folder))
                if target in candidates:
                    found.add(target)
    return found


def _submodule_paths(checkout: Path) -> set[Path]:
    if not os.path.isfile(f"{checkout}/.gitmodules"):
        return set()
    return {
        Path(entry.split("\t", 1)[1])
        for entry in git(checkout, "ls-files", "--stage", "-z").split("\0")
        if entry.startswith("160000 ")
    }


def _safe_parents(checkout: Path, target: Path, submodules: set[Path]) -> bool:
    return not any(
        p in submodules
        or (a := checkout / p).is_symlink()
        or (a.exists() and not a.is_dir())
        or (a / ".git").exists()
        for p in target.relative_to(checkout).parents
        if p != Path(".")
    )


def _main_roots(root: Path, cache: list[set[Path]]) -> set[Path]:
    if not cache:
        roots: set[Path] = set()
        with suppress(OSError, ValueError, ShippingError):
            first = next(iter(worktrees(root)), None)
            if first and "bare" not in first and (top := first.get("worktree")):
                roots = {Path(top), Path(top).resolve()}
        cache.append(roots)
    return cache[0]


def _snapshot_dart(checkout: Path) -> tuple[set[str], set[str]]:
    links, envs = set[str](), set[str]()
    prefix, stack = f"{checkout}{os.sep}", [str(checkout)]
    while stack:
        with os.scandir(stack.pop()) as entries:
            for e in entries:
                if e.name == ".git":
                    continue
                if e.is_symlink() and e.name.endswith(".dart"):
                    links.add(e.path.removeprefix(prefix).replace("\\", "/"))
                elif e.is_dir(follow_symlinks=False):
                    if not os.path.exists(f"{e.path}/.git"):
                        stack.append(e.path)
                elif e.name.startswith(".env") and e.name.endswith(".dart"):
                    envs.add(e.path.removeprefix(prefix).replace("\\", "/"))
    return links, envs


def _main_match(main: set[Path], name: str, raw: bytes) -> Path | None:
    for m in main:
        src = m / name
        if src.is_file() and within_root(src, m) and src.read_bytes() == raw:
            return src
    return None


def _root_hooks_dir(root: Path, checkout: Path, ch_hooks: str) -> str | None:
    try:
        line = (root / ".git").read_text().strip()
    except OSError:
        return None
    if not line.startswith("gitdir: "):
        return None
    gitdir = Path(line.removeprefix("gitdir: "))
    gitdir = gitdir if gitdir.is_absolute() else (root / gitdir).resolve()
    if (gitdir / "config.worktree").is_file():
        return None
    hp, cr = Path(ch_hooks).resolve(), checkout.resolve()
    return str(root / hp.relative_to(cr)) if hp.is_relative_to(cr) else ch_hooks


def _run_checkout_hook(
    root: Path, checkout: Path, rev: str, env: dict[str, str]
) -> HookDiff:
    cmd = ("rev-parse", "--path-format=absolute", "--git-path", "hooks")
    hooks = git(checkout, *cmd).strip()
    root_hooks = _root_hooks_dir(root, checkout, hooks)
    hook = Path(hooks) / "post-checkout"
    if not (hook.is_file() and os.access(hook, os.X_OK)):
        return False, set(), set(), root_hooks
    b_links, b_envs = _snapshot_dart(checkout)
    subprocess.run([str(hook), "0" * 40, rev, "1"], cwd=checkout, env=env, check=True)
    a_links, a_envs = _snapshot_dart(checkout)
    return True, a_links - b_links, a_envs - b_envs, root_hooks


def _can_copy(
    root: Path,
    source: Path,
    name: str,
    resolved: Path,
    cache: list[set[Path]],
) -> bool:
    if within_root(source, resolved):
        return True
    if not (name.endswith(".dart") and source.is_symlink()):
        return False
    main = _main_roots(root, cache)
    return source.readlink() in {r / name for r in main} and any(
        within_root(source, r) for r in main
    )


def _strip_legacy_dart_links(
    root: Path,
    checkout: Path,
    wanted: list[tuple[str, bool]],
    cache: list[set[Path]],
    hook: HookDiff | None = None,
) -> dict[str, Path]:
    linked, snap_links, snap_envs = hook[:3] if hook else (False, set(), set())
    dart = {n for n, c in wanted if c and n.endswith(".dart")}
    links = {n for n in dart if (checkout / n).is_symlink()} | snap_links
    pre = [
        n
        for n in dart
        if linked and not (checkout / n).is_symlink() and (checkout / n).is_file()
    ]
    main_envs = [n for n in snap_envs if n not in dart]
    if not (links or pre or main_envs):
        return {}
    main = _main_roots(root, cache)
    roots = {root, root.resolve()} | main
    legacy = [n for n in links if (checkout / n).readlink() in {r / n for r in roots}]
    if not (candidates := [*legacy, *pre, *main_envs]):
        return {}
    out = git(checkout, "ls-files", "-z", "--others", "--", *candidates)
    untracked = set(out.split("\0")) - {""}
    extra: dict[str, Path] = {}
    for name in (n for n in legacy if n in untracked):
        target = (checkout / name).readlink()
        (checkout / name).unlink()
        if (
            name not in dart
            and target.is_file()
            and any(within_root(target, r) for r in main)
        ):
            extra[name] = target
    resolved = root.resolve() if pre else None
    for name in (n for n in (*pre, *main_envs) if n in untracked):
        dest, raw = checkout / name, (checkout / name).read_bytes()
        if name in dart and (
            not (resolved and within_root(root / name, resolved))
            or raw == (root / name).read_bytes()
        ):
            continue
        if src := _main_match(main, name, raw):
            dest.unlink()
            if name not in dart:
                extra[name] = src
    return extra


def link_local_files(
    root: Path,
    checkout: Path,
    replace_legacy: bool = False,
    hook: HookDiff | None = None,
) -> None:
    """Copy ignored imported Dart files and native Firebase configs, and link ignored local .env* and settings files."""
    wanted = _local_files(root, hook[3] if hook else None)
    main_cache: list[set[Path]] = []
    extra = (
        _strip_legacy_dart_links(root, checkout, wanted, main_cache, hook)
        if replace_legacy
        else {}
    )
    wanted.extend((name, True) for name in sorted(extra))
    if not wanted:
        return
    dart = {n for n, _ in wanted if n.endswith(".dart")}
    dart -= {
        n for n in dart if n not in extra and n.rsplit("/", 1)[-1].startswith(".env")
    }
    mains: dict[Path, LocalizationOutput] = {}
    missing = {
        n
        for n in dart
        if not ((p := checkout / n).exists() or p.is_symlink())
        and not written_by_generator(checkout, n, mains)
    }
    imported = imported_files(checkout, missing) if missing else set()
    resolved, submodules = None, _submodule_paths(checkout)
    for name, copied in wanted:
        if name in dart and name not in imported:
            continue
        source, target = extra.get(name, root / name), checkout / name
        if target.exists() or target.is_symlink():
            continue
        if copied and not source.is_dir():
            resolved = resolved or root.resolve()
            ok = name in extra or _can_copy(root, source, name, resolved, main_cache)
            if ok and _safe_parents(checkout, target, submodules):
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(source, target)
        elif target.parent.is_dir() and not any(
            p in submodules for p in target.relative_to(checkout).parents
        ):
            if copied:
                shutil.copytree(source, target, symlinks=True)
            else:
                target.symlink_to(source)


def prepare_checkout(
    root: Path,
    checkout: Path,
    environment: dict[str, str],
    replace_legacy: bool = False,
    hook: HookDiff | None = None,
) -> None:
    update_submodules(checkout, root, environment)
    link_local_files(root, checkout, replace_legacy=replace_legacy, hook=hook)


def post_checkout(checkout: Path) -> int:
    """A new linked worktree gets the main checkout's local files, hooks and submodules."""
    environment = snapshot_environment(checkout)
    os.environ.clear()
    os.environ.update(environment)
    main = worktrees(checkout)[0]
    if "bare" not in main and Path(main["worktree"]).resolve() != checkout.resolve():
        prepare_checkout(Path(main["worktree"]), checkout, environment)
    return 0


@contextmanager
def snapshot(
    root: Path,
    revision: str,
    environment: dict[str, str],
    prepare: bool = True,
    ref: str = "",
) -> Generator[Path]:
    """A copy of a revision; without `prepare` it holds only tracked files, and no hook runs; `ref` is the local ref that the push names."""
    from tidy_guards import copies_folder, owned

    tmp = tempfile.TemporaryDirectory(
        prefix="hard-eng-push-", dir=copies_folder(root, environment)
    )
    with tmp as temporary, owned(Path(temporary)):
        checkout = Path(temporary) / "project"
        linked = prepare and os.path.isfile(f"{root}/.git")
        hooks = [] if prepare and not linked else ["-c", "core.hooksPath=/dev/null"]
        add = ["git", *hooks, "worktree", "add", "--detach", str(checkout), revision]
        subprocess.run(add, cwd=root, env=environment, check=True)
        try:
            hook = (
                _run_checkout_hook(root, checkout, revision, environment)
                if linked
                else None
            )
            res = str(checkout.resolve())
            cache = str(Path(temporary) / "dart-cache")
            environment[TOOL_OWNER] = f"{res}{os.pathsep}{root.resolve()}"
            environment[PUSH_REF], environment[ONE_COMMIT] = ref, res
            environment[DART_CACHE] = environment[
                "ANALYZER_STATE_LOCATION_OVERRIDE"
            ] = cache
            if prepare:
                prepare_checkout(root, checkout, environment, True, hook)
            yield checkout
        finally:
            cmd = ["git", "worktree", "remove", "--force", str(checkout)]
            subprocess.run(cmd, cwd=root, env=environment, check=True)
            if prepare:
                drop_derived_data(checkout)


def drop_derived_data(checkout: Path) -> None:
    """Xcode keys its build cache by project path, so a removed snapshot's cache is never reused."""
    roots = {checkout, checkout.resolve()}
    for info in DERIVED_DATA.glob("*/info.plist"):
        with suppress(OSError, ValueError, ExpatError):
            ws = plistlib.loads(info.read_bytes()).get("WorkspacePath")
            if isinstance(ws, str) and any(Path(ws).is_relative_to(r) for r in roots):
                shutil.rmtree(info.parent, ignore_errors=True)


def mutate(
    root: Path,
    base: str,
    seconds: float | None,
    in_place: bool,
    production: Callable[[Path, Group], set[Path]],
) -> int:
    """Mutate committed changes in a snapshot, since Dart mutates source in place."""
    exit_when_stopped()
    if in_place:
        from mutation import report

        return report(root, base, seconds, production)
    environment = snapshot_environment(root)
    revision = git(root, "rev-parse", "HEAD").strip()
    limit = [] if seconds is None else ["--seconds", str(seconds)]
    with snapshot(root, revision, environment) as checkout:
        if run_hard_eng(checkout, ["check", "--base", base, "--full"], environment):
            print(
                "Mutation testing needs passing checks; fix the failures above first."
            )
            return 1
        arguments = ["mutation", "--base", base, "--in-place", *limit]
        return run_hard_eng(checkout, arguments, environment)


def landed_base(root: Path, remote: str, branch: str, revision: str) -> str | None:
    """The diff base of a push whose remote tip is already in the base branch: the point where the pushed commit leaves the base branch as this checkout last fetched it. A reused branch name (a merged update branch) then owns only what it adds to the base, however it was merged. None when the tip has not landed or the base branch is not known here. No network call: a stale view of the base branch gives a wider range, never a narrower one."""
    seen = f"refs/remotes/origin/{branch}"
    with suppress(ShippingError):
        git(root, "merge-base", "--is-ancestor", remote, seen)
        point = git(root, "merge-base", seen, revision).strip()
        return point if OBJECT_ID.fullmatch(point) else None
    return None


def push_base(
    root: Path,
    branch: str,
    target: str,
    remote: str,
    revision: str,
    remote_tips: dict[str, str | None] | None = None,
) -> str | None:
    """Diff base for one pushed ref; None checks everything on a remote's first push."""
    direct = "Push a task branch and use a PR; direct base updates are blocked"
    if set(remote) != {"0"}:
        if target == f"refs/heads/{branch}":
            raise ValueError(direct)
        if set(revision) == {"0"}:
            return remote
        if base := landed_base(root, remote, branch, revision):
            return base
        with suppress(ShippingError):
            git(root, "merge-base", "--is-ancestor", remote, revision)
            return remote
    base = _cached_remote_base(root, branch, remote_tips)
    if base is None:
        print("The remote has no branches yet; checking everything for its first push.")
    elif target == f"refs/heads/{branch}":
        raise ValueError(direct)
    else:
        # A new branch owns only what it added since leaving the base, not later base edits.
        with suppress(ShippingError):
            base = git(root, "merge-base", base, revision).strip()
    return base


def warn_ssh(root: Path) -> None:
    from forge import GITLAB_SSH_PREFIX

    with suppress(ShippingError):
        remote = git(root, "remote", "get-url", "--push", "origin")
        if remote.removeprefix("ssh://").startswith(
            ("git@github.com:", "git@github.com/")
        ):
            forge, url = "GitHub", "https://github.com/<owner>/<repo>.git"
        elif GITLAB_SSH_PREFIX.match(remote):
            forge, url = "GitLab", "https://<host>/<group>/<repo>.git"
        else:
            return
        print(
            f"Hard Eng: origin pushes to {forge} over SSH, which can drop the idle "
            f"connection while these checks run (push exit 141 after they pass). Switch to HTTPS: git remote set-url origin {url}",
            flush=True,
        )


def base_leaves_checks_to_ci(
    root: Path,
    policy: ShippingPolicy,
    remote_tips: dict[str, str | None] | None = None,
) -> bool:
    """True only when the remote base tip's own policy also says "ci" for this base; the pushed commit cannot switch itself on."""
    if policy["pre_push_checks"] != "ci":
        return False
    try:
        tip = _cached_remote_base(root, policy["base"], remote_tips)
    except (ShippingError, ValueError):
        return False
    held = None if tip is None else policy_at(root, tip)
    return (
        held is not None
        and held["pre_push_checks"] == "ci"
        and held["base"] == policy["base"]
    )


def push_checks(
    checkout: Path,
    environment: dict[str, str],
    base: str | None,
    ci: bool,
    passed: bool,
    target: str | None = None,
) -> int:
    """The checks of one pushed revision; CI runs the full check when the base leaves it there, so only the commit secret scan stays."""
    if ci:
        scan = ["check", "--commit-secrets", *(["--base", base] if base else [])]
        named = {PUSH_TARGET: target} if target and target != base else {}
        if returncode := run_hard_eng(checkout, scan, environment | named):
            return returncode
        print(
            'Hard Eng: the full check is left to CI (shipping pre_push_checks "ci"); '
            "the pushed commits passed the secret scan.",
            flush=True,
        )
        return 0
    check = push_check(runner_text(checkout), base, passed)
    if returncode := run_hard_eng(checkout, check, environment):
        return returncode
    return int(report_gate_edits(checkout, environment))


def pre_push(root: Path) -> int:
    exit_when_stopped()
    try:
        return check_pushes(root)
    except SystemExit as stop:
        if STOP_SIGNAL and stop.code == 128 + STOP_SIGNAL[0]:
            print(stopped_line(STOP_SIGNAL[0]), flush=True)
        raise


def check_pushes(root: Path) -> int:
    started, mutating = time.monotonic(), 0.0
    remote_tips: dict[str, str | None] = {}
    base_environment: dict[str, str] | None = None
    for line in sys.stdin:
        fields = line.split()
        if len(fields) != 4:
            raise ValueError("Invalid pre-push input")
        revision = fields[1]
        policy = (
            load_policy(root)
            if set(revision) == {"0"}
            else pushed_policy(root, revision)
        )
        assert policy is not None
        base = push_base(
            root, policy["base"], fields[2], fields[3], revision, remote_tips
        )
        if set(revision) == {"0"}:
            continue
        resolve_tip = partial(_cached_remote_base, root, policy["base"], remote_tips)
        try:
            enforce_push_challenge(root, revision, fields[2], policy, base, resolve_tip)
        except ValueError as error:
            raise ValueError(with_look_problem(root, revision, base, error)) from error
        passed, earlier = spared(root, revision, base)
        ci = base_leaves_checks_to_ci(root, policy, remote_tips)
        mutates = bool(policy["pre_push_mutation_seconds"]) and not ci
        if passed and not earlier and not (mutates and base is not None):
            continue
        if base_environment is None:
            warn_ssh(root)
            base_environment = snapshot_environment(root)
        environment = base_environment.copy()
        scan_only = ci and not package_in_submodule(root, revision)
        with snapshot(
            root, revision, environment, not scan_only, fields[0]
        ) as checkout:
            target_tip = remote_tips.get(policy["base"]) if ci else None
            if returncode := push_checks(
                checkout, environment, base, ci, passed, target_tip
            ):
                if (number := stop_number(returncode)) is not None:
                    print(stopped_line(number), flush=True)
                return returncode
            if mutates and base is not None:
                limit = policy["pre_push_mutation_seconds"]
                began = time.monotonic()
                cmd = [
                    "mutation",
                    "--base",
                    base,
                    "--in-place",
                    "--seconds",
                    str(limit),
                ]
                run_hard_eng(checkout, cmd, environment)
                mutating += time.monotonic() - began
        warn_push_budget(time.monotonic() - started - mutating, policy)
    print(f"Pre-push verification: {time.monotonic() - started:.2f}s")
    return 0


def worktrees(root: Path) -> list[dict[str, str]]:
    return [
        {(p := f.partition(" "))[0]: p[2] for f in r.split("\0") if f}
        for r in git(root, "worktree", "list", "--porcelain", "-z").split("\0\0")
        if r
    ]


def unchanged_checkout(shipment: Shipment) -> None:
    from worktree_cleanup import checkout_work, kept_groups

    target = shipment.root.resolve()
    index_lock = Path(git(target, "rev-parse", "--git-path", "index.lock").strip())
    if (target / index_lock).exists():
        raise ValueError("Cleanup preserves a task with an active Git index lock")
    if kept := checkout_work(target):
        raise ValueError(
            "Cleanup preserves modified, untracked or ignored work: "
            + ", ".join(kept_groups(kept))
            + ". In that worktree, `git status --ignored --untracked-files=all` lists "
            "each file under those paths. Delete the generated files that nobody "
            "needs and move the others out of the worktree. Copy an edited tracked file "
            "out, then undo its edit. Then run cleanup again."
        )
    if git(target, "rev-parse", "HEAD").strip() != shipment.head_sha:
        raise ValueError("Cleanup preserves commits added after the verified PR")


def cleanup_guard(coordinator: Path, shipment: Shipment) -> None:
    from worktree_cleanup import submodule_work

    target = shipment.root.resolve()
    if common_directory(coordinator) != common_directory(target):
        raise ValueError("Cleanup target is not in the coordinator's repository")
    if Path.cwd().resolve().is_relative_to(target):
        raise ValueError("Run cleanup outside the task's current worktree")
    records = worktrees(coordinator)
    if not records or Path(records[0]["worktree"]).resolve() == target:
        raise ValueError("The main worktree must be preserved")
    matches = [r for r in records if Path(r["worktree"]).resolve() == target]
    if len(matches) != 1 or "locked" in matches[0] or "prunable" in matches[0]:
        raise ValueError("Cleanup needs one available, unlocked task worktree")
    branch = f"refs/heads/{shipment.branch}"
    if matches[0].get("branch") != branch:
        raise ValueError("Cleanup target no longer owns the verified task branch")
    if sum(record.get("branch") == branch for record in records) != 1:
        raise ValueError("Another worktree uses the task branch")
    unchanged_checkout(shipment)
    if kept := submodule_work(target):
        raise ValueError(
            "Cleanup preserves submodule work that no remote holds: "
            + ", ".join(kept)
            + ". In each, check out the recorded commit, push local commits, and "
            "delete or move files and stashes that nobody needs. Then run cleanup again."
        )
    if shipment.branch == shipment.base or not shipment.merged_sha:
        raise ValueError("Cleanup requires a merged task branch, never the base")


def remote_branch(root: Path, remote: str, branch: str) -> str | None:
    lines = git(root, "ls-remote", "--heads", remote, f"refs/heads/{branch}")
    rows = [line.split() for line in lines.splitlines() if line.strip()]
    if not rows:
        return None
    if len(rows) != 1 or len(rows[0]) != 2 or rows[0][1] != f"refs/heads/{branch}":
        raise ValueError("Task remote branch is ambiguous")
    return rows[0][0]


def cleanup(coordinator: Path, shipment: Shipment) -> None:
    cleanup_guard(coordinator, shipment)
    url = git(shipment.root, "remote", "get-url", shipment.remote).strip()
    if url != shipment.remote_url:
        raise ValueError(
            "Cleanup preserves a task whose remote changed after verification"
        )
    push_cmd = ("remote", "get-url", "--push", "--all", shipment.remote)
    if git(shipment.root, *push_cmd).splitlines() != [shipment.remote_url]:
        raise ValueError("Cleanup preserves a task with a different push endpoint")
    remote_head = remote_branch(shipment.root, shipment.remote_url, shipment.branch)
    if remote_head not in (None, shipment.head_sha):
        raise ValueError("Cleanup preserves a remote branch with additional work")
    ref = f"refs/heads/{shipment.branch}"
    if remote_head is not None:
        lease = f"--force-with-lease={ref}:{shipment.head_sha}"
        git(shipment.root, "push", lease, shipment.remote_url, f":{ref}")
        if remote_branch(shipment.root, shipment.remote_url, shipment.branch):
            raise ValueError("Remote branch still exists; local worktree retained")
        print(f"Removed remote task branch {shipment.branch}", flush=True)
    tracking = f"refs/remotes/{shipment.remote}/{shipment.branch}"
    references = git(coordinator, "for-each-ref", "--format=%(refname)", tracking)
    if tracking in references.splitlines():
        git(coordinator, "update-ref", "-d", tracking, shipment.head_sha)
    cleanup_guard(coordinator, shipment)
    from worktree_cleanup import removal_command, stop_stack, tidy

    used = stop_stack(shipment.root, coordinator)
    git(coordinator, *removal_command(shipment.root)[1:])
    print(f"Removed task worktree {shipment.root}", flush=True)
    git(coordinator, "update-ref", "-d", ref, shipment.head_sha)
    print(f"Removed local task branch {shipment.branch}", flush=True)
    tidy(coordinator, shipment.merged_sha or shipment.base, used)
    from temp_budget import remove_old_test_folders

    if note := remove_old_test_folders():
        print(note, flush=True)


def merge(target: Path, plan: Path | None, shipment: Shipment, method: str) -> Shipment:
    """Merge the verified head, then prove the merged revision."""
    from forge import is_gitlab_mr_url

    if is_gitlab_mr_url(shipment.pr_url):
        from gitlab_ship import verify_gitlab

        return merge_gitlab(target, plan, shipment, method, verify_gitlab)
    authorize_merge(shipment.delivery_target)
    found, how = request(shipment.pr_url), SENT
    try:
        if method == "join":
            from join_merge import merge_join

            merge_join(shipment)
        else:
            admin = ["--admin"] if shipment.review_bypass else []
            args = ("pr", "merge", shipment.pr_url, f"--{method}", *admin)
            tail = ("--match-head-commit", shipment.head_sha)
            how = send_merge(
                target, found, shipment.head_sha, lambda: gh(target, *args, *tail)
            )
    except ShippingError as failure:
        from ship_scope import rebase_problem

        if (
            method != "join"
            and _pull(target, *_pr_url(shipment.pr_url)).rebaseable is False
            and (
                problem := rebase_problem(
                    target, shipment.repository, shipment.base, shipment.head_sha
                )
            )
        ):
            raise ShippingError(problem) from failure
        raise
    return prove_merged(target, plan, found, verify, how)


def pass_review(shipment: Shipment) -> None:
    """Print the review line, then leave the record that `ship ready` passed for the merge hook."""
    from ship_scope import review_point, ship_size

    number = int(shipment.pr_url.rsplit("/", 1)[1])
    forget_ship(shipment.root, number)
    verdict = ship_size(shipment.root, review_point(shipment))
    if note := shipping_note(shipment.root, shipment.head_sha, verdict=verdict):
        print(note)
    record_ship(
        shipment.root,
        number,
        shipment.head_sha,
        shipment.method,
        shipment.delivery_target,
    )


@keeping("records")
def run(
    coordinator: Path,
    plan: str | None,
    pr_url: str,
    stage: str,
    worktree: str | None,
    merge_method: str | None,
) -> int:
    from forge import pr_address

    require_stage_options(stage, worktree, merge_method)
    pr_url = pr_address(coordinator, pr_url)
    target = Path(worktree).resolve() if worktree else coordinator.resolve()
    if common_directory(coordinator) != common_directory(target):
        raise ValueError("Shipping target belongs to a different repository")
    plan_path = (target / plan).resolve() if plan else None
    if plan_path is not None and not plan_path.is_relative_to(target):
        raise ValueError("Use the selected task's plan inside its worktree")
    with reading_newer_policy_keys() if stage == "cleanup" else nullcontext():
        shipment, landed = stage_proof(target, plan_path, pr_url, stage, verify)
    if stage in {"ready", "merge"} and not landed:
        if notice := freshness_notice(target, shipment.opened_at, shipment.pr_url):
            print(notice)
        pass_review(shipment)
    if shipment.rule_note:
        print(shipment.rule_note)
    bypassed = shipment.review_bypass
    if stage == "merge" and not landed:
        from update_runner import start_tidy

        try:
            shipment = merge(target, shipment.plan, shipment, shipment.method)
        finally:
            start_tidy(target)
    if stage == "cleanup":
        cleanup(coordinator, shipment)
    revision = shipment.merged_sha or shipment.head_sha
    if bypassed:
        print(
            "Review bypass: only the author can give the required review, so the "
            "merge uses admin rights once every other requirement passes."
        )
    print(f"PASS ship {stage}: {pr_url} at {revision}")
    return 0


if __name__ == "__main__":
    raise SystemExit(post_checkout(Path(sys.argv[1])))
