"""Runs the add-on's tests: `python3 -I -B run.py [report.json [test folder]]`.

The tests are dealt to processes that run side by side.
"""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "scripts"), str(HERE)]

from harness import seal


class Report(unittest.TextTestResult):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.passed = []

    def addSuccess(self, test):
        super().addSuccess(test)
        self.passed.append(test.id())

    def names(self):
        return {
            "run": self.testsRun,
            "passed": self.passed,
            "failed": [test.id() for test, _ in [*self.failures, *self.errors]]
            + [test.id() for test in self.unexpectedSuccesses],
            "skipped": [test.id() for test, _ in [*self.skipped, *self.expectedFailures]],
        }


SHARDS = 8


def one(folder, report, names):
    seal()
    sys.path.insert(0, folder)
    suite = unittest.defaultTestLoader.loadTestsFromNames(names)
    result = unittest.TextTestRunner(resultclass=Report).run(suite)
    Path(report).write_text(json.dumps(result.names()))


def names_in(suite):
    for test in suite:
        if isinstance(test, unittest.TestSuite):
            yield from names_in(test)
        else:
            yield test.id()


def side_by_side(folder):
    """The joined report; a process that leaves no report is a failure."""
    sys.path.insert(0, str(folder))
    found = unittest.defaultTestLoader.discover(str(folder), top_level_dir=str(folder))
    names = sorted(names_in(found))
    total = {"run": 0, "passed": [], "failed": [], "skipped": []}
    total["failed"] = [name for name in names if name.startswith("unittest.")]
    names = [name for name in names if name not in total["failed"]]
    with tempfile.TemporaryDirectory() as scratch:
        started = []
        for shard in range(min(SHARDS, len(names))):
            report, log = Path(scratch, f"{shard}.json"), Path(scratch, f"{shard}.log")
            command = [sys.executable, "-I", "-B", __file__, "--one", str(folder), str(report)]
            with log.open("w") as out:
                child = subprocess.Popen([*command, *names[shard::SHARDS]], stdout=out, stderr=out)
            started.append((shard, child, report, log))
        for shard, child, report, log in started:
            code = child.wait()
            if code or not report.is_file():
                total["failed"].append(f"shard {shard} left no report, exit {code}")
                sys.stderr.write(log.read_text())
                continue
            part = json.loads(report.read_text())
            total["run"] += part["run"]
            for key in ("passed", "failed", "skipped"):
                total[key] += part[key]
            if part["failed"] or part["skipped"]:
                sys.stderr.write(log.read_text())
    return total


def main(argv):
    if argv[:1] == ["--one"]:
        one(argv[1], argv[2], argv[3:])
        return 0
    folder = Path(argv[1]).resolve() if len(argv) > 1 else HERE
    total = side_by_side(folder)
    if argv:
        Path(argv[0]).write_text(json.dumps(total))
    print(f"ran {total['run']}, failed {len(total['failed'])}, skipped {len(total['skipped'])}")
    bad = total["failed"] or total["skipped"] or not total["run"]
    return 1 if bad else 0


if __name__ == "__main__":
    os.environ.pop("PYTHONDONTWRITEBYTECODE", None)
    raise SystemExit(main(sys.argv[1:]))
