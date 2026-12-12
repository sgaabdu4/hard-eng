"""Rebuild each embedded official skill folder exactly from the upstream commit its SOURCE.json records."""

import argparse
import io
import json
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
from collections.abc import Callable
from pathlib import Path

SOURCE = Path(__file__).resolve().parent
sys.path[:0] = [str(SOURCE / ".hooks")]
# A host that scans for SKILL.md at any depth would load a nested one as a separate skill.
RENAMED = {"SKILL.md": "guide.md"}
FRONTMATTER = re.compile(rb"\A---\n.*?\n---\n+", re.DOTALL)
DROPPED = frozenset({"CHANGELOG.md", "_contributing.md", "_template.md"})
FENCE = re.compile(r"^\s*(?:`{3,}|~{3,})")
SAME_PAGE = re.compile(r"\]\(#([^)\s]+)\)")


def folders(root: Path) -> list[Path]:
    """A linked skill belongs to its own repository, which syncs it."""
    return sorted(
        record.parent
        for record in root.glob(".agents/skills/*/references/official/*/SOURCE.json")
        if not record.parents[3].is_symlink()
    )


def git(work: Path, *arguments: str) -> bytes:
    return subprocess.run(
        ["git", "-C", str(work), *arguments], capture_output=True, check=True
    ).stdout


def head(url: str) -> str:
    with tempfile.TemporaryDirectory() as work:
        listed = git(Path(work), "ls-remote", url, "HEAD").decode().split()
    if not listed:
        raise ValueError(f"{url}: no HEAD")
    return listed[0]


def upstream_files(url: str, commit: str, path: str) -> dict[str, bytes]:
    with tempfile.TemporaryDirectory() as work:
        git(Path(work), "init", "-q")
        git(Path(work), "fetch", "-q", "--depth=1", url, commit)
        archive = git(Path(work), "archive", "FETCH_HEAD", "LICENSE", path)
    files: dict[str, bytes] = {}
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        for member in tar.getmembers():
            read = tar.extractfile(member) if member.isfile() else None
            if read is not None:
                files[member.name] = read.read()
    return files


def split(name: str, text: str) -> dict[str, str]:
    """Cut at level-2 headings outside fences; the first part keeps the routed name."""
    from rule_files import REFERENCE_BYTES

    sections: list[str] = []
    fenced = False
    for line in text.splitlines(keepends=True):
        if FENCE.match(line):
            fenced = not fenced
        if not fenced and line.startswith("## ") and sections:
            sections.append(line)
        elif sections:
            sections[-1] += line
        else:
            sections.append(line)
    stem = name.removesuffix(".md")
    parts: list[str] = [""]
    for section in sections:
        if len(section.encode()) > REFERENCE_BYTES - 200:
            raise ValueError(f"{name}: one section is over {REFERENCE_BYTES} bytes")
        if len((parts[-1] + section).encode()) > REFERENCE_BYTES - 200:
            parts.append("")
        parts[-1] += section
    named = [name, *(f"{stem}-{number}.md" for number in range(2, len(parts) + 1))]
    leaf = [Path(part).name for part in named]
    return follow_moved(
        {
            part: (
                content.rstrip("\n")
                + f"\n\nContinued in [{leaf[index + 1]}]({leaf[index + 1]}).\n"
                if index + 1 < len(parts)
                else content
            )
            for index, (part, content) in enumerate(zip(named, parts, strict=True))
        }
    )


def follow_moved(parts: dict[str, str]) -> dict[str, str]:
    from doc_checks import skill_anchors

    anchors = {name: skill_anchors(text) for name, text in parts.items()}

    def target(name: str, link: re.Match[str]) -> str:
        owner = next(
            (other for other in parts if link[1] in anchors[other]),
            name,
        )
        return link[0] if owner == name else f"]({Path(owner).name}#{link[1]})"

    return {
        name: SAME_PAGE.sub(lambda link, name=name: target(name, link), text)
        for name, text in parts.items()
    }


def layout(files: dict[str, bytes], path: str) -> dict[str, bytes]:
    built: dict[str, bytes] = {}
    for name, content in files.items():
        relative = "LICENSE" if name == "LICENSE" else name.removeprefix(path + "/")
        parts = relative.split("/")
        if parts[-1] in DROPPED:
            continue
        if parts[-1] in RENAMED:
            parts[-1] = RENAMED[parts[-1]]
            content = FRONTMATTER.sub(b"", content, count=1)
        built["/".join(parts)] = content
    return built


def biome(folder: Path) -> None:
    """The shipped-format gate checks every Markdown file under .agents/skills."""
    from tool_setup import PACKAGES, TOOL_VERSIONS

    subprocess.run(
        [
            "mise",
            "exec",
            f"{PACKAGES['biome']}@{TOOL_VERSIONS['biome']}",
            "--",
            "biome",
            "format",
            "--write",
            "--config-path",
            str(SOURCE / ".agents/biome.json"),
            str(folder),
        ],
        cwd=SOURCE,
        capture_output=True,
        check=True,
    )


def split_oversized(folder: Path) -> None:
    from rule_files import REFERENCE_BYTES

    for document in sorted(folder.rglob("*.md")):
        if document.stat().st_size > REFERENCE_BYTES:
            name = document.relative_to(folder).as_posix()
            for part, text in split(name, document.read_text()).items():
                (folder / part).write_text(text)


def sync(
    folder: Path,
    url: str | None = None,
    bump: bool = False,
    formatter: Callable[[Path], None] = biome,
) -> None:
    record = folder / "SOURCE.json"
    source = json.loads(record.read_text())
    remote = url or f"https://github.com/{source['repo']}.git"
    if bump:
        source["commit"] = head(remote)
    built = layout(
        upstream_files(remote, source["commit"], source["path"]), source["path"]
    )
    for entry in folder.iterdir():
        if entry.is_dir():
            shutil.rmtree(entry)
        elif entry.name != "SOURCE.json":
            entry.unlink()
    for name, content in sorted(built.items()):
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_bytes(content)
    formatter(folder)
    split_oversized(folder)
    record.write_text(
        json.dumps(
            {
                "repo": source["repo"],
                "path": source["path"],
                "commit": source["commit"],
            },
            indent=2,
        )
        + "\n"
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--bump",
        action="store_true",
        help="move each recorded commit to the upstream default branch head first",
    )
    bump = parser.parse_args().bump
    for folder in folders(SOURCE):
        sync(folder, bump=bump)
        print(folder.relative_to(SOURCE))


if __name__ == "__main__":
    main()
