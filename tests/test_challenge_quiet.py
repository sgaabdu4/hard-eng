"""A reviewer that prints a quota line and then goes quiet is a quota failure and the next reviewer takes over, never a clean review."""

import json
import os
import stat
import sys
import time
from pathlib import Path

import challenge
import challenge_host
import challenge_quiet
import look_repair
import look_reviewer
import pytest
from conftest import SEAL, fake_cli, git, gone
from test_challenge import big, git_only_path, record_of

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


FAILURES = {
    "quota": "Claude AI usage limit reached",
    "auth": "Not logged in. Please run /login",
    "connection": "Connection error: the network is unreachable",
}
REPORTED = [
    ("quota", "You've hit your weekly limit"),
    ("auth", "Invalid API key"),
    ("auth", "OAuth token has expired"),
]
CLAUDE_WARNING = "Warning: Code Mode (experimental) isn't available. Starting with the ordinary tools.\n"
CODEX_WARNING = "warning: Model metadata for `gpt-x` not found.\n"


def session_of(monkeypatch: pytest.MonkeyPatch, host: str) -> None:
    for name in ("CLAUDECODE", "CODEX_THREAD_ID"):
        monkeypatch.delenv(name, raising=False)
    if host == "claude":
        monkeypatch.setenv("CLAUDECODE", "1")
    else:
        monkeypatch.setenv("CODEX_THREAD_ID", "codex-1")


def delay_kind(branch: Path, reviewer: str) -> str:
    delays = json.loads(challenge.delay_path(challenge.common_dir(branch)).read_text())
    return delays[reviewer]["kind"]


@pytest.mark.parametrize(("kind", "error"), [*FAILURES.items(), *REPORTED])
@pytest.mark.parametrize(
    ("reviewer", "host"), [("claude", "codex"), ("codex", "claude")]
)
def test_a_failed_reviewer_names_its_stdout_error_not_its_stderr_warning_and_is_delayed(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    kind: str,
    error: str,
    reviewer: str,
    host: str,
) -> None:
    big(branch)
    if reviewer == "claude":
        fake_cli(tmp_path / "bin", "claude", error, 1, CLAUDE_WARNING)
    else:
        fake_cli(tmp_path / "bin", "codex", "", 1, f"ERROR: {error}\n{CODEX_WARNING}")
    fake_cli(tmp_path / "bin", host, "Looks solid.\nVERDICT: clean")
    session_of(monkeypatch, host)
    assert challenge.challenge(branch, None, None) == 0
    shown = "ERROR: " + error if reviewer == "codex" else error
    other = "agy exited 1: agy not faked by this test"
    line = (
        f"Fresh {host} session reviewed, because: {reviewer} exited 1: {shown}; {other}"
    )
    assert line in capsys.readouterr().out.splitlines()
    assert delay_kind(branch, reviewer) == kind


UNMATCHED = [
    "stream disconnected before completion: error sending request for url (https://chatgpt.com/backend-api/codex/responses)",
    "Your access token could not be refreshed because your refresh token was already used. Please log out and sign in again.",
    "The reviewer stopped for a reason that names no kind",
]


@pytest.mark.parametrize("error", UNMATCHED)
def test_a_failed_reviewer_whose_error_matches_no_word_is_delayed_with_the_default_kind(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, error: str
) -> None:
    big(branch)
    fake_cli(tmp_path / "bin", "codex", "", 1, f"ERROR: {error}\n{CODEX_WARNING}")
    fake_cli(tmp_path / "bin", "claude", "Looks solid.\nVERDICT: clean")
    session_of(monkeypatch, "claude")
    assert challenge.challenge(branch, None, None) == 0
    path = challenge.delay_path(challenge.common_dir(branch))
    delays = json.loads(path.read_text()) if path.is_file() else {}
    assert delays.get("codex", {}).get("kind") == "failed"


@pytest.mark.parametrize(
    ("outcome", "kind"),
    [
        ("not done: codex exited 1: no error output", "failed"),
        ("not done: codex timed out after 30s", "timeout"),
        ("not done: codex opened no pictures", "no pictures"),
        ("not done: codex is not installed", None),
        ("not done: codex gave no exact VERDICT line", None),
    ],
)
def test_only_an_exited_outcome_takes_the_default_kind(
    outcome: str, kind: str | None
) -> None:
    assert challenge_quiet.failure_kind(outcome, "codex") == kind


def only_installed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, *reviewers: str
) -> Path:
    """Only `reviewers` are installed agent programs; the folder for the pictures."""
    for name in {"claude", "codex", "agy"} - set(reviewers):
        (tmp_path / "bin" / name).unlink(missing_ok=True)
    paths = [tmp_path / "bin", SEAL, git_only_path(tmp_path)]
    monkeypatch.setenv("PATH", os.pathsep.join(map(str, paths)))
    folder = tmp_path / "work"
    folder.mkdir()
    return folder


def test_a_host_that_is_the_only_reviewer_and_fails_is_delayed_by_a_local_challenge(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    fake_cli(tmp_path / "bin", "claude", FAILURES["quota"], 1, CLAUDE_WARNING)
    only_installed(tmp_path, monkeypatch, "claude")
    session_of(monkeypatch, "claude")
    assert challenge_host.host_review(branch, None, None, (True, "", "")) == 1
    assert challenge.delay_path(challenge.common_dir(branch)).is_file()
    assert delay_kind(branch, "claude") == "quota"


def stream_failure(reviewer: str, error: str) -> str:
    if reviewer == "claude":
        rows = [
            {"type": "system", "subtype": "init"},
            {"type": "assistant", "error": "unknown", "message": {"role": "assistant"}},
            {"type": "result", "subtype": "success", "is_error": True, "result": error},
        ]
    else:
        rows = [
            {"type": "turn.started"},
            {"type": "error", "message": "Reconnecting... 2/5"},
            {"type": "turn.failed", "error": {"message": error}},
        ]
    return "\n".join(json.dumps(row) for row in rows)


def failing_look_reviewer(tmp_path: Path, reviewer: str, error: str) -> None:
    warning = CLAUDE_WARNING if reviewer == "claude" else CODEX_WARNING
    fake_cli(tmp_path / "bin", reviewer, stream_failure(reviewer, error), 1, warning)


@pytest.mark.parametrize("kind", FAILURES)
@pytest.mark.parametrize("reviewer", ["claude", "codex"])
def test_a_failed_look_reviewer_names_the_error_of_its_stream_and_is_delayed(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    kind: str,
    reviewer: str,
) -> None:
    error = FAILURES[kind]
    failing_look_reviewer(tmp_path, reviewer, error)
    folder = only_installed(tmp_path, monkeypatch, reviewer)
    ran = look_reviewer.run_first_reviewer(
        reviewer, folder, "Look at the pictures.", branch
    )
    assert ran == (reviewer, True, None, f"not done: {reviewer} exited 1: {error}", [])
    assert delay_kind(branch, reviewer) == kind


def test_each_failed_look_reviewer_attempt_is_delayed_the_last_one_too(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    failing_look_reviewer(tmp_path, "codex", FAILURES["auth"])
    failing_look_reviewer(tmp_path, "claude", FAILURES["quota"])
    folder = only_installed(tmp_path, monkeypatch, "codex", "claude")
    ran = look_reviewer.run_first_reviewer(
        "claude", folder, "Look at the pictures.", branch
    )
    earlier = f"not done: codex exited 1: {FAILURES['auth']}"
    last = f"not done: claude exited 1: {FAILURES['quota']}"
    assert ran == ("claude", True, None, last, [earlier])
    assert (delay_kind(branch, "codex"), delay_kind(branch, "claude")) == (
        "auth",
        "quota",
    )


def test_a_failed_repair_run_of_a_look_reviewer_is_delayed(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    failing_look_reviewer(tmp_path, "codex", FAILURES["quota"])
    only_installed(tmp_path, monkeypatch, "codex")
    refused = ("not done: the answer has no VERDICT line", [], {})
    kept = look_repair.repaired("codex", branch, "Looks fine.", lambda _: refused)
    assert kept == ("Looks fine.", refused)
    assert challenge.delay_path(challenge.common_dir(branch)).is_file()
    assert delay_kind(branch, "codex") == "quota"
