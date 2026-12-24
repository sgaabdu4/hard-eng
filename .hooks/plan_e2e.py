"""With a local stack, each acceptance row of a plan with a user journey names an E2E test that runs against it (HE-ENV-CONFIG)."""

import re
from collections.abc import Callable
from pathlib import Path

from plan_parent import outside_code
from plans import CHECKBOX_REST

LOGIC = "Logic:"
JOURNEYS = re.compile(r"(?m)^Journeys: *(\S.*)$")
UI_TEST = re.compile(
    r"\btestWidgets\(|\bWidgetTester\b|@testing-library/|@playwright/test|"
    r"from ['\"]playwright['\"]|\bagent-browser\b"
)
ROUTE_PARTS = frozenset({"routes", "pages"})
ROUTE_STEMS = frozenset({"router", "routes"})
BACKEND_FOLDERS = ("supabase/", "appwrite/", "functions/")
REASONED_NA = re.compile(r"N/A — \S")
JOB_HEAD = ["Role", "Job on the screen", "Proof row"]
NEEDS_JOBS = (
    "a plan with a screen change needs a table headed `| Role | Job on the screen | "
    "Proof row |` with one row for each job of each user role; Proof row holds exact "
    "words of the Acceptance + steps line that proves the job"
)


def _cells(line: str) -> list[str]:
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def screen_job_errors(content: str, acceptance: str) -> list[str]:
    """The role and job table of a plan with a screen change: each row names a role, a job and words of the acceptance line that proves it."""
    lines = [line.strip() for _, line in outside_code(content)]
    heads = (number for number, line in enumerate(lines) if _cells(line) == JOB_HEAD)
    rows: list[str] = []
    for line in lines[next(heads, len(lines)) + 1 :]:
        if not line.startswith("|"):
            break
        if not all(cell and not cell.strip("-:") for cell in _cells(line)):
            rows.append(line)
    if not rows:
        return [f"ux_reference: {NEEDS_JOBS}"]
    proofs = CHECKBOX_REST.findall(acceptance)
    errors = []
    for row in rows:
        cells = _cells(row)
        words = cells[-1].strip("`")
        if not (
            len(cells) == len(JOB_HEAD)
            and all(cells)
            and words
            and any(words in proof for proof in proofs)
        ):
            errors.append(
                "ux_reference: a role and job row needs a role, a job and exact words "
                f"of an Acceptance + steps line: {row}"
            )
    return errors


def journey_row_errors(
    plan: Path, content: str, age: Callable[[], bool] | None = None
) -> list[str]:
    """Rows that name only tests outside the E2E suite, unless they start with `Logic:`; a Complete plan counts only when edited after the last update (`age`)."""
    if all(journey.upper().startswith("N/A") for journey in JOURNEYS.findall(content)):
        return []
    from local_stack_layout import is_e2e_test, plan_stack_root

    root = plan_stack_root(plan)
    if root is None or (age is not None and not age()):
        return []
    from plan_tests import acceptance_rows

    lines = content.splitlines()
    errors: list[str] = []
    for number, references in acceptance_rows(content):
        if not references or any(is_e2e_test(path) for path, _ in references):
            continue
        found = CHECKBOX_REST.match(lines[number - 1])
        rest = found[1].lstrip() if found else ""
        if not rest.removeprefix("Regression:").lstrip().startswith(LOGIC):
            errors.append(
                f"Acceptance + steps line {number} names no E2E test: this app has a local stack and the plan has a user journey, so name a test under `e2e/`, `integration_test/` or `test_driver/` (it runs against environments/local.json), or start a logic-only row with `{LOGIC}`: {rest[:80]}"
            )
        elif screens := sorted(
            {path for path, _ in references if _ui_test(root / path)}
        ):
            errors.append(
                f"Acceptance + steps line {number} is a `{LOGIC}` row but names a widget, page or browser test ({', '.join(screens)}); a row with a screen names an E2E test: {rest[:80]}"
            )
    return errors


def _ui_test(path: Path) -> bool:
    try:
        return bool(UI_TEST.search(path.read_text(errors="replace")))
    except OSError:
        return False


def user_facing(name: str, ui_paths: list[str]) -> bool:
    """A changed file that a user journey can reach: a `ui_paths` match, a route file, or a backend file."""
    import fnmatch
    from pathlib import PurePosixPath

    path = PurePosixPath(name)
    return (
        any(fnmatch.fnmatchcase(name, pattern) for pattern in ui_paths)
        or bool(ROUTE_PARTS & set(path.parts[:-1]))
        or path.stem in ROUTE_STEMS
        or name.startswith(BACKEND_FOLDERS)
        or path.name in {"appwrite.json", "appwrite.config.json"}
    )


def journey_line_problem(root: Path, plan: Path, changed: set[str]) -> None:
    """With a local stack, an edited Ready or Complete plan of a change that touches screens, routes or backend files has a `Journeys:` line (N/A with a reason is allowed); a Complete plan counts only when edited after the last update."""
    from local_stack_layout import plan_stack_root

    if str(plan.relative_to(root)) not in changed or plan_stack_root(plan) is None:
        return
    from capture_fresh import ui_patterns
    from plans import header_status, touched_since_update

    content = plan.read_text()
    status = header_status(content)
    if status not in {"Ready", "Complete"}:
        return
    journeys = JOURNEYS.findall(content)
    if journeys and all(
        not value.upper().startswith("N/A") or REASONED_NA.match(value)
        for value in journeys
    ):
        return
    from plan_parent import MissingJourneys
    from project_files import keep

    patterns = keep("references", ("ui_paths", str(root)), lambda: ui_patterns(root))
    reached = sorted(name for name in changed if user_facing(name, patterns))
    if reached and (status == "Ready" or touched_since_update(plan)):
        raise MissingJourneys(
            f"plan needs a `Journeys:` line (or `Journeys: N/A — <reason>`): this app has a local stack and the change touches {', '.join(reached[:3])}"
        )
