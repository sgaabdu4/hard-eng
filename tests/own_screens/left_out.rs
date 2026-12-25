//! The forms of the screen rules that are correct code and are left out, each with a bad twin.

use super::{Fine, assert_own, at, based, both, put, put_all};

const STYLING: &str = "ui-screen-styling";
const ELEMENTS: &str = "ui-base-elements-in-library";
const TYPED: &str = "ui-typed-values";

/// Passes the good files, then wants the named lines of the bad files.
fn each_way(name: &str, good: &[(&str, &str)], bad: &[(&str, &str, usize, &str)]) -> Fine {
    let repo = based(name, &both(), &[])?;
    put_all(&repo, good)?;
    assert_own(&repo, &[], true)?;
    for (path, body, ..) in bad {
        put(&repo, path, body)?;
    }
    let wanted: Vec<String> = bad
        .iter()
        .map(|(path, _, line, rule)| at(path, *line, rule))
        .collect();
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_global_style_sheet_in_the_root_layout_or_an_entry_passes() -> Fine {
    let sheet = "import \"./globals.css\";\nexport default () => <Shell />;\n";
    let module = "import \"./card.module.css\";\nexport default () => <Shell />;\n";
    each_way(
        "own-screen-sheet",
        &[
            ("web/app/layout.tsx", sheet),
            ("web/app/[locale]/(site)/layout.tsx", sheet),
            ("web/app/pages/_app.tsx", sheet),
            ("web/app/src/main.tsx", sheet),
            ("web/app/src/index.tsx", sheet),
            ("web/app/src/App.tsx", sheet),
            ("web/app/root.tsx", sheet),
            ("web/app/routes/__root.tsx", sheet),
        ],
        &[
            ("web/app/layout.tsx", module, 1, STYLING),
            ("web/app/help/layout.tsx", sheet, 1, STYLING),
            ("web/app/help/page.tsx", sheet, 1, STYLING),
            ("web/app/index.tsx", sheet, 1, STYLING),
            ("web/app/help/main.tsx", sheet, 1, STYLING),
            ("web/app/help/root.tsx", sheet, 1, STYLING),
            ("web/app/help/__root.tsx", sheet, 1, STYLING),
        ],
    )
}

#[test]
fn a_hidden_input_passes() -> Fine {
    let file = "web/app/send/page.tsx";
    let twin = "web/app/edit/page.tsx";
    each_way(
        "own-screen-hidden",
        &[(
            file,
            "export default () => (\n  <Form>\n    <input type=\"hidden\" name=\"id\" value={id} />\n  </Form>\n);\n",
        )],
        &[
            (
                file,
                "export default () => (\n  <Form>\n    <input type=\"text\" name=\"id\" />\n  </Form>\n);\n",
                3,
                ELEMENTS,
            ),
            (
                twin,
                "export default () => (\n  <Form>\n    <input type=\"hidden\" /><button />\n  </Form>\n);\n",
                3,
                ELEMENTS,
            ),
        ],
    )
}

#[test]
fn a_colour_in_the_exported_metadata_or_viewport_passes() -> Fine {
    let file = "web/app/layout.tsx";
    each_way(
        "own-screen-theme",
        &[(
            file,
            "export const viewport = {\n  themeColor: \"#000000\",\n};\nexport const metadata = { other: { color: \"#ffffff\" } };\nexport function generateViewport() {\n  return { themeColor: \"#111111\" };\n}\n",
        )],
        &[
            (
                "web/app/shop/page.tsx",
                "export function generateTheme() {\n  return { themeColor: \"#111111\" };\n}\n",
                2,
                TYPED,
            ),
            (
                file,
                "export const theme = {\n  themeColor: \"#000000\",\n};\nconst viewport = { themeColor: \"#ffffff\" };\n",
                2,
                TYPED,
            ),
            (
                file,
                "export const theme = {\n  themeColor: \"#000000\",\n};\nconst viewport = { themeColor: \"#ffffff\" };\n",
                4,
                TYPED,
            ),
            (
                "web/app/page.tsx",
                "const viewport = { themeColor: \"#ffffff\" };\nexport default () => <Card look={viewport} />;\n",
                1,
                TYPED,
            ),
        ],
    )
}

#[test]
fn an_image_or_icon_file_of_next_passes() -> Fine {
    let drawn = "export default () => (\n  <div style={{ color: \"#abc\" }} className=\"p-4\">\n    <button />\n  </div>\n);\n";
    let repo = based("own-screen-image", &both(), &[])?;
    put_all(
        &repo,
        &[
            ("web/app/opengraph-image.tsx", drawn),
            ("web/app/blog/twitter-image2.jsx", drawn),
            ("web/app/icon.tsx", drawn),
            ("web/app/apple-icon1.js", drawn),
        ],
    )?;
    assert_own(&repo, &[], true)?;
    let tag = "export default () => <button />;\n";
    let twins = [
        "web/app/icons.tsx",
        "web/app/icon-row.tsx",
        "web/app/_parts/icon.tsx",
    ];
    for path in twins {
        put(&repo, path, tag)?;
    }
    let mut wanted = twins.map(|path| at(path, 1, ELEMENTS)).to_vec();
    assert_own(&repo, &wanted, false)?;
    let design = "---\ncolors:\n  ink: '#101010'\n  paper: '#ffffff'\n---\n";
    put(&repo, "DESIGN.md", design)?;
    let faint = "export default () => <div className=\"text-ink/20\" />;\n";
    put(&repo, "web/app/opengraph-image.tsx", faint)?;
    wanted.push(at("web/app/opengraph-image.tsx", 1, "ui-faint-text"));
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_style_object_of_computed_values_passes() -> Fine {
    let file = "web/app/bar/page.tsx";
    each_way(
        "own-screen-computed",
        &[(
            file,
            "export default ({ pct, x, on }) => {\n  const style = { width: pct };\n  return (\n    <Bar>\n      <Fill style={{ width: pct }} />\n      <Fill style={{ width: `${pct}%`, \"--x\": x, height: on ? pct : undefined }} />\n      <Fill\n        style={{ \"--x\": x } as Vars}\n      />\n    </Bar>\n  );\n};\n",
        )],
        &[
            (
                file,
                "export default ({ pct }) => (\n  <Fill style={{ width: pct, height: 4 }} />\n);\n",
                2,
                STYLING,
            ),
            (
                file,
                "export default ({ pct }) => (\n  <Fill style={{ width: pct, height: 4 }} />\n);\n",
                2,
                TYPED,
            ),
            (
                "web/app/pick/page.tsx",
                "export default ({ on }) => (\n  <Fill style={{ width: on ? \"10%\" : \"20%\" }} />\n);\n",
                2,
                STYLING,
            ),
            (
                "web/app/back/page.tsx",
                "export default ({ pct }) => (\n  <Fill style={{ width: pct ?? \"10%\" }} />\n);\n",
                2,
                STYLING,
            ),
        ],
    )
}

#[test]
fn a_class_text_that_only_places_things_passes() -> Fine {
    let file = "web/app/place/page.tsx";
    each_way(
        "own-screen-place",
        &[(
            file,
            "export default ({ on }) => (\n  <div className=\"flex flex-col grid-cols-2 gap-4 -mt-2 mx-auto w-full max-w-3xl min-h-screen size-8\">\n    <div className=\"md:absolute hover:inset-0 top-2 left-1/2 order-1 self-end items-center justify-between\" />\n    <div className={clsx(\"content-center place-items-center overflow-hidden z-10\", on && \"lg:hidden\")} />\n    <span className=\"sr-only md:not-sr-only\" />\n    <div className=\"container space-y-4 space-x-2\" />\n  </div>\n);\n",
        )],
        &[
            (
                file,
                "export default () => (\n  <div className=\"flex p-4\">\n    <div className=\"md:flex text-sm\" />\n    <div className=\"grid brand\" />\n    <div className={clsx(\"flex\", \"rounded\")} />\n  </div>\n);\n",
                2,
                STYLING,
            ),
            (
                file,
                "export default () => (\n  <div className=\"flex p-4\">\n    <div className=\"md:flex text-sm\" />\n    <div className=\"grid brand\" />\n    <div className={clsx(\"flex\", \"rounded\")} />\n  </div>\n);\n",
                3,
                STYLING,
            ),
            (
                file,
                "export default () => (\n  <div className=\"flex p-4\">\n    <div className=\"md:flex text-sm\" />\n    <div className=\"grid brand\" />\n    <div className={clsx(\"flex\", \"rounded\")} />\n  </div>\n);\n",
                4,
                STYLING,
            ),
            (
                file,
                "export default () => (\n  <div className=\"flex p-4\">\n    <div className=\"md:flex text-sm\" />\n    <div className=\"grid brand\" />\n    <div className={clsx(\"flex\", \"rounded\")} />\n  </div>\n);\n",
                5,
                STYLING,
            ),
        ],
    )
}

/// The grammar does not read `&to_page=` in an attribute, and the starter page of Next has such links.
#[test]
fn a_form_passes_in_a_file_that_is_not_read_in_full() -> Fine {
    let file = "web/app/link/page.tsx";
    let repo = based("own-screen-partly", &both(), &[])?;
    put(
        &repo,
        file,
        "export default () => (\n  <Card>\n    <a href=\"https://app.test/?from=1&to_page=2\" />\n    <div className=\"flex gap-4\" />\n    <div className=\"flex p-4\" />\n  </Card>\n);\n",
    )?;
    let note = "own-rules: web/app/link/page.tsx not fully read (line 3)";
    let wanted = [at(file, 5, STYLING), note.to_owned()];
    assert_own(&repo, &wanted, false)
}
