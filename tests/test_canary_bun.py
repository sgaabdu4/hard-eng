"""The public Canary runs common Bun test patterns with the pinned Bun, so a Bun move that changes them fails first."""

from pathlib import Path

import yaml

import canary_bun
import release_canary

WORKFLOW = Path(__file__).resolve().parents[1] / ".github/workflows/canary.yml"
RUN = "python3 -I tests/canary_bun.py"


def fake_bun(folder: Path, version: str, test: str) -> str:
    """A `bun` that reports `version` and whose test run is the shell text `test`."""
    bun = folder / "bun"
    bun.write_text(
        f'#!/bin/sh\nif [ "$1" = --version ]; then echo {version}; exit 0; fi\n{test}\n'
    )
    bun.chmod(0o755)
    return str(bun)


def test_the_canary_job_runs_the_fixture_after_it_installs_bun() -> None:
    steps = yaml.safe_load(WORKFLOW.read_text())["jobs"]["new-project"]["steps"]
    uses = [step.get("uses", "").partition("@")[0] for step in steps]
    [at] = [number for number, step in enumerate(steps) if step.get("run") == RUN]
    assert at > uses.index("oven-sh/setup-bun")
    folders = [release_canary.folder(" ".join(t)) for t in release_canary.CI_TARGETS]
    assert steps[at]["if"] == "matrix.target == 'scaffold-vite'"
    assert "scaffold-vite" in folders


def test_the_runner_runs_the_fixture_in_ci_mode(tmp_path: Path) -> None:
    bun = fake_bun(tmp_path, "9.9.9", 'echo "$1 $CI $PWD" > "$0.seen"')

    code, text = canary_bun.check(bun, canary_bun.FIXTURE, "9.9.9")

    assert (code, text) == (
        0,
        (
            "PASS Bun patterns: Bun 9.9.9 runs the hoisted module mock, "
            "fake timers and snapshot"
        ),
    )
    seen = (tmp_path / "bun.seen").read_text().split()
    assert seen == ["test", "true", str(canary_bun.FIXTURE)]


def test_a_failing_pattern_ends_the_run_with_one_line_that_names_it(
    tmp_path: Path,
) -> None:
    bun = fake_bun(
        tmp_path,
        "9.9.9",
        "echo 'error: expect' >&2; echo '(fail) a snapshot matches [2.75ms]' >&2; exit 1",
    )

    code, text = canary_bun.check(bun, tmp_path, "9.9.9")

    assert code == 1
    assert "error: expect" in text
    assert text.splitlines()[-1] == (
        "FAIL Bun patterns: with Bun 9.9.9: a snapshot matches"
    )


def test_a_run_that_stops_before_any_test_names_the_exit(tmp_path: Path) -> None:
    bun = fake_bun(tmp_path, "9.9.9", "exit 3")

    code, text = canary_bun.check(bun, tmp_path, "9.9.9")

    assert code == 1
    assert text.splitlines()[-1] == (
        "FAIL Bun patterns: with Bun 9.9.9: bun test exited 3"
    )


def test_another_bun_than_the_pin_fails_before_any_test(tmp_path: Path) -> None:
    bun = fake_bun(tmp_path, "1.0.0", 'touch "$0.ran"')

    code, text = canary_bun.check(bun, tmp_path, "9.9.9")

    assert (code, text) == (
        1,
        "FAIL Bun patterns: Bun 1.0.0 is on PATH, the pin is 9.9.9",
    )
    assert not (tmp_path / "bun.ran").exists()


def test_a_missing_bun_ends_the_run_with_one_line(tmp_path: Path) -> None:
    assert canary_bun.check(str(tmp_path / "bun"), tmp_path, "9.9.9") == (
        1,
        "FAIL Bun patterns: Bun 9.9.9 did not start: No such file or directory",
    )
