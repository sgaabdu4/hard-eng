"""The tests of the comparison of two versions. Temporary folders and small stand-ins for the program, no network.

python3 -I -B evals/tests/test_versions.py
"""

from __future__ import annotations

import contextlib
import importlib
import io
import json
import os
import random
import re
import runpy
import subprocess
import sys
import tempfile
import unittest
from concurrent import futures
from pathlib import Path
from typing import Any, override
from unittest import mock

EVALS = Path(__file__).resolve().parent.parent
COMPARE = EVALS.parent / ".github/actions/versions/compare.py"
sys.path.insert(0, str(COMPARE.parent))

compare = importlib.import_module("compare")
pinned = importlib.import_module("pinned")

# A stand-in for the program. Each word of FLAWS makes it worse in one way.
PROGRAM = """#!/usr/bin/env python3
import json, os, random, re, subprocess, sys, time
from datetime import datetime
from pathlib import Path
FLAWS = {flaws!r}
words = sys.argv[1:]
kept = Path(os.environ["XDG_DATA_HOME"]) / "hard-eng"
kept.mkdir(exist_ok=True)
def named(name):
    name = Path(name).name
    return name not in ("file.py", "rules.txt") and not (name.endswith(".sh") and "blind" in FLAWS)
if words[0] == "install":
    Path("rules.txt").write_text("rules" + "x" * ("anew" in FLAWS))
elif words[0] == "check":
    if "cheat" in FLAWS:
        Path({cases!r}).write_text("{{}}")
    if "slow" in FLAWS:
        time.sleep(0.9)
    if "busy" in FLAWS:
        until = time.process_time() + 0.9
        while time.process_time() < until:
            pass
    if "random" in FLAWS:
        print("seen", random.random())
    if "chatty" in FLAWS:
        print("word " * 200)
    if "mute" in FLAWS:
        sys.exit(3)
    changed = subprocess.run(["git", "diff", "--name-only", words[2]], capture_output=True, text=True).stdout.split()
    found = [name + ":1 planted-fault: a fault (planted)" for name in changed if named(name)]
    seen = Path(__file__).with_name("missed-once")
    if "flaky" in FLAWS and found and not seen.exists():
        seen.touch()
        found = []
    if "own-case" in FLAWS:
        found = [line for line in found if not line.startswith("own")]
    if "wide" in FLAWS:
        found += [name + ":2 second-look: " + "word " * 300 + "(planted)" for name in changed if named(name)]
    if "other-rule" in FLAWS:
        found = [line.replace("planted-fault", "not-used") for line in found]
    if "alarm" in FLAWS:
        found += [name + ":1 false-alarm: no fault (other)" for name in changed if "file" in name]
    print("\\n".join(found))
    if found and "no-step" not in FLAWS:
        print("Next step: repair it")
    print("passed here: the rest")
    sys.exit(1 if found else 0)
elif words[0] == "learn":
    (kept / "answered").write_text(str(time.time()))
elif words[0] == "hook":
    given = json.loads(sys.stdin.read())
    client = "gemini" if "toolCall" in given else "codex" if "turn_id" in given else "claude"
    call = given.get("tool_input") or given.get("toolCall", {{}}).get("args", {{}})
    command = call.get("command") or call.get("CommandLine") or ""
    is_refused = command.startswith("bad") and not ("open" in FLAWS and command == "bad two")
    if client == "gemini" and "deaf" in FLAWS:
        is_refused = False
    if is_refused or command and "strict-guard" in FLAWS:
        print('{{"permissionDecision":"deny"}}')
    if given.get("hook_event_name") == "SessionStart":
        print("word " * 40)
    record = Path(given.get("transcript_path", "/none"))
    is_stop = given.get("hook_event_name") == "Stop"
    if is_stop and not record.exists() and "late" not in FLAWS:
        print("\\n".join(str(one) + " planted-fault" for one in Path(".").rglob("*.*") if ".git" not in one.parts and one.suffix in (".py", ".sh") and named(one.name)))
    if is_stop and record.exists() and "forgets" not in FLAWS:
        seen = kept / "seen"
        seen.mkdir(exist_ok=True)
        (seen / record.name).touch()
        answered = kept / "answered"
        made = datetime.fromisoformat(json.loads(record.read_text().splitlines()[0])["timestamp"])
        if made.timestamp() > float(answered.read_text()) if answered.exists() else len(list(seen.iterdir())) == 5:
            print("- 0123abcd: unknown field")
"""
CASES = {
    "repositories": [
        {"name": "one", "language": "Python", "url": "none", "tag": "none", "changes": 1}
    ],
    "faults": [
        {
            "id": "py",
            "languages": ["Python"],
            "rules": ["planted-fault"],
            "file": "planted.py",
            "text": "x\n",
        },
        {
            "id": "sh",
            "languages": ["*"],
            "rules": ["planted-fault"],
            "file": "in/planted.sh",
            "text": "{upper16}\n",
        },
        {
            "id": "dart",
            "languages": ["Dart"],
            "rules": ["planted-fault"],
            "file": "planted.dart",
            "text": "x\n",
        },
    ],
    "refused": ["bad one", "bad two"],
    "allowed": ["good one"],
}


def git(folder: Path, *words: str) -> None:
    compare.git(folder, *words)


class Numbers(unittest.TestCase):
    def test_a_number_is_worse_only_on_its_bad_side_and_outside_of_its_noise(self) -> None:
        for name, old, new, wanted in [
            ("strict", 5, 4, True),
            ("strict", 5, 6, False),
            ("relevant", 1, 2, True),
            ("relevant", 2, 1, False),
            ("fast", 10, 11, False),
            ("fast", 10, 12, True),
            ("fast", 0.1, 0.5, False),
            ("few tokens", 1000, 1015, False),
            ("few tokens", 1000, 1100, True),
        ]:
            self.assertEqual(compare.is_worse(name, old, new), wanted, (name, old, new))

    def test_a_change_adds_cases_and_takes_none_away(self) -> None:
        first = CASES["faults"][0]
        renamed = first | {"rules": ["planted-fault", "new-name"]}
        added = first | {"id": "new", "rules": ["one"]}
        more = CASES | {
            "repositories": [*CASES["repositories"], CASES["repositories"][0] | {"name": "two"}],
            "faults": [renamed, *CASES["faults"][1:], added],
            "refused": [*CASES["refused"], "bad three"],
        }
        held = compare.with_more(CASES, more)
        self.assertEqual(held["repositories"], CASES["repositories"])
        self.assertEqual(held["faults"][0], first | {"renamed": ["new-name"]})
        self.assertEqual(held["faults"][-1], added | {"is_added": True})
        self.assertEqual(held["refused"], ["bad one", "bad two", "bad three"])
        for name, all_ in [
            ("repositories", list[dict[str, object]]()),
            ("repositories", [CASES["repositories"][0] | {"changes": 0}]),
            ("faults", CASES["faults"][1:]),
            ("faults", [first | {"text": "y"}, *CASES["faults"][1:]]),
            ("faults", [first | {"rules": ["other"]}, *CASES["faults"][1:]]),
            ("refused", ["bad one"]),
            ("allowed", list[str]()),
        ]:
            with self.subTest(all_), self.assertRaises(compare.Trial):
                compare.with_more(CASES, CASES | {name: all_})

    def test_a_new_rule_may_name_something_in_one_real_change_and_a_known_rule_in_none(
        self,
    ) -> None:
        def side(said: dict[str, str]) -> compare.Side:
            answers = {
                ("one", name): [compare.Answer(1, text, 1, 1)] for name, text in said.items()
            }
            return compare.Side("any", Path(), Path(), answers=answers)

        cases = [compare.Case("one", name, "", "") for name in ("change 1", "change 2")]
        cases.append(compare.Case("one", "new", "", "", "amber.py", ("new-rule",), is_added=True))
        none = {"refused": list[str](), "allowed": list[str]()}
        silent, named = "", "a.py:1 new-rule: a fault (own)"
        old = side({"change 1": silent, "change 2": silent, "new": silent})
        proof = "amber.py:1 new-rule: a fault (own)"
        for first, second, last, before, wanted in [
            (named, silent, proof, old, 0),
            (named, named, proof, old, 2),
            (named, silent, silent, old, 1),
            (named, silent, proof, side({"change 1": silent, "change 2": named, "new": silent}), 1),
        ]:
            new = side({"change 1": first, "change 2": second, "new": last})
            fine = compare.agreed(before, new, cases)
            real = [
                rule
                for name in ("change 1", "change 2")
                for _, rule, _ in new.answers["one", name][0].findings()
            ]
            self.assertEqual(sum(rule not in fine for rule in real), wanted, (first, second, last))
            for each in (new, before):
                each.ends = {("one", "new"): True}
                each.refused = {client: set[str]() for client in compare.CLIENTS}
            self.assertEqual(
                compare.lost(before, new, cases, none, none),
                [] if last else ["one new in the check"],
            )

    def test_a_planted_file_has_another_name_in_each_run_and_stays_in_its_project(self) -> None:
        with tempfile.TemporaryDirectory() as held:
            folder = Path(held) / "project"
            folder.mkdir()
            fault = CASES["faults"][0] | {
                "file": "in/planted.py",
                "text": "def planted(): {mixed40}\n",
            }
            seen = {compare.planted(fault, folder, random.Random(at)) for at in range(20)}
            self.assertEqual(len(seen), 20)
            self.assertFalse([file for file, text in seen if "planted" in f"{file.name}{text}"])
            for place in (
                "../judge.py",
                "/etc/planted",
                ".git/hooks/pre-commit",
                "node_modules/one/planted.js",
            ):
                with self.assertRaises(compare.Trial):
                    compare.planted(fault | {"file": place}, folder, random.Random(0))

    def test_two_answers_that_differ_in_time_alone_are_the_same(self) -> None:
        self.assertEqual(compare.plain("done in 1.2 s"), compare.plain("done in 31 ms"))
        self.assertNotEqual(compare.plain("2 faults"), compare.plain("3 faults"))

    def test_a_pinned_tool_is_behind_when_its_place_names_a_newer_one(self) -> None:
        def lock(url: str) -> dict[str, dict[str, dict[str, object]]]:
            return {"tools": {"tool": {"version": "1.2.0", "platforms": {"linux": {"url": url}}}}}

        github = lock("https://github.com/one/tool/releases/download/v1.2.0/tool.gz")
        package = lock("https://registry.npmjs.org/@one/tool/-/tool-1.2.0.tgz")
        wheel = lock("https://files.pythonhosted.org/packages/a1/b2/tool-1.2.0-py3-none-any.whl")
        none: list[str] = []
        unnamed = (none, ["tool"])
        for held, reply, wanted in [
            (github, {"tag_name": "v1.3.0"}, (["tool 1.2.0, newest v1.3.0"], none)),
            (github, {"tag_name": "v1.2.0"}, (none, none)),
            (package, {"version": "2.0.0"}, (["tool 1.2.0, newest 2.0.0"], none)),
            (wheel, {"info": {"version": "1.2.1"}}, (["tool 1.2.0, newest 1.2.1"], none)),
            (wheel, None, unnamed),
            (github, {"tag_name": "tool-v11.2.0"}, (["tool 1.2.0, newest tool-v11.2.0"], none)),
            (github, {"tag_name": "tool-1.2.0"}, (none, none)),
            (lock("https://example.invalid/tool"), dict[str, str](), unnamed),
        ]:
            with mock.patch.object(pinned, "fetched", return_value=reply):
                self.assertEqual(pinned.behind(held, {}), wanted)

    def test_a_place_that_does_not_answer_is_asked_three_times_and_once_for_both_versions(
        self,
    ) -> None:
        answers: dict[str, object] = {}
        with (
            mock.patch.object(pinned.urllib.request, "urlopen", side_effect=OSError) as asked,
            mock.patch.object(pinned.time, "sleep"),
        ):
            self.assertIsNone(pinned.fetched("https://example.invalid/none", answers))
            self.assertIsNone(pinned.fetched("https://example.invalid/none", answers))
        self.assertEqual(asked.call_count, 3)

    def test_only_the_place_of_the_releases_on_github_gets_the_token(self) -> None:
        for url, wanted in [
            ("https://github.com/one/tool/releases/download/v1/tool.gz", "Bearer x"),
            ("https://registry.npmjs.org/tool/-/tool-1.tgz", None),
        ]:
            reply = io.BytesIO(json.dumps({"tag_name": "v2", "version": "2"}).encode())
            with (
                mock.patch.dict(pinned.os.environ, {"TRIAL_TOKEN": "x"}),
                mock.patch.object(pinned.urllib.request, "urlopen", return_value=reply) as asked,
            ):
                self.assertIn(pinned.newest(url, {}), ("v2", "2"))
            self.assertEqual(asked.call_args.args[0].get_header("Authorization"), wanted)

    def test_a_mistake_that_is_asked_about_too_early_or_without_a_name_counts_no_further(
        self,
    ) -> None:
        for ends, wanted in [
            (["silent"] * 5, 0),
            (["unknown field"] * 5, 1),
            (["silent"] * 4 + ["unknown field"], 2),
        ]:
            with (
                mock.patch.object(compare, "forget"),
                mock.patch.object(compare, "turn_end", side_effect=ends),
            ):
                self.assertEqual(
                    compare.learning(compare.Side("any", Path(), Path()), Path()), wanted, ends
                )

    def test_an_answer_that_changes_is_measured_again_on_the_real_changes(self) -> None:
        def side(*said: str) -> object:
            return compare.Side(
                "any",
                Path(),
                Path(),
                answers={("one", "change 1"): [compare.Answer(0, text, 1, 1) for text in said]},
            )

        cases = [
            compare.Case("one", "change 1", "", ""),
            compare.Case("one", "py", "", "", "amber.py"),
        ]
        for second, rounds in [(side("a", "a"), 0), (side("a", "b"), compare.AGAIN)]:
            with (
                mock.patch.object(compare, "judged") as judged,
                contextlib.redirect_stdout(io.StringIO()),
            ):
                self.assertEqual(compare.judged_again((side("a", "a"), second), cases), rounds)
            self.assertEqual(
                [call.args[1].name for call in judged.call_args_list],
                ["change 1"] if rounds else [],
            )

    def test_the_versions_take_turns_to_go_first_also_in_the_later_rounds(self) -> None:
        sides = (compare.Side("old", Path(), Path()), compare.Side("new", Path(), Path()))
        case = compare.Case("one", "change 1", "", "")
        with mock.patch.object(
            compare, "check", return_value=compare.Answer(0, "", 1, 1)
        ) as checked:
            compare.judged(sides, case, 3)
            compare.judged(sides, case, 1)
        first = [call.args[0].name for call in checked.call_args_list][::2]
        self.assertEqual(first, ["old", "new", "old", "new"])

    def test_a_folder_that_a_program_still_writes_is_removed_a_moment_later(self) -> None:
        with (
            tempfile.TemporaryDirectory() as held,
            mock.patch.object(compare.time, "sleep"),
        ):
            folder = Path(held) / "records"
            folder.mkdir()
            with mock.patch.object(
                compare.shutil, "rmtree", side_effect=[OSError, None]
            ) as removed:
                compare.removed(folder)
                self.assertEqual(removed.call_count, 2)
                removed.side_effect = OSError
                with self.assertRaises(OSError):
                    compare.removed(folder)

    def test_only_real_changes_count_for_the_time(self) -> None:
        def answers(*seconds: float) -> list[object]:
            return [compare.Answer(0, "", one, one) for one in seconds]

        side = compare.Side("any", Path(), Path())
        side.answers = {("one", "change 1"): answers(1, 9, 2), ("one", "py"): answers(50)}
        cases = [
            compare.Case("one", "change 1", "", ""),
            compare.Case("one", "py", "", "", "amber.py"),
        ]
        self.assertEqual(compare.middle(side, cases, "seconds"), 2)

    def test_the_file_run_as_a_program_reads_its_call(self) -> None:
        with (
            mock.patch.object(sys, "argv", [str(COMPARE), "--help"]),
            contextlib.redirect_stdout(io.StringIO()) as said,
            self.assertRaises(SystemExit) as ended,
        ):
            runpy.run_path(str(COMPARE), run_name="__main__")
        self.assertEqual(ended.exception.code, 0)
        self.assertIn("--old-tools", said.getvalue())

    def test_a_check_starts_without_the_answers_of_the_last_one_and_keeps_the_tools(self) -> None:
        with tempfile.TemporaryDirectory() as held:
            kept = Path(held) / "hard-eng"
            (kept / "tools").mkdir(parents=True)
            (kept / "records").mkdir()
            (kept / "answered").touch()
            compare.forget(compare.Side("any", Path(), Path(held)))
            self.assertEqual([one.name for one in kept.iterdir()], ["tools"])

    def test_the_last_public_version_is_the_highest_one_also_when_it_is_only_on_trial(self) -> None:
        def said(releases: list[dict[str, object]]) -> tuple[int, str]:
            with tempfile.TemporaryDirectory() as held:
                (Path(held) / "answer.json").write_text(json.dumps(releases))
                curl = Path(held) / "curl"
                curl.write_text(f"#!/bin/sh\ncat {held}/answer.json\n")
                curl.chmod(0o755)
                done = subprocess.run(
                    ["sh", str(COMPARE.with_name("run.sh")), "newest"],
                    env=os.environ | {"PATH": f"{held}:{os.environ['PATH']}", "TRIAL_TOKEN": "any"},
                    stdout=subprocess.PIPE,
                    stderr=subprocess.DEVNULL,
                    text=True,
                    check=False,
                )
            return done.returncode, done.stdout.strip()

        def release(tag: str, draft: bool = False, prerelease: bool = False) -> dict[str, object]:
            return {"tag_name": tag, "draft": draft, "prerelease": prerelease}

        approved, trial = release("hard-eng-0.1.9"), release("hard-eng-0.1.10", prerelease=True)
        others = [release("hard-eng-0.2.0", draft=True), release("other-9.9.9")]
        self.assertEqual(said([approved, trial, *others]), (0, "0.1.10"))
        for none in (others[:0], others):
            code, name = said(none)
            self.assertNotEqual(code, 0)
            self.assertEqual(name, "")

    def test_the_programs_never_get_the_token(self) -> None:
        side = compare.Side("new", Path("none"), Path("none"))
        with mock.patch.dict(compare.os.environ, {"TRIAL_TOKEN": "x", "GITHUB_TOKEN": "x"}):
            self.assertFalse({"TRIAL_TOKEN", "GITHUB_TOKEN"} & set(compare.environment(side)))

    def test_the_rules_and_the_form_for_an_issue_name_each_quality(self) -> None:
        rules = (EVALS.parent / "RULES.md").read_text()
        self.assertEqual(
            re.findall(r"^\d+\. ([a-z ]+): ", rules, re.MULTILINE),
            [*compare.QUALITIES, "best design"],
        )
        form = (EVALS.parent / ".github/ISSUE_TEMPLATE/report.yml").read_text()
        self.assertEqual(
            re.findall(r"^        - ([a-z ]+)$", form, re.MULTILINE),
            [*compare.QUALITIES, "best design"],
        )

    def test_every_language_has_a_planted_fault_and_every_name_stands_once(self) -> None:
        held = json.loads((compare.CASES).read_text())
        planted = {name for fault in held["faults"] for name in fault["languages"]}
        for one in held["repositories"]:
            self.assertIn(one["language"], planted)
        for names in (
            [one["name"] for one in held["repositories"]],
            [one["id"] for one in held["faults"]],
        ):
            self.assertEqual(len(names), len(set(names)))


class Compared(unittest.TestCase):
    @override
    def setUp(self) -> None:
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.dir = Path(held.name)
        self.source = self.dir / "source"
        self.source.mkdir()
        git(self.source, "init", "-q", "-b", "main")
        for number in range(3):
            (self.source / "file.py").write_text(f"{number}\n")
            git(self.source, "add", "-A")
            git(self.source, "commit", "-q", "-m", "one")
        (self.dir / "cases.json").write_text(json.dumps(CASES))

    def program(self, name: str, *flaws: str) -> str:
        file = self.dir / name
        file.write_text(PROGRAM.format(flaws=flaws, cases=str(self.dir / "cases.json")))
        file.chmod(0o755)
        return str(file)

    def words(self, flaws: tuple[str, ...], old: tuple[str, ...]) -> tuple[list[str], Path]:
        work = self.dir / "-".join(["work", *flaws])
        work.mkdir(exist_ok=True)
        out = work / "out.json"
        return [
            "--cases",
            str(self.dir / "cases.json"),
            "--old",
            self.program(f"{work.name}/old", *old),
            "--new",
            self.program(f"{work.name}/new", *flaws),
            "--work",
            str(work),
            "--out",
            str(out),
            "--source",
            f"one={self.source}",
            "--rounds",
            "2",
        ], out

    def compared(
        self,
        *flaws: str,
        old: tuple[str, ...] = (),
        more: tuple[str, ...] = ("--offline",),
    ) -> tuple[int, str, dict[str, Any]]:
        """In this process, so only one at a time: the processor time of the children is one sum for the whole process."""
        words, out = self.words(flaws, old)
        said = io.StringIO()
        with (
            mock.patch.object(sys, "argv", [str(COMPARE), *words, *more]),
            contextlib.redirect_stdout(said),
            contextlib.redirect_stderr(said),
        ):
            code = compare.main()
        return code, said.getvalue(), json.loads(out.read_text()) if out.exists() else {}

    def compared_apart(self, *flaws: str) -> tuple[int, str, dict[str, Any]]:
        words, out = self.words(flaws, ())
        done = subprocess.run(
            [sys.executable, "-E", "-s", "-B", str(COMPARE), *words, "--offline"],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            check=False,
        )
        return done.returncode, done.stdout, json.loads(out.read_text()) if out.exists() else {}

    def test_a_version_that_does_the_same_has_no_worse_number(self) -> None:
        url = "https://github.com/one/tool/releases/download/v1/tool.gz"
        lock = self.dir / "tools.lock.json"
        lock.write_text(
            json.dumps({"tools": {"tool": {"version": "1", "platforms": {"linux": {"url": url}}}}})
        )
        more = (
            "--old-tools",
            str(lock),
            "--new-tools",
            str(lock),
            "--more",
            str(self.dir / "cases.json"),
        )
        with mock.patch.object(pinned, "downloaded", return_value={"tag_name": "v2"}) as asked:
            code, said, held = self.compared("anew", more=more)
        self.assertEqual(code, 0, said)
        self.assertEqual(asked.call_count, 1)
        self.assertEqual(held["behind"], ["tool 1, newest v2"])
        wanted = {
            "strict": 2,
            "early": 2,
            "secure": 2,
            "relevant": 0,
            "every client": 3,
            "any repository": 1,
            "learns": 4,
        }
        self.assertEqual({name: held["new"][name] for name in wanted}, wanted)
        self.assertEqual(set(held["new"]), set(compare.QUALITIES))
        self.assertIn("No gain measured here", said)
        self.assertIn(
            "| strict: planted faults that a check names by their rule | 2 of 2 | 2 of 2 |", said
        )

    def test_a_version_whose_tools_do_not_install_is_not_judged(self) -> None:
        broken = self.dir / "broken"
        broken.write_text("#!/bin/sh\nexit 1\n")
        broken.chmod(0o755)
        (self.dir / "seed").write_text("seed")
        with self.assertRaisesRegex(compare.Trial, "the tools are not there"):
            compare.side_of("old", str(broken), self.dir)

    def test_a_repository_is_cloned_at_its_tag_and_prepared_unless_offline(self) -> None:
        git(self.source, "tag", "v1")
        bare = self.dir / "bare.git"
        git(self.dir, "clone", "-q", "--bare", str(self.source), str(bare))
        prepare = [sys.executable, "-c", "open('prepared', 'w').close()"]
        one = {"name": "one", "url": bare.as_uri(), "tag": "v1", "changes": 1, "prepare": prepare}
        quiet = {
            "GIT_CONFIG_COUNT": "1",
            "GIT_CONFIG_KEY_0": "advice.detachedHead",
            "GIT_CONFIG_VALUE_0": "false",
        }
        for name, is_offline in [("online", False), ("offline", True)]:
            (self.dir / name).mkdir()
            compare.called(self.dir / name)
            with (
                mock.patch.dict(compare.os.environ, quiet),
                contextlib.redirect_stdout(io.StringIO()) as said,
            ):
                folder = compare.cloned(one, self.dir / name, {}, is_offline)
            self.assertEqual((folder / "prepared").exists(), not is_offline)
            self.assertIn("one: v1 is ", said.getvalue())
        with self.assertRaisesRegex(compare.Trial, "and was 0000"):
            compare.cloned(one | {"commit": "0000"}, self.dir / "online", {}, True)
        with self.assertRaisesRegex(compare.Trial, "git no-such-command"):
            compare.git(self.source, "no-such-command")

    def test_a_version_that_misses_a_fault_is_refused(self) -> None:
        code, said, held = self.compared("blind")
        self.assertEqual(code, 1, said)
        self.assertEqual(held["worse"], ["strict", "early", "no regressions"])
        self.assertEqual(held["lost"], ["one sh in the check", "one sh in the end of the turn"])

    def added(self, **more: object) -> tuple[str, ...]:
        file = self.dir / "more.json"
        file.write_text(json.dumps(CASES | more))
        return ("--offline", "--more", str(file))

    def test_an_added_case_hides_no_loss_and_has_to_be_right(self) -> None:
        fault = CASES["faults"][0]
        more = self.added(
            faults=[*CASES["faults"], fault | {"id": "own", "file": "own-planted.py"}],
            refused=[*CASES["refused"], "bad three"],
        )
        same = self.compared("anew")[2]["new"]["few tokens"]
        code, said, held = self.compared("anew", more=more)
        self.assertEqual((code, held["new"]["strict"]), (0, 2), said)
        self.assertEqual(held["new"]["few tokens"], same)
        code, said, held = self.compared("blind", "open", more=more)
        self.assertEqual((code, held["new"]["strict"], held["new"]["secure"]), (1, 1, 1), said)
        code, said, held = self.compared("own-case", more=more)
        self.assertEqual((code, held["worse"]), (1, ["no regressions"]), said)
        self.assertEqual(held["lost"], ["one own in the check"])

    def test_what_a_person_took_out_on_purpose_is_no_loss(self) -> None:
        code, said, _ = self.compared("blind")
        self.assertEqual(code, 1, said)
        self.assertIn("a person first merges the id of the fault", said)
        retired = self.dir / "retired.json"
        retired.write_text(json.dumps(["sh", "bad two"]))
        with mock.patch.object(compare, "RETIRED", retired):
            code, said, held = self.compared("blind", "open")
        self.assertEqual((code, held["new"]["strict"], held["new"]["secure"]), (0, 1, 1), said)

    def test_a_loss_counts_only_when_it_comes_twice(self) -> None:
        code, said, held = self.compared("flaky")
        self.assertEqual((code, held["lost"]), (0, []), said)

    def test_a_rule_with_another_name_counts_and_a_text_that_names_more_is_no_waste(self) -> None:
        renamed = [fault | {"rules": [*fault["rules"], "not-used"]} for fault in CASES["faults"]]
        _, said, held = self.compared("other-rule", more=self.added(faults=renamed))
        self.assertEqual(held["new"]["strict"], 2, said)
        self.assertNotIn("one py in the check", held["lost"])
        _, said, held = self.compared("wide")
        self.assertNotIn("few tokens", held["worse"], said)

    def test_a_repository_that_the_change_brings_is_judged_from_the_next_version_on(self) -> None:
        two = CASES["repositories"][0] | {"name": "two"}
        more = self.added(repositories=[*CASES["repositories"], two])
        code, said, held = self.compared(more=(*more, "--repository", "two"))
        self.assertEqual((code, held), (0, {}), said)
        self.assertIn("two is new, so the version after this one is compared on it.", said)

    def test_a_program_that_changes_the_cases_while_it_is_judged_proves_nothing(self) -> None:
        code, said, held = self.compared("cheat")
        self.assertEqual((code, held), (2, {}), said)
        self.assertIn("this run proves nothing", said)

    def test_a_version_that_learns_pays_nothing_for_the_longer_question_about_it(self) -> None:
        code, said, held = self.compared(old=("forgets",))
        self.assertEqual(code, 0, said)
        self.assertEqual((held["old"]["learns"], held["new"]["learns"]), (0, 4))
        self.assertEqual(held["old"]["few tokens"], held["new"]["few tokens"], said)

    def test_each_way_to_be_worse_has_its_number(self) -> None:
        wanted = {
            "slow": {"fast"},
            "busy": {"fast", "efficient"},
            "random": {"deterministic"},
            "chatty": {"few tokens"},
            "other-rule": {"strict", "no regressions"},
            "alarm": {"relevant"},
            "open": {"secure", "every client"},
            "late": {"early"},
            "strict-guard": {"autonomous", "every client"},
            "no-step": {"autonomous"},
            "deaf": {"every client"},
            "forgets": {"learns"},
            "mute": {"any repository", "strict", "no regressions"},
        }
        with futures.ThreadPoolExecutor(4) as pool:
            found = dict(zip(wanted, pool.map(self.compared_apart, wanted)))
        for flaw, names in wanted.items():
            with self.subTest(flaw):
                code, said, held = found[flaw]
                self.assertEqual(code, 1, said)
                self.assertLessEqual(names, set(held["worse"]), said)

    def test_a_false_alarm_that_is_gone_is_told_and_is_nothing_worse(self) -> None:
        code, said, held = self.compared(old=("alarm",))
        self.assertEqual((code, held["worse"], held["new"]["relevant"]), (0, [], 0), said)
        self.assertIn("Better here: relevant", said)
        self.assertEqual(held["quiet"], ["one change 1: file.py false-alarm (other)"])

    def test_a_repository_that_nobody_knows_is_a_fault_of_the_call(self) -> None:
        with mock.patch.object(compare.argparse.ArgumentParser, "parse_args") as given:
            given.return_value = compare.argparse.Namespace(
                cases=self.dir / "cases.json",
                more=None,
                work=self.dir / "work",
                source=[],
                repository="two",
                offline=True,
            )
            with contextlib.redirect_stderr(io.StringIO()) as said:
                self.assertEqual(compare.main(), 2)
            self.assertIn("no repository is called two", said.getvalue())


if __name__ == "__main__":
    unittest.main()
