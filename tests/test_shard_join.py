"""The join of a split workflow accepts another pin in the two lines that setup writes, and no other difference."""

from collections.abc import Callable
from pathlib import Path

import pytest
import shards
import yaml
from conftest import SOURCE
from test_shard_workflow import generated, suite_config

FIRST, SECOND = "1" * 40, "2" * 40
UPLOAD_USES = f"        uses: {shards.UPLOAD}\n"
DOWNLOAD_USES = f"      - uses: {shards.DOWNLOAD}\n"
SHARD_STEP = "      - name: Keep the shard reports\n"
FALLOW_STEP = shards.FALLOW_STEP


def pin(action: str, commit: str = FIRST, version: str = "1.2.3") -> str:
    return f"{action}@{commit} # v{version}"


UP, DOWN = "actions/upload-artifact", "actions/download-artifact"
FORK = "fork-actions/upload-artifact"


def split_form(tmp_path: Path, shared: str = "") -> str:
    """The generated split form of a workflow whose one job has this shared text before its last step."""
    one = generated(tmp_path, SOURCE, suite_config(None))
    assert one.count(FALLOW_STEP) == 1
    return shards.split_test_shards(
        suite_config(3), one.replace(FALLOW_STEP, shared + FALLOW_STEP)
    )


def change_after(text: str, start: str, old: str, new: str) -> str:
    """Change the first `old` that follows the last `start`."""
    head, found, tail = text.rpartition(start)
    assert found and old in tail
    return head + found + tail.replace(old, new, 1)


def shard_uses(text: str, line: str) -> str:
    return change_after(text, SHARD_STEP, UPLOAD_USES, line)


def gate_uses(text: str, line: str) -> str:
    return change_after(text, shards.HEADER, DOWNLOAD_USES, line)


def joined(text: str) -> str:
    return shards.split_test_shards(suite_config(None), text)


@pytest.mark.parametrize(
    ("upload", "download"),
    [
        (pin(UP), pin(DOWN)),
        (pin(UP), shards.DOWNLOAD),
        (shards.UPLOAD, pin(DOWN)),
        (pin(UP, FIRST, "7.0.1"), pin(DOWN, SECOND, "10.20.30")),
        (shards.UPLOAD, shards.DOWNLOAD),
    ],
)
@pytest.mark.parametrize(
    "shared",
    [
        "",
        f"      - name: Keep more\n        uses: {pin(UP, SECOND)}\n",
        f"      - name: Read more\n        uses: {pin(DOWN, SECOND)}\n",
    ],
    ids=["generated", "own-upload-step", "own-download-step"],
)
def test_other_pins_in_the_two_generated_lines_join_to_the_same_workflow(
    tmp_path: Path, shared: str, upload: str, download: str
) -> None:
    split = split_form(tmp_path, shared)
    changed = shard_uses(split, f"        uses: {upload}\n")
    changed = gate_uses(changed, f"      - uses: {download}\n")
    one = joined(split)
    assert shards.JOB_NAME.findall(one.partition("\njobs:\n")[2]) == ["hard-eng"]
    assert joined(changed) == one


SHARED = {
    "fork-version": (
        f"        uses: {pin(FORK)}\n",
        f"        uses: {pin(FORK, SECOND, '2.0.0')}\n",
    ),
    "fork-bare": (f"        uses: {pin(FORK)}\n", f"        uses: {FORK}\n"),
    "third-upload": (
        f"        uses: {pin(UP)}\n",
        f"        uses: {pin(UP, SECOND)}\n",
    ),
    "third-upload-present-pin": (f"        uses: {pin(UP)}\n", UPLOAD_USES),
    "third-download": (
        f"        uses: {pin(DOWN)}\n",
        f"        uses: {pin(DOWN, SECOND)}\n",
    ),
    "run-text": (
        f"        run: echo {pin(UP)}\n",
        f"        run: echo {pin(UP, SECOND)}\n",
    ),
    "run-text-download": (
        f"        run: echo {pin(DOWN)}\n",
        f"        run: echo {pin(DOWN, SECOND)}\n",
    ),
    "run-text-bare": (f"        run: echo {pin(UP)}\n", f"        run: echo {UP}\n"),
    "with-text": (
        f"        with: {{a: '{pin(UP)}'}}\n",
        f"        with: {{a: '{pin(UP, SECOND)}'}}\n",
    ),
    "name-text": (
        f"        run: x\n      - name: '{pin(UP)}'\n",
        f"        run: x\n      - name: '{pin(UP, SECOND)}'\n",
    ),
    "comment": (f"        # {pin(UP)}\n", f"        # {pin(UP, SECOND)}\n"),
    "comment-bare": (f"        # {pin(UP)}\n", f"        # {UP}\n"),
}


@pytest.mark.parametrize("others", [False, True], ids=["present-pins", "other-pins"])
@pytest.mark.parametrize("case", SHARED)
def test_a_shared_step_that_differs_in_the_tests_job_stops_the_join(
    tmp_path: Path, case: str, others: bool
) -> None:
    old, new = SHARED[case]
    step = "      - name: Shared step\n"
    split = split_form(tmp_path, step + old)
    assert split.count(step + old) == 2
    changed = change_after(split, "\n  tests:\n", old, new)
    if others:
        changed = shard_uses(changed, f"        uses: {pin(UP)}\n")
        changed = gate_uses(changed, f"      - uses: {pin(DOWN)}\n")
    assert joined(changed) == changed


UPLOADS = {
    "bare": UP,
    "tag": f"{UP}@v7",
    "branch": f"{UP}@main",
    "short-commit": f"{UP}@{'1' * 39} # v1.2.3",
    "long-commit": f"{UP}@{'1' * 41} # v1.2.3",
    "capital-commit": f"{UP}@{'A' * 40} # v1.2.3",
    "no-comment": f"{UP}@{FIRST}",
    "short-version": f"{UP}@{FIRST} # v1.2",
    "long-version": f"{UP}@{FIRST} # v1.2.3.4",
    "no-v": f"{UP}@{FIRST} # 1.2.3",
    "other-digits": f"{UP}@{FIRST} # v1.2.\u0663",
    "text-after": f"{pin(UP)} kept",
    "space-after": f"{pin(UP)} ",
    "quoted": f'"{UP}@{FIRST}" # v1.2.3',
    "fork": pin(FORK),
    "path": pin(f"{UP}/merge"),
    "other-action": pin("actions/cache"),
    "other-artifact-action": pin(DOWN),
}
DOWNLOADS = {
    "bare": DOWN,
    "tag": f"{DOWN}@v8",
    "branch": f"{DOWN}@main",
    "no-comment": f"{DOWN}@{FIRST}",
    "fork": pin("fork-actions/download-artifact"),
    "other-artifact-action": pin(UP),
}


TESTS_JOB = "\n  tests:\n"
CHANGES: dict[str, Callable[[str], str]] = {
    "fallow-pin": lambda split: change_after(
        split, FALLOW_STEP, UPLOAD_USES, f"        uses: {pin(UP)}\n"
    ),
    "fallow-bare": lambda split: change_after(
        split, FALLOW_STEP, UPLOAD_USES, f"        uses: {UP}\n"
    ),
    "upload-indent": lambda split: shard_uses(split, f"         uses: {pin(UP)}\n"),
    "upload-key": lambda split: shard_uses(split, f"        use: {pin(UP)}\n"),
    "upload-as-item": lambda split: shard_uses(split, f"      - uses: {pin(UP)}\n"),
    "download-indent": lambda split: gate_uses(split, f"        uses: {pin(DOWN)}\n"),
    "with": lambda split: split.replace("retention-days: 1\n", "retention-days: 5\n"),
    "extra-step": lambda split: change_after(
        split, TESTS_JOB, SHARD_STEP, "      - run: echo more\n" + SHARD_STEP
    ),
    "extra-last-step": lambda split: split + "      - run: echo more\n",
    "extra-job": lambda split: split + "\n  extra:\n    runs-on: x\n",
}


@pytest.mark.parametrize(
    ("place", "value"),
    [
        *[
            pytest.param(shard_uses, UPLOADS[name], id=f"upload-{name}")
            for name in UPLOADS
        ],
        *[
            pytest.param(gate_uses, DOWNLOADS[name], id=f"download-{name}")
            for name in DOWNLOADS
        ],
    ],
)
def test_a_value_that_is_no_pin_of_its_place_stops_the_join(
    tmp_path: Path, place: Callable[[str, str], str], value: str
) -> None:
    indent = "        " if place is shard_uses else "      - "
    changed = place(split_form(tmp_path), f"{indent}uses: {value}\n")
    assert joined(changed) == changed


@pytest.mark.parametrize("others", [False, True], ids=["present-pins", "other-pins"])
@pytest.mark.parametrize("case", CHANGES)
def test_a_difference_outside_the_two_generated_pins_stops_the_join(
    tmp_path: Path, case: str, others: bool
) -> None:
    split = split_form(tmp_path)
    changed = CHANGES[case](split)
    assert changed != split
    if others and not case.startswith("upload"):
        changed = shard_uses(changed, f"        uses: {pin(UP)}\n")
    if others and not case.startswith("download"):
        changed = gate_uses(changed, f"      - uses: {pin(DOWN)}\n")
    assert joined(changed) == changed


PROOF_STEP = shards.UPLOAD_STEP.replace("${{ matrix.shard }}", "rest")


def older_split_form(tmp_path: Path) -> str:
    """The split form that a project has from a release whose checks job sends no proof."""
    split = split_form(tmp_path)
    assert split.count(PROOF_STEP) == 1
    return split.replace(PROOF_STEP, "")


def test_the_checks_job_sends_its_proof_where_the_join_reads_it(tmp_path: Path) -> None:
    jobs = yaml.safe_load(split_form(tmp_path))["jobs"]
    *before, step, fallow = jobs["checks"]["steps"]
    assert any(" --shard rest" in each.get("run", "") for each in before)
    assert fallow["name"] == "Keep the Fallow report of a failed check"
    assert step["uses"] == jobs["tests"]["steps"][-1]["uses"]
    assert step["with"]["name"] == "hard-eng-shard-rest"
    assert step["with"]["path"] == "coverage/shards"
    assert step["with"]["if-no-files-found"] == "ignore"
    assert "if" not in step
    download = jobs["hard-eng"]["steps"][1]["with"]
    assert download["pattern"] == "hard-eng-shard-*"
    assert download["path"] == step["with"]["path"]


def test_an_older_split_workflow_stays_as_it_is_and_still_joins(tmp_path: Path) -> None:
    older = older_split_form(tmp_path)
    assert shards.split_test_shards(suite_config(3), older) == older
    assert joined(older) == joined(split_form(tmp_path))
    other = gate_uses(older, f"      - uses: {pin(DOWN)}\n")
    other = shard_uses(other, f"        uses: {pin(UP)}\n")
    assert joined(other) == joined(older)


def test_another_pin_in_the_proof_step_alone_still_joins(tmp_path: Path) -> None:
    split = split_form(tmp_path)
    other = split.replace(PROOF_STEP, PROOF_STEP.replace(shards.UPLOAD, pin(UP)))
    assert other != split
    assert joined(other) == joined(split)


@pytest.mark.parametrize(
    "added",
    [
        "          include-hidden-files: true\n",
        "        if: always()\n",
        "        continue-on-error: true\n",
        "          compression-level: 0\n",
    ],
)
def test_a_line_added_to_the_proof_step_stops_the_join(
    tmp_path: Path, added: str
) -> None:
    split = split_form(tmp_path)
    changed = split.replace(PROOF_STEP, PROOF_STEP + added)
    assert changed != split
    assert joined(changed) == changed
    assert PROOF_STEP not in joined(split)


def test_a_changed_proof_step_stops_the_join(tmp_path: Path) -> None:
    split = split_form(tmp_path)
    changed = split.replace(
        "          name: hard-eng-shard-rest\n", "          name: hard-eng-shard-own\n"
    )
    assert changed != split
    assert joined(changed) == changed
