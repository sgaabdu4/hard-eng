import os
import subprocess
from hashlib import sha256
from pathlib import Path

from tool_setup import SANDBOX_UV_CACHE, shared_tool_folder


def link_uv_cache(source: Path, target: Path, *, descend: bool) -> None:
    target.mkdir(parents=True, exist_ok=True)
    for entry in source.iterdir():
        if entry.name.startswith(".") or entry.suffix == ".lock":
            continue
        destination = target / entry.name
        try:
            if descend and not entry.is_symlink() and entry.is_dir():
                link_uv_cache(entry, destination, descend=True)
            else:
                destination.symlink_to(entry)
        except (FileExistsError, FileNotFoundError):
            continue


def prepare_sandbox_uv_cache() -> tuple[str, ...]:
    if "UV_CACHE_DIR" in os.environ or "CI" in os.environ:
        return ()
    try:
        default = subprocess.check_output(
            ["uv", "cache", "dir"], text=True, stderr=subprocess.DEVNULL, timeout=10
        )
    except (OSError, subprocess.SubprocessError):
        return ()
    source = Path(default.strip()).resolve()
    parent = next(path for path in (source, *source.parents) if path.exists())
    if os.access(parent, os.W_OK):
        return ()

    key = sha256(os.fsencode(source)).hexdigest()[:16]
    cache = shared_tool_folder() / "sandbox-uv-cache" / key
    if source.is_dir():
        for bucket in source.iterdir():
            if bucket.name.startswith(("archive-", "files-")):
                link_uv_cache(bucket, cache / bucket.name, descend=False)
            elif bucket.name.startswith(
                ("wheels-", "simple-", "sdists-", "flat-index-")
            ):
                link_uv_cache(bucket, cache / bucket.name, descend=True)
    os.environ["UV_CACHE_DIR"] = os.environ[SANDBOX_UV_CACHE] = str(cache)
    offline = os.environ.get("CODEX_SANDBOX_NETWORK_DISABLED") == "1"
    return ("--offline",) if offline else ()
