"""Select regression proofs for a check and collect their results."""

import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from collections.abc import Callable, Collection, Iterator, Sequence
from dataclasses import dataclass, field
from functools import partial
from pathlib import Path, PurePosixPath
from typing import TypedDict, cast
from urllib.parse import unquote, urlparse

import run_recap
from change_size import judged_point
from gate_cache import (
    UNNAMED as UNREADABLE,
)
from gate_cache import (
    digest,
    environment_identity,
    environment_values,
    file_entry,
    listed_files,
    read_entry,
    verdict_code,
    write_entry,
)
from gate_config import Gate, Group, config_groups, parse_config
from gate_schedule import CI_LEAVES, Check
from gate_times import gate_budget, gate_key, known_store
from generated_marks import held_listing, listing_pairs
from plan_order import RegressionCandidate
from process_group import INSTALLS, STOPPED, install_key
from project_files import KEPT, git_folder, is_ci_env, keep, read_project_file
from project_setup import project_scripts
from regression_commands import (
    PY_JUNIT_FILE,
    _python_shell_context,
    _rel_to,
    _resolve_python_venv,
    build_run,
    setup_overlay_paths,
    test_env,
)
from regression_js_dart import BUN_JUNIT_FILE, bun_parts
from regression_red import (
    JS_SUFFIXES,
    SUPPORTED_LANGUAGES,
    NoResult,
    Target,
    _all_test_groups,
    _parent_commit,
    _test_language,
    overlay_paths,
    regression_candidates,
    regression_red_problems,
    run_proof,
    run_targets,
    swift_lock,
    xcode_summary,
)
from regression_reports import (
    UNNAMED,
    UnnamedTest,
    py_source_selector,
    report_names_file,
    resolve_head_node,
)
from regression_swift import XCODE_RESULT_BUNDLE
from retry_forms import PYTEST_FILES
from tool_setup import managed_command
from untrusted_input import jsonc_config

BUN_LOCKS = ("bun.lock", "bun.lockb")
SETTINGS = frozenset(
    {*PYTEST_FILES, *BUN_LOCKS, "uv.lock", "uv.toml", "poetry.lock", "package.json"}
    | {"bunfig.toml", "pubspec.yaml", "pubspec.lock", "build.yaml", "l10n.yaml"}
)
DART_RECORDS = ("package_config.json", "package_graph.json", "build/asset_graph.json")
SYSTEM_PACKAGES = re.compile(r"(?m)^include-system-site-packages\s*=\s*true")
NAMED_VARIABLE = re.compile(r"\$\{?(\w+)")
PINNED = re.compile(r"\d+\.\d+\.\d+(?:[-+][\w.+-]+)?")
BUN_HASH = re.compile(r"sha\d+-[A-Za-z0-9+/]+=*")
START_SCRIPT = re.compile(
    r"(?:#!(?:/bin/|/usr/bin/env )(?:ba)?sh\n)?\n*"
    r"""exec (?:"(/[^"$`\\\n]+)"|(/[A-Za-z0-9_./+@%:,=-]+)) "\$@"\n*"""
)
COMMIT = re.compile(r"[0-9a-f]{40}")
HEX_HASH = re.compile(r"(?:sha256:)?[0-9a-f]{64}")
BUN_LOCK_KEYS = frozenset(
    {"lockfileVersion", "configVersion", "workspaces", "packages", "overrides"}
    | {"trustedDependencies", "patchedDependencies", "catalog", "catalogs"}
)
PYTHON_CODE = frozenset({".py", ".pyi", ".so", ".pyd"})
BUN_CODE = JS_SUFFIXES | {".wasm", ".node"}
TOOL_VARIABLES = tuple(
    f"{tool}_" for tool in ("UV", "PYTEST", "BUN", "NODE", "DART", "FLUTTER", "PUB")
)

NARROW_FLAGS = (
    "--without-dependents",
    "--related-tests",
    "--only-language",
    "--skip-language",
)


def _load_full_cache(key: tuple[Path, str]) -> list[RegressionCandidate] | None:
    try:
        raw = json.loads(key[0].with_name(key[1] + ".full").read_text())
    except (OSError, ValueError):
        return None
    if not isinstance(raw, list):
        return None
    return [
        RegressionCandidate(
            str(p), str(leaf), str(node), frozenset(str(f) for f in files), str(sha)
        )
        for p, leaf, node, files, sha in raw
    ]


def _save_full_cache(
    key: tuple[Path, str], candidates: Sequence[RegressionCandidate]
) -> None:
    path = key[0].with_name(key[1] + ".full")
    path.parent.mkdir(parents=True, exist_ok=True)
    rows = [[c.path, c.leaf, c.node, sorted(c.files), c.fix_sha] for c in candidates]
    path.write_text(json.dumps(rows) + "\n")


def _full_order_candidates(
    root: Path, point: str | None
) -> tuple[list[RegressionCandidate], list[str] | None]:
    if point is None or point == "HEAD":
        return [], None
    held = KEPT.get("references", {}).get(("regression_targets", str(root), point))
    if isinstance(held, list):
        return [c for c in held if isinstance(c, RegressionCandidate)], None
    from branch_cache import kept, passed, scoped, state_key
    from plan_order import order_problem
    from plans import plan_files
    from project_files import keeping

    plain = state_key(root, point, plan_files(root))
    key = plain if passed(plain) else scoped(root, plain)
    if key is not None and passed(key):
        if (cached := _load_full_cache(key)) is not None:
            return cached, None
        with keeping("references"):
            try:
                order_problem(root, point)
            except ValueError as error:
                from plan_parent import fault_entries

                return regression_candidates(root, point), fault_entries(error)
            cands = regression_candidates(root, point)
            held = kept(root, plain)
        if held is not None:
            _save_full_cache(held, cands)
        return cands, None
    return [], None


type PackageReader = Callable[[Path, Group, Gate, str], list[object]]
type TestName = tuple[str, str, str]
type SdkReader = Callable[[Path], list[str]]


class Unnamed(ValueError):
    """An input that the key cannot name."""


def _need(known: object) -> None:
    if not known:
        raise Unnamed


def _program(command: str) -> list[object]:
    found = shutil.which(command)
    if found is None:
        raise Unnamed
    path = Path(found).resolve()
    facts = path.stat()
    return [str(path), facts.st_size, facts.st_mtime_ns]


def _entry(path: Path) -> list[object] | None:
    found = file_entry(path)
    return [*found, path.lstat().st_mode] if found else None


class Covered:
    """The files of the checkout that a key names."""

    def __init__(self, root: Path) -> None:
        self.top = root.resolve()
        self.names = {name for _, name in listing_pairs(held_listing(root) or "")}

    def lists(self, file: Path) -> bool:
        return (
            file.is_relative_to(self.top)
            and file.relative_to(self.top).as_posix() in self.names
        )

    def above(self, home: Path, name: str) -> Path:
        """The nearest folder from the package up to the checkout that holds the file."""
        for folder in (home.resolve(), *home.resolve().parents):
            if folder.is_relative_to(self.top) and (folder / name).is_file():
                return folder
        raise Unnamed

    def folder(
        self, base: Path, path: str, manifest: str, code: frozenset[str] = frozenset()
    ) -> Path:
        """The folder of a path package, when the path is relative and Git lists the manifest and each code file in it."""
        folder = (base / path).resolve()
        _need(not Path(path).is_absolute() and self.lists(folder / manifest))
        for here, folders, files in os.walk(folder):
            folders[:] = [n for n in folders if n != "node_modules" and n[0] != "."]
            links = [n for n in folders if Path(here, n).is_symlink()]
            wanted = [*links, *(n for n in files if Path(n).suffix in code)]
            _need(all(self.lists(Path(here, name).resolve()) for name in wanted))
        return folder


def _uv_paths(covered: Covered, home: Path) -> set[Path]:
    """The path packages of a `uv.lock` in which each other entry is a pinned registry entry."""
    base = covered.above(home, "uv.lock")
    paths: set[Path] = set()
    for entry in tomllib.loads((base / "uv.lock").read_text())["package"]:
        [(kind, place)] = entry["source"].items()
        if kind in {"editable", "virtual"}:
            paths.add(covered.folder(base, place, "pyproject.toml", PYTHON_CODE))
            continue
        files = [*entry.get("wheels", []), *filter(None, [entry.get("sdist")])]
        _need(kind == "registry" and entry["version"] and files)
        _need(all(HEX_HASH.fullmatch(file["hash"]) for file in files))
    return paths


def _python_links(site: Path) -> Iterator[Path]:
    """Each folder that an installed package links to; an `import` line counts only in a file that an installed package records."""
    recorded = {
        line.split(",", 1)[0]
        for record in site.glob("*.dist-info/RECORD")
        for line in record.read_text().splitlines()
    }
    for pth in site.glob("*.pth"):
        for line in filter(None, map(str.strip, pth.read_text().splitlines())):
            if line.startswith(("import ", "import\t")):
                _need(pth.name in recorded)
            elif not line.startswith("#"):
                yield (site / line).resolve()
    for info in site.glob("*.dist-info/direct_url.json"):
        data = json.loads(info.read_text())
        _need(data["dir_info"]["editable"] is True)
        yield Path(unquote(urlparse(data["url"]).path)).resolve()


def _python_packages(root: Path, group: Group, gate: Gate, path: str) -> list[object]:
    home = root / group["path"]
    rel = _rel_to(path, group["path"])
    context = _python_shell_context(
        gate["command"], home, rel, test_env(), repo_root=root, gate=gate
    )
    if context is None:
        raise Unnamed
    shell_env, _, cwd, tokens, at, _, _ = context
    launcher, named = tokens[: at + 1], shell_env.get("UV_PROJECT_ENVIRONMENT")
    _need(Path(launcher[0]).name != "poetry")
    env = {**test_env(), **shell_env}
    venv = _resolve_python_venv(root, home, cwd, launcher, env, named)
    if venv is None:
        raise Unnamed
    config = (venv / "pyvenv.cfg").read_text()
    python = _program(str(venv / "bin/python"))
    _need(not SYSTEM_PACKAGES.search(config))
    inside = (*_uv_paths(Covered(root), home), venv.resolve())
    sites = sorted(venv.glob("lib/python*/site-packages"))
    for link in (link for site in sites for link in _python_links(site)):
        _need(any(map(link.is_relative_to, inside)))
    known = [environment_identity(site, digest(config, python)) for site in sites]
    _need(known and None not in known)
    return [*known]


def _bun_lock(covered: Covered, base: Path) -> tuple[set[Path], set[Path]]:
    """The folders that a `bun.lock` installs for, and its path packages; each other entry is a pinned registry entry."""
    _need(not (base / "bun.lockb").exists())
    lock = cast(
        dict[str, dict[str, list[str]]],
        jsonc_config("bun.lock", (base / "bun.lock").read_text()),
    )
    _need(lock.keys() <= BUN_LOCK_KEYS)
    paths: set[Path] = set()
    for entry in lock["packages"].values():
        place = entry[0].rpartition("@")[2]
        if place.startswith("workspace:") and len(entry) == 1:
            folder = place.removeprefix("workspace:")
            paths.add(covered.folder(base, folder, "package.json", BUN_CODE))
        else:
            _need(len(entry) == 4 and PINNED.fullmatch(place))
            _need(BUN_HASH.fullmatch(entry[3]))
    return {(base / name).resolve() for name in lock["workspaces"]}, paths


def _installed(
    modules: str, stores: Sequence[Path], paths: Collection[Path]
) -> Iterator[object]:
    """Each package in a `node_modules` folder with the time of its install; a link must reach a path package of the lock or an installed package."""
    if not os.path.isdir(modules):
        return
    with os.scandir(modules) as entries:
        for entry in sorted(entries, key=lambda found: found.name):
            if entry.name == ".bun":
                for kept in sorted(os.listdir(entry.path)):
                    shared = "" if kept == "node_modules" else "node_modules"
                    yield kept
                    place = os.path.join(entry.path, kept, shared)
                    yield from _installed(place, stores, ())
            elif entry.name == ".bin":
                yield from _installed(entry.path, stores, ())
            elif entry.is_symlink():
                reached = Path(entry.path).resolve()
                _need(reached in paths or any(map(reached.is_relative_to, stores)))
                yield entry.name, os.readlink(entry.path)
            elif entry.name[0] == "@":
                yield from _installed(entry.path, stores, paths)
            elif entry.name[0] != "." and entry.is_dir():
                yield entry.name, entry.stat().st_mtime_ns
                nested = os.path.join(entry.path, "node_modules")
                yield from _installed(nested, stores, ())


def _bun_packages(root: Path, group: Group, gate: Gate) -> list[object]:
    home, covered = root / group["path"], Covered(root)
    folder = bun_parts(gate["command"], home)[2]
    homes = dict.fromkeys(
        above
        for start in (folder.resolve(), home.resolve())
        for above in (start, *start.parents)
        if above.is_relative_to(covered.top)
    )
    bases = [h for h in homes if any((h / name).exists() for name in BUN_LOCKS)]
    locks = [_bun_lock(covered, base) for base in bases]
    owned = {owned for owners, _ in locks for owned in owners}
    paths = {path for _, found in locks for path in found}
    modules = [h / "node_modules" for h in homes if (h / "node_modules").is_dir()]
    _need(folder.resolve() in owned and all(m.parent in owned for m in modules))
    stores = [base / "node_modules" for base in bases]
    bun = managed_command(["bun"], folder)[0]
    if CI_LEAVES.is_set():
        from bun_reach import pinned_bun

        bun = str(pinned_bun()[1] / "bun")
    patches = [file_entry(h / str(patch)) for h in homes for patch in _patches(h)]
    found = [entry for m in modules for entry in _installed(str(m), stores, paths)]
    return [_program(bun), patches, found]


def _patches(home: Path) -> list[object]:
    if not (home / "package.json").is_file():
        return []
    patched = read_project_file(home / "package.json").get("patchedDependencies")
    return sorted(patched.values()) if isinstance(patched, dict) else []


class DartSource(TypedDict):
    path: str
    relative: bool
    sha256: str


class DartEntry(TypedDict):
    source: str
    version: str
    description: DartSource


def _dart_packages(
    root: Path, group: Group, gate: Gate, sdk: SdkReader
) -> list[object]:
    """Each entry of the lock is a pinned hosted package, a path package or a package of a named Flutter SDK, and each installed record agrees with the lock."""
    home, command = root / group["path"], " ".join(gate["command"])
    covered = Covered(root)
    base = covered.above(home, ".dart_tool/package_config.json")
    lock = _pub_lock(base / "pubspec.lock")
    config = json.loads((base / ".dart_tool/package_config.json").read_text())
    records = {r["name"]: unquote(r["rootUri"]) for r in config["packages"]}
    _need("chrome" not in command and lock.keys() <= records.keys())
    of_sdk = {name for name, entry in lock.items() if entry["source"] == "sdk"}
    for name in records.keys() - of_sdk:
        _dart_record(covered, base, name, records[name], lock.get(name))
    facts = [""]
    if of_sdk:
        place = unquote(config["flutterRoot"])
        for name in of_sdk:
            _need(lock[name]["description"] == "flutter")
            folders = (f"{place}/packages/{name}", f"{place}/bin/cache/pkg/{name}")
            _need(records[name] in folders)
        _need(place.startswith("file:///"))
        found = place.removeprefix("file://")
        facts = [found, *sdk(Path(found))]
    return [*facts]


def _dart_program(root: Path, check: Check, test: TestName, sdk: str) -> list[object]:
    """The program that the test run starts, from the one builder of its command; for a project with SDK packages it is proved to be the SDK of the record."""
    built = build_run(root, root, *check, *test)
    if built is None:
        raise Unnamed
    (program, *_), env, _ = built
    folders, here = os.get_exec_path(env), str(root.resolve())
    _need(all(map(os.path.isabs, [program, *folders])))
    # The run in the pre-fix tree gets that tree's path in place of this one.
    moved = folders != os.get_exec_path() and any(here in f for f in folders)
    _need(not moved)
    _need(not sdk or _starts_sdk(Path(program), Path(sdk).resolve()))
    return _program(program)


def _starts_sdk(program: Path, root: Path) -> bool:
    """The program is the SDK's own file, or a script whose only command starts that file."""
    if program.resolve() == root / "bin" / program.name:
        return True
    text = "" if program.is_symlink() else program.read_bytes().decode()
    start = START_SCRIPT.fullmatch(text)
    if start is None:
        return False
    named = Path(start[1] or start[2])
    in_bin = named.parts[-2:] == ("bin", program.name)
    return in_bin and named.parent.parent.resolve() == root


def _dart_record(
    covered: Covered, base: Path, name: str, uri: str, entry: DartEntry | None
) -> None:
    if entry is not None and entry["source"] == "hosted":
        _need(PINNED.fullmatch(entry["version"]))
        _need(HEX_HASH.fullmatch(entry["description"]["sha256"]))
        *_, hosted, _, installed = uri.rstrip("/").split("/")
        _need((hosted, installed) == ("hosted", f"{name}-{entry['version']}"))
        return
    folder = covered.folder(base / ".dart_tool", uri, "pubspec.yaml")
    if entry is not None:
        place = entry["description"]
        _need(entry["source"] == "path" and place["relative"] is True)
        _need((base / place["path"]).resolve() == folder)


def _flutter_sdk(root: Path) -> list[str]:
    """The version and revision in the file that Flutter's own tool reads; Flutter renews that file only at its next start, so the revision must also be the commit of the SDK's checkout."""
    facts = json.loads((root / "bin/cache/flutter.version.json").read_text())
    version, revision = facts["frameworkVersion"], facts["frameworkRevision"]
    _need(PINNED.fullmatch(version) and COMMIT.fullmatch(revision))
    _need(_checked_out(root) == revision)
    return [version, revision]


def _checked_out(root: Path) -> str:
    """The commit of a checkout, read from Git's own files."""
    from forge import common_folder

    head = (git_folder(root) / "HEAD").read_text().strip()
    if not head.startswith("ref: "):
        return head
    branch, common = head.removeprefix("ref: "), common_folder(root)
    if (common / branch).is_file():
        return (common / branch).read_text().strip()
    packed = map(str.split, (common / "packed-refs").read_text().splitlines())
    return {words[1]: words[0] for words in packed if len(words) == 2}[branch]


def _held_sdk(root: Path) -> list[str]:
    return keep("references", ("flutter sdk", str(root)), partial(_flutter_sdk, root))


def _pub_lock(path: Path) -> dict[str, DartEntry]:
    try:
        import yaml
    except ImportError:
        raise Unnamed from None
    try:
        return yaml.safe_load(path.read_text())["packages"]
    except yaml.YAMLError:
        raise Unnamed from None


def _packages(
    root: Path, group: Group, gate: Gate, path: str, sdk: SdkReader = _flutter_sdk
) -> list[object]:
    """What the test run takes from the installed tools and packages; `Unnamed` when a part of it is not of a known form."""
    language = group.get("language")
    if language == "python":
        return _python_packages(root, group, gate, path)
    if language == "javascript":
        return _bun_packages(root, group, gate)
    _need(language == "dart")
    return _dart_packages(root, group, gate, sdk)


def _held_packages(root: Path, group: Group, gate: Gate, path: str) -> list[object]:
    """The packages as this check first read them, for every key but the one that proves that a run changed nothing."""
    test = path if group.get("language") == "python" else ""
    key = ("packages", str(root), group["path"], json.dumps(gate), test)
    read = partial(_packages, root, group, gate, path, _held_sdk)
    return keep("references", key, read)


def _dart_files(root: Path) -> Iterator[Path]:
    """Each file that the generator rules compare with the pre-fix tree, also when Git ignores it."""
    for folder, folders, names in os.walk(root):
        folders[:] = [n for n in folders if n != "node_modules" and n[0] != "."]
        for name in names:
            if name in SETTINGS or name.endswith((".dart", ".arb")):
                yield Path(folder, name)
        if "pubspec.yaml" in names:
            yield from (Path(folder, ".dart_tool", record) for record in DART_RECORDS)


def _settings(root: Path, checks: Sequence[tuple[Check, str]]) -> list[object]:
    """Each settings, lock and generator file that a proof reads outside its own tree: in the folders from its test and its package up to the top of the disk."""
    paths: set[Path] = set()
    for (group, gate), test in checks:
        for start in ((root / test).parent, root / group["path"]):
            folders = (start.resolve(), *start.resolve().parents)
            paths.update(folder / name for folder in folders for name in SETTINGS)
        paths.update(root / name for name in setup_overlay_paths(root, group, gate))
        if group.get("language") == "dart":
            paths.update(_dart_files(root.resolve()))
    top = root.resolve()
    return [
        (os.path.relpath(path, top), entry)
        for path in sorted(paths)
        if (entry := file_entry(path)) is not None
    ]


def _environment(root: Path, group: Group, gate: Gate) -> list[tuple[str, str]]:
    """The variables of the test tools and those that the gate's own command names."""
    homes = {root / group["path"]}
    if group.get("language") == "javascript":
        homes.add(bun_parts(gate["command"], root / group["path"])[2])
    scripts = [text for home in homes for text in project_scripts(home).values()]
    text = " ".join([*gate["command"], *map(str, scripts)])
    return environment_values("PYTHON", *TOOL_VARIABLES, *NAMED_VARIABLE.findall(text))


def _inputs(
    root: Path, checks: Sequence[tuple[Check, TestName]], packages: PackageReader
) -> list[object]:
    installed = [packages(root, *check, test[0]) for check, test in checks]
    return [
        verdict_code(),
        platform.system(),
        platform.machine(),
        installed,
        [
            _dart_program(root, check, test, str(found[0]))
            for (check, test), found in zip(checks, installed, strict=True)
            if check[0].get("language") == "dart"
        ],
        _settings(root, [(check, test[0]) for check, test in checks]),
        [
            (
                group["path"],
                group.get("language"),
                gate,
                _environment(root, group, gate),
            )
            for (group, gate), _ in checks
        ],
    ]


def _proof_key(
    root: Path,
    pre_fix: str,
    items: list[Target],
    packages: PackageReader = _held_packages,
) -> str | None:
    """A digest of everything that can change the result of these proofs, made with no process start of its own; None when an input has no name."""
    try:
        checks = [((i.group, i.gate), (i.path, i.name, i.node)) for i in items]
        inputs = _inputs(root, checks, packages)
        return digest(
            "proof",
            inputs,
            pre_fix,
            [
                (status, rel, None if status == "D" else _entry(root / rel))
                for status, rel in overlay_paths(root, pre_fix, items)
            ],
            [
                (i.path, i.name, i.node, sorted(i.files), i.on_missing is None)
                for i in items
            ],
            [(_entry(root / i.path), i.fix_sha) for i in items if i.path in i.files],
        )
    except UNREADABLE:
        return None


def _kept_proof(
    root: Path,
    tally: run_recap.Tally,
    pre_fix: str,
    items: list[Target],
    run: Callable[[], list[str]],
) -> list[str]:
    """Run the proofs of one tree, or take their result from an earlier check with the same inputs; only proofs that all passed are kept."""
    folder = known_store(root)
    if folder is None or (key := _proof_key(root, pre_fix, items)) is None:
        return run()
    path = folder / f"proof-{key}.json"
    if read_entry(path, key) is not None:
        tally.kept += len(items)
        return []
    ran = tally.ran
    problems = run()
    proved = not problems and tally.ran == ran and not STOPPED.is_set()
    if proved and _proof_key(root, pre_fix, items, _packages) == key:
        write_entry(path, {"key": key})
    return problems


def _checkout(root: Path) -> str | None:
    """Every file that Git lists but the plans, with the commit of each submodule, from the listing that this check already holds; None when it holds none."""
    from plans import is_plan_path

    held = held_listing(root)
    if held is None:
        return None
    listed = [(facts, name) for facts, name in listing_pairs(held) if name]
    names = {name for _, name in listed if not is_plan_path(Path(name))}
    files, _ = listed_files(root, sorted(names))
    links = sorted({pair for pair in listed if " 160000 " in pair[0]})
    return digest(sorted(files.items()), links)


@dataclass
class Heads:
    """The tests that passed at the head, kept while the whole checkout is the same."""

    root: Path
    folder: Path | None
    checkout: str | None = None
    fresh: dict[str, str] = field(default_factory=dict)

    def key(self, owner: Check, cand: RegressionCandidate) -> str | None:
        try:
            test = (cand.path, cand.leaf, cand.node)
            inputs = _inputs(self.root, [(owner, test)], _held_packages)
            self.checkout = self.checkout or _checkout(self.root)
            if self.checkout is None:
                return None
            return digest(
                "head", inputs, self.checkout, cand.path, cand.leaf, cand.node
            )
        except UNREADABLE:
            return None

    def node(
        self, owner: Check, cand: RegressionCandidate, run: Callable[[], str | None]
    ) -> str | None:
        if self.folder is None or (key := self.key(owner, cand)) is None:
            return run()
        entry = read_entry(self.folder / f"head-{key}.json", key) or {}
        if isinstance(node := entry.get("node"), str):
            return node
        if node := run():
            self.fresh[key] = node
        return node

    def save(self) -> None:
        if self.folder and self.fresh and _checkout(self.root) == self.checkout:
            for key, node in self.fresh.items():
                entry: dict[str, object] = {"key": key, "node": node}
                write_entry(self.folder / f"head-{key}.json", entry)


class NeedsXcode(Exception):
    """Only macOS can run an Xcode test."""


def _head_node(
    root: Path,
    group: Group,
    gate: Gate,
    cand: RegressionCandidate,
    scratch: Path,
    timeout: float,
) -> str | None:
    lang = group.get("language")
    node = cand.node
    if lang == "python":
        selector = py_source_selector(root / cand.path, node)
        if selector is None:
            return None
        node = selector
    built = build_run(
        root, root, group, gate, cand.path, cand.leaf, node, scratch=scratch
    )
    if built is None:
        return None
    cmd, env, cwd = built
    report = scratch / (BUN_JUNIT_FILE if lang == "javascript" else PY_JUNIT_FILE)
    xcode = lang == "swift" and "xcodebuild" in " ".join(cmd)
    if xcode and sys.platform != "darwin":
        raise NeedsXcode
    if lang == "swift" and not xcode:
        cmd.extend(["--xunit-output", str(report)])
    ran = run_proof(
        cmd, cwd, env, timeout, scratch / XCODE_RESULT_BUNDLE if xcode else report, lang
    )
    check: Gate = {
        **gate,
        "command": cmd,
        "report": {**gate.get("report", {}), "tests": str(report)},
    }
    if lang == "dart":
        report.write_text(ran.stdout)
    if xcode:
        summary = xcode_summary(scratch / XCODE_RESULT_BUNDLE, cwd, env, timeout)
        if summary.returncode:
            raise UnnamedTest
        check["report"]["type"] = "xcode-tests"
        report.write_text(summary.stdout)
    resolved = resolve_head_node(root, group, check, cand.path, node, cwd=cwd)
    return None if ran.returncode else resolved


def _head_target(
    root: Path,
    owner: Check,
    cand: RegressionCandidate,
    timeout: float,
    tally: run_recap.Tally,
    heads: Heads,
) -> Target | str:
    group, gate = owner
    name = f"`{cand.path}::{cand.node}`"
    if swift_lock(group, cand.files):
        return f"{name}: {run_recap.SWIFT_LOCK}."
    try:
        with tempfile.TemporaryDirectory(prefix="hard-eng-head-") as directory:
            scratch = Path(directory)
            run = partial(_head_node, root, group, gate, cand, scratch, timeout)
            node = heads.node(owner, cand, run)
    except (subprocess.TimeoutExpired, OSError):
        node = None
    if node is None:
        return (
            f"{name} fails at the head, so it cannot prove the fix; "
            "make it pass at the head first."
        )
    parent = _parent_commit(root, cand.fix_sha)
    if parent is None:
        return f"{name}: {run_recap.no_parent(cand.fix_sha)}."

    def missing(detail: str) -> None:
        tally.owe(f"its tests gate {gate_key(group, gate, None)} {detail}", cand)
        tally.ran -= 1

    return Target(
        cand.path,
        cand.leaf,
        node,
        cand.files,
        parent,
        group,
        gate,
        cand.fix_sha,
        missing,
    )


def _ci_owners(
    root: Path, gates: list[Check], path: str, since: float | None
) -> list[Check]:
    language = _test_language(path)
    if language is None:
        return []
    languages = {"javascript", "deno"} if language == "javascript" else {language}
    rel = PurePosixPath(path)
    candidates = [
        (group, gate)
        for group, gate in gates
        if group.get("language") in languages and rel.is_relative_to(group["path"])
    ]
    depth = max((len(PurePosixPath(g["path"]).parts) for g, _ in candidates), default=0)
    nearest = [
        (g, t) for g, t in candidates if len(PurePosixPath(g["path"]).parts) == depth
    ]
    if len(nearest) > 1 and since is not None:
        found: list[Check] = []
        for group, gate in nearest:
            match = report_names_file(root, group, gate, path, since)
            if match is None:
                return nearest
            if match:
                found.append((group, gate))
        if len(found) == 1:
            return found
    return nearest


def _ci_target(
    root: Path,
    gates: list[Check],
    cand: RegressionCandidate,
    timeout: float,
    tally: run_recap.Tally,
    since: float | None,
    heads: Heads,
) -> Target | str | None:
    owners = _ci_owners(root, gates, cand.path, since)
    name = f"`{cand.path}::{cand.node}`"
    if not owners:
        return f"{name}: {run_recap.NO_OWNER}."
    if len(owners) > 1:
        keys = ", ".join(gate_key(g, t, None) for g, t in owners)
        tally.owe(
            f"no single report from this check identifies its tests gate among {keys}",
            cand,
        )
        return None
    group, gate = owners[0]
    if group.get("language") not in SUPPORTED_LANGUAGES:
        tally.owe(run_recap.blocked("language", group, gate), cand)
        return None
    if INSTALLS.get(install_key(group)) is False:
        return f"{name}: {run_recap.blocked('install', group, gate)}."
    key = gate_key(group, gate, None)
    try:
        return _head_target(root, owners[0], cand, timeout, tally, heads)
    except NeedsXcode:
        tally.owe(f"its tests gate {key} needs Xcode on macOS", cand)
    except UnnamedTest:
        tally.owe(f"its tests gate {key} at the head: {UNNAMED}", cand)
    except NoResult as error:
        tally.owe(f"its tests gate {key} gave no result at the head {error}", cand)
    return None


def _ci_proofs(
    root: Path,
    candidates: list[RegressionCandidate],
    tally: run_recap.Tally,
    since: float | None,
) -> list[str]:
    config = root / "hard-eng.gates.json"
    gates = _all_test_groups(config_groups(parse_config(config.read_text())))
    timeout = gate_budget(root)
    targets: list[Target] = []
    problems: list[str] = []
    heads = Heads(root, known_store(root))
    for cand in dict.fromkeys(candidates):
        result = _ci_target(root, gates, cand, timeout, tally, since, heads)
        if isinstance(result, str):
            print(f"FAIL {result}", flush=True)
            problems.append(result)
        elif result is not None:
            targets.append(result)
    heads.save()
    tally.ran = len(targets) + len(problems)
    return problems + run_targets(root, targets, partial(_kept_proof, root, tally))


def _lockfile_failed(groups: list[Group], failed: set[str]) -> bool:
    return any(
        gate_key(g, gt, None) in failed
        for g in groups
        for gt in g["checks"]
        if gt.get("role") == "lockfiles"
    )


def check_regressions(
    root: Path,
    base: str | None,
    groups: list[Group],
    failed_gates: Sequence[str],
    shard: str | None,
    since: float | None = None,
) -> list[str]:
    """Full-check/CI entry point called from `process_group.finish_check` after scope gating."""
    if shard == "merge" or STOPPED.is_set():
        return []
    cut = 2 if os.environ.get("CI") or is_ci_env() else 4
    if any(arg.startswith(NARROW_FLAGS[:cut]) for arg in sys.argv[1:]):
        return []
    point = base or judged_point(root)
    cands, faults = _full_order_candidates(root, point)
    if faults and CI_LEAVES.is_set():
        order_err = "; ".join(faults)
        print(f"FAIL {order_err}", flush=True)
        return [order_err]
    for fault in faults or ():
        print(f"FAIL {fault}", flush=True)
    tally = run_recap.Tally()
    if cands and CI_LEAVES.is_set():
        if _lockfile_failed(groups, set(failed_gates)):
            for cand in cands:
                tally.owe(run_recap.LOCKFILE, cand)
            tally.report(0)
            return []
        problems = _ci_proofs(root, cands, tally, since)
    else:
        problems = regression_red_problems(
            root,
            point,
            groups,
            failed_gates,
            shard=shard,
            installs=INSTALLS,
            candidates=cands,
            since=since,
            tally=tally,
            kept=partial(_kept_proof, root, tally),
        )
    tally.report(len(problems))
    return [*faults, *problems] if faults else problems
