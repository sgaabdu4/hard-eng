"""Build what `hook-work` runs: the hook code of a commit, and a clone of the case with that code installed in it, as a real install has it."""

import compileall
import os
import shutil
import subprocess
import tarfile
from collections.abc import Callable
from pathlib import Path

OWNED = (".hooks", ".agents")
GITLINK = "160000"
IDENTITY = ("-c", "user.name=hook-work", "-c", "user.email=hook-work@example.invalid")


def git(root: Path, *words: str, data: bytes | None = None) -> str:
    done = subprocess.run(
        ["git", "-C", str(root), *words],
        input=data,
        capture_output=True,
        check=False,
        env={
            key: value
            for key, value in os.environ.items()
            if not key.startswith("GIT_")
        },
    )
    if done.returncode:
        raise ValueError(
            f"git {words[0]} failed in {root.name}: {done.stderr.decode(errors='replace').strip()}"
        )
    return done.stdout.decode(errors="replace").strip()


def resolve(root: Path, ref: str) -> str:
    try:
        return git(root, "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}")
    except ValueError as error:
        raise ValueError(f"{root.name} has no commit named {ref}") from error


def case_branch(case: Path, named: str | None) -> str:
    """The branch a clone's stop and pre-push read as the default branch: the one asked for, else the first that the case holds."""
    names = [named] if named else ["develop", "main", "master"]
    for name in names:
        if (
            subprocess.run(
                [
                    "git",
                    "-C",
                    str(case),
                    "show-ref",
                    "--verify",
                    "--quiet",
                    f"refs/heads/{name}",
                ],
                check=False,
            ).returncode
            == 0
        ):
            return name
    raise ValueError(
        f"{case.name} has no branch {' or '.join(names)}; name one with --case-base"
    )


def extract_tree(source: Path, commit: str, tree: Path) -> None:
    """The hook code of one commit, as Git holds it, compiled once; each clone gets a copy that keeps the compiled files valid."""
    paths = [
        name for name in OWNED if git(source, "ls-tree", "--name-only", commit, name)
    ]
    archive = subprocess.Popen(
        ["git", "-C", str(source), "archive", "--format=tar", commit, *paths],
        stdout=subprocess.PIPE,
    )
    with tarfile.open(fileobj=archive.stdout, mode="r|") as tar:
        tar.extractall(tree, filter="data")
    if archive.wait():
        raise ValueError(f"git archive failed for {commit}")
    if not compileall.compile_dir(tree / ".hooks", quiet=2, force=True):
        raise ValueError(f"the hook modules of {commit} do not compile")


def link_submodules(case: Path, clone: Path) -> None:
    """Start each submodule from the case's own copy, so a clone needs no network."""
    if not (clone / ".gitmodules").is_file():
        return
    listing = git(
        clone,
        "config",
        "--file",
        ".gitmodules",
        "--get-regexp",
        r"^submodule\..*\.path$",
    )
    for line in listing.splitlines():
        key, path = line.split(" ", 1)
        if (case / path / ".git").exists():
            name = key.removeprefix("submodule.").removesuffix(".path")
            git(clone, "config", f"submodule.{name}.url", str(case / path))
            git(
                clone,
                "-c",
                "protocol.file.allow=always",
                "submodule",
                "update",
                "--init",
                "--",
                path,
            )


def remove_owned_files(clone: Path) -> None:
    """Delete the tracked files of the install folders, and leave a submodule folder as it is."""
    shutil.rmtree(clone / ".hooks", ignore_errors=True)
    listing = git(clone, "ls-files", "-s", "-z", "--", ".agents")
    for entry in filter(None, listing.split("\0")):
        facts, _, path = entry.partition("\t")
        if facts.split(" ")[0] != GITLINK:
            (clone / path).unlink(missing_ok=True)


def install(clone: Path, tree: Path) -> None:
    remove_owned_files(clone)
    for name in OWNED:
        if (tree / name).is_dir():
            shutil.copytree(tree / name, clone / name, dirs_exist_ok=True)
    git(clone, "add", "-A")
    git(
        clone,
        *IDENTITY,
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        "install the hooks under test",
    )


def changes(case: Path, base: str, head: str) -> bytes:
    """What the case changes outside the install folders, as a patch."""
    done = subprocess.run(
        [
            "git",
            "-C",
            str(case),
            "diff",
            "--binary",
            base,
            head,
            "--",
            ".",
            *(f":(exclude){name}" for name in OWNED),
        ],
        capture_output=True,
        check=True,
    )
    return done.stdout


def build_clone(
    case: Path,
    tree: Path,
    clone: Path,
    branch: str,
    base: str,
    head: str,
    before_change: Callable[[], None] | None,
) -> None:
    """A clone whose `branch` holds the case's base with the hooks under test installed, and whose checked out branch holds the case's own change on top; `before_change` runs between the two."""
    done = subprocess.run(
        ["git", "clone", "--shared", "-q", str(case), str(clone)],
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode:
        raise ValueError(f"cloning {case.name} failed: {done.stderr.strip()}")
    with (clone / ".git/info/exclude").open("a") as exclude:
        exclude.write("__pycache__/\n.hard-eng/\ncoverage/\n")
    link_submodules(case, clone)
    git(clone, "checkout", "-q", "--detach", base)
    install(clone, tree)
    git(clone, "branch", "-f", branch, "HEAD")
    git(clone, "switch", "-q", "-c", "hook-work")
    if before_change:
        before_change()
    patch = changes(case, base, head)
    if patch:
        git(clone, "apply", "--index", "--whitespace=nowarn", data=patch)
        git(clone, *IDENTITY, "commit", "-q", "-m", "the change under test")
