"""What a kept proof takes from the installed packages; no key when a part has no known form."""

import json
import os
import re
import shutil
from collections.abc import Callable, Collection, Iterator
from functools import partial
from pathlib import Path
from typing import TypedDict, cast

from gate_cache import file_entry
from gate_config import Gate, Group
from gate_schedule import CI_LEAVES
from generated_marks import held_listing, listing_pairs
from project_files import git_folder, keep, read_project_file
from regression_js_dart import bun_parts
from regression_red import JS_SUFFIXES
from tool_setup import managed_command
from untrusted_input import jsonc_config

BUN_LOCKS = ("bun.lock", "bun.lockb")


PINNED = re.compile(r"\d+\.\d+\.\d+(?:[-+][\w.+-]+)?")


BUN_HASH = re.compile(r"sha\d+-[A-Za-z0-9+/]+=*")


COMMIT = re.compile(r"[0-9a-f]{40}")


HEX_HASH = re.compile(r"[0-9a-f]{64}")


ADDRESS = re.compile(r"(?:file://|\.\.)(?:/[\w.~!$&'()*+,;=:@-]+)*/?", re.ASCII)


BUN_LOCK_KEYS = frozenset(
    {"lockfileVersion", "configVersion", "workspaces", "packages", "overrides"}
    | {"trustedDependencies", "patchedDependencies", "catalog", "catalogs"}
)


BUN_CODE = JS_SUFFIXES | {".wasm", ".node"}


type PackageReader = Callable[[Path, Group, Gate], list[object]]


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
        self.top = root.resolve()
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
        _need(entry[0].count("@", 1) == 1)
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


def _address(raw: str) -> str:
    """The path that an address of the package records names, absolute or from the folder of the records. An address with an escape is refused, so the text of the file is the path; a `..` stands only at its start."""
    _need(ADDRESS.fullmatch(raw))
    path = raw.removeprefix("file://")
    _need(os.path.normpath(path) == path.rstrip("/"))
    return path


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
    records = {r["name"]: _address(r["rootUri"]) for r in config["packages"]}
    _need("chrome" not in command and lock.keys() <= records.keys())
    of_sdk = {name for name, entry in lock.items() if entry["source"] == "sdk"}
    for name in records.keys() - of_sdk:
        _dart_record(covered, base, name, records[name], lock.get(name))
    facts = [""]
    if of_sdk:
        place = _address(config["flutterRoot"])
        for name in of_sdk:
            _need(lock[name]["description"] == "flutter")
            folders = (f"{place}/packages/{name}", f"{place}/bin/cache/pkg/{name}")
            _need(records[name] in folders)
        _need(os.path.isabs(place))
        facts = [place, *sdk(Path(place))]
    return [*facts]


def _dart_record(
    covered: Covered, base: Path, name: str, path: str, entry: DartEntry | None
) -> None:
    if entry is not None and entry["source"] == "hosted":
        _need(PINNED.fullmatch(entry["version"]))
        _need(HEX_HASH.fullmatch(entry["description"]["sha256"]))
        *_, hosted, _, installed = path.rstrip("/").split("/")
        _need((hosted, installed) == ("hosted", f"{name}-{entry['version']}"))
        _need(os.path.isabs(path) and not os.path.islink(path.rstrip("/")))
        return
    folder = covered.folder(base / ".dart_tool", path, "pubspec.yaml")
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
    sdk: SdkReader = _flutter_sdk,
    install: BunReader = _bun_install,
) -> list[object]:
    """What the test run takes from the installed tools and packages; `Unnamed` when a part of it is not of a known form."""
    if group.get("language") == "javascript":
        return _bun_packages(root, group, gate, install)
    _need(group.get("language") == "dart")
    return _dart_packages(root, group, gate, sdk)


def _python_packages(root: Path, home: Path) -> list[object]:
    """The `uv` program, the named environment and each package of the `.venv` folders from the package up to the checkout, with the time of its install."""
    top = root.resolve()
    folders = [f for f in (home, *home.parents) if f.is_relative_to(top)]
    found = [
        (os.path.relpath(place, top), place.stat().st_mtime_ns)
        for folder in folders
        for place in sorted(folder.glob(".venv/lib/python*/site-packages/*.dist-info"))
    ]
    uv = _program("uv") if shutil.which("uv") else []
    return [uv, os.environ.get("VIRTUAL_ENV", ""), found]


def row_packages(
    read: PackageReader, root: Path, group: Group, gate: Gate
) -> list[object]:
    """The packages that the record of a proved row names; a language with no reader of its packages names none."""
    if group.get("language") == "python":
        return _python_packages(root, (root / group["path"]).resolve())
    known = group.get("language") in {"javascript", "dart"}
    return read(root, group, gate) if known else []


def _held_packages(root: Path, group: Group, gate: Gate) -> list[object]:
    """The packages as this check first read them, for every key but the one that proves that a run changed nothing."""
    key = ("packages", str(root), group["path"], json.dumps(gate))
    read = partial(_packages, root, group, gate, _held_sdk, _held_install)
    return keep("references", key, read)
