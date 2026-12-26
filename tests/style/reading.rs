use super::super::ws::Repo;
use super::super::{Fine, check, put};
use super::{DESIGN, class, with};
use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::time::{Duration, Instant};

const TEXT: &str = "ui-faint-text";
const FONT: &str = "ui-font-family";
const NONE: &str = "";
const CARD: &str = "packages/shared/src/card.tsx";
const PAGE: &str = "web/card.html";

/// Each finding of the two design rules in the file, as `line rule`.
fn found(repo: &Repo, path: &str, body: &str) -> Result<Vec<String>, Box<dyn Error>> {
    put(repo, path, body)?;
    let ran = check(repo)?;
    fs::remove_file(repo.root.join(path))?;
    let place = |line: String| {
        let line = line.strip_prefix(path)?.strip_prefix(':')?.to_owned();
        Some(line.strip_suffix(" (own-rules)")?.to_owned())
    };
    let mut found: Vec<String> = ran.own().into_iter().filter_map(place).collect();
    found.retain(|line| line.ends_with(TEXT) || line.ends_with(FONT));
    Ok(found)
}

/// Writes each case on a line of its own and holds each line to its rule.
fn judged(path: &str, label: &str, cases: &[(&str, &str)]) -> Fine {
    let repo = with(DESIGN, label)?;
    let mut body = String::new();
    let mut wanted = Vec::new();
    for ((text, rule), number) in cases.iter().zip(1..) {
        writeln!(body, "{text}")?;
        if *rule != NONE {
            wanted.push(format!("{number} {rule}"));
        }
    }
    assert_eq!(found(&repo, path, &body)?, wanted, "{body}");
    Ok(())
}

#[test]
fn a_mark_of_a_comment_in_a_string_opens_none_and_a_comment_or_a_pattern_is_no_class() -> Fine {
    judged(
        CARD,
        "style-marks",
        &[
            ("export const accept = \"*/*\";", NONE),
            ("export const files = \"./pages/**/*.tsx\";", NONE),
            ("export const seen = \"text-ink/20\";", TEXT),
            ("/** x */", NONE),
            (
                "export const a = \"**/*.ts\"; export const b = \"text-ink/20\"; export const c = \"**/*.ts\";",
                TEXT,
            ),
            (
                "export const d = \"one // two\"; export const e = \"text-ink/20\";",
                TEXT,
            ),
            ("export const f = 1;// was text-ink/20", NONE),
            ("export const g = 1;/* was text-ink/20 */", NONE),
            ("export const h = /^font-[a-z]+$/;", NONE),
            ("export const i = /font-[0-9]+/;", NONE),
            ("export const j = <p>text-ink/20 or font-[Other]</p>;", NONE),
        ],
    )
}

#[test]
fn a_class_counts_with_the_classes_of_its_own_text() -> Fine {
    judged(
        CARD,
        "style-classes",
        &[
            (
                "export const a = <p>Don't <b className=\"text-ink/50\">stop</b> <i className=\"text-sm\">now</i></p>;",
                NONE,
            ),
            ("export const b = [\"text-sm\", \"text-ink/50\"];", NONE),
            ("export const c = \"text-[11px] text-ink/50\";", TEXT),
            ("export const d = \"text-[0.8rem] text-ink/50\";", TEXT),
            ("export const e = \"text-[20px] text-ink/50\";", NONE),
            ("export const f = \"md:text-sm text-ink/50\";", TEXT),
            (
                "export const g = [\"max-md:text-sm text-ink/50\", \"p-4\"];",
                TEXT,
            ),
            ("export const g1 = \"min-[9px]:text-sm text-ink/50\";", TEXT),
            ("export const g2 = \"@md:text-sm text-ink/50\";", TEXT),
            ("export const g3 = \"text-[length:9px] text-ink/50\";", TEXT),
            ("export const g4 = \"text-sm/6 text-ink/50\";", TEXT),
            (
                "export const h = \"text-lg placeholder:text-sm text-ink/50\";",
                NONE,
            ),
            (
                "export const i = \"text-lg file:text-sm text-ink/50\";",
                NONE,
            ),
            ("export const j = \"file:text-sm file:text-ink/50\";", TEXT),
            ("export const k = \"!text-ink/20\";", TEXT),
            ("export const l = \"text-ink/20!\";", TEXT),
            ("export const m = `p-4 ${a} text-ink/20`;", TEXT),
            ("export const n = `text-ink/2${a}`;", NONE),
            ("export const o = \"font-[450.5]\";", NONE),
            ("export const p = \"[font-family:Other]\";", FONT),
            ("export const q = \"font-['Other_Sans']\";", FONT),
            ("export const r = 'data-[x=\"y\"]:text-ink/20';", TEXT),
        ],
    )
}

#[test]
fn a_disabled_or_placeholder_state_passes_beside_the_text_too_and_its_opposite_does_not() -> Fine {
    judged(
        CARD,
        "style-states",
        &[
            (
                "export const a = disabled ? \"text-ink/30\" : \"text-ink\";",
                NONE,
            ),
            (
                "export const b = disabled ? \"text-ink\" : \"text-ink/30\";",
                TEXT,
            ),
            (
                "export const c = !props.isDisabled ? \"text-ink\" : \"text-ink/30\";",
                NONE,
            ),
            (
                "export const d = cn(\"text-ink\", (isDisabled && open) && \"text-ink/30\");",
                NONE,
            ),
            (
                "export const e = (disabled || open) && \"text-ink/30\";",
                TEXT,
            ),
            ("export const f = open && \"text-ink/30\";", TEXT),
            ("export const g = cn({ \"text-ink/30\": disabled });", NONE),
            ("export const h = cn({ \"text-ink/30\": !disabled });", TEXT),
            (
                "export const i = { disabled: { true: \"text-ink/30\", false: \"text-ink\" } };",
                NONE,
            ),
            (
                "export const j = { disabled: { true: \"text-ink\", false: \"text-ink/30\" } };",
                TEXT,
            ),
            (
                "export const k = disabled && <p className=\"text-ink/20\">Closed</p>;",
                TEXT,
            ),
            ("export const l = \"not-disabled:text-ink/20\";", TEXT),
            ("export const m = \"[&:not(:disabled)]:text-ink/20\";", TEXT),
            (
                "export const n = \"data-[disabled=false]:text-ink/20\";",
                TEXT,
            ),
            (
                "export const o = 'data-[state=\"disabled\"]:text-ink/20';",
                NONE,
            ),
            (
                "export const o1 = open && isDisabled && \"text-ink/30\";",
                NONE,
            ),
            (
                "export const o2 = !disabled && open ? \"text-ink\" : \"text-ink/30\";",
                TEXT,
            ),
            (
                "export const p = \"group-disabled:text-ink/20 text-ink/30\";",
                TEXT,
            ),
            ("export const q = \"disabled:not-hover:text-ink/30\";", NONE),
            ("export const r = \"not-first:disabled:text-ink/30\";", NONE),
            (
                "export const s = \"disabled:[&:not(.x)]:text-ink/30\";",
                NONE,
            ),
            ("export const t = \"not-aria-disabled:text-ink/20\";", TEXT),
        ],
    )?;
    judged(
        "web/state.css",
        "style-sheet-states",
        &[
            (".a:disabled { @apply text-ink/20; }", NONE),
            (".a::placeholder { @apply text-ink/40; }", NONE),
            (".a { &:disabled { @apply text-ink/20; } }", NONE),
            (
                ".a { &:disabled { color: red; } @apply text-ink/20; }",
                TEXT,
            ),
            (".a:disabled { .b { @apply text-ink/20; } }", NONE),
            (".a:not(:disabled) { @apply text-ink/20; }", TEXT),
            (".a, .a:disabled { @apply text-ink/20; }", TEXT),
            (".a { @apply p-4 text-ink/20 }", TEXT),
            (".btn:disabled:not(.loading) { @apply text-ink/30; }", NONE),
            (".btn:not(.a, .b):disabled { @apply text-ink/30; }", NONE),
            (
                "input:not([type=\"checkbox\"]):disabled { @apply text-ink/30; }",
                NONE,
            ),
            (
                "input:not(.plain)::placeholder { @apply text-ink/40; }",
                NONE,
            ),
            (
                ":is(input:not([type=\"checkbox\"]), textarea):disabled { @apply text-ink/30; }",
                NONE,
            ),
            (".not-prose input:disabled { @apply text-ink/30; }", NONE),
            ("input:not(:disabled) { @apply text-ink/30; }", TEXT),
            (".b:not(:disabled):hover { @apply text-ink/30; }", TEXT),
        ],
    )
}

#[test]
fn a_style_in_a_string_is_read_with_its_escapes_and_its_open_parts_pass() -> Fine {
    judged(
        CARD,
        "style-strings",
        &[
            ("export const a = \"font-family: %s\";", NONE),
            ("export const b = \"h1{font-family:Plain Sans\\n}\";", NONE),
            ("export const c = \"h1{font-family:Other\\n}\";", FONT),
            ("export const d = \"font-family: \\\"Other\\\"\";", FONT),
            (
                "export const e = \"font-family: \\\"Plain Sans\\\"\";",
                NONE,
            ),
            ("export const f = `font-family: ${a};`;", NONE),
            (
                "export const g = '<p style=\"font-family: Other\">Hi</p>';",
                FONT,
            ),
            ("export const h = '<p class=\"text-ink/20\">Hi</p>';", TEXT),
            (
                "export const h1 = \"<script>const a = 'text-ink/20'</script>\";",
                NONE,
            ),
            ("export const i = \"color: red; font-family: Other\";", FONT),
            ("export const j = styled.p`", NONE),
            ("  ${a}", NONE),
            ("  font-family: Other;", FONT),
            ("  // font-family: Other;", NONE),
            ("  color: ${() => {", NONE),
            ("    return a;", NONE),
            ("  }};", NONE),
            ("  font-family: Other;", FONT),
            ("`;", NONE),
        ],
    )
}

#[test]
fn a_style_sheet_is_read_with_its_comments_strings_and_dialects() -> Fine {
    judged(
        "web/card.css",
        "style-sheet",
        &[
            (".a{font-family:Plain Sans/* was Other */}", NONE),
            (".a{color:red/* text-ink/20 */}", NONE),
            (".a { FONT-FAMILY: Other; }", FONT),
            (".a { font-family: -webkit-body; }", NONE),
            (
                ".a { background: url(//x.example/a.png); font-family: Other }",
                FONT,
            ),
            (
                ".a { background: url(data:b;c/*d); font-family: Other }",
                FONT,
            ),
            (".a { content: \"/*\"; font-family: Other }", FONT),
            (".a { content: \"\\\"/*\"; font-family: Other }", FONT),
            (".a { content: \"; font-family: Other\" }", NONE),
            (".a { font-family:", NONE),
            ("  Other, serif; }", FONT),
            (".a { @apply p-4", NONE),
            ("  text-ink/20; }", TEXT),
            (".a { font-family: icomoon; }", NONE),
            (".a { font-family: Material Icons; }", NONE),
            (".a { font-family: 'Phosphor'; }", NONE),
            (".a { font-family: lucide; }", NONE),
            (".a { font-family: 'Apple Color Emoji'; }", NONE),
            (".a { font-family: 'Segoe UI Symbol'; }", NONE),
            (".a { font-family: 'FontAwesome'; }", NONE),
            (".a { background: url(\"a)b;font-family:Other;\"); }", NONE),
            (".a { content: 'open", NONE),
            ("  ; font-family: Other; }", FONT),
            (".a { font-family: theme(fonts.body); }", NONE),
            ("/* .a { font-family: Other; }", NONE),
        ],
    )?;
    judged(
        "web/card.scss",
        "style-scss",
        &[
            ("$body: Other; // was text-ink/20 \"", NONE),
            (".a { font-family: $body; }", NONE),
            (".a { font-family: #{$body}, serif; }", NONE),
            (".a-#{$x} { .b { font-family: Other; } }", FONT),
            (".c { // a note", NONE),
            ("  font-family: Other; }", FONT),
            (".a { @apply text-ink/20; }", TEXT),
        ],
    )?;
    judged(
        "web/card.less",
        "style-less",
        &[
            ("@body: Other; // was \"", NONE),
            (".a { font-family: @body; }", NONE),
            (".a { font-family: ~\"@{body}\"; }", NONE),
            (".a-@{x} { .b { font-family: Other; } }", FONT),
        ],
    )
}

#[test]
fn a_page_counts_by_its_class_and_style_attributes_its_sheets_and_its_scripts() -> Fine {
    judged(
        PAGE,
        "style-page",
        &[
            (
                "<p style=\"font-family: &quot;Plain Sans&quot;\">Hi</p>",
                NONE,
            ),
            ("<p style=\"font-family: &quot;Other&quot;\">Hi</p>", FONT),
            ("<p style=\"font-family: {{ font }}\">Hi</p>", NONE),
            ("<p style=\"font-family: <%= font %>\">Hi</p>", NONE),
            ("<p class=\"text-ink/20\">Hi</p>", TEXT),
            ("<p class=text-ink/20>Hi</p>", TEXT),
            (
                "<p title=\"text-ink/20\">Write <code>text-ink/20</code></p>",
                NONE,
            ),
            ("<!-- <p class=\"text-ink/20\">Hi</p> -->", NONE),
            (
                "<p :class=\"disabled ? 'text-ink/20' : 'text-ink'\">Hi</p>",
                NONE,
            ),
            ("<p :class=\"{ 'text-ink/20': open }\">Hi</p>", TEXT),
            ("<style>", NONE),
            (".a { font-family: Other; }", FONT),
            ("</style>", NONE),
            ("<script>", NONE),
            ("export const a = \"text-ink/20\"; // text-ink/20", TEXT),
            ("</script>", NONE),
        ],
    )
}

#[test]
fn each_language_with_a_grammar_is_read_and_another_is_named() -> Fine {
    let repo = with(DESIGN, "style-endings")?;
    for ending in ["ts", "tsx", "js", "jsx", "mjs", "cjs", "mts", "cts"] {
        let path = format!("packages/shared/src/card.{ending}");
        let wanted = [format!("1 {TEXT}")];
        assert_eq!(
            found(&repo, &path, &class("text-ink/20"))?,
            wanted,
            "{ending}"
        );
    }
    for (ending, body) in [
        ("css", ".a { font-family: Other; }"),
        ("scss", ".a { font-family: Other; }"),
        ("less", ".a { font-family: Other; }"),
        ("html", "<p style=\"font-family: Other\">Hi</p>"),
    ] {
        let wanted = [format!("1 {FONT}")];
        assert_eq!(
            found(&repo, &format!("web/card.{ending}"), body)?,
            wanted,
            "{ending}"
        );
    }
    for (ending, language) in [("vue", "Vue"), ("svelte", "Svelte")] {
        let path = format!("web/card.{ending}");
        put(&repo, &path, "<p class=\"text-ink/20\">Hi</p>\n")?;
        let said = check(&repo)?.said;
        let named = format!("not judged by any job: {language}, 1 changed file, first {path}");
        assert!(said.contains(&named), "{said}");
        fs::remove_file(repo.root.join(&path))?;
    }
    Ok(())
}

/// A busy machine is slow for both sizes, but only work that grows with the square of the text takes four times as long for twice the text.
#[test]
fn two_megabytes_of_short_tags_or_of_classes_on_one_line_take_twice_as_long_as_one() -> Fine {
    const SIZE: usize = 2_000_000;
    let repo = with(DESIGN, "style-long")?;
    let tags = |size: usize| {
        let read = "<p class=\"text-ink\">Hi</p>\n";
        "<b>x</b>\n".repeat(size / 9) + read
    };
    let signs = |size: usize| format!("<p class=\"text-ink {}\">Hi</p>\n", "&".repeat(size / 10));
    let line = |size: usize| {
        let classes = "text-ink/60,".repeat(size / 12);
        format!("export const a = \"{classes}\";\n")
    };
    let deep = |size: usize| {
        let chain = "disabled && ".repeat(size * 3 / 4_000);
        format!("export const a = {chain}\"text-ink\";\n")
    };
    let took = |path: &str, body: &str| -> Result<Duration, Box<dyn Error>> {
        let start = Instant::now();
        assert_eq!(found(&repo, path, body)?, Vec::<String>::new());
        Ok(start.elapsed())
    };
    let bodies: [(&str, &dyn Fn(usize) -> String); 4] = [
        (PAGE, &tags),
        ("web/signs.html", &signs),
        ("web/one.js", &line),
        ("web/deep.js", &deep),
    ];
    for (path, body) in bodies {
        let half = took(path, &body(SIZE / 2))?;
        let whole = took(path, &body(SIZE))?;
        assert!(
            whole < half * 3 + Duration::from_secs(2) && whole < Duration::from_secs(40),
            "{path}: {half:?}, then {whole:?}"
        );
    }
    Ok(())
}

#[test]
fn a_page_with_too_many_open_tags_or_bytes_is_named_and_not_read_in_seconds() -> Fine {
    let repo = with(DESIGN, "style-open")?;
    let used = "export const z = \"text-ink\";\n";
    let string = |body: &str| format!("{used}export const s = \"{body}\";\n");
    let many = "<a ".repeat(160_000);
    for (path, body, line) in [
        ("web/open.js", string(&many), 2),
        ("web/nested.js", string(&"<b>".repeat(65_000)), 2),
        ("web/unmatched.js", string(&"<a></i>".repeat(30_000)), 2),
        ("web/long.js", string(&"<i></i>".repeat(10_000)), 2),
        ("web/notes.js", string(&"<i><!-- ".repeat(1_000)), 2),
        (
            "web/open.html",
            format!("<p class=\"text-ink\">Hi</p>\n{}\n", "<a ".repeat(3_000)),
            1,
        ),
        (
            "web/bare.html",
            format!("<p class=\"text-ink\">Hi</p>\n{}\n", "<!-- ".repeat(1_000)),
            1,
        ),
    ] {
        put(&repo, path, body)?;
        let start = Instant::now();
        let ran = check(&repo)?;
        let took = start.elapsed();
        fs::remove_file(repo.root.join(path))?;
        let named = format!("own-rules: {path} not fully read (line {line}, a page with ");
        assert!(ran.said.contains(&named), "{path}: {}", ran.said);
        assert!(took < Duration::from_secs(40), "{path}: {took:?}");
    }
    let closed = "<ul>\n".to_owned() + &"<li>a<br><img src=x><input/>\n".repeat(2_000);
    let script = format!("<script>{}</script>\n", "a<b;".repeat(2_000));
    let notes = format!("<!-- {} -->\n", "<div>".repeat(2_000));
    let signs = "<path/>".repeat(600);
    let tail = "<p class=\"text-ink/20\">Hi</p>\n";
    let page = closed + &signs + "</ul>\n" + &script + &notes + tail;
    assert_eq!(found(&repo, PAGE, &page)?, [format!("2005 {TEXT}")]);
    Ok(())
}

#[test]
fn a_selector_list_is_split_only_outside_brackets_and_quotes() -> Fine {
    judged(
        "web/card.css",
        "style-selectors",
        &[
            (
                ":is(input, textarea)::placeholder { @apply text-ink/40; }",
                NONE,
            ),
            (".btn:is(a, button):disabled { @apply text-ink/30; }", NONE),
            (
                ".a:where(input, select):disabled { @apply text-ink/30; }",
                NONE,
            ),
            (".a[data-x=\"a,b\"]:disabled { @apply text-ink/30; }", NONE),
            (".a\\,b:disabled { @apply text-ink/30; }", NONE),
            (":is(a, b):disabled, .card { @apply text-ink/30; }", TEXT),
            (
                ".a[title=\"(\"], input:disabled { @apply text-ink/30; }",
                TEXT,
            ),
            (".a { *font-family: Other; }", FONT),
            (".b { _font-family: Other; }", FONT),
        ],
    )
}

#[test]
fn a_bound_class_of_a_page_and_a_class_with_a_semicolon_are_read() -> Fine {
    judged(
        PAGE,
        "style-bound",
        &[
            ("<p [ngClass]=\"{'text-ink/20': open}\">Hi</p>", TEXT),
            ("<p [class]=\"'text-ink/20'\">Hi</p>", TEXT),
            ("<script>a = \"text-ink/20;\";</script>", TEXT),
        ],
    )
}
