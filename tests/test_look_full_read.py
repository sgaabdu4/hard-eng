"""Ship ready needs two clean look reads of each After image on the branch; a fix reopens only the images it changed."""

import hashlib
import json
from collections.abc import Callable
from pathlib import Path
from typing import cast

import pytest
import shipping
from conftest import commit, git
from test_look import (
    PNG,
    good_answer,
    install_agent,
    listed,
    look_project,
    make_images,
    next_head,
    run_look,
)
from test_look_findings_cover import answer as findings_answer
from test_shipping import _PR_URL, _UI_BODY, _UNDO, _check
from test_ui_quality import (
    measured_after,
    serve_attachments,
    sha_of,
    ship_setup,
    write_look,
)

project = pytest.fixture(look_project)


def passes_of(record: dict[str, object]) -> list[list[str]]:
    return [cast(list[str], item["passes"]) for item in listed(record, "images")]


def head_of(project: Path) -> str:
    return git(project, "rev-parse", "HEAD").strip()


def one_image_changed(tmp_path: Path, project: Path) -> tuple[list[Path], str, str]:
    """Two images read in one run, then the second one changed: the next run reads both and the changed one has one read. Returns the images, the first head and the second head."""
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 2)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", images)
    first = head_of(project)
    images[1].write_bytes(PNG + b"changed" * 4)
    (project / "notes.txt").write_text("the second screen changes\n")
    commit(project, "the second screen changes")
    install_agent(tmp_path, "claude", 2, good_answer(2))
    record = run_look(project, "claude", images)
    second = head_of(project)
    assert passes_of(record) == [[first, second], [second]]
    return images, first, second


def look_problem_at(
    project: Path, images: list[Path], head: str, point: str = ""
) -> str | None:
    import look
    import look_records
    import ui_proof

    after = [image.read_bytes() for image in images]
    wanted = {hashlib.sha256(data).hexdigest() for data in after}
    records = [
        record
        for record in look_records.records_for(project, head)
        if wanted <= {item["sha256"] for item in listed(record, "images")}
    ]
    block = look.block_text(records[0])
    return ui_proof.look_problem(project, head, block, after, "", "", point)


def test_ready_refuses_an_image_that_a_changing_fix_has_read_once(
    tmp_path: Path, project: Path
) -> None:
    images, _, second = one_image_changed(tmp_path, project)
    problem = look_problem_at(project, images, second)
    assert problem is not None
    assert "1 of 2 After images lack a second clean read" in problem
    assert "look <After images>" in problem and "--all" not in problem


def test_a_rerun_at_the_same_head_reads_only_the_image_with_one_read_and_ready_passes(
    tmp_path: Path, project: Path
) -> None:
    images, first, second = one_image_changed(tmp_path, project)
    log = unsent_log(tmp_path, 1, good_answer(1))
    record = run_look(project, "claude", images)
    assert json.loads(log.read_text())["files"] == ["image-1.png"]
    assert passes_of(record) == [[first, second], [second, second]]
    assert look_problem_at(project, images, second) is None


def unsent_log(tmp_path: Path, reads: int, answer: str) -> Path:
    """The log file of a fake reviewer that has not been run yet."""
    log = install_agent(tmp_path, "claude", reads, answer)
    log.unlink(missing_ok=True)
    return log


def read_two_in_one_run(tmp_path: Path, project: Path) -> list[Path]:
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 2)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", images)
    return images


def read_twice_at_one_head(tmp_path: Path, project: Path) -> list[Path]:
    images = read_two_in_one_run(tmp_path, project)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", images)
    return images


def test_look_all_at_a_clean_head_with_two_reads_sends_every_image(
    tmp_path: Path, project: Path
) -> None:
    images = read_twice_at_one_head(tmp_path, project)
    log = unsent_log(tmp_path, 2, good_answer(2))
    run_look(project, "claude", images, extra=["--all"])
    assert json.loads(log.read_text())["files"] == ["image-1.png", "image-2.png"]


def test_the_refusal_names_all_and_look_all_then_sends_every_image(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    import look

    images = read_twice_at_one_head(tmp_path, project)
    capsys.readouterr()
    log = unsent_log(tmp_path, 2, good_answer(2))
    assert look.look_command(project, ["--host", "claude", *map(str, images)]) == 0
    assert not log.exists()
    assert "To read every image again, add `--all`." in capsys.readouterr().out
    run_look(project, "claude", images, extra=["--all"])
    assert json.loads(log.read_text())["files"] == ["image-1.png", "image-2.png"]


def test_look_all_sends_every_image_even_when_each_has_two_reads(
    tmp_path: Path, project: Path
) -> None:
    images = read_twice_at_one_head(tmp_path, project)
    next_head(project)
    log = unsent_log(tmp_path, 2, good_answer(2))
    record = run_look(project, "claude", images)
    assert not log.exists()
    assert all("carried_from" in item for item in listed(record, "images"))
    next_head(project)
    run_look(project, "claude", images, extra=["--all"])
    assert json.loads(log.read_text())["files"] == ["image-1.png", "image-2.png"]


def test_a_later_head_that_changes_only_a_test_keeps_the_two_reads(
    tmp_path: Path, project: Path
) -> None:
    images = read_twice_at_one_head(tmp_path, project)
    head = head_of(project)
    (project / "tests").mkdir()
    (project / "tests/test_page.py").write_text("def test_page():\n    pass\n")
    later = commit(project, "a test changes").strip()
    assert later != head
    assert look_problem_at(project, images, later) is None


def test_a_first_clean_run_does_not_satisfy_ship_ready(
    tmp_path: Path, project: Path
) -> None:
    images = read_two_in_one_run(tmp_path, project)
    problem = look_problem_at(project, images, head_of(project))
    assert problem is not None
    assert "2 of 2 After images lack a second clean read" in problem


def test_a_second_run_at_the_same_head_satisfies_ship_ready(
    tmp_path: Path, project: Path
) -> None:
    images = read_twice_at_one_head(tmp_path, project)
    assert look_problem_at(project, images, head_of(project)) is None


def test_the_printed_step_gives_the_second_read_and_ship_ready_then_passes(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    images = read_two_in_one_run(tmp_path, project)
    head = head_of(project)
    printed = capsys.readouterr().out
    assert "2 of 2 images have fewer than two clean reads" in printed
    assert "Run `look` on the same images again." in printed
    assert look_problem_at(project, images, head) is not None
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", images)
    assert "fewer than two clean reads" not in capsys.readouterr().out
    assert look_problem_at(project, images, head) is None


def after_a_findings_run_and_a_fix(
    tmp_path: Path, project: Path
) -> tuple[dict[str, object], list[str]]:
    """Four images. Head 1 reads three of them clean. Head 2 reads all four and fails the second. Head 3 fixes the second image. Returns the record of head 3 and the three heads."""
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 4)
    install_agent(tmp_path, "claude", 3, good_answer(3))
    run_look(project, "claude", images[:3])
    heads = [head_of(project)]
    next_head(project)
    heads.append(head_of(project))
    fail = "image-2.png: the card is cramped"
    install_agent(tmp_path, "claude", 4, findings_answer(4, fail))
    assert run_look(project, "claude", images)["outcome"] == "findings"
    images[1].write_bytes(PNG + b"fixed" * 4)
    next_head(project)
    heads.append(head_of(project))
    gone = "Recheck R1: gone. image-1.png: the card has room now"
    clean = good_answer(2).replace("VERDICT: clean", f"{gone}\nVERDICT: clean")
    install_agent(tmp_path, "claude", 2, clean)
    return run_look(project, "claude", images), heads


def test_after_a_findings_run_a_fix_sends_the_changed_image_and_each_image_with_one_read(
    tmp_path: Path, project: Path
) -> None:
    record, (one, two, three) = after_a_findings_run_and_a_fix(tmp_path, project)
    sent = [item.get("carried_from") is None for item in listed(record, "images")]
    assert sent == [False, True, False, True]
    assert passes_of(record) == [[one, two], [three], [one, two], [two, three]]


def test_a_picture_that_fails_on_its_second_read_loses_its_passes(
    tmp_path: Path, project: Path
) -> None:
    images = read_two_in_one_run(tmp_path, project)
    first = head_of(project)
    next_head(project)
    fail = "image-1.png: the card is cramped"
    install_agent(tmp_path, "claude", 2, findings_answer(2, fail))
    record = run_look(project, "claude", images)
    assert record["outcome"] == "findings"
    assert passes_of(record) == [[], [first, head_of(project)]]
    assert look_problem_at(project, images, head_of(project)) is not None


def two_read_in_one_run_with_record(
    tmp_path: Path, project: Path
) -> tuple[list[Path], str, Path]:
    """Two images that one clean run read, the head of that run and the path of its record."""
    import look

    images = read_two_in_one_run(tmp_path, project)
    first = head_of(project)
    names = [hashlib.sha256(i.read_bytes()).hexdigest() for i in images]
    return images, first, look.record_path(project, first, names)


def test_an_old_format_record_counts_as_one_read(tmp_path: Path, project: Path) -> None:
    images, first, path = two_read_in_one_run_with_record(tmp_path, project)
    old = json.loads(path.read_text())
    for item in listed(old, "images"):
        del item["passes"]
    path.write_text(json.dumps(old))
    next_head(project)
    log = unsent_log(tmp_path, 2, good_answer(2))
    record = run_look(project, "claude", images)
    assert json.loads(log.read_text())["files"] == ["image-1.png", "image-2.png"]
    assert passes_of(record) == [[first, head_of(project)]] * 2


def test_a_findings_verdict_of_a_head_cannot_be_run_again(
    tmp_path: Path, project: Path
) -> None:
    import look

    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 2)
    fail = "image-2.png: the card is cramped"
    log = install_agent(tmp_path, "claude", 2, findings_answer(2, fail))
    assert run_look(project, "claude", images)["outcome"] == "findings"
    log.unlink()
    assert look.look_command(project, ["--host", "claude", *map(str, images)]) == 1
    assert (
        look.look_command(project, ["--host", "claude", "--all", *map(str, images)])
        == 1
    )
    assert not log.exists()


def write_policy(project: Path) -> None:
    """A shipping policy whose base branch is `main`."""
    policy = {
        "base": "main",
        "checks": ["build"],
        "ui_paths": [],
        "ci_seconds": 180,
        "pre_push_seconds": 180,
        "delivery": [],
    }
    gates: dict[str, object] = {
        "version": 1,
        "packages": [],
        "shared": [],
        "shipping": policy,
    }
    (project / "hard-eng.gates.json").write_text(json.dumps(gates))


def test_a_pass_at_the_branch_point_does_not_hold_an_image_back(
    tmp_path: Path, project: Path
) -> None:
    import look

    base = head_of(project)
    git(project, "update-ref", "refs/remotes/origin/main", base)
    write_policy(project)
    images = read_two_in_one_run(tmp_path, project)
    first = head_of(project)
    names = [hashlib.sha256(i.read_bytes()).hexdigest() for i in images]
    path = look.record_path(project, first, names)
    record = json.loads(path.read_text())
    for item in listed(record, "images"):
        item["passes"] = [base, first]
    path.write_text(json.dumps(record))
    next_head(project)
    log = unsent_log(tmp_path, 2, good_answer(2))
    run_look(project, "claude", images)
    assert json.loads(log.read_text())["files"] == ["image-1.png", "image-2.png"]


def test_counted_reads_are_those_on_the_branch_after_its_start(project: Path) -> None:
    import look_passes

    base = head_of(project)
    next_head(project)
    one = head_of(project)
    git(project, "checkout", "-q", "-b", "other", base)
    (project / "other.txt").write_text("a commit of another branch\n")
    other = commit(project, "other").strip()
    git(project, "checkout", "-q", "-")
    count = look_passes.counted
    assert count(project, one, base, [base, one, one, other, "0" * 40]) == 2
    assert count(project, one, "", [base, one]) == 2


def old_entry(**changes: object) -> dict[str, object]:
    return {"name": "image-1.png", "sha256": "1" * 64, "read": True} | changes


@pytest.mark.parametrize(
    ("entry", "outcome", "expected"),
    [
        (old_entry(), "clean", ["aaa"]),
        (old_entry(read=False), "clean", []),
        (old_entry(carried_from="bbb"), "clean", []),
        (old_entry(passes=["x", "y"]), "clean", ["x", "y"]),
        (old_entry(), "not done: image-2.png was not opened", []),
        (old_entry(), "findings", ["aaa"]),
        (old_entry(), "findings-on-this-image", []),
        (old_entry(), "findings-on-no-image", []),
    ],
)
def test_the_reads_of_an_entry_come_from_its_field_or_from_the_old_format(
    entry: dict[str, object], outcome: str, expected: list[str]
) -> None:
    import look_passes
    from plans import usability_rules

    fail = {
        "findings": "image-2.png: cramped",
        "findings-on-this-image": "image-1.png: cramped",
        "findings-on-no-image": "",
    }.get(outcome)
    rules = [f"{name}: Pass — ok" for name, _ in usability_rules()]
    if fail is not None:
        rules[0] = f"{rules[0].partition(':')[0]}: Fail — {fail} Fix: change it."
        outcome = "findings"
    other = old_entry(name="image-2.png", sha256="2" * 64)
    record: dict[str, object] = {
        "head": "aaa",
        "outcome": outcome,
        "images": [entry, other],
        "rules": rules,
    }
    assert look_passes.entry_passes(record, entry) == expected


def looked_pr(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    extra: Callable[[str, str, str], dict[str, object]],
) -> tuple[Path, str]:
    """A ready PR with two commits on its branch whose look record holds one After image with the entry that `extra(base, first, head)` returns; returns the root and the base commit."""
    import look

    fixture, fake = ship_setup(tmp_path, monkeypatch)
    root = fixture.root
    base = git(root, "rev-parse", "HEAD~1").strip()
    first = fixture.head
    git(root, "commit", "--allow-empty", "-qm", "second branch commit")
    head = git(root, "rev-parse", "HEAD").strip()
    fake.pulls[0]["head"] = {
        "ref": "feature/shipping",
        "sha": head,
        "repo": {"full_name": "acme/widget"},
    }
    fake.check_payload = [{"total_count": 1, "check_runs": [_check(head)]}]
    after = measured_after(root)
    entry = {
        "name": "image-1.png",
        "sha256": sha_of(after),
        "read": True,
        "read_at": "2026-11-17T10:00:01Z",
        **extra(base, first, head),
    }
    record = write_look(root, head, after, images=[entry])
    fake.pulls[0]["body"] = f"{_UI_BODY}\n{look.block_text(record)}\n{_UNDO}"
    serve_attachments(monkeypatch, after)
    return root, base


def test_ship_ready_refuses_a_record_that_only_reuses_an_earlier_verdict(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _ = looked_pr(
        tmp_path, monkeypatch, lambda _base, first, _head: {"carried_from": first}
    )
    with pytest.raises(
        shipping.ShippingError, match="1 of 1 After images lack a second"
    ):
        shipping.verify(root, root / "PLAN.md", _PR_URL, "ready")


def test_ship_ready_refuses_an_old_format_record_with_one_read(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _ = looked_pr(tmp_path, monkeypatch, lambda _base, _first, _head: {})
    with pytest.raises(
        shipping.ShippingError, match="1 of 1 After images lack a second"
    ):
        shipping.verify(root, root / "PLAN.md", _PR_URL, "ready")


def test_ship_ready_passes_when_two_runs_of_the_branch_read_the_image(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _ = looked_pr(
        tmp_path,
        monkeypatch,
        lambda _base, first, head: {"passes": [first, head]},
    )
    shipping.verify(root, root / "PLAN.md", _PR_URL, "ready")


def test_a_read_from_the_base_branch_is_not_a_read_on_this_branch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _ = looked_pr(
        tmp_path,
        monkeypatch,
        lambda base, _first, head: {"passes": [base, head]},
    )
    with pytest.raises(
        shipping.ShippingError, match="1 of 1 After images lack a second"
    ):
        shipping.verify(root, root / "PLAN.md", _PR_URL, "ready")


def test_the_refusal_keeps_the_plan_of_the_rejected_review(
    tmp_path: Path, project: Path
) -> None:
    import look_passes

    items = [{"sha256": "1" * 64, "carried_from": "2" * 40, "inputs": "k"}]
    backing: dict[str, object] = {"images": items, "plan": "features/x/PLAN.md"}
    problem = look_passes.two_reads_problem(project, "HEAD", backing, ["1" * 64], "")
    assert problem is not None
    assert "look --plan features/x/PLAN.md <After images>" in problem


def test_a_not_done_second_run_keeps_the_clean_record_of_the_head(
    tmp_path: Path, project: Path
) -> None:
    import look

    images, first, path = two_read_in_one_run_with_record(tmp_path, project)
    before = path.read_text()
    install_agent(tmp_path, "claude", 2, "no verdict line")
    assert look.look_command(project, ["--host", "claude", *map(str, images)]) == 1
    assert path.read_text() == before
    install_agent(tmp_path, "claude", 2, good_answer(2))
    record = run_look(project, "claude", images)
    assert passes_of(record) == [[first, first]] * 2
    assert look_problem_at(project, images, first) is None


def test_a_findings_run_that_names_no_image_clears_the_passes_of_each_image_it_sent(
    tmp_path: Path, project: Path
) -> None:
    images = read_two_in_one_run(tmp_path, project)
    next_head(project)
    unnamed = good_answer(2).replace("VERDICT: clean", "VERDICT: findings")
    install_agent(tmp_path, "claude", 2, unnamed)
    record = run_look(project, "claude", images)
    assert record["outcome"] == "findings"
    assert passes_of(record) == [[], []]
    next_head(project)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    record = run_look(project, "claude", images)
    assert passes_of(record) == [[head_of(project)]] * 2
    assert look_problem_at(project, images, head_of(project)) is not None


def two_branches(project: Path, count: int) -> tuple[list[Path], str]:
    """A base commit and `count` images; the project is then on branch `feat-a` with no commit of its own. Returns the images and the base."""
    (project / ".gitignore").write_text(".hard-eng/\n")
    base = commit(project, "inputs")
    images = make_images(project, count)
    git(project, "checkout", "-q", "-b", "feat-a")
    return images, base


def fail_on_branch_b(tmp_path: Path, project: Path, base: str, image: Path) -> None:
    """On a branch `feat-b` that holds none of the commits of `feat-a`, a run fails the image; the project is back on `feat-a` after it."""
    git(project, "checkout", "-q", "-b", "feat-b", base)
    (project / "b.txt").write_text("branch b\n")
    commit(project, "branch b")
    fail = "image-1.png: the card is cramped"
    install_agent(tmp_path, "claude", 1, findings_answer(1, fail))
    assert run_look(project, "claude", [image])["outcome"] == "findings"
    git(project, "checkout", "-q", "feat-a")


def test_a_findings_run_on_another_branch_does_not_clear_the_passes_of_this_branch(
    tmp_path: Path, project: Path
) -> None:
    images, base = two_branches(project, 1)
    next_head(project)
    one = head_of(project)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images)
    fail_on_branch_b(tmp_path, project, base, images[0])
    install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "claude", images)
    assert passes_of(record) == [[one, one]]


def read_first_image_twice(
    tmp_path: Path, project: Path, count: int
) -> tuple[list[Path], str, str]:
    """On `feat-a`, one commit and two clean reads of the first image. Returns the images, the base and that commit."""
    images, base = two_branches(project, count)
    next_head(project)
    for _ in range(2):
        install_agent(tmp_path, "claude", 1, good_answer(1))
        run_look(project, "claude", images[:1])
    return images, base, head_of(project)


def test_a_held_back_image_keeps_its_passes_when_another_branch_fails_it(
    tmp_path: Path, project: Path
) -> None:
    images, base, one = read_first_image_twice(tmp_path, project, 2)
    next_head(project)
    two = head_of(project)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    assert passes_of(run_look(project, "claude", images)) == [[one, one], [two]]
    fail_on_branch_b(tmp_path, project, base, images[0])
    install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "claude", images)
    assert passes_of(record) == [[one, one], [two, two]]


def test_a_head_on_the_base_branch_counts_every_read_in_its_history(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    import look

    write_policy(project)
    (project / ".gitignore").write_text(".hard-eng/\n")
    git(project, "update-ref", "refs/remotes/origin/main", commit(project, "inputs"))
    images = make_images(project, 2)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", images)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    capsys.readouterr()
    run_look(project, "claude", images)
    assert "fewer than two clean reads" not in capsys.readouterr().out
    log = unsent_log(tmp_path, 2, good_answer(2))
    assert look.look_command(project, ["--host", "claude", *map(str, images)]) == 0
    assert not log.exists()


def test_a_second_screen_with_one_read_does_not_reopen_a_screen_with_two_reads(
    tmp_path: Path, project: Path
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 5)
    screen_a, screen_b = images[:2], images[2:]
    for _ in range(2):
        install_agent(tmp_path, "claude", 2, good_answer(2))
        run_look(project, "claude", screen_a)
    next_head(project)
    install_agent(tmp_path, "claude", 3, good_answer(3))
    run_look(project, "claude", screen_b)
    next_head(project)
    log = unsent_log(tmp_path, 3, good_answer(3))
    record = run_look(project, "claude", images)
    assert json.loads(log.read_text())["files"] == [
        "image-1.png",
        "image-2.png",
        "image-3.png",
    ]
    sent = [item.get("carried_from") is None for item in listed(record, "images")]
    assert sent == [False, False, True, True, True]


def test_a_newer_record_of_another_branch_does_not_reopen_an_image_with_two_reads(
    tmp_path: Path, project: Path
) -> None:
    images, base, one = read_first_image_twice(tmp_path, project, 2)
    fail_on_branch_b(tmp_path, project, base, images[0])
    next_head(project)
    two = head_of(project)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "claude", images)
    sent = [item.get("carried_from") is None for item in listed(record, "images")]
    assert sent == [False, True]
    assert passes_of(record) == [[one, one], [two]]


def test_a_newer_record_of_another_branch_does_not_make_ship_ready_refuse_this_branch(
    tmp_path: Path, project: Path
) -> None:
    images, base, _ = read_first_image_twice(tmp_path, project, 1)
    fail_on_branch_b(tmp_path, project, base, images[0])
    next_head(project)
    assert look_problem_at(project, images, head_of(project)) is None


def two_reads_at_the_ship_point(
    tmp_path: Path, project: Path
) -> tuple[list[Path], str]:
    """Two images read twice at a commit that ship ready takes as the point of the branch, where `look` takes the older base of the policy. Returns the images and that commit."""
    write_policy(project)
    (project / ".gitignore").write_text(".hard-eng/\n")
    git(project, "update-ref", "refs/remotes/origin/main", commit(project, "inputs"))
    images = make_images(project, 2)
    next_head(project)
    point = head_of(project)
    for _ in range(2):
        install_agent(tmp_path, "claude", 2, good_answer(2))
        run_look(project, "claude", images)
    return images, point


def look_all_twice_until_ready_passes(
    tmp_path: Path, project: Path, images: list[Path], point: str
) -> None:
    """Ship ready names `look --all` while it refuses; two such runs satisfy it."""
    head = head_of(project)
    for _ in range(2):
        problem = look_problem_at(project, images, head, point)
        assert problem is not None
        assert "look --all <After images>" in problem
        install_agent(tmp_path, "claude", 2, good_answer(2))
        run_look(project, "claude", images, extra=["--all"])
    assert look_problem_at(project, images, head, point) is None


def test_ship_ready_names_look_all_when_look_counts_the_reads_that_ready_does_not(
    tmp_path: Path, project: Path
) -> None:
    images, point = two_reads_at_the_ship_point(tmp_path, project)
    next_head(project)
    look_all_twice_until_ready_passes(tmp_path, project, images, point)


def test_ship_ready_names_look_all_when_only_one_of_the_short_images_is_held_back(
    tmp_path: Path, project: Path
) -> None:
    images, point = two_reads_at_the_ship_point(tmp_path, project)
    images[1].write_bytes(PNG + b"changed" * 4)
    (project / "notes.txt").write_text("the second screen changes\n")
    commit(project, "the second screen changes")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images)
    look_all_twice_until_ready_passes(tmp_path, project, images, point)


def test_a_findings_record_cut_to_the_images_with_two_reads_still_holds_them_back(
    tmp_path: Path, project: Path
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 3)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images[:1])
    next_head(project)
    fail = "image-3.png: the card is cramped"
    install_agent(tmp_path, "claude", 3, findings_answer(3, fail))
    assert run_look(project, "claude", images)["outcome"] == "findings"
    next_head(project)
    log = unsent_log(tmp_path, 1, good_answer(1))
    record = run_look(project, "claude", images[:2])
    assert json.loads(log.read_text())["files"] == ["image-1.png"]
    sent = [item.get("carried_from") is None for item in listed(record, "images")]
    assert sent == [False, True]
