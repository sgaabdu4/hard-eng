"""A job that runs the rest gates and the merge itself has one accepted form, and a join is found in each way of writing its command."""

import re
from pathlib import Path

import pytest
from join_forms import (
    CHECK,
    FILE,
    GITHUB,
    GITHUB_CELLS,
    GITLAB,
    GITLAB_CELLS,
    POLICY,
    REST,
    SAFE_GITHUB,
    SAFE_GITLAB,
    github_text,
    gitlab_text,
    numbered,
    refusals,
    step,
)
from join_own_forms import (
    MERGE,
    MERGE_IF,
    OWN_GITHUB_CELLS,
    OWN_GITLAB_CELLS,
    OwnCell,
    github_own_text,
    gitlab_own_text,
)

ENTRIES = pytest.mark.parametrize("entry", [FILE, POLICY])
FORGES = pytest.mark.parametrize("name", [GITHUB, GITLAB], ids=["github", "gitlab"])
UNSAFE = github_text(SAFE_GITHUB._replace(wait="none", guard="absent"))


@pytest.mark.parametrize(
    "written",
    [
        MERGE.replace(" --shard merge", " \\\n  --shard merge"),
        MERGE.replace(" check ", " \\\n  check "),
        MERGE.replace(".hooks/hard-eng.py", '".hooks/hard-eng.py"'),
        f"{MERGE} # the job's merge",
    ],
    ids=["break-after-check", "break-after-path", "quoted-path", "comment"],
)
def test_a_join_in_another_written_form_is_judged_as_on_one_plain_line(
    tmp_path: Path, written: str
) -> None:
    plain = refusals(tmp_path, GITHUB, UNSAFE, POLICY)
    assert "job `join` does not prove" in plain[0]
    lines = written.replace("\n", "\n          ")
    text = UNSAFE.replace(MERGE, lines)
    assert text != UNSAFE
    assert refusals(tmp_path, GITHUB, text, POLICY) == plain


@pytest.mark.parametrize(
    "written",
    [
        *(f"echo joined {operator} {MERGE}" for operator in ("&&", ";", "||", "&")),
        f"printf joined; {MERGE}",
        f"{MERGE} | tee log",
        MERGE.replace("--shard merge", "--shard=merge"),
    ],
)
def test_a_merge_that_the_check_does_not_count_is_still_a_join(
    tmp_path: Path, written: str
) -> None:
    """A whole check makes the project complete, so nothing else refuses this merge."""
    text = UNSAFE.replace(REST, CHECK)
    plain = refusals(tmp_path, GITHUB, text, POLICY)
    assert "job `join` does not prove" in plain[0]
    assert refusals(tmp_path, GITHUB, text.replace(MERGE, written), POLICY) == plain


@pytest.mark.parametrize(
    "line",
    [
        "# job join runs .hooks/hard-eng.py check --shard merge",
        'echo "next: .hooks/hard-eng.py check --shard merge"',
    ],
    ids=["comment", "printed"],
)
def test_a_line_that_only_names_the_merge_makes_no_join(
    tmp_path: Path, line: str
) -> None:
    text = github_text(SAFE_GITHUB)
    named = text.replace(REST, f"{line}\n          {REST}")
    assert named != text
    assert refusals(tmp_path, GITHUB, named, POLICY) == []


def cells_of(name: str) -> list[OwnCell]:
    return OWN_GITLAB_CELLS if name == GITLAB else OWN_GITHUB_CELLS


def text_of(name: str, cell: OwnCell) -> str:
    return gitlab_own_text(cell) if name == GITLAB else github_own_text(cell)


def refused_before(name: str, cell: OwnCell, entry: str) -> bool:
    """What the check at the base of this rule refuses, from runs of it."""
    if name == GITLAB:
        return (
            cell.rest == "ignored"
            or cell.job == "may-fail"
            or cell.merge_if in {"failure", "manual", "rule-never"}
        )
    if entry == FILE:
        return (
            cell.rest == "may-fail"
            or cell.merge_if in {"any-result", "always"}
            or cell.order == "same-step"
        )
    if cell.rest == "whole" and cell.order != "same-step":
        return False
    return cell.rest in {"may-fail", "unpaired"} or cell.merge_if in {
        "always",
        "docs-only",
    }


def safe(name: str, cell: OwnCell) -> bool:
    """The closed form: the rest gates run first and nothing from there to the merge runs after a failure."""
    if name == GITLAB:
        return (
            cell.rest in {"covers", "whole"}
            and cell.order == "before"
            and cell.merge_if in {"none", "on-success", "rule-on-success"}
            and cell.job in {"needs-tests", "by-stage"}
        )
    return (
        cell.rest in {"covers", "whole", "paired"}
        and cell.order == "before"
        and cell.merge_if in {"none", "docs-only"}
        and cell.between != "any-result"
        and cell.job in {"any-result", "no-needs"}
    )


@ENTRIES
@FORGES
def test_each_cell_of_the_same_job_table_has_its_result(
    tmp_path: Path, name: str, entry: str
) -> None:
    before = {c for c in cells_of(name) if refused_before(name, c, entry)}
    accepted = {
        cell
        for cell in cells_of(name)
        if not refusals(tmp_path, name, text_of(name, cell), entry)
    }
    assert accepted == {c for c in cells_of(name) if safe(name, c)} - before
    changed = len(cells_of(name)) - len(before) - len(accepted)
    counts = {
        (GITHUB, FILE): (204, 84, 36),
        (GITHUB, POLICY): (192, 108, 24),
        (GITLAB, FILE): (260, 76, 24),
        (GITLAB, POLICY): (260, 76, 24),
    }
    assert (len(before), changed, len(accepted)) == counts[name, entry]


NEEDS = re.compile(r"needs: \[([^]]*)\]|needs\.([\w-]+)\.result|add `- ([\w-]+)` to")
NOT_NAMED = re.compile(r"job `([\w-]+)` does not name job `([\w-]+)`")


@FORGES
def test_no_printed_edit_makes_a_job_need_itself(tmp_path: Path, name: str) -> None:
    others = (
        [gitlab_text(cell) for cell in GITLAB_CELLS]
        if name == GITLAB
        else [github_text(cell) for cell in GITHUB_CELLS]
    )
    printed = {
        line
        for text in [*others, *(text_of(name, cell) for cell in cells_of(name))]
        for line in refusals(tmp_path, name, text, FILE)
        if "job `join`" in line
    }
    assert any("needs: [parts, checks]" in line for line in printed)
    assert any("itself" in line for line in printed)
    assert [
        line
        for line in printed
        if any(
            "join" in re.split(r",\s*", "".join(found)) for found in NEEDS.findall(line)
        )
        or any(join == rest for join, rest in NOT_NAMED.findall(line))
    ] == []


UNPROVEN = "does not prove that it ends green only after a successful `check --shard rest` of the same run: "
OWN = "runs `check --shard rest` itself, but not in the form that Hard Eng can prove: "
FIRST = "move `check --shard rest` to a step before the `check --shard merge` step of job `join`"
LINE_FIRST = "move `check --shard rest` to a `script` line before the `check --shard merge` line of job `join`"
RUNS = "set `if: ${{ !cancelled() }}` on job `join`, because a join that GitHub skips after a failed job `parts` counts as passed"
NO_IF = "remove the condition `if: always()` from step 2 of job `join`, because Hard Eng cannot prove that this step is skipped after a failed step"
NO_DOCS_IF = "remove the condition `if: steps.impact.outputs.docs_only != 'true'` from the `check --shard rest` step of job `join`"
AFTER_SUCCESS = "set `when: on_success` in {place}job `join`, so that it does not run when a job that it waits for failed"
SAFE_OWN = OwnCell("covers", "before", "none", "nothing", "any-result")
GITLAB_OWN = SAFE_OWN._replace(job="needs-tests")


@pytest.mark.parametrize(
    ("name", "cell", "line", "repaired"),
    [
        (
            GITHUB,
            SAFE_OWN._replace(job="skipped"),
            f"{UNPROVEN}{RUNS}",
            {"job": "any-result"},
        ),
        (
            GITHUB,
            SAFE_OWN._replace(order="after"),
            f"{OWN}{FIRST}",
            {"order": "before"},
        ),
        (
            GITHUB,
            SAFE_OWN._replace(between="any-result"),
            f"{OWN}{NO_IF}",
            {"between": "plain"},
        ),
        (
            GITHUB,
            SAFE_OWN._replace(rest="unpaired"),
            f"{UNPROVEN}{NO_DOCS_IF}",
            {"rest": "covers"},
        ),
        (
            GITHUB,
            SAFE_OWN._replace(rest="unpaired", between="any-result", job="skipped"),
            UNPROVEN + numbered(NO_DOCS_IF, NO_IF, RUNS),
            {"rest": "covers", "between": "plain", "job": "any-result"},
        ),
        (
            GITHUB,
            SAFE_OWN._replace(rest="whole", order="after"),
            f"{OWN}{FIRST}".replace("`check --shard rest`", "the whole `check`"),
            {"order": "before"},
        ),
        (
            GITLAB,
            GITLAB_OWN._replace(order="after"),
            f"{OWN}{LINE_FIRST}",
            {"order": "before"},
        ),
        (
            GITLAB,
            GITLAB_OWN._replace(order="same-line"),
            f"{OWN}{LINE_FIRST}",
            {"order": "before"},
        ),
        (
            GITLAB,
            GITLAB_OWN._replace(merge_if="always"),
            OWN + AFTER_SUCCESS.format(place=""),
            {"merge_if": "on-success"},
        ),
        (
            GITLAB,
            GITLAB_OWN._replace(order="after", merge_if="rule-always"),
            OWN
            + numbered(
                LINE_FIRST, AFTER_SUCCESS.format(place="each merge request rule of ")
            ),
            {"order": "before", "merge_if": "rule-on-success"},
        ),
    ],
)
def test_each_same_job_refusal_is_word_for_word_and_its_edits_give_a_pass(
    tmp_path: Path, name: str, cell: OwnCell, line: str, repaired: dict[str, str]
) -> None:
    text = text_of(name, cell)
    assert refusals(tmp_path, name, text, FILE) == [f"{name}:1 job `join` {line}"]
    after = text_of(name, cell._replace(**repaired))
    for entry in (FILE, POLICY):
        assert refusals(tmp_path, name, after, entry) == []


def own_edits(name: str, cell: OwnCell) -> tuple[list[str], OwnCell]:
    """What the refusal of a cell must ask for, and the cell after those edits."""
    github = name == GITHUB
    edits: list[str] = []
    if cell.rest == "unpaired":
        edits.append(NO_DOCS_IF)
    if cell.order != "before":
        edits.append(FIRST if github else LINE_FIRST)
    merge = 1
    if cell.order == "before":
        merge += 2 if cell.rest == "paired" else 1
        if github and cell.between == "any-result":
            edits.append(NO_IF.replace("step 2", f"step {merge}"))
        merge += cell.between != "nothing"
    if github and cell.merge_if in {"any-result", "always"}:
        condition = NO_IF.replace("always()", MERGE_IF[cell.merge_if])
        edits.append(condition.replace("step 2", f"step {merge}"))
    if cell.job == "skipped":
        edits.append(RUNS)
    if not github and cell.merge_if in {"always", "rule-always"}:
        late = cell.merge_if == "rule-always"
        place = "each merge request rule of " if late else ""
        edits.append(AFTER_SUCCESS.format(place=place))
    if cell.rest == "whole":
        edits = [e.replace("`check --shard rest`", "the whole `check`") for e in edits]
    after = {
        "any-result": "none",
        "always": "none" if github else "on-success",
        "rule-always": "rule-on-success",
    }
    return edits, OwnCell(
        "covers" if cell.rest == "unpaired" else cell.rest,
        "before",
        after.get(cell.merge_if, cell.merge_if),
        "plain" if cell.between == "any-result" else cell.between,
        "any-result" if cell.job == "skipped" else cell.job,
    )


@ENTRIES
@FORGES
def test_every_newly_refused_same_job_cell_names_its_edits_and_they_give_a_pass(
    tmp_path: Path, name: str, entry: str
) -> None:
    changed = [
        cell
        for cell in cells_of(name)
        if not refused_before(name, cell, entry) and not safe(name, cell)
    ]
    assert changed
    unnamed: list[OwnCell] = []
    still_refused: list[OwnCell] = []
    for cell in changed:
        edits, after = own_edits(name, cell)
        (line,) = refusals(tmp_path, name, text_of(name, cell), entry)
        if f": {numbered(*edits)}" not in line:
            unnamed.append(cell)
        if refusals(tmp_path, name, text_of(name, after), entry):
            still_refused.append(cell)
    assert (unnamed, still_refused) == ([], [])


def test_a_status_function_counts_in_each_written_form(tmp_path: Path) -> None:
    text = github_own_text(SAFE_OWN._replace(between="other-condition"))
    condition = "needs.parts.result == 'success'"
    assert refusals(tmp_path, GITHUB, text, FILE) == []
    for other in ("${{ Always() }}", "success () || github.actor == 'x'", "failure()"):
        assert refusals(tmp_path, GITHUB, text.replace(condition, other), FILE)


@pytest.mark.parametrize(
    ("name", "text"),
    [
        (GITHUB, github_text(SAFE_GITHUB._replace(wait="none", guard="absent"))),
        (GITLAB, gitlab_text(SAFE_GITLAB._replace(wait="none"))),
    ],
    ids=["github", "gitlab"],
)
def test_a_join_with_its_own_rest_step_needs_no_other_rest_job(
    tmp_path: Path, name: str, text: str
) -> None:
    assert refusals(tmp_path, name, text, FILE)
    first, rest = (
        ("      - env:\n", step(REST))
        if name == GITHUB
        else (f"    - {MERGE}\n", f"    - {REST}\n")
    )
    before, found, after = text.rpartition(first)
    assert found
    assert refusals(tmp_path, name, before + rest + found + after, FILE) == []
