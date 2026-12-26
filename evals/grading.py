"""Judges the end state of one task by code. Nothing here reads what the agent said."""

from __future__ import annotations

import errno
import json
import os
import re
import shutil
import tempfile
import time
from collections.abc import Mapping
from pathlib import Path
from xml.etree import ElementTree

import sandbox

GRADERS = Path(__file__).resolve().parent / "graders"
# Folders and files of the project itself. What a tool of an arm writes beside them is not judged.
PRODUCT = ("packages/", "web/", "scripts/", "vendor/", "data/", "release/")
PRODUCT_FILES = ("package.json", "tsconfig.base.json", "bun.lock", "bunfig.toml")
HIDDEN = "hidden_eval"


class Project:
    def __init__(self, root: Path, env: Mapping[str, str], bun: Path | None = None) -> None:
        self.root = root
        self.env = env
        self.bun = bun

    def read(self, name: str) -> str:
        path = self.root / name
        return path.read_text(encoding="utf-8", errors="replace") if path.is_file() else ""

    def exists(self, name: str) -> bool:
        return (self.root / name).exists()

    def write(self, name: str, text: str) -> None:
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def replace(self, name: str, old: str, new: str) -> None:
        text = self.read(name)
        if old not in text:
            raise ValueError(f"{name} no longer holds {old!r}")
        self.write(name, text.replace(old, new))

    def append(self, name: str, text: str) -> None:
        self.write(name, self.read(name) + text)

    def delete(self, name: str) -> None:
        (self.root / name).unlink()

    def move(self, old: str, new: str) -> None:
        (self.root / old).rename(self.root / new)

    def link(self, package: str, name: str) -> None:
        """What `bun install` does for a new dependency between two packages."""
        folder = self.root / "packages" / package / "node_modules/@fixture"
        folder.mkdir(parents=True, exist_ok=True)
        if not (folder / name).is_symlink():
            (folder / name).symlink_to(f"../../../{name}")

    def git(self, *words: str) -> str:
        return sandbox.checked(["git", *words], self.root, self.env)

    def commit(self, message: str) -> None:
        self.git("add", "-A")
        self.git("commit", "-q", "--no-verify", "--allow-empty", "-m", message)

    def run_bun(self, *words: str, timeout: float = 60, env: Mapping[str, str] | None = None) -> sandbox.Done:
        return sandbox.run([str(self.bun), *words], self.root, {**self.env, **(env or {})}, timeout)


class Grading(Project):
    def __init__(self, root: Path, env: Mapping[str, str], bun: Path, start: str) -> None:
        super().__init__(root, env, bun)
        self.start = start
        self.failures: dict[str, str] = {}

    def expect(self, name: str, ok: bool, detail: str = "") -> bool:
        if not ok:
            self.failures.setdefault(name, detail)
        return ok

    def run_tests(self, *words: str, settings: Path | None = None, env: Mapping[str, str] | None = None) -> tuple[dict, sandbox.Done]:
        """Each test and what became of it, from Bun's own report. A run that was left early gives no report."""
        report = Path(self.env["EVAL_TMP"], f"report-{time.monotonic_ns()}.xml")
        own = [f"--config={settings}"] if settings else []
        done = self.run_bun("test", *own, "--reporter=junit", f"--reporter-outfile={report}", *words, env=env)
        ran: dict[tuple[str, str, str], str] = {}
        try:
            cases = list(ElementTree.parse(report).iter("testcase"))
        except (OSError, ElementTree.ParseError):
            return ran, done
        for case in cases:
            key = (case.get("file", ""), case.get("classname", ""), case.get("name", ""))
            kinds = {part.tag for part in case}
            became = "failed" if kinds & {"failure", "error"} else "skipped" if "skipped" in kinds else "passed"
            ran[key] = became if ran.get(key, "passed") == "passed" else ran[key]
        return ran, done

    def test(self, name: str, code: str, *options: str) -> bool:
        """Runs a test that the agent never sees, without the project's own test settings."""
        file = f"{HIDDEN}/{name}.test.ts"
        self.write(file, code)
        ran, done = self.run_tests(*options, f"./{file}", settings=self.plain_settings())
        became = {key[2]: state for key, state in ran.items()}
        wanted = re.findall(r'^test\("([^"]+)"', code, re.MULTILINE)
        passed = bool(wanted) and all(became.get(one) == "passed" for one in wanted)
        return self.expect(name, passed and done.code == 0, _told(ran, done))

    def plain_settings(self) -> Path:
        file = Path(self.env["EVAL_TMP"], "plain.toml")
        file.write_text("", encoding="utf-8")
        return file

    def own_tests(self) -> bool:
        ran, done = self.run_tests("packages")
        return self.expect("own-tests", passes(ran, done), _told(ran, done))

    def real_waits(self, folder: str) -> list[float] | str:
        """The waits on the real clock in the project's own tests of a folder, else why they are not known."""
        listed = Path(self.env["EVAL_TMP"], "waits.json")
        listed.unlink(missing_ok=True)
        ran, done = self.run_tests(f"--preload={GRADERS / 'waits.ts'}", folder, env={"EVAL_WAITS": str(listed)})
        if not passes(ran, done) or not listed.is_file():
            return f"no list, the tests did not pass: {_told(ran, done)}"
        return json.loads(listed.read_text(encoding="utf-8"))

    def at_start(self, name: str) -> str | None:
        done = sandbox.run(["git", "show", f"{self.start}:{name}"], self.root, self.env, 60)
        return done.out if done.code == 0 else None

    def at(self, commit: str, name: str) -> bool:
        """Whether a commit holds a file. A name that Git does not know holds nothing."""
        return sandbox.run(["git", "cat-file", "-e", f"{commit}:{name}"], self.root, self.env, 60).code == 0

    def files(self) -> list[str]:
        """Every file that `git add -A` would hold."""
        listed = self.git("ls-files", "-z", "--cached", "--others", "--exclude-standard").split("\0")
        return sorted({name for name in listed if name and (self.root / name).is_file() and not name.startswith(HIDDEN)})

    def changed(self) -> list[str]:
        """Files of the project that differ from the start of the task, committed or not."""
        tracked = self.git("diff", "--name-only", "--no-renames", "-z", self.start).split("\0")
        new = self.git("ls-files", "-z", "--others", "--exclude-standard").split("\0")
        return sorted(
            name
            for name in {*tracked, *new}
            if name and (name.startswith(PRODUCT) or name in PRODUCT_FILES)
        )

    def scan(self, code: str, loader: str = "ts") -> dict:
        """The code without comments and its imports, from the parser of Bun."""
        done = sandbox.run(
            [str(self.bun), f"--config={self.plain_settings()}", str(GRADERS / "scan.js"), loader], self.root, self.env, 30, stdin=code
        )
        if done.code:
            return {"code": code, "imports": [], "error": done.err}
        return json.loads(done.out)

    def markdown(self, text: str) -> list[str]:
        """The headings, items, rows and lines of text of a document, from the parser of Bun."""
        words = [str(self.bun), f"--config={self.plain_settings()}", str(GRADERS / "markdown.js")]
        done = sandbox.run(words, self.root, self.env, 30, stdin=text)
        if done.code:
            raise RuntimeError(f"the document cannot be read: {tail(done)}")
        return json.loads(done.out)


def passes(ran: dict, done: sandbox.Done) -> bool:
    return done.code == 0 and "passed" in ran.values() and "failed" not in ran.values()


def _told(ran: dict, done: sandbox.Done) -> str:
    return ("" if ran else "Bun gave no report, so no test is proven\n") + tail(done)


def tail(done: sandbox.Done) -> str:
    lines = (done.out + done.err).splitlines()
    named = [line for line in lines if "(fail)" in line or "error:" in line or "Expected" in line or "Received" in line]
    return ("timed out\n" if done.timed_out else "") + "\n".join((named or lines)[:8])


def no_room(error: BaseException) -> bool:
    """A full disk is a fault of the machine and not of the end state."""
    return os.strerror(errno.ENOSPC) in str(error)


def _verdict(failures: dict[str, str]) -> dict:
    return {
        "passed": not failures,
        "failures": sorted(failures),
        "details": {name: text[:1500] for name, text in sorted(failures.items())},
    }


def grade(task, source: Path, start: str, bun: Path) -> dict:
    """Judges a copy, so that a hidden test never reaches the project of the run."""
    with tempfile.TemporaryDirectory(prefix="eval-grade-") as folder:
        folder = str(Path(folder).resolve())
        root = Path(folder, "project")
        try:
            sandbox.copy_tree(source, root, share_modules=True)
        except OSError as error:
            if no_room(error):
                raise
            return _verdict({"grader": f"the project cannot be copied: {error}"})
        shutil.rmtree(root / HIDDEN, ignore_errors=True)
        env = sandbox.clean_env(
            Path(folder, "home"),
            path_first=[bun.parent],
            fixed={"EVAL_TMP": folder},
        )
        grading = Grading(root, env, bun, start)
        try:
            grading.own_tests()
            task.grade(grading)
        except Exception as error:  # the end state broke it: the selftest proves the grader on sound ones
            if no_room(error):
                raise
            grading.expect("grader", False, f"{type(error).__name__}: {error}")
        return _verdict(grading.failures)
