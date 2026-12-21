"""CI proofs use the same test, gate and runner as the suite."""

from pathlib import Path

import pytest
from test_regression_owed import PROVED, TEST, _ci_check
from test_regression_red import _python_group, _setup_calc_fix


@pytest.mark.parametrize(
    "node",
    ["test_tax", "test_tax[low]", "TestTax::test_tax[low]", "test_rate"],
)
def test_pytest_selector(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    node: str,
) -> None:
    base, _ = _setup_calc_fix(
        repository,
        "import pytest\nfrom src.calc import total\n"
        "class TestTax:\n"
        "    @pytest.mark.parametrize('x', [1, 2], ids=['low', 'high'])\n"
        "    def test_tax(self, x):\n"
        "        assert total(x) == 2 * x\n"
        + ("        assert x == 1\n" if "[low]" in node else "")
        + "def test_rate():\n    assert total(1) == 2\n",
        "def total(x: int) -> int:\n    return x * 2\n",
        f"- [ ] Regression: total skips tax; `src/calc.py` → `{TEST}::{node}`",
    )
    code, out = _ci_check(repository, base, [_python_group()], monkeypatch, capsys)
    assert (code, out[0]) == (0, PROVED)
