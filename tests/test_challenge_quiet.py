"""A reviewer that prints a quota line and then goes quiet is a quota failure and the next reviewer takes over, never a clean review."""

import json
import stat
import sys
import time
from pathlib import Path

import challenge
import challenge_quiet
import pytest
from conftest import fake_cli, git, gone
from test_challenge import big, record_of

QUOTA_THEN_QUIET = """#!{python}
import subprocess, sys, time
child = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])
open({pid!r}, "w").write(str(child.pid))
sys.stderr.write("user\\nreview the rate limit handling in src/limits.py\\nERROR: You have hit your usage limit. Try again later.\\n")
sys.stderr.flush()
time.sleep(60)
"""

ECHOED_THEN_QUIET = """#!{python}
import sys, time
sys.stderr.write("user\\nreview the rate limit handling in src/limits.py\\n")
sys.stderr.write("    QUOTA = ('usage limit', 'quota', 'rate limit')\\n")
sys.stderr.flush()
time.sleep(3)
print("Looks solid.")
print("VERDICT: clean")
"""

PROMPT_THEN_QUIET = """#!{python}
import sys, time
sys.stderr.write("user\\nreview the usage limit handling in src/limits.py\\n")
sys.stderr.flush()
time.sleep(3)
print("Looks solid.")
print("VERDICT: clean")
"""

QUOTA_LINE_THEN_MORE = """#!{python}
import sys, time
sys.stderr.write("ERROR: You have hit your usage limit.\\n")
sys.stderr.write("hook: SessionEnd Completed\\n")
sys.stderr.flush()
time.sleep(3)
print("Looks solid.")
print("VERDICT: clean")
"""


def reviewer(directory: Path, name: str, script: str) -> None:
    directory.mkdir(exist_ok=True)
    path = directory / name
    path.write_text(script.format(python=sys.executable, pid=str(directory / "pid")))
    path.chmod(path.stat().st_mode | stat.S_IEXEC)


@pytest.fixture
def quick(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(challenge, "TIMEOUT_SECONDS", 30)
    monkeypatch.setattr(challenge_quiet, "QUIET_SECONDS", 1)
    monkeypatch.setattr(challenge_quiet, "WATCH_SECONDS", 0.2)
    monkeypatch.setenv("CLAUDECODE", "1")


def hung_codex_and_quota_agy(branch: Path, tmp_path: Path) -> None:
    big(branch)
    reviewer(tmp_path / "bin", "codex", QUOTA_THEN_QUIET)
    fake_cli(tmp_path / "bin", "agy", "", 1, "quota reached")


def test_a_reviewer_that_prints_a_quota_line_and_goes_quiet_counts_as_a_quota_failure(
    branch: Path, tmp_path: Path, quick: None
) -> None:
    hung_codex_and_quota_agy(branch, tmp_path)
    fake_cli(tmp_path / "bin", "claude", "Looks solid.\nVERDICT: clean")
    started = time.monotonic()
    assert challenge.challenge(branch, None, None) == 0
    assert time.monotonic() - started < 20
    record = record_of(branch)
    assert "timed out" not in record["fresh"]
    assert "usage limit" in record["fresh"]
    assert record["reviewer"] == "claude"
    delays = json.loads(challenge.delay_path(challenge.common_dir(branch)).read_text())
    assert delays["codex"]["kind"] == "quota"
    assert gone(tmp_path / "bin" / "pid")


def test_a_hung_quota_reviewer_is_never_counted_clean_when_every_reviewer_fails(
    branch: Path, tmp_path: Path, quick: None
) -> None:
    hung_codex_and_quota_agy(branch, tmp_path)
    fake_cli(tmp_path / "bin", "claude", "", 1, "usage limit")
    assert challenge.challenge(branch, None, None) == 1
    outcome = record_of(branch)["outcome"]
    assert outcome.startswith("not done") and "usage limit" in outcome
    assert git(branch, "status", "--porcelain", "--untracked-files=no") == ""


@pytest.mark.parametrize(
    "script", [ECHOED_THEN_QUIET, PROMPT_THEN_QUIET, QUOTA_LINE_THEN_MORE]
)
def test_a_quota_word_in_echoed_text_in_the_echoed_prompt_or_in_a_line_that_more_output_followed_does_not_stop_a_reviewer(
    branch: Path, tmp_path: Path, quick: None, script: str
) -> None:
    big(branch)
    reviewer(tmp_path / "bin", "codex", script)
    assert challenge.challenge(branch, None, None) == 0
    record = record_of(branch)
    assert (record["reviewer"], record["outcome"]) == ("codex", "clean")
