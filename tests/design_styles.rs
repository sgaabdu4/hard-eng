mod scratch;
mod screens;
mod ws;

use hard_eng::record::Outcome;
use screens::{Fine, based, check, put};
use serde_json::{Value, json};

const UI: &str = "packages/shared/src/ui";
const APP: &str = "packages/app-one/src/app";
const BUTTON: &str = "import \"./button.css\";\nexport function Button({ className, style, children }) {\n  return (\n    <button className={[\"btn\", className].join(\" \")} style={style}>\n      {children}\n    </button>\n  );\n}\n";
const BOX: &str = "export function Box({ style, children }) {\n  return <div style={style}>{children}</div>;\n}\n";
const IMPORTS: &str = "import { Box } from \"../../../../shared/src/ui/box\";\nimport { Button } from \"../../../../shared/src/ui/button\";\nimport styles from \"./shop.module.css\";\n";

fn folders() -> Value {
    json!({ "library": [UI] })
}

fn base_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("packages/shared/src/ui/button.tsx", BUTTON),
        (
            "packages/shared/src/ui/button.css",
            ".btn {\n  color: blue;\n}\n",
        ),
        ("packages/shared/src/ui/box.tsx", BOX),
        (
            "packages/app-one/src/app/globals.css",
            ".page {\n  margin: 0;\n}\n",
        ),
    ]
}

fn view(body: &str) -> String {
    format!("{IMPORTS}export function View() {{\n  return (\n{body}  );\n}}\n")
}

const PLACED: &str = "    <Box style={{ padding: 4, gap: 2 }}>\n      <Button style={{ marginTop: 8, width: \"100%\" }} className={styles.cta}>\n        <span style={{ color: \"red\" }}>buy</span>\n      </Button>\n    </Box>\n";
const PAINTED: &str = "    <Box>\n      <Button style={{ backgroundColor: \"red\" }}>buy</Button>\n      <Button className={styles.cta}>sell</Button>\n    </Box>\n";

#[test]
fn only_the_library_styles_a_part_and_a_place_in_the_layout_passes() -> Fine {
    let repo = based("design-style", &folders(), &base_files())?;
    let shop = format!("{APP}/shop/view.tsx");
    let module = format!("{APP}/shop/shop.module.css");
    let globals = format!("{APP}/globals.css");
    put(&repo, &shop, &view(PLACED))?;
    put(
        &repo,
        &module,
        ".cta {\n  margin-top: 4px;\n  width: 100%;\n}\n",
    )?;
    repo.append(
        &globals,
        ".sidebar .btn {\n  margin: 0;\n}\n.title {\n  color: red;\n}\n",
    )?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);

    put(&repo, &shop, &view(PAINTED))?;
    put(
        &repo,
        &module,
        ".cta {\n  margin-top: 4px;\n  background: red;\n}\n",
    )?;
    repo.append(&globals, ".sidebar .btn:hover {\n  padding: 2px;\n}\n")?;
    let ran = check(&repo)?;
    assert_eq!(
        ran.found(),
        [
            format!("{globals}:11 part-style"),
            format!("{module}:3 part-style"),
            format!("{shop}:7 part-style"),
        ],
        "{}",
        ran.said
    );
    assert!(matches!(ran.design, Some(Outcome::Failure)), "{}", ran.said);
    let told = ran.told();
    assert!(told.contains("the part Button"), "{}", ran.said);
    assert!(told.contains("add a kind to the part"), "{}", ran.said);
    Ok(())
}

#[test]
fn an_old_style_and_a_class_that_the_project_uses_itself_do_not_block() -> Fine {
    let old = view(PAINTED);
    let mut files = base_files();
    let shop = format!("{APP}/shop/view.tsx");
    let module = format!("{APP}/shop/shop.module.css");
    let link = format!("{APP}/shop/link.tsx");
    files.push((&shop, &old));
    files.push((&module, ".cta {\n  background: red;\n}\n"));
    files.push((
        &link,
        "export function Link() {\n  return <a className=\"btn\">more</a>;\n}\n",
    ));
    let repo = based("design-style-old", &folders(), &files)?;
    let globals = format!("{APP}/globals.css");
    repo.append(&shop, "export const seen = true;\n")?;
    repo.append(&module, ".other {\n  color: red;\n}\n")?;
    repo.append(&globals, ".btn {\n  color: red;\n}\n")?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    assert!(
        ran.told()
            .contains("the project puts the class btn on its own elements"),
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn a_sheet_with_words_of_a_tool_is_still_judged_and_a_part_style_in_a_value_is_named() -> Fine {
    let repo = based("design-style-tool", &folders(), &base_files())?;
    let globals = format!("{APP}/globals.css");
    let shop = format!("{APP}/shop/view.tsx");
    repo.append(
        &globals,
        "@import \"tailwindcss\";\n@custom-variant dark (&:is(.dark *));\n@theme inline {\n  --color-ink: #111;\n}\n@layer components {\n  .btn {\n    @apply rounded;\n    color: red;\n  }\n}\n",
    )?;
    put(
        &repo,
        &shop,
        &view("    <Button style={look}>buy</Button>\n"),
    )?;
    let ran = check(&repo)?;
    assert_eq!(
        ran.found(),
        [format!("{globals}:12 part-style")],
        "{}",
        ran.said
    );
    assert!(
        ran.told()
            .contains("the style of the part Button is not written out"),
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn a_module_sheet_that_changes_alone_is_judged_by_the_parts_that_get_its_class() -> Fine {
    let mut files = base_files();
    let shop = format!("{APP}/shop/view.tsx");
    let module = format!("{APP}/shop/shop.module.css");
    let placed = view(PLACED);
    files.push((&shop, &placed));
    files.push((&module, ".cta {\n  margin-top: 4px;\n}\n"));
    let repo = based("design-style-sheet", &folders(), &files)?;
    let painted = ".cta {\n  margin-top: 4px;\n  color: red;\n}\n.other {\n  color: red;\n}\n";
    put(&repo, &module, painted)?;
    let ran = check(&repo)?;
    let line = format!("{module}:3 part-style");
    assert_eq!(ran.found(), [line], "{}", ran.said);
    Ok(())
}

#[test]
fn an_old_style_in_a_renamed_folder_is_old_and_a_new_line_there_is_new() -> Fine {
    let old = format!("{APP}/shop/view.tsx");
    let text = view(PAINTED);
    let mut files = base_files();
    files.push((&old, &text));
    let repo = based("design-style-renamed", &folders(), &files)?;
    let app = repo.root.join(APP);
    std::fs::rename(app.join("shop"), app.join("store"))?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    let more = "export const more = <Button style={{ color: \"red\" }}>more</Button>;\n";
    let new = format!("{APP}/store/view.tsx");
    repo.append(&new, more)?;
    let ran = check(&repo)?;
    let line = text.lines().count() + 1;
    assert_eq!(
        ran.found(),
        [format!("{new}:{line} part-style")],
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn a_part_behind_a_pattern_in_the_exports_of_a_package_is_a_part() -> Fine {
    let button = format!("{UI}/kit/button.tsx");
    let files = [(button.as_str(), BUTTON)];
    let repo = based("design-style-exports", &folders(), &files)?;
    repo.edit("packages/shared/package.json", |text| {
        let pattern = "\"exports\": {\n    \"./*\": \"./src/ui/kit/*.tsx\",";
        text.replace("\"exports\": {", pattern)
    })?;
    let shop = format!("{APP}/shop/view.tsx");
    let text = "import { Button } from \"@fixture/shared/button\";\nexport const view = <Button style={{ color: \"red\" }}>buy</Button>;\n";
    put(&repo, &shop, text)?;
    let ran = check(&repo)?;
    assert_eq!(
        ran.found(),
        [format!("{shop}:2 part-style")],
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn a_sheet_that_leaves_the_library_brings_new_styles() -> Fine {
    let kept = format!("{UI}/more.css");
    let sheet = ".btn {\n  color: blue;\n}\n.lonely {\n  margin: 0;\n}\n";
    let mut files = base_files();
    files.push((&kept, sheet));
    let repo = based("design-style-left", &folders(), &files)?;
    let moved = format!("{APP}/more.css");
    std::fs::rename(repo.root.join(&kept), repo.root.join(&moved))?;
    let ran = check(&repo)?;
    let wanted = [format!("{moved}:2 part-style")];
    assert_eq!(ran.found(), wanted, "{}", ran.said);
    Ok(())
}
