use super::super::ws::{Repo, ready};
use super::super::{Fine, put};
use super::{SCREEN, SHEET, class, own, with};
use std::error::Error;
use std::fs;
use std::time::{Duration, Instant};

const COLOURS: &str = "colors: { ink: '#101010', paper: '#ffffff' }\n";
const FAINT: &str = "packages/shared/src/card.ts:1 ui-faint-text (own-rules)";
const FOREIGN: &str = "web/card.css:1 ui-font-family (own-rules)";
const NO_FONT: &str = "own-rules: 1 file not judged for fonts, a font in it is a reference to another value: DESIGN.md";
const NO_COLOUR: &str = "own-rules: 1 file not judged for faint text, a colour in it is neither hex nor rgb(): DESIGN.md";
const MALFORMED: &str = "own-rules: 1 file not judged, its first block is not readable YAML, so no text colour or font was judged: DESIGN.md";
const NO_FILE: &str = "own-rules: 1 file not judged, no regular file, so no text colour or font was judged: DESIGN.md";

/// What the job says about a class and a font in a project with this design.
fn said(
    repo: &Repo,
    design: &str,
    classes: &str,
    font: &str,
) -> Result<Vec<String>, Box<dyn Error>> {
    put(repo, "DESIGN.md", design)?;
    put(repo, SCREEN, class(classes))?;
    put(repo, SHEET, format!(".a {{ font-family: {font}; }}\n"))?;
    own(repo)
}

#[test]
fn a_font_that_the_design_sets_by_a_reference_is_not_known_and_is_named() -> Fine {
    let repo = ready("style-reference")?;
    for font in [
        "'{fonts.body}'",
        "var(--font-sans)",
        "--font-sans",
        "'{fonts.body}, sans-serif'",
        "[Listed One, '{fonts.body}']",
    ] {
        let design = format!("---\n{COLOURS}fonts:\n  body: Plain Sans\nfontFamily: {font}\n---\n");
        let said = said(&repo, &design, "text-ink/20", "Plain Sans")?;
        assert_eq!(said, [FAINT, NO_FONT], "{font}");
    }
    Ok(())
}

#[test]
fn a_font_with_the_ending_of_a_build_tool_is_the_same_font_on_both_sides() -> Fine {
    let repo = ready("style-ending")?;
    for (named, used, wanted) in [
        ("Plain Sans Variable", "Plain Sans", &[][..]),
        ("Plain Sans", "'Plain Sans Variable'", &[]),
        ("Plain Sans Variable", "Other", &[FOREIGN]),
        ("-apple-system, sans-serif", "Other", &[]),
    ] {
        let design = format!("---\nfontFamily: {named}\n---\n");
        assert_eq!(said(&repo, &design, "p-4", used)?, wanted, "{named} {used}");
    }
    Ok(())
}

#[test]
fn a_second_set_of_colours_adds_values_and_text_that_one_value_makes_readable_passes() -> Fine {
    let repo = ready("style-second")?;
    for (more, classes, wanted) in [
        (
            "dark: { colors: { ink: '#fafafa' } }",
            "text-ink/80",
            &[][..],
        ),
        (
            "dark: { colors: { ink: '#fafafa' } }",
            "text-ink/20",
            &[FAINT],
        ),
        ("dark: { colors: { paper: '#101010' } }", "text-ink/80", &[]),
        ("dark: { colors: { ink: '#10101080' } }", "text-ink/20", &[]),
        (
            "dark: { colors: { ink: '#101010ff' } }",
            "text-ink/20",
            &[FAINT],
        ),
        ("dark: { colors: { base: '#101010' } }", "text-base/7", &[]),
    ] {
        let design = format!("---\n{COLOURS}{more}\n---\n");
        assert_eq!(
            said(&repo, &design, classes, "Other")?,
            wanted,
            "{more} {classes}"
        );
    }
    let design = "---\ncolors: { ink: '#101010', paper: '#ffffff', sky: oklch(80% 0.1 200) }\nfontFamily: Plain Sans\n---\n";
    assert_eq!(
        said(&repo, design, "text-ink/20", "Other")?,
        [FOREIGN, NO_COLOUR]
    );
    Ok(())
}

#[test]
fn the_block_of_the_design_is_found_after_blanks_a_byte_order_mark_and_other_line_ends() -> Fine {
    let repo = ready("style-block")?;
    let block = format!("{COLOURS}fontFamily: Plain Sans\n");
    for design in [
        format!("--- \n{block}--- \n"),
        format!("\n\n---\n{block}---\n"),
        format!("\u{feff}---\n{block}---\n"),
        format!("---\n{block}---\n").replace('\n', "\r\n"),
        format!("---\n{block}---"),
    ] {
        assert_eq!(
            said(&repo, &design, "text-ink/20", "Other")?,
            [FAINT, FOREIGN],
            "{design:?}"
        );
    }
    let empty = "---\n---\n";
    assert!(said(&repo, empty, "text-ink/20", "Other")?.is_empty());
    let open = format!("---\n{block}");
    assert_eq!(said(&repo, &open, "text-ink/20", "Other")?, [MALFORMED]);
    Ok(())
}

#[test]
fn a_design_that_is_a_link_or_a_folder_is_named() -> Fine {
    let block = format!("---\n{COLOURS}---\n");
    let repo = with(&block, "style-linked")?;
    put(&repo, SCREEN, class("text-ink/20"))?;
    assert_eq!(own(&repo)?, [FAINT]);
    let file = repo.root.join("DESIGN.md");
    fs::rename(&file, repo.root.join("LOOK.md"))?;
    std::os::unix::fs::symlink("LOOK.md", &file)?;
    assert_eq!(own(&repo)?, [NO_FILE]);
    fs::remove_file(&file)?;
    put(&repo, "DESIGN.md/look.txt", "")?;
    assert_eq!(own(&repo)?, [NO_FILE]);
    Ok(())
}

#[test]
fn a_design_that_is_too_deep_or_too_large_is_named_in_seconds() -> Fine {
    let repo = ready("style-deep")?;
    let nested = |depth: usize| {
        let lists = "[".repeat(depth) + &"]".repeat(depth);
        format!("---\n{COLOURS}more: {lists}\n---\n")
    };
    let long = |items: usize| format!("---\n{COLOURS}more:\n{}---\n", "- a\n".repeat(items));
    for (design, wanted) in [
        (nested(50), FAINT),
        (nested(110), MALFORMED),
        (nested(100_000), MALFORMED),
        (long(10_000), FAINT),
        (long(20_000), MALFORMED),
    ] {
        let start = Instant::now();
        assert_eq!(said(&repo, &design, "text-ink/20", "Other")?, [wanted]);
        let took = start.elapsed();
        assert!(took < Duration::from_secs(12), "{took:?}");
    }
    Ok(())
}

#[test]
fn a_reference_to_a_colour_and_an_empty_colour_leave_the_text_rule_on() -> Fine {
    for (label, design) in [
        (
            "style-alias",
            "---\ncolors:\n  text: '{colors.body}'\n  body: '{colors.ink}'\n  ink: '#101010'\n  paper: '#ffffff'\n  line: ''\n---\n",
        ),
        (
            "style-comment",
            "--- # note\ncolors:\n  text: '#101010'\n  paper: '#ffffff'\n---\n",
        ),
    ] {
        let repo = with(design, label)?;
        put(&repo, "packages/shared/src/card.ts", class("text-text/20"))?;
        assert_eq!(own(&repo)?, [FAINT], "{label}");
    }
    for (label, code) in [
        ("style-lost", "'{colors.gone}'"),
        ("style-loop", "'{colors.text}'"),
        ("style-scale", "{ '500': '#101010' }"),
        ("style-null", ""),
        ("style-unquoted", "#101010"),
    ] {
        let design =
            format!("---\ncolors:\n  text: {code}\n  ink: '#101010'\n  paper: '#ffffff'\n---\n");
        let repo = with(&design, label)?;
        put(&repo, "packages/shared/src/card.ts", class("text-ink/20"))?;
        assert_eq!(own(&repo)?, [NO_COLOUR], "{label}");
    }
    Ok(())
}
