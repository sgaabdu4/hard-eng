"""The repair rules of `reuse`: closed name forms, local checks first, the whole record, two output lines, and which run tested which tree (#1617)."""

import itertools
import sys
from collections.abc import Callable
from pathlib import Path

import gate_runner
import pytest
import shipping
from reuse_evidence import _name_refusal
from test_reuse_evidence import (
    COVERED,
    EARLIER,
    JOB,
    JOBS,
    NOT_COVERED,
    STEPS,
    WORKFLOW,
    Asked,
    _called,
    _covered_push_run,
    _host,
    _job,
    _ran,
    _release,
    _reuse,
    _run,
)
from test_shipping import _merged_push, _native

PLAIN = {"runs-on": "ubuntu-latest"}
SHARED = "./.github/workflows/shared.yml"
NAMES: dict[str, tuple[dict[str, object], str]] = {
    "asking-name-not-a-string": (
        {JOB: PLAIN | {"name": 5}},
        f"Reason: job {JOB} has a name that is not a plain string.",
    ),
    "asking-name-with-an-expression": (
        {JOB: PLAIN | {"name": "${{ 'db-tests' }}"}},
        f"Reason: job {JOB} has a name with an expression.",
    ),
    "asking-name-differs": (
        {JOB: PLAIN | {"name": "Database tests"}},
        f"Reason: job {JOB} has the display name Database tests.",
    ),
    "asking-job-with-a-matrix": (
        {JOB: PLAIN | {"strategy": {"matrix": {"shard": [1, 2]}}}},
        f"Reason: job {JOB} is expanded by a matrix.",
    ),
    "other-name-with-an-expression": (
        {JOB: PLAIN, "build": PLAIN | {"name": "${{ matrix.target }}"}},
        "Reason: job build has a name with an expression.",
    ),
    "other-name-not-a-string": (
        {JOB: PLAIN, "build": PLAIN | {"name": ["db", "tests"]}},
        "Reason: job build has a name that is not a plain string.",
    ),
    "other-name-equal": (
        {JOB: PLAIN, "build": PLAIN | {"name": JOB}},
        f"Reason: job build also has the display name {JOB}.",
    ),
    "no-job-of-the-key": (
        {"lint": PLAIN},
        f"Reason: {WORKFLOW} has no job {JOB}.",
    ),
    "asking-job-calls-a-reusable-workflow": (
        {JOB: {"uses": SHARED}},
        f"Reason: job {JOB} calls a reusable workflow.",
    ),
    "other-name-with-a-part-that-can-give-the-job": (
        {JOB: PLAIN, "build": PLAIN | {"name": "db-${{ matrix.part }}"}},
        "Reason: job build has a name with an expression.",
    ),
    "other-name-with-an-empty-first-and-last-part": (
        {JOB: PLAIN, "build": PLAIN | {"name": "${{ matrix.a }}-${{ matrix.b }}"}},
        "Reason: job build has a name with an expression.",
    ),
    "other-name-with-a-middle-part-the-job-holds": (
        {JOB: PLAIN, "build": PLAIN | {"name": "d${{ matrix.a }}-t${{ matrix.b }}s"}},
        "Reason: job build has a name with an expression.",
    ),
    "other-name-with-a-quote-in-an-expression": (
        {
            JOB: PLAIN,
            "build": PLAIN | {"name": "db${{ format('}}x y{0}', matrix.a) }}"},
        },
        "Reason: job build has a name with an expression.",
    ),
    "other-name-with-an-unclosed-expression": (
        {JOB: PLAIN, "build": PLAIN | {"name": "db${{ matrix.a"}},
        "Reason: job build has a name with an expression.",
    ),
    "other-name-equal-after-a-trim": (
        {JOB: PLAIN, "build": PLAIN | {"name": f" {JOB}\n"}},
        f"Reason: job build also has the display name {JOB}.",
    ),
    "matrix-job-with-the-plain-name": (
        {
            JOB: PLAIN,
            "build": PLAIN | {"name": JOB, "strategy": {"matrix": {"shard": [1, 2]}}},
        },
        f"Reason: job build also has the display name {JOB}.",
    ),
    "caller-with-the-plain-name": (
        {JOB: PLAIN, "shared": {"name": JOB, "uses": SHARED}},
        f"Reason: job shared also has the display name {JOB}.",
    ),
    "caller-with-an-expression-name-that-can-give-the-job": (
        {JOB: PLAIN, "shared": {"name": "${{ inputs.kind }}-te", "uses": SHARED}},
        "Reason: job shared has a name with an expression.",
    ),
}
CANNOT: dict[str, dict[str, object]] = {
    "other-name-whose-parts-the-job-cannot-hold": {
        "build": PLAIN | {"name": "unit ${{ matrix.shard }}"}
    },
    "other-name-whose-last-part-the-job-does-not-end-with": {
        "build": PLAIN | {"name": "${{ matrix.part }}-te"}
    },
    "other-name-with-a-middle-part-the-job-does-not-hold": {
        "build": PLAIN | {"name": "${{ matrix.a }}x${{ matrix.b }}"}
    },
    "matrix-job-with-no-name": {
        "build": PLAIN | {"strategy": {"matrix": {"shard": [1, 2]}}}
    },
    "matrix-job-with-another-plain-name": {
        "build": PLAIN | {"name": "unit", "strategy": {"matrix": {"shard": [1, 2]}}}
    },
    "caller-with-no-name": {"shared": {"uses": SHARED}},
    "caller-with-another-plain-name": {
        "shared": {"name": "Shared checks", "uses": SHARED}
    },
    "caller-with-an-expression-name-the-job-cannot-hold": {
        "shared": {"name": "${{ inputs.kind }}-x", "uses": SHARED}
    },
    "plain-name-with-a-space-inside": {"build": PLAIN | {"name": "db -tests"}},
}


@pytest.mark.parametrize("case", NAMES)
def test_a_job_name_outside_the_closed_forms_is_refused_with_no_call(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    jobs, reason = NAMES[case]
    asked = _release(tmp_path, monkeypatch)
    asked.workflow(jobs)
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == ["reused=false", reason]
    assert code == 0
    assert asked.calls == []
    asked.workflow(JOBS | {JOB: PLAIN | {"name": JOB}})
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines[0] == "reused=true"


@pytest.mark.parametrize("case", CANNOT)
def test_a_name_that_cannot_give_the_job_is_not_refused(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    asked = _release(tmp_path, monkeypatch)
    asked.workflow(JOBS | CANNOT[case])
    _called(asked, {"shared.yml": {"build": PLAIN}})
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines[:1] == ["reused=true"], lines


INNER = "./.github/workflows/inner.yml"
DEEP = "./.github/workflows/deep.yml"
NESTED: dict[str, tuple[dict[str, object], str | None]] = {
    f"{depth}-{holds}": (
        {"shared.yml": {JOB if holds == "key" else "unit": PLAIN}}
        if depth == "one-level"
        else {
            "shared.yml": {"inner": {"uses": INNER}},
            "inner.yml": {JOB if holds == "key" else "unit": PLAIN},
        },
        None
        if holds == "no-key"
        else f"Reason: job shared calls {SHARED if depth == 'one-level' else INNER}, which has a job {JOB}.",
    )
    for depth in ("one-level", "two-levels")
    for holds in ("key", "no-key")
}
CALLS: dict[str, tuple[str, dict[str, object], str | None]] = {
    **{case: (SHARED, files, reason) for case, (files, reason) in NESTED.items()},
    "past-two-levels": (
        SHARED,
        {
            "shared.yml": {"inner": {"uses": INNER}},
            "inner.yml": {"deep": {"uses": DEEP}},
            "deep.yml": {"unit": PLAIN},
        },
        "Reason: job shared calls workflows more than 2 levels deep.",
    ),
    "another-repository": (
        "acme/other/.github/workflows/ci.yml@main",
        {},
        "Reason: job shared calls acme/other/.github/workflows/ci.yml@main, which is not a local file of this checkout.",
    ),
    "uses-with-an-expression": (
        "./.github/workflows/${{ inputs.file }}",
        {},
        "Reason: job shared calls ./.github/workflows/${{ inputs.file }}, which is not a local file of this checkout.",
    ),
    "missing-file": (
        "./.github/workflows/gone.yml",
        {},
        "Reason: job shared calls ./.github/workflows/gone.yml, which is missing.",
    ),
    "a-job-key-that-is-not-a-string": (
        SHARED,
        {"shared.yml": "jobs:\n  no:\n    runs-on: ubuntu-latest\n"},
        f"Reason: job shared calls {SHARED}, which has a job key that is not a plain string.",
    ),
    "not-valid-yaml": (
        SHARED,
        {"shared.yml": "jobs: ["},
        f"Reason: job shared calls {SHARED}, which is not valid YAML.",
    ),
}


@pytest.mark.parametrize("case", CALLS)
def test_an_asking_job_that_a_called_workflow_can_also_run_is_refused(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    uses, files, reason = CALLS[case]
    asked = _release(tmp_path, monkeypatch)
    asked.workflow(JOBS | {"shared": {"uses": uses}})
    _called(asked, files)
    _code, lines = _reuse(monkeypatch, capsys, asked)
    if reason is None:
        assert lines[:1] == ["reused=true"], lines
    else:
        assert (lines, asked.calls) == (["reused=false", reason], [])


@pytest.mark.parametrize("inner", ["test", "unit"])
def test_an_inner_job_cannot_take_the_top_level_record(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    inner: str,
) -> None:
    asked = _release(tmp_path, monkeypatch)
    monkeypatch.setenv("GITHUB_JOB", "test")
    asked.workflow({"test": PLAIN, "integration": {"uses": SHARED}})
    _called(asked, {"shared.yml": {inner: PLAIN}})
    skipped = [{**STEPS[0], "conclusion": "skipped"}, *STEPS[1:]]
    asked.jobs(_job(name="test"), _job(name=f"integration / {inner}", steps=skipped))
    _code, lines = _reuse(monkeypatch, capsys, asked, "test")
    if inner == "test":
        assert lines == [
            "reused=false",
            f"Reason: job integration calls {SHARED}, which has a job test.",
        ]
        assert asked.calls == []
    else:
        assert lines[0] == "reused=true"
        assert len(asked.calls) == 2


CI_JOBS = JOBS | {"shared": {"uses": SHARED}}
FILES: dict[str, object] = {
    "ci.yml": CI_JOBS,
    "shared.yml": {"build": PLAIN, "inner": {"uses": INNER}},
    "inner.yml": {"unit": PLAIN},
}
OTHER = {"extra": PLAIN}
MISSING = f"the run's workflow commit {{sha}} or its tree is not in this clone, so {WORKFLOW} cannot be compared with it; fetch that commit, then run reuse again."
UNSET = f"GITHUB_WORKFLOW_SHA is not a commit id, so {WORKFLOW} cannot be compared with the run's workflow commit; set it to the commit id of the run's workflow file."
DIFFERS = "differs from the run's workflow commit {sha}; check out that commit with no local changes, or fetch it."
RAN: dict[
    str, tuple[dict[str, object], dict[str, object], dict[str, object], str, str | None]
] = {
    "equal-to-the-run": (FILES, {}, {}, "commit", None),
    "asking-file-differs": (
        FILES,
        {"ci.yml": CI_JOBS | OTHER},
        {},
        "commit",
        f"{WORKFLOW} {DIFFERS}",
    ),
    "called-file-differs-at-depth-1": (
        FILES,
        {"shared.yml": {"build": PLAIN, "inner": {"uses": INNER}} | OTHER},
        {},
        "commit",
        f".github/workflows/shared.yml {DIFFERS}",
    ),
    "called-file-differs-at-depth-2": (
        FILES,
        {"inner.yml": {"unit": PLAIN} | OTHER},
        {},
        "commit",
        f".github/workflows/inner.yml {DIFFERS}",
    ),
    "called-file-renamed-in-the-run": (
        FILES,
        {"inner.yml": None, "other.yml": {"unit": PLAIN}},
        {},
        "commit",
        ".github/workflows/inner.yml is not in the run's workflow commit {sha}; check out that commit, or fetch it.",
    ),
    "a-file-with-local-changes": (
        FILES,
        {},
        {"ci.yml": CI_JOBS | OTHER},
        "commit",
        f"{WORKFLOW} {DIFFERS}",
    ),
    "commit-not-in-the-clone": (
        FILES,
        {},
        {},
        "1" * 40,
        MISSING,
    ),
    "variable-not-set": (
        FILES,
        {},
        {},
        "",
        UNSET,
    ),
    "reviewer-run-renamed-the-inner-job": (
        {
            "ci.yml": {"test": PLAIN, "integration": {"uses": SHARED}},
            "shared.yml": {"unit": PLAIN},
        },
        {"shared.yml": {"test": PLAIN}},
        {},
        "commit",
        f".github/workflows/shared.yml {DIFFERS}",
    ),
}


def _write(asked: Asked, files: dict[str, object]) -> None:
    for name, jobs in files.items():
        if jobs is None:
            (asked.root / ".github/workflows" / name).unlink(missing_ok=True)
        elif name == "ci.yml" and isinstance(jobs, dict):
            asked.workflow(jobs)
        else:
            _called(asked, {name: jobs})


@pytest.mark.parametrize("case", RAN)
def test_each_file_the_rule_read_must_be_the_one_the_run_used(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    files, in_the_run, local, revision, reason = RAN[case]
    job = "test" if case.startswith("reviewer") else JOB
    asked = _release(tmp_path, monkeypatch)
    monkeypatch.setenv("GITHUB_JOB", job)
    asked.jobs(_job(name=job))
    _write(asked, files | in_the_run)
    sha = _ran(asked.root) if revision == "commit" else revision
    _write(asked, files | {name: None for name in in_the_run if name not in files})
    _write(asked, local)
    if sha:
        monkeypatch.setenv("GITHUB_WORKFLOW_SHA", sha)
    else:
        monkeypatch.delenv("GITHUB_WORKFLOW_SHA", raising=False)
    _code, lines = _reuse(monkeypatch, capsys, asked, job, ran=False)
    if reason is None:
        assert lines[0] == "reused=true", lines
    else:
        assert (lines, asked.calls) == (
            ["reused=false", f"Reason: {reason.replace('{sha}', sha)}"],
            [],
        )


def _partial_clone(asked: Asked, tmp_path: Path) -> Path:
    _native(asked.root, "config", "uploadpack.allowFilter", "true")
    clone = tmp_path / "clone"
    _native(
        tmp_path,
        "clone",
        "-q",
        "--filter=blob:none",
        asked.root.as_uri(),
        str(clone),
    )
    assert _native(clone, "config", "remote.origin.promisor") == "true"
    (clone / WORKFLOW).parent.mkdir(parents=True, exist_ok=True)
    (clone / WORKFLOW).write_bytes((asked.root / WORKFLOW).read_bytes())
    starts = tmp_path / "fetch-starts"
    pack = tmp_path / "upload-pack"
    pack.write_text(f"#!/bin/sh\necho start >> '{starts}'\nexit 1\n")
    pack.chmod(0o755)
    _native(clone, "config", "remote.origin.url", (tmp_path / "gone.git").as_uri())
    _native(clone, "config", "remote.origin.uploadpack", str(pack))
    asked.root = clone
    return starts


@pytest.mark.parametrize("lacks", ["commit", "tree"])
def test_the_lookup_of_the_run_commit_starts_no_fetch(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    lacks: str,
) -> None:
    asked = _release(tmp_path, monkeypatch)
    starts = _partial_clone(asked, tmp_path)
    sha = "1" * 40
    if lacks == "tree":
        body = tmp_path / "commit"
        body.write_text(
            f"tree {'2' * 40}\nauthor A <a@example.invalid> 0 +0000\n"
            "committer A <a@example.invalid> 0 +0000\n\nThe run\n"
        )
        sha = _native(
            asked.root, "hash-object", "-t", "commit", "--literally", "-w", str(body)
        )
    monkeypatch.setenv("GITHUB_WORKFLOW_SHA", sha)
    _code, lines = _reuse(monkeypatch, capsys, asked, JOB, ran=False)
    fetches = starts.read_text().count("start") if starts.exists() else 0
    assert (fetches, lines, asked.calls) == (
        0,
        ["reused=false", f"Reason: {MISSING.replace('{sha}', sha)}"],
        [],
    )


ASKED = ("a-b", "ba_")
FIRSTS = ("", "a", "a-", " a", "a ", "b", "x")
MIDDLES = ("", "-", "b", " ", "x")
LASTS = ("", "b", "-b", "b ", " b", "a", "_")


def _fills(asked: str) -> list[str]:
    return sorted(
        {
            asked[start:end]
            for start in range(len(asked) + 1)
            for end in range(start, len(asked) + 1)
        }
    )


def _collision(
    parts: tuple[str, ...], asked: str, caller: bool
) -> tuple[str, ...] | None:
    # Dropping spaces from a fill keeps a trimmed match, and a fill with no space is a piece of the name.
    for fill in itertools.product(_fills(asked), repeat=len(parts) - 1 + caller):
        text = "".join(
            itertools.chain.from_iterable(
                itertools.zip_longest(parts, fill, fillvalue="")
            )
        )
        if text.strip() == asked:
            return fill
    return None


def test_the_name_rule_refuses_exactly_the_names_that_can_give_the_job() -> None:
    shapes = [
        *[(first, last) for first in FIRSTS for last in LASTS],
        *[
            (first, middle, last)
            for first in FIRSTS
            for middle in MIDDLES
            for last in LASTS
        ],
    ]
    rows = [
        (asked, parts, caller)
        for asked in ASKED
        for parts in shapes
        for caller in (False, True)
    ]
    wrong = []
    for asked, parts, caller in rows:
        gaps = ("${{ matrix.x }}", "${{ matrix.y }}")[: len(parts) - 1]
        name = "".join(
            itertools.chain.from_iterable(
                itertools.zip_longest(parts, gaps, fillvalue="")
            )
        )
        other = {"name": name} | ({"uses": SHARED} if caller else {})
        refusal = _name_refusal({asked: {}, "build": other}, asked)
        fill = _collision(parts, asked, caller)
        expected = None if fill is None else "job build has a name with an expression."
        if refusal != expected:
            wrong.append((other["name"], caller, asked, fill, refusal))
    assert (len(rows), wrong) == (1176, [])


def _push(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Asked:
    push = _merged_push(tmp_path, monkeypatch)
    return _host(monkeypatch, push.root, push.base, push.head, push.responses)


def _env(name: str, value: str | None) -> Callable[[Asked, pytest.MonkeyPatch], None]:
    def change(_asked: Asked, monkeypatch: pytest.MonkeyPatch) -> None:
        if value is None:
            monkeypatch.delenv(name)
        else:
            monkeypatch.setenv(name, value)

    return change


def _bad_yaml(asked: Asked, _monkeypatch: pytest.MonkeyPatch) -> None:
    (asked.root / WORKFLOW).write_text("jobs: [")


def _no_yaml(_asked: Asked, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setitem(sys.modules, "yaml", None)


def _uncommitted(asked: Asked, _monkeypatch: pytest.MonkeyPatch) -> None:
    (asked.root / "source.txt").write_text("not committed\n")


LOCAL: dict[str, tuple[Callable[[Asked, pytest.MonkeyPatch], None], str]] = {
    "another-job": (
        _env("GITHUB_JOB", "lint"),
        f"Reason: --job {JOB} names another job; GITHUB_JOB is lint.",
    ),
    "no-job": (
        _env("GITHUB_JOB", None),
        f"Reason: --job {JOB} names another job; GITHUB_JOB is not set.",
    ),
    "no-workflow-ref": (
        _env("GITHUB_WORKFLOW_REF", None),
        "Reason: GITHUB_WORKFLOW_REF names no workflow file.",
    ),
    "bad-yaml": (
        _bad_yaml,
        f"Reason: the workflow file cannot be read: {WORKFLOW} is not valid YAML.",
    ),
    "no-yaml-module": (
        _no_yaml,
        (
            "Reason: the workflow file cannot be read: "
            "import of yaml halted; None in sys.modules."
        ),
    ),
    "no-run-id": (
        _env("GITHUB_RUN_ID", None),
        "Reason: GITHUB_RUN_ID is not a run id.",
    ),
    "bad-run-id": (
        _env("GITHUB_RUN_ID", "12a"),
        "Reason: GITHUB_RUN_ID is not a run id.",
    ),
    "no-repository": (
        _env("GITHUB_REPOSITORY", None),
        "Reason: GITHUB_REPOSITORY is not an owner/name repository.",
    ),
    "bad-repository": (
        _env("GITHUB_REPOSITORY", "acme"),
        "Reason: GITHUB_REPOSITORY is not an owner/name repository.",
    ),
    "uncommitted-changes": (
        _uncommitted,
        "Reason: no covering commit: the checkout has uncommitted changes.",
    ),
    "another-event": (_env("GITHUB_EVENT_NAME", "workflow_dispatch"), NOT_COVERED),
}


@pytest.mark.parametrize("start", [_release, _push], ids=["release", "push"])
@pytest.mark.parametrize("case", LOCAL)
def test_each_local_refusal_comes_before_any_host_call(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
    start: Callable[[Path, pytest.MonkeyPatch], Asked],
) -> None:
    change, reason = LOCAL[case]
    asked = start(tmp_path, monkeypatch)
    change(asked, monkeypatch)
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == ["reused=false", reason]
    assert code == 0
    assert asked.calls == []


def test_the_command_takes_only_the_job(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    asked = _push(tmp_path, monkeypatch)
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines[0] == "reused=true"
    assert code == 0
    asked.calls.clear()
    argv = ["hard-eng.py", "reuse", "--job", JOB, "--base", asked.base]
    monkeypatch.setattr(sys, "argv", argv)
    with pytest.raises(SystemExit) as stop:
        gate_runner.main()
    assert stop.value.code == 2
    assert "unrecognized arguments: --base" in capsys.readouterr().err
    assert asked.calls == []


OLD = "2026-01-02T03:04:05Z"
FAILED = [STEPS[0] | {"conclusion": "skipped"}, STEPS[1] | {"conclusion": "failure"}]


def _expired_middle(asked: Asked) -> None:
    asked.runs()
    _covered_push_run(
        asked, asked.head, _native(asked.root, "rev-parse", "HEAD^{tree}")
    )
    asked.jobs(
        _job(run_id=EARLIER + 1, steps=COVERED, completed_at=OLD), run=EARLIER + 1
    )


WHOLE: dict[str, tuple[Callable[[Asked], None], str, int]] = {
    "a-skipped-and-a-failed-step": (
        lambda asked: asked.jobs(_job(steps=FAILED)),
        (
            f"Reason: job {JOB} in run {EARLIER} attempt 1 has the step "
            f"{STEPS[1]['name']} that ended failure."
        ),
        2,
    ),
    "a-skipped-step-and-an-old-record": (
        lambda asked: asked.jobs(_job(steps=COVERED, completed_at=OLD)),
        (
            f"Reason: job {JOB} in run {EARLIER} attempt 1 ended at {OLD}, "
            "more than 7 days ago."
        ),
        2,
    ),
    "an-expired-middle-record-with-evidence-behind": (
        _expired_middle,
        (
            f"Reason: job {JOB} in run {EARLIER + 1} attempt 1 ended at {OLD}, "
            "more than 7 days ago."
        ),
        2,
    ),
}


@pytest.mark.parametrize("case", WHOLE)
def test_a_record_is_judged_whole_before_any_walk(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    change, reason, calls = WHOLE[case]
    asked = _release(tmp_path, monkeypatch)
    change(asked)
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == ["reused=false", reason]
    assert code == 0
    assert len(asked.calls) == calls


BREAKS = {"carriage-return": "\r", "next-line": "\x85", "line-separator": "\u2028"}


@pytest.mark.parametrize("mark", BREAKS.values(), ids=BREAKS)
def test_the_output_is_two_lines_always(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    mark: str,
) -> None:
    asked = _release(tmp_path, monkeypatch)
    output = tmp_path / "output.txt"
    monkeypatch.setenv("GITHUB_OUTPUT", str(output))
    _code, lines = _reuse(monkeypatch, capsys, asked, job=f"db{mark}tests")
    assert (
        lines[1] == "Reason: --job db tests names another job; GITHUB_JOB is db-tests."
    )
    (asked.root / WORKFLOW).write_text(
        f"jobs:\n  {JOB}:\n    name: |\n      {JOB}\n    runs-on: ubuntu-latest\n"
    )
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines[1] == f"Reason: job {JOB} has the display name {JOB} ."
    asked.workflow(JOBS)

    def broken(_root: Path, *_args: str) -> str:
        asked.calls.append("broken")
        raise shipping.ShippingError("gh query failed:\nsecond line")

    monkeypatch.setattr(shipping, "gh", broken)
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines[1] == "Reason: the lookup failed: gh query failed: second line."
    assert output.read_text() == "reused=false\n" * 3


@pytest.mark.parametrize("value", [True, 0, "800"], ids=["a-bool", "zero", "a-string"])
def test_a_run_with_a_bad_id_gives_the_shared_reason(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    value: object,
) -> None:
    asked = _release(tmp_path, monkeypatch)
    asked.runs(_run(asked.head, id=value))
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == [
        "reused=false",
        "Reason: the lookup failed: required check has no valid run identity.",
    ]
    assert len(asked.calls) == 1


NOT_CONTAINED = {"commit": {"tree": {"sha": "a" * 40}}}


def _release_merge_push(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Asked:
    """A push whose merged head has the checkout's tree but not the previous base, as after a merge-commit release."""
    asked = _push(tmp_path, monkeypatch)
    asked.responses[f"compare/{asked.base}...{asked.head}"] = {
        "status": "diverged",
        "base_commit": NOT_CONTAINED,
        "merge_base_commit": {"commit": {"tree": {"sha": "b" * 40}}},
    }
    return asked


def _only_a_request_run(asked: Asked) -> None:
    asked.runs(_run(asked.head, event="pull_request"))


def _another_tree(asked: Asked) -> None:
    asked.responses[f"git/commits/{asked.head}"] = {"tree": {"sha": "f" * 40}}


def _a_covered_push_run(asked: Asked) -> None:
    asked.runs()
    _covered_push_run(
        asked, asked.head, _native(asked.root, "rev-parse", "HEAD^{tree}")
    )


REQUEST_RUN = "is a request run, which tested a merge and does not count on a base push"
TESTED: dict[str, tuple[Callable[[Asked], None], str, str, int]] = {
    "a-push-run-on-the-head": (
        lambda asked: None,
        "reused=true",
        (
            f"Reason: job {JOB} in run {EARLIER} attempt 1 did its work on {{head}}, "
            "which has this tree."
        ),
        4,
    ),
    "only-a-request-run": (
        _only_a_request_run,
        "reused=false",
        f"Reason: no earlier run on {{head}} counts: run {EARLIER} {REQUEST_RUN}.",
        3,
    ),
    "another-tree": (
        _another_tree,
        "reused=false",
        "Reason: no covering commit: the covering PR tested a different tree.",
        2,
    ),
    "a-covered-push-run-walks-back": (
        _a_covered_push_run,
        "reused=true",
        (
            f"Reason: job {JOB} in run {EARLIER} attempt 1 did its work on {'c' * 40}, "
            "which has this tree, 1 step back."
        ),
        8,
    ),
}


@pytest.mark.parametrize("case", TESTED)
def test_a_push_run_tested_the_head_tree_and_a_request_run_a_merge(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    _judge(
        monkeypatch, capsys, _release_merge_push(tmp_path, monkeypatch), TESTED[case]
    )


def _judge(
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    asked: Asked,
    row: tuple[Callable[[Asked], None], str, str, int],
) -> None:
    change, reused, reason, calls = row
    change(asked)
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == [reused, reason.replace("{head}", asked.head)]
    assert code == 0
    assert len(asked.calls) == calls


BRANCH = "feature/shipping"
DID_ITS_WORK = (
    f"Reason: job {JOB} in run {EARLIER} attempt 1 did its work on {{head}}, "
    "which has this tree."
)


def _tied(asked: Asked, *others: tuple[int, str]) -> None:
    """The host facts that tied a request run to merged request 7 under ruling G: its head branch, the list of requests from that branch, and no base change."""
    pulls = asked.responses[f"commits/{_native(asked.root, 'rev-parse', 'HEAD')}/pulls"]
    assert isinstance(pulls, list)
    pulls[0]["number"] = 7
    pulls[0]["head"] = {
        "sha": asked.head,
        "ref": BRANCH,
        "repo": {"full_name": "acme/widget"},
    }
    asked.responses[f"pulls?state=all&head=acme:{BRANCH}&per_page=100"] = [
        {"number": number, "head": {"sha": sha, "ref": BRANCH}}
        for number, sha in [(7, asked.head), *others]
    ]
    asked.responses["issues/7/events?per_page=100"] = [
        {"event": "merged"},
        {"event": "closed"},
    ]


def _request(asked: Asked, **changes: object) -> dict[str, object]:
    return _run(asked.head, event="pull_request", head_branch=BRANCH) | changes


def _only_a_passing_request_run(asked: Asked) -> None:
    _tied(asked)
    asked.runs(_request(asked))


def _two_requests_from_one_branch(asked: Asked) -> None:
    """Request 9 from the same branch passed on another base at this head, then its head moved on."""
    _tied(asked, (9, "e" * 40))
    asked.runs(_request(asked), _request(asked, id=EARLIER + 3))
    asked.jobs(_job(run_id=EARLIER + 3), run=EARLIER + 3)


def _newer_failed_request_run(asked: Asked) -> None:
    _tied(asked)
    asked.runs(_request(asked, id=EARLIER + 3, conclusion="failure"), _run(asked.head))


def _mixed_case_repository(asked: Asked) -> None:
    upper = {"full_name": "Acme/Widget"}
    asked.runs(_run(asked.head, repository=upper, head_repository=upper))


NEVER: dict[str, tuple[Callable[[Asked], None], str, str, int]] = {
    "only-a-passing-request-run": (
        _only_a_passing_request_run,
        "reused=false",
        f"Reason: no earlier run on {{head}} counts: run {EARLIER} {REQUEST_RUN}.",
        3,
    ),
    "two-requests-from-one-branch": (
        _two_requests_from_one_branch,
        "reused=false",
        (
            f"Reason: no earlier run on {{head}} counts: run {EARLIER} {REQUEST_RUN}; "
            f"run {EARLIER + 3} {REQUEST_RUN}."
        ),
        3,
    ),
    "a-newer-failed-request-run-over-an-older-push-run": (
        _newer_failed_request_run,
        "reused=true",
        DID_ITS_WORK,
        4,
    ),
    "a-push-run-with-a-mixed-case-repository": (
        _mixed_case_repository,
        "reused=true",
        DID_ITS_WORK,
        4,
    ),
}


@pytest.mark.parametrize("case", NEVER)
def test_a_request_run_never_counts_on_a_base_push(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    _judge(monkeypatch, capsys, _push(tmp_path, monkeypatch), NEVER[case])
