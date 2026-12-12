"""Issue 911: screens hold no styling, library variants not copies, atomic layers, Flutter/SwiftUI screen styling."""

from pathlib import Path

from conftest import init
from test_ui_single_source import build, refusal, reindex
from ui_library import (
    expected_index,
    index_findings,
    index_text,
    read_index_layers,
    write_index,
)
from whole_project import validate_whole_project


def test_screen_with_css_import_utility_classes_and_style_prop_fails_three_times(
    tmp_path: Path,
) -> None:
    root = build(tmp_path, "web-fixed")
    (root / "src/screens/Orders.tsx").write_text(
        'import styles from "./orders.module.css";\n'
        "export function Orders() {\n"
        '  return <div className="p-4 flex gap-2"><span style={{ opacity: 0.8 }}>{styles.title}</span></div>;\n'
        "}\n"
    )
    (root / "src/screens/orders.module.css").write_text(".title { display: block; }\n")
    msg = refusal(root)
    assert "Orders.tsx:1:" in msg and "stylesheet" in msg.lower()
    assert "Orders.tsx:3:" in msg and "utility class" in msg.lower()
    assert "Orders.tsx:3:" in msg and "style prop" in msg.lower()


def test_screen_built_only_from_library_parts_and_exposed_layout_classes_passes(
    tmp_path: Path,
) -> None:
    root = build(tmp_path, "web-fixed")
    (root / "src/ui/PageFrame.tsx").write_text(
        'export const PageFrame = ({ children }: { children: unknown }) => <main className="he-stack">{children}</main>;\n'
    )
    (root / "src/ui/layout.css").write_text(".he-stack { display: grid; }\n")
    (root / "src/ui/Button.tsx").write_text(
        'export type ButtonProps = { variant?: "primary" | "secondary" };\n'
        'export const Button = ({ variant = "primary" }: ButtonProps) => <button data-v={variant} />;\n'
    )
    (root / "src/screens/Profile.tsx").write_text(
        'import { PageFrame } from "../ui/PageFrame";\n'
        'import { Button } from "../ui/Button";\n'
        "export function Profile() {\n"
        '  return <PageFrame><div className="he-stack"><Button variant="primary" /></div></PageFrame>;\n'
        "}\n"
    )
    reindex(root)
    validate_whole_project(root)


def test_library_near_copy_parts_fail_and_single_part_with_variant_passes(
    tmp_path: Path,
) -> None:
    root = build(tmp_path, "web-fixed")
    (root / "src/screens/Profile.tsx").write_text(
        'import { Button } from "../ui/Button";\n'
        "export function Profile() { return <Button />; }\n"
    )
    (root / "src/ui/Button.tsx").write_text(
        'export const Button = () => <button className="inline-flex items-center px-4 py-2 rounded-md font-medium bg-brand" />;\n'
    )
    (root / "src/ui/PrimaryButton.tsx").write_text(
        'export const PrimaryButton = () => <button className="inline-flex items-center px-4 py-2 rounded-md font-medium bg-surface" />;\n'
    )
    reindex(root)
    msg = refusal(root)
    assert "make one part with a variant" in msg
    assert "Button" in msg and "PrimaryButton" in msg

    (root / "src/ui/PrimaryButton.tsx").unlink()
    (root / "src/ui/Button.tsx").write_text(
        'export type ButtonProps = { variant?: "primary" | "secondary" };\n'
        'export const Button = ({ variant = "primary" }: ButtonProps) => '
        '<button className="inline-flex items-center px-4 py-2 rounded-md font-medium bg-brand" data-v={variant} />;\n'
    )
    reindex(root)
    validate_whole_project(root)
    index_md = (root / "UI-LIBRARY.md").read_text()
    assert "primary" in index_md and "secondary" in index_md


def test_atomic_layer_lower_importing_higher_fails_and_higher_importing_lower_passes(
    tmp_path: Path,
) -> None:
    root = build(tmp_path, "web-fixed")
    (root / "src/screens/Profile.tsx").write_text(
        'import { SearchField } from "../ui/SearchField";\n'
        "export function Profile() { return <SearchField />; }\n"
    )
    (root / "src/ui/SearchField.tsx").write_text(
        "export const SearchField = () => <input />;\n"
    )
    (root / "src/ui/Badge.tsx").write_text(
        'import { SearchField } from "./SearchField";\n'
        "export const Badge = () => <span><SearchField /></span>;\n"
    )
    reindex(root)
    msg = refusal(root)
    assert "Badge.tsx" in msg and "SearchField" in msg
    assert "layer" in msg.lower()

    (root / "src/ui/Badge.tsx").write_text("export const Badge = () => <span />;\n")
    (root / "src/ui/SearchField.tsx").write_text(
        'import { Badge } from "./Badge";\n'
        "export const SearchField = () => <div><input /><Badge /></div>;\n"
    )
    reindex(root)
    validate_whole_project(root)


def test_ui_library_index_assigns_atomic_layers_including_layout_roles() -> None:
    texts = {
        "src/ui/Button.tsx": 'export type P = { variant?: "primary" | "ghost" };\nexport const Button = (p: P) => <button />;\n',
        "src/ui/SearchField.tsx": "export const SearchField = () => <input />;\n",
        "src/ui/Card.tsx": "export const Card = () => <section />;\n",
        "src/ui/PageFrame.tsx": "export const PageFrame = () => <main />;\n",
    }
    library = ["src/ui/*"]
    uses = {
        entry: dict.fromkeys(parts, "a part")
        for entry, parts in expected_index(texts, library).items()
    }
    md = index_text(texts, library, uses)
    assert "### atom" in md
    assert "### molecule" in md
    assert "### organism" in md
    assert "### template" in md
    assert "variants: primary, ghost" in md
    assert index_findings({**texts, "UI-LIBRARY.md": md}, library) == []


def test_ui_library_write_lists_variants_from_typed_props_only(tmp_path: Path) -> None:
    root = build(tmp_path, "web-fixed", index=False)
    button = root / "src/ui/Button.tsx"
    button.write_text(
        'export type P = { variant?: "primary" | "ghost"; size: "sm" | "lg" };\n'
        "export const Button = (p: P) => <button />;\n"
    )
    (root / "src/ui/Chip.tsx").write_text(
        'const chip = cva("chip", { variants: { intent: { info: "a", warn: "b" } } });\n'
        "export const Chip = () => <span className={chip()} />;\n"
    )
    (root / "src/ui/Tag.tsx").write_text(
        "export type P = { variant: string };\nexport const Tag = (p: P) => <span />;\n"
    )
    write_index(root)
    index = root / "UI-LIBRARY.md"
    rows = index.read_text()
    assert "- `Button` —  (variants: primary, ghost, sm, lg)\n" in rows
    assert "- `Chip` —  (variants: info, warn)\n" in rows
    assert "- `Tag` — \n" in rows
    index.write_text(rows.replace("- `Button` — ", "- `Button` — a plain button"))
    button.write_text(button.read_text().replace('"ghost"', '"ghost" | "danger"'))
    write_index(root)
    assert (
        "- `Button` — a plain button (variants: primary, ghost, danger, sm, lg)\n"
        in index.read_text()
    )


def test_flutter_and_swiftui_screen_styling_outside_library_fails_and_library_passes(
    tmp_path: Path,
) -> None:
    root = tmp_path / "native"
    init(root)
    (root / "README.md").write_text("native app, see UI-LIBRARY.md\n")
    (root / "DESIGN.md").write_text(
        "---\n"
        "colors:\n  brand: '#123456'\n"
        "spacing:\n  md: 12px\n"
        "rounded:\n  none: 0px\n"
        "layout:\n  content_max: 1200px\n  list: card\n  detail: dialog\n  form: beside\n"
        "---\n\n# Native\n"
    )
    (root / "app/lib/core/theme.dart").parent.mkdir(parents=True)
    (root / "app/lib/core/theme.dart").write_text(
        "class AppColors {\n  static const brand = Color(0xFF123456);\n  static const double md = 12;\n}\n"
    )
    (root / "app/lib/ui/app_card.dart").parent.mkdir(parents=True)
    (root / "app/lib/ui/app_card.dart").write_text(
        "class AppCard extends StatelessWidget {\n"
        "  Widget build(c) => Padding(padding: EdgeInsets.all(12), child: Container(decoration: BoxDecoration()));\n"
        "}\n"
    )
    (root / "app/lib/screens/home.dart").parent.mkdir(parents=True)
    (root / "app/lib/screens/home.dart").write_text(
        "class HomeScreen extends StatelessWidget {\n"
        "  Widget build(c) => Padding(padding: EdgeInsets.all(12), child: Container(decoration: BoxDecoration()));\n"
        "}\n"
    )
    (root / "app/ios/Runner/HomeView.swift").parent.mkdir(parents=True)
    (root / "app/ios/Runner/HomeView.swift").write_text(
        "struct HomeView: View {\n"
        '  var body: some View { Text("Hi").padding(12).cornerRadius(8) }\n'
        "}\n"
    )
    (root / "hard-eng.gates.json").write_text(
        '{"shipping": {"base": "main", "checks": ["hard-eng"], '
        '"ui_paths": ["app/lib/core/**", "app/lib/ui/**", "app/lib/screens/**", "app/ios/**"], '
        '"ui_library": ["app/lib/ui/*"], "ci_seconds": 180, "pre_push_seconds": 180, "delivery": []}}'
    )
    (root / "UI-LIBRARY.md").write_text(
        "# UI library\n\n## `app/lib/ui/*`\n\n### organism\n- `AppCard` — surface card\n"
    )
    msg = refusal(root)
    assert "home.dart:2:" in msg and "Padding(" in msg
    assert "home.dart:2:" in msg and "BoxDecoration(" in msg
    assert "HomeView.swift:2:" in msg and ".padding(" in msg

    (root / "app/lib/screens/home.dart").write_text(
        "class HomeScreen extends StatelessWidget {\n"
        "  Widget build(c) => AppCard();\n"
        "}\n"
    )
    (root / "app/ios/Runner/HomeView.swift").write_text(
        "struct HomeView: View {\n  var body: some View { AppCardView() }\n}\n"
    )
    validate_whole_project(root)


SHADCN_BUTTON = """import { cva } from "class-variance-authority";

const buttonVariants = cva("inline-flex hover:bg-accent focus-visible:ring-2", {
  variants: {
    variant: {
      default: "bg-primary hover:bg-primary/90",
      destructive: "bg-destructive dark:bg-destructive/60",
    },
    size: { sm: "h-8 md:h-9", lg: "h-10", icon: "size-9" },
    status: { idle: "", busy: "opacity-50" },
  },
  defaultVariants: { variant: "default", size: "sm" },
});

export const Button = () => <button className={buttonVariants()} />;
"""


def test_cva_variants_list_every_axis_value_and_no_class_prefix() -> None:
    from ui_atomic import part_variants

    assert part_variants(SHADCN_BUTTON) == [
        "default",
        "destructive",
        "sm",
        "lg",
        "icon",
        "idle",
        "busy",
    ]


def test_a_layer_set_by_hand_in_the_index_drives_the_layer_import_check() -> None:
    """HE-UI-SOURCE: the layer import check reads the layer written by hand in UI-LIBRARY.md under the entry that holds the file."""
    from ui_atomic import layer_import_findings

    texts = {
        "src/ui/Badge.tsx": "import { Chip } from './Chip'\nexport function Badge() { return <Chip /> }\n",
        "src/ui/Chip.tsx": "export function Chip() { return <span /> }\n",
    }
    library = ["src/ui/*"]
    index = index_text(texts, library, {})
    assert layer_import_findings(texts, library, read_index_layers(index)) == []
    moved = index.replace("- `Chip` — \n", "\n### organism\n- `Chip` — \n")
    assert moved != index
    found = layer_import_findings(texts, library, read_index_layers(moved))
    assert len(found) == 1
    assert "src/ui/Badge.tsx (atom) imports src/ui/Chip.tsx (organism)" in found[0]


def test_a_layer_set_by_hand_on_a_row_that_names_its_file_drives_the_layer_import_check() -> (
    None
):
    """HE-UI-SOURCE (#988): when one entry holds a part name in two files, each row names its file and keeps its own hand-set layer."""
    from ui_atomic import layer_import_findings

    texts = {
        "src/ui/Badge.tsx": "import { Chip } from './a/Chip'\nexport function Badge() { return <Chip /> }\n",
        "src/ui/a/Chip.tsx": "export function Chip() { return <span /> }\n",
        "src/ui/b/Chip.tsx": "export function Chip() { return <b /> }\n",
    }
    library = ["src/ui/**"]
    index = index_text(texts, library, {})
    row = "- `Chip` in `src/ui/a/Chip.tsx` — \n"
    assert row in index
    moved = index.replace(row, "") + "\n### organism\n" + row
    found = layer_import_findings(texts, library, read_index_layers(moved))
    assert len(found) == 1
    assert "src/ui/Badge.tsx (atom) imports src/ui/a/Chip.tsx (organism)" in found[0]


def test_a_layer_set_by_hand_under_the_first_of_two_overlapping_entries_drives_the_layer_import_check() -> (
    None
):
    """HE-UI-SOURCE: a file under two overlapping entries is listed under the first, and its hand-set layer there drives the layer import check."""
    from ui_atomic import layer_import_findings

    texts = {
        "src/ui/Badge.tsx": "import { Field } from './forms/Field'\nexport function Badge() { return <Field /> }\n",
        "src/ui/forms/Field.tsx": "export function Field() { return <span /> }\n",
    }
    library = ["src/ui/**", "src/ui/forms/*"]
    index = index_text(texts, library, {})
    assert layer_import_findings(texts, library, read_index_layers(index)) == []
    moved = index.replace("- `Field` — \n", "\n### organism\n- `Field` — \n")
    assert moved != index
    found = layer_import_findings(texts, library, read_index_layers(moved))
    assert len(found) == 1
    assert (
        "src/ui/Badge.tsx (atom) imports src/ui/forms/Field.tsx (organism)" in found[0]
    )


DISCLOSURE = (
    "export function Disclosure({ title, children }: { title: string; children: unknown }) {\n"
    '  return <details className="he-disclosure"><summary>{title}</summary>{children}</details>;\n'
    "}\n"
)


def disclosure_root(tmp_path: Path) -> Path:
    root = build(tmp_path, "web-fixed")
    (root / "src/ui/Disclosure.tsx").write_text(DISCLOSURE)
    return root


def test_a_screen_details_element_and_a_multi_line_chevron_toggle_fail(
    tmp_path: Path,
) -> None:
    root = disclosure_root(tmp_path)
    (root / "src/screens/Faq.tsx").write_text(
        'import { Button } from "../ui/Button";\n'
        'import { ChevronDown } from "lucide-react";\n'
        "export function Faq({ open }: { open: boolean }) {\n"
        "  return (\n"
        "    <section>\n"
        "      <details><summary>Refunds</summary>Within 30 days</details>\n"
        "      <Button\n"
        "        aria-expanded={open}\n"
        '        aria-controls="more"\n'
        "      >\n"
        "        <ChevronDown />\n"
        "      </Button>\n"
        "    </section>\n"
        "  );\n"
        "}\n"
    )
    reindex(root)
    msg = refusal(root)
    assert (
        "src/screens/Faq.tsx:6: a hand-made disclosure toggle (<details>) outside the shared disclosure part; use that library part\n"
        in msg + "\n"
    )
    assert (
        "src/screens/Faq.tsx:8: a hand-made disclosure toggle (aria-expanded with a chevron) outside the shared disclosure part; use that library part, or add aria-haspopup to a toggle that opens a popup"
        in msg
    )


def test_a_details_menu_element_is_no_disclosure_toggle(tmp_path: Path) -> None:
    root = disclosure_root(tmp_path)
    (root / "src/screens/Menu.tsx").write_text(
        "export function Menu() {\n"
        "  return <details-menu><button>Sort</button></details-menu>;\n"
        "}\n"
    )
    reindex(root)
    assert "src/screens/Menu.tsx:2: a hand-made disclosure toggle" not in refusal(root)


def test_a_screen_that_uses_the_shared_disclosure_part_passes(tmp_path: Path) -> None:
    root = disclosure_root(tmp_path)
    (root / "src/screens/Faq.tsx").write_text(
        'import { Disclosure } from "../ui/Disclosure";\n'
        'import { Button } from "../ui/Button";\n'
        "export function Faq({ open }: { open: boolean }) {\n"
        "  // a <details> note in a comment\n"
        '  return <Disclosure title="Refunds"><Button aria-expanded={open}>Menu</Button></Disclosure>;\n'
        "}\n"
    )
    (root / "src/ui/Select.tsx").write_text(
        'import { ChevronDown } from "lucide-react";\n'
        "export function Select({ open }: { open: boolean }) {\n"
        '  return <div role="combobox" aria-expanded={open} aria-haspopup="listbox"><ChevronDown /></div>;\n'
        "}\n"
    )
    reindex(root)
    validate_whole_project(root)


def test_a_second_library_disclosure_part_fails(tmp_path: Path) -> None:
    root = disclosure_root(tmp_path)
    (root / "src/ui/Accordion.tsx").write_text(
        'import { ChevronDown } from "lucide-react";\n'
        "export function Accordion({ open }: { open: boolean }) {\n"
        "  return <div aria-expanded={open}><ChevronDown /></div>;\n"
        "}\n"
    )
    reindex(root)
    msg = refusal(root)
    assert (
        "disclosure: 2 library files in src/ui/* hold a disclosure toggle (src/ui/Accordion.tsx, src/ui/Disclosure.tsx). Keep one disclosure part"
        in msg
    )


def test_each_app_library_owns_one_disclosure_part(tmp_path: Path) -> None:
    """Per app: two apps that each own a disclosure part pass; a second holder in one app fails. The admin part has its own name, since one part name in two library files of one language is its own finding (#988)."""
    root = build(tmp_path, "web-fixed", ui_library=["src/ui/*", "src/admin/ui/*"])
    (root / "src/admin/ui").mkdir(parents=True)
    (root / "src/ui/Disclosure.tsx").write_text(DISCLOSURE)
    (root / "src/admin/ui/Disclosure.tsx").write_text(
        DISCLOSURE.replace("function Disclosure", "function AdminDisclosure")
    )
    reindex(root)
    validate_whole_project(root)
    (root / "src/admin/ui/Accordion.tsx").write_text(
        "export function Accordion() {\n"
        "  return <details><summary>More</summary>Text</details>;\n"
        "}\n"
    )
    reindex(root)
    msg = refusal(root)
    assert (
        "disclosure: 2 library files in src/admin/ui/* hold a disclosure toggle (src/admin/ui/Accordion.tsx, src/admin/ui/Disclosure.tsx). Keep one disclosure part"
        in msg
    )
    assert "src/ui/* hold" not in msg


def test_two_entries_that_each_name_their_part_disclosure_get_one_part_name_finding(
    tmp_path: Path,
) -> None:
    root = build(tmp_path, "web-fixed", ui_library=["src/ui/*", "src/admin/ui/*"])
    (root / "src/admin/ui").mkdir(parents=True)
    (root / "src/ui/Disclosure.tsx").write_text(DISCLOSURE)
    (root / "src/admin/ui/Disclosure.tsx").write_text(DISCLOSURE)
    reindex(root)
    msg = refusal(root)
    assert (
        "UI library: 2 library files hold a part named Disclosure (src/admin/ui/Disclosure.tsx, src/ui/Disclosure.tsx). Merge them into one part or rename one"
        in msg
    )
    assert "disclosure toggle" not in msg


def test_popup_triggers_and_style_blocks_are_not_disclosure_toggles(
    tmp_path: Path,
) -> None:
    root = disclosure_root(tmp_path)
    (root / "src/ui/SortMenu.tsx").write_text(
        'import { ChevronDown } from "lucide-react";\n'
        "export function SortMenu({ open, setOpen }: { open: boolean; setOpen: (v: boolean) => void }) {\n"
        "  return (\n"
        "    <div>\n"
        '      <button aria-haspopup="menu" aria-expanded={open} className="group">Sort <ChevronDown className="group-aria-expanded:rotate-180"/></button>\n'
        '      <button aria-expanded={open} onClick={() => setOpen(!open)} aria-haspopup="listbox">\n'
        "        Pick <ChevronDown />\n"
        "      </button>\n"
        "    </div>\n"
        "  );\n"
        "}\n"
    )
    (root / "src/ui/Select.vue").write_text(
        "<template>\n"
        '  <div class="trigger" aria-haspopup="listbox"><slot /><span class="chevron" /></div>\n'
        "</template>\n"
        "<style scoped>\n"
        '.trigger[aria-expanded="true"] .chevron { transform: rotate(180deg); }\n'
        "</style>\n"
    )
    reindex(root)
    validate_whole_project(root)


def test_a_chevron_class_inside_a_true_toggle_gives_one_finding(
    tmp_path: Path,
) -> None:
    root = disclosure_root(tmp_path)
    (root / "src/screens/More.tsx").write_text(
        'import { Button } from "../ui/Button";\n'
        'import { ChevronDown } from "lucide-react";\n'
        "export function More({ open }: { open: boolean }) {\n"
        '  return <Button aria-expanded={open} className="group">\n'
        '    More <ChevronDown className="group-aria-expanded:rotate-180" />\n'
        "  </Button>;\n"
        "}\n"
    )
    reindex(root)
    msg = refusal(root)
    assert msg.count("a hand-made disclosure toggle") == 1, msg
    assert (
        "src/screens/More.tsx:4: a hand-made disclosure toggle (aria-expanded with a chevron)"
        in msg
    )
