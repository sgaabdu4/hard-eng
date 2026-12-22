"""Small sharded workflows where one job runs the rest gates and the merge itself, one for each cell of its table."""

from itertools import product
from typing import NamedTuple

from join_forms import (
    CHECK,
    DOCS,
    GITLAB_CONDITION,
    NOT_CANCELLED,
    REST,
    SAFE_GITHUB,
    SAFE_GITLAB,
    github_text,
    gitlab_text,
    step,
)

MERGE = f"{CHECK} --shard merge"


class OwnCell(NamedTuple):
    rest: str
    order: str
    merge_if: str
    between: str
    job: str


GITHUB_OWN_REST = {
    "covers": step(REST),
    "whole": step(CHECK),
    "paired": step(REST, f"{DOCS} == 'true'") + step(REST, f"{DOCS} != 'true'"),
    "unpaired": step(REST, f"{DOCS} != 'true'"),
    "may-fail": step(REST).replace("- env", "- continue-on-error: true\n        env"),
}
MERGE_IF = {
    "none": "",
    "docs-only": f"{DOCS} != 'true'",
    "any-result": "${{ !cancelled() }}",
    "always": "always()",
}
BETWEEN = {
    "nothing": "",
    "plain": "      - run: echo built\n",
    "other-condition": "      - if: needs.parts.result == 'success'\n        run: echo built\n",
    "any-result": "      - if: always()\n        run: echo built\n",
}
OWN_JOB = {
    "any-result": f"    needs: parts\n{NOT_CANCELLED}",
    "skipped": "    needs: parts\n",
    "no-needs": "",
}


def github_own_text(cell: OwnCell) -> str:
    rest, merge = GITHUB_OWN_REST[cell.rest], step(MERGE, MERGE_IF[cell.merge_if])
    steps = {
        "before": rest + BETWEEN[cell.between] + merge,
        "after": merge + BETWEEN[cell.between] + rest,
        "same-step": merge.replace(
            MERGE, f"{CHECK if cell.rest == 'whole' else REST} && {MERGE}"
        ),
    }[cell.order]
    others = github_text(SAFE_GITHUB._replace(rest="absent")).partition("  join:\n")[0]
    return f"{others}  join:\n    runs-on: x\n{OWN_JOB[cell.job]}    steps:\n{steps}"


GITLAB_OWN_REST = {"covers": REST, "whole": CHECK, "ignored": f"{REST} || true"}


def gitlab_own_text(cell: OwnCell) -> str:
    rest = GITLAB_OWN_REST[cell.rest]
    script = {
        "before": f"    - {rest}\n{BETWEEN_LINE[cell.between]}    - {MERGE}\n",
        "after": f"    - {MERGE}\n{BETWEEN_LINE[cell.between]}    - {rest}\n",
        "same-line": f"    - {rest} && {MERGE}\n",
    }[cell.order]
    text = gitlab_text(
        SAFE_GITLAB._replace(wait="none", rest="absent", condition=cell.merge_if)
    )
    line = f"    - {MERGE}\n"
    assert text.endswith(f"  script:\n{line}")
    text = text.removesuffix(line) + script
    if cell.job == "may-fail":
        text = text.replace("join:\n", "join:\n  allow_failure: true\n")
    if cell.job == "by-stage":
        text = text.replace("  needs: [parts]\n", "")
    return text


BETWEEN_LINE = {"nothing": "", "plain": "    - echo built\n"}
OWN_GITHUB_CELLS = [
    *(
        OwnCell(rest, "before", *facts)
        for rest, *facts in product(GITHUB_OWN_REST, MERGE_IF, BETWEEN, OWN_JOB)
    ),
    *(
        OwnCell(rest, "after", merge_if, "nothing", job)
        for rest, merge_if, job in product(GITHUB_OWN_REST, MERGE_IF, OWN_JOB)
    ),
    *(
        OwnCell(rest, "same-step", merge_if, "nothing", job)
        for rest, merge_if, job in product(("covers", "whole"), MERGE_IF, OWN_JOB)
    ),
]
OWN_GITLAB_CELLS = [
    OwnCell(rest, order, condition, between, job)
    for rest, order, condition, between, job in product(
        GITLAB_OWN_REST,
        ("before", "after", "same-line"),
        GITLAB_CONDITION,
        BETWEEN_LINE,
        ("needs-tests", "by-stage", "may-fail"),
    )
    if order != "same-line" or between == "nothing"
]
