"""JS/TS package.json manifest loading, exports/imports resolution, and Bun runtime inference."""

import json
import posixpath
from dataclasses import dataclass, field
from pathlib import Path, PurePosixPath


@dataclass
class JsPkgManifest:
    name: str | None = None
    exports: dict[str, object] = field(default_factory=dict)
    imports: dict[str, object] = field(default_factory=dict)


def test_uses_bun(
    test_path: str, js_specs: list[tuple[str, str]], bun_dirs: set[str]
) -> bool:
    specs = {spec.strip().lower() for spec, _ in js_specs}
    if specs & {"bun:test", "bun"}:
        return True
    if not bun_dirs:
        return False
    if "" in bun_dirs:
        return True
    return any(
        anc.as_posix().lower() in bun_dirs
        for anc in PurePosixPath(test_path).parents
        if anc != PurePosixPath(".")
    )


def pkg_json_dirs(root: Path, head_files: set[str]) -> dict[str, str]:
    out = {
        ("" if (par := PurePosixPath(f).parent.as_posix()) == "." else par.lower()): (
            "" if par == "." else par
        )
        for f in head_files
        if PurePosixPath(f).name == "package.json"
    }
    if (root / "package.json").is_file():
        out.setdefault("", "")
    return out


def nearest_pkg_dir(test_path: str, pkg_dirs: dict[str, str]) -> str | None:
    for anc in PurePosixPath(test_path).parents:
        key = "" if (pos := anc.as_posix()) == "." else pos.lower()
        if key in pkg_dirs:
            return pkg_dirs[key]
    return None


def _parse_exports_map(raw_exports: object) -> dict[str, object]:
    if isinstance(raw_exports, (str, list)):
        return {".": raw_exports}
    if not isinstance(raw_exports, dict) or not raw_exports:
        return {}
    if not any(isinstance(k, str) and k.startswith(".") for k in raw_exports):
        return {".": raw_exports}
    return {
        key.lower(): val
        for key, val in raw_exports.items()
        if isinstance(key, str) and (key == "." or key.startswith("./"))
    }


def load_pkg_manifest(root: Path, prod_pkg: str) -> JsPkgManifest:
    pkg_json = root / prod_pkg / "package.json"
    if not pkg_json.is_file() or pkg_json.is_symlink():
        return JsPkgManifest()
    try:
        data = json.loads(pkg_json.read_text(errors="replace"))
    except ValueError:
        return JsPkgManifest()
    if not isinstance(data, dict):
        return JsPkgManifest()
    raw_name = data.get("name")
    name = (
        raw_name.strip().lower()
        if isinstance(raw_name, str) and raw_name.strip()
        else None
    )
    raw_imports = data.get("imports")
    imports = (
        {
            k.lower(): v
            for k, v in raw_imports.items()
            if isinstance(k, str) and k.startswith("#")
        }
        if isinstance(raw_imports, dict)
        else {}
    )
    return JsPkgManifest(
        name=name, exports=_parse_exports_map(data.get("exports")), imports=imports
    )


def get_manifest(
    root: Path, pkg_dir: str, manifest_cache: dict[str, JsPkgManifest]
) -> JsPkgManifest:
    key = pkg_dir.lower()
    if key not in manifest_cache:
        manifest_cache[key] = load_pkg_manifest(root, pkg_dir)
    return manifest_cache[key]


def _resolve_local_leaf(raw: str, prod_pkg: str) -> str | None:
    rel = posixpath.normpath(raw)
    if rel == ".." or rel.startswith("../"):
        return None
    return f"{prod_pkg}/{rel}".lower() if prod_pkg else rel.lower()


def _resolve_export_leaf(
    value: str, prod_pkg: str, stem: str | None, allow_pkg: bool = False
) -> str | None:
    raw = value.replace("*", stem) if stem is not None else value
    if not raw or "*" in raw or raw.endswith(".d.ts"):
        return None
    if value.startswith("./"):
        return _resolve_local_leaf(raw, prod_pkg)
    return f"pkg:{raw}" if allow_pkg and not value.startswith((".", "/", "#")) else None


def _resolve_export_cond(
    value: object,
    cond: str,
    prod_pkg: str,
    uses_bun: bool,
    stem: str | None = None,
    allow_pkg: bool = False,
) -> str | None:
    if isinstance(value, str):
        return _resolve_export_leaf(value, prod_pkg, stem, allow_pkg)
    if isinstance(value, list):
        for sub in value:
            if found := _resolve_export_cond(
                sub, cond, prod_pkg, uses_bun, stem, allow_pkg
            ):
                return found
        return None
    if isinstance(value, dict):
        active = (
            {cond, "bun", "node-addons", "node", "default"}
            if uses_bun
            else {cond, "module-sync", "node-addons", "node", "default"}
        )
        for key, subval in value.items():
            if key in active and (
                found := _resolve_export_cond(
                    subval, cond, prod_pkg, uses_bun, stem, allow_pkg
                )
            ):
                return found
    return None


def _match_wildcard_key(pat: str, export_key: str) -> tuple[int, int, str] | None:
    if pat.count("*") != 1:
        return None
    pre, suf = pat.split("*", 1)
    if (
        len(export_key) < len(pre) + len(suf)
        or not export_key.startswith(pre)
        or not export_key.endswith(suf)
    ):
        return None
    end = len(export_key) - len(suf) if suf else len(export_key)
    return len(pre), len(suf), export_key[len(pre) : end]


def resolve_exports_entry(
    export_key: str,
    cond: str,
    prod_pkg: str,
    exports: dict[str, object],
    uses_bun: bool,
    allow_pkg: bool = False,
) -> tuple[bool, str | None]:
    if export_key in exports:
        return True, _resolve_export_cond(
            exports[export_key], cond, prod_pkg, uses_bun, allow_pkg=allow_pkg
        )
    best: tuple[int, int, str, object] | None = None
    for pat, val in exports.items():
        if matched := _match_wildcard_key(pat, export_key):
            rank = (matched[0], matched[1])
            if best is None or rank > (best[0], best[1]):
                best = (rank[0], rank[1], matched[2], val)
    if best is None:
        return False, None
    return True, _resolve_export_cond(
        best[3], cond, prod_pkg, uses_bun, best[2], allow_pkg=allow_pkg
    )


def split_js_spec(spec: str) -> tuple[str, str]:
    low = spec.strip().lower()
    parts = [p for p in low.split("/") if p]
    if low.startswith("@") and len(parts) >= 2:
        return f"{parts[0]}/{parts[1]}", "/".join(parts[2:])
    return (parts[0], "/".join(parts[1:])) if parts else ("", "")


def js_pkg_name_matches(spec_pkg: str, prod_pkg: str, manifest: JsPkgManifest) -> bool:
    if spec_pkg.startswith("@"):
        return manifest.name is not None and spec_pkg == manifest.name
    if manifest.name is not None:
        return spec_pkg == manifest.name
    return spec_pkg == PurePosixPath(prod_pkg).name.lower()


def is_manifest_local_spec(spec: str, manifest: JsPkgManifest) -> bool:
    if spec.startswith("#"):
        return bool(manifest.imports)
    return bool(
        manifest.name and manifest.exports and split_js_spec(spec)[0] == manifest.name
    )


def resolve_one_local_js_spec(
    spec: str, cond: str, pkg_dir: str, manifest: JsPkgManifest, uses_bun: bool
) -> str | None:
    if spec.startswith("#") and manifest.imports:
        _, resolved = resolve_exports_entry(
            spec.lower(), cond, pkg_dir, manifest.imports, uses_bun, allow_pkg=True
        )
        return resolved
    if manifest.name and manifest.exports:
        spec_pkg, raw_sub = split_js_spec(spec)
        if spec_pkg == manifest.name:
            _, resolved = resolve_exports_entry(
                f"./{raw_sub}" if raw_sub else ".",
                cond,
                pkg_dir,
                manifest.exports,
                uses_bun,
            )
            return resolved
    return None
