"""What a kept proof takes from the installed packages; no key when a part has no known form."""

import json
import os
import re
import shutil
import tomllib
from collections.abc import Callable, Collection, Iterator
from functools import partial
from pathlib import Path
from typing import TypedDict, cast
from urllib.parse import unquote, urlparse

from gate_cache import digest, environment_identity, file_entry
from gate_config import Gate, Group
from gate_schedule import CI_LEAVES
from generated_marks import held_listing, listing_pairs
from project_files import git_folder, keep, read_project_file
from regression_commands import (
    _python_shell_context,
    _rel_to,
    test_env,
)
from regression_js_dart import bun_parts
from regression_red import JS_SUFFIXES
from tool_setup import managed_command
from untrusted_input import jsonc_config

BUN_LOCKS = ("bun.lock", "bun.lockb")


SYSTEM_PACKAGES = re.compile(r"(?m)^include-system-site-packages\s*=\s*true")


PINNED = re.compile(r"\d+\.\d+\.\d+(?:[-+][\w.+-]+)?")


BUN_HASH = re.compile(r"sha\d+-[A-Za-z0-9+/]+=*")


UV_RUN = re.compile(
    r"uv run(?: --(?:no-sync|frozen|locked|offline|quiet|all-groups|all-extras"
    r"|(?:group|extra)[ =][\w.-]+))*(?: python -m)? pytest"
)
UV_ELSEWHERE = ("UV_PROJECT", "UV_WORKING_DIR", "UV_ISOLATED", "UV_NO_PROJECT")
COMMIT = re.compile(r"[0-9a-f]{40}")


HEX_HASH = re.compile(r"(?:sha256:)?[0-9a-f]{64}")


BUN_LOCK_KEYS = frozenset(
    {"lockfileVersion", "configVersion", "workspaces", "packages", "overrides"}
    | {"trustedDependencies", "patchedDependencies", "catalog", "catalogs"}
)


PYTHON_CODE = frozenset({".py", ".pyi", ".so", ".pyd"})


BUN_CODE = JS_SUFFIXES | {".wasm", ".node"}


type PackageReader = Callable[[Path, Group, Gate, str], list[object]]


type SdkReader = Callable[[Path], list[str]]


type BunInstall = tuple[set[Path], list[object]]


type BunReader = Callable[[Path, Path], BunInstall]


class Unnamed(ValueError):
    """An input that the key cannot name."""


def _need(known: object) -> None:
    if not known:
        raise Unnamed


def _program(command: str) -> list[object]:
    _need(all(map(os.path.isabs, os.get_exec_path())))
    found = shutil.which(command)
    if found is None:
        raise Unnamed
    path = Path(found).resolve()
    facts = path.stat()
    return [str(path), facts.st_size, facts.st_mtime_ns]


class Covered:
    """The files of the checkout that a key names."""

    def __init__(self, root: Path) -> None:
        _need(root.is_absolute())
        self.given, self.top = Path(os.path.normpath(root)), root.resolve()
        self.names = {name for _, name in listing_pairs(held_listing(root) or "")}
        self.packages: set[Path] = set()
        self.modules: set[Path] = set()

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

    def real(self, path: Path) -> Path:
        """This folder of the checkout, when its path is absolute and no part of it is a link."""
        place = Path(os.path.normpath(path))
        if place.is_relative_to(self.given):
            place = self.top / place.relative_to(self.given)
        _need(place.is_relative_to(self.top) and place.is_dir())
        _need(path.resolve() == place)
        return place

    def walk(self, folder: Path) -> Iterator[tuple[str, list[str], list[str]]]:
        """Each folder with its files, but dot folders and `node_modules`, whose places it keeps."""
        for here, folders, files in os.walk(folder):
            if "node_modules" in (*folders, *files):
                self.modules.add(Path(here))
            folders[:] = [n for n in folders if n != "node_modules" and n[0] != "."]
            yield here, folders, files

    def folder(
        self, base: Path, path: str, manifest: str, code: frozenset[str] = frozenset()
    ) -> Path:
        """The folder of a path package, when the path is relative and Git lists the manifest and each code file in it."""
        folder = (base / path).resolve()
        _need(not Path(path).is_absolute() and self.lists(folder / manifest))
        for here, folders, files in self.walk(folder):
            links = [n for n in folders if Path(here, n).is_symlink()]
            wanted = [*links, *(n for n in files if Path(n).suffix in code)]
            _need(all(self.lists(Path(here, name).resolve()) for name in wanted))
            self.packages.update((Path(here), *(Path(here, name) for name in wanted)))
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
        place = Path(unquote(urlparse(data["url"]).path))
        _need(place.is_absolute())
        yield place.resolve()


def _default_environment(covered: Covered, home: Path, path: str, gate: Gate) -> Path:
    """The real `.venv` folder of the package, when neither the command nor a variable names another one."""
    shell = _python_shell_context(
        gate["command"], home, path, test_env(), repo_root=covered.given, gate=gate
    )
    if shell is None:
        raise Unnamed
    own, _, folder, words, at, _, ran_more = shell
    _need(UV_RUN.fullmatch(" ".join(words[: at + 1])))
    _need(folder == home and not ran_more)
    for env in (test_env(), own):
        _need(not any(map(env.get, UV_ELSEWHERE)))
        named = home / (env.get("UV_PROJECT_ENVIRONMENT") or ".venv")
        _need(named in (home / ".venv", home.resolve() / ".venv"))
    return covered.real(home / ".venv")


def _python_packages(root: Path, group: Group, gate: Gate, path: str) -> list[object]:
    covered, home = Covered(root), root / group["path"]
    venv = _default_environment(covered, home, _rel_to(path, group["path"]), gate)
    config = (venv / "pyvenv.cfg").read_text()
    python = _program(str(venv / "bin/python"))
    _need(not SYSTEM_PACKAGES.search(config))
    inside = (*_uv_paths(covered, home), venv)
    sites = [covered.real(s) for s in sorted(venv.glob("lib/python*/site-packages"))]
    for link in (link for site in sites for link in _python_links(site)):
        _need(any(map(link.is_relative_to, inside)))
    folders = (covered.real(venv / "bin"), *sites)
    linked = [e.resolve() for f in folders for e in f.iterdir() if e.is_symlink()]
    interpreter = (venv / "bin/python").resolve()
    _need(all(e == interpreter or e.is_relative_to(venv) for e in linked))
    known = [environment_identity(site, digest(config, python)) for site in sites]
    _need(known and None not in known)
    return [*known]


def _bun_lock(covered: Covered, base: Path) -> set[Path]:
    """The folders that a `bun.lock` installs for, each other than its own covered by the key; each other entry is a pinned registry entry."""
    _need(not (base / "bun.lockb").exists())
    lock = cast(
        dict[str, dict[str, list[str]]],
        jsonc_config("bun.lock", (base / "bun.lock").read_text()),
    )
    _need(lock.keys() <= BUN_LOCK_KEYS)
    names = {name for name in lock["workspaces"] if name}
    for entry in lock["packages"].values():
        place = entry[0].rpartition("@")[2]
        if place.startswith("workspace:") and len(entry) == 1:
            names.add(place.removeprefix("workspace:"))
        else:
            _need(len(entry) == 4 and PINNED.fullmatch(place))
            _need(BUN_HASH.fullmatch(entry[3]))
    for name in names:
        covered.real(base / name)
    return {
        base,
        *(covered.folder(base, name, "package.json", BUN_CODE) for name in names),
    }


def _in_store(reached: Path, stores: Collection[Path]) -> bool:
    """The path lies in a part of a `node_modules` folder that the key names."""
    inside = [reached.relative_to(s).parts for s in stores if reached.is_relative_to(s)]
    return any(parts and (parts[0] == ".bun" or parts[0][0] != ".") for parts in inside)


def _installed(
    modules: str, stores: Collection[Path], paths: Collection[Path]
) -> Iterator[object]:
    """Each package in a real `node_modules` folder with the time of its install; a link must reach a part of a path package that the key names, or an installed package."""
    _need(not os.path.islink(modules))
    if not os.path.exists(modules):
        return
    with os.scandir(modules) as entries:
        for entry in sorted(entries, key=lambda found: found.name):
            if entry.is_symlink():
                reached = Path(entry.path).resolve()
                _need(entry.name[0] != ".")
                _need(reached in paths or _in_store(reached, stores))
                yield entry.name, os.readlink(entry.path)
                continue
            _need(entry.is_dir())
            if entry.name == ".bun":
                for kept in sorted(os.listdir(entry.path)):
                    shared = "" if kept == "node_modules" else "node_modules"
                    yield kept
                    place = os.path.join(entry.path, kept)
                    _need(not os.path.islink(place))
                    yield from _installed(os.path.join(place, shared), stores, ())
            elif entry.name == ".bin":
                yield from _installed(entry.path, stores, ())
            elif entry.name[0] == "@":
                yield from _installed(entry.path, stores, paths)
            else:
                yield entry.name, entry.stat().st_mtime_ns
                nested = os.path.join(entry.path, "node_modules")
                yield from _installed(nested, stores, ())


def _bun_install(root: Path, base: Path) -> BunInstall:
    """The workspaces of the lock in this folder, and what each `node_modules` holds for them; one at any other place must belong to a lock of its own."""
    covered = Covered(root)
    spaces = _bun_lock(covered, base)
    for _ in covered.walk(base):
        pass
    stores, found = [space / "node_modules" for space in sorted(spaces)], list[object]()
    for modules in stores:
        found.append(os.path.relpath(modules, base))
        found.extend(_installed(str(modules), stores, covered.packages))
    for other in sorted(covered.modules - spaces):
        if other not in spaces:
            more, inner = _bun_install(root, other)
            spaces |= more
            found.append(inner)
    return spaces, found


def _held_install(root: Path, base: Path) -> BunInstall:
    key = ("bun install", str(root), str(base))
    return keep("references", key, partial(_bun_install, root, base))


def _bun_packages(
    root: Path, group: Group, gate: Gate, install: BunReader
) -> list[object]:
    home, top = root / group["path"], root.resolve()
    folder = bun_parts(gate["command"], home)[2]

    def above(*starts: Path) -> list[Path]:
        folders = (f for start in starts for f in (start, *start.parents))
        return [f for f in dict.fromkeys(folders) if f.is_relative_to(top)]

    homes = above(folder.resolve(), home.resolve())
    bases = [h for h in homes if any((h / name).exists() for name in BUN_LOCKS)]
    installs = [install(root, base) for base in bases]
    owned = {space for spaces, _ in installs for space in spaces}
    held = {h for h in above(*homes, *owned) if os.path.lexists(h / "node_modules")}
    _need(folder.resolve() in owned and held <= owned)
    bun = managed_command(["bun"], folder)[0]
    if CI_LEAVES.is_set():
        from bun_reach import pinned_bun

        bun = str(pinned_bun()[1] / "bun")
    patches = [file_entry(h / str(patch)) for h in homes for patch in _patches(h)]
    return [_program(bun), patches, [found for _, found in installs]]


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
    covered.real(base / ".dart_tool")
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


def _dart_record(
    covered: Covered, base: Path, name: str, uri: str, entry: DartEntry | None
) -> None:
    if entry is not None and entry["source"] == "hosted":
        _need(PINNED.fullmatch(entry["version"]))
        _need(HEX_HASH.fullmatch(entry["description"]["sha256"]))
        *_, hosted, _, installed = uri.rstrip("/").split("/")
        _need((hosted, installed) == ("hosted", f"{name}-{entry['version']}"))
        _need(uri.startswith("file:///"))
        _need(not os.path.islink(uri.removeprefix("file://").rstrip("/")))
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
    root: Path,
    group: Group,
    gate: Gate,
    path: str,
    sdk: SdkReader = _flutter_sdk,
    install: BunReader = _bun_install,
) -> list[object]:
    """What the test run takes from the installed tools and packages; `Unnamed` when a part of it is not of a known form."""
    language = group.get("language")
    if language == "python":
        return _python_packages(root, group, gate, path)
    if language == "javascript":
        return _bun_packages(root, group, gate, install)
    _need(language == "dart")
    return _dart_packages(root, group, gate, sdk)


def _held_packages(root: Path, group: Group, gate: Gate, path: str) -> list[object]:
    """The packages as this check first read them, for every key but the one that proves that a run changed nothing."""
    test = path if group.get("language") == "python" else ""
    key = ("packages", str(root), group["path"], json.dumps(gate), test)
    read = partial(_packages, root, group, gate, path, _held_sdk, _held_install)
    return keep("references", key, read)
