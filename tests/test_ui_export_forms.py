"""HE-UI-SOURCE (#1718): a web part that a file declares first and exports in a later line is a library part."""

from pathlib import Path

import pytest
from conftest import commit
from test_design_change import (
    BUTTON,
    SPINNER,
    findings,
    part,
    project,
)
from test_planned_update import write
from ui_library import library_parts, part_findings

SPIN = "function PromoSpinner() {\n  return <i />;\n}\n"
LISTED = {
    "a-list": f"{SPIN}export {{ PromoSpinner }};\n",
    "a-list-with-other-names": f"const sizes = 1;\n{SPIN}export {{ sizes, PromoSpinner, type Props }}\n",
    "a-list-over-lines": f"{SPIN}export {{\n  // the part, don't drop\n  PromoSpinner,\n}};\n",
    "a-list-before-the-part": f"export {{ PromoSpinner }};\n{SPIN}",
    "another-name": f"{SPIN.replace('PromoSpinner', 'spinner')}export {{ spinner as PromoSpinner }};\n",
    "a-second-name": f"{SPIN}export {{ PromoSpinner, PromoSpinner as Loader }};\n",
    "a-default-in-a-list": f"{SPIN}export {{ PromoSpinner as default }};\n",
    "a-default": f"{SPIN}export default PromoSpinner;\n",
    "a-default-with-no-end-mark": f"{SPIN}export default PromoSpinner",
    "a-default-with-a-type": f"{SPIN}export default PromoSpinner as Part;\n",
    "two-forms": f"{SPIN}export {{ PromoSpinner }};\nexport default PromoSpinner;\n",
    "an-inline-export-and-a-default": f"export {SPIN}export default PromoSpinner;\n",
    "a-const": "const PromoSpinner = memo(() => <i />);\nexport { PromoSpinner };\n",
    "a-const-with-a-type": "const PromoSpinner: FC<Props> = () => <i />;\nexport default PromoSpinner;\n",
    "a-let": "let PromoSpinner = () => <i />;\nexport { PromoSpinner };\n",
    "a-class": "class PromoSpinner extends Component {}\nexport default PromoSpinner;\n",
    "an-async-function": f"async {SPIN}export {{ PromoSpinner }};\n",
    "a-type-with-the-same-name": f"type PromoSpinner = string;\n{SPIN}export {{ PromoSpinner }};\n",
}


@pytest.mark.parametrize("suffix", [".tsx", ".jsx", ".js"])
@pytest.mark.parametrize("text", LISTED.values(), ids=LISTED.keys())
def test_a_part_in_an_export_form_is_listed(text: str, suffix: str) -> None:
    assert library_parts(f"ui/PromoSpinner{suffix}", text) == ["PromoSpinner"]


NO_PART = {
    "a-small-first-letter": "const spinner = 1;\nexport { spinner };\nexport default spinner;\n",
    "a-type-in-the-list": f"{SPIN}export {{ type PromoSpinner }};\n",
    "a-list-of-types": f"{SPIN}export type {{ PromoSpinner }};\n",
    "a-name-of-a-type": "type PromoSpinner = string;\nexport { PromoSpinner };\n",
    "a-name-of-an-interface": "interface PromoSpinner {}\nexport default PromoSpinner;\n",
    "a-list-of-another-file": f'{SPIN}export {{ PromoSpinner }} from "./part";\n',
    "a-name-that-is-only-imported": 'import { PromoSpinner } from "./part";\nexport { PromoSpinner };\nexport default PromoSpinner;\n',
    "a-default-inside-a-call": f"{SPIN}export default memo(PromoSpinner);\n",
    "a-default-that-calls-the-name": f"{SPIN}export default PromoSpinner();\n",
    "a-member-of-the-name": f"{SPIN}export default PromoSpinner.Root;\n",
    "no-export": SPIN,
    "a-list-in-a-comment": f"{SPIN}/*\nexport {{ PromoSpinner }};\nexport default PromoSpinner;\n*/\n",
    "a-name-inside-a-function": "function make() {\n  const PromoSpinner = 1;\n}\nexport { PromoSpinner };\n",
}


@pytest.mark.parametrize("text", NO_PART.values(), ids=NO_PART.keys())
def test_a_form_that_is_no_part_is_not_listed(text: str) -> None:
    assert library_parts("ui/PromoSpinner.tsx", text) == []


def test_a_type_script_file_lists_no_part_of_these_forms() -> None:
    assert library_parts("ui/spin.ts", LISTED["two-forms"]) == []


def test_the_older_forms_keep_their_place() -> None:
    """One file with each form gives its parts in the order of the declarations."""
    text = (
        part("First")
        + "const Second = () => <i />;\n"
        + "export default function Third() {}\nexport const Fourth = 1;\n"
        + "export { Second };\n"
    )
    assert library_parts("ui/all.tsx", text) == ["First", "Second", "Third", "Fourth"]
    script = "export const size = 1;\nexport function First() {}\n"
    assert library_parts("ui/all.js", script) == ["size", "First"]


def test_a_part_that_builds_on_another_in_its_file_is_no_second_one() -> None:
    """Two confirm dialogs in one file are two parts, unless the second one draws the first."""
    first = "function ConfirmDialog() {\n  return <i />;\n}\n"
    second = "function DeleteConfirmDialog() {\n  return <%s />;\n}\n"
    export = "export { ConfirmDialog, DeleteConfirmDialog };\n"
    name = "ui/dialogs.tsx"
    assert part_findings({name: first + second % "ConfirmDialog" + export}) == []
    assert part_findings({name: first + second % "i" + export}) == [
        "destructive confirm: 2 web library parts (ConfirmDialog, DeleteConfirmDialog). Keep one part for this control"
    ]


def test_a_pop_over_card_and_a_crumb_fill_no_layout_role() -> None:
    """The names of shadcn/ui files: only their last word looks like a card or a page frame."""

    def ui(*names: str) -> str:
        parts = "".join(
            f"function {name}() {{\n  return <i />;\n}}\n" for name in names
        )
        return f"{parts}export {{ {', '.join(names)} }};\n"

    files = {
        "ui/card.tsx": ui("Card", "CardHeader"),
        "ui/hover-card.tsx": ui("HoverCard", "HoverCardTrigger"),
        "ui/breadcrumb.tsx": ui("Breadcrumb", "BreadcrumbPage"),
        "ui/templates/PageFrame.tsx": ui("PageFrame"),
    }
    assert part_findings(files) == []
    files["ui/order-card.tsx"] = ui("OrderCard")
    files["ui/page-shell.tsx"] = ui("PageShell")
    assert part_findings(files) == [
        "page frame: 2 web library parts (PageFrame, PageShell). Keep one part for this layout role",
        "card: 2 web library parts (Card, OrderCard). Keep one part for this layout role",
    ]


@pytest.mark.parametrize(
    "export", ["export { PromoSpinner };\n", "export default PromoSpinner;\n"]
)
def test_a_new_part_in_an_export_form_needs_a_yes(tmp_path: Path, export: str) -> None:
    """A part that a branch adds is refused; a part of the base that only changes its form of export is no new part."""
    root = project(tmp_path)
    write(
        root,
        {
            SPINNER: SPIN + export,
            BUTTON: part("Button").removeprefix("export ") + "export { Button };\n",
        },
    )
    commit(root, "part")
    said = findings(root)
    assert [line for line in said if "Button" in line] == []
    assert any(line.startswith(SPINNER) and "PromoSpinner" in line for line in said)


@pytest.mark.parametrize(
    "export", ["export { PromoSpinner }\n", "export default PromoSpinner\n"]
)
def test_a_part_of_the_base_with_windows_line_ends_is_no_new_part(
    tmp_path: Path, export: str
) -> None:
    """Git gives the base with its own line ends, and the file on disk is read without them."""
    root = project(tmp_path, {SPINNER: (SPIN + export).replace("\n", "\r\n")})
    write(root, {SPINNER: SPIN.replace("<i", "<b") + export})
    commit(root, "part")
    assert findings(root) == []
