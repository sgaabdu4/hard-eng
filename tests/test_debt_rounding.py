"""A debt schedule rounds its allowed lines up, so a small schedule is not due in full on its first PR."""

from collections import Counter

import debt
import pytest

import debt_schedule


def allowed_per_pr(total: int) -> list[int]:
    return [debt.Record({}, {}, [(total, prs)]).allowed() for prs in range(1, 11)]


@pytest.mark.parametrize(
    ("total", "allowed"),
    [(1, [1] * 9 + [0]), (2, [2, 2, 2, 2, 1, 1, 1, 1, 1, 0])],
)
def test_a_schedule_under_ten_lines_rounds_each_quota_up(
    total: int, allowed: list[int]
) -> None:
    assert allowed_per_pr(total) == allowed


def test_a_one_line_schedule_is_allowed_for_nine_prs_and_empty_at_the_tenth() -> None:
    assert allowed_per_pr(1) == [1] * 9 + [0]


def test_four_lines_step_down_by_rounded_up_counts() -> None:
    assert allowed_per_pr(4) == [4, 4, 3, 3, 2, 2, 2, 1, 1, 0]


@pytest.mark.parametrize("total", [10, 7000])
def test_ten_and_large_schedules_keep_todays_counts_within_one_line(
    total: int,
) -> None:
    today = [total * (10 - prs) // 10 for prs in range(1, 11)]
    rounded = allowed_per_pr(total)
    assert all(0 <= now - old <= 1 for now, old in zip(rounded, today, strict=True))
    assert rounded[-1] == 0
    if total % 10 == 0:
        assert rounded == today


def test_two_schedules_sum_their_own_rounded_counts() -> None:
    record = debt.Record({}, {}, [(1, 3), (4, 5)])
    assert record.allowed() == 1 + 2


def test_the_rounded_count_stays_between_todays_count_and_the_total() -> None:
    for total in range(61):
        for prs in range(11):
            allowed = debt.Record({}, {}, [(total, prs)]).allowed()
            assert total * (10 - prs) // 10 <= allowed <= total


def test_the_shrink_message_says_the_count_is_rounded_up() -> None:
    gates = {"lint": Counter({"a.py": 10})}
    before = debt.Record(gates, {}, [(10, 0)])
    current = debt.Record(gates, {}, [(10, 1)])
    problems = debt_schedule.schedule_problems(current, before)
    assert len(problems) == 1
    assert "at most 9 lines" in problems[0]
    assert "rounded up" in problems[0]
