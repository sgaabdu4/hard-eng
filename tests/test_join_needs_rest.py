"""A sharded workflow is accepted only when its join cannot end green without a successful rest job."""

import contextlib
import io
import json
from itertools import product
from pathlib import Path
from typing import NamedTuple, cast

import ci_jobs
import pytest
import shards
from ci_setup import adapt_ci
from comments import security_switch_offs
from conftest import SOURCE, WORKFLOW_TEMPLATE, git
from gate_config import GateConfig
from gitlab_ci import configure_gitlab_ci
from join_forms import (
    CHECK,
    GATES,
    GITHUB,
    GITHUB_CELLS,
    GITHUB_WAIT,
    GITLAB,
    GITLAB_CELLS,
    GITLAB_CONDITION,
    GITLAB_WAIT,
    SAFE_GITHUB,
    SAFE_GITLAB,
    Cell,
    gates,
    github_text,
    gitlab_text,
    step,
)
from shipping import ShippingError
from whole_project import switch_offs

ACCEPTED, REFUSED = "accepted", "refused"
ANY: frozenset[str] = frozenset()


class Row(NamedTuple):
    wait: frozenset[str]
    condition: frozenset[str]
    guard: frozenset[str]
    rest: frozenset[str]
    result: str


def one_of(*names: str) -> frozenset[str]:
    return frozenset(names)


FAILS_THE_JOIN = one_of("generated-block", "one-line", "shell-test")
WHOLE_REST = one_of("covers", "paired")
GITHUB_TABLE = [
    Row(one_of("direct"), one_of("any-result"), FAILS_THE_JOIN, WHOLE_REST, ACCEPTED),
    Row(ANY, ANY, ANY, ANY, REFUSED),
]
NAMED = one_of("direct", "mapping", "optional")
ONLY_ON_SUCCESS = one_of("none", "on-success", "rule-on-success")
AFTER_A_FAILURE = one_of("always", "rule-always")
GITLAB_TABLE = [
    Row(NAMED, ONLY_ON_SUCCESS, ANY, WHOLE_REST, ACCEPTED),
    Row(ANY, ANY, ANY, ANY, REFUSED),
]


def result_of(table: list[Row], cell: Cell) -> str:
    return next(
        row.result
        for row in table
        if all(
            not allowed or fact in allowed
            for allowed, fact in zip(row[:4], cell, strict=True)
        )
    )


FILE, POLICY = "file", "policy"
ENTRIES = pytest.mark.parametrize("entry", [FILE, POLICY])
OTHER_NAME = ".github/workflows/ci.yml"


def refusals(
    root: Path, name: str, text: str, entry: str, *, sharded: bool = True
) -> list[str]:
    """What one of the two checks says: the scan of the workflow file, which runs with each policy, or the shipping policy `ci`, which reads a GitHub workflow of any name."""
    forge = "gitlab" if name == GITLAB else "github"
    config = gates("ci" if entry == POLICY else "local", forge, sharded=sharded)
    if entry == FILE:
        (root / GATES).write_text(config)
        return switch_offs(root, {name: text, GATES: config}, set())
    path = root / (OTHER_NAME if name == GITHUB else name)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    (root / GATES).write_text(config)
    try:
        ci_jobs.load_checked_policy(root, json.loads(config))
    except ShippingError as error:
        return [str(error)]
    return []


FORGES = pytest.mark.parametrize(
    ("name", "cells", "table"),
    [
        (GITHUB, GITHUB_CELLS, GITHUB_TABLE),
        (GITLAB, GITLAB_CELLS, GITLAB_TABLE),
    ],
    ids=["github", "gitlab"],
)


def text_of(name: str, cell: Cell) -> str:
    return gitlab_text(cell) if name == GITLAB else github_text(cell)


@ENTRIES
@FORGES
def test_each_cell_of_the_table_has_its_result(
    tmp_path: Path, name: str, cells: list[Cell], table: list[Row], entry: str
) -> None:
    wrong = [
        cell
        for cell in cells
        if bool(refusals(tmp_path, name, text_of(name, cell), entry))
        != (result_of(table, cell) == REFUSED)
    ]
    assert wrong == []


def refused_with_no_shards(name: str, cell: Cell, entry: str) -> bool:
    """What the check at the base of this rule refuses, from runs of it: with no sharded gate nothing asks what the join waits for."""
    if name == GITLAB:
        return cell.rest != "covers" or cell.condition in {
            "failure",
            "manual",
            "rule-never",
        }
    if entry == POLICY:
        return cell.rest not in {"covers", "paired"}
    return cell.condition in {"always", "failure", "skips"} or cell.rest in {
        "skippable",
        "may-fail",
    }


@ENTRIES
@FORGES
def test_a_project_with_no_sharded_gate_keeps_each_result(
    tmp_path: Path, name: str, cells: list[Cell], table: list[Row], entry: str
) -> None:
    assert {result_of(table, cell) for cell in cells} == {ACCEPTED, REFUSED}
    assert [
        cell
        for cell in cells
        if bool(refusals(tmp_path, name, text_of(name, cell), entry, sharded=False))
        != refused_with_no_shards(name, cell, entry)
    ] == []


def refused_before(name: str, cell: Cell, entry: str) -> bool:
    """The same for a sharded project, where the policy check also reads the condition of the join."""
    return refused_with_no_shards(name, cell, entry) or (
        name == GITHUB and cell.condition in {"always", "failure", "skips"}
    )


@FORGES
def test_no_cell_goes_from_refused_to_accepted(
    tmp_path: Path, name: str, cells: list[Cell], table: list[Row]
) -> None:
    counts = [
        [
            sum(refused_before(name, cell, entry) for cell in cells),
            sum(
                refused_before(name, cell, entry)
                and not refusals(tmp_path, name, text_of(name, cell), entry)
                for cell in cells
            ),
        ]
        for entry in (FILE, POLICY)
    ]
    assert counts == ([[5, 0], [149, 0]] if name == GITHUB else [[13, 0], [13, 0]])


@pytest.mark.parametrize(
    ("name", "cell", "entry", "first"),
    [
        *(
            (
                GITHUB,
                SAFE_GITHUB._replace(wait="none", rest=rest),
                POLICY,
                "no workflow in .github/workflows runs it on every pull_request",
            )
            for rest in ("absent", "unpaired", "skippable", "may-fail")
        ),
        (
            GITHUB,
            SAFE_GITHUB._replace(wait="none", condition="always"),
            FILE,
            "the job runs only when 'always()'",
        ),
        (
            GITHUB,
            SAFE_GITHUB._replace(wait="none", rest="may-fail"),
            FILE,
            "the job sets continue-on-error",
        ),
        (
            GITLAB,
            SAFE_GITLAB._replace(wait="none", rest="may-fail"),
            FILE,
            "job checks sets allow_failure",
        ),
        (
            GITLAB,
            SAFE_GITLAB._replace(wait="none", condition="manual"),
            FILE,
            "job join sets when: manual",
        ),
    ],
)
def test_a_workflow_that_was_refused_before_keeps_its_first_line(
    tmp_path: Path, name: str, cell: Cell, entry: str, first: str
) -> None:
    assert first in refusals(tmp_path, name, text_of(name, cell), entry)[0]


CAN_PASS = "job `join` can end green without a successful `check --shard rest` of the same run: "
RUNS_LATE = "job `join` can end green without a successful `check --shard rest` of the same pipeline"
EACH_CHANGE = ", so make each of these changes: "
NOT_NAMED = "job `join` does not name job `checks` of the same pipeline in `needs`, so Hard Eng cannot prove that job `join` ends green only after a successful `check --shard rest` in job `checks`: "
ANY_RESULT = "if: ${{ !cancelled() }}"
SET_CONDITION = f"set `{ANY_RESULT}` on job `join`, because a join that GitHub skips after a failed job `checks` counts as passed"
STEPS = "    steps:\n"
DOCS_CONDITION = "if: steps.impact.outputs.docs_only != 'true'"
ADD_REST = "add a job `rest` with the runner, the tools and the `BASE_SHA` of your other check jobs, and with this step: "
Edit = tuple[str, str, str]


def numbered(*edits: str) -> str:
    if len(edits) < 2:
        return "".join(edits)
    return ", ".join(f"({place}) {edit}" for place, edit in enumerate(edits, 1))


def needs_edit(name: str, cell: Cell, rest: str) -> Edit:
    """The `needs` line of the join, the last job of each text, with the rest job added to the jobs it names now."""
    old = GITLAB_WAIT[cell.wait][1] if name == GITLAB else GITHUB_WAIT[cell.wait]
    indent = "  " if name == GITLAB else "    "
    named = ["parts"]
    if cell.wait.startswith("through"):
        named.append("middle")
    if cell.wait == "direct" and rest != "checks":
        named.append("checks")
    line = f"needs: [{', '.join([*named, rest])}]"
    head = f"join:\n  stage: {GITLAB_WAIT[cell.wait][0]}\n" if name == GITLAB else ""
    return (
        f"set `{line}` in job `join`",
        head + old,
        f"{head}{indent}{line}\n",
    )


def guard_edit(rest: str) -> Edit:
    line = f"- {{if: needs.{rest}.result != 'success', run: exit 1}}"
    return (
        f"add this as the first step of job `join`: `{line}`",
        STEPS,
        f"{STEPS}      {line}\n",
    )


def github_edits(cell: Cell) -> list[Edit]:
    edits: list[Edit] = []
    rest = "checks"
    if cell.rest == "unpaired":
        edits.append(
            (
                f"remove the line `{DOCS_CONDITION}` from the `check --shard rest` step of job `checks`",
                f"      - {DOCS_CONDITION}\n        env:\n",
                "      - env:\n",
            )
        )
    if cell.rest == "absent":
        rest = "rest"
        step = f"- run: {CHECK} --shard rest"
        edits.append(
            (
                f"{ADD_REST}`{step}`",
                "jobs:\n",
                f"jobs:\n  rest:\n    runs-on: x\n    steps:\n      {step}\n",
            )
        )
    if rest == "rest" or cell.wait != "direct":
        edits.append(needs_edit(GITHUB, cell, rest))
    if cell.condition == "none":
        edits.append(
            (
                SET_CONDITION.replace("checks", rest),
                STEPS,
                f"    {ANY_RESULT}\n{STEPS}",
            )
        )
    if rest == "rest" or cell.guard not in FAILS_THE_JOIN:
        edits.append(guard_edit(rest))
    return edits


def gitlab_edits(cell: Cell) -> list[Edit]:
    edits = [] if cell.wait in NAMED else [needs_edit(GITLAB, cell, "checks")]
    if cell.condition in AFTER_A_FAILURE:
        place = (
            "each merge request rule of job `join`"
            if cell.condition == "rule-always"
            else "job `join`"
        )
        condition = GITLAB_CONDITION[cell.condition]
        edits.append(
            (
                f"set `when: on_success` in {place}, so that it does not run when job `checks` fails",
                f"{condition}  script:\n",
                condition.replace("always", "on_success") + "  script:\n",
            )
        )
    return edits


@FORGES
def test_each_new_refusal_names_every_edit_and_the_edits_give_a_pass(
    tmp_path: Path, name: str, cells: list[Cell], table: list[Row]
) -> None:
    unnamed: list[Cell] = []
    still_refused: list[Cell] = []
    changed = [
        cell
        for cell in cells
        if result_of(table, cell) == REFUSED and not refused_before(name, cell, FILE)
    ]
    assert changed
    for cell in changed:
        text = text_of(name, cell)
        edits = gitlab_edits(cell) if name == GITLAB else github_edits(cell)
        first = CAN_PASS if name == GITHUB else NOT_NAMED
        if name == GITLAB and cell.condition in AFTER_A_FAILURE:
            first = RUNS_LATE + (EACH_CHANGE if len(edits) > 1 else ": ")
        line = first + numbered(*(words for words, _, _ in edits))
        if not any(hit.endswith(line) for hit in refusals(tmp_path, name, text, FILE)):
            unnamed.append(cell)
        for words, old, new in edits:
            before, found, after = text.rpartition(old)
            assert found, (cell, words)
            text = before + new + after
        if any(refusals(tmp_path, name, text, entry) for entry in (FILE, POLICY)):
            still_refused.append(cell)
    assert (unnamed, still_refused) == ([], [])


GUARD_LINE = "- {if: needs.checks.result != 'success', run: exit 1}"
ADD_GUARD = f"add this as the first step of job `join`: `{GUARD_LINE}`"
SET_NEEDS = "set `needs: [parts, checks]` in job `join`"
ONLY_AFTER_SUCCESS = "set `when: on_success` in job `join`, so that it does not run when job `checks` fails"
FORMS = {
    "github-no-wait": (GITHUB, SAFE_GITHUB._replace(wait="none"), CAN_PASS, SET_NEEDS),
    "github-no-guard": (
        GITHUB,
        SAFE_GITHUB._replace(guard="absent"),
        CAN_PASS,
        ADD_GUARD,
    ),
    "github-no-wait-no-guard": (
        GITHUB,
        SAFE_GITHUB._replace(wait="none", guard="absent"),
        CAN_PASS,
        numbered(SET_NEEDS, ADD_GUARD),
    ),
    "github-skipped-join": (
        GITHUB,
        SAFE_GITHUB._replace(condition="none", guard="absent"),
        CAN_PASS,
        numbered(SET_CONDITION, ADD_GUARD),
    ),
    "github-through-another-job": (
        GITHUB,
        SAFE_GITHUB._replace(wait="through-any-result"),
        CAN_PASS,
        "set `needs: [parts, middle, checks]` in job `join`",
    ),
    "github-no-rest": (
        GITHUB,
        SAFE_GITHUB._replace(condition="none", rest="absent"),
        CAN_PASS,
        numbered(
            f"{ADD_REST}`- run: {CHECK} --shard rest`",
            "set `needs: [parts, checks, rest]` in job `join`",
            SET_CONDITION.replace("checks", "rest"),
            ADD_GUARD.replace("checks", "rest"),
        ),
    ),
    "github-rest-with-no-fallback": (
        GITHUB,
        SAFE_GITHUB._replace(rest="unpaired"),
        CAN_PASS,
        "remove the line `if: steps.impact.outputs.docs_only != 'true'` from the `check --shard rest` step of job `checks`",
    ),
    "gitlab-no-wait": (
        GITLAB,
        SAFE_GITLAB._replace(wait="none"),
        NOT_NAMED,
        SET_NEEDS,
    ),
    "gitlab-only-by-stage": (
        GITLAB,
        SAFE_GITLAB._replace(wait="later-stage"),
        NOT_NAMED,
        SET_NEEDS,
    ),
    "gitlab-through-another-job": (
        GITLAB,
        SAFE_GITLAB._replace(wait="through-plain"),
        NOT_NAMED,
        "set `needs: [parts, middle, checks]` in job `join`",
    ),
    "gitlab-only-by-stage-when-always": (
        GITLAB,
        SAFE_GITLAB._replace(wait="later-stage", condition="always"),
        RUNS_LATE + EACH_CHANGE,
        numbered(SET_NEEDS, ONLY_AFTER_SUCCESS),
    ),
    "gitlab-when-always": (
        GITLAB,
        SAFE_GITLAB._replace(condition="always"),
        f"{RUNS_LATE}: ",
        ONLY_AFTER_SUCCESS,
    ),
}


@pytest.mark.parametrize(
    ("name", "cell", "first", "edits"), FORMS.values(), ids=FORMS.keys()
)
def test_each_form_of_the_issue_is_refused_with_its_line_word_for_word(
    tmp_path: Path, name: str, cell: Cell, first: str, edits: str
) -> None:
    text = text_of(name, cell)
    assert f"{name}:1 {first}{edits}" in refusals(tmp_path, name, text, FILE)


@pytest.mark.parametrize(
    ("name", "cell", "first", "edits"),
    [form for form in FORMS.values() if form[1].rest == "covers"],
    ids=[key for key, form in FORMS.items() if form[1].rest == "covers"],
)
def test_the_policy_check_says_the_same_line_for_a_workflow_of_any_name(
    tmp_path: Path, name: str, cell: Cell, first: str, edits: str
) -> None:
    file = name if name == GITLAB else Path(OTHER_NAME).name
    line = f"on every pull request: {file}:1 {first}{edits}. Branch protection"
    said = refusals(tmp_path, name, text_of(name, cell), POLICY)
    assert [text for text in said if line in text], said


def split_by_language(text: str) -> str:
    """The rest job as two jobs, one for each part of the languages."""
    whole = step(f"{CHECK} --shard rest")
    assert whole in text
    first, second = (
        step(f"{CHECK} --{flag}-language swift --shard rest")
        for flag in ("skip", "only")
    )
    return text.replace(whole, first).replace(
        "  parts:\n", f"  apple:\n    runs-on: x\n    steps:\n{second}  parts:\n", 1
    )


WHOLE = f"  whole:\n    runs-on: x\n    steps:\n{step(CHECK)}"
GITLAB_WHOLE = f"whole:\n  stage: verify\n  script:\n    - {CHECK}\njoin:\n"
APPLE_GUARD = GUARD_LINE.replace("checks", "apple")


@pytest.mark.parametrize(
    ("name", "text", "edits"),
    [
        (GITHUB, split_by_language(github_text(SAFE_GITHUB)), None),
        (
            GITHUB,
            split_by_language(github_text(SAFE_GITHUB)).replace(
                "needs: [parts, checks]", "needs: [parts, checks, apple]"
            ),
            f"add this as the first step of job `join`: `{APPLE_GUARD}`",
        ),
        (
            GITHUB,
            github_text(SAFE_GITHUB._replace(wait="none", rest="absent")).replace(
                "  join:\n", f"{WHOLE}  join:\n"
            ),
            numbered(
                "set `needs: [parts, whole]` in job `join`",
                ADD_GUARD.replace("checks", "whole"),
            ),
        ),
        (
            GITHUB,
            github_text(SAFE_GITHUB).replace("  join:\n", f"{WHOLE}  join:\n"),
            "",
        ),
        (
            GITLAB,
            gitlab_text(SAFE_GITLAB._replace(wait="none", rest="absent")).replace(
                "join:\n", GITLAB_WHOLE
            ),
            "set `needs: [parts, whole]` in job `join`",
        ),
        (
            GITLAB,
            gitlab_text(SAFE_GITLAB._replace(wait="none")).replace(
                "  needs: [parts]\n",
                "  needs:\n    - job: parts\n      artifacts: true\n",
            ),
            "add `- checks` to `needs` of job `join`",
        ),
        (
            GITLAB,
            gitlab_text(SAFE_GITLAB._replace(wait="none")).replace(
                "  needs: [parts]\n",
                "  needs:\n    - parts\n    - job: checks\n      pipeline: $OTHER\n",
            ),
            "add `- checks` to `needs` of job `join`",
        ),
    ],
    ids=[
        "a-language-part-not-named",
        "a-language-part-not-guarded",
        "a-whole-check-not-named",
        "a-whole-check-beside-a-named-rest-job",
        "gitlab-a-whole-check-not-named",
        "gitlab-needs-with-a-mapping",
        "gitlab-the-job-of-another-pipeline",
    ],
)
def test_the_join_must_name_each_job_that_runs_the_rest_gates(
    tmp_path: Path, name: str, text: str, edits: str | None
) -> None:
    if edits is None:
        edits = numbered(
            "set `needs: [parts, checks, apple]` in job `join`",
            f"add this as the first step of job `join`: `{APPLE_GUARD}`",
        )
    first = CAN_PASS if name == GITHUB else NOT_NAMED
    if name == GITLAB and "\nwhole:" in text:
        first = first.replace("`checks`", "`whole`").replace(" --shard rest", "")
    line = f"{name}:1 {first}{edits}"
    assert refusals(tmp_path, name, text, FILE) == ([line] if edits else [])


def test_one_safe_workflow_is_enough_for_the_policy_check(tmp_path: Path) -> None:
    unsafe = github_text(SAFE_GITHUB._replace(guard="absent"))
    assert refusals(tmp_path, GITHUB, unsafe, POLICY)
    for name in ("a.yml", "z.yml"):
        path = tmp_path / ".github/workflows" / name
        path.write_text(github_text(SAFE_GITHUB))
        assert refusals(tmp_path, GITHUB, unsafe, POLICY) == []
        path.unlink()


@pytest.mark.parametrize("called", ["generated-block", "absent"])
def test_a_called_workflow_is_judged_by_its_own_join(
    tmp_path: Path, called: str
) -> None:
    """The file that calls it has an unsafe join of its own, so it must still count as the caller."""
    text = github_text(SAFE_GITHUB._replace(guard=called))
    path = tmp_path / ".github/workflows/called.yml"
    path.parent.mkdir(parents=True)
    path.write_text(text.replace("  pull_request:", "  workflow_call:"))
    caller = github_text(SAFE_GITHUB._replace(guard="absent")).replace(
        "jobs:\n", "jobs:\n  call:\n    uses: ./.github/workflows/called.yml\n"
    )
    said = refusals(tmp_path, GITHUB, caller, POLICY)
    assert bool(said) is (called == "absent"), said


def test_the_scan_of_a_change_reads_the_config_for_an_unsafe_join(
    tmp_path: Path,
) -> None:
    git(tmp_path, "init", "-q", "-b", "main")
    path = tmp_path / GITHUB
    path.parent.mkdir(parents=True)
    path.write_text(github_text(SAFE_GITHUB._replace(guard="absent")))
    added = {GITHUB: [(1, "on:")]}
    assert security_switch_offs(tmp_path, added) == []
    (tmp_path / GATES).write_text(gates("local", "github", sharded=False))
    assert security_switch_offs(tmp_path, added) == []
    (tmp_path / GATES).write_text(gates("local", "github"))
    assert security_switch_offs(tmp_path, added) == [
        f"{GITHUB}:1 {CAN_PASS}{ADD_GUARD}"
    ]


def sweep_config(count: int | None, forge: str, *, swift: bool) -> GateConfig:
    config = json.loads(gates("local", forge, sharded=False))
    config["shipping"] |= {"checks": ["hard-eng"], "environments": ["local"]}
    suite: dict[str, object] = {
        "name": "tests",
        "role": "tests",
        "command": ["uv", "run", "pytest"],
        "report": {"type": "python-tests", "tests": "j.xml", "coverage": "c.json"},
    }
    config["packages"] = [
        {
            "path": ".",
            "language": "python",
            "checks": [suite | ({"shards": count} if count else {})],
        },
        *([{"path": "ios", "language": "swift", "checks": []}] if swift else []),
    ]
    return cast(GateConfig, config)


def pinned(action: str) -> str:
    return f"actions/{action}-artifact@{'1' * 40} # v1.2.3"


ONE_JOB = WORKFLOW_TEMPLATE.read_text()
INSTALLED = {
    "none": None,
    "one-job": ONE_JOB,
    "no-proof-step": shards.split_job(ONE_JOB, "1, 2", proof=False),
    "older-pins": shards.split_job(
        ONE_JOB, "1, 2", pinned("upload"), pinned("download")
    ),
}


@pytest.mark.parametrize("installed", [*INSTALLED, "gitlab"])
@pytest.mark.parametrize("count", [None, 1, 3])
def test_no_workflow_that_setup_writes_is_refused(
    tmp_path: Path, installed: str, count: int | None
) -> None:
    """Only the policy check refuses one form, as before this rule: the Swift jobs of GitHub run the check by language."""
    forge = "gitlab" if installed == "gitlab" else "github"
    name = GITLAB if forge == "gitlab" else GITHUB
    joins = 0
    for swift, stack in product((False, True), (False, True)):
        root = tmp_path / f"{swift}-{stack}"
        root.mkdir()
        git(root, "init", "-q", "-b", "main")
        files = {"uv.lock": "", "pyproject.toml": '[project]\nname = "p"\n'}
        config = sweep_config(count, forge, swift=swift)
        files[GATES] = json.dumps(config)
        changes: dict[str, str] = {}
        if stack:
            files["environments/local.json"] = '{"apiUrl": "http://127.0.0.1:1"}'
            files["supabase/config.toml"] = "{}\n"
            changes["scripts/local-stack.sh"] = "#!/bin/sh\n"
        if before := INSTALLED.get(installed):
            files[GITHUB] = before
        for path, text in files.items():
            (root / path).parent.mkdir(parents=True, exist_ok=True)
            (root / path).write_text(text)
        with contextlib.redirect_stderr(io.StringIO()):
            if forge == "gitlab":
                configure_gitlab_ci(root, config, changes)
            else:
                adapt_ci(root, SOURCE, config, changes)
        text = changes.get(name) or files[name]
        assert ("local-stack:" in text) is stack
        joins += "--shard merge" in text
        by_language = "--skip-language swift" in text
        judged = root / "judged"
        judged.mkdir()
        found = refusals(judged, name, text, POLICY, sharded=bool(count))
        assert len(found) == by_language, found
        assert refusals(judged, name, text, FILE, sharded=bool(count)) == []
    assert (joins > 0) is bool(count)
