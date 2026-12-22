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
    PLAIN_GITHUB,
    PLAIN_GITLAB,
    Cell,
    gates,
    github_text,
    gitlab_text,
)
from shipping import ShippingError
from whole_project import switch_offs

ACCEPTED, REFUSED, OPEN = "accepted", "refused", "open"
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
NO_REST = one_of("unpaired", "absent")
GITHUB_TABLE = [
    Row(ANY, ANY, ANY, one_of("skippable", "may-fail"), REFUSED),
    Row(ANY, one_of("always", "failure", "skips"), ANY, ANY, REFUSED),
    Row(one_of("direct"), ANY, ANY, NO_REST, REFUSED),
    Row(ANY, ANY, FAILS_THE_JOIN, NO_REST, OPEN),
    Row(ANY, ANY, ANY, NO_REST, REFUSED),
    Row(ANY, ANY, FAILS_THE_JOIN, ANY, ACCEPTED),
    Row(ANY, one_of("any-result"), ANY, ANY, REFUSED),
    Row(one_of("none"), ANY, ANY, ANY, REFUSED),
    Row(one_of("through-any-result"), ANY, ANY, ANY, OPEN),
    Row(ANY, ANY, ANY, ANY, ACCEPTED),
]
AFTER_A_FAILURE = one_of("always", "rule-always")
NO_WAIT = one_of("none", "empty", "same-stage", "through-any-result")
GITLAB_TABLE = [
    Row(
        ANY,
        ANY,
        ANY,
        one_of("absent", "may-fail", "filtered", "shell-condition"),
        REFUSED,
    ),
    Row(ANY, one_of("failure", "manual", "rule-never"), ANY, ANY, REFUSED),
    Row(ANY, AFTER_A_FAILURE, one_of("own-file"), ANY, OPEN),
    Row(NO_WAIT, ANY, one_of("own-file"), ANY, OPEN),
    Row(ANY, AFTER_A_FAILURE, ANY, ANY, REFUSED),
    Row(NO_WAIT, ANY, ANY, ANY, REFUSED),
    Row(one_of("optional"), ANY, ANY, ANY, OPEN),
    Row(ANY, ANY, ANY, ANY, ACCEPTED),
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


def expected_result(table: list[Row], cell: Cell, entry: str) -> str:
    """The policy check refused a workflow with no whole rest job before this rule, so nothing is open there."""
    result = result_of(table, cell)
    return (
        REFUSED
        if result == OPEN and entry == POLICY and cell.rest in NO_REST
        else result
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
        if (expected := expected_result(table, cell, entry)) != OPEN
        and (
            REFUSED
            if refusals(tmp_path, name, text_of(name, cell), entry)
            else ACCEPTED
        )
        != expected
    ]
    assert wrong == []


def refused_with_no_shards(name: str, cell: Cell, entry: str) -> bool:
    """The rule before this one: with no sharded gate nothing asks what the join waits for."""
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
    assert {result_of(table, cell) for cell in cells} == {ACCEPTED, REFUSED, OPEN}
    assert [
        cell
        for cell in cells
        if bool(refusals(tmp_path, name, text_of(name, cell), entry, sharded=False))
        != refused_with_no_shards(name, cell, entry)
    ] == []


@pytest.mark.parametrize(
    ("name", "cell", "entry", "first"),
    [
        *(
            (
                GITHUB,
                PLAIN_GITHUB._replace(wait="none", rest=rest),
                POLICY,
                "no workflow in .github/workflows runs it on every pull_request",
            )
            for rest in ("absent", "unpaired", "skippable", "may-fail")
        ),
        (
            GITHUB,
            PLAIN_GITHUB._replace(wait="none", condition="always"),
            FILE,
            "the job runs only when 'always()'",
        ),
        (
            GITHUB,
            PLAIN_GITHUB._replace(wait="none", rest="may-fail"),
            FILE,
            "the job sets continue-on-error",
        ),
        (
            GITLAB,
            PLAIN_GITLAB._replace(wait="none", rest="may-fail"),
            FILE,
            "job checks sets allow_failure",
        ),
        (
            GITLAB,
            PLAIN_GITLAB._replace(wait="none", condition="manual"),
            FILE,
            "job join sets when: manual",
        ),
    ],
)
def test_a_workflow_that_was_refused_before_keeps_its_first_line(
    tmp_path: Path, name: str, cell: Cell, entry: str, first: str
) -> None:
    assert first in refusals(tmp_path, name, text_of(name, cell), entry)[0]


CAN_PASS = (
    "job join can end green without a successful `check --shard rest` of the same run: "
)
ANY_RESULT = "    if: ${{ !cancelled() }}\n    steps:\n"
DOCS_CONDITION = "if: steps.impact.outputs.docs_only != 'true'"
Edit = tuple[str, str, str]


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
        f"set `{line}` in job join",
        head + old,
        f"{head}{indent}{line}\n",
    )


def guard_edit(rest: str) -> Edit:
    line = f"- {{if: needs.{rest}.result != 'success', run: exit 1}}"
    return (
        f"add this first step to job join: `{line}`",
        ANY_RESULT,
        f"{ANY_RESULT}      {line}\n",
    )


def github_edits(cell: Cell) -> list[Edit]:
    edits: list[Edit] = []
    rest = "checks"
    if cell.rest == "unpaired":
        edits.append(
            (
                f"remove the line `{DOCS_CONDITION}` from job checks",
                f"      - {DOCS_CONDITION}\n        env:\n",
                "      - env:\n",
            )
        )
    if cell.rest == "absent":
        rest = "rest"
        step = f"- run: {CHECK} --shard rest"
        edits.append(
            (
                f"add a job `rest` with the step `{step}`",
                "jobs:\n",
                f"jobs:\n  rest:\n    runs-on: x\n    steps:\n      {step}\n",
            )
        )
    any_result = cell.condition == "any-result"
    guarded = rest == "checks" and cell.guard in FAILS_THE_JOIN
    waits = cell.wait == "direct" or (cell.wait == "through-plain" and not any_result)
    if rest == "rest" or not waits:
        edits.append(needs_edit(GITHUB, cell, rest))
    if any_result and not guarded:
        edits.append(guard_edit(rest))
    return edits


def gitlab_edits(cell: Cell) -> list[Edit]:
    edits = [needs_edit(GITLAB, cell, "checks")] if cell.wait in NO_WAIT else []
    if cell.condition in AFTER_A_FAILURE:
        place = (
            "the rule of job join" if cell.condition == "rule-always" else "job join"
        )
        condition = GITLAB_CONDITION[cell.condition]
        edits.append(
            (
                f"set `when: on_success` in {place}",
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
        if result_of(table, cell) == REFUSED
        and not refused_with_no_shards(name, cell, FILE)
    ]
    assert changed
    for cell in changed:
        text = text_of(name, cell)
        edits = gitlab_edits(cell) if name == GITLAB else github_edits(cell)
        line = CAN_PASS + ", then ".join(words for words, _, _ in edits)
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
FORMS = {
    "github-no-wait": (
        GITHUB,
        PLAIN_GITHUB._replace(wait="none"),
        "set `needs: [parts, checks]` in job join",
    ),
    "github-any-result": (
        GITHUB,
        PLAIN_GITHUB._replace(condition="any-result"),
        f"add this first step to job join: `{GUARD_LINE}`",
    ),
    "github-no-wait-any-result": (
        GITHUB,
        PLAIN_GITHUB._replace(wait="none", condition="any-result"),
        f"set `needs: [parts, checks]` in job join, then add this first step to job join: `{GUARD_LINE}`",
    ),
    "github-no-rest": (
        GITHUB,
        PLAIN_GITHUB._replace(rest="absent"),
        f"add a job `rest` with the step `- run: {CHECK} --shard rest`, then set `needs: [parts, checks, rest]` in job join",
    ),
    "github-rest-with-no-fallback": (
        GITHUB,
        PLAIN_GITHUB._replace(rest="unpaired"),
        "remove the line `if: steps.impact.outputs.docs_only != 'true'` from job checks",
    ),
    "gitlab-no-wait": (
        GITLAB,
        PLAIN_GITLAB._replace(wait="none"),
        "set `needs: [parts, checks]` in job join",
    ),
    "gitlab-when-always": (
        GITLAB,
        PLAIN_GITLAB._replace(condition="always"),
        "set `when: on_success` in job join",
    ),
}


@pytest.mark.parametrize(("name", "cell", "edits"), FORMS.values(), ids=FORMS.keys())
def test_each_form_of_the_issue_is_refused_with_its_line_word_for_word(
    tmp_path: Path, name: str, cell: Cell, edits: str
) -> None:
    text = text_of(name, cell)
    assert f"{name}:1 {CAN_PASS}{edits}" in refusals(tmp_path, name, text, FILE)


@pytest.mark.parametrize(
    ("name", "cell", "edits"),
    [form for form in FORMS.values() if form[1].rest == "covers"],
    ids=[key for key, form in FORMS.items() if form[1].rest == "covers"],
)
def test_the_policy_check_says_the_same_line_for_a_workflow_of_any_name(
    tmp_path: Path, name: str, cell: Cell, edits: str
) -> None:
    file = name if name == GITLAB else Path(OTHER_NAME).name
    line = f"on every pull request: {file}:1 {CAN_PASS}{edits}. Branch protection"
    said = refusals(tmp_path, name, text_of(name, cell), POLICY)
    assert [text for text in said if line in text], said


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
