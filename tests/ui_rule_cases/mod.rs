//! The rules for the code of screens.

use super::ws::ready;
use super::{Fine, assert_own, at, check, commit, put};

const LAYERS: &str = "packages/shared/src/atoms/Row.tsx";
const PAGE: &str = "packages/app/src/routes/Home.tsx";

fn page(body: &str) -> String {
    format!(
        "export function Home({{ open, isLoading }}: {{ open: boolean; isLoading: boolean }}) {{\n{body}\n}}\n"
    )
}

#[test]
fn a_screen_is_judged_by_each_rule_for_screens_and_a_shared_part_may_hold_the_style() -> Fine {
    let repo = ready("ui-each")?;
    put(
        &repo,
        LAYERS,
        "import { Panel } from \"../organisms/Panel\";\nexport const Row = () => <Panel />;\n",
    )?;
    put(
        &repo,
        "packages/shared/src/organisms/Panel.tsx",
        "export const Panel = () => <button type=\"button\" className=\"flex p-4\" />;\n",
    )?;
    put(
        &repo,
        PAGE,
        page(
            "  if (isLoading) return <Spinner />;\n  return (\n    <main>\n      <button type=\"button\" />\n      <details />\n      <p className=\"flex bg-card\" />\n      <p title=\"#a1b2c3\" color=\"#a1b2c3\" />\n    </main>\n  );",
        ),
    )?;
    let native = "app/lib/features/home/home_screen.dart";
    put(
        &repo,
        native,
        "import 'package:flutter/widgets.dart';\n\nfinal box = DecoratedBox(\n  decoration: BoxDecoration(),\n  padding: EdgeInsets.all(8),\n);\n",
    )?;
    put(
        &repo,
        "app/lib/core/widgets/box.dart",
        "import 'package:flutter/widgets.dart';\n\nfinal box = Padding(\n  padding: EdgeInsets.all(8),\n);\n",
    )?;
    put(
        &repo,
        "packages/shared/src/sizes.ts",
        "export const row = { padding: 12 };\n",
    )?;
    let wanted = [
        at(LAYERS, 1, "ui-atomic-layers"),
        at(PAGE, 2, "ui-loading-states"),
        at(PAGE, 5, "ui-base-elements-in-library"),
        at(PAGE, 6, "ui-disclosure-part"),
        at(PAGE, 7, "ui-screen-styling"),
        at(PAGE, 8, "ui-typed-values"),
        at(native, 4, "ui-screen-styling"),
        at(native, 5, "ui-screen-styling"),
    ];
    assert_own(&repo, &wanted, false)
}

#[test]
fn the_folder_that_the_project_names_takes_the_place_of_the_usual_ones() -> Fine {
    let mut repo = ready("ui-named")?;
    put(
        &repo,
        "hard-eng.json",
        "{\"schema_version\":1,\"deploy_units\":[],\"screens\":{\"pages\":[\"packages/app/src/routes\"],\"library\":[\"packages/shared/src/kit\"]}}\n",
    )?;
    commit(&mut repo)?;
    let part = "export const Save = () => <button type=\"button\" />;\n";
    put(&repo, "packages/shared/src/kit/Save.tsx", part)?;
    put(&repo, "packages/shared/src/ui/Save.tsx", part)?;
    let wanted = [at(
        "packages/shared/src/ui/Save.tsx",
        1,
        "ui-base-elements-in-library",
    )];
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_colour_name_that_the_project_defines_is_its_token_and_another_name_of_tailwind_is_not() -> Fine
{
    let mut repo = ready("ui-colours")?;
    put(
        &repo,
        "packages/app/src/app.css",
        "@theme {\n  --color-gray-700: #334455;\n}\n",
    )?;
    put(
        &repo,
        "packages/app/tailwind.config.ts",
        "export default { theme: { extend: { colors: { red: { 50: \"#ffeeee\" }, white: \"#ffffff\" } } } };\n",
    )?;
    commit(&mut repo)?;
    let file = "packages/shared/src/ui/Note.tsx";
    put(
        &repo,
        file,
        "export const Note = () => (\n  <p className=\"bg-red-50 text-gray-700\">\n    <b className=\"bg-white text-gray-700/50\" />\n    <i className=\"text-gray-700 bg-red-500\" />\n  </p>\n);\n",
    )?;
    assert_own(&repo, &[at(file, 4, "ui-typed-values")], false)
}

#[test]
fn a_loading_view_with_a_skeleton_in_another_file_is_free_and_one_with_a_spinner_is_not() -> Fine {
    let mut repo = ready("ui-skeleton")?;
    put(
        &repo,
        "packages/shared/src/ui/Bone.tsx",
        "export const Bone = () => <div className=\"animate-pulse\" />;\nexport const Wheel = () => <svg />;\n",
    )?;
    put(
        &repo,
        "packages/app/src/routes/Waiting.tsx",
        "export function ListWaiting() {\n  return <Bone />;\n}\n",
    )?;
    commit(&mut repo)?;
    put(
        &repo,
        PAGE,
        page(
            "  if (isLoading) return <ListWaiting />;\n  if (isLoading) return <Wheel />;\n  return (\n    <main>\n      <Suspense fallback={<ListWaiting />}>\n        <List />\n      </Suspense>\n      {open || isLoading ? null : <List />}\n      {isLoading ? null : <ListWaiting />}\n    </main>\n  );",
        ),
    )?;
    let wanted = [
        at(PAGE, 3, "ui-loading-states"),
        at(PAGE, 10, "ui-loading-states"),
    ];
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_page_with_a_plain_ampersand_in_its_text_is_read_and_one_that_is_broken_is_named() -> Fine {
    let repo = ready("ui-ampersand")?;
    put(
        &repo,
        PAGE,
        page(
            "  return (\n    <main>\n      <h2>Location & Address, R&D</h2>\n      <a href=\"/a?b=1&c=2\">{open && isLoading}</a>\n      <button type=\"button\">Send</button>\n    </main>\n  );",
        ),
    )?;
    assert_own(&repo, &[at(PAGE, 6, "ui-base-elements-in-library")], false)
}

#[test]
fn a_class_list_beside_a_value_is_read_and_a_text_with_one_such_word_is_not() -> Fine {
    let repo = ready("ui-classes")?;
    put(
        &repo,
        PAGE,
        "export function Home({ mark, best }: { mark: number; best: number }) {\n  const root = `overflow-hidden rounded-2xl ${mark}`.trim();\n  const note = `fixed ${mark}`;\n  const key = `flex-${mark}`;\n  return (\n    <main id={root} title={note + key}>\n      <Star\n        className={`size-5 rounded-full ${mark <= best\n          ? \"on\"\n          : \"off\"}`}\n      />\n      <Star title={`block ${mark < 2 ? \"one\" : \"two\"}`} />\n    </main>\n  );\n}\n",
    )?;
    let wanted = [
        at(PAGE, 2, "ui-screen-styling"),
        at(PAGE, 8, "ui-screen-styling"),
    ];
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_branch_that_waits_for_nothing_and_a_function_that_draws_nothing_owe_no_skeleton() -> Fine {
    let mut repo = ready("ui-loaded")?;
    put(
        &repo,
        "packages/shared/src/ui/Bone.tsx",
        "export const Bone = () => <div className=\"animate-pulse\" />;\n",
    )?;
    commit(&mut repo)?;
    put(
        &repo,
        PAGE,
        "function words(state: State) {\n  if (state.status === \"loading\") return null;\n  return \"none\";\n}\n\nfunction Waiting() {\n  return <Bone />;\n}\n\nexport function Totals({ page, isLoading }: Props) {\n  if (page === null) {\n    if (!isLoading) return null;\n    return <Bone />;\n  }\n  return <Row title={words(page)} />;\n}\n\nexport function Home({ draft, state, isLoading }: Props) {\n  if (draft === null && state.status === \"loading\") return <Waiting />;\n  if (isLoading) return null;\n  return <Row title={draft} />;\n}\n",
    )?;
    assert_own(&repo, &[at(PAGE, 20, "ui-loading-states")], false)
}

const SHARED: &str = "export const Bone = () => <div className=\"animate-pulse\" />;\nexport const Card = ({ children }: P) => <section>{children}</section>;\nexport function Table() {\n  return (\n    <table>\n      <Bone />\n    </table>\n  );\n}\n";

/// A page for each line, that starts with the loading view, and the lines of the rule in them.
fn waiting(label: &str, views: &[(&str, bool)]) -> Fine {
    let mut repo = ready(label)?;
    put(&repo, "packages/shared/src/ui/parts.tsx", SHARED)?;
    commit(&mut repo)?;
    let mut wanted = Vec::new();
    for (number, (view, is_wrong)) in views.iter().enumerate() {
        let file = format!("packages/app/src/routes/P{number}.tsx");
        let text = format!(
            "export function P{number}({{ isLoading, data, open, q, r }}: P) {{\n  {view}\n}}\n"
        );
        put(&repo, &file, text)?;
        if *is_wrong {
            wanted.push(at(&file, 2, "ui-loading-states"));
        }
    }
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_view_that_waits_on_two_conditions_owes_a_skeleton_unless_it_also_shows_when_nothing_loads()
-> Fine {
    waiting(
        "ui-two-conditions",
        &[
            (
                "if (isLoading || !data) return <Spinner />; return <Table />;",
                true,
            ),
            (
                "if (!data || isLoading) return <p>Please wait</p>; return <Table />;",
                true,
            ),
            (
                "if (q.isPending || data === undefined) return null; return <Table />;",
                true,
            ),
            (
                "if (isLoading && !data) { return <Spinner />; } return <Table />;",
                true,
            ),
            (
                "return <main>{q.isLoading || r.isLoading ? <Spinner /> : <Table />}</main>;",
                true,
            ),
            (
                "return <main>{(isLoading || !data) && <Spinner />}</main>;",
                true,
            ),
            (
                "return <main>{open && isLoading && <Spinner />}</main>;",
                true,
            ),
            (
                "if (isLoading || !data) return <Bone />; return <Table />;",
                false,
            ),
            (
                "if (isLoading || open) return <Panel />; return <Table />;",
                false,
            ),
            (
                "return <main>{isLoading || open ? null : <Table />}</main>;",
                false,
            ),
            (
                "if (!(isLoading || !data)) return <Table />; return <Bone />;",
                false,
            ),
            (
                "return <main>{!isLoading && open ? <Table /> : <Panel />}</main>;",
                false,
            ),
        ],
    )
}

#[test]
fn a_loading_view_is_judged_by_all_its_own_parts_and_by_no_part_of_the_page_after_it() -> Fine {
    waiting(
        "ui-own-view",
        &[
            (
                "if (isLoading) return <p>Please wait</p>; return <Table />;",
                true,
            ),
            (
                "return <main>{isLoading ? <p>Please wait</p> : <Table />}</main>;",
                true,
            ),
            (
                "return <main>{isLoading ? <div className=\"animate-pulse\">wait</div> : <Table />}</main>;",
                true,
            ),
            (
                "if (isLoading) return <Card><p>Please wait</p></Card>; return <Table />;",
                true,
            ),
            (
                "if (isLoading) return <div className=\"spin line\" />; return <Table />;",
                true,
            ),
            (
                "if (isLoading) return <Card><Bone /></Card>; return <Table />;",
                false,
            ),
            (
                "if (isLoading) return <div className=\"line\" />; return <Table />;",
                false,
            ),
            (
                "if (isLoading) return <ul>{[1, 2].map((n) => <li key={n} className=\"line\" />)}</ul>; return <Table />;",
                false,
            ),
            (
                "return <Button>{isLoading ? <Spinner /> : <Icon />}</Button>;",
                false,
            ),
            (
                "return <main>{isLoading ? <Spinner /> : <Button>Send</Button>}</main>;",
                false,
            ),
        ],
    )
}

#[test]
fn a_loading_view_keeps_the_frame_of_its_page_and_the_view_of_a_route_draws_a_skeleton() -> Fine {
    let mut repo = ready("ui-frame")?;
    put(&repo, "packages/shared/src/ui/parts.tsx", SHARED)?;
    commit(&mut repo)?;
    put(
        &repo,
        PAGE,
        page("  if (isLoading) return <Bone />;\n  return <h1>Home</h1>;"),
    )?;
    let route = "packages/app/src/app/home/loading.tsx";
    put(
        &repo,
        route,
        "export default function Waiting() {\n  return <p>Please wait</p>;\n}\n",
    )?;
    put(
        &repo,
        "packages/app/src/app/list/loading.tsx",
        "export default function Waiting() {\n  return <Bone />;\n}\n",
    )?;
    let wanted = [
        at(route, 1, "ui-loading-states"),
        at(PAGE, 2, "ui-loading-states"),
    ];
    assert_own(&repo, &wanted, false)
}

#[test]
fn mail_and_pictures_may_copy_the_values_of_tokens_and_a_printed_page_is_no_screen() -> Fine {
    let mut repo = ready("ui-copies")?;
    put(
        &repo,
        "packages/app/src/app.css",
        "@theme {\n  --color-brand: #334455;\n  --spacing-lg: 1.75rem;\n}\n",
    )?;
    commit(&mut repo)?;
    let mail = "packages/app/src/emails/Hello.tsx";
    let body = "    <p style={{ color: \"#345\", padding: \"28px\" }}>a</p>\n    <p style={{ color: \"#a1b2c3\" }}>a</p>\n";
    put(
        &repo,
        mail,
        format!(
            "import {{ Html }} from \"@react-email/components\";\nexport const Hello = () => (\n  <Html>\n{body}  </Html>\n);\n"
        ),
    )?;
    let picture = "packages/app/src/app/opengraph-image.tsx";
    put(
        &repo,
        picture,
        format!(
            "import {{ ImageResponse }} from \"next/og\";\nexport const image = new ImageResponse(\n  <div>\n{body}  </div>,\n);\n"
        ),
    )?;
    put(&repo, PAGE, page("  return <p color=\"#334455\" />;"))?;
    let printed = |name: &str| {
        format!(
            "import 'package:flutter/material.dart';\nimport 'package:{name}.dart' as pw;\n\nfinal box = pw.Padding(\n  padding: pw.EdgeInsets.all(8),\n);\n"
        )
    };
    put(
        &repo,
        "app/lib/features/bill/bill_page.dart",
        printed("pdf/widgets"),
    )?;
    put(
        &repo,
        "app/lib/features/bill/bill_print.dart",
        printed("printing/printing"),
    )?;
    let wanted = [
        at(picture, 5, "ui-typed-values"),
        at(mail, 5, "ui-typed-values"),
        at(PAGE, 2, "ui-typed-values"),
    ];
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_folder_is_shared_by_its_name_and_the_one_above_it_and_a_swift_screen_is_judged() -> Fine {
    let repo = ready("ui-folders")?;
    let part = "export const Save = () => <button type=\"button\" />;\n";
    let screen = "packages/shared/src/ui/pages/Save.tsx";
    let own = "packages/app/src/orders/components/Save.tsx";
    for file in [screen, own, "packages/app/src/shared/components/Save.tsx"] {
        put(&repo, file, part)?;
    }
    let swift = "ios/Home/HomeView.swift";
    put(
        &repo,
        swift,
        "import SwiftUI\n\nstruct HomeView: View {\n  var body: some View {\n    Text(\"a\").padding(12)\n  }\n}\n",
    )?;
    let wanted = [
        at(swift, 5, "ui-screen-styling"),
        at(own, 1, "ui-base-elements-in-library"),
        at(screen, 1, "ui-base-elements-in-library"),
    ];
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_screen_may_place_its_parts_and_not_give_them_a_look() -> Fine {
    let mut repo = ready("ui-placing")?;
    put(
        &repo,
        "packages/app/src/app.css",
        "@import \"./tokens.css\";\n",
    )?;
    put(
        &repo,
        "packages/app/src/tokens.css",
        ":root {\n  --ink: 1;\n}\n",
    )?;
    put(
        &repo,
        "packages/app/src/routes/hero.css",
        ".hero {\n  top: 0;\n}\n",
    )?;
    commit(&mut repo)?;
    let lines = [
        ("import \"../app.css\";", true),
        ("import \"./hero.css\";", false),
        ("import sheet from \"../app.css\";", false),
        ("const FILL = { width: \"100%\", height: \"100%\" };", true),
        ("const NOTE = { margin: 0, color: \"var(--ink)\" };", true),
        ("const TONE = \"var(--ink)\";", true),
        ("const tick = (at: number) => ({ left: `${at}%` });", true),
        (
            "const mark = (at: number) => ({ left: `${at}%`, fontSize: `${at}px` });",
            true,
        ),
        ("export const Home = ({ at, wide }: Props) => (", true),
        ("  <main>", true),
        ("    <p className=\"contents\" />", true),
        (
            "    <p className={`contents [&_b]:min-h-11 ${wide ? \"\" : \"[&_nav]:invisible\"}`} />",
            true,
        ),
        (
            "    <p className={`grid gap-x-4 @lg:gap-x-6 ${wide ? \"grid-cols-2\" : \"grid-cols-[repeat(2,1fr)]\"}`} />",
            true,
        ),
        (
            "    <p className={cn(\"flex -mt-2 md:hidden\", wide && \"!w-full text-center\")} />",
            true,
        ),
        (
            "    <p className={`${look(\"primary\", \"md\")} w-full`} />",
            true,
        ),
        (
            "    <p style={{ width: `${at}%`, marginTop: \"var(--gap)\" }} />",
            true,
        ),
        ("    <p style={FILL} />", true),
        ("    <p style={wide ? FILL : undefined} />", true),
        ("    <p style={{ ...FILL, zIndex: at }} />", true),
        ("    <p style={tick(at)} />", true),
        ("    <p style={{ \"--at\": at }} />", true),
        ("    <p className=\"flex bg-card\" />", false),
        ("    <p className=\"flex text-lg\" />", false),
        ("    <p className=\"grid hover:rounded-md\" />", false),
        ("    <p className=\"p-4 border-t\" />", false),
        ("    <p className=\"p-4 shadow\" />", false),
        ("    <p className=\"flex inset-shadow-sm\" />", false),
        ("    <p className=\"inset-ring-2 inset-0\" />", false),
        ("    <p className=\"flex font-bold\" />", false),
        ("    <p className=\"uppercase\" />", false),
        ("    <p className=\"flex [&_b]:bg-card\" />", false),
        ("    <p className=\"flex [color:var(--ink)]\" />", false),
        (
            "    <p className={`flex ${wide ? \"p-2\" : \"bg-card\"}`} />",
            false,
        ),
        (
            "    <p className={cn(\"flex\", wide && \"text-muted flex\")} />",
            false,
        ),
        (
            "    <p className={`${look(\"uppercase\")} w-full`} />",
            false,
        ),
        ("    <p className={`${look(\"bg-card\")} w-full`} />", false),
        (
            "    <p className=\"flex\" style={{ color: TONE }} />",
            false,
        ),
        ("    <p style={{ width: at, background: TONE }} />", false),
        ("    <p style={NOTE} />", false),
        ("    <p style={{ ...NOTE, width: at }} />", false),
        ("    <p style={wide ? FILL : NOTE} />", false),
        ("    <p style={mark(at)} />", false),
        ("    <p style={{ \"--tone\": TONE }} />", false),
        ("    <p style={given} />", false),
        ("  </main>", true),
        (");", true),
    ];
    let body: Vec<&str> = lines.iter().map(|(line, _)| *line).collect();
    put(&repo, PAGE, body.join("\n") + "\n")?;
    let native = "app/lib/features/home/home_screen.dart";
    put(
        &repo,
        native,
        "import 'package:flutter/widgets.dart';\n\nfinal box = Padding(\n  padding: EdgeInsets.all(Space.md),\n);\nfinal raw = EdgeInsets.symmetric(\n  horizontal: 13,\n);\nfinal none = EdgeInsets.all(0);\nfinal look = BoxDecoration(borderRadius: BorderRadius.zero);\nfinal text = TextStyle();\n",
    )?;
    let swift = "ios/Home/HomeView.swift";
    put(
        &repo,
        swift,
        "import SwiftUI\n\nstruct HomeView: View {\n  var body: some View {\n    Text(\"a\")\n      .padding(.top, Space.md)\n      .padding(12)\n      .shadow(radius: Space.md)\n  }\n}\n",
    )?;
    let mut wanted: Vec<String> = lines
        .iter()
        .enumerate()
        .filter(|(_, (_, is_free))| !is_free)
        .map(|(row, _)| at(PAGE, row + 1, "ui-screen-styling"))
        .collect();
    wanted.extend([6, 10, 11].map(|line| at(native, line, "ui-screen-styling")));
    wanted.extend([7, 8].map(|line| at(swift, line, "ui-screen-styling")));
    assert_own(&repo, &wanted, false)
}

#[test]
fn the_parts_of_a_pdf_and_of_a_drawn_picture_may_hold_their_look_and_a_page_beside_them_may_not()
-> Fine {
    let mut repo = ready("ui-drawn")?;
    put(
        &repo,
        "packages/app/src/app.css",
        "@theme {\n  --color-brand: #334455;\n}\n",
    )?;
    let theme = "packages/app/src/pdf/theme.ts";
    put(
        &repo,
        theme,
        "export type Pdf = typeof import(\"@react-pdf/renderer\");\nexport const styles = { padding: 12, color: \"#a1b2c3\" };\n",
    )?;
    put(
        &repo,
        "packages/app/src/app/card/route.tsx",
        "import { ImageResponse } from \"next/og\";\nimport { Card, Both, Two } from \"../../cards\";\nexport const GET = () => new ImageResponse(<Card />);\nexport const PUT = () => new ImageResponse(<Both />);\nexport const PATCH = () => new ImageResponse(<Two />);\n",
    )?;
    put(
        &repo,
        "packages/app/src/routes/Shop.tsx",
        "export const Shop = () => [<Both />, <Both2 />];\n",
    )?;
    commit(&mut repo)?;
    put(
        &repo,
        "packages/app/src/pdf/Header.tsx",
        "import type { Pdf } from \"./theme\";\nexport const Header = ({ pdf }: { pdf: Pdf }) => (\n  <pdf.View style={{ padding: 12, color: \"#a1b2c3\" }} />\n);\n",
    )?;
    put(
        &repo,
        "packages/app/src/pdf/bill.tsx",
        "export async function bill() {\n  const { Page, View } = await import(\"@react-pdf/renderer\");\n  return <Page style={{ padding: 12 }}><View style={{ color: \"#a1b2c3\" }} /></Page>;\n}\n",
    )?;
    let download = "packages/app/src/routes/Download.tsx";
    put(
        &repo,
        download,
        "import type { Pdf } from \"../pdf/theme\";\nexport const Download = ({ pdf }: { pdf: Pdf }) => (\n  <Panel style={{ color: \"#a1b2c3\" }} />\n);\n",
    )?;
    let mixed = "packages/app/src/routes/Mixed.tsx";
    put(
        &repo,
        mixed,
        "import type { Pdf } from \"../pdf/theme\";\nexport const Mixed = ({ pdf }: { pdf: Pdf }) => (\n  <div style={{ color: \"#a1b2c3\" }}><pdf.View /></div>\n);\n",
    )?;
    let bill = "packages/app/src/routes/Bill.tsx";
    put(
        &repo,
        bill,
        "export async function bill() {\n  const { Page } = await import(\"@react-pdf/renderer\");\n  return <Page />;\n}\nexport const Bill = () => <Panel className=\"rounded-lg\" />;\n",
    )?;
    let card = "packages/app/src/cards/Card.tsx";
    put(
        &repo,
        card,
        "export const Card = () => (\n  <div style={{ padding: 24, color: \"#334455\" }}>\n    <p style={{ color: \"#a1b2c3\" }} />\n  </div>\n);\n",
    )?;
    let both = "packages/app/src/cards/Both.tsx";
    put(
        &repo,
        both,
        "export const Both = () => (\n  <div style={{ padding: 24, color: \"red\" }} />\n);\n",
    )?;
    let two = "packages/app/src/cards/Two.tsx";
    put(
        &repo,
        two,
        "export const Two = () => <img />;\nexport const Both2 = () => (\n  <div style={{ padding: 24, color: \"red\" }} />\n);\n",
    )?;
    let mut wanted = vec![
        at(card, 3, "ui-typed-values"),
        at(bill, 5, "ui-screen-styling"),
    ];
    for (file, line) in [(download, 3), (mixed, 3), (both, 2), (two, 3)] {
        wanted.push(at(file, line, "ui-screen-styling"));
        wanted.push(at(file, line, "ui-typed-values"));
    }
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_loading_part_that_the_design_names_is_free_and_another_spinner_is_not() -> Fine {
    let mut repo = ready("ui-agreed")?;
    put(
        &repo,
        "DESIGN.md",
        "# Design\n\n- Atoms: `Button`, `LoadingSpinner`.\n- **Loading:** lists show skeletons; whole screens show a\n  centred `SpinnerStatus`. Never show a bare `Spinner`. A choice is a `Panel`.\n",
    )?;
    commit(&mut repo)?;
    put(
        &repo,
        PAGE,
        "const LABELS = { rows: \"Loading rows\" };\nconst ROWS = [<Skeleton />];\nconst Rows = () => <List rows={ROWS} />;\nexport function Home({ isLoading, data }: Props) {\n  if (isLoading) return <SpinnerStatus>Loading rows</SpinnerStatus>;\n  if (isLoading) return <Rows />;\n  if (isLoading) return <Spinner />;\n  if (isLoading) return <Panel>Loading rows</Panel>;\n  if (isLoading) return <LoadingSpinner />;\n  return (\n    <main title={LABELS.rows}>\n      {isLoading ? \"Loading rows\" : <List />}\n      <Screen label=\"Loading rows\" />\n      <p>Loading rows…</p>\n    </main>\n  );\n}\n",
    )?;
    let wanted = [7, 8, 9, 12, 14].map(|line| at(PAGE, line, "ui-loading-states"));
    assert_own(&repo, &wanted, false)
}

const THEME: &str = "@source \"../../ui/src/*.tsx\";\n@import url(\"https://fonts.googleapis.com/css2?family=Inter\");\n@import \"tailwindcss\";\n@theme {\n  --color-*: initial;\n  --color-blush-50: #fff5f7; /* it's pale */\n  --color-blush-300: #f9a8c4;\n  --color-ui-ink: #111111;\n  --color-base-100: #ffffff;\n  --color-top-bar: #ffffff;\n  --text-ui-sm: 0.875rem;\n  /* --color-blush-200: #ffd; */\n}\n@utility bg-ui-scrim {\n  background: none;\n}\n@utility text-ui-fade-* {\n  opacity: 1;\n}\n.bg-ui-print { background: none; }\n.bg-ui-print\\/40 { opacity: 0.4; }\n";
const CHIP: &str = "packages/shared/src/ui/Chip.tsx";

/// One class in each line, from line 2 on.
fn chips(classes: &[&str]) -> String {
    let lines: String = classes
        .iter()
        .map(|class| format!("  <i className=\"flex {class}\" />,\n"))
        .collect();
    format!("export const Chips = [\n{lines}];\n")
}

#[test]
fn a_class_with_a_colour_that_the_theme_does_not_define_draws_nothing_and_is_named() -> Fine {
    let mut repo = ready("ui-unknown")?;
    put(
        &repo,
        "packages/app/src/app.css",
        format!("@import \"./look/../more.css\";\n{THEME}"),
    )?;
    put(
        &repo,
        "packages/app/src/more.css",
        ".more { color: red; }\n",
    )?;
    commit(&mut repo)?;
    let bad = [
        "bg-blush-100",
        "text-blush-200",
        "hover:bg-blush-100",
        "md:[&>li:first-child]:border-t-blush-900/40",
        "bg-ui-surface!",
        "bg-opacity-10",
        "hover:text-opacity-90",
        "bg-ui-print/15",
    ];
    put(&repo, CHIP, chips(&bad))?;
    let wanted: Vec<String> = (2..=9)
        .map(|line| at(CHIP, line, "ui-unknown-colour"))
        .collect();
    assert_own(&repo, &wanted, false)?;
    let forms = "const TONES = { soft: \"bg-blush-100\", hard: \"bg-blush-300\" };\nexport const Chip = ({ on }: Props) => (\n  <i className={`flex\n    bg-blush-100 ${on ? \"text-blush-100\" : \"\"}`} title={TONES.soft} />\n);\nexport const Two = () => <i className={cn(\"flex\", on && \"ring-blush-1\")} />;\nexport const Three = () => <i className={cn({ \"bg-blush-2\": on })} />;\nconst rowClass = \"bg-blush-3\";\nconst LOOK = \"flex items-center bg-blush-4\";\nconst look = cva(\"\", { variants: { kind: { \"outline-blush\": [\"bg-blush-5\"] } }, defaultVariants: { kind: \"outline-blush\" } });\nexport const tones = cva(\"p-2\", { variants: { tone: { solid: \"bg-blush-6 p-1\" } } });\n";
    put(&repo, CHIP, forms)?;
    let wanted = [1, 4, 6, 7, 8, 9, 10, 11].map(|line| at(CHIP, line, "ui-unknown-colour"));
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_known_class_a_piece_of_one_and_a_word_that_is_no_class_are_no_unknown_colour() -> Fine {
    let mut repo = ready("ui-known")?;
    put(&repo, "packages/app/src/app.css", THEME)?;
    commit(&mut repo)?;
    let good = [
        "bg-blush-50 hover:bg-blush-300/40 text-ui-ink!",
        "text-ui-sm bg-ui-scrim text-ui-fade-2 bg-ui-print bg-ui-print/40",
        "text-center border-2 bg-cover border-dashed text-balance text-base bg-top bg-top-left",
        "bg-[var(--color-blush-100)] text-(--blush)",
        "transition-[background-color,border-color] opacity-50",
    ];
    put(&repo, CHIP, chips(&good))?;
    assert_own(&repo, &[], true)?;
    let forms = "import tone from \"./text-ui-look\";\nexport const Chip = ({ shade, kind }: Props) => (\n  <i className={`bg-blush-${shade} ${tone}bg-ui-x`} data-part=\"text-ui-mark\" />\n);\nexport const isMark = (kind: string) => kind === \"text-ui-mark\";\nexport const LOOKS = { \"outline-ui-button\": \"border\", \"outline-ui-link\": [\"border\"] };\nconst KIND = \"outline-blush\";\nexport const look2 = cva(\"x\", { variants: { variant: { \"outline-blush\": cn(\"border\"), \"text-blush\": SOFT } } });\nexport const buttonClasses = { \"outline-blush\": SOFT, more: { kind: \"outline-blush\" } };\nexport const One = () => <i className={LOOKS[\"outline-blush\"]} />;\nexport const Two = () => <i className={cn(\"p-2\", LOOKS[kind ?? \"outline-blush\"])} />;\nconst pickedClass = LOOKS[\"outline-blush\"];\nconst SWATCHES = [{ value: \"outline-blush\", swatch: \"bg-blush-300\" }, { testId: \"bg-blush-pick\", tone: \"bg-blush-50\" }];\nexport const Six = () => <i className={[\"outline-blush\", \"x\"].includes(kind) ? \"flex\" : \"\"} />;\nconst KINDS = [\"outline-blush\", \"plain\"] as const;\nconst ITEM = { id: \"text-blush-title\", label: t(\"text-blush-title\") };\nexport const Look = () => <i className={look({ variant: \"outline-blush\" })} />;\nexport const box = () => document.getElementById(\"bg-blush-canvas\");\nexport const MAIL = \"<style>.text-ui-mail { color: red }</style><p class='text-ui-mail'>\";\n";
    put(&repo, CHIP, forms)?;
    let ran = check(&repo)?;
    assert!(!ran.said.contains("ui-unknown-colour"), "{}", ran.said);
    Ok(())
}

#[test]
fn unknown_colours_are_not_judged_when_a_file_that_is_not_read_can_define_them() -> Fine {
    for (name, path, body) in [
        (
            "ui-old-tailwind",
            "packages/app/src/app.css",
            "@tailwind base;\n:root { --color-blush-50: #fff5f7; }\n",
        ),
        (
            "ui-settings",
            "packages/app/tailwind.config.ts",
            "export default { theme: {} };\n",
        ),
        (
            "ui-plugin",
            "packages/app/src/more.css",
            "@plugin \"daisyui\";\n",
        ),
        (
            "ui-own-plugin",
            "packages/app/src/more.css",
            "@plugin \"./hero.ts\";\n",
        ),
        (
            "ui-ignored",
            "packages/app/src/more.css",
            "@import \"./generated/tokens.css\";\n",
        ),
        (
            "ui-colour-package",
            "packages/app/src/more.css",
            "@import \"tailwindcss-more-colours/look.css\";\n",
        ),
        (
            "ui-package",
            "packages/app/src/more.css",
            "@import \"@acme/look/theme.css\";\n",
        ),
    ] {
        let mut repo = ready(name)?;
        put(&repo, "packages/app/src/app.css", THEME)?;
        put(&repo, path, body)?;
        commit(&mut repo)?;
        put(&repo, CHIP, chips(&["bg-blush-100", "bg-opacity-10"]))?;
        let ran = check(&repo)?;
        assert!(
            !ran.said.contains("ui-unknown-colour"),
            "{name}: {}",
            ran.said
        );
    }
    Ok(())
}
