"""HE-UI-SOURCE (#1718): a page style that changes a library part, and many paint rules under one root switch over the parts."""

import json
from pathlib import Path
from time import process_time

import pytest
from conftest import init
from test_ui_single_source import build, refusal, reindex
from ui_whole import ui_findings_whole
from whole_project import validate_whole_project

from ui_part_style import drawn_tags, style_rules

LIBRARY = ["src/ui/*"]
BUTTON = "src/ui/Button.tsx"
BASE = {
    BUTTON: 'export const Button = (p: P) => <button className={cn("btn", p.className)} />;\n',
    "src/ui/Card.tsx": 'export const Card = () => <div className="card"><p className="card-title stack" /></div>;\n',
    "src/ui/parts.css": ".btn { color: var(--ink); }\n.card { padding: var(--s); }\n.card-title { font: var(--t); }\n.stack { display: grid; }\n",
    "src/pages/Home.tsx": 'import { Button } from "../ui/Button";\n'
    "export const Home = () => (\n"
    '  <main className="stack"><Button\n    onClick={() => 1 > 0}\n    className="promo"\n  /></main>\n'
    ");\n",
}
PAGE = "src/pages/home.css"
STEP = "Add a kind to the part in its own file, or use a kind that the part has. Outside the library, a stylesheet sets only the place of a part, such as its margin."


SWITCH_STEP = "Write each part again with the new look in its own rules, then delete these rules. A theme changes token values under the switch, not parts."


def found(root: Path, extra: dict[str, str]) -> list[str]:
    """The findings of these two rules in the whole-project UI pass."""
    repo = root / "repo"
    if not repo.exists():
        init(repo)
    lines = ui_findings_whole(repo, BASE | extra, ["src/**", "admin/**"], LIBRARY)
    return [line for line in lines if STEP in line or SWITCH_STEP in line]


def rule(selector: str, body: str) -> str:
    return f"{selector} {{\n  {body};\n}}\n"


@pytest.mark.parametrize(
    ("css", "said"),
    [
        (
            rule(".hero .btn", "background: var(--x)"),
            "1: `.hero .btn` can set background",
        ),
        (rule(".btn:hover", "color: var(--x)"), "1: `.btn:hover` sets color"),
        (rule("a, .btn", "border-radius: var(--r)"), "1: `.btn` sets border-radius"),
        (
            "/* a\n b */\n@media (min-width: 40rem) {\n  .btn { padding: 0; margin: 0 }\n}\n",
            "4: `.btn` sets padding",
        ),
        (
            "@layer components {\n  .hero {\n    margin: 0;\n    & .btn { letter-spacing: 0 }\n  }\n}\n",
            "4: `.hero .btn` can set letter-spacing",
        ),
        (
            rule(".btn", "margin: 0; font-weight: 600; color: var(--x)"),
            "1: `.btn` sets font-weight, color",
        ),
    ],
)
def test_a_page_style_that_changes_a_part_is_named(
    tmp_path: Path, css: str, said: str
) -> None:
    assert found(tmp_path, {PAGE: css}) == [
        f"{PAGE}:{said} on the library part Button ({BUTTON}). {STEP}"
    ]


def test_a_class_that_a_screen_gives_to_a_part_is_named(tmp_path: Path) -> None:
    said = f"{PAGE}:1: `.promo` sets background on the library part Button ({BUTTON}). {STEP}"
    css = rule(".promo", "background: var(--x)")
    assert found(tmp_path, {PAGE: css}) == [said]
    for screen in (
        'import { Button as Go } from "@/ui/Button";\nexport const A = () => <Go className={"promo"} />;\n',
        'import { Button } from "@/ui";\nexport const A = () => <Button className={cn("promo", x)} />;\n',
    ):
        extra = {
            PAGE: css,
            "src/pages/Home.tsx": screen,
            "src/ui/index.ts": 'export * from "./Button";\n',
        }
        assert found(tmp_path, extra) == [said], screen


@pytest.mark.parametrize(
    "value",
    ['cn(x, "promo")', 'cn("wide", "promo")', 'on ? "promo" : ""', "`${x} promo`"],
)
def test_a_class_that_is_not_the_first_string_is_named(
    tmp_path: Path, value: str
) -> None:
    screen = f'import {{ Button }} from "../ui/Button";\nexport const A = () => <Button className={{{value}}} />;\n'
    css = {PAGE: rule(".promo", "color: var(--x)")}
    assert found(tmp_path, css | {"src/pages/Home.tsx": screen}) == [
        f"{PAGE}:1: `.promo` sets color on the library part Button ({BUTTON}). {STEP}"
    ]
    other = screen.replace(value, 'cn(kind === "promo" && "wide")')
    assert found(tmp_path, css | {"src/pages/Home.tsx": other}) == []


def test_a_file_with_several_parts_names_them_all(tmp_path: Path) -> None:
    extra = {
        "src/ui/Card.tsx": 'export const Card = () => <div className="card" />;\n'
        'export const CardTitle = () => <p className="card-title" />;\n',
        PAGE: rule(".card-title", "font: var(--t)"),
    }
    assert found(tmp_path, extra) == [
        f"{PAGE}:1: `.card-title` sets font on one of the library parts Card, CardTitle (src/ui/Card.tsx). {STEP}"
    ]


def test_a_class_of_the_part_itself_needs_no_import(tmp_path: Path) -> None:
    """A class that a screen gives to a part from a package import is not read; a class in the part's own file still is."""
    extra = {
        "src/pages/Home.tsx": 'import { Button } from "some-kit";\nexport const A = () => <Button className="promo" />;\n',
        PAGE: rule(".promo, .btn", "color: var(--x)"),
    }
    assert found(tmp_path, extra) == [
        f"{PAGE}:1: `.btn` sets color on the library part Button ({BUTTON}). {STEP}"
    ]


def test_a_class_on_a_single_file_part_is_named(tmp_path: Path) -> None:
    extra = {
        "src/ui/Chip.vue": '<template><b class="chip"><slot /></b></template>\n',
        "src/pages/Shop.vue": '<script setup>\nimport Chip from "../ui/Chip.vue"\n</script>\n'
        '<template><Chip class="sale" /></template>\n',
        "src/pages/shop.scss": "// a { note\n.shop {\n  .sale { color: $red; }\n}\n",
    }
    assert found(tmp_path, extra) == [
        f"src/pages/shop.scss:3: `.shop .sale` can set color on the library part Chip (src/ui/Chip.vue). {STEP}"
    ]


@pytest.mark.parametrize(
    ("css", "screen"),
    [
        (rule(".promo", "margin: 0; grid-area: a; width: 100%; order: 2"), ""),
        (rule(".hero .btn", "--btn-ground: var(--x)"), ""),
        (rule(".hero", "background: var(--x)"), ""),
        (rule(".btn .icon", "color: var(--x)"), ""),
        (rule(".btn.hero", "color: var(--x)"), ""),
        (rule(".btn-row", "padding: 0"), ""),
        (rule(".hero button", "color: var(--x)"), ""),
        (rule("button", "font: inherit"), ""),
        (rule(".promo > *", "color: var(--x)"), ""),
        (rule(".stack", "padding: 0"), ""),
        (rule(".hero:not(.btn)", "color: var(--x)"), ""),
        ("@media print {\n  .btn { color: var(--x); }\n}\n", ""),
        ("@media (forced-colors: active) {\n  .btn { border: 0; }\n}\n", ""),
        ("/* .btn { color: red; } */\n", ""),
        ('.hero::after { content: "} .btn { color: red;"; }\n', ""),
        (
            rule(".promo", "color: var(--x)"),
            'import { Button } from "../ui/Button";\nexport const A = () => <Button icon={<i className="promo" />} />;\n',
        ),
        (
            rule(".promo", "color: var(--x)"),
            'import { Button } from "some-kit";\nexport const A = () => <Button className="promo" />;\n',
        ),
        (
            rule(".promo", "color: var(--x)"),
            'import { Button } from "../ui/Button";\nexport const A = () => <Button>{/* <Button className="promo" /> */}</Button>;\n',
        ),
        (
            rule(".btn", "color: var(--x)"),
            'export const A = () => <a className="btn" />;\n',
        ),
    ],
)
def test_a_page_style_that_changes_no_part_passes(
    tmp_path: Path, css: str, screen: str
) -> None:
    extra = {"src/pages/Home.tsx": screen} if screen else {}
    assert found(tmp_path, {PAGE: css} | extra) == []


@pytest.mark.parametrize(
    "name", ["src/pages/home.module.css", "src/ui/more.css", "src/theme/parts.css"]
)
def test_a_file_that_is_no_page_stylesheet_passes(tmp_path: Path, name: str) -> None:
    css = rule(".hero .btn", "background: var(--x)")
    assert found(tmp_path, {name: css}) == []


def test_a_class_in_an_email_passes(tmp_path: Path) -> None:
    """No page stylesheet reaches an email."""
    mail = 'import { Html } from "@react-email/components";\nexport const Mail = () => <Html><Button className="sale" /></Html>;\n'
    extra = {
        PAGE: rule(".sale", "color: var(--x)"),
        "src/pages/Mail.tsx": f'import {{ Button }} from "../ui/Button";\n{mail}',
    }
    assert found(tmp_path, extra) == []
    page = extra["src/pages/Mail.tsx"].replace("@react-email/components", "./html")
    assert len(found(tmp_path, extra | {"src/pages/Mail.tsx": page})) == 1


def test_a_class_that_no_library_stylesheet_styles_passes(tmp_path: Path) -> None:
    """The page stylesheet can then be the only style of the part."""
    extra = {"src/ui/parts.css": ".card { padding: 0; }\n"}
    assert found(tmp_path, extra | {PAGE: rule(".hero .btn", "color: var(--x)")}) == []


TABS = {
    "src/ui/Tabs.tsx": 'export const Tabs = (p: P) => <div className={cn("tab", p.on && "active")} />;\n',
    "src/ui/tabs.css": ".tab { color: var(--a); }\n.tab.active { color: var(--b); }\n",
}


@pytest.mark.parametrize("selector", [".nav a.active", ".active", ".menu li.active"])
def test_a_state_class_that_a_part_also_uses_passes(
    tmp_path: Path, selector: str
) -> None:
    """A router link sets `active` with no word in the code; the library styles it only together with `.tab`."""
    css = rule(selector, "color: var(--x)")
    assert found(tmp_path, TABS | {PAGE: css}) == []
    css = rule(".hero .tab.active", "color: var(--x)")
    assert found(tmp_path, TABS | {PAGE: css}) == [
        f"{PAGE}:1: `.hero .tab.active` can set color on the library part Tabs (src/ui/Tabs.tsx). {STEP}"
    ]


@pytest.mark.parametrize(
    ("name", "screen"),
    [
        ("a.tsx", "export const A = () => <div className={clsx({ card: on })} />;\n"),
        ("a.tsx", 'export const A = () => <div className="wide\n  card" />;\n'),
        ("a.tsx", "export const A = () => <div className={`wide\n  ${x} card`} />;\n"),
        (
            "a.tsx",
            "export const A = () => <><p>Don't</p><div className=\"card\" /><p>can't</p></>;\n",
        ),
        ("a.vue", '<template><div :class="{ card: on }" /></template>\n'),
        ("a.svelte", "<div class:card={on} />\n"),
        ("a.html", "<div class=card></div>\n"),
    ],
)
def test_a_class_that_a_page_element_carries_in_any_form_passes(
    tmp_path: Path, name: str, screen: str
) -> None:
    css = {PAGE: rule(".card", "color: var(--x)")}
    assert len(found(tmp_path, css)) == 1
    assert found(tmp_path, css | {f"src/pages/{name}": screen}) == []


def test_the_part_that_carries_the_class_is_named(tmp_path: Path) -> None:
    """`type="button"` in another part gives that part no class `button`."""
    extra = {
        "src/ui/Accordion.tsx": 'export const Accordion = () => <i type="button" />;\n',
        "src/ui/Push.tsx": 'export const Push = () => <i className="button" />;\n',
        "src/ui/push.css": ".button { color: var(--a); }\n",
    }
    said = "the library part Push (src/ui/Push.tsx)"
    css = rule(".hero .button", "color: var(--x)")
    assert found(tmp_path, extra | {PAGE: css}) == [
        f"{PAGE}:1: `.hero .button` can set color on {said}. {STEP}"
    ]
    [line] = found(tmp_path, extra | {STYLES: css.replace(".hero", "html.next") * 10})
    assert "paint over the library parts in src/ui/Push.tsx. " in line


@pytest.mark.parametrize(
    ("name", "css"),
    [
        ("home.css", rule(":is(.btn, .x:not(.y)) .hero", "color: var(--x)")),
        ("home.css", rule(".hero:not(.btn, .x:hover:not(.y))", "color: var(--x)")),
        (
            "home.css",
            rule(".hero:not(:is(.a, :where(.b, .btn)))", "color: var(--x)"),
        ),
        ("home.less", ".btn() { color: @x; }\n.hero { .btn(); }\n"),
        ("home.less", ".btn(@a: 1px; @b: 2px) { color: @x; }\n"),
        ("home.scss", ".btn { @at-root .hero { color: $x; } }\n"),
    ],
)
def test_a_selector_list_in_brackets_and_a_mixin_pass(
    tmp_path: Path, name: str, css: str
) -> None:
    assert found(tmp_path, {f"src/pages/{name}": css}) == []


def test_the_whole_selector_with_a_list_in_brackets_is_named(tmp_path: Path) -> None:
    css = rule(".y, :is(.home, .x:not(.y)) .btn", "color: var(--x)")
    assert found(tmp_path, {PAGE: css}) == [
        f"{PAGE}:1: `:is(.home, .x:not(.y)) .btn` can set color on the library part Button ({BUTTON}). {STEP}"
    ]


@pytest.mark.parametrize(
    "selector", [".hero > .btn", ".hero + .btn", ".hero ~ .btn", ".hero .btn:hover"]
)
def test_a_style_with_an_outer_part_only_can_set(tmp_path: Path, selector: str) -> None:
    """The text does not show that the part ever stands there."""
    assert found(tmp_path, {PAGE: rule(selector, "color: var(--x)")}) == [
        f"{PAGE}:1: `{selector}` can set color on the library part Button ({BUTTON}). {STEP}"
    ]


@pytest.mark.parametrize(
    ("selector", "verb"),
    [
        (".btn:where(.hero *)", "can set"),
        (":is(.hero .btn, .x) .btn", "can set"),
        (".btn:nth-child(2n + 1)", "sets"),
        ('.btn[data-note="a > b"]', "sets"),
        (".btn:not(.x, .y)", "sets"),
    ],
)
def test_an_outer_part_inside_brackets_counts(
    tmp_path: Path, selector: str, verb: str
) -> None:
    assert found(tmp_path, {PAGE: rule(selector, "color: var(--x)")}) == [
        f"{PAGE}:1: `{selector}` {verb} color on the library part Button ({BUTTON}). {STEP}"
    ]


def screen_with(value: str) -> str:
    return f'import {{ Button }} from "../ui/Button";\nexport const A = () => <Button className={value} />;\n'


@pytest.mark.parametrize(
    ("name", "css", "value"),
    [
        (
            "home.css",
            rule("mark.on", "background: var(--x)"),
            '{open ? "on" : undefined}',
        ),
        ("home.css", rule(".list div.row:hover", "background: var(--x)"), '"row"'),
        ("home.css", rule("a.btn", "color: var(--x)"), '"row"'),
        ("home.css", rule("a.btn[href]:not(.x)", "color: var(--x)"), '"row"'),
        ("home.scss", "a { &.btn { color: $x; } }\n", '"row"'),
    ],
)
def test_a_tag_that_the_part_never_draws_passes(
    tmp_path: Path, name: str, css: str, value: str
) -> None:
    extra = {f"src/pages/{name}": css, "src/pages/Home.tsx": screen_with(value)}
    assert found(tmp_path, extra) == []


@pytest.mark.parametrize(
    ("selector", "verb"),
    [
        ("button.btn", "sets"),
        ("BUTTON.btn", "sets"),
        (".hero button.btn:hover", "can set"),
        ("#{$tag}.btn", "sets"),
        ("a#{$tag}.btn", "sets"),
    ],
)
def test_a_tag_that_the_part_draws_is_named(
    tmp_path: Path, selector: str, verb: str
) -> None:
    extra = {"src/pages/home.scss": rule(selector, "color: var(--x)")}
    assert found(tmp_path, extra) == [
        f"src/pages/home.scss:1: `{selector}` {verb} color on the library part Button ({BUTTON}). {STEP}"
    ]


BAR = 'export const Bar = () => <i className="btn" />;\n'
KIT = 'import { Icon, Link, Field } from "./kit";\n'


@pytest.mark.parametrize(
    "source",
    [
        'export const Button = ({ as: Tag = "button" }) => <Tag className="btn" />;\n',
        'export const Button = (p: P) => <button asChild={p.asChild} className="btn" />;\n',
        'export const Button = () => <><Slot className="btn" /><button /></>;\n',
        'export const Button = () => <div><Comp />\n<i className="btn" /></div>;\n',
        'export const Button = () => <motion.div className="btn" />;\n',
        KIT + 'export const Button = () => <Link className="btn" />;\n',
        KIT
        + 'export const Button = (p: P) => (p.to ? <Link /> : <button className="btn" />);\n',
        KIT
        + 'export const Button = () => <Link>\n// a <span>\n<span className="btn" /></Link>;\n',
        KIT
        + 'export const Button = (p: P) => <div className="btn"><Field className={p.className} /></div>;\n',
        KIT
        + 'export const Button = (p: P) => <div className="btn"><Field {...p} /></div>;\n',
        'export const Button = () => createElement("a", { className: "btn" });\n',
        'export const Button = () => <button className="btn" />;\nexport const B = styled.a``;\n',
        'export const Button = (p: P) => p.render?.(p) ?? <button className="btn" />;\n',
        'export const Button = (p: P) => <div className="btn">{p.children(p)}</div>;\n',
        'export const Button = (p: P) => <div className="btn" dangerouslySetInnerHTML={p.html} />;\n',
        'export const Button = Kit.Button;\nexport const Bar = () => <i className="btn" />;\n',
        'export const Button = memo(Kit);\nexport const Bar = () => <i className="btn" />;\n',
        'export { Button } from "kit";\nexport const Bar = () => <i className="btn" />;\n',
        'export const Button = () => kit({ className: "btn" });\n',
        'const open = "<b>";\nexport const Button = () => <i className="btn" />;\n',
        'export const Button = () => <span className="btn">Go<a className="btn" /></span>;\n',
        KIT
        + 'export const Button = (p: P) => <b className="btn">Go<Tag className={p.className}>x</Tag></b>;\n',
        KIT
        + 'export const Button = (p: P) => <div className="btn"><Field<Row> className={p.className} /></div>;\n',
        'export const Button = (p: P) => p.renderLink?.(p) ?? <button className="btn" />;\n',
        KIT + "export const Button = memo<P>(Field);\n" + BAR,
        KIT + "export const Button = memo(forwardRef(Field));\n" + BAR,
        KIT + "export const Button = Field as FC<P>;\n" + BAR,
        KIT + "export default Field;\n" + BAR,
    ],
    ids=[
        "as",
        "as-child",
        "slot",
        "variable-element",
        "member-element",
        "component-root",
        "component-root-of-one-branch",
        "a-tag-in-a-comment",
        "child-with-the-class",
        "child-with-a-spread",
        "create-element",
        "styled",
        "render-prop",
        "children-as-a-function",
        "html-text",
        "another-name",
        "wrapped-component",
        "export-from",
        "no-jsx",
        "a-tag-that-never-closes",
        "a-tag-right-after-text",
        "a-component-right-after-text",
        "an-element-with-a-type",
        "a-render-function-with-a-longer-name",
        "wrapped-with-a-type",
        "wrapped-two-times",
        "another-name-with-a-type",
        "default-export",
    ],
)
def test_a_part_that_may_pass_a_tag_on_keeps_the_finding(
    tmp_path: Path, source: str
) -> None:
    extra = {BUTTON: source, PAGE: rule("a.btn", "color: var(--x)")}
    [line] = found(tmp_path, extra)
    assert line.startswith(f"{PAGE}:1: `a.btn` sets color on ")
    assert f" ({BUTTON}). " in line


@pytest.mark.parametrize("text", ["const A: x ", "<b {", "export {", "export default "])
def test_a_long_line_that_never_ends_is_read_fast(text: str) -> None:
    start = process_time()
    assert drawn_tags("src/ui/A.tsx", text * (100_000 // len(text))) is None
    assert process_time() - start < 2


def test_a_component_inside_an_element_of_the_part_hides_no_tag(tmp_path: Path) -> None:
    source = (
        KIT + "export const Button = forwardRef<HTMLButtonElement, P>((p, ref) => (\n"
        '  <button ref={ref} className={cn("btn", p.className)} onClick={() => 1 > 0}>\n'
        '    {p.busy && <Icon name="wait" />}\n'
        "    <span>{p.children}</span>\n"
        "  </button>\n"
        "));\n"
    )
    css = rule("a.btn", "color: var(--x)")
    assert found(tmp_path, {BUTTON: source, PAGE: css}) == []


def test_the_part_that_draws_the_tag_is_named(tmp_path: Path) -> None:
    """Two parts hold the class; only one of them draws the tag."""
    extra = {
        "src/ui/A.tsx": 'export const A = () => <div className="chip" />;\n',
        "src/ui/B.tsx": 'export const B = () => <b className="chip" />;\n',
        "src/ui/chip.css": ".chip { color: var(--a); }\n",
        PAGE: rule("b.chip", "color: var(--x)"),
    }
    assert found(tmp_path, extra) == [
        f"{PAGE}:1: `b.chip` sets color on the library part B (src/ui/B.tsx). {STEP}"
    ]


def test_a_file_that_is_no_jsx_file_keeps_the_finding(tmp_path: Path) -> None:
    extra = {
        "src/ui/Chip.vue": '<template><b class="chip"><slot /></b></template>\n',
        "src/ui/chip.css": ".chip { color: var(--a); }\n",
        PAGE: rule("a.chip", "color: var(--x)"),
    }
    assert found(tmp_path, extra) == [
        f"{PAGE}:1: `a.chip` sets color on the library part Chip (src/ui/Chip.vue). {STEP}"
    ]


def test_a_stylesheet_with_blocks_that_never_close_stays_small() -> None:
    """Each open block multiplies the selectors around it, so a broken file could fill the memory."""
    text = ".a, .b { color: red;\n" * 16 + "}\n" * 16
    assert sum(len(block.selectors) for block in style_rules("a.css", text)) < 5000
    nested = ".a { .b { .c { .d { .e { .f { color: red } } } } } }"
    [block] = style_rules("a.scss", nested)
    assert block.selectors == [".a .b .c .d .e .f"]


def test_another_app_of_the_repository_is_not_judged(tmp_path: Path) -> None:
    init(tmp_path / "repo")
    for app in ("src", "admin"):
        (tmp_path / "repo" / app).mkdir()
        (tmp_path / "repo" / app / "package.json").write_text("{}\n")
    css = rule(".btn, .promo", "color: var(--x)")
    assert found(tmp_path, {"admin/a.css": css}) == []
    assert len(found(tmp_path, {PAGE: css})) == 1


def paint(switch: str, count: int, body: str = "background: var(--x)") -> str:
    return "".join(rule(f"{switch} .btn:nth-child({n})", body) for n in range(count))


LAYOUT = "src/pages/Layout.tsx"
STYLES = "src/ui/next.css"


@pytest.mark.parametrize(
    ("switch", "label", "layout"),
    [
        ('html[data-look="next"]', "[data-look=next]", ""),
        (":root.next-look", ".next-look", ""),
        ("body.next-look main", ".next-look", ""),
        (
            "[data-look=next]",
            "[data-look=next]",
            "export const L = () => <html data-look={look}><body /></html>;\n",
        ),
        (
            ".next-look",
            ".next-look",
            'export const L = () => <html><body className="next-look" /></html>;\n',
        ),
        (
            ".next-look",
            ".next-look",
            'document.documentElement.classList.add("next-look");\n',
        ),
        (
            "[data-new-look]",
            "[data-new-look]",
            'document.body.dataset.newLook = "on";\n',
        ),
    ],
)
def test_many_rules_under_one_root_switch_are_named(
    tmp_path: Path, switch: str, label: str, layout: str
) -> None:
    extra = {LAYOUT: layout} if layout else {}
    assert found(tmp_path, extra | {STYLES: paint(switch, 9)}) == []
    assert found(tmp_path, extra | {STYLES: paint(switch, 10)}) == [
        f"{STYLES}:1: 10 rules under the root switch `{label}` paint over the library parts in {BUTTON}. {SWITCH_STEP}"
    ]


def test_the_rules_of_one_switch_are_counted_over_all_stylesheets(
    tmp_path: Path,
) -> None:
    nested = "\n:root.next {\n" + ".card { border: 0; }\n" * 6 + "}\n"
    extra = {STYLES: nested, "src/ui/more.css": paint("html.next", 4)}
    assert found(tmp_path, extra) == [
        f"src/ui/more.css:1: 4 rules under the root switch `.next` paint over the library parts in {BUTTON}. {SWITCH_STEP}",
        f"{STYLES}:3: 6 rules under the root switch `.next` paint over the library parts in src/ui/Card.tsx. {SWITCH_STEP}",
    ]


def test_a_long_list_of_painted_files_is_cut(tmp_path: Path) -> None:
    parts = {
        f"src/ui/P{n}.tsx": f'export const P{n} = () => <i className="p-{n}x" />;\n'
        for n in range(7)
    }
    css = "".join(rule(f"html.next .p-{n}x", "color: var(--x)") * 2 for n in range(7))
    [line] = found(tmp_path, parts | {STYLES: css})
    assert "14 rules under the root switch `.next` paint over" in line
    assert (
        "src/ui/P0.tsx, src/ui/P1.tsx, src/ui/P2.tsx, src/ui/P3.tsx, src/ui/P4.tsx and 2 more. "
        in line
    )


@pytest.mark.parametrize(
    "css",
    [
        "html.next {\n" + "  --a: var(--b);\n" * 30 + "}\n",
        paint("html.next", 30, "--btn-ground: var(--x)"),
        paint("html.next", 30, "padding: var(--x)"),
        paint("html.dark", 30),
        paint('html[data-theme="dark"]', 30),
        paint("html.darkMode", 30),
        paint("html.high-contrast", 30),
        paint("html[dir=rtl]", 30),
        paint("html[lang=ar]", 30),
        paint(".next", 30),
        paint("html", 30),
        "".join(rule(f"html.next .hero-{n}", "color: var(--x)") for n in range(30)),
        "".join(rule(".btn", "color: var(--x)") for _ in range(30)),
        rule("html.next .stack", "color: var(--x)") * 30,
    ],
    ids=[
        "tokens",
        "part-properties",
        "sizes",
        "dark-class",
        "dark-theme",
        "dark-mode-in-one-word",
        "contrast",
        "direction",
        "language",
        "a-class-that-is-not-on-the-root",
        "no-switch",
        "page-elements",
        "the-part-itself",
        "a-class-that-a-screen-uses",
    ],
)
def test_a_root_switch_that_paints_no_second_look_passes(
    tmp_path: Path, css: str
) -> None:
    assert found(tmp_path, {STYLES: css}) == []


def test_typed_colours_under_a_dark_switch_are_named_by_the_colour_rule(
    tmp_path: Path,
) -> None:
    init(tmp_path / "repo")

    def typed(name: str, body: str) -> int:
        texts = BASE | {name: paint("html.dark", 10, body)}
        lines = ui_findings_whole(tmp_path / "repo", texts, ["src/**"], LIBRARY)
        assert not [line for line in lines if SWITCH_STEP in line]
        return sum(line.startswith(name) and "a colour typed" in line for line in lines)

    assert typed(STYLES, "background: #111213") == 10
    assert typed(STYLES, "background: var(--x)") == 0
    assert typed("src/theme/dark.css", "background: #111213") == 0


def test_no_comment_and_no_empty_setting_turns_the_rules_off(tmp_path: Path) -> None:
    note = "/* hard-eng-ignore */\n"
    page = note + rule(".btn", "color: var(--x) /* hard-eng-ignore */")
    sheet = note + paint("html.next", 10)
    assert len(found(tmp_path, {PAGE: page, STYLES: sheet})) == 2
    root = build(tmp_path, "web-fixed")
    settings = root / "hard-eng.gates.json"
    data = json.loads(settings.read_text())
    data["shipping"]["ui_paths"] = []
    settings.write_text(json.dumps(data))
    assert "add them to ui_paths." in refusal(root)


def test_the_full_check_refuses_the_paint_and_passes_the_rebuilt_part(
    tmp_path: Path,
) -> None:
    """The fixture of the issue: a button with old classes that a root switch and a page repaint fails two times; written once with tokens, it passes."""
    root = build(tmp_path, "web-fixed")
    (root / "src/ui/Button.tsx").write_text(
        'export const Button = () => <button className="old-btn" />;\n'
    )
    (root / "src/screens/Pay.tsx").write_text(
        'import { Button } from "../ui/Button";\n'
        "export function Pay() { return <Button />; }\n"
    )
    own = ".old-btn { color: var(--color-ink); }\n"
    sheet = root / "src/ui/button.css"
    sheet.write_text(own + paint("html.next", 10).replace(".btn", ".old-btn"))
    page = root / "src/screens/pay.css"
    page.write_text(rule(".pay .old-btn", "color: var(--color-brand)"))
    reindex(root)
    message = refusal(root)
    assert "src/screens/pay.css:1: `.pay .old-btn` can set color on" in message
    assert "src/ui/button.css:2: 10 rules under the root switch `.next`" in message
    sheet.write_text(own)
    page.write_text(rule(".pay .old-btn", "margin: 0"))
    validate_whole_project(root)
