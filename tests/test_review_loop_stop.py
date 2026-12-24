"""What ends a change that goes round and round: the person's yes answers a point of taste, also a measured one (#1917), and the third round with findings says stop and ask (#1916, #1533)."""

from pathlib import Path

import look
import pytest
import ui_measure
from conftest import commit, git
from decision_lines import Decision, answered_names, read_line
from test_challenge_delta_round import run
from test_look import good_answer, install_agent, look_project, next_head, run_look
from test_look_ends import branch_off
from test_look_fail_fast import TOO_SMALL, capture_all, entries
from test_look_proof_kinds import captures

project = pytest.fixture(look_project)

WAYS = "Show the person each open point and ask which way to go"
DAY = "2026-12-01"
WIDTHS = (390, 768, 1280)
PAIR: dict[str, object] = {
    "rule": "competing-buttons",
    "at": "Buy now + Book a visit",
    "count": 2,
}
STAY = "`Buy now` and `Book a visit` stay `both filled` on `/home`"
OWN_WORDS = (
    f"Decision: {STAY} — the owner said "
    f'"keep Buy now and Book a visit both filled on /home" {DAY}'
)
ASKED = "Keep Buy now and Book a visit both filled on {route}?"


def keep(route: str = "/home", said: str = "yes", extra: str = "`both filled`") -> str:
    return (
        f"Decision: `Buy now` and `Book a visit` stay {extra} on `{route}` — asked "
        f'"{ASKED.format(route=route)}", the owner said "{said}" {DAY}'
    )


def told(choice: str, question: str) -> str:
    return f'Decision: {choice} — asked "{question}", the owner said "yes" {DAY}'


def parts(line: str) -> Decision:
    decision = read_line(line)
    assert decision is not None
    return decision


@pytest.mark.parametrize(
    ("route", "question", "names"),
    [
        ("/", "Keep Intro text centred on /?", {"intro text", "/"}),
        ("/", "Keep Intro text centred on `/`?", {"intro text", "/"}),
        ("/", "Keep Intro text centred on the start page?", set[str]()),
        ("/", "Keep Intro text centred on /pricing?", set[str]()),
        ("/", "Keep Intro text centred and/or left?", set[str]()),
        ("/", "Keep Intro text / the picture centred?", set[str]()),
        ("/", "Keep Intro text centred, shown 24 / 7?", set[str]()),
        ("/", "Keep Intro text centred, on / off?", set[str]()),
        ("/", "On page / and /pricing, keep Intro text centred?", {"intro text", "/"}),
        ("/pricing", "Keep Intro text centred on /pricing?", {"intro text", "pricing"}),
        ("/pricing", "Keep Intro text centred on /?", set[str]()),
    ],
)
def test_a_decision_line_can_name_the_start_page(
    route: str, question: str, names: set[str]
) -> None:
    line = f'Decision: `Intro text` stays centred on `{route}` — asked "{question}", the owner said "yes" {DAY}'
    assert answered_names(parts(line)) == names


def test_a_refused_start_page_question_answers_nothing() -> None:
    line = f'Decision: `Intro text` stays centred on `/` — asked "Keep Intro text centred on /?", the owner said "no" {DAY}'
    assert answered_names(parts(line)) == frozenset()


def write_plan(project: Path, line: str) -> None:
    plan = project / "features/home/PLAN.md"
    plan.parent.mkdir(parents=True, exist_ok=True)
    plan.write_text(f"# Home\n\n## ux_reference\n\n{line}\n")
    commit(project, "plan")


def measured(
    project: Path, found: list[dict[str, object]], route: str = "/home"
) -> list[Path]:
    images = captures(project)
    for image, width in zip(images, WIDTHS, strict=True):
        ui_measure.write_record(project, image, width, found, route)
    return images


CASES: dict[str, tuple[str, list[dict[str, object]], str, bool]] = {
    "the yes names both, the fill and the page": (keep(), [PAIR], "/home", True),
    "start page": (keep("/"), [PAIR], "/", True),
    "no line": ("", [PAIR], "/home", False),
    "the person said no": (keep(said="no"), [PAIR], "/home", False),
    "another page": (keep("/pricing"), [PAIR], "/home", False),
    "nothing about the fill": (keep(extra="side by side"), [PAIR], "/home", False),
    "only one of them filled": (
        told(
            "`Buy now` is `filled` and `Book a visit` is outlined on `/home`",
            "Make Buy now filled and Book a visit outlined on /home?",
        ),
        [PAIR],
        "/home",
        False,
    ),
    "a question that refuses it": (
        told(
            "`Buy now` and `Book a visit` no longer `both filled` on `/home`",
            "Should Buy now and Book a visit not be both filled on /home?",
        ),
        [PAIR],
        "/home",
        False,
    ),
    "a slash that is no page": (
        told(
            "`Buy now` and `Book a visit` stay `both filled` on `/`",
            "Keep Buy now / Book a visit both filled?",
        ),
        [PAIR],
        "/",
        False,
    ),
    "a word that only sounds like the page": (
        told(
            "`Buy now` and `Book a visit` stay `both filled` on `/home`",
            "Keep Buy now and Book a visit both filled at home?",
        ),
        [PAIR],
        "/home",
        False,
    ),
    "the person's own words": (
        OWN_WORDS,
        [PAIR],
        "/home",
        True,
    ),
    "three buttons": (
        told(
            "`Buy now`, `Book a visit` and `Call us` stay `all filled` on `/home`",
            "Keep Buy now, Book a visit and Call us all filled on /home?",
        ),
        [{**PAIR, "at": "Buy now + Book a visit + Call us", "count": 3}],
        "/home",
        True,
    ),
    "two buttons of one name, another pair approved": (
        keep(),
        [{**PAIR, "at": "Buy now + Buy now"}],
        "/home",
        False,
    ),
    "two buttons of one name": (
        told(
            "the two `Buy now` buttons stay `both filled` on `/home`",
            "Keep the two Buy now buttons both filled on /home?",
        ),
        [{**PAIR, "at": "Buy now + Buy now"}],
        "/home",
        True,
    ),
    "a third button": (
        keep(),
        [{**PAIR, "at": "Buy now + Book a visit + Call us", "count": 3}],
        "/home",
        False,
    ),
    "a fault about harm beside it": (
        keep(),
        [PAIR, {"rule": "contrast", "at": "Buy now"}],
        "/home",
        False,
    ),
    "another rule about the same buttons": (
        keep(),
        [{**PAIR, "rule": "unequal-buttons"}],
        "/home",
        False,
    ),
}


@pytest.mark.parametrize("case", CASES)
def test_the_persons_yes_keeps_two_filled_buttons(
    tmp_path: Path, project: Path, case: str
) -> None:
    from ui_proof import measured_problem

    line, found, route, kept = CASES[case]
    point = branch_off(project)
    write_plan(project, line)
    images = measured(project, found, route)
    install_agent(tmp_path, "claude", 3, good_answer(3))
    record = run_look(project, "codex", images)
    assert (record["outcome"] == "clean") is kept
    assert all(item["read"] is kept for item in entries(record).values())
    head = git(project, "rev-parse", "HEAD")
    after = [image.read_bytes() for image in images]
    problem = measured_problem(project, head, after, (route,), point)
    assert (problem is None) is kept
    if not kept and any(item["rule"] == "competing-buttons" for item in found):
        asks = "`both filled`" in str(problem) and "keep the approved design" in str(
            problem
        )
        assert asks is (case != "a fault about harm beside it")


def test_the_result_of_a_kept_pair_names_the_decision(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    branch_off(project)
    write_plan(project, keep())
    images = measured(project, [PAIR])
    install_agent(tmp_path, "claude", 3, good_answer(3))
    run_look(project, "codex", images)
    assert "a Decision line of the plan answers them" in capsys.readouterr().out


def test_the_design_document_wins_over_a_general_taste_rule() -> None:
    prompt = look.prompt_for(["image-1.png"], "# Design\n\nHeadings are centred.\n")
    assert "replaces what the Hierarchy and Alignment rules above say" in prompt
    assert "never a rule about contrast" in prompt
    assert "replaces what the Hierarchy" not in look.prompt_for(["image-1.png"])


def test_look_says_stop_at_the_third_commit_with_findings(
    project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    images = captures(project)
    capture_all(project, images, TOO_SMALL)
    run_look(project, "codex", images)
    branch_off(project)
    for number in range(1, 5):
        next_head(project)
        capture_all(project, images, TOO_SMALL)
        capsys.readouterr()
        assert run_look(project, "codex", images)["outcome"] == "findings"
        shown = capsys.readouterr().out
        assert (f"Stop: {number} look rounds" in shown) is (number >= 3)
        assert (WAYS in shown) is (number >= 3)
        if number >= 3:
            assert shown.index("Stop: ") < shown.index("Fix every counted Fail")


def test_a_clean_look_says_what_a_further_edit_costs(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    images = captures(project)
    install_agent(tmp_path, "claude", 3, good_answer(3))
    run_look(project, "codex", images)
    assert "makes these pictures, this record and a finished review out of date" in (
        capsys.readouterr().out
    )


def test_challenge_says_stop_at_the_third_round_with_findings(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setenv("CLAUDECODE", "1")
    (branch / "src").mkdir()
    for number in range(1, 5):
        (branch / "src/a.py").write_text(f"value = {number}\n")
        run(
            branch,
            tmp_path,
            f"change {number}",
            "src/a.py:1 must fix the value\nVERDICT: findings",
        )
        shown = capsys.readouterr().out
        assert (f"Stop: {number} review rounds" in shown) is (number >= 3)
    (branch / "src/a.py").write_text("value = 9\n")
    run(branch, tmp_path, "change 9", "VERDICT: clean")
    assert WAYS not in capsys.readouterr().out


def test_a_worth_fixing_point_says_what_a_repair_costs() -> None:
    from challenge import NOT_BLOCKING

    assert "A repair now makes this review" in NOT_BLOCKING
