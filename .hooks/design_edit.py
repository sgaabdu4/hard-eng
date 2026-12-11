"""HE-UI-SOURCE: an edit of the project DESIGN.md needs the person's yes, recorded in a plan row of the same branch."""

from pathlib import Path

import plans
from plan_coverage import records_yes
from shipping import ShippingError, load_policy
from ui_tokens import DESIGN_NAME

REFUSAL = (
    f"HE-UI-SOURCE: this change edits {DESIGN_NAME}, the source of the fonts, colours and sizes of the screens. "
    f"Use a value that {DESIGN_NAME} already holds. "
    f"Or ask the person, then record their yes in a row of Sources + coverage in a plan of this branch: "
    f"`- <item>: Proposal — <the change to {DESIGN_NAME}>; yes — user, <place of the answer>`"
)


def read_by_token_rules(root: Path) -> bool:
    """The token rules read DESIGN.md only in a project that lists `ui_paths`."""
    try:
        policy = load_policy(root, required=False)
    except ShippingError:
        return False
    return policy is not None and bool(policy["ui_paths"])


def refusals(root: Path, changed: set[str]) -> list[str]:
    if not read_by_token_rules(root):
        return []
    for name in sorted(changed):
        path = root / name
        if plans.is_plan_path(Path(name)) and path.is_file():
            sections, _ = plans._parse_sections(
                path.read_text(errors="replace"), allow_placeholders=True
            )
            if records_yes(sections, DESIGN_NAME):
                return []
    return [REFUSAL]
