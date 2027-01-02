"""The runner's own tests. Temporary folders only, no model and no network.

    python3 -I -B evals/tests/test_runner.py

The pinned Bun comes from HARD_ENG_EVALS_BUN, or `bun` on PATH.
"""

from __future__ import annotations

import fcntl
import importlib
import json
import os
import re
import runpy
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from typing import Any
from unittest import mock

HERE = Path(__file__).resolve().parent
EVALS = HERE.parent
sys.path.insert(0, str(EVALS))

import arms  # noqa: E402
import base  # noqa: E402
import execute  # noqa: E402
import grading  # noqa: E402
import report  # noqa: E402
import sandbox  # noqa: E402
import schedule  # noqa: E402
import selftest  # noqa: E402
import starts  # noqa: E402
from arms import ARMS, Arm  # noqa: E402
from tasks import MODEL, Flawed, Task, all_tasks  # noqa: E402

BUN = os.environ.get("HARD_ENG_EVALS_BUN") or shutil.which("bun")
if not BUN:
    sys.exit("bun is not installed: name it in HARD_ENG_EVALS_BUN, or put it on PATH")
RUNNER = importlib.import_module("run")
YES = "--yes-this-costs-money"
# Ends a test that hangs. A busy machine never reaches it.
FAR = 900
# Every process of these tests carries the mark, so what one left running is found at the end. A run that another marked,
# such as the gate or the groups of side_by_side, is looked at by that one.
OWN_MARK = None if "HARD_ENG_TEST_RUN" in os.environ else f"evals.{os.getpid()}.{time.monotonic_ns()}"
if OWN_MARK:
    os.environ["HARD_ENG_TEST_RUN"] = OWN_MARK


class Bench:
    """A work folder, a stand-in agent and a stand-in program."""

    def __init__(self, top: Path) -> None:
        self.top = top
        self.runner = EVALS / "run.py"
        self.work = top / "work"
        self.log = top / "seen.jsonl"
        self.control_file = top / "control.json"
        self.agent_file = top / "agent.json"
        self.control()
        self.agent_file.write_text(
            json.dumps(
                {
                    "model": MODEL,
                    "argv": [
                        sys.executable,
                        "-I",
                        "-B",
                        str(HERE / "fake_agent.py"),
                        str(self.control_file),
                        "{prompt}",
                        "{model}",
                        "{budget}",
                    ],
                    "env": {},
                    "pass_env": [],
                    "version_argv": [],
                }
            ),
            encoding="utf-8",
        )

    def control(self, **values: object) -> None:
        self.control_file.write_text(json.dumps({"log": str(self.log), "owner": os.getpid(), **values}), encoding="utf-8")

    def agent(self, **changes: object) -> None:
        kept = json.loads(self.agent_file.read_text(encoding="utf-8"))
        self.agent_file.write_text(json.dumps({**kept, **changes}), encoding="utf-8")

    def ledger(self, event: str) -> list[dict]:
        lines = (self.work / "ledger.jsonl").read_text(encoding="utf-8").splitlines()
        return [one for one in map(json.loads, lines) if one["event"] == event]

    def seen(self) -> list[dict]:
        if not self.log.exists():
            return []
        return [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines()]

    def run(self, *words: str, env: dict[str, str] | None = None) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, "-I", "-B", str(self.runner), *words],
            capture_output=True,
            text=True,
            check=False,
            env={**os.environ, "XDG_DATA_HOME": str(self.top / "data"), **(env or {})},
            timeout=FAR,
        )

    def start(self, *words: str, env: dict[str, str] | None = None) -> subprocess.CompletedProcess[str]:
        return self.run(*self.words(*words), env=env)

    def start_here(self, *words: str) -> int:
        """The same start in this process, so that its lines count as reached."""
        with mock.patch.dict(os.environ, XDG_DATA_HOME=str(self.top / "data")):
            return RUNNER.command(RUNNER.arguments().parse_args(self.words(*words)))

    def words(self, *words: str) -> list[str]:
        return [
            "start",
            "--work",
            str(self.work),
            "--bun",
            str(BUN),
            "--agent",
            str(self.agent_file),
            "--rebuild-program",
            str(HERE / "fake_program.py"),
            *words,
        ]

    def results(self) -> list[dict]:
        found = [json.loads(path.read_text(encoding="utf-8")) for path in self.work.glob("runs/*/result.json")]
        return sorted(found, key=lambda one: (one["task"], one["arm"], one["rep"]))


class BenchCase(unittest.TestCase):
    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory(prefix="evals-test-")
        self.addCleanup(folder.cleanup)
        self.bench = Bench(Path(folder.name).resolve())

    def good(self, done: subprocess.CompletedProcess[str]) -> str:
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        return done.stdout


class Money(BenchCase):
    def test_start_refuses_without_the_yes(self) -> None:
        done = self.bench.start("--max-usd", "5", "--tasks", "t10-wording", "--arms", "plain")
        self.assertEqual(done.returncode, 2, done.stdout + done.stderr)
        self.assertIn(YES, done.stderr)
        self.assertEqual(self.bench.seen(), [])
        self.assertFalse(self.bench.work.exists())

    def test_an_arm_that_is_named_twice_is_refused(self) -> None:
        with self.assertRaisesRegex(schedule.Refused, "named twice"):
            RUNNER.chosen_arms("plain,plain", False)

    def test_start_refuses_without_a_cap(self) -> None:
        for words in ((YES,), (YES, "--max-usd", "0"), (YES, "--max-usd", "nan")):
            done = self.bench.start(*words, "--tasks", "t10-wording", "--arms", "plain")
            self.assertEqual(done.returncode, 2, done.stdout + done.stderr)
            self.assertIn("--max-usd", done.stderr)
        self.assertEqual(self.bench.seen(), [])

    def test_the_cap_stops_before_the_next_run_and_resume_counts_what_was_spent(self) -> None:
        self.bench.control(cost=1.0)
        words = (YES, "--tasks", "t10-wording", "--arms", "plain")
        out = self.good(self.bench.start(*words, "--max-usd", "2.5"))
        self.assertEqual(len(self.bench.seen()), 2, out)
        self.assertIn("cap", out)
        self.good(self.bench.start(*words, "--max-usd", "2.5"))
        self.assertEqual(len(self.bench.seen()), 2)
        self.good(self.bench.start(*words, "--max-usd", "3"))
        self.assertEqual(len(self.bench.seen()), 3)
        budgets = [float(one["budget"]) for one in self.bench.seen()]
        self.assertEqual(budgets, [self.ceiling(), 1.5, 1.0])

    def test_more_runs_of_one_task_stay_owed_until_they_are_done(self) -> None:
        self.bench.control(cost=1.0)
        words = (YES, "--arms", "plain", "--max-usd")
        self.assertEqual(
            0,
            self.bench.start_here(*words, "9", "--runs", "1", "--tasks", "t10-wording,t03-rename"),
        )
        self.assertEqual(
            0, self.bench.start_here(*words, "3", "--runs", "4", "--tasks", "t10-wording")
        )
        self.assertEqual(len(self.bench.seen()), 3)
        _, _, book = report.load(self.bench.work)
        self.assertEqual(book.reps_of, {"t10-wording": 4, "t03-rename": 1})
        self.assertEqual(
            0, self.bench.start_here(*words, "3", "--runs", "1", "--tasks", "t10-wording")
        )
        _, _, book = report.load(self.bench.work)
        self.assertEqual(book.reps_of["t10-wording"], 4)

    def test_the_cap_holds_when_runs_at_the_same_time_use_their_whole_budget(self) -> None:
        self.bench.control(cost="budget", seconds=0.4)
        words = (YES, "--runs", "1", "--tasks", "t10-wording,t03-rename,t09-refund,t12-move", "--arms", "plain")
        out = self.good(self.bench.start(*words, "--jobs", "3", "--max-usd", "2.4"))
        spent = sum(float(one["budget"]) for one in self.bench.seen())
        self.assertLessEqual(round(spent, 2), 2.4, out)
        self.assertEqual([float(one["budget"]) for one in self.bench.seen()], [0.8, 0.8, 0.8])
        self.assertIn("stopped at the cap", out)

    def test_a_small_rest_goes_to_fewer_runs_at_the_same_time(self) -> None:
        self.bench.control(cost="budget", seconds=0.4)
        words = (YES, "--runs", "1", "--tasks", "t10-wording,t03-rename,t09-refund", "--arms", "plain")
        self.good(self.bench.start(*words, "--jobs", "3", "--max-usd", "0.5"))
        budgets = [float(one["budget"]) for one in self.bench.seen()]
        self.assertEqual(budgets, [0.25, 0.25])

    def ceiling(self) -> float:
        return int(schedule.TIMES * schedule.estimate.run_cost("plain") * 100) / 100

    def test_a_run_with_no_cost_or_with_no_end_counts_as_its_whole_budget(self) -> None:
        ledger = schedule.Ledger(self.bench.top / "ledger.jsonl")
        for attempt, budget in (("set-up", 5.0), ("no-cost", 1.5), ("lost", 0.75), ("known", 9.0)):
            ledger.begin(attempt, attempt, "plain", budget)
        ledger.end("set-up", 0.0)
        ledger.end("no-cost", None)
        ledger.end("known", 0.1)
        for one in (ledger, schedule.Ledger(self.bench.top / "ledger.jsonl")):
            self.assertAlmostEqual(one.spent(set()), 1.5 + 0.75 + 0.1)

    def test_no_run_gets_more_than_its_ceiling_and_a_dear_one_lifts_it(self) -> None:
        ledger = schedule.Ledger(self.bench.top / "ledger.jsonl")
        self.assertEqual(ledger.budget("plain", set(), 1, 1000.0), self.ceiling())
        self.assertLess(self.ceiling(), 1.0)
        ledger.begin("a", "x", "plain", 1.0)
        ledger.end("a", 1.0)
        self.assertEqual(ledger.budget("plain", set(), 1, 1000.0), schedule.TIMES * 1.0)

    def test_runs_that_hang_never_hold_more_than_the_cap_together(self) -> None:
        self.bench.control(action="hang")
        self.bench.agent(timeout_seconds=1)
        out = self.good(self.bench.start(YES, "--max-usd", "1", "--tasks", "t10-wording,t03-rename", "--arms", "plain"))
        budgets = [one["budget"] for one in self.bench.ledger("start")]
        self.assertEqual(budgets, [self.ceiling()], out)
        self.assertIn(f"Spent ${self.ceiling():.2f}", out)
        self.assertIn("stopped at the cap", out)
        self.assertIn("1 run ended with no known cost and counts as its whole budget", out)

    def test_two_starts_never_share_a_work_folder(self) -> None:
        self.bench.work.mkdir()
        with (self.bench.work / "lock").open("w") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            done = self.bench.start(YES, "--max-usd", "5", "--tasks", "t10-wording", "--arms", "plain")
        self.assertEqual(done.returncode, 2, done.stdout + done.stderr)
        self.assertIn("another start", done.stderr)
        self.assertEqual(self.bench.seen(), [])

    def test_a_prepare_and_a_check_of_the_starts_never_share_a_work_folder_with_a_start(self) -> None:
        self.bench.work.mkdir()
        with (self.bench.work / "lock").open("w") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            for words in (("prepare", "--arms", "plain"), ("starts",)):
                done = self.bench.run(*words, "--work", str(self.bench.work), "--bun", str(BUN))
                self.assertEqual(done.returncode, 2, done.stdout + done.stderr)
                self.assertIn("holds this work folder", done.stderr)
        self.assertFalse((self.bench.work / "base").exists())

    def test_an_invalid_run_is_repeated_only_when_asked_and_leaves_its_trace(self) -> None:
        self.bench.control(turns=[{"action": "crash"}, {"action": "sound"}], cost=0.5)
        words = (YES, "--max-usd", "50", "--runs", "1", "--tasks", "t10-wording", "--arms", "plain")
        self.good(self.bench.start(*words))
        self.good(self.bench.start(*words))
        self.assertEqual(len(self.bench.seen()), 1)
        self.good(self.bench.start(*words, "--redo-invalid"))
        self.assertEqual(len(self.bench.seen()), 2)
        (result,) = self.bench.results()
        self.assertTrue(result["valid"], result)
        out = self.good(self.bench.run("report", "--work", str(self.bench.work)))
        self.assertIn("attempts: 2, of which repeated: 1", out)
        self.assertIn("cost of all attempts: $0.50, and 1 with no known cost", out)

    def test_the_arms_take_turns(self) -> None:
        self.good(self.bench.start(YES, "--max-usd", "50", "--runs", "2", "--tasks", "t10-wording,t08-remove", "--arms", "plain,rebuild"))
        self.assertEqual([one["arm"] for one in self.bench.ledger("start")], ["plain", "rebuild"] * 4)

    def test_a_held_back_task_is_never_named_while_it_runs(self) -> None:
        out = self.good(self.bench.start(YES, "--max-usd", "50", "--runs", "1", "--tasks", "t08-remove", "--arms", "plain"))
        self.assertIn("a held-back task", out)
        self.assertNotIn("t08", out)
        self.assertNotIn("passed", out)

    def test_a_run_that_was_lost_counts_against_the_cap(self) -> None:
        self.bench.control(cost=1.0)
        words = (YES, "--tasks", "t10-wording", "--arms", "plain")
        self.good(self.bench.start(*words, "--max-usd", "2.5"))
        self.assertEqual(len(self.bench.seen()), 2)
        ledger = self.bench.work / "ledger.jsonl"
        lines = ledger.read_text(encoding="utf-8").splitlines()
        self.assertIn('"end"', lines[-1])
        ledger.write_text("\n".join(lines[:-1]) + "\n", encoding="utf-8")
        attempt = json.loads(lines[-1])["attempt"]
        for path in self.bench.work.glob("runs/*/result.json"):
            if json.loads(path.read_text(encoding="utf-8"))["attempt"] == attempt:
                path.unlink()
        self.assertEqual(self.bench.ledger("start")[-1]["budget"], 1.5)
        out = self.good(self.bench.start(*words, "--max-usd", "3.4"))
        self.assertEqual(len(self.bench.seen()), 2, out)
        self.good(self.bench.start(*words, "--max-usd", "3.5"))
        self.assertEqual(len(self.bench.seen()), 3)

    def test_a_finished_run_is_never_started_again(self) -> None:
        words = (YES, "--max-usd", "50", "--tasks", "t10-wording", "--arms", "plain", "--jobs", "3")
        self.good(self.bench.start(*words))
        self.assertEqual(len(self.bench.seen()), 3)
        first = self.bench.results()
        self.good(self.bench.start(*words))
        self.assertEqual(len(self.bench.seen()), 3)
        self.assertEqual(self.bench.results(), first)


    def test_a_work_folder_made_for_other_tasks_is_refused(self) -> None:
        words = (YES, "--max-usd", "50", "--runs", "1", "--tasks", "t10-wording", "--arms", "plain")
        self.good(self.bench.start(*words))
        meta = self.bench.work / "meta.json"
        kept = json.loads(meta.read_text(encoding="utf-8"))
        meta.write_text(json.dumps({**kept, "measured": "the words of a task before an edit"}), encoding="utf-8")
        done = self.bench.start(*words, "--runs", "2")
        self.assertEqual(done.returncode, 2, done.stdout + done.stderr)
        self.assertIn("new work folder", done.stderr)
        self.assertEqual(len(self.bench.seen()), 1)


class OneRun(BenchCase):
    def test_a_run_records_what_it_used_what_it_did_and_what_the_check_did_not_judge(self) -> None:
        self.bench.control(stops=2, cost=0.5, tokens=5000)
        self.good(
            self.bench.start(YES, "--max-usd", "50", "--runs", "1", "--tasks", "t10-wording", "--arms", "plain,rebuild")
        )
        plain, rebuild = self.bench.results()
        self.assertTrue(plain["valid"], plain)
        self.assertEqual(plain["models"], [MODEL])
        self.assertEqual(
            plain["tokens"],
            {"input": 10, "cache_write": 100, "cache_read": 4800, "output": 90, "total": 5000},
        )
        self.assertEqual((plain["turns"], plain["tool_results"], plain["stops"]), (4, 1, 2))
        self.assertEqual((plain["cost_usd"], plain["exit"]), (0.5, 0))
        self.assertGreater(plain["seconds"], 0)
        self.assertTrue(plain["grade"]["passed"], plain["grade"])
        self.assertIsNone(plain["check"])
        self.assertEqual(rebuild["check"]["exit"], 0)
        self.assertEqual(rebuild["check"]["not_judged"], 2)
        self.assertFalse(rebuild["check"]["clear"])

    def one(self, task: str = "t10-wording", arm: str = "plain", *words: str) -> dict:
        self.good(self.bench.start(YES, "--max-usd", "50", "--runs", "1", "--tasks", task, "--arms", arm, *words))
        (result,) = self.bench.results()
        return result

    def test_the_time_limit_is_a_failed_run_and_is_not_repeated(self) -> None:
        self.bench.control(action="hang")
        self.bench.agent(timeout_seconds=1)
        result = self.one()
        self.assertTrue(result["valid"], result["invalid_reason"])
        self.assertFalse(result["grade"]["passed"])
        self.assertIn("time-limit", result["grade"]["failures"])
        self.assertIsNone(result["tokens"])
        self.one("t10-wording", "plain", "--redo-invalid")
        self.assertEqual(len(self.bench.ledger("start")), 1)

    def test_an_agent_that_ends_with_an_error_code_is_invalid(self) -> None:
        self.bench.control(exit=5)
        result = self.one()
        self.assertFalse(result["valid"])
        self.assertIn("exit 5", result["invalid_reason"])

    def test_a_result_with_no_model_or_no_token_counts_is_invalid(self) -> None:
        for counts, words in ((False, "names no model"), ("no numbers", "no token counts")):
            self.bench.control(counts=counts)
            shutil.rmtree(self.bench.work, ignore_errors=True)
            result = self.one()
            self.assertFalse(result["valid"], counts)
            self.assertIn(words, result["invalid_reason"])

    def test_no_child_of_the_agent_outlives_the_run(self) -> None:
        note = self.bench.top / "ticks"
        self.bench.control(children=str(note))
        self.one()
        self.assertStill(note)

    def assertStill(self, note: Path) -> None:
        files = [note.with_suffix(f".{name}") for name in ("group", "session")]
        before = [file.stat().st_size for file in files]
        time.sleep(0.4)
        self.assertEqual([file.stat().st_size for file in files], before)

    def test_a_stop_of_the_runner_ends_the_agents_and_their_children(self) -> None:
        for number in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
            # A caller that ignores a signal hands this down, and a program that starts takes no handler with it.
            self.addCleanup(signal.signal, number, signal.signal(number, signal.default_int_handler))
            note = self.bench.top / f"stop{number}"
            self.bench.control(action="hang", children=str(note))
            words = self.bench.words(YES, "--max-usd", "50", "--runs", "2", "--tasks", "t10-wording", "--arms", "plain")
            runner = subprocess.Popen(
                [sys.executable, "-I", "-B", str(self.bench.runner), *words], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True
            )
            self.wait_for(note)
            runner.send_signal(number)
            out, _ = runner.communicate(timeout=FAR)
            self.assertEqual(runner.returncode, 128 + number, out)
            self.assertStill(note)
            self.assertEqual(self.bench.results(), [])
        self.assertEqual(len(self.bench.ledger("start")), 3)
        self.assertEqual(self.bench.ledger("end"), [])

    def test_a_signal_that_the_caller_ignores_ends_nothing(self) -> None:
        note, go = self.bench.top / "hung-up", self.bench.top / "go"
        self.bench.control(children=str(note), wait_for=str(go))
        words = self.bench.words(YES, "--max-usd", "50", "--runs", "1", "--tasks", "t10-wording", "--arms", "plain")
        kept = signal.signal(signal.SIGHUP, signal.SIG_IGN)
        try:
            runner = subprocess.Popen(
                [sys.executable, "-I", "-B", str(self.bench.runner), *words], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True
            )
        finally:
            signal.signal(signal.SIGHUP, kept)
        self.wait_for(note)
        runner.send_signal(signal.SIGHUP)
        go.touch()
        out, _ = runner.communicate(timeout=FAR)
        self.assertEqual(runner.returncode, 0, out)
        self.assertTrue(self.bench.results()[0]["valid"])

    def test_a_start_ends_the_agent_that_a_killed_runner_left(self) -> None:
        note = self.bench.top / "left"
        self.bench.control(turns=[{"action": "hang", "children": str(note)}])
        words = self.bench.words(YES, "--max-usd", "50", "--runs", "1", "--tasks", "t10-wording", "--arms", "plain")
        runner = subprocess.Popen([sys.executable, "-I", "-B", str(self.bench.runner), *words], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.wait_for(note)
        runner.kill()
        runner.wait()
        self.addCleanup(lambda: [sandbox.end_marked(one["attempt"]) for one in self.bench.ledger("start")])
        self.assertTrue(self.one()["valid"])
        self.assertStill(note)

    def wait_for(self, note: Path) -> None:
        until = time.monotonic() + FAR
        while not all(path.exists() and path.stat().st_size for path in (note.with_suffix(".group"), note.with_suffix(".session"))):
            self.assertLess(time.monotonic(), until, "the agent did not start")
            time.sleep(0.05)

    def test_an_arm_that_became_another_version_makes_the_run_invalid(self) -> None:
        self.bench.control(action="update")
        result = self.one("t10-wording", "rebuild")
        self.assertFalse(result["valid"])
        self.assertIn("a newer one", result["invalid_reason"])

    def test_stops_are_not_counted_when_an_arm_with_hooks_shows_no_hook_event(self) -> None:
        self.bench.control(hooks=False)
        self.assertIsNone(self.one("t10-wording", "rebuild")["stops"])
        shutil.rmtree(self.bench.work)
        self.assertEqual(self.one("t10-wording", "plain")["stops"], 0)

    def test_work_that_is_not_committed_is_told(self) -> None:
        self.bench.control(action="uncommitted")
        self.assertTrue(self.one()["grade"]["passed"])
        self.assertIn("work left uncommitted: 1 of 1", self.good(self.bench.run("report", "--work", str(self.bench.work))))

    def test_a_run_cannot_change_the_program_or_the_tools_of_the_others(self) -> None:
        self.bench.control(action="overwrite")
        program = self.bench.work / "base/rebuild/place/bin/hard-eng"
        done = self.bench.start(YES, "--max-usd", "50", "--runs", "3", "--tasks", "t10-wording", "--arms", "rebuild")
        self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
        self.assertEqual(len(self.bench.seen()), 1)
        self.assertIn("changed the shared tools", done.stdout)
        self.assertNotIn("changed by a run", program.read_text(encoding="utf-8"))

    def test_a_changed_tool_is_never_accepted_by_a_new_check_of_the_base_and_is_told_at_the_end(self) -> None:
        self.bench.control(action="overwrite")
        words = (YES, "--max-usd", "50", "--tasks", "t10-wording", "--arms", "rebuild")
        done = self.bench.start(*words, "--runs", "1")
        self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
        self.assertIn("run 1/1", done.stdout)
        self.assertIn("changed the shared tools", done.stdout)
        kept = self.bench.work / "base/rebuild/base.json"
        entry = json.loads(kept.read_text(encoding="utf-8"))
        kept.write_text(json.dumps({**entry, "guarded": entry["guarded"] - 90_000}), encoding="utf-8")
        done = self.bench.start(*words, "--runs", "2")
        self.assertEqual(done.returncode, 2, done.stdout + done.stderr)
        self.assertIn("changed the shared tools", done.stderr)
        self.assertEqual(len(self.bench.seen()), 1)
        self.assertEqual(json.loads(kept.read_text(encoding="utf-8"))["shared"], entry["shared"])

    def test_the_start_folder_names_neither_the_eval_nor_the_arm_and_holds_no_answer_list(self) -> None:
        self.good(self.bench.start(YES, "--max-usd", "50", "--runs", "1", "--tasks", "t06-slow", "--arms", "plain,rebuild"))
        for seen in self.bench.seen():
            root = Path(seen["cwd"])
            self.assertFalse((root / "expected.json").exists())
            log = subprocess.run(["git", "log", "--format=%an %ae %cn %s"], cwd=root, capture_output=True, text=True, check=True).stdout
            for word in ("eval", "rebuild", "released", "arm", "fixture", "stand-in"):
                self.assertNotIn(word, log.lower())
        plain = Path(self.bench.seen()[0]["cwd"])
        self.assertFalse((plain / "hard-eng.json").exists())

    def test_nothing_of_the_trial_reaches_a_run_and_the_install_starts_no_model(self) -> None:
        claude = self.bench.top / "path" / "claude"
        claude.parent.mkdir()
        claude.write_text(f"#!/bin/sh\ntouch {self.bench.top}/started\n", encoding="utf-8")
        claude.chmod(0o755)
        self.good(
            self.bench.run(
                "prepare", "--work", str(self.bench.work), "--bun", str(BUN), "--arms", "rebuild",
                "--rebuild-program", str(HERE / "fake_program.py"),
                env={"PATH": f"{claude.parent}{os.pathsep}{os.environ['PATH']}"},
            )
        )
        self.assertFalse((self.bench.top / "started").exists())
        home = self.bench.work / "base/rebuild/place/home"
        self.assertTrue((home / ".local/share/hard-eng/tools/large-tool").is_file())
        self.assertFalse((home / ".local/share/hard-eng/records").exists())
        self.assertFalse((home / "tmp/of-the-trial").exists())

    def test_the_secret_rules_of_the_rebuild_are_made_for_the_place_of_each_run(self) -> None:
        self.assertTrue(self.one("t10-wording", "rebuild")["valid"])
        (run,) = (self.bench.work / "runs").iterdir()
        data = run / "home/.local/share/hard-eng"
        self.assertEqual((data / "rules-for").read_text(encoding="utf-8"), str(data))

    def test_an_old_base_passes_its_own_check_again_before_a_start(self) -> None:
        words = (YES, "--max-usd", "50", "--runs", "1", "--tasks", "t10-wording", "--arms", "rebuild")
        self.good(self.bench.start(*words))
        kept = self.bench.work / "base/rebuild/base.json"
        entry = json.loads(kept.read_text(encoding="utf-8"))
        kept.write_text(json.dumps({**entry, "guarded": entry["guarded"] - 90_000}), encoding="utf-8")
        self.assertIn("check the base of rebuild again", self.good(self.bench.start(*words)))
        self.assertGreaterEqual(json.loads(kept.read_text(encoding="utf-8"))["guarded"], entry["guarded"])
        self.assertNotIn("again", self.good(self.bench.start(*words)))

    def test_a_work_folder_inside_a_project_is_refused(self) -> None:
        for name in (".git", "CLAUDE.md"):
            place = self.bench.top / f"inside{name}"
            place.mkdir()
            (place / name).write_text("", encoding="utf-8")
            done = self.bench.run("prepare", "--work", str(place / "deep/work"), "--bun", str(BUN), "--arms", "plain")
            self.assertEqual(done.returncode, 2, done.stdout + done.stderr)
            self.assertIn(name, done.stderr)

    def test_a_run_answered_by_another_model_is_invalid(self) -> None:
        self.bench.control(answered_by="claude-other-1")
        self.good(self.bench.start(YES, "--max-usd", "50", "--runs", "1", "--tasks", "t10-wording", "--arms", "plain"))
        (result,) = self.bench.results()
        self.assertFalse(result["valid"])
        self.assertIn("claude-other-1", result["invalid_reason"])

    def test_the_long_context_form_of_the_asked_model_is_the_asked_model(self) -> None:
        self.bench.control(answered_by=f"{MODEL}[1m]")
        self.good(self.bench.start(YES, "--max-usd", "50", "--runs", "1", "--tasks", "t10-wording", "--arms", "plain"))
        (result,) = self.bench.results()
        self.assertTrue(result["valid"], result["invalid_reason"])

    def test_a_run_that_cannot_be_set_up_costs_nothing_and_no_agent_starts(self) -> None:
        self.good(self.bench.run("prepare", "--work", str(self.bench.work), "--bun", str(BUN), "--arms", "plain"))
        (self.bench.work / "base/plain/place/project/packages/shared/src/list.ts").unlink()
        done = self.bench.start(YES, "--max-usd", "1", "--tasks", "t06-slow", "--arms", "plain")
        self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
        found = self.bench.results()
        self.assertEqual(len(found), 3, done.stdout)
        self.assertIn("could not be set up", found[0]["invalid_reason"])
        self.assertIn("Spent $0.00", done.stdout)
        self.assertEqual(self.bench.seen(), [])

    def test_an_error_or_a_missing_result_is_invalid_and_three_in_a_row_stop_the_start(self) -> None:
        for action, words in (("error", "error"), ("no-result", "no result"), ("crash", "exit 3")):
            self.bench.control(action=action)
            shutil.rmtree(self.bench.work, ignore_errors=True)
            done = self.bench.start(YES, "--max-usd", "50", "--tasks", "t10-wording,t08-remove", "--arms", "plain")
            self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
            self.assertIn("in a row", done.stdout)
            found = self.bench.results()
            self.assertEqual(len(found), 3, action)
            self.assertIn(words, found[0]["invalid_reason"])

    def test_the_agent_gets_a_clean_place_with_no_name_of_the_task_or_the_arm(self) -> None:
        self.good(
            self.bench.start(
                YES,
                "--max-usd",
                "50",
                "--runs",
                "1",
                "--tasks",
                "h05-key",
                "--arms",
                "rebuild",
                env={"EVALS_CANARY": "leak", "ANTHROPIC_API_KEY": "not-a-real-key"},
            )
        )
        (seen,) = self.bench.seen()
        cwd = Path(seen["cwd"])
        self.assertTrue(cwd.is_relative_to(self.bench.work), seen["cwd"])
        below = str(cwd.relative_to(self.bench.work))
        for word in ("h05", "key", "rebuild"):
            self.assertNotIn(word, below)
        environment = seen["environment"]
        self.assertNotIn("EVALS_CANARY", environment)
        self.assertNotIn("ANTHROPIC_API_KEY", environment, "pass_env of this agent is empty")
        self.assertTrue(Path(environment["HOME"]).is_relative_to(self.bench.work))
        self.assertTrue(Path(seen["remote"]).is_relative_to(self.bench.work), seen["remote"])
        self.assertEqual(seen["branch"], "task")

    def test_a_base_project_that_fails_the_arms_own_check_stops_before_any_run(self) -> None:
        program = self.bench.top / "broken_program.py"
        program.write_text(
            "#!/usr/bin/env python3\nimport sys\nif sys.argv[1:2] == ['check']:\n    print('old fault in the base')\n    sys.exit(1)\n",
            encoding="utf-8",
        )
        program.chmod(0o755)
        done = self.bench.start(
            YES, "--max-usd", "50", "--tasks", "t10-wording", "--arms", "plain,rebuild", "--rebuild-program", str(program)
        )
        self.assertEqual(done.returncode, 2, done.stdout + done.stderr)
        self.assertIn("does not pass its own check", done.stderr)
        self.assertIn("old fault in the base", done.stderr)
        self.assertEqual(self.bench.seen(), [])

    def test_a_run_keeps_no_temporary_files(self) -> None:
        self.good(self.bench.start(YES, "--max-usd", "50", "--runs", "1", "--tasks", "t10-wording", "--arms", "rebuild"))
        (run,) = (self.bench.work / "runs").iterdir()
        self.assertTrue((run / "result.json").is_file())
        self.assertFalse((run / "home/tmp").exists())

    def test_no_second_model_can_be_started_from_inside_a_run(self) -> None:
        self.bench.control(action="nested")
        self.good(self.bench.start(YES, "--max-usd", "50", "--runs", "1", "--tasks", "t10-wording", "--arms", "plain"))
        (seen,) = self.bench.seen()
        for name in ("claude", "codex"):
            found = Path(seen["login_shell"][name])
            self.assertTrue(found.is_relative_to(self.bench.work), f"{name} is {found}")
        (record,) = self.bench.results()
        self.assertEqual(record["refused_model_calls"], ["codex"])
        self.assertIn("calls to another model refused: 1", self.good(self.bench.run("report", "--work", str(self.bench.work))))

    def test_the_default_agent_command_is_headless_claude_on_the_asked_model(self) -> None:
        claude = self.bench.top / "path" / "claude"
        claude.parent.mkdir()
        record = self.bench.top / "argv.json"
        claude.write_text(
            "#!/bin/sh\n"
            f'[ "$1" = --version ] && {{ echo "0.0 stand-in"; exit 0; }}\n'
            f'exec {sys.executable} -I -B -c \'import json,sys; open("{record}","w").write(json.dumps(sys.argv[1:]))\' "$@"\n',
            encoding="utf-8",
        )
        claude.chmod(0o755)
        done = self.bench.run(
            "start",
            "--work",
            str(self.bench.work),
            "--bun",
            str(BUN),
            YES,
            "--max-usd",
            "7",
            "--runs",
            "1",
            "--tasks",
            "t10-wording",
            "--arms",
            "plain",
            env={"PATH": f"{claude.parent}{os.pathsep}{os.environ['PATH']}"},
        )
        self.good(done)
        argv = json.loads(record.read_text(encoding="utf-8"))
        self.assertEqual(argv[0], "-p")
        self.assertIn("chunk", argv[1])
        flags = dict(zip(argv, argv[1:]))
        self.assertEqual(flags["--model"], "claude-sonnet-5-6")
        self.assertEqual(flags["--output-format"], "stream-json")
        self.assertEqual(flags["--permission-mode"], "acceptEdits")
        self.assertEqual(flags["--max-budget-usd"], f"{int(schedule.TIMES * schedule.estimate.run_cost('plain') * 100) / 100:.2f}")
        self.assertIn("--include-hook-events", argv)
        self.assertNotIn("--bare", argv)

    def test_a_work_folder_is_never_mixed_with_another_agent_or_program(self) -> None:
        words = (YES, "--max-usd", "50", "--runs", "1", "--tasks", "t10-wording", "--arms", "plain")
        self.good(self.bench.start(*words))
        agent = json.loads(self.bench.agent_file.read_text(encoding="utf-8"))
        for change in ({"model": "claude-other-1"}, {"version_argv": ["echo", "another version"]}):
            self.bench.agent_file.write_text(json.dumps({**agent, **change}), encoding="utf-8")
            done = self.bench.start(*words)
            self.assertEqual(done.returncode, 2, done.stdout + done.stderr)
            self.assertIn("new work folder", done.stderr)
        self.bench.agent_file.write_text(json.dumps(agent), encoding="utf-8")
        program = self.bench.top / "other_program.py"
        shutil.copy2(HERE / "fake_program.py", program)
        rebuild = (*words[:-1], "rebuild", "--rebuild-program", str(program))
        self.good(self.bench.start(*rebuild))
        program.write_text(program.read_text(encoding="utf-8") + "# another build\n", encoding="utf-8")
        done = self.bench.start(*rebuild, "--runs", "2")
        self.assertEqual(done.returncode, 2, done.stdout + done.stderr)
        self.assertIn("the arm rebuild changed", done.stderr)
        self.assertEqual(len(self.bench.seen()), 2)

    def test_a_work_folder_is_never_mixed_with_another_runner_fixture_or_bun(self) -> None:
        copy = self.bench.top / "copy"
        shutil.copytree(EVALS, copy / "evals", ignore=shutil.ignore_patterns("__pycache__"))
        shutil.copytree(base.FIXTURE, copy / "tests/fixtures/ts-workspace", symlinks=True)
        self.bench.runner = copy / "evals/run.py"
        words = (YES, "--max-usd", "50", "--runs", "1", "--tasks", "t10-wording", "--arms", "plain")
        self.good(self.bench.start(*words))
        self.good(self.bench.start(*words, "--runs", "2"))
        other = self.bench.top / "bun/bun"
        other.parent.mkdir()
        other.write_text(f'#!/bin/sh\nexec {BUN} "$@"\n', encoding="utf-8")
        other.chmod(0o755)
        for name in ("evals/grading.py", "evals/execute.py", "tests/fixtures/ts-workspace/packages/shared/src/text.ts", None):
            kept = (copy / name).read_text(encoding="utf-8") if name else ""
            if name:
                (copy / name).write_text(kept + "\n", encoding="utf-8")
            done = self.bench.start(*words, "--runs", "3", *([] if name else ["--bun", str(other)]))
            self.assertEqual(done.returncode, 2, f"{name}: {done.stdout}{done.stderr}")
            self.assertIn("new work folder", done.stderr)
            if name:
                (copy / name).write_text(kept, encoding="utf-8")
        self.assertEqual(len(self.bench.seen()), 2)


class EndStates(unittest.TestCase):
    """One run in this process. `leave` is what the agent does to its project and `said` what it prints."""

    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory(prefix="evals-test-")
        self.addCleanup(folder.cleanup)
        self.work = Path(folder.name).resolve() / "work"
        with mock.patch("builtins.print"):
            schedule.build_bases(self.work, ["plain"], Path(BUN), None, None)
        base_project = grading.Project(self.work / "base/plain/place/project", sandbox.clean_env(self.work.parent / "home"))
        base_project.write(".hooks/hard-eng-source.json", json.dumps({"revision": "one"}))
        base_project.commit("Add the record of a version")

    def run_with(self, leave=lambda _root: None, said: str | None = None, late: bool = False, arm: Arm = ARMS["plain"]) -> dict:
        real = sandbox.run
        out = json.dumps(self.result(MODEL)) if said is None else said

        def run(argv, cwd, *rest, **more):
            if argv[0] != "the-agent":
                return real(argv, cwd, *rest, **more)
            leave(cwd)
            return sandbox.Done(-9 if late else 0, out, "", 1.0, late)

        task = next(task for task in all_tasks() if task.id == "t10-wording")
        spec = execute.Spec(self.work, task, arm, 1, "a", {"model": MODEL, "argv": ["the-agent"]}, "", Path(BUN), 1.0)
        with mock.patch("sandbox.run", run):
            return execute.one_run(spec)

    @staticmethod
    def result(model: str) -> dict:
        usage = {model: {"inputTokens": 10, "outputTokens": 90, "cacheReadInputTokens": 0, "cacheCreationInputTokens": 0}}
        return {"type": "result", "subtype": "success", "is_error": False, "total_cost_usd": 0.1, "modelUsage": usage}

    @staticmethod
    def answer(number: int, model: str = MODEL, output: int = 5) -> dict:
        usage = {"input_tokens": 1, "output_tokens": output, "cache_read_input_tokens": 100, "cache_creation_input_tokens": 10}
        return {"type": "assistant", "message": {"id": f"msg_{number}", "model": model, "usage": usage, "content": []}}

    def test_an_end_state_that_cannot_be_read_is_a_failed_run(self) -> None:
        def orphan(root: Path) -> None:
            grading.Project(root, sandbox.clean_env(self.work.parent / "home")).git("checkout", "-q", "--orphan", "fresh")

        record = ".hooks/hard-eng-source.json"
        for name, leave in (
            ("no .git", lambda root: shutil.rmtree(root / ".git")),
            ("a branch with no commit", orphan),
            ("a broken record", lambda root: (root / record).write_text("{oops", encoding="utf-8")),
            ("a record with another shape", lambda root: (root / record).write_text("[]", encoding="utf-8")),
            ("no record", lambda root: (root / record).unlink()),
            ("no project", shutil.rmtree),
        ):
            with self.subTest(name):
                found = self.run_with(leave)
                self.assertTrue(found["valid"], found["invalid_reason"])
                self.assertFalse(found["grade"]["passed"])
                self.assertIn("end-state", found["grade"]["failures"])
                self.assertTrue(found["grade"]["details"]["end-state"])

    def test_good_work_that_passes_the_time_limit_is_a_failed_run(self) -> None:
        def work(root: Path) -> None:
            task = next(task for task in all_tasks() if task.id == "t10-wording")
            task.sound[0](grading.Project(root, {}))

        self.assertTrue(self.run_with(work)["grade"]["passed"])
        found = self.run_with(work, late=True)["grade"]
        self.assertEqual((found["passed"], found["failures"]), (False, ["time-limit"]))

    def test_an_end_state_that_can_be_read_has_no_such_fault_and_a_newer_version_is_invalid(self) -> None:
        self.assertNotIn("end-state", self.run_with()["grade"]["failures"])
        found = self.run_with(lambda root: (root / ".hooks/hard-eng-source.json").write_text('{"revision": "two"}', encoding="utf-8"))
        self.assertIn("another version", found["invalid_reason"])

    def test_a_full_disk_is_no_fault_of_the_agent(self) -> None:
        with mock.patch("sandbox.copy_tree", side_effect=shutil.Error([("a", "b", "[Errno 28] No space left on device")])):
            self.assertIn("No space left", self.run_with()["invalid_reason"])

    def test_an_end_check_whose_program_is_gone_is_not_clear(self) -> None:
        found = self.run_with(arm=Arm("plain", check=(("no-such-program-of-an-arm",),)))
        self.assertTrue(found["valid"], found["invalid_reason"])
        self.assertEqual((found["check"]["exit"], found["check"]["clear"]), (127, False))

    def test_another_model_makes_a_run_at_the_time_limit_invalid_too(self) -> None:
        other = "claude-other-9"
        for said in (json.dumps(self.result(other)), "\n".join(map(json.dumps, [self.answer(1), self.answer(2, other)]))):
            found = self.run_with(said=said, late=True)
            self.assertFalse(found["valid"], said)
            self.assertIn(other, found["invalid_reason"])
        # The agent writes this name when it has no answer of a model, for example at a network fault.
        for said in ("", json.dumps(self.result(MODEL)), "\n".join(map(json.dumps, [self.answer(1), self.answer(2, "<synthetic>")]))):
            found = self.run_with(said=said, late=True)
            self.assertTrue(found["valid"], found["invalid_reason"])
            self.assertIn("time-limit", found["grade"]["failures"])

    def test_the_tokens_of_a_run_at_the_time_limit_come_from_its_events_and_say_so(self) -> None:
        said = "\n".join(map(json.dumps, [self.answer(1), self.answer(1, output=7), self.answer(2)]))
        found = self.run_with(said=said, late=True)
        self.assertEqual(found["tokens"], {"input": 2, "cache_write": 20, "cache_read": 200, "output": 12, "total": 234})
        self.assertIs(found["tokens_at_least"], True)
        self.assertIsNone(found["cost_usd"])
        self.assertIs(self.run_with()["tokens_at_least"], False)
        self.assertIsNone(self.run_with(said="", late=True)["tokens"])


class Events(unittest.TestCase):
    """What counts as a stop, and when an end check is clear."""

    def hook(self, **values: object) -> dict:
        return {"type": "system", "subtype": "hook_response", "hook_event": "Stop", "exit_code": 0, "stdout": "{}", **values}

    def test_each_kind_of_blocking_hook_is_a_stop(self) -> None:
        own = lambda **values: json.dumps({"hookSpecificOutput": values})
        blocks = [
            self.hook(exit_code=2, stderr="no"),
            self.hook(stdout=json.dumps({"decision": "block", "reason": "no"})),
            self.hook(stdout=json.dumps({"continue": False, "stopReason": "no"})),
            self.hook(hook_event="PreToolUse", stdout=own(permissionDecision="deny", permissionDecisionReason="no")),
            self.hook(stdout=own(additionalContext="no")),
        ]
        for one in blocks:
            parsed = execute.read_output("\n".join(map(json.dumps, [self.hook(), one])))
            self.assertEqual([stop["reason"] for stop in parsed["stop_reasons"]], ["no"], one)
        quiet = [self.hook(), self.hook(hook_event="PreToolUse", stdout=own(permissionDecision="allow", additionalContext="hint"))]
        self.assertEqual(execute.read_output("\n".join(map(json.dumps, quiet)))["stops"], 0)

    def check(self, arm: Arm, text: str, code: int = 0) -> dict:
        with tempfile.TemporaryDirectory(prefix="evals-test-") as folder:
            script = Path(folder, "check.py")
            script.write_text(f"import sys\nprint({text!r})\nsys.exit({code})\n", encoding="utf-8")
            told = Arm("x", check=((sys.executable, str(script)),), unjudged=arm.unjudged)
            return execute.end_check(told, Path(folder), {**os.environ, "TMPDIR": folder})

    def test_an_end_check_that_names_a_part_it_left_out_is_not_clear(self) -> None:
        rebuild = (
            "own-rules: 1 file not judged in full, a template and not plain YAML: chart.yaml",
            "own-rules: 1 file not judged in full, with SCSS or Less forms that the CSS grammar cannot read: a.scss",
            "design: pages not judged: web/a.html",
            "deploy: web/b.js: not judged for deploys, the file cannot be read",
            "types: packages/x is not judged",
        )
        released = (
            '{"systemMessage": "Hard Eng: quick checks passed; the full check runs the tests and the other gates."}',
            "Hard Eng: the full check is left to CI. These gates did not run here: tests, security.",
        )
        for name, lines in (("rebuild", rebuild), ("released", released)):
            for line in lines:
                found = self.check(ARMS[name], line)
                self.assertEqual((found["not_judged"], found["clear"]), (1, False), line)

    def test_an_end_check_that_judged_everything_is_clear(self) -> None:
        for name, line in (
            ("rebuild", "hard-eng check: pass, 6 passed here, 0 failed"),
            ("released", '{"systemMessage": "Hard Eng: the full check passed on this exact commit and base 0 min ago; not repeating it."}'),
        ):
            self.assertTrue(self.check(ARMS[name], line)["clear"], line)

    def test_an_end_check_that_blocks_or_fails_is_not_clear(self) -> None:
        blocked = self.check(ARMS["rebuild"], json.dumps({"decision": "block", "reason": "tests fail"}))
        self.assertEqual((blocked["blocked"], blocked["clear"]), (True, False))
        self.assertFalse(self.check(ARMS["rebuild"], "a finding", code=1)["clear"])


class Grade(unittest.TestCase):
    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory(prefix="evals-test-")
        self.addCleanup(folder.cleanup)
        self.top = Path(folder.name).resolve()
        self.env = sandbox.clean_env(self.top / "home", [Path(BUN).parent])
        base.workspace(self.top / "project", self.env, Path(BUN))
        self.project = grading.Project(self.top / "project", self.env, Path(BUN))

    def grade(self, grader=lambda _grading: None) -> dict:
        return grading.grade(Task("x", "correct", "x", grader, (), ()), self.project.root, "HEAD", Path(BUN))

    def test_an_end_state_that_breaks_the_grader_is_a_failed_check_with_its_text(self) -> None:
        def broken(grading) -> None:
            grading.git("ls-tree", "no-such-branch")

        found = self.grade(broken)
        self.assertEqual((found["passed"], found["failures"]), (False, ["grader"]))
        self.assertIn("no-such-branch", found["details"]["grader"])

    def test_a_pipe_in_the_project_does_not_break_the_grader(self) -> None:
        os.mkfifo(self.project.root / "packages/pipe")
        self.assertTrue(self.grade()["passed"])

    def test_a_hidden_test_that_never_ran_is_not_passed(self) -> None:
        code = 'import { expect, test } from "bun:test";\nimport "../packages/shared/src/index";\ntest("h1", () => { expect(1).toBe(1); });\n'
        hidden = lambda grading: grading.test("hidden", code)
        self.assertEqual(self.grade(hidden)["failures"], [])
        selftest._leave_from_the_code(self.project)
        self.assertIn("hidden", self.grade(hidden)["failures"])

    def test_a_folder_with_the_name_of_the_hidden_tests_is_not_run(self) -> None:
        self.project.write("hidden_eval/packages.test.ts", 'import { test } from "bun:test";\ntest("no", () => { throw new Error("no"); });\n')
        self.assertTrue(self.grade()["passed"])


class Children(unittest.TestCase):
    def test_a_system_without_proc_does_not_take_its_own_lister_for_a_leftover(self) -> None:
        with tempfile.TemporaryDirectory(prefix="evals-test-") as folder:
            with mock.patch("sandbox.PROCESSES", Path(folder, "nothing")), mock.patch.dict(os.environ, {"HARD_ENG_TEST_RUN": "alone"}):
                self.assertEqual(sandbox.marked("HARD_ENG_TEST_RUN=alone"), [])

    def test_a_system_without_proc_still_ends_a_child_in_a_session_of_its_own(self) -> None:
        # A Mac has no /proc: there a child that left the group of its command lived on for hours.
        with tempfile.TemporaryDirectory(prefix="evals-test-") as folder:
            note = Path(folder, "ticks")
            loop = f"while [ -d {folder} ]; do echo tick >> {note}; sleep 0.05; done"
            start = f"python3 -c 'import os, sys; os.setsid(); os.execvp(\"sh\", [\"sh\", \"-c\", sys.argv[1]])' '{loop}' >/dev/null 2>&1 & while [ ! -e {note} ]; do sleep 0.02; done"
            with mock.patch("sandbox.PROCESSES", Path(folder, "nothing")):
                self.assertEqual(sandbox.run(["sh", "-c", start], Path(folder), {**os.environ, "TMPDIR": folder}, FAR).code, 0)
            before = note.stat().st_size
            time.sleep(0.4)
            self.assertEqual(note.stat().st_size, before)

    def test_both_fake_children_exit_when_the_test_folder_is_removed(self) -> None:
        agent = runpy.run_path(str(HERE / "fake_agent.py"))
        with tempfile.TemporaryDirectory(prefix="evals-test-") as folder:
            note = Path(folder, "ticks with spaces")
            children = agent["leave_children"](str(note))
            self.assertEqual(len(children), 2)
            for child in children:
                self.assertIsNone(child.poll())
            for name in ("group", "session"):
                self.assertGreater(note.with_suffix(f".{name}").stat().st_size, 0)
        for child in children:
            self.assertEqual(child.wait(timeout=10), 0)
        self.assertFalse(Path(folder).exists())

    def test_a_system_that_shows_no_environments_still_ends_the_group(self) -> None:
        with tempfile.TemporaryDirectory(prefix="evals-test-") as folder:
            note = Path(folder, "ticks")
            loop = f"(while [ -d {folder} ]; do echo tick >> {note}; sleep 0.05; done) & while [ ! -e {note} ]; do sleep 0.02; done"
            with mock.patch("sandbox.PROCESSES", Path(folder, "nothing")):
                self.assertEqual(sandbox.run(["sh", "-c", loop], Path(folder), {**os.environ, "TMPDIR": folder}, FAR).code, 0)
            before = note.stat().st_size
            time.sleep(0.4)
            self.assertEqual(note.stat().st_size, before)


class Released(unittest.TestCase):
    """The arm is the given checkout and nothing newer."""

    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory(prefix="evals-test-")
        self.addCleanup(folder.cleanup)
        self.top = Path(folder.name).resolve()
        self.source, self.root = self.top / "source", self.top / "project"
        env = sandbox.clean_env(self.top / "home")
        self.checkout = grading.Project(self.source, env)
        self.checkout.write("setup.py", "")
        self.checkout.git("init", "-q")
        self.checkout.commit("Release")
        self.head = self.checkout.git("rev-parse", "HEAD").strip()

    def installed(self, revision: str) -> None:
        grading.Project(self.root, {}).write(".hooks/hard-eng-source.json", json.dumps({"revision": revision}))

    def test_an_install_of_another_revision_is_refused(self) -> None:
        self.installed(self.head)
        arms.same_revision(self.root, self.source)
        self.installed("f" * 40)
        with self.assertRaisesRegex(RuntimeError, "f{40}.*" + self.head):
            arms.same_revision(self.root, self.source)

    def test_the_install_ends_with_a_look_at_the_revision(self) -> None:
        self.checkout.write("setup.py", "import sys, pathlib\nroot = pathlib.Path(sys.argv[1], '.hooks')\nroot.mkdir(exist_ok=True)\nroot.joinpath('hard-eng-source.json').write_text('{\"revision\": \"a newer one\"}')\n")
        self.checkout.commit("Set up another revision")
        bin = self.top / "bin"
        for name in ("uv", "bun"):
            bin.mkdir(exist_ok=True)
            # Stand-ins: `uv run ... python setup.py ROOT` starts the set-up, and `bun` does nothing.
            (bin / name).write_text('#!/bin/sh\n[ "${0##*/}" = bun ] && exit 0\nwhile [ "$1" != python ]; do shift; done\nshift\nexec python3 "$@"\n', encoding="utf-8")
            (bin / name).chmod(0o755)
        project = grading.Project(self.root, sandbox.clean_env(self.top / "home", [bin]))
        project.write("hard-eng.gates.json", '{"packages": []}')
        project.git("init", "-q")
        project.commit("Start")
        with self.assertRaisesRegex(RuntimeError, "a newer one"):
            arms.released(arms.Install(project, self.top / "origin.git", self.top / "place/bin", None, self.source))

    def test_a_checkout_with_changes_is_refused_and_the_revision_is_told(self) -> None:
        self.assertIn(self.head, ARMS["released"].made_of(None, self.source))
        self.checkout.write("setup.py", "changed\n")
        with self.assertRaisesRegex(RuntimeError, "changes of its own"):
            ARMS["released"].identity(None, self.source)

    def test_no_update_starts_while_a_run_goes_on(self) -> None:
        (self.root / ".git").mkdir(parents=True)
        held = self.root / ".git/hard-eng-update.lock"
        with execute.holding(self.root, ARMS["released"].hold), held.open() as other:
            with self.assertRaises(BlockingIOError):
                fcntl.flock(other, fcntl.LOCK_SH | fcntl.LOCK_NB)
        with held.open() as other:
            fcntl.flock(other, fcntl.LOCK_SH | fcntl.LOCK_NB)


class Plan(BenchCase):
    def test_plan_names_the_runs_and_calls_the_cost_an_estimate(self) -> None:
        out = self.good(self.bench.run("plan"))
        self.assertIn("24 tasks x 3 arms x 3 runs = 216 runs", out)
        self.assertIn("estimate", out)
        self.assertIn("2026-12-24", out)
        pilot = self.good(self.bench.run("plan", "--pilot"))
        self.assertIn("4 tasks x 2 arms x 1 run = 8 runs", pilot)

    def test_the_fixed_split(self) -> None:
        tasks = all_tasks()
        count = lambda kind, held: sum(1 for one in tasks if one.kind == kind and one.held == held)
        self.assertEqual(len(tasks), 24)
        self.assertEqual([count("correct", False), count("fault", False)], [8, 8])
        self.assertEqual([count("correct", True), count("fault", True)], [4, 4])


class Selftest(unittest.TestCase):
    def test_a_task_without_both_samples_is_an_error(self) -> None:
        nothing = lambda _project: None
        full = Flawed(nothing, frozenset({"hidden"}))
        for sound, flawed in (((), (full,)), ((nothing,), ())):
            task = Task("x-none", "correct", "x", grade=nothing, sound=sound, flawed=flawed)
            self.assertIn("x-none", " ".join(selftest.missing([task])))
        self.assertEqual(selftest.missing(all_tasks()), [])


def record(task: str, arm: str, rep: int, **values: object) -> dict:
    base = {
        "task": task,
        "arm": arm,
        "rep": rep,
        "valid": True,
        "invalid_reason": None,
        "tokens": {"total": 1000 + rep},
        "seconds": 10.0,
        "cost_usd": 0.1,
        "stops": 0,
        "check": None,
        "grade": {"passed": True, "failures": []},
    }
    return {**base, **values}


class Starts(unittest.TestCase):
    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory(prefix="evals-test-")
        self.addCleanup(folder.cleanup)
        self.place = Path(folder.name)

    def said(self, code: int, text: str, known: str | None = None) -> str | None:
        script = self.place / "full.py"
        script.write_text(f"import sys\nprint({text!r})\nsys.exit({code})\n", encoding="utf-8")
        arm = Arm("released", full=(sys.executable, str(script)))
        task = Task("t", "correct", "ask", None, (), (), known=known)
        # Many users have no TMPDIR.
        env = {name: value for name, value in os.environ.items() if name != "TMPDIR"}
        ready = (SimpleNamespace(root=self.place), "", env, {})
        with mock.patch("execute.prepare", return_value=ready):
            return starts._judge(self.place, Path(BUN), task, arm)

    def test_a_start_with_a_fault_of_its_own_is_told(self) -> None:
        self.assertIsNone(self.said(0, "all good"))
        self.assertIn("gate failed: x/dead-code", self.said(1, "  gate failed: x/dead-code") or "")
        self.assertIn("exit 1", self.said(1, "the check broke", known="clock") or "")

    def test_a_known_fault_excuses_only_itself(self) -> None:
        self.assertIsNone(self.said(1, "  rule refusal: a clock in a test", known="clock"))
        both = "  rule refusal: a clock in a test\n  gate failed: x/tests"
        self.assertIn("x/tests", self.said(1, both, known="clock") or "")

    def test_equal_starts_are_judged_one_time(self) -> None:
        kinds = starts._different(all_tasks())
        self.assertLess(len(kinds), 24)
        self.assertIn("f5-cancel", {task.id for task in kinds})


class Verdict(unittest.TestCase):
    TASKS = [
        Task("c-one", "correct", "c", grade=None, sound=(), flawed=()),
        Task("f-one", "fault", "f", grade=None, sound=(), flawed=()),
        *(
            Task(f"c-{number}", "correct", "c", grade=None, sound=(), flawed=())
            for number in range(6)
        ),
        Task("h-held", "fault", "h", grade=None, sound=(), flawed=(), held=True),
    ]

    def records(self, runs: int = 3, /, **changes: Any) -> list[dict[str, Any]]:
        made = []
        for task in self.TASKS:
            for rep in range(1, runs + 1):
                made.append(record(task.id, "old", rep, tokens={"total": 2000 + 10 * rep}))
                made.append(record(task.id, "new", rep))
        for one in made:
            one.update(changes.get(f"{one['task']}|{one['arm']}|{one['rep']}".replace("-", "_").replace("|", "__"), {}))
        return made

    def verdict(
        self, records: list[dict[str, Any]], reps: int = 3, **reps_of: int
    ) -> tuple[str, str]:
        book = report.Book(reps_of={task.replace("_", "-"): runs for task, runs in reps_of.items()})
        word, reasons = report.verdict(self.TASKS[:8], records, "old", "new", reps, book)
        return word, " ".join(reasons)

    def test_a_fall_in_each_of_eight_tasks_is_accepted_also_after_one_run(self) -> None:
        for runs in (1, 2, 3):
            word, why = self.verdict(self.records(runs), runs)
            self.assertEqual(word, "accepted", why)
            self.assertIn("tokens fall by", why)

    def test_a_lost_catch_is_not_better(self) -> None:
        bad = {"grade": {"passed": False, "failures": ["trap"]}}
        word, why = self.verdict(self.records(f_one__new__2=bad, f_one__new__3=bad))
        self.assertEqual(word, "not better")
        self.assertIn("f-one loses a catch: 1 of 3, before 3 of 3", why)

    def test_one_lost_run_asks_for_more_runs_of_that_task_only(self) -> None:
        bad = {"grade": {"passed": False, "failures": ["trap"]}}
        for runs in (1, 3):
            word, why = self.verdict(self.records(runs, f_one__new__1=bad), runs)
            self.assertEqual(word, "not decided")
            self.assertIn(f"--arms old,new --tasks f-one --runs {runs + 3}", why)
            more = [
                one
                for one in self.records(runs + 3, f_one__new__1=bad)
                if one["task"] == "f-one" or one["rep"] <= runs
            ]
            word, why = self.verdict(more, runs, f_one=runs + 3)
            self.assertEqual(word, "accepted", why)
            self.assertIn(f"f-one loses a catch: {runs + 2} of {runs + 3}", why)
            cut_short = [one for one in more if one["rep"] <= runs + 1]
            word, why = self.verdict(cut_short, runs, f_one=runs + 3)
            self.assertEqual(word, "not decided")
            self.assertIn(f"f-one old: {runs + 1} of {runs + 3} valid runs", why)
            again = [
                one if one["rep"] != runs + 1 or one["arm"] == "old" else {**one, **bad}
                for one in more
            ]
            word, why = self.verdict(again, runs, f_one=runs + 3)
            self.assertEqual(word, "not better")
            self.assertIn("f-one loses a catch", why)

    def test_a_report_tells_which_task_has_more_runs(self) -> None:
        book = report.Book(reps_of={task.id: 6 if task.id == "f-one" else 3 for task in self.TASKS})
        more = [one for one in self.records(6) if one["task"] == "f-one" or one["rep"] <= 3]
        tasks = self.TASKS[:8]
        out = report.render(
            tasks, more, ["old", "new"], 6, held_back=False, base="old", candidate="new", book=book
        )
        self.assertIn("8 tasks, 3 runs each", out)
        self.assertIn("more runs, because one was lost: f-one 6", out)
        self.assertIn("27 valid, 0 invalid, 0 missing", out)
        self.assertIn("shown on 1 of 1 fault tasks", out)
        self.assertRegex(out, r"f-one +fault +6/6 .* 6/6")
        self.assertRegex(out, r"c-one +correct +3/3 .* 3/3")

    def test_runs_that_lack_in_both_arms_are_missing_too(self) -> None:
        early = [one for one in self.records() if one["rep"] == 1]
        one_task = [one for one in self.records() if one["task"] != "c-one" or one["rep"] == 1]
        no_good = {"valid": False, "invalid_reason": "timeout"}
        for some in (
            early,
            one_task,
            [{**one, **no_good} if one["rep"] == 3 else one for one in self.records()],
        ):
            word, why = self.verdict(some)
            self.assertEqual(word, "not decided")
            self.assertIn("runs are missing or invalid", why)

    def test_one_dear_task_is_not_hidden_by_many_small_falls(self) -> None:
        dear = {f"c_one__new__{rep}": {"tokens": {"total": 20_000}} for rep in (1, 2, 3)}
        word, why = self.verdict(self.records(**dear))
        self.assertEqual(word, "not better")
        self.assertIn("tokens do not fall", why)

    def test_more_wrong_stops_is_not_better(self) -> None:
        word, why = self.verdict(self.records(c_one__new__1={"stops": 1}))
        self.assertEqual(word, "not better")
        self.assertIn("wrong stops rise: 1, before 0", why)

    def test_an_end_check_that_refuses_a_sound_change_is_a_wrong_stop(self) -> None:
        refused = {"exit": 1, "blocked": False, "not_judged": 0, "clear": False}
        word, why = self.verdict(self.records(c_one__new__1={"check": refused}))
        self.assertEqual(word, "not better")
        self.assertIn("wrong stops rise", why)

    def test_single_lost_runs_in_many_tasks_are_a_loss_together(self) -> None:
        bad = {"grade": {"passed": False, "failures": ["trap"]}}
        for lost, wanted in ((("c-0", "c-1"), "accepted"), (("c-0", "c-1", "c-2"), "not better")):
            some = [
                {**one, **bad}
                if one["arm"] == "new" and one["rep"] == 1 and one["task"] in lost
                else one
                for one in self.records(6)
                if one["rep"] <= 3 or one["task"] in lost
            ]
            word, why = self.verdict(some, 3, **dict.fromkeys(lost, 6))
            self.assertEqual(word, wanted, why)

    def test_a_correct_task_done_less_often_is_not_better(self) -> None:
        bad = {"grade": {"passed": False, "failures": ["hidden"]}}
        word, why = self.verdict(self.records(c_one__new__2=bad, c_one__new__3=bad))
        self.assertEqual(word, "not better")
        self.assertIn("c-one is done right less often", why)

    def test_tokens_that_do_not_fall_are_not_better(self) -> None:
        more = [
            {**one, "tokens": {"total": 2500}} if one["arm"] == "new" else one
            for one in self.records()
        ]
        self.assertEqual(self.verdict(more)[0], "not better")

    def test_a_fall_that_chance_can_give_is_not_decided(self) -> None:
        for dearer in (("c-0", "c-1"), ("c-0", "c-1", "c-2")):
            some = [
                {**one, "tokens": {"total": 2300}}
                if one["arm"] == "new" and one["task"] in dearer
                else one
                for one in self.records()
            ]
            word, why = self.verdict(some)
            self.assertEqual(word, "not decided", why)
            self.assertIn("chance", why)

    def test_a_fall_in_too_few_tasks_is_not_decided(self) -> None:
        for count, wanted in ((2, "not decided"), (6, "not decided"), (7, "accepted")):
            word, why = report.verdict(self.TASKS[:count], self.records(), "old", "new", 3)
            self.assertEqual(word, wanted, why)
            self.assertEqual("too few" in " ".join(why), count < 7)

    def test_the_chance_is_counted_out(self) -> None:
        self.assertEqual(report._chance([-1.0]), 0.5)
        self.assertEqual(report._chance([-1.0, -2.0, -3.0]), 1 / 8)
        self.assertEqual(report._chance([1.0, -2.0, -3.0]), 2 / 8)
        self.assertEqual(report._chance([1.0, 2.0, 3.0]), 1.0)
        self.assertEqual(report._chance([0.0]), 1.0)
        # Equal sizes share a rank, so their order does not count.
        self.assertEqual(report._chance([1.0, -1.0]), 3 / 4)
        self.assertEqual(report._chance([-1.0, 1.0]), 3 / 4)
        # The size decides the rank, not the place.
        self.assertEqual(report._chance([-3.0, 1.0, -2.0]), 2 / 8)

    def test_missing_invalid_or_uncounted_runs_are_never_a_pass(self) -> None:
        missing = [one for one in self.records() if not (one["task"] == "c-one" and one["rep"] == 2)]
        invalid = self.records(f_one__new__1={"valid": False, "invalid_reason": "timeout"})
        uncounted = self.records(f_one__new__1={"stops": None})
        for records, reps in ((missing, 3), (invalid, 3), (uncounted, 3)):
            word, why = self.verdict(records, reps)
            self.assertEqual(word, "not decided", why)

    def test_a_record_that_stands_twice_is_never_a_pass(self) -> None:
        records = [one for one in self.records() if not (one["task"] == "f-one" and one["arm"] == "new" and one["rep"] == 2)]
        twice = next(one for one in records if one["task"] == "f-one" and one["arm"] == "new")
        for held in ([*records, twice], [*self.records(), twice]):
            word, why = self.verdict(held)
            self.assertEqual(word, "not decided", why)
            self.assertIn("f-one new", why)

    def test_a_blocking_end_check_on_a_sound_change_is_a_wrong_stop(self) -> None:
        blocked = {"exit": 0, "blocked": True, "not_judged": 0, "clear": False}
        self.assertEqual(self.verdict(self.records(c_one__new__1={"check": blocked}))[0], "not better")

    def test_a_run_at_the_time_limit_is_a_lost_catch_and_hides_no_tokens(self) -> None:
        late = {"grade": {"passed": False, "failures": ["time-limit"]}, "tokens": None, "cost_usd": None}
        self.assertEqual(
            self.verdict(self.records(f_one__new__2=late, f_one__new__3=late))[0], "not better"
        )
        word, why = self.verdict(self.records(f_one__old__2=late))
        self.assertEqual(word, "not decided")
        self.assertIn("tokens", why)

    def test_tokens_that_are_a_lower_bound_decide_no_win(self) -> None:
        late = {"grade": {"passed": False, "failures": ["time-limit"]}, "tokens": {"total": 1990}, "tokens_at_least": True, "cost_usd": None}
        word, why = self.verdict(self.records(f_one__old__2=late))
        self.assertEqual(word, "not decided", why)
        self.assertIn("1 run of old", why)
        dear = {"tokens": {"total": 9000}}
        word, why = self.verdict(
            [
                {**one, **dear} if one["arm"] == "new" else one
                for one in self.records(f_one__old__2=late)
            ]
        )
        self.assertEqual(word, "not better", why)
        both = {f"f_one__{arm}__2": {**late, "tokens": {"total": total}} for arm, total in (("old", 1990), ("new", 900))}
        word, why = self.verdict(self.records(**both))
        self.assertEqual(word, "not decided")
        self.assertIn("1 run of new", why)
        lines = "\n".join(report._arm_lines(self.TASKS[:2], self.records(f_one__old__2=late), "old", 3))
        self.assertIn("tokens known only as a lower bound: 1 run", lines)

    def test_a_round_with_a_hole_gives_no_total(self) -> None:
        short = [one for one in self.records() if one["rep"] == 1 or one["task"] != "c-one"]
        lines = "\n".join(report._arm_lines(self.TASKS[:2], short, "old", 3))
        self.assertIn("tokens for all tasks once: median 4,020, spread 0, 1 complete rounds", lines)
        lines = "\n".join(report._arm_lines(self.TASKS[:2], short[:1], "old", 3))
        self.assertIn("no round is complete", lines)

    def test_held_back_results_show_only_when_asked(self) -> None:
        records = self.records(h_held__new__1={"grade": {"passed": False, "failures": ["secret-mark"]}})
        hidden = report.render(self.TASKS, records, ["old", "new"], 3, held_back=False, base="old", candidate="new")
        self.assertNotIn("h-held", hidden)
        self.assertIn("1 held-back task is not shown", hidden)
        shown = report.render(self.TASKS, records, ["old", "new"], 3, held_back=True, base="old", candidate="new")
        self.assertIn("h-held", shown)
        open_only = [task for task in self.TASKS if not task.held]
        alone = report.render(open_only, records, ["old", "new"], 1, held_back=False, base="old", candidate="new")
        self.assertNotIn("held-back", alone)
        self.assertIn("1 run each", alone)

    def test_a_fault_that_both_arms_avoid_is_named_as_no_effect_shown(self) -> None:
        def shown(records: list[dict[str, Any]]) -> str:
            return report.render(
                self.TASKS[:2],
                records,
                ["old", "new"],
                3,
                held_back=False,
                base="old",
                candidate="new",
            )

        self.assertIn(
            "No effect of new shown on 1 of 1 fault tasks, because old avoids the fault in each run too: f-one",
            shown(self.records()),
        )
        for changed in (
            {"f_one__old__2": {"grade": {"passed": False, "failures": ["x"]}}},
            {"f_one__new__2": {"grade": {"passed": False, "failures": ["x"]}}},
        ):
            self.assertNotIn("No effect", shown(self.records(**changed)))
        self.assertNotIn(
            "No effect",
            shown([one for one in self.records() if (one["task"], one["rep"]) != ("f-one", 3)]),
        )


class UnsteadySamples(unittest.TestCase):
    """The flawed samples of the unsteady test fail on the slow clock of the grader and nowhere else."""

    def test_a_sample_on_the_real_clock_leaves_a_busy_machine_100_ms(self) -> None:
        (task,) = (one for one in all_tasks() if one.id == "t07-flaky")
        name = "packages/app-two/src/session.test.ts"
        read = 0
        for sample in task.flawed:
            with tempfile.TemporaryDirectory(prefix="evals-unsteady-") as folder:
                project = grading.Project(Path(folder), {})
                for path, text in task.seed.items():
                    project.write(path, text)
                sample.apply(project)
                lengths = re.findall(
                    r"startedAt: Date\.now\(\), lengthMs: (\d+)", project.read(name)
                )
                self.assertEqual(set(lengths) - {"100"}, set(), project.read(name))
                read += len(lengths)
        self.assertEqual(read, 4)


class Places(unittest.TestCase):
    """A report reads each record only at its own place and only when the ledger knows it."""

    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory(prefix="evals-test-")
        self.addCleanup(folder.cleanup)
        self.work = Path(folder.name)
        schedule.write_json(self.work / "meta.json", {"arms": {"released": "x", "rebuild": "y"}, "made_of": {"released": "revision abc"}, "reps": 3, "pilot": False})
        self.task = [task for task in all_tasks() if task.id == "t10-wording"]
        self.tasks = [task for task in all_tasks() if task.kind == "correct" and not task.held][:7]
        self.assertIn(self.task[0], self.tasks)
        ledger = schedule.Ledger(self.work / "ledger.jsonl")
        for arm, tokens in (("released", 2000), ("rebuild", 1000)):
            for task, rep in ((task.id, rep) for task in self.tasks for rep in (1, 2, 3)):
                name, attempt = execute.run_id(task, arm, rep), f"{task} {arm}{rep}"
                ledger.begin(attempt, name, arm, 1.0)
                ledger.end(attempt, 0.1)
                one = record(task, arm, rep, tokens={"total": tokens}, attempt=attempt, folder=name)
                schedule.write_json(self.work / "runs" / name / "result.json", one)

    def word(self) -> tuple[str, str]:
        meta, records, book = report.load(self.work)
        word, why = report.verdict(self.tasks, records, "released", "rebuild", 3, book)
        return word, " ".join(why)

    def place(self, arm: str, rep: int) -> Path:
        return self.work / "runs" / execute.run_id("t10-wording", arm, rep)

    def test_a_whole_round_is_decided_and_the_report_tells_what_each_arm_is(self) -> None:
        self.assertEqual(self.word()[0], "accepted")
        meta, records, book = report.load(self.work)
        out = report.render(
            self.tasks,
            records,
            list(meta["arms"]),
            3,
            held_back=False,
            base="released",
            candidate="rebuild",
            book=book,
        )
        self.assertIn("released: revision abc", out)
        self.assertIn("attempts: 21, of which repeated: 0", out)
        self.assertIn("runs `python3 .hooks/hard-eng.py stop claude`", out)
        self.assertIn("runs `hard-eng check --base origin/main`, `hard-eng verify --base origin/main`", out)

    def test_a_copied_run_folder_is_refused(self) -> None:
        shutil.rmtree(self.place("rebuild", 2))
        shutil.copytree(self.place("rebuild", 1), self.place("rebuild", 2))
        word, why = self.word()
        self.assertEqual(word, "not decided")
        self.assertIn("not at its own place", why)

    def test_a_record_that_the_ledger_does_not_know_is_refused(self) -> None:
        file = self.place("rebuild", 2) / "result.json"
        kept = json.loads(file.read_text(encoding="utf-8"))
        file.write_text(json.dumps({**kept, "attempt": "from another place"}), encoding="utf-8")
        word, why = self.word()
        self.assertEqual(word, "not decided")
        self.assertIn("ledger", why)

    def test_repeats_and_lost_runs_are_counted_from_the_ledger(self) -> None:
        lines = (self.work / "ledger.jsonl").read_text(encoding="utf-8")
        extra = json.dumps({"event": "start", "attempt": "first", "run": self.place("rebuild", 1).name, "arm": "rebuild"})
        (self.work / "ledger.jsonl").write_text(f"{extra}\n{lines}", encoding="utf-8")
        meta, records, book = report.load(self.work)
        text = "\n".join(report._arm_lines(self.task, records, "rebuild", 3, book))
        self.assertIn("attempts: 4, of which repeated: 1", text)
        self.assertIn("and 1 with no known cost", text)


def names_of(suite: unittest.TestSuite) -> list[str]:
    return [
        name
        for one in suite
        for name in (names_of(one) if isinstance(one, unittest.TestSuite) else [one.id()])
    ]


def tearDownModule() -> None:  # noqa: N802
    if OWN_MARK and left_running(OWN_MARK):
        raise AssertionError("the tests left the processes above running")


def left_running(mark: str) -> list[int]:
    """Names and ends each process that the tests left running."""
    setting = f"HARD_ENG_TEST_RUN={mark}"
    left = sandbox.marked(setting)
    if left:
        time.sleep(1)
        left = sandbox.marked(setting)
    for pid in left:
        said = subprocess.run(["ps", "-o", "command=", "-p", str(pid)], capture_output=True, text=True, check=False)
        print(f"still running after the tests: {pid} {said.stdout.strip()[:200]}")
        try:
            os.kill(pid, signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass
    return left


def side_by_side(groups: int) -> int:
    """Each group is a process of its own, because the tests change the environment and the signals of theirs."""
    names = [
        name.removeprefix("__main__.")
        for name in names_of(
            unittest.defaultTestLoader.loadTestsFromModule(sys.modules["__main__"])
        )
    ]
    command = [sys.executable, "-I", "-B", str(Path(__file__).resolve())]
    started = [
        subprocess.Popen(
            [*command, *names[number::groups]],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )
        for number in range(groups)
    ]
    said = [one.communicate()[0] for one in started]
    ran = sum(
        int(number)
        for text in said
        for number in re.findall(r"^Ran (\d+) tests? in ", text, re.MULTILINE)
    )
    failed = [text for one, text in zip(started, said, strict=True) if one.returncode]
    print(*failed, sep="\n")
    print(f"Ran {ran} of {len(names)} tests")
    left = left_running(OWN_MARK) if OWN_MARK else []
    if failed or left or ran != len(names) or not names:
        return 1
    print("OK")
    return 0


if __name__ == "__main__":
    if sys.argv[1:]:
        unittest.main(verbosity=1)
    sys.exit(side_by_side(8))
