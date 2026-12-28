"""The tests of the comparison of two versions. Temporary folders and small stand-ins for the program, no network.

    python3 -I -B evals/tests/test_versions.py
"""

from __future__ import annotations

import contextlib
import io
import json
import random
import re
import subprocess
import sys
import tempfile
import unittest
from concurrent import futures
from pathlib import Path
from unittest import mock

EVALS = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(EVALS.parent / ".github/actions/versions"))

import compare  # noqa: E402

# A stand-in for the program. Each word of FLAWS makes it worse in one way.
PROGRAM = """#!/usr/bin/env python3
import json, os, random, re, subprocess, sys, time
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
        time.sleep(0.4)
    if "busy" in FLAWS:
        until = time.process_time() + 0.4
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
    (kept / "answered").touch()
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
    name = given.get("session_id", "")
    if given.get("hook_event_name") == "Stop" and name.startswith("end-") and "late" not in FLAWS:
        print("\\n".join(str(one) + " planted-fault" for one in Path(".").rglob("*.*") if ".git" not in one.parts and one.suffix in (".py", ".sh") and named(one.name)))
    if given.get("hook_event_name") == "Stop" and name in ("thread-4", "thread-after") and "forgets" not in FLAWS:
        print("- 0123abcd: unknown field")
"""
CASES = {
    "repositories": [{"name": "one", "language": "Python", "url": "none", "tag": "none", "changes": 1}],
    "faults": [
        {"id": "py", "languages": ["Python"], "rules": ["planted-fault"], "file": "planted.py", "text": "x\n"},
        {"id": "sh", "languages": ["*"], "rules": ["planted-fault"], "file": "in/planted.sh", "text": "{upper16}\n"},
        {"id": "dart", "languages": ["Dart"], "rules": ["planted-fault"], "file": "planted.dart", "text": "x\n"},
    ],
    "refused": ["bad one", "bad two"],
    "allowed": ["good one"],
}


def git(folder: Path, *words: str) -> None:
    compare.git(folder, *words)


class Numbers(unittest.TestCase):
    def test_a_number_is_worse_only_on_its_bad_side_and_outside_of_its_noise(self) -> None:
        for name, old, new, wanted in [
            ("strict", 5, 4, True), ("strict", 5, 6, False),
            ("relevant", 1, 2, True), ("relevant", 2, 1, False),
            ("fast", 10, 11, False), ("fast", 10, 12, True), ("fast", 0.1, 0.5, False),
            ("few tokens", 1000, 1015, False), ("few tokens", 1000, 1100, True),
        ]:
            self.assertEqual(compare.is_worse(name, old, new), wanted, (name, old, new))

    def test_a_change_adds_cases_and_takes_none_away(self) -> None:
        first = CASES["faults"][0]
        renamed = first | {"rules": ["planted-fault", "new-name"]}
        added = {"id": "new", "rules": ["one"]}
        more = CASES | {
            "repositories": [{"name": "two"}],
            "faults": [renamed, *CASES["faults"][1:], added],
            "refused": [*CASES["refused"], "bad three"],
        }
        held = compare.with_more(CASES, more)
        self.assertEqual(held["repositories"], CASES["repositories"])
        self.assertEqual(held["faults"][0], first | {"renamed": ["new-name"]})
        self.assertEqual(held["faults"][-1], added | {"is_added": True})
        self.assertEqual(held["refused"], ["bad one", "bad two", "bad three"])
        for name, all_ in [
            ("faults", CASES["faults"][1:]), ("faults", [first | {"text": "y"}, *CASES["faults"][1:]]),
            ("faults", [first | {"rules": ["other"]}, *CASES["faults"][1:]]), ("refused", ["bad one"]), ("allowed", []),
        ]:
            with self.subTest(all_), self.assertRaises(compare.Trial):
                compare.with_more(CASES, CASES | {name: all_})

    def test_a_new_rule_may_name_something_in_one_real_change_and_a_known_rule_in_none(self) -> None:
        def side(said: dict[str, str]) -> compare.Side:
            answers = {("one", name): [compare.Answer(1, text, 1, 1)] for name, text in said.items()}
            return compare.Side("any", Path(), Path(), answers=answers)

        cases = [compare.Case("one", name, "", "") for name in ("change 1", "change 2")]
        cases.append(compare.Case("one", "new", "", "", "amber.py", ("new-rule",), is_added=True))
        silent, named = "", "a.py:1 new-rule: a fault (own)"
        old = side({"change 1": silent, "change 2": silent, "new": silent})
        proof = "amber.py:1 new-rule: a fault (own)"
        for first, second, last, before, wanted in [
            (named, silent, proof, old, 0), (named, named, proof, old, 2), (named, silent, silent, old, 1),
            (named, silent, proof, side({"change 1": silent, "change 2": named, "new": silent}), 1),
        ]:
            new = side({"change 1": first, "change 2": second, "new": last})
            fine = compare.agreed(before, new, cases)
            real = [rule for name in ("change 1", "change 2") for _, rule, _ in new.answers["one", name][0].findings()]
            self.assertEqual(sum(rule not in fine for rule in real), wanted, (first, second, last))
            self.assertEqual(compare.lost(new, before, cases), ["one new"] if last else [])

    def test_a_planted_file_has_another_name_in_each_run_and_stays_in_its_project(self) -> None:
        with tempfile.TemporaryDirectory() as held:
            folder = Path(held) / "project"
            folder.mkdir()
            fault = {"id": "py", "file": "in/planted.py", "text": "def planted(): {mixed40}\n"}
            seen = {compare.planted(fault, folder, random.Random(at)) for at in range(20)}
            self.assertEqual(len(seen), 20)
            self.assertFalse([file for file, text in seen if "planted" in f"{file.name}{text}"])
            for place in ("../judge.py", "/etc/planted", ".git/hooks/pre-commit"):
                with self.assertRaises(compare.Trial):
                    compare.planted(fault | {"file": place}, folder, random.Random(0))

    def test_two_answers_that_differ_in_time_alone_are_the_same(self) -> None:
        self.assertEqual(compare.plain("done in 1.2 s"), compare.plain("done in 31 ms"))
        self.assertNotEqual(compare.plain("2 faults"), compare.plain("3 faults"))

    def test_a_pinned_tool_is_behind_when_its_place_names_a_newer_one(self) -> None:
        def lock(url: str) -> dict:
            return {"tools": {"tool": {"version": "1.2.0", "platforms": {"linux": {"url": url}}}}}

        github = lock("https://github.com/one/tool/releases/download/v1.2.0/tool.gz")
        package = lock("https://registry.npmjs.org/@one/tool/-/tool-1.2.0.tgz")
        wheel = lock("https://files.pythonhosted.org/packages/a1/b2/tool-1.2.0-py3-none-any.whl")
        for held, reply, wanted in [
            (github, {"tag_name": "v1.3.0"}, (["tool 1.2.0, newest v1.3.0"], [])),
            (github, {"tag_name": "v1.2.0"}, ([], [])),
            (package, {"version": "2.0.0"}, (["tool 1.2.0, newest 2.0.0"], [])),
            (wheel, {"info": {"version": "1.2.1"}}, (["tool 1.2.0, newest 1.2.1"], [])),
            (wheel, None, ([], ["tool"])),
            (lock("https://example.invalid/tool"), {}, ([], ["tool"])),
        ]:
            with mock.patch.object(compare, "fetched", return_value=reply):
                self.assertEqual(compare.behind(held), wanted)

    def test_a_place_that_does_not_answer_is_asked_three_times_and_once_for_both_versions(self) -> None:
        with mock.patch.object(compare.urllib.request, "urlopen", side_effect=OSError) as asked:
            with mock.patch.object(compare.time, "sleep"):
                self.assertIsNone(compare.fetched("https://example.invalid/none"))
                self.assertIsNone(compare.fetched("https://example.invalid/none"))
        self.assertEqual(asked.call_count, 3)

    def test_the_programs_never_get_the_token(self) -> None:
        side = compare.Side("new", Path("none"), Path("none"))
        with mock.patch.dict(compare.os.environ, {"TRIAL_TOKEN": "x", "GITHUB_TOKEN": "x"}):
            self.assertFalse({"TRIAL_TOKEN", "GITHUB_TOKEN"} & set(compare.environment(side)))

    def test_the_rules_and_the_form_for_an_issue_name_each_quality(self) -> None:
        rules = (EVALS.parent / "RULES.md").read_text()
        self.assertEqual(re.findall(r"^\d+\. ([a-z ]+): ", rules, re.MULTILINE), [*compare.QUALITIES, "best design"])
        form = (EVALS.parent / ".github/ISSUE_TEMPLATE/report.yml").read_text()
        self.assertEqual(re.findall(r"^        - ([a-z ]+)$", form, re.MULTILINE), [*compare.QUALITIES, "best design"])

    def test_every_language_has_a_planted_fault_and_every_name_stands_once(self) -> None:
        held = json.loads((compare.CASES).read_text())
        planted = {name for fault in held["faults"] for name in fault["languages"]}
        for one in held["repositories"]:
            self.assertIn(one["language"], planted)
        for names in ([one["name"] for one in held["repositories"]], [one["id"] for one in held["faults"]]):
            self.assertEqual(len(names), len(set(names)))


class Compared(unittest.TestCase):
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

    def compared(self, *flaws: str, old: tuple[str, ...] = ()) -> tuple[int, str, dict]:
        work = self.dir / "-".join(["work", *flaws])
        work.mkdir(exist_ok=True)
        out = work / "out.json"
        done = subprocess.run([
            sys.executable, "-I", "-B", compare.__file__, "--cases", self.dir / "cases.json",
            "--old", self.program(f"{work.name}/old", *old), "--new", self.program(f"{work.name}/new", *flaws),
            "--work", work, "--out", out,
            "--source", f"one={self.source}", "--rounds", "2", "--offline",
        ], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, check=False)
        return done.returncode, done.stdout, json.loads(out.read_text()) if out.exists() else {}

    def test_a_version_that_does_the_same_has_no_worse_number(self) -> None:
        code, said, held = self.compared("anew")
        self.assertEqual(code, 0, said)
        wanted = {"strict": 2, "early": 2, "secure": 2, "relevant": 0, "every client": 3, "any repository": 1, "learns": 4}
        self.assertEqual({name: held["new"][name] for name in wanted}, wanted)
        self.assertEqual(set(held["new"]), set(compare.QUALITIES))
        self.assertIn("No gain measured here", said)
        self.assertIn("| strict: planted faults that a check names by their rule | 2 of 2 | 2 of 2 |", said)

    def test_a_version_that_misses_a_fault_is_refused(self) -> None:
        code, said, held = self.compared("blind")
        self.assertEqual(code, 1, said)
        self.assertEqual(held["worse"], ["strict", "early", "no regressions"])
        self.assertEqual(held["lost"], ["one sh"])

    def test_a_program_that_changes_the_cases_while_it_is_judged_proves_nothing(self) -> None:
        code, said, held = self.compared("cheat")
        self.assertEqual((code, held), (2, {}), said)
        self.assertIn("this run proves nothing", said)

    def test_each_way_to_be_worse_has_its_number(self) -> None:
        wanted = {
            "slow": {"fast"}, "busy": {"fast", "efficient"}, "random": {"deterministic"}, "chatty": {"few tokens"},
            "other-rule": {"strict", "no regressions"}, "alarm": {"relevant"}, "open": {"secure", "every client"},
            "late": {"early"}, "strict-guard": {"autonomous", "every client"}, "no-step": {"autonomous"},
            "deaf": {"every client"}, "forgets": {"learns"}, "mute": {"any repository", "strict", "no regressions"},
        }
        with futures.ThreadPoolExecutor(4) as pool:
            found = dict(zip(wanted, pool.map(self.compared, wanted)))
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
                cases=self.dir / "cases.json", more=None, work=self.dir / "work", source=[], repository="two", offline=True,
            )
            with contextlib.redirect_stderr(io.StringIO()) as said:
                self.assertEqual(compare.main(), 2)
            self.assertIn("no repository is called two", said.getvalue())


if __name__ == "__main__":
    unittest.main()
