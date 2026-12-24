"""A Swift workflow that a person splits by hand, as the printed shard note says, is accepted when its join cannot end green without the check of each language."""

import json
from pathlib import Path
from typing import cast

import pytest
import yaml
from ci_setup import adapt_ci
from conftest import SOURCE, WORKFLOW_TEMPLATE, git
from gate_config import GateConfig
from join_forms import (
    CHECK,
    FILE,
    GITHUB,
    GITLAB,
    SAFE_GITHUB,
    SAFE_GITLAB,
    gates,
    github_text,
    gitlab_text,
    refusals,
    step,
)

APPLE_IF = "    if: ${{ needs.impact.outputs.apple != 'false' }}\n"
BLOCK_NAME = "      - name: Require every check job to pass\n"
SWIFT_GUARD = "- {if: needs.impact.result != 'success' || needs.apple.result != 'success' && needs.apple.result != 'skipped', run: exit 1}"
FIRST_STEP = "add this as the first step of job `hard-eng`: "
UNPROVEN = f"{GITHUB}:1 job `hard-eng` does not prove that it ends green only after a successful `check --shard rest` of the same run: "


def swift_split(root: Path) -> str:
    """The workflow that setup writes for a project with a Swift package, then split by hand into numbered test jobs and a join."""
    git(root, "init", "-q", "-b", "main")
    config = json.loads(gates("local", "github", sharded=False))
    config["packages"] = [{"path": "ios", "language": "swift", "checks": []}]
    path = root / GITHUB
    path.parent.mkdir(parents=True)
    path.write_text(WORKFLOW_TEMPLATE.read_text())
    changes: dict[str, str] = {}
    adapt_ci(root, SOURCE, cast(GateConfig, config), changes)
    text = changes[GITHUB]
    linux = f"{CHECK} --skip-language swift".partition(" ")[2]
    assert text.count(linux) == 2
    tests = (
        "  tests:\n    runs-on: x\n    strategy:\n      matrix:\n        shard: [1, 2]\n"
        "    steps:\n" + step(f'{CHECK} --shard "$SHARD"')
    )
    text = text.replace(linux, f"{linux} --shard rest")
    text = text.replace(
        "needs: [impact, linux, apple]", "needs: [impact, linux, apple, tests]"
    ).replace("  hard-eng:\n", f"{tests}  hard-eng:\n", 1)
    return text.rstrip("\n") + "\n" + step(f"{CHECK} --shard merge")


def without_block(text: str, instead: str = "") -> str:
    """The split with the generated guard step of its join taken out."""
    before, found, after = text.partition(BLOCK_NAME)
    assert found
    return before + instead + after[after.index("      - env:\n") :]


def test_the_split_that_the_shard_note_asks_for_is_accepted(tmp_path: Path) -> None:
    text = swift_split(tmp_path)
    assert APPLE_IF in text
    assert refusals(tmp_path, GITHUB, text, FILE) == []


@pytest.mark.parametrize(
    "guards",
    [
        "      - {if: needs.linux.result != 'success', run: exit 1}\n      "
        + SWIFT_GUARD
        + "\n",
        "".join(
            f"      - {{if: needs.{job}.result != 'success', run: exit 1}}\n"
            for job in ("linux", "apple")
        ),
    ],
    ids=["a-skipped-swift-job-passes", "a-skipped-swift-job-stops-the-join"],
)
def test_a_swift_split_with_one_line_guards_is_accepted(
    tmp_path: Path, guards: str
) -> None:
    text = without_block(swift_split(tmp_path), guards)
    assert refusals(tmp_path, GITHUB, text, FILE) == []


@pytest.mark.parametrize(
    ("old", "new"),
    [
        ('"$LINUX" = success', '"$LINUX" != failure'),
        ("IMPACT: ${{ needs.impact.result }}", "IMPACT: success"),
        ("APPLE: ${{ needs.apple.result }}", "APPLE: success"),
        ("LINUX: ${{ needs.linux.result }}", "LINUX: ${{ needs.tests.result }}"),
        ('"$APPLE" = skipped ]; }\n', '"$APPLE" = skipped ]; }\n          echo ok\n'),
    ],
    ids=[
        "a-weaker-test",
        "the-impact-job-is-not-read",
        "the-swift-job-is-not-read",
        "another-job-is-read",
        "a-line-after-the-test",
    ],
)
def test_a_changed_guard_block_is_refused(tmp_path: Path, old: str, new: str) -> None:
    """The last line of the block gives the step its result, so a line after it hides a failure."""
    text = swift_split(tmp_path)
    assert text.count(old) == 1
    said = refusals(tmp_path, GITHUB, text.replace(old, new), FILE)
    assert len(said) == 1
    assert said[0].startswith(UNPROVEN)


def test_the_printed_edits_of_a_swift_split_give_a_pass(tmp_path: Path) -> None:
    text = without_block(swift_split(tmp_path)).replace(
        "needs: [impact, linux, apple, tests]", "needs: [linux, tests]"
    )
    linux = "- {if: needs.linux.result != 'success', run: exit 1}"
    needs = "needs: [linux, tests, impact, apple]"
    assert refusals(tmp_path, GITHUB, text, FILE) == [
        f"{UNPROVEN}(1) set `{needs}` in job `hard-eng`, (2) {FIRST_STEP}`{linux}`, (3) {FIRST_STEP}`{SWIFT_GUARD}`"
    ]
    head, _, join = text.rpartition("  hard-eng:\n")
    join = join.replace("needs: [linux, tests]", needs).replace(
        "    steps:\n", f"    steps:\n      {SWIFT_GUARD}\n      {linux}\n"
    )
    assert refusals(tmp_path, GITHUB, f"{head}  hard-eng:\n{join}", FILE) == []


@pytest.mark.parametrize(
    ("old", "new"),
    [
        ("--only-language swift", "--only-language dart"),
        (APPLE_IF, "    if: ${{ needs.impact.outputs.apple == 'true' }}\n"),
    ],
    ids=["another-language", "another-condition"],
)
def test_a_swift_job_in_another_form_is_no_language_part(
    tmp_path: Path, old: str, new: str
) -> None:
    text = swift_split(tmp_path)
    assert old in text
    assert refusals(tmp_path, GITHUB, text.replace(old, new), FILE)


@pytest.mark.parametrize(
    "guard",
    [
        "- {if: \"${{ needs.checks.result != 'success' }}\", run: exit 1}",
        "- {id: guard, timeout-minutes: 1, if: needs.checks.result != 'success', run: exit 1}",
        '- id: guard\n        run: test "${{ needs.checks.result }}" = success',
    ],
)
def test_a_guard_may_have_an_id_a_time_limit_and_expression_marks(
    tmp_path: Path, guard: str
) -> None:
    text = github_text(SAFE_GITHUB._replace(guard="one-line"))
    line = "- {if: needs.checks.result != 'success', run: exit 1}"
    assert text.count(line) == 1
    assert refusals(tmp_path, GITHUB, text.replace(line, guard), FILE) == []


@pytest.mark.parametrize("mapping", [False, True])
@pytest.mark.parametrize("job", ["rest: all", "checks #1", "yes", "1.0", "rest checks"])
def test_a_job_name_that_needs_quotes_has_them_in_the_printed_edit(
    tmp_path: Path, job: str, *, mapping: bool
) -> None:
    """The edit is put in the file as it is printed, and the file then passes."""
    old = "  needs: [parts]\n"
    listed = "  needs:\n    - job: parts\n      artifacts: true\n"
    text = gitlab_text(SAFE_GITLAB._replace(wait="none"))
    assert text.count("\nchecks:\n") + text.startswith("checks:\n") == 1
    text = text.replace("checks:\n", f"{json.dumps(job)}:\n", 1)
    assert text.count(old) == 1
    text = text.replace(old, listed if mapping else old)
    said = refusals(tmp_path, GITLAB, text, FILE)
    assert len(said) == 1
    edit = said[0].rpartition(": add `" if mapping else ": set `")[2].partition("`")[0]
    fixed = (
        text.replace(listed, f"{listed}    {edit}\n")
        if mapping
        else text.replace(old, f"  {edit}\n")
    )
    assert job in str(yaml.safe_load(fixed)["join"]["needs"])
    assert refusals(tmp_path, GITLAB, fixed, FILE) == []
