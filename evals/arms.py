"""The ways that are compared. An arm is one entry in ARMS.

A later arm, for example the rebuild with one part off or with other text, is one entry:

    "rebuild-short-text": replace(ARMS["rebuild"], name="rebuild-short-text", text="/path/to/a/folder")

The files of `text` are copied over the base project after the install. `env` reaches the agent and the end check.
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil
from collections.abc import Callable, Mapping
from dataclasses import dataclass, field
from pathlib import Path

import sandbox
from grading import Project


@dataclass
class Install:
    """What an install step gets: the base project, its remote and the programs of the arm."""

    project: Project
    remote: Path
    bin: Path
    program: Path | None
    source: Path | None

    def run(self, *argv: str) -> str:
        return sandbox.checked(list(argv), self.project.root, self.project.env, timeout=1800)

    def publish(self) -> None:
        if not self.remote.exists():
            sandbox.checked(["git", "init", "-q", "--bare", str(self.remote)], self.project.root, self.project.env)
            self.project.git("remote", "add", "origin", str(self.remote))
        self.project.git("push", "-q", "--no-verify", "--force", "-u", "origin", "main")


@dataclass(frozen=True)
class Arm:
    name: str
    install: Callable[[Install], None] | None = None
    needs: str | None = None
    check: tuple[tuple[str, ...], ...] = ()
    guard: tuple[tuple[str, ...], ...] = ()
    # Run at the place of each run before its agent starts: some tools are tied to the folder that they stand in.
    ready: tuple[tuple[str, ...], ...] = ()
    check_reads_stop_hook: bool = False
    # Whether its hooks must show in the events of the agent. Without one, "no stop" is not known.
    hooks: bool = False
    # Locks of the project that a run holds, so that the arm cannot turn into another version while it runs.
    hold: tuple[str, ...] = ()
    # Judges the whole project. A start that fails it costs this arm work that the others do not have.
    full: tuple[str, ...] = ()
    unjudged: str = r"(?i)\bnot (judged|checked)\b"
    env: Mapping[str, str] = field(default_factory=dict)
    text: str | None = None
    remove: tuple[str, ...] = ()

    def identity(self, program: Path | None, source: Path | None) -> str:
        """What the arm is made of. A work folder never mixes two of these."""
        digest = hashlib.sha256(repr((self.check, self.guard, self.ready, sorted(self.env.items()), self.remove)).encode())
        digest.update(self.made_of(program, source).encode())
        for file in sorted(Path(self.text).rglob("*")) if self.text else []:
            if file.is_file():
                digest.update(str(file.relative_to(self.text)).encode() + file.read_bytes())
        return digest.hexdigest()

    def made_of(self, program: Path | None, source: Path | None) -> str:
        """The program or the revision, in words for the report."""
        if self.needs == "program":
            return f"program {hashlib.sha256(program.read_bytes()).hexdigest()}"
        if self.needs == "source":
            return f"revision {revision_of(source)}"
        return "the project alone"


SOURCE_RECORD = ".hooks/hard-eng-source.json"


def revision_of(source: Path) -> str:
    if sandbox.checked(["git", "status", "--porcelain"], source, {**os.environ, "GIT_OPTIONAL_LOCKS": "0"}).strip():
        raise RuntimeError(f"{source} has changes of its own, so no revision names it")
    return sandbox.checked(["git", "rev-parse", "HEAD"], source, os.environ).strip()


def installed_revision(root: Path) -> str | None:
    record = root / SOURCE_RECORD
    return json.loads(record.read_text(encoding="utf-8"))["revision"] if record.is_file() else None


def same_revision(root: Path, source: Path) -> None:
    found, wanted = installed_revision(root), revision_of(source)
    if found != wanted:
        raise RuntimeError(f"the project holds revision {found} and the checkout is {wanted}")


RELEASED_BIOME = "2.6.11"


def rebuild(install: Install) -> None:
    shutil.copy2(install.program, install.bin / "hard-eng")
    data = Path(install.project.env["XDG_DATA_HOME"], "hard-eng/tools")
    caller = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share", "hard-eng/tools")
    if caller.is_dir():
        sandbox.copy_tree(caller, data)
    install.run("hard-eng", "tools", "install")
    install.run("hard-eng", "install", "--root", ".")
    install.project.commit("Set up the project")


def _package_links(root: Path) -> None:
    gates = root / "hard-eng.gates.json"
    settings = json.loads(gates.read_text(encoding="utf-8"))
    names = {
        json.loads(file.read_text(encoding="utf-8"))["name"]: str(file.parent.relative_to(root))
        for file in root.glob("packages/*/package.json")
    }
    for group in settings["packages"]:
        manifest = json.loads((root / group["path"] / "package.json").read_text(encoding="utf-8"))
        group["depends_on"] = sorted(names[name] for name in manifest.get("dependencies", {}) if name in names)
    # The released version refuses a push with no shipping block. "ci" leaves the full check to CI.
    settings["shipping"] = {
        "base": "main",
        "checks": ["hard-eng"],
        "ui_paths": [],
        "ci_seconds": 600,
        "pre_push_seconds": 600,
        "pre_push_checks": "ci",
        "pre_push_mutation_seconds": 0,
        "delivery": [],
    }
    gates.write_text(json.dumps(settings, indent=2) + "\n", encoding="utf-8")


def released(install: Install) -> None:
    source = install.source
    # The released version refuses a project with an outdated direct dependency.
    install.run("bun", "update", "-r", "--latest", "--minimum-release-age=172800", "--ignore-scripts", "@types/bun")
    install.project.commit("Update the dependency")
    _set_up_released(install)
    _package_links(install.project.root)
    install.project.commit("Set up the project")
    install.publish()
    # The second setup writes the CI workflow, because the shipping block is now there. `setup.sh` would fetch the newest version.
    _set_up_released(install, "--previous-source", str(source))
    install.project.commit("Set up the project")
    # The setup rewrites some settings files in a layout that its own format check refuses.
    install.run("bun", "x", f"@biomejs/biome@{RELEASED_BIOME}", "check", "--write", "packages")
    install.project.commit("Format the settings")
    same_revision(install.project.root, source)


def _set_up_released(install: Install, *more: str) -> None:
    source = install.source
    # The checkout stays as it is: no environment and no cache of Python goes into it.
    env = {**install.project.env, "UV_PROJECT_ENVIRONMENT": str(install.bin.parents[1] / "setup-env"), "PYTHONDONTWRITEBYTECODE": "1"}
    words = ["uv", "run", "-q", "--project", str(source), "--locked", "--no-dev", "python", str(source / "setup.py")]
    sandbox.checked([*words, str(install.project.root), *more], install.project.root, env, timeout=1800)


ARMS = {
    "plain": Arm("plain"),
    "released": Arm(
        "released",
        install=released,
        needs="source",
        check=(("python3", ".hooks/hard-eng.py", "stop", "claude"),),
        check_reads_stop_hook=True,
        guard=(("python3", ".hooks/hard-eng.py", "check"),),
        full=("python3", ".hooks/hard-eng.py", "check", "--full"),
        remove=("hard-eng.debt.json",),
        hooks=True,
        hold=(".git/hard-eng-update.lock",),
        unjudged=r"(?i)\bnot (judged|checked)\b|\bthe full check runs\b|\bdid not run here\b",
    ),
    "rebuild": Arm(
        "rebuild",
        install=rebuild,
        needs="program",
        check=(("hard-eng", "check", "--base", "origin/main"), ("hard-eng", "verify", "--base", "origin/main")),
        guard=(("hard-eng", "check", "--base", "origin/main"), ("hard-eng", "verify", "--base", "origin/main")),
        # Without the compiled rules at their own path, the stop hook refuses each change.
        ready=(("hard-eng", "tools", "install", "kingfisher"),),
        hooks=True,
        unjudged=r"\bnot judged\b",
    ),
}
