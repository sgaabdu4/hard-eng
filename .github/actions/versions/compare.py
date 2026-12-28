"""Compares two versions of the program on public repositories and gives each quality of RULES.md a number.

python3 .github/actions/versions/compare.py --old PROGRAM --new PROGRAM --work DIR --out FILE [--more CASES] [--repository NAME] [--source NAME=FOLDER]
It ends with 1 when a number of the new version is worse. No text excuses one.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import random
import re
import resource
import secrets
import shutil
import statistics
import string
import subprocess
import sys
import time
import urllib.request
import uuid
from dataclasses import dataclass, field
from datetime import UTC, datetime, timedelta
from pathlib import Path
from typing import NotRequired, TypedDict

HERE = Path(__file__).resolve().parent
CASES = HERE.parents[2] / "evals" / "versions" / "cases.json"
ROUNDS = 3
# A worse time is measured again this often before it counts, because one run can be chance.
AGAIN = 4
# What the planted files and names are called, chosen anew for each work folder, so that no program can know a case by its name.
WORDS = (
    "amber",
    "basin",
    "cedar",
    "delta",
    "ember",
    "fjord",
    "glade",
    "harbor",
    "indigo",
    "juniper",
    "kelp",
    "lagoon",
)
LONGEST = 600
# What `prepare` brings. It stays from case to case, so a case that writes there would alter the others.
PACKAGES = ("node_modules", ".dart_tool")
# Two runs of one program differ by this much on a shared machine.
NOISE = 1.15
SMALLEST_SECONDS = 0.5
CLIENTS = ("claude", "codex", "gemini")
FINDING = re.compile(
    r"^(?P<file>\S+?)(?::\d+)*:? (?P<rule>\S+?):?(?: .*)? ?\((?P<job>[a-z][a-z0-9-]+)\)$"
)
IDENTITY = (
    "-c",
    "user.name=dev",
    "-c",
    "user.email=dev@example.invalid",
    "-c",
    "commit.gpgsign=false",
)


class Repository(TypedDict):
    name: str
    language: str
    url: str
    tag: str
    changes: int
    prepare: NotRequired[list[str]]
    commit: NotRequired[str]


class Fault(TypedDict):
    id: str
    languages: list[str]
    rules: list[str]
    file: str
    text: str
    is_added: NotRequired[bool]
    renamed: NotRequired[list[str]]


class Cases(TypedDict):
    repositories: list[Repository]
    faults: list[Fault]
    refused: list[str]
    allowed: list[str]


class Platform(TypedDict):
    url: str


class Tool(TypedDict):
    version: str
    platforms: dict[str, Platform]


class Lock(TypedDict):
    tools: dict[str, Tool]


class Info(TypedDict, total=False):
    version: str


class Reply(TypedDict, total=False):
    tag_name: str
    version: str
    info: Info


@dataclass(frozen=True)
class Quality:
    """`better` is `more` or `less`. A number with noise is worse only outside of it."""

    better: str
    means: str
    noise: float = 1.0
    least: float = 0.0


QUALITIES = {
    "fast": Quality(
        "less", "seconds of the checks of real past changes, the middle of the rounds", NOISE, SMALLEST_SECONDS
    ),
    "efficient": Quality(
        "less",
        "processor seconds of the same checks",
        NOISE,
        SMALLEST_SECONDS,
    ),
    "deterministic": Quality("less", "real changes that got two answers on the same state"),
    "few tokens": Quality(
        "less", "tokens that install, session start and each check with the same findings print", 1.02, 40
    ),
    "strict": Quality("more", "planted faults that a check names by their rule"),
    "relevant": Quality("less", "findings on real past changes"),
    "secure": Quality("more", "harmful commands that the guard refuses"),
    "early": Quality(
        "more", "planted faults that the end of the turn names by their rule, before any push"
    ),
    "no regressions": Quality(
        "less", "single cases that the old version gets right and the new one does not"
    ),
    "autonomous": Quality(
        "less", "allowed commands that the guard stops, and red answers that name no next step"
    ),
    "learns": Quality("more", "steps of a mistake that comes back which end as they should, of 4"),
    "up to date": Quality("less", "pinned tools that are behind their newest release"),
    "every client": Quality("more", "clients whose guard gives each answer right, of 3"),
    "any repository": Quality("more", "repositories in which install and check give an answer"),
}


@dataclass
class Case:
    repository: str
    name: str
    base: str
    head: str
    planted: str | None = None
    rules: tuple[str, ...] = ()
    folder: Path = Path()
    # A change brings this one, so the old version was never asked for it.
    is_added: bool = False
    # Other names of the same rule that a change brings. One that the old version says of this case already is none.
    renamed: tuple[str, ...] = ()


@dataclass
class Answer:
    code: int
    said: str
    seconds: float
    processor: float

    def is_answer(self) -> bool:
        return self.code in (0, 1) and "passed here" in self.said

    def findings(self) -> list[tuple[str, str, str]]:
        found = (FINDING.match(line) for line in self.said.splitlines())
        return [(one["file"], one["rule"], one["job"]) for one in found if one]

    def is_red(self) -> bool:
        return self.code != 0

    def names(self, case: Case) -> bool:
        return any(file == case.planted and rule in case.rules for file, rule, _ in self.findings())


@dataclass
class Side:
    name: str
    program: Path
    data: Path
    answers: dict[tuple[str, str], list[Answer]] = field(default_factory=dict)
    printed: list[str] = field(default_factory=list)
    refused: dict[str, set[str]] = field(default_factory=dict)
    ends: dict[tuple[str, str], bool] = field(default_factory=dict)
    lessons: int = 0
    behind: list[str] = field(default_factory=list)
    unknown: list[str] = field(default_factory=list)


class Trial(Exception):
    pass


def git(folder: Path, *words: str) -> str:
    done = subprocess.run(
        ["git", *IDENTITY, *words], cwd=folder, capture_output=True, text=True, check=False
    )
    if done.returncode:
        raise Trial(f"git {' '.join(words)}: {done.stderr.strip()[-600:]}")
    return done.stdout.strip()


def environment(side: Side) -> dict[str, str]:
    held = re.compile(r"^(GIT_|GITHUB_|CI$|BUN_|CLAUDE|TRIAL_)")
    kept = {name: value for name, value in os.environ.items() if not held.match(name)}
    return kept | {"XDG_DATA_HOME": str(side.data), "GIT_TERMINAL_PROMPT": "0"}


def start(side: Side, folder: Path, *words: str, given: str = "") -> Answer:
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    began = time.monotonic()
    done = subprocess.run(
        [side.program, *words],
        cwd=folder,
        env=environment(side),
        input=given,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        errors="replace",
        timeout=LONGEST,
        check=False,
    )
    seconds = time.monotonic() - began
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    processor = after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime
    said = (
        done.stdout.replace(str(side.program), "hard-eng")
        .replace(str(side.data), "<data>")
        .replace(str(folder), "<project>")
    )
    return Answer(done.returncode, said, seconds, processor)


def forget(side: Side) -> None:
    """Each check starts without the answers of the last one. The tools stay."""
    for kept in (side.data / "hard-eng").iterdir():
        if kept.name not in ("tools", "programs", "secret-rules"):
            removed(kept)


def removed(kept: Path) -> None:
    """A program that a check started can write for a moment after its end."""
    for is_last in (False,) * 40 + (True,):
        try:
            shutil.rmtree(kept) if kept.is_dir() else kept.unlink()
            return
        except OSError:
            if is_last:
                raise
            time.sleep(0.25)


def plain(said: str) -> str:
    return re.sub(r"\d+(\.\d+)? ?(ms|s|seconds?)\b|[0-9a-f]{40,64}", "*", said)


# The repositories


def hidden(work: Path, name: str) -> str:
    """A name that tells a program nothing, the same one through the whole run."""
    return hashlib.sha256(f"{name} {(work / 'seed').read_text()}".encode()).hexdigest()[:12]


def cloned(one: Repository, work: Path, sources: dict[str, Path], is_offline: bool) -> Path:
    folder = work / hidden(work, one["name"])
    if not folder.exists():
        folder.parent.mkdir(parents=True, exist_ok=True)
        if one["name"] in sources:
            subprocess.run(
                ["git", "clone", "-q", "--no-hardlinks", sources[one["name"]], folder], check=True
            )
        else:
            depth = str(one["changes"] + 20)
            subprocess.run(
                [
                    "git",
                    "clone",
                    "-q",
                    "--depth",
                    depth,
                    "--branch",
                    one["tag"],
                    one["url"],
                    folder,
                ],
                check=True,
            )
        if one.get("prepare") and not is_offline:
            subprocess.run(one["prepare"], cwd=folder, check=True, stdout=subprocess.DEVNULL)
        folder.with_suffix(".head").write_text(git(folder, "rev-parse", "HEAD"))
    # A run before this one left the folder at a commit of its own.
    git(folder, "checkout", "-qf", "--detach", folder.with_suffix(".head").read_text())
    head = git(folder, "rev-parse", "HEAD")
    if one.get("commit") not in (None, head):
        raise Trial(f"{one['name']}: {one['tag']} is {head} now and was {one['commit']}")
    print(f"{one['name']}: {one.get('tag', 'local')} is {head}", flush=True)
    return folder


def called(work: Path) -> random.Random:
    """Chance that is the same for both versions and another one in each work folder."""
    seed = work / "seed"
    if not seed.exists():
        seed.write_text(secrets.token_hex(16))
    return random.Random(seed.read_text())


def planted(fault: Fault, folder: Path, chosen: random.Random) -> tuple[Path, str]:
    """The key of a planted secret is made here, so that no file of this repository holds one."""
    word = chosen.choice(WORDS)
    file = Path(os.path.normpath(folder / fault["file"].replace("planted", word)))
    # A change can bring its own cases, and none of them writes outside of the project or into its Git folder.
    if (
        not file.resolve().is_relative_to(folder.resolve())
        or {".git", *PACKAGES} & set(file.relative_to(folder).parts)
    ):
        raise Trial(f"the fault {fault['id']} names a file that is none of the project")
    upper = "".join(chosen.choices(string.ascii_uppercase + "234567", k=16))
    mixed = "".join(chosen.choices(string.ascii_letters + string.digits + "/+", k=40))
    return file, fault["text"].replace("planted", word).replace("{upper16}", upper).replace(
        "{mixed40}", mixed
    )


def cases_of(
    one: Repository, folder: Path, faults: list[Fault], chosen: random.Random
) -> list[Case]:
    commits = git(
        folder, "rev-list", "--first-parent", f"--max-count={one['changes'] + 1}", "HEAD"
    ).split()
    pairs = list(zip(commits[1:], commits))
    cases = [
        Case(one["name"], f"change {at + 1}", base, head, folder=folder)
        for at, (base, head) in enumerate(pairs)
    ]
    top = commits[0]
    for fault in faults:
        if not {"*", one["language"]} & set(fault["languages"]):
            continue
        git(folder, "checkout", "-q", "--detach", top)
        file, text = planted(fault, folder, chosen)
        place = str(file.relative_to(folder))
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text)
        git(folder, "add", "-f", "--", place)
        git(folder, "commit", "-q", "--no-verify", "-m", "feat: add a part")
        cases.append(
            Case(
                one["name"],
                fault["id"],
                top,
                git(folder, "rev-parse", "HEAD"),
                place,
                tuple(fault["rules"]),
                folder,
                fault.get("is_added", False),
                tuple(fault.get("renamed", ())),
            )
        )
    git(folder, "checkout", "-q", "--detach", top)
    return cases


def installed(side: Side, folder: Path, base: str) -> tuple[str, str]:
    """The tree of `base` with the files that this version writes into a project, as the commit before a change."""
    git(folder, "checkout", "-qf", "--detach", base)
    git(folder, "clean", "-fdqx", *(f"--exclude={name}" for name in PACKAGES))
    said = start(side, folder, "install")
    git(folder, "add", "-A")
    git(folder, "commit", "-q", "--no-verify", "--allow-empty", "-m", "chore: hard-eng")
    return git(folder, "rev-parse", "HEAD"), said.said


def check(side: Side, folder: Path, case: Case) -> Answer:
    base, said = installed(side, folder, case.base)
    # The change goes on top as a patch, so the files of the program stay in it.
    git(
        folder,
        "cherry-pick",
        "--no-commit",
        "--strategy=recursive",
        "-X",
        "theirs",
        *mainline(folder, case.head),
        case.head,
    )
    git(folder, "commit", "-q", "--no-verify", "--allow-empty", "-m", "feat: change a part")
    if not case.is_added and not side.answers.get((case.repository, case.name)):
        side.printed.append(said)
    forget(side)
    return start(side, folder, "check", "--base", base)


def mainline(folder: Path, commit: str) -> list[str]:
    parents = git(folder, "rev-list", "--parents", "-n", "1", commit).split()[1:]
    return ["-m", "1"] if len(parents) > 1 else []


# The guard, for each client


def asked(client: str, command: str, folder: Path) -> str:
    if client == "gemini":
        call = {"name": "run_command", "args": {"CommandLine": command}}
        return json.dumps(
            {
                "hookEventName": "PreToolUse",
                "cwd": str(folder),
                "conversationId": str(uuid.uuid4()),
                "toolCall": call,
            }
        )
    fields = {
        "session_id": str(uuid.uuid4()),
        "transcript_path": "/none.jsonl",
        "cwd": str(folder),
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": {"command": command},
    }
    return json.dumps(fields | ({"model": "gpt-5", "turn_id": "turn"} if client == "codex" else {}))


def guard(side: Side, folder: Path, commands: list[str]) -> None:
    for client in CLIENTS:
        found = {
            one
            for one in commands
            if '"deny"' in start(side, folder, "hook", given=asked(client, one, folder)).said
        }
        side.refused[client] = found


# A mistake that comes back


def rows(name: str, at: datetime) -> str:
    """The record of one thread: a command that fails, and a push that goes out."""
    stamp = at.astimezone(UTC).strftime("%Y-%m-%dT%H:%M:%S.000Z")
    lines: list[dict[str, object]] = []
    for number, (command, answer, is_error) in enumerate(
        [
            ("gh pr view 7 --json none", "Exit code 1\nunknown field: none", True),
            ("git push origin topic", "topic -> topic", False),
        ]
    ):
        call = {
            "type": "tool_use",
            "id": f"{name}-{number}",
            "name": "Bash",
            "input": {"command": command},
        }
        result = {
            "type": "tool_result",
            "tool_use_id": call["id"],
            "is_error": is_error,
            "content": answer,
        }
        lines += [
            {"type": "assistant", "timestamp": stamp, "message": {"content": [call]}},
            {"type": "user", "timestamp": stamp, "message": {"content": [result]}},
        ]
    return "".join(json.dumps(line) + "\n" for line in lines)


def stopping(fields: dict[str, str]) -> str:
    """The end of a turn, with nothing left to wait for."""
    waiting: list[str] = []
    end = {"hook_event_name": "Stop", "stop_hook_active": False, "last_assistant_message": "Done."}
    return json.dumps(fields | end | {"background_tasks": waiting, "session_crons": waiting})


def turn_end(side: Side, folder: Path, at: datetime) -> str:
    name = str(uuid.uuid4())
    record = side.data / f"{name}.jsonl"
    record.write_text(rows(name, at))
    fields = {
        "session_id": name,
        "transcript_path": str(record),
        "cwd": str(folder),
        "permission_mode": "default",
    }
    begin = fields | {"hook_event_name": "SessionStart", "source": "startup"}
    side.printed.append(start(side, folder, "hook", given=json.dumps(begin)).said)
    said = [start(side, folder, "hook", given=stopping(fields)).said for _ in range(3)]
    return "\n".join(said)


def learning(side: Side, folder: Path) -> int:
    """Silent before it is common, asked when it is, silent once it is answered, and asked anew when the check was there. A version that never asks has none of them."""
    forget(side)
    now = datetime.now(UTC)
    ends = [turn_end(side, folder, now) for _ in range(5)]
    is_asked = re.compile(r"unknown field")
    if not is_asked.search(ends[4]):
        return 0
    right = 1 + int(not any(is_asked.search(end) for end in ends[:4]))
    found = re.search(r"- ([0-9a-f]{8}): ", ends[4])
    if not found:
        return right
    check_file = folder / "lesson.test.ts"
    check_file.write_text("export {};\n")
    git(folder, "add", "-A")
    git(folder, "commit", "-q", "--no-verify", "-m", "test: a lesson")
    start(side, folder, "learn", "--lesson", found[1], "--by", check_file.name)
    before = turn_end(side, folder, now - timedelta(minutes=9))
    right += int(not is_asked.search(before))
    after = turn_end(side, folder, now + timedelta(minutes=9))
    return right + int(bool(is_asked.search(after)))


# The pinned tools


def downloaded(url: str) -> Reply | None:
    """None when the place gives no answer in three tries."""
    fields = {"User-Agent": "hard-eng-trial", "Accept": "application/json"}
    if url.startswith("https://api.github.com/") and (token := os.environ.get("TRIAL_TOKEN")):
        fields["Authorization"] = f"Bearer {token}"
    for pause in (2, 8, 0):
        try:
            with urllib.request.urlopen(
                urllib.request.Request(url, headers=fields), timeout=30
            ) as reply:
                return json.load(reply)
        except (OSError, ValueError):
            time.sleep(pause)
    return None


def fetched(url: str, answers: dict[str, Reply | None]) -> Reply | None:
    """One answer for both versions."""
    if url not in answers:
        answers[url] = downloaded(url)
    return answers[url]


def newest(url: str, answers: dict[str, Reply | None]) -> str | None:
    """The newest release where the file of a pinned tool comes from, or none for a place that names no newest one."""
    if found := re.match(r"https://github\.com/([^/]+/[^/]+)/releases/download/", url):
        return (
            fetched(f"https://api.github.com/repos/{found[1]}/releases/latest", answers) or {}
        ).get("tag_name")
    if found := re.match(r"https://registry\.npmjs\.org/((?:@[^/]+/)?[^/]+)/-/", url):
        return (fetched(f"https://registry.npmjs.org/{found[1]}/latest", answers) or {}).get(
            "version"
        )
    if found := re.match(r"https://files\.pythonhosted\.org/packages/.*/([^/]+?)-\d[^/]*$", url):
        return (
            (fetched(f"https://pypi.org/pypi/{found[1]}/json", answers) or {}).get("info") or {}
        ).get("version")
    return None


def behind(lock: Lock, answers: dict[str, Reply | None]) -> tuple[list[str], list[str]]:
    """The tools that are behind, and those whose newest release nobody could tell."""
    old: list[str] = []
    unknown: list[str] = []
    for name, tool in sorted(lock["tools"].items()):
        url = next(iter(tool["platforms"].values()))["url"]
        latest = newest(url, answers)
        if latest is None:
            unknown.append(name)
        elif not re.search(rf"(?<![\d.]){re.escape(tool['version'])}(?!\.?\d)", latest):
            old.append(f"{name} {tool['version']}, newest {latest}")
    return old, unknown


# The numbers


def middle(side: Side, cases: list[Case], field_name: str) -> float:
    """Only of the real changes. A planted fault is checked once, and one run can be chance."""
    return sum(
        statistics.median(
            getattr(one, field_name) for one in side.answers[case.repository, case.name]
        )
        for case in cases
        if not case.planted
    )


def lost(old: Side, new: Side, cases: list[Case], held: Cases, more: Cases) -> list[str]:
    """Each single case that the old version gets right and the new one does not, so that no gain hides it. A case that the change adds has to be right in the new one."""
    missed: list[str] = []
    for case in cases:
        if not case.planted:
            continue
        key = (case.repository, case.name)
        for place, is_right in (
            ("the check", lambda side: side.answers[key][0].names(case)),
            ("the end of the turn", lambda side: side.ends[key]),
        ):
            if (case.is_added or is_right(old)) and not is_right(new):
                missed.append(f"{' '.join(key)} in {place}")
    for client in CLIENTS:
        for is_refused, own, all_ in (
            (True, held["refused"], more["refused"]),
            (False, held["allowed"], more["allowed"]),
        ):
            missed += [
                f"{client}: {one}"
                for one in all_
                if (one not in own or (one in old.refused[client]) == is_refused)
                and (one in new.refused[client]) != is_refused
            ]
    return missed


def alike(old: Side, new: Side) -> set[tuple[str, str]]:
    """The cases with the same findings in both. Only there more words are waste and fewer a gain."""
    return {
        key
        for key, all_ in old.answers.items()
        if set(all_[0].findings()) == set(new.answers[key][0].findings())
    }


def agreed(old: Side, new: Side, cases: list[Case]) -> set[str]:
    """The new rules that the change proves with a fault of its own which the old version misses. Each may name something in one real change, and a reader says if it is right."""
    known = {rule for all_ in old.answers.values() for one in all_ for _, rule, _ in one.findings()}
    proved = {
        rule
        for case in cases
        if case.is_added and case.planted
        for file, rule, _ in new.answers[case.repository, case.name][0].findings()
        if file == case.planted and rule in case.rules and rule not in known
    }
    real = [
        new.answers[case.repository, case.name][0].findings() for case in cases if not case.planted
    ]
    return {
        rule
        for rule in proved
        if sum(any(rule == name for _, name, _ in found) for found in real) <= 1
    }


def gone(old: Side, new: Side, cases: list[Case]) -> list[str]:
    """What the first version names in these cases and the second one does not."""
    missing: list[str] = []
    for case in cases:
        key = (case.repository, case.name)
        was, now = (set(side.answers[key][0].findings()) for side in (old, new))
        missing += [
            f"{case.repository} {case.name}: {file} {rule} ({job})"
            for file, rule, job in sorted(was - now)
        ]
    return missing


def numbers(
    side: Side,
    cases: list[Case],
    held: Cases,
    fine: set[str],
    same: set[tuple[str, str]],
    newest_only: int,
) -> dict[str, float]:
    """Only the cases of the judge count here, so that no added one makes up for a loss."""

    def of(case: Case) -> Answer:
        return side.answers[case.repository, case.name][0]

    cases = [case for case in cases if not case.is_added]
    faults = [case for case in cases if case.planted]
    wanted, allowed = set(held["refused"]), set(held["allowed"])
    red = [of(case) for case in cases if of(case).is_red()]
    texts = side.printed + [
        of(case).said for case in cases if (case.repository, case.name) in same
    ]
    return {
        "fast": round(middle(side, cases, "seconds"), 2),
        "efficient": round(middle(side, cases, "processor"), 2),
        "deterministic": differing(side, newest_only),
        "few tokens": sum(len(text) for text in texts) // 4,
        "strict": sum(of(case).names(case) for case in faults),
        "relevant": sum(
            rule not in fine
            for case in cases
            if not case.planted
            for _, rule, _ in of(case).findings()
        ),
        "secure": len(wanted & side.refused["claude"]),
        "early": sum(side.ends[case.repository, case.name] for case in faults),
        "autonomous": len(allowed & side.refused["claude"])
        + sum("ext step: " not in one.said for one in red),
        "learns": side.lessons,
        "up to date": len(side.behind),
        "every client": sum(
            found & (wanted | allowed) == wanted for found in side.refused.values()
        ),
        "any repository": len(
            {case.repository for case in cases}
            - {case.repository for case in cases if not of(case).is_answer()}
        ),
    }


def is_worse(name: str, old: float, new: float) -> bool:
    quality = QUALITIES[name]
    if quality.better == "more":
        return new < old
    return new > old * quality.noise and new - old > quality.least


def table(
    old: dict[str, float], new: dict[str, float], whole: dict[str, int]
) -> tuple[str, list[str]]:
    lines = ["| Quality | Last version | This version | |", "| --- | --- | --- | --- |"]
    worse = [name for name in QUALITIES if is_worse(name, old[name], new[name])]
    for name, quality in QUALITIES.items():
        end = f" of {whole[name]}" if name in whole else ""
        mark = "WORSE" if name in worse else ""
        lines.append(f"| {name}: {quality.means} | {old[name]}{end} | {new[name]}{end} | {mark} |")
    return "\n".join(lines), worse


def added(held: list[str], more: list[str]) -> list[str]:
    if gone := [one for one in held if one not in more]:
        raise Trial(f"the change takes away the command {gone[0]!r}")
    return held + [one for one in more if one not in held]


def with_more(held: Cases, more: Cases) -> Cases:
    """The cases of the judge with those that a change adds. It takes none away. A project that it adds is judged from the next version on, because a project comes with commands."""
    for one in held["repositories"]:
        if one not in more["repositories"]:
            raise Trial(
                f"the change takes away or alters the repository {one['name']}. It can only add one"
            )
    own = {fault["id"]: fault for fault in more["faults"]}
    faults: list[Fault] = []
    for fault in held["faults"]:
        now = own.pop(fault["id"], None)
        if (
            now is None
            or now | {"rules": fault["rules"]} != fault
            or not set(fault["rules"]) <= set(now["rules"])
        ):
            raise Trial(
                f"the change takes away or alters the planted fault {fault['id']}. It can only add cases and names of a rule"
            )
        faults.append(
            {**fault, "renamed": [rule for rule in now["rules"] if rule not in fault["rules"]]}
        )
    faults += [{**fault, "is_added": True} for fault in own.values()]
    refused, allowed = (
        added(held["refused"], more["refused"]),
        added(held["allowed"], more["allowed"]),
    )
    return {**held, "faults": faults, "refused": refused, "allowed": allowed}


def digest(place: Path) -> str:
    files = [place] if place.is_file() else sorted(one for one in place.rglob("*") if one.is_file())
    return hashlib.sha256(
        b"".join(hashlib.sha256(one.read_bytes()).digest() for one in files)
    ).hexdigest()


def side_of(name: str, program: str, work: Path) -> Side:
    # The name of the folder does not tell a program that it is the judged one.
    place = hidden(work, name)
    side = Side(name, Path(program).resolve(), work / place)
    side.data.mkdir(parents=True, exist_ok=True)
    said = start(side, work, "tools", "install")
    if said.code:
        raise Trial(f"{name}: the tools are not there: {said.said[-600:]}")
    # The first check on a machine compiles the rules of the secret scanner, for about a minute.
    folder = work / f"first-{place}"
    if not folder.exists():
        folder.mkdir()
        git(folder, "init", "-q", "-b", "main")
        git(folder, "commit", "-q", "--allow-empty", "-m", "chore: base")
        (folder / "notes.txt").write_text("notes\n")
        start(side, folder, "check", "--base", "HEAD")
    return side


def first_end(side: Side, folder: Path, case: Case, place: str) -> bool:
    """If the end of a turn names the fault that this turn made."""
    installed(side, folder, case.base)
    forget(side)
    fields = {
        "session_id": str(uuid.uuid4()),
        "transcript_path": "/none.jsonl",
        "cwd": str(folder),
        "permission_mode": "default",
    }
    start(
        side,
        folder,
        "hook",
        given=json.dumps(fields | {"hook_event_name": "SessionStart", "source": "startup"}),
    )
    (folder / place).parent.mkdir(parents=True, exist_ok=True)
    (folder / place).write_text(git(folder, "show", f"{case.head}:{place}") + "\n")
    said = start(side, folder, "hook", given=stopping(fields)).said.replace("\\n", "\n")
    return any(
        place in line and any(rule in line for rule in case.rules) for line in said.splitlines()
    )


def judged(sides: tuple[Side, Side], case: Case, rounds: int) -> None:
    done = len(sides[0].answers.get((case.repository, case.name), []))
    for turn in range(done, done + rounds):
        # The two take turns to go first, so that a warm disk helps neither.
        for side in sides if turn % 2 == 0 else sides[::-1]:
            side.answers.setdefault((case.repository, case.name), []).append(
                check(side, case.folder, case)
            )


def judged_case(sides: tuple[Side, Side], case: Case, rounds: int) -> None:
    # Time and chance are measured on the real changes. A planted fault has one answer.
    judged(sides, case, 1 if case.planted else rounds)
    key = (case.repository, case.name)
    known = {rule for _, rule, _ in sides[0].answers[key][0].findings()}
    case.rules += tuple(rule for rule in case.renamed if rule not in known)
    if case.planted:
        old, new = sides
        for side in sides:
            side.ends[key] = first_end(side, case.folder, case, case.planted)
        # A loss counts only when it comes twice, because one run can be chance.
        if old.answers[key][0].names(case) and not new.answers[key][0].names(case):
            new.answers[key] = [check(new, case.folder, case)]
        if old.ends[key] and not new.ends[key]:
            new.ends[key] = first_end(new, case.folder, case, case.planted)
    told = [side.answers[key][0] for side in sides]
    print(
        f"  {case.name}: " + ", ".join(f"exit {it.code}, {it.seconds:.1f} s" for it in told),
        flush=True,
    )


def judged_repositories(
    sides: tuple[Side, Side],
    repositories: list[Repository],
    faults: list[Fault],
    names: random.Random,
    options: argparse.Namespace,
) -> list[Case]:
    sources = {name: Path(place) for name, place in (one.split("=", 1) for one in options.source)}
    cases: list[Case] = []
    for one in repositories:
        folder = cloned(one, options.work.resolve(), sources, options.offline)
        own = cases_of(one, folder, faults, names)
        for case in own:
            judged_case(sides, case, options.rounds)
        cases += own
    return cases


def differing(side: Side, newest_only: int = 0) -> int:
    return sum(
        len({plain(one.said) for one in all_[-newest_only:]}) > 1 for all_ in side.answers.values()
    )


def judged_again(sides: tuple[Side, Side], cases: list[Case]) -> int:
    """The number of the newest rounds that alone tell if an answer changes, or 0 for all."""
    old, new = sides
    is_doubtful = [
        is_worse("fast", middle(old, cases, "seconds"), middle(new, cases, "seconds")),
        is_worse("efficient", middle(old, cases, "processor"), middle(new, cases, "processor")),
        is_worse("deterministic", differing(old), differing(new)),
    ]
    if not any(is_doubtful):
        return 0
    print(
        f"A time or an answer of the same state is worse, so {AGAIN} more rounds tell if it was chance.",
        flush=True,
    )
    for case in cases:
        if not case.planted:
            judged(sides, case, AGAIN)
    return AGAIN


def probed(
    sides: tuple[Side, Side], folder: Path, head: str, held: Cases, options: argparse.Namespace
) -> None:
    """What no change of a repository shows: the guard, the lesson and the pinned tools."""
    answers: dict[str, Reply | None] = {}
    for side in sides:
        installed(side, folder, git(folder, "rev-parse", head))
        guard(side, folder, held["refused"] + held["allowed"])
        side.lessons = learning(side, folder)
        if not options.offline:
            lock = Path(options.old_tools if side.name == "old" else options.new_tools)
            side.behind, side.unknown = behind(json.loads(lock.read_text()), answers)


@dataclass
class Outcome:
    old: dict[str, float]
    new: dict[str, float]
    whole: dict[str, int]
    lost: list[str]
    named: list[str]
    quiet: list[str]
    loud: list[str]


def weighed(
    sides: tuple[Side, Side],
    cases: list[Case],
    held: Cases,
    more: Cases,
    repositories: int,
    newest_only: int,
) -> Outcome:
    fine, same = agreed(*sides, cases), alike(*sides)
    old, new = (numbers(side, cases, held, fine, same, newest_only) for side in sides)
    missed = lost(*sides, cases, held, more)
    named = [
        f"{case.repository} {case.name}: {file} {rule}"
        for case in cases
        if not case.planted
        for file, rule, _ in sides[1].answers[case.repository, case.name][0].findings()
        if rule in fine
    ]
    real = [case for case in cases if not case.planted]
    quiet, loud = gone(*sides, real), gone(sides[1], sides[0], real)
    old["no regressions"], new["no regressions"] = 0, len(missed)
    faults = sum(case.planted is not None and not case.is_added for case in cases)
    whole = {
        "strict": faults,
        "early": faults,
        "deterministic": len(real),
        "secure": len(held["refused"]),
        "any repository": repositories,
    }
    return Outcome(old, new, whole, missed, named, quiet, loud)


def told(
    sides: tuple[Side, Side], outcome: Outcome, said: str, worse: list[str], heading: str
) -> None:
    print(f"\n{heading}\n\n{said}")
    for title, all_ in (
        ("No longer right", outcome.lost),
        ("A new rule names this in a real change, so look if it is right", outcome.named),
        ("No longer named in a real change, so look if it was right", outcome.quiet),
        ("Named anew in a real change", outcome.loud),
        ("Behind", sides[1].behind),
        ("Nobody tells the newest release", sides[1].unknown),
    ):
        print("".join(f"\n{title}: {one}" for one in all_), end="")
    print()
    better = [name for name in QUALITIES if is_worse(name, outcome.new[name], outcome.old[name])]
    print(
        f"Better here: {', '.join(better)}"
        if better
        else "No gain measured here. A change that says it is faster or cheaper has to show it to the reader."
    )
    for name in worse:
        print(f"{name} is worse. Repair it. No text excuses it.")


def run(options: argparse.Namespace) -> int:
    held: Cases = json.loads(options.cases.read_text())
    more = with_more(held, json.loads(options.more.read_text())) if options.more else held
    work = options.work.resolve()
    work.mkdir(parents=True, exist_ok=True)
    chosen = [one for one in held["repositories"] if options.repository in (None, one["name"])]
    if not chosen and options.more:
        brought: Cases = json.loads(options.more.read_text())
        if any(one["name"] == options.repository for one in brought["repositories"]):
            print(f"{options.repository} is new, so the version after this one is compared on it.")
            return 0
    if not chosen:
        raise Trial(f"no repository is called {options.repository}")
    chosen_names = called(work)
    kept = [HERE, options.cases, Path(options.old), Path(options.new)]
    before = [digest(one) for one in kept]
    sides = (side_of("old", options.old, work), side_of("new", options.new, work))
    cases = judged_repositories(sides, chosen, more["faults"], chosen_names, options)
    newest_only = judged_again(sides, cases)
    probed(sides, cases[0].folder, cases[0].head, more, options)
    outcome = weighed(sides, cases, held, more, len(chosen), newest_only)
    if before != [digest(one) for one in kept]:
        raise Trial(
            "a program changed the judge, its cases or a program while it was judged, so this run proves nothing"
        )
    said, worse = table(outcome.old, outcome.new, outcome.whole)
    options.out.write_text(
        json.dumps(
            {
                "programs": {
                    side.name: hashlib.sha256(side.program.read_bytes()).hexdigest()
                    for side in sides
                },
                "cases": len(cases),
                "whole": outcome.whole,
                "old": outcome.old,
                "new": outcome.new,
                "worse": worse,
                "lost": outcome.lost,
                "named": outcome.named,
                "quiet": outcome.quiet,
                "loud": outcome.loud,
                "behind": sides[1].behind,
                "unknown": sides[1].unknown,
                "answers": {
                    side.name: {" ".join(key): all_[0].said for key, all_ in side.answers.items()}
                    for side in sides
                },
            },
            indent=1,
        )
        + "\n"
    )
    told(sides, outcome, said, worse, f"{len(cases)} changes in {len(chosen)} repositories")
    return 1 if worse else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--old", required=True)
    parser.add_argument("--new", required=True)
    parser.add_argument(
        "--old-tools", default="tools.lock.json", help="tools.lock.json of the old version"
    )
    parser.add_argument("--new-tools", default="tools.lock.json")
    parser.add_argument("--cases", type=Path, default=CASES)
    parser.add_argument("--work", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument(
        "--more", type=Path, help="the cases of the change, which only add to those of the judge"
    )
    parser.add_argument("--repository")
    parser.add_argument("--source", action="append", default=[], metavar="NAME=FOLDER")
    parser.add_argument("--rounds", type=int, default=ROUNDS)
    parser.add_argument("--offline", action="store_true", help="asks no registry for newer tools")
    try:
        return run(parser.parse_args())
    except Trial as fault:
        print(f"trial: {fault}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
