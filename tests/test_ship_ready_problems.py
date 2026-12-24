"""`ship ready` lists what it refuses of the pull request in one run."""

from pathlib import Path

import pytest
import shipping
from test_shipping import (
    _PR_URL,
    FakeGitHub,
    _check,
    _fixture,
    _pull,
    _review,
)


def test_ready_lists_each_refusal_in_one_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _fixture(tmp_path)
    fake = FakeGitHub(
        _pull(fixture, body="no summary", commits=150), [_check(fixture.head)]
    )
    threads = {"totalCount": 1, "nodes": [{"isResolved": False}]}
    fake.review = _review(fixture.head, reviewThreads=threads)
    monkeypatch.setattr(shipping, "gh", fake)
    with pytest.raises(shipping.ShippingError) as refused:
        shipping.verify(fixture.root, fixture.plan, _PR_URL, "ready")
    lines = str(refused.value).splitlines()
    assert lines[0] == "a review conversation is unresolved or uncounted"
    assert any("`## Summary` heading" in line for line in lines)
    assert any(line.startswith("PR has 150 commits") for line in lines)
    assert sum("`## Summary` heading" in line for line in lines) == 1
    assert (
        sum(
            line.startswith("PR body needs a line that starts `Not checked:`")
            for line in lines
        )
        == 1
    )
