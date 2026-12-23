"""A tool that a test runs in this process leaves the signal handlers and the deadline of the run as it found them."""

import signal
from collections.abc import Callable
from contextlib import suppress
from pathlib import Path

import conftest
import pytest
from test_hook_work import case_repository, command_line, hooks_repository
from test_project_compare import cli_args

import hook_work
import project_compare
import release_canary

STOPS = (signal.SIGTERM, signal.SIGHUP, signal.SIGALRM)
STARTED = {number: signal.getsignal(number) for number in STOPS}


def marker_handler(_number: int, _frame: object) -> None:
    raise AssertionError("marker handler called")


def handlers_after(
    run: Callable[[], object], raises: type[Exception] | None = None
) -> dict[int, object]:
    """The handlers once `run` has ended, after the test's own handlers are put back."""
    earlier = {number: signal.signal(number, marker_handler) for number in STOPS}
    try:
        with suppress(*([raises] if raises else [])):
            run()
        return {number: signal.getsignal(number) for number in STOPS}
    finally:
        for number, handler in earlier.items():
            signal.signal(number, handler)


def test_project_compare_main_puts_the_signal_handlers_back(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    argv = cli_args("a", "b", tmp_path / "projects.tsv", tmp_path / "out")
    after_a_refusal = handlers_after(lambda: project_compare.main(argv, timeout=0))
    assert after_a_refusal == dict.fromkeys(STOPS, marker_handler)

    def broken(_repo: Path) -> object:
        raise RuntimeError("the checkout list failed")

    monkeypatch.setattr(project_compare, "checkout_roots", broken)
    after_a_crash = handlers_after(lambda: project_compare.main(argv), RuntimeError)
    assert after_a_crash == dict.fromkeys(STOPS, marker_handler)


def test_hook_work_main_puts_the_signal_handlers_back(tmp_path: Path) -> None:
    source, _base, head = hooks_repository(tmp_path)
    argv = command_line(source, case_repository(tmp_path), "no-such-revision", head)
    assert handlers_after(lambda: hook_work.main(argv)) == dict.fromkeys(
        STOPS, marker_handler
    )


def test_the_lookup_time_limit_puts_the_alarm_handler_back() -> None:
    def lookups() -> None:
        with release_canary.time_limit(60):
            pass

    assert handlers_after(lookups) == dict.fromkeys(STOPS, marker_handler)


def test_the_lookup_time_limit_keeps_the_deadline_of_the_run() -> None:
    earlier = signal.signal(signal.SIGALRM, marker_handler)
    runner = signal.setitimer(signal.ITIMER_REAL, 600)
    try:
        with release_canary.time_limit(60):
            pass
        left, _ = signal.getitimer(signal.ITIMER_REAL)
    finally:
        signal.setitimer(signal.ITIMER_REAL, *runner)
        signal.signal(signal.SIGALRM, earlier)
    assert 500 < left <= 600


@pytest.mark.parametrize("raised", [False, True])
def test_a_test_ends_with_the_handlers_it_started_with(raised: bool) -> None:
    ends = conftest.pytest_runtest_protocol()
    next(ends)
    for number in STOPS:
        signal.signal(number, marker_handler)
    with pytest.raises(RuntimeError if raised else StopIteration):
        ends.throw(RuntimeError("the test failed")) if raised else ends.send(None)
    assert {number: signal.getsignal(number) for number in STOPS} == STARTED
