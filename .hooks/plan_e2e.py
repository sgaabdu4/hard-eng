"""With a local stack, each acceptance row of a plan with a user journey names an E2E test that runs against it (HE-ENV-CONFIG)."""

import re
from collections.abc import Callable
from pathlib import Path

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


def plan_stack_root(plan: Path) -> Path | None:
    """The nearest folder at or above the plan's folder that holds the start script, up to the Git top folder, so a plan under a package folder finds the root script."""
    from local_stack import SCRIPT

    for folder in plan.parents:
        if (folder / SCRIPT).is_file():
            return folder
        if (folder / ".git").exists():
            return None
    return None


def journey_row_errors(
    plan: Path, content: str, age: Callable[[], bool] | None = None
) -> list[str]:
    """Rows that name only tests outside the E2E suite, unless they start with `Logic:`; a Complete plan counts only when edited after the last update (`age`)."""
    if all(journey.upper().startswith("N/A") for journey in JOURNEYS.findall(content)):
        return []
    from local_stack import is_e2e_test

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
        if not rest.startswith(LOGIC):
            errors.append(
                f"Acceptance + steps line {number} names no E2E test: this app has a local stack and the plan has a user journey, so name a test under `e2e/` or `integration_test/` (it runs against environments/local.json), or start a logic-only row with `{LOGIC}`: {rest[:80]}"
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
    """With a local stack, an edited Ready or Complete plan of a change that touches screens, routes or backend files has a `Journeys:` line (N/A with a reason is allowed)."""
    if str(plan.relative_to(root)) not in changed or plan_stack_root(plan) is None:
        return
    from capture_fresh import ui_patterns
    from plans import header_status

    content = plan.read_text()
    if header_status(content) not in {"Ready", "Complete"}:
        return
    journeys = JOURNEYS.findall(content)
    if journeys and all(
        not value.upper().startswith("N/A") or REASONED_NA.match(value)
        for value in journeys
    ):
        return
    patterns = ui_patterns(root)
    reached = sorted(name for name in changed if user_facing(name, patterns))
    if reached:
        raise ValueError(
            f"plan needs a `Journeys:` line (or `Journeys: N/A — <reason>`): this app has a local stack and the change touches {', '.join(reached[:3])}"
        )
