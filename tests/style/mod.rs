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

/// #2039
#[test]
fn a_typed_colour_that_the_design_does_not_name_blocks_where_no_variable_can_be_read() -> Fine {
    const BRAND: &str = "---\nname: Sample\ncolors:\n  brand: '#4F2468'\n  paper: '#ffffff'\n  ink: '#000000'\n---\n\n# Design\n";
    let mut repo = with(BRAND, "style-outside")?;
    let files = |colour: &str| {
        [
            (
                "web/stray.css",
                format!(".a {{\n  color: {colour};\n}}\n"),
                2,
            ),
            (
                "index.html",
                format!("<head>\n<meta name=\"theme-color\" content=\"{colour}\">\n</head>\n"),
                2,
            ),
            (
                "public/manifest.webmanifest",
                format!("{{\n  \"name\": \"Shop\",\n  \"theme_color\": \"{colour}\"\n}}\n"),
                3,
            ),
            (
                "public/icon.svg",
                format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\">\n<path fill=\"{colour}\"/>\n</svg>\n"
                ),
                2,
            ),
        ]
    };
    for (path, body, _) in files("#5a2d75") {
        put(&repo, path, body)?;
    }
    let ran = check(&repo)?;
    let mut wanted: Vec<String> = files("")
        .iter()
        .map(|(path, _, line)| format!("{path}:{line} ui-colour-outside-design (own-rules)"))
        .collect();
    wanted.sort();
    let mut found = ran.own();
    found.sort();
    assert_eq!(found, wanted, "{}", ran.said);
    assert!(
        ran.said
            .contains("#5a2d75 is no colour of DESIGN.md; the nearest is brand #4f2468"),
        "{}",
        ran.said
    );

    for near in ["#4f2468", "rgb(79 36 104 / 50%)", "#4F2468cc"] {
        for (path, body, _) in files(near) {
            put(&repo, path, body)?;
        }
        assert_eq!(own(&repo)?, Vec::<String>::new(), "{near}");
    }
    let quiet = "#add { color: currentColor; background: url(#bed) transparent; }\n";
    put(&repo, "web/stray.css", quiet)?;
    let email = "export const mail = '<p style=\"background:#5a2d75\">hi</p>';\n";
    put(&repo, "server/email.ts", email)?;
    let link = "<svg xmlns=\"http://www.w3.org/2000/svg\"><use href=\"#face\"/></svg>\n";
    put(&repo, "public/icon.svg", link)?;
    let start = "{\n  \"start_url\": \"/app#add\"\n}\n";
    put(&repo, "app/manifest.json", start)?;
    assert_eq!(own(&repo)?, Vec::<String>::new());
    // Black and white, a shadow, and a drawing of many colours are no stray brand colour.
    let plain = ".b {\n  color: #000;\n  background: #fff;\n  box-shadow: 0 1px 2px rgba(0, 0, 0, .2);\n}\n";
    put(&repo, "web/plain.css", plain)?;
    let art = "<svg xmlns=\"http://www.w3.org/2000/svg\">\n<path fill=\"#e63946\"/>\n<path fill=\"#a8dadc\"/>\n<path stroke=\"#1d3557\"/>\n<path fill=\"#4f2468\"/>\n</svg>\n";
    put(&repo, "public/hero.svg", art)?;
    assert_eq!(own(&repo)?, Vec::<String>::new());
    // Black and white do not count; a colour of the design does.
    let mark = |stray: &str| {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\">\n<path fill=\"{stray}\"/>\n<path fill=\"#000\" stroke=\"#fff\"/>\n<path fill=\"#4f2468\"/>\n</svg>\n"
        )
    };
    put(&repo, "public/mark.svg", mark("#5a2d75"))?;
    assert_eq!(
        own(&repo)?,
        ["public/mark.svg:2 ui-colour-outside-design (own-rules)"]
    );
    let dot = "<svg xmlns=\"http://www.w3.org/2000/svg\">\n<path fill=\"#5a2d75\"/>\n<path fill=\"#000\" stroke=\"#fff\"/>\n</svg>\n";
    put(&repo, "public/mark.svg", dot)?;
    assert_eq!(
        own(&repo)?,
        ["public/mark.svg:2 ui-colour-outside-design (own-rules)"]
    );
    // Three colours are a drawing, also when one of them is a colour of the design.
    let logo = "<svg xmlns=\"http://www.w3.org/2000/svg\">\n<path fill=\"#e63946\"/>\n<path fill=\"#a8dadc\"/>\n<path fill=\"#4f2468\" stroke=\"#ffffff\"/>\n</svg>\n";
    put(&repo, "public/mark.svg", logo)?;
    assert_eq!(own(&repo)?, Vec::<String>::new());
    put(&repo, "public/mark.svg", mark("#000"))?;
    // A manifest is read as JSON, so a quote inside one of its texts hides no colour.
    put(
        &repo,
        "app/manifest.json",
        "{\n  \"name\": \"5\\\" shop\", \"theme_color\": \"#5a2d75\",\n  \"short_name\": \"#cafe\"\n}\n",
    )?;
    assert_eq!(
        own(&repo)?,
        ["app/manifest.json:2 ui-colour-outside-design (own-rules)"]
    );
    put(&repo, "app/manifest.json", start)?;
    put(&repo, "docs/brand.md", "The brand colour is #4F2468.\n")?;
    // A copy is found by its value, however it is written.
    put(&repo, "web/c.css", ".c {\n  color: rgb(79,36,104);\n}\n")?;
    put(
        &repo,
        "web/d.css",
        ".d {\n  color: hsl(277.5 48.6% 27.5%);\n}\n",
    )?;

    put(&repo, "public/logo.svg", logo)?;
    for (path, code) in [
        ("web/e.css", "hsl(278 48% 27.5%)"),
        ("web/f.css", "RGB( 31% 14.1% 40.8% )"),
        ("web/g.css", "hsla(-82.5deg, 48.6%, 27.5%, .5)"),
    ] {
        put(&repo, path, format!(".e {{\n  color: {code};\n}}\n"))?;
    }

    commit(&mut repo)?;
    // A changed colour that was black or white is not searched for; a real one is.
    let changed = BRAND
        .replace("#4F2468", "#1D4ED8")
        .replace("#000000", "#111111")
        .replace("#ffffff", "#fafafa");
    put(&repo, "DESIGN.md", changed)?;
    let ran = check(&repo)?;
    assert_eq!(
        ran.own(),
        [
            "index.html:2 ui-colour-outside-design (own-rules)",
            "public/manifest.webmanifest:3 ui-colour-outside-design (own-rules)",
            "public/mark.svg:4 ui-colour-outside-design (own-rules)",
            "web/c.css:2 ui-colour-outside-design (own-rules)",
            "web/d.css:2 ui-colour-outside-design (own-rules)",
            "web/e.css:2 ui-colour-outside-design (own-rules)",
            "web/f.css:2 ui-colour-outside-design (own-rules)",
            "web/g.css:2 ui-colour-outside-design (own-rules)",
        ],
        "{}",
        ran.said
    );
    assert!(
        ran.said
            .contains("still holds the old colour #4f2468 of brand"),
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn a_design_that_names_no_colours_judges_no_typed_colour() -> Fine {
    let repo = with("---\nname: Sample\n---\n\n# Design\n", "style-no-colours")?;
    put(&repo, "web/stray.css", ".a {\n  color: #5a2d75;\n}\n")?;
    assert_eq!(own(&repo)?, Vec::<String>::new());
    Ok(())
}
