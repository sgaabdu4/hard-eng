//! The rules for the code of screens.

use super::ws::ready;
use super::{Fine, assert_own, at, commit, put};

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
            "  if (isLoading) return <Spinner />;\n  return (\n    <main>\n      <button type=\"button\" />\n      <details />\n      <p className=\"flex p-4\" />\n      <p title=\"#a1b2c3\" color=\"#a1b2c3\" />\n    </main>\n  );",
        ),
    )?;
    let native = "app/lib/features/home/home_screen.dart";
    put(
        &repo,
        native,
        "import 'package:flutter/widgets.dart';\n\nfinal box = Padding(\n  padding: EdgeInsets.all(8),\n);\n",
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
        at(native, 3, "ui-screen-styling"),
        at(native, 4, "ui-screen-styling"),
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
        "export function Home({ mark, best }: { mark: number; best: number }) {\n  const root = `overflow-hidden rounded-2xl ${mark}`.trim();\n  const note = `fixed ${mark}`;\n  const key = `flex-${mark}`;\n  return (\n    <main id={root} title={note + key}>\n      <Star\n        className={`size-5 ${mark <= best\n          ? \"on\"\n          : \"off\"}`}\n      />\n      <Star title={`block ${mark < 2 ? \"one\" : \"two\"}`} />\n    </main>\n  );\n}\n",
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
