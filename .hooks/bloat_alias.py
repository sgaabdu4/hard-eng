"""Where an `@/` or `~/` import points."""

import posixpath
from pathlib import Path, PurePosixPath

REPO_PREFIXES = ("src/", "")
MAX_EXTENDS = 8


class AtAliases:
    """Where an `@/` or `~/` import points: the importing file's own package first, by its tsconfig paths entry and then its `src` and its root, then the repo root."""

    def __init__(self, root: Path, tracked: list[str]) -> None:
        self.root = root
        self.tracked = tracked
        self.tsconfigs: set[str] = set()
        self.packages: set[str] = set()
        self.cache: dict[tuple[str, str], tuple[str, ...]] = {}
        self.listed = False

    def _list(self) -> None:
        self.listed = True
        names = [PurePosixPath(name) for name in self.tracked]
        self.tsconfigs = {
            "" if (folder := name.parent.as_posix()) == "." else folder
            for name in names
            if name.name == "tsconfig.json"
        }
        self.packages = self.tsconfigs | {
            "" if (folder := name.parent.as_posix()) == "." else folder
            for name in names
            if name.name == "package.json"
        }

    def prefixes(self, rel: str, head: str) -> tuple[str, ...]:
        if not self.listed:
            self._list()
        parent = PurePosixPath(rel).parent
        for folder in (parent, *parent.parents):
            key = "" if (name := folder.as_posix()) == "." else name
            if key in self.packages:
                found = self.cache.get((key, head))
                if found is None:
                    found = self.cache[(key, head)] = self._prefixes(key, head)
                return found
        return REPO_PREFIXES

    def _config(self, name: str) -> dict[str, object]:
        from untrusted_input import jsonc_config

        try:
            return jsonc_config(name, (self.root / name).read_text(errors="replace"))
        except (OSError, ValueError, TypeError):
            return {}

    def _effective(
        self, name: str, seen: tuple[str, ...]
    ) -> tuple[dict[str, object], str, str | None]:
        """The `paths` of a tsconfig and its `extends` chain, the folder that they read from, and the folder of its `baseUrl`; a later setting replaces an earlier one, as in TypeScript."""
        paths: dict[str, object] = {}
        paths_dir, base_dir = "", None
        folder = posixpath.dirname(name)
        config = self._config(name)
        extends = config.get("extends")
        parents = [extends] if isinstance(extends, str) else extends
        for parent in parents if isinstance(parents, list) else []:
            if not (isinstance(parent, str) and parent.startswith(".")):
                continue
            path = posixpath.normpath(posixpath.join(folder, parent))
            path = path if path.endswith(".json") else f"{path}.json"
            if path not in seen and len(seen) < MAX_EXTENDS:
                found, found_dir, found_base = self._effective(path, (*seen, path))
                if found:
                    paths, paths_dir = found, found_dir
                base_dir = found_base or base_dir
        options = config.get("compilerOptions")
        if isinstance(options, dict):
            if isinstance(own := options.get("paths"), dict):
                paths, paths_dir = own, folder
            if isinstance(url := options.get("baseUrl"), str):
                base_dir = posixpath.normpath(posixpath.join(folder, url))
        return paths, paths_dir, base_dir

    def _prefixes(self, key: str, head: str) -> tuple[str, ...]:
        mapped: list[str] = []
        if key in self.tsconfigs:
            name = f"{key}/tsconfig.json".removeprefix("/")
            paths, paths_dir, base_dir = self._effective(name, (name,))
            targets = paths.get(f"{head}*")
            for target in targets if isinstance(targets, list) else []:
                if isinstance(target, str):
                    root = paths_dir if base_dir is None else base_dir
                    joined = posixpath.normpath(
                        posixpath.join(root, target.removesuffix("*"))
                    )
                    mapped.append("" if joined == "." else f"{joined}/")
        own = (f"{key}/src/", f"{key}/") if key else REPO_PREFIXES
        return tuple(dict.fromkeys((*mapped, *own, *REPO_PREFIXES)))
