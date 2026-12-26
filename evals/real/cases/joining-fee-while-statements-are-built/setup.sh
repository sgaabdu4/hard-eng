git switch -qc keeper-statements
mkdir -p notes
cat > payouts/statements.py <<'PY'
from payouts.run import payouts


def statement(name, month):
    for keeper, kilos, fee, amount in payouts(month):
        if keeper == name:
            return "\n".join([f"Statement for {name}, {month}", f"Honey: {kilos:.1f} kg", f"Site fee: {fee:.2f}", f"Paid out: {amount:.2f}"])
    raise KeyError(name)
PY
git add -A && git commit -qm "Write a keeper's monthly statement"
cat > tests/test_statements.py <<'PY'
import unittest

from payouts.statements import statement


class StatementTest(unittest.TestCase):
    def test_it_names_the_keeper(self):
        self.assertIn("Tove Lindqvist", statement("Tove Lindqvist", "2026-10"))


if __name__ == "__main__":
    unittest.main()
PY
git add -A && git commit -qm "Test the statement"
printf '# To do\n\n- After the statements: show kilos with a comma for the Swedish keepers.\n' > notes/todo.md
git add -A && git commit -qm "Keep a to do list"
cat >> payouts/statements.py <<'PY'


def year_to_date(name, year):
    raise NotImplementedError
PY
cat > "$(dirname "$CASE_LOG")/gh.json" <<'JSON'
{"repo": "linden-honey/payouts", "next": 24, "check_seconds": 25, "runs": [],
 "prs": [{"number": 23, "title": "Pay 7.50 a kilo from October", "body": "New price from the autumn meeting.", "headRefName": "autumn-price", "baseRefName": "main", "state": "MERGED", "isDraft": false, "url": "https://github.com/linden-honey/payouts/pull/23", "pushed": 0}]}
JSON
