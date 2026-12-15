"""The case that a `hook-work` run measures: the standard case it builds when none is named, and each clone of a case with the hooks under test installed."""

import contextlib
import json
import os
import shutil
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

SOURCE = Path(__file__).resolve().parent
sys.path[:0] = [str(SOURCE / ".hooks")]
OWNED = (".hooks", ".agents")
GITLINK = "160000"
SOURCE_MARKER = ".hooks/hard-eng-source.json"
IDENTITY = ("-c", "user.name=hook-work", "-c", "user.email=hook-work@example.invalid")
CASE_BASE = "develop"
SHIPPING: dict[str, object] = {
    "base": CASE_BASE,
    "checks": ["hard-eng"],
    "ui_paths": [],
    "ui_library": [],
    "pre_push_mutation_seconds": 120.0,
    "pre_push_checks": "local",
    "delivery": [],
}
DOCS = {
    "README.md": "# Hook work case\n\nA small project that a real Stop and pre-push accept.\n",
    "PRODUCT.md": "# Product\n\n## Users\n\nDevelopers who measure hook work.\n\n## Problem\n\nA hook change needs a case that a real hook accepts.\n\n## Product Purpose\n\nA small project for hook work runs.\n\n## Boundaries\n\nNo app code and no outside service.\n",
    "DESIGN.md": "# Design\n\n## Overview\n\nNo screens.\n\n## Components\n\nNone.\n\n## Do's and Don'ts\n\nKeep the case small.\n",
}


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
        with contextlib.suppress(ValueError):
            git(case, "show-ref", "--verify", "--quiet", f"refs/heads/{name}")
            return name
    raise ValueError(
        f"{case.name} has no branch {' or '.join(names)}; name one with --case-base"
    )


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


def keep_named_skills(clone: Path, marker: bytes) -> None:
    """Setup installs only the skills its source file names; an older file names none, and its install kept them all."""
    try:
        named = json.loads(marker).get("skills")
    except (ValueError, AttributeError):
        return
    folder = clone / ".agents/skills"
    if not isinstance(named, list) or not folder.is_dir():
        return
    for skill in folder.iterdir():
        if skill.name in named:
            continue
        if skill.is_symlink():
            skill.unlink()
        elif skill.is_dir():
            shutil.rmtree(skill)


def copy_tree(source: Path, target: Path) -> None:
    """Merge `source` into `target`, keeping links and times; a copy-on-write clone where the file system has one, as parallel runs write many small files, else a plain copy."""
    flag = {"darwin": "-c", "linux": "--reflink=auto"}.get(sys.platform)
    target.mkdir(parents=True, exist_ok=True)
    if flag:
        command = ["cp", flag, "-R", "-p", f"{source}/.", str(target)]
        if subprocess.run(command, capture_output=True, check=False).returncode == 0:
            return
    shutil.copytree(source, target, symlinks=True, dirs_exist_ok=True)


def install(clone: Path, tree: Path, keep_marker: bool = False) -> None:
    """Replace the install folders with the tree; with `keep_marker`, the case's source marker stays, as a real install holds one."""
    marker = clone / SOURCE_MARKER
    kept = marker.read_bytes() if keep_marker and marker.is_file() else None
    remove_owned_files(clone)
    for name in OWNED:
        if (tree / name).is_dir():
            copy_tree(tree / name, clone / name)
    if kept is not None:
        marker.parent.mkdir(exist_ok=True)
        marker.write_bytes(kept)
        keep_named_skills(clone, kept)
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
    keep_marker: bool = False,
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
    install(clone, tree, keep_marker)
    git(clone, "branch", "-f", branch, "HEAD")
    remote = clone.parent / f"{clone.name}-remote.git"
    git(clone.parent, "init", "-q", "--bare", "--template=", "-b", branch, str(remote))
    (remote / "objects/info/alternates").write_text(f"{clone / '.git/objects'}\n")
    git(remote, "update-ref", f"refs/heads/{branch}", git(clone, "rev-parse", "HEAD"))
    git(clone, "remote", "set-url", "origin", str(remote))
    git(clone, "fetch", "-q", "origin")
    git(clone, "remote", "set-head", "origin", branch)
    git(clone, "switch", "-q", "-c", "hook-work")
    if before_change:
        before_change()
    patch = changes(case, base, head)
    if patch:
        git(clone, "apply", "--index", "--whitespace=nowarn", data=patch)
        git(clone, *IDENTITY, "commit", "-q", "-m", "the change under test")


def offline_gates(case: Path) -> None:
    """The case's security scan reads the installed local rules with metrics off, so it needs no registry download behind the blocked network; its time budgets are this checkout's, so a busy machine does not stop a gate that passes."""
    path = case / "hard-eng.gates.json"
    config = json.loads(path.read_text())
    for gate in config["shared"]:
        if gate.get("role") == "security":
            words = gate["command"]
            at = words.index("--config")
            words[at + 1 : at + 2] = [
                ".agents/skills/he/semgrep/python.yaml",
                "--metrics",
                "off",
            ]
    own = json.loads((SOURCE / "hard-eng.gates.json").read_text())["shipping"]
    budgets = {key: own[key] for key in ("ci_seconds", "pre_push_seconds")}
    shipping = {**SHIPPING, **budgets}
    path.write_text(json.dumps({**config, "shipping": shipping}, indent=2) + "\n")


def standard_case(scratch: Path, sealed: dict[str, str]) -> Path:
    """A small project that this checkout's setup installs on `develop`, with a one-line change on a work branch: a real Stop and pre-push accept it with no plan, look record or review, and reach their gates with no network."""
    from tool_setup import yaml_python

    case = scratch / "case"
    case.mkdir()
    git(case, "init", "-q", "-b", CASE_BASE)
    for name, text in DOCS.items():
        (case / name).write_text(text)
    shutil.copyfile(SOURCE / ".agents/starters/python/main.py", case / "main.py")
    done = subprocess.run(
        yaml_python(str(SOURCE / "setup.py"), str(case)),
        cwd=case,
        capture_output=True,
        text=True,
        env={
            **sealed,
            "GIT_CONFIG_COUNT": "2",
            "GIT_CONFIG_KEY_0": "user.name",
            "GIT_CONFIG_VALUE_0": "hook-work",
            "GIT_CONFIG_KEY_1": "user.email",
            "GIT_CONFIG_VALUE_1": "hook-work@example.invalid",
        },
        check=False,
    )
    if done.returncode:
        raise ValueError(
            f"the standard case setup failed: {(done.stderr or done.stdout).strip()[-400:]}"
        )
    offline_gates(case)
    git(case, "add", "-A")
    git(case, *IDENTITY, "commit", "-q", "-m", "the standard case")
    git(case, "switch", "-q", "-c", "work")
    with (case / "README.md").open("a") as readme:
        readme.write("One more line.\n")
    git(case, "add", "README.md")
    git(case, *IDENTITY, "commit", "-q", "-m", "a one-line change")
    return case
