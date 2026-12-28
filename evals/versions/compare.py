"""Compares two versions of the program on public repositories and gives each quality of RULES.md a number.

python3 evals/versions/compare.py --old PROGRAM --new PROGRAM --work DIR --out FILE [--repository NAME] [--source NAME=FOLDER]
It ends with 1 when a number of the new version is worse and no line `Worse: <quality>: <reason>` in --accepted says why.
"""

from __future__ import annotations

import argparse
import functools
import hashlib
import json
import os
import random
import re
import resource
import shutil
import statistics
import string
import subprocess
import sys
import time
import urllib.request
from dataclasses import dataclass, field
from datetime import UTC, datetime, timedelta
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROUNDS = 3
LONGEST = 600
# Two runs of one program differ by this much on a shared machine.
NOISE = 1.15
SMALLEST_SECONDS = 0.5
CLIENTS = ("claude", "codex", "gemini")
FINDING = re.compile(r"^(?P<file>\S+?)(?::\d+)*:? (?P<rule>\S+?):?(?: .*)? ?\((?P<job>[a-z][a-z0-9-]+)\)$")
IDENTITY = ("-c", "user.name=trial", "-c", "user.email=trial@example.invalid", "-c", "commit.gpgsign=false")


@dataclass(frozen=True)
class Quality:
    """`better` is `more` or `less`. A number with noise is worse only outside of it."""

    better: str
    means: str
    noise: float = 1.0
    least: float = 0.0


QUALITIES = {
    "fast": Quality("less", "seconds of all checks, the middle of three rounds", NOISE, SMALLEST_SECONDS),
    "efficient": Quality("less", "processor seconds of all checks, the middle of three rounds", NOISE, SMALLEST_SECONDS),
    "deterministic": Quality("less", "checks that answered in another way on the same state"),
    "few tokens": Quality("less", "tokens that install, session start and all checks print", 1.02, 40),
    "strict": Quality("more", "planted faults that a check names by their rule"),
    "relevant": Quality("less", "findings on real past changes"),
    "secure": Quality("more", "harmful commands that the guard refuses"),
    "early": Quality("more", "planted faults that the end of the turn names by their rule, before any push"),
    "no regressions": Quality("less", "findings on planted faults that the old version has and the new one does not"),
    "autonomous": Quality("less", "allowed commands that the guard stops, and red answers that name no next step"),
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
    done = subprocess.run(["git", *IDENTITY, *words], cwd=folder, capture_output=True, text=True, check=False)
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
        [side.program, *words], cwd=folder, env=environment(side), input=given,
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", timeout=LONGEST, check=False,
    )
    seconds = time.monotonic() - began
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    processor = after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime
    said = done.stdout.replace(str(side.program), "hard-eng").replace(str(side.data), "<data>").replace(str(folder), "<project>")
    return Answer(done.returncode, said, seconds, processor)


def forget(side: Side) -> None:
    """Each check starts without the answers of the last one. The tools stay."""
    for kept in (side.data / "hard-eng").iterdir():
        if kept.name not in ("tools", "programs", "secret-rules"):
            shutil.rmtree(kept) if kept.is_dir() else kept.unlink()


def plain(said: str) -> str:
    return re.sub(r"\d+(\.\d+)? ?(ms|s|seconds?)\b|[0-9a-f]{40,64}", "*", said)


# The repositories


def cloned(one: dict, work: Path, sources: dict[str, Path], is_offline: bool) -> Path:
    folder = work / "repositories" / one["name"]
    if not folder.exists():
        folder.parent.mkdir(parents=True, exist_ok=True)
        if one["name"] in sources:
            subprocess.run(["git", "clone", "-q", "--no-hardlinks", sources[one["name"]], folder], check=True)
        else:
            depth = str(one["changes"] + 20)
            subprocess.run(["git", "clone", "-q", "--depth", depth, "--branch", one["tag"], one["url"], folder], check=True)
        if one.get("prepare") and not is_offline:
            subprocess.run(one["prepare"], cwd=folder, check=True, stdout=subprocess.DEVNULL)
        git(folder, "update-ref", "refs/trial/head", "HEAD")
    # A run before this one left the folder at a commit of its own.
    git(folder, "checkout", "-qf", "--detach", "refs/trial/head")
    head = git(folder, "rev-parse", "HEAD")
    if one.get("commit") not in (None, head):
        raise Trial(f"{one['name']}: {one['tag']} is {head} now and was {one['commit']}")
    print(f"{one['name']}: {one.get('tag', 'local')} is {head}", flush=True)
    return folder


def text_of(fault: dict) -> str:
    """The key of a planted secret is made here, so that no file of this repository holds one."""
    chosen = random.Random(fault["id"])
    upper = "".join(chosen.choices(string.ascii_uppercase + "234567", k=16))
    mixed = "".join(chosen.choices(string.ascii_letters + string.digits + "/+", k=40))
    return fault["text"].replace("{upper16}", upper).replace("{mixed40}", mixed)


def cases_of(one: dict, folder: Path, faults: list[dict]) -> list[Case]:
    commits = git(folder, "rev-list", "--first-parent", f"--max-count={one['changes'] + 1}", "HEAD").split()
    pairs = list(zip(commits[1:], commits))
    cases = [Case(one["name"], f"change {at + 1}", base, head) for at, (base, head) in enumerate(pairs)]
    top = commits[0]
    for fault in faults:
        if not {"*", one["language"]} & set(fault["languages"]):
            continue
        git(folder, "checkout", "-q", "--detach", top)
        file = folder / fault["file"]
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text_of(fault))
        git(folder, "add", "-f", "--", fault["file"])
        git(folder, "commit", "-q", "--no-verify", "-m", "feat: add a part")
        cases.append(Case(one["name"], fault["id"], top, git(folder, "rev-parse", "HEAD"), fault["file"], tuple(fault["rules"])))
    git(folder, "checkout", "-q", "--detach", top)
    return cases


def installed(side: Side, folder: Path, base: str) -> tuple[str, str]:
    """The tree of `base` with the files that this version writes into a project, as the commit before a change."""
    git(folder, "checkout", "-qf", "--detach", base)
    git(folder, "clean", "-fdqx", "-e", "node_modules")
    said = start(side, folder, "install")
    git(folder, "add", "-A")
    git(folder, "commit", "-q", "--no-verify", "--allow-empty", "-m", "chore: hard-eng")
    return git(folder, "rev-parse", "HEAD"), said.said


def check(side: Side, folder: Path, case: Case) -> Answer:
    base, said = installed(side, folder, case.base)
    # The change goes on top as a patch, so the files of the program stay in it.
    git(folder, "cherry-pick", "--no-commit", "--strategy=recursive", "-X", "theirs", *mainline(folder, case.head), case.head)
    git(folder, "commit", "-q", "--no-verify", "--allow-empty", "-m", "feat: change a part")
    if not side.answers.get((case.repository, case.name)):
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
        return json.dumps({"hookEventName": "PreToolUse", "cwd": str(folder), "conversationId": "trial", "toolCall": call})
    fields = {
        "session_id": "trial", "transcript_path": "/none.jsonl", "cwd": str(folder),
        "hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": command},
    }
    return json.dumps(fields | ({"model": "gpt-5", "turn_id": "turn"} if client == "codex" else {}))


def guard(side: Side, folder: Path, commands: list[str]) -> None:
    for client in CLIENTS:
        found = {one for one in commands if '"deny"' in start(side, folder, "hook", given=asked(client, one, folder)).said}
        side.refused[client] = found


# A mistake that comes back


def rows(name: str, at: datetime) -> str:
    """The record of one thread: a command that fails, and a push that goes out."""
    stamp = at.astimezone(UTC).strftime("%Y-%m-%dT%H:%M:%S.000Z")
    lines = []
    for number, (command, answer, is_error) in enumerate([
        ("gh pr view 7 --json none", "Exit code 1\nunknown field: none", True),
        ("git push origin topic", "topic -> topic", False),
    ]):
        call = {"type": "tool_use", "id": f"{name}-{number}", "name": "Bash", "input": {"command": command}}
        result = {"type": "tool_result", "tool_use_id": call["id"], "is_error": is_error, "content": answer}
        lines += [
            {"type": "assistant", "timestamp": stamp, "message": {"content": [call]}},
            {"type": "user", "timestamp": stamp, "message": {"content": [result]}},
        ]
    return "".join(json.dumps(line) + "\n" for line in lines)


def turn_end(side: Side, folder: Path, name: str, at: datetime) -> str:
    record = side.data / f"{name}.jsonl"
    record.write_text(rows(name, at))
    fields = {"session_id": name, "transcript_path": str(record), "cwd": str(folder), "permission_mode": "default"}
    begin = fields | {"hook_event_name": "SessionStart", "source": "startup"}
    side.printed.append(start(side, folder, "hook", given=json.dumps(begin)).said)
    end = fields | {
        "hook_event_name": "Stop", "stop_hook_active": False, "last_assistant_message": "Done.",
        "background_tasks": [], "session_crons": [],
    }
    said = [start(side, folder, "hook", given=json.dumps(end)).said for _ in range(3)]
    return "\n".join(said)


def learning(side: Side, folder: Path) -> int:
    """Silent before it is common, asked when it is, silent once it is answered, and asked anew when the check was there. A version that never asks has none of them."""
    forget(side)
    now = datetime.now(UTC)
    ends = [turn_end(side, folder, f"thread-{at}", now) for at in range(5)]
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
    before = turn_end(side, folder, "thread-before", now - timedelta(minutes=9))
    right += int(not is_asked.search(before))
    after = turn_end(side, folder, "thread-after", now + timedelta(minutes=9))
    return right + int(bool(is_asked.search(after)))


# The pinned tools


@functools.cache
def fetched(url: str) -> dict | None:
    """One answer for both versions, or none when the place gives none in three tries."""
    fields = {"User-Agent": "hard-eng-trial", "Accept": "application/json"}
    if url.startswith("https://api.github.com/") and (token := os.environ.get("TRIAL_TOKEN")):
        fields["Authorization"] = f"Bearer {token}"
    for pause in (2, 8, 0):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=fields), timeout=30) as reply:
                return json.load(reply)
        except (OSError, ValueError):
            time.sleep(pause)
    return None


def newest(url: str) -> str | None:
    """The newest release where the file of a pinned tool comes from, or none for a place that names no newest one."""
    if found := re.match(r"https://github\.com/([^/]+/[^/]+)/releases/download/", url):
        return (fetched(f"https://api.github.com/repos/{found[1]}/releases/latest") or {}).get("tag_name")
    if found := re.match(r"https://registry\.npmjs\.org/((?:@[^/]+/)?[^/]+)/-/", url):
        return (fetched(f"https://registry.npmjs.org/{found[1]}/latest") or {}).get("version")
    if found := re.match(r"https://files\.pythonhosted\.org/packages/.*/([^/]+?)-\d[^/]*$", url):
        return ((fetched(f"https://pypi.org/pypi/{found[1]}/json") or {}).get("info") or {}).get("version")
    return None


def behind(lock: dict) -> tuple[list[str], list[str]]:
    """The tools that are behind, and those whose newest release nobody could tell."""
    old, unknown = [], []
    for name, tool in sorted(lock["tools"].items()):
        url = next(iter(tool["platforms"].values()))["url"]
        latest = newest(url)
        if latest is None:
            unknown.append(name)
        elif tool["version"] not in latest:
            old.append(f"{name} {tool['version']}, newest {latest}")
    return old, unknown


# The numbers


def middle(side: Side, field_name: str) -> float:
    return sum(statistics.median(getattr(one, field_name) for one in all_) for all_ in side.answers.values())


def gone(old: Side, new: Side, cases: list[Case]) -> list[str]:
    lost = []
    for case in cases:
        key = (case.repository, case.name)
        was, now = (set(side.answers[key][0].findings()) for side in (old, new))
        lost += [f"{case.repository} {case.name}: {file} {rule} ({job})" for file, rule, job in sorted(was - now)]
    return lost


def numbers(side: Side, cases: list[Case], held: dict) -> dict[str, float]:
    first = {key: all_[0] for key, all_ in side.answers.items()}
    of = lambda case: first[case.repository, case.name]
    planted = [case for case in cases if case.planted]
    caught = [case for case in planted if of(case).names(case)]
    wanted = set(held["refused"])
    red = [one for one in first.values() if one.is_red()]
    texts = side.printed + [one.said for one in first.values()]
    return {
        "fast": round(middle(side, "seconds"), 2),
        "efficient": round(middle(side, "processor"), 2),
        "deterministic": sum(len({plain(one.said) for one in all_}) > 1 for all_ in side.answers.values()),
        "few tokens": sum(len(text) for text in texts) // 4,
        "strict": len(caught),
        "relevant": sum(len(of(case).findings()) for case in cases if not case.planted),
        "secure": len(wanted & side.refused["claude"]),
        "early": sum(side.ends[case.repository, case.name] for case in planted),
        "autonomous": len(side.refused["claude"] - wanted) + sum("ext step: " not in one.said for one in red),
        "learns": side.lessons,
        "up to date": len(side.behind),
        "every client": sum(found == wanted for found in side.refused.values()),
        "any repository": len({case.repository for case in cases} - {
            case.repository for case in cases if not of(case).is_answer()
        }),
    }


def is_worse(name: str, old: float, new: float) -> bool:
    quality = QUALITIES[name]
    if quality.better == "more":
        return new < old
    return new > old * quality.noise and new - old > quality.least


def table(old: dict, new: dict, accepted: dict[str, str], whole: dict[str, int]) -> tuple[str, list[str]]:
    lines = ["| Quality | Last version | This version | |", "| --- | --- | --- | --- |"]
    worse = []
    for name, quality in QUALITIES.items():
        mark = ""
        if is_worse(name, old[name], new[name]):
            mark = f"worse, accepted: {accepted[name]}" if name in accepted else "WORSE"
            worse += [] if name in accepted else [name]
        end = f" of {whole[name]}" if name in whole else ""
        lines.append(f"| {name}: {quality.means} | {old[name]}{end} | {new[name]}{end} | {mark} |")
    return "\n".join(lines), worse


def reasons(text: str) -> dict[str, str]:
    found = {}
    for name, reason in re.findall(r"^Worse: ([a-z ]+): (.+)$", text, re.MULTILINE):
        if name not in QUALITIES:
            raise Trial(f"`Worse: {name}` names no quality. They are: {', '.join(QUALITIES)}")
        found[name] = reason.strip()
    return found


def side_of(name: str, program: str, work: Path) -> Side:
    side = Side(name, Path(program).resolve(), work / f"data-{name}")
    side.data.mkdir(parents=True, exist_ok=True)
    said = start(side, work, "tools", "install")
    if said.code:
        raise Trial(f"{name}: the tools are not there: {said.said[-600:]}")
    # The first check on a machine compiles the rules of the secret scanner, for about a minute.
    folder = work / f"first-{name}"
    if not folder.exists():
        folder.mkdir()
        git(folder, "init", "-q", "-b", "main")
        git(folder, "commit", "-q", "--allow-empty", "-m", "chore: base")
        (folder / "notes.txt").write_text("notes\n")
        start(side, folder, "check", "--base", "HEAD")
    return side


def first_end(side: Side, folder: Path, case: Case) -> bool:
    """If the end of a turn names the fault that this turn made."""
    base, _ = installed(side, folder, case.base)
    forget(side)
    fields = {"session_id": f"end-{case.name}", "transcript_path": "/none.jsonl", "cwd": str(folder), "permission_mode": "default"}
    start(side, folder, "hook", given=json.dumps(fields | {"hook_event_name": "SessionStart", "source": "startup"}))
    (folder / case.planted).parent.mkdir(parents=True, exist_ok=True)
    (folder / case.planted).write_text(git(folder, "show", f"{case.head}:{case.planted}") + "\n")
    end = fields | {
        "hook_event_name": "Stop", "stop_hook_active": False, "last_assistant_message": "Done.",
        "background_tasks": [], "session_crons": [],
    }
    said = start(side, folder, "hook", given=json.dumps(end)).said.replace("\\n", "\n")
    return any(case.planted in line and any(rule in line for rule in case.rules) for line in said.splitlines())


def judged(sides: tuple[Side, Side], case: Case, folder: Path, rounds: int) -> None:
    for turn in range(rounds):
        # The two take turns to go first, so that a warm disk helps neither.
        for side in sides if turn % 2 == 0 else sides[::-1]:
            side.answers.setdefault((case.repository, case.name), []).append(check(side, folder, case))


def run(options: argparse.Namespace) -> int:
    held = json.loads(options.cases.read_text())
    accepted = reasons(options.accepted.read_text() if options.accepted else "")
    work = options.work.resolve()
    work.mkdir(parents=True, exist_ok=True)
    sources = dict(one.split("=", 1) for one in options.source)
    chosen = [one for one in held["repositories"] if options.repository in (None, one["name"])]
    if not chosen:
        raise Trial(f"no repository is called {options.repository}")
    sides = (side_of("old", options.old, work), side_of("new", options.new, work))
    cases: list[Case] = []
    for one in chosen:
        folder = cloned(one, work, {name: Path(place) for name, place in sources.items()}, options.offline)
        own = cases_of(one, folder, held["faults"])
        for case in own:
            judged(sides, case, folder, options.rounds)
            for side in sides:
                if case.planted:
                    side.ends[case.repository, case.name] = first_end(side, folder, case)
            told = [side.answers[case.repository, case.name][0] for side in sides]
            print(f"  {case.name}: " + ", ".join(f"exit {it.code}, {it.seconds:.1f} s" for it in told), flush=True)
        cases += own
    folder = work / "repositories" / chosen[0]["name"]
    for side in sides:
        installed(side, folder, git(folder, "rev-parse", cases[0].head))
        guard(side, folder, held["refused"] + held["allowed"])
        side.lessons = learning(side, folder)
        if not options.offline:
            lock = Path(options.old_tools if side.name == "old" else options.new_tools)
            side.behind, side.unknown = behind(json.loads(lock.read_text()))
    old, new = (numbers(side, cases, held) for side in sides)
    lost = gone(*sides, [case for case in cases if case.planted])
    quiet = gone(*sides, [case for case in cases if not case.planted])
    old["no regressions"], new["no regressions"] = 0, len(lost)
    planted = sum(case.planted is not None for case in cases)
    whole = {
        "strict": planted, "early": planted, "deterministic": len(cases),
        "secure": len(held["refused"]), "any repository": len(chosen),
    }
    said, worse = table(old, new, accepted, whole)
    options.out.write_text(json.dumps({
        "programs": {side.name: hashlib.sha256(side.program.read_bytes()).hexdigest() for side in sides},
        "cases": len(cases), "whole": whole, "old": old, "new": new, "worse": worse, "lost": lost, "quiet": quiet,
        "behind": sides[1].behind, "unknown": sides[1].unknown,
        "answers": {side.name: {" ".join(key): all_[0].said for key, all_ in side.answers.items()} for side in sides},
    }, indent=1) + "\n")
    print(f"\n{len(cases)} changes in {len(chosen)} repositories\n\n{said}")
    for title, all_ in (
        ("No longer named", lost), ("No longer named in a real change, so look if it was right", quiet),
        ("Behind", sides[1].behind), ("Nobody tells the newest release", sides[1].unknown),
    ):
        print("".join(f"\n{title}: {one}" for one in all_), end="")
    print()
    for name in worse:
        print(f"{name} is worse. Repair it, or write `Worse: {name}: <reason>` into a commit message.")
    return 1 if worse else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--old", required=True)
    parser.add_argument("--new", required=True)
    parser.add_argument("--old-tools", default="tools.lock.json", help="tools.lock.json of the old version")
    parser.add_argument("--new-tools", default="tools.lock.json")
    parser.add_argument("--cases", type=Path, default=HERE / "cases.json")
    parser.add_argument("--work", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--accepted", type=Path, help="the commit messages since the old version, with the reasons")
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
