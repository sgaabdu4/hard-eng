mod design;
mod reading;

use super::ws::{Repo, ready};
use super::{Fine, check, commit, put};
use std::error::Error;
use std::fs;

const DESIGN: &str = "---\nname: Sample\ncolors:\n  ink: '#101010'\n  paper: 'rgb(255 255 255)'\n  veil: 'rgba(0, 0, 0, 0.4)'\ntypography:\n  body:\n    fontFamily: Plain Sans, sans-serif\n  code:\n    fontFamily: [Listed One, monospace]\n---\n\n# Design\n";
const SCREEN: &str = "packages/shared/src/card.ts";
const SHEET: &str = "web/card.css";

fn own(repo: &Repo) -> Result<Vec<String>, Box<dyn Error>> {
    let ran = check(repo)?;
    Ok(ran.own())
}

fn with(design: &str, label: &str) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(label)?;
    put(&repo, "DESIGN.md", design)?;
    commit(&mut repo)?;
    Ok(repo)
}

fn class(classes: &str) -> String {
    format!("export const card = \"{classes}\";\n")
}

#[test]
fn text_that_no_colour_of_the_design_makes_readable_blocks_in_code_and_in_a_sheet() -> Fine {
    let repo = with(DESIGN, "style-faint")?;
    for (classes, is_faint) in [
        ("text-ink/20 p-4", true),
        ("text-ink/[0.3]", true),
        ("text-ink/[30%]", true),
        ("dark:text-ink/20", true),
        ("text-sm text-ink/50", true),
        ("text-lg text-ink/60", false),
        ("text-ink/60", false),
        ("md:text-sm text-ink/60", false),
        ("text-ink", false),
        ("text-ink/100", false),
        ("text-other/10", false),
        ("text-veil/10", false),
        ("text-sm/6", false),
        ("my-text-ink/20", false),
        ("bg-ink/20", false),
        ("disabled:text-ink/20 text-ink", false),
        ("placeholder:text-ink/20", false),
        ("text-ink/0 hover:text-ink", false),
    ] {
        put(&repo, SCREEN, class(classes))?;
        let wanted: &[String] = &[format!("{SCREEN}:1 ui-faint-text (own-rules)")];
        assert_eq!(
            own(&repo)?,
            if is_faint { wanted } else { &[] },
            "{classes}"
        );
    }
    fs::remove_file(repo.root.join(SCREEN))?;
    let sheet = "/* text-ink/10\n   text-ink/10 */\n.card {\n  @apply text-ink/20;\n}\n";
    put(&repo, SHEET, sheet)?;
    assert_eq!(
        own(&repo)?,
        [format!("{SHEET}:4 ui-faint-text (own-rules)")]
    );
    Ok(())
}

#[test]
fn a_font_that_the_design_does_not_name_blocks_and_a_generic_or_icon_font_does_not() -> Fine {
    let repo = with(DESIGN, "style-font")?;
    for (value, is_foreign) in [
        ("Other, sans-serif", true),
        ("\"Other Sans\"", true),
        ("Other!important", true),
        ("Plain Sans", false),
        ("'plain-sans', serif", false),
        ("system-ui", false),
        ("inherit", false),
        ("var(--font-body)", false),
        ("Material Symbols Outlined", false),
        ("Listed One", false),
        ("Plain Sans Fallback", false),
    ] {
        put(
            &repo,
            SHEET,
            format!(".card {{\n  font-family: {value};\n}}\n"),
        )?;
        let wanted: &[String] = &[format!("{SHEET}:2 ui-font-family (own-rules)")];
        assert_eq!(
            own(&repo)?,
            if is_foreign { wanted } else { &[] },
            "{value}"
        );
    }
    fs::remove_file(repo.root.join(SHEET))?;
    for (classes, is_foreign) in [
        ("font-[Other_Name]", true),
        ("font-[family-name:Other]", true),
        ("font-[Plain_Sans]", false),
        ("font-[550]", false),
        ("font-[weight:550]", false),
        ("font-[var(--font-body)]", false),
        ("font-[--font-body]", false),
        ("font-[family-name:--font-body]", false),
        ("font-[bolder]", false),
        ("font-family: @body-font;", false),
        ("font-family: Other;", true),
        ("font-bold", false),
    ] {
        put(&repo, SCREEN, class(classes))?;
        let wanted: &[String] = &[format!("{SCREEN}:1 ui-font-family (own-rules)")];
        assert_eq!(
            own(&repo)?,
            if is_foreign { wanted } else { &[] },
            "{classes}"
        );
    }
    Ok(())
}

#[test]
fn an_inline_style_ends_at_its_quote_and_a_comment_is_no_use() -> Fine {
    let repo = with(DESIGN, "style-inline")?;
    let page = "web/card.html";
    for (body, is_foreign) in [
        (
            "<p style=\"font-family: Plain Sans\" class=\"lead\">Hi</p>",
            false,
        ),
        (
            "<p style=\"font-family: sans-serif\" class=\"lead\">Hi</p>",
            false,
        ),
        (
            "<p style=\"font-family: Other\" class=\"lead\">Hi</p>",
            true,
        ),
        ("<p style=\"font-family: 'Other'\">Hi</p>", true),
    ] {
        put(&repo, page, format!("{body}\n"))?;
        let wanted: &[String] = &[format!("{page}:1 ui-font-family (own-rules)")];
        assert_eq!(own(&repo)?, if is_foreign { wanted } else { &[] }, "{body}");
    }
    fs::remove_file(repo.root.join(page))?;
    let notes = "export const kinds = \"image/*\";\nexport const size = 1; // was text-ink/20\n";
    put(&repo, SCREEN, format!("{notes}{}", class("text-ink/20")))?;
    let after = format!("{SCREEN}:3 ui-faint-text (own-rules)");
    assert_eq!(own(&repo)?, [after]);
    Ok(())
}

#[test]
fn an_old_faint_text_stays_old_and_a_new_line_beside_it_blocks() -> Fine {
    let mut repo = with(DESIGN, "style-old")?;
    put(&repo, SCREEN, class("text-ink/20"))?;
    commit(&mut repo)?;
    repo.append(SCREEN, "export const more = \"text-ink/60\";\n")?;
    let old = "own-rules: 1 old finding on lines that this change does not touch";
    assert_eq!(own(&repo)?, [old]);
    repo.append(SCREEN, "export const last = \"text-ink/10\";\n")?;
    let new = format!("{SCREEN}:3 ui-faint-text (own-rules)");
    assert_eq!(own(&repo)?, [new, old.to_owned()]);
    Ok(())
}

#[test]
fn a_design_that_cannot_be_read_is_named_and_judges_nothing_that_it_does_not_know() -> Fine {
    let faint = class("text-ink/20");
    let font = ".card {\n  font-family: Other;\n}\n";
    let named = |why: &str| format!("own-rules: 1 file {why}: DESIGN.md");

    let repo = with(
        &DESIGN.replace("'#101010'", "'oklch(20% 0 0)'"),
        "style-oklch",
    )?;
    put(&repo, SCREEN, &faint)?;
    let why = "not judged for faint text, a colour in it is neither hex nor rgb()";
    assert_eq!(own(&repo)?, [named(why)]);

    let repo = with("---\ncolors: ]\n---\n", "style-malformed")?;
    put(&repo, SCREEN, &faint)?;
    let why =
        "not judged, its first block is not readable YAML, so no text colour or font was judged";
    assert_eq!(own(&repo)?, [named(why)]);

    for (design, label) in [
        ("# Design\n\nInk is black.\n", "style-prose"),
        ("---\nname: Sample\n---\n", "style-no-values"),
        ("---\nfontFamily: sans-serif\n---\n", "style-generic-only"),
    ] {
        let repo = with(design, label)?;
        put(&repo, SCREEN, &faint)?;
        put(&repo, SHEET, font)?;
        assert_eq!(own(&repo)?, Vec::<String>::new(), "{label}");
    }
    Ok(())
}
