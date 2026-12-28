//! Whether a part of the library shows something, or is an empty shell that only bears its name.

use crate::design_carriers::carriers;
use crate::design_imports::Module;
use crate::design_library::Library;
use crate::design_own::{FLUTTER_DIALOGS, FLUTTER_FRAMES, dart_calls};
use crate::design_parts::Lang;
use crate::design_proof::code_of;

pub(crate) const FLUTTER_CONTROLS: [&str; 20] = [
    "Checkbox",
    "CupertinoButton",
    "CupertinoSwitch",
    "CupertinoTextField",
    "DropdownButton",
    "DropdownButtonFormField",
    "DropdownMenu",
    "ElevatedButton",
    "FilledButton",
    "FloatingActionButton",
    "IconButton",
    "MaterialButton",
    "OutlinedButton",
    "Radio",
    "SegmentedButton",
    "Slider",
    "Switch",
    "TextButton",
    "TextField",
    "TextFormField",
];
pub(crate) const CONSTRUCTORS: [&str; 7] = [
    "adaptive", "extended", "filled", "icon", "large", "outlined", "tonal",
];
const FLUTTER_TEXT: [&str; 2] = ["RichText", "Text"];
/// Calls that show nothing, so a part made of them alone is an empty shell.
const SHELLS: [&str; 6] = [
    "EmptyView",
    "Key",
    "Placeholder",
    "SizedBox",
    "Spacer",
    "ValueKey",
];
/// Boxes that show nothing until something stands in them.
const BOXES: [&str; 12] = [
    "Align",
    "Card",
    "Center",
    "Column",
    "Container",
    "Expanded",
    "ListView",
    "Padding",
    "Row",
    "SafeArea",
    "Stack",
    "Wrap",
];
const WEB_BOXES: [&str; 10] = [
    "article", "aside", "div", "footer", "header", "main", "nav", "p", "section", "span",
];

pub(crate) fn draws_dart(text: &str) -> bool {
    [
        &FLUTTER_FRAMES[..],
        &FLUTTER_DIALOGS,
        &FLUTTER_CONTROLS,
        &FLUTTER_TEXT,
    ]
    .iter()
    .any(|names| !dart_calls(text, names, &CONSTRUCTORS).is_empty())
}

/// Whether a web file draws an element of the page itself. React Native has them in a package.
pub(crate) fn draws_web(module: &Module) -> bool {
    module.draws
        || module
            .imports
            .iter()
            .any(|import| import.spec == "react-native" && module.rendered.contains(&import.local))
}

/// The code of a Dart or Swift file with no comment and with nothing in its texts, so that a word in one is no name.
pub(crate) fn bare_code(text: &str) -> String {
    let mut bare = String::new();
    for line in code_of(text).lines() {
        let mut open = None;
        let mut signs = line.chars().peekable();
        while let Some(sign) = signs.next() {
            if open.is_some() {
                if sign == '\\' {
                    signs.next();
                } else if open == Some(sign) {
                    open = None;
                    bare.push(sign);
                }
                continue;
            }
            if sign == '/' && signs.peek() == Some(&'/') {
                break;
            }
            if matches!(sign, '"' | '\'') {
                open = Some(sign);
            }
            bare.push(sign);
        }
        bare.push('\n');
    }
    bare
}

/// The capital names that a code text calls, also through a named constructor, and whether the call holds something.
pub(crate) fn calls(code: &str) -> Vec<(&str, bool)> {
    let is_word = |sign: char| sign.is_alphanumeric() || sign == '_';
    let found = code
        .match_indices(['(', '{', '.'])
        .filter_map(|(at, sign)| {
            let before = without_types(code.get(..at)?.trim_end());
            let word = before.rsplit(|sign| !is_word(sign)).next()?;
            let ahead = before.strip_suffix(word)?.trim_end();
            let is_told = ["class", "struct", "extends"]
                .iter()
                .any(|mark| ahead.ends_with(mark));
            let is_name = word.starts_with(|sign: char| sign.is_uppercase()) && !is_told;
            let inside = code.get(at + sign.len()..)?.trim_start();
            // `Title.gap` reads a value, and `Title.large(` draws.
            let after = inside.trim_start_matches(is_word);
            let is_called = sign != "." || after != inside && after.starts_with('(');
            (is_name && is_called).then_some((word, !inside.starts_with([')', '}'])))
        });
    found.collect()
}

/// `Select` of `Select<int>`.
fn without_types(before: &str) -> &str {
    let mut depth = 0_usize;
    for (at, sign) in before.char_indices().rev() {
        match sign {
            '>' => depth += 1,
            '<' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 {
            let is_type = sign == '<';
            return if is_type {
                before.get(..at).unwrap_or(before)
            } else {
                before
            };
        }
    }
    before
}

/// Whether a code text makes a widget or a view that shows something.
pub(crate) fn shows(code: &str) -> bool {
    calls(code)
        .into_iter()
        .any(|(name, is_full)| !SHELLS.contains(&name) && (is_full || !BOXES.contains(&name)))
}

/// What stands between this start and the end of the code.
pub(crate) fn body_of<'c>(code: &'c str, start: &str) -> &'c str {
    code.split_once(start).map_or("", |(_, body)| body)
}

/// The code from the line that declares a name to the next thing that the file declares.
fn own_code<'c>(code: &'c str, name: &str) -> Option<&'c str> {
    let start = ["class", "struct", "function", "const"]
        .iter()
        .find_map(|word| {
            let start = format!("{word} {name}");
            let mut found = code.match_indices(&start);
            let is_whole = |at: usize| {
                let next = code.get(at + start.len()..).unwrap_or_default();
                !next.starts_with(|sign: char| sign.is_alphanumeric() || sign == '_')
            };
            found.find_map(|(at, _)| is_whole(at).then_some(at))
        })?;
    let rest = code.get(start..)?;
    let next = rest.match_indices('\n').find(|(at, _)| {
        let line = rest.get(at + 1..).unwrap_or_default();
        line.starts_with(|sign: char| sign.is_alphabetic() || sign == '@')
    });
    rest.get(..next.map_or(rest.len(), |(at, _)| at))
}

/// The markup with no box that holds nothing, such as `<div />`.
fn without_empty_boxes(text: &str) -> String {
    let mut left = text.to_owned();
    for name in WEB_BOXES {
        for empty in [
            format!("<{name} />"),
            format!("<{name}/>"),
            format!("<{name}></{name}>"),
        ] {
            left = left.replace(&empty, "");
        }
    }
    left
}

/// Whether a part shows something itself or hands on the part of a package.
fn is_real(lang: Lang, name: &str, file: &str, text: &str) -> bool {
    let code = if lang == Lang::Web {
        code_of(text)
    } else {
        bare_code(text)
    };
    let built = |start: &str| {
        // A widget with a state of its own is built by another class of the file.
        let own = own_code(&code, name).filter(|own| own.contains(start));
        shows(body_of(own.unwrap_or(&code), start))
    };
    match lang {
        Lang::Dart => built("Widget build("),
        Lang::Swift => built("var body"),
        Lang::Web => {
            let left = without_empty_boxes(text);
            let module = Module::read(file, &left);
            let is_handed = module
                .handed
                .iter()
                .any(|(shown, _, spec)| shown == name && !spec.starts_with('.'));
            let is_null = own_code(&code, name).is_some_and(|own| {
                (own.contains("return null") || own.contains("=> null"))
                    && !own.contains("</")
                    && !own.contains("/>")
            });
            let is_drawn = module.draws || !module.rendered.is_empty() || code.contains("styled");
            is_handed || is_drawn && !is_null && !carriers(file, text).contains(name)
        }
    }
}

/// The parts of the library that are no empty shell, each with its file.
pub(crate) fn real_parts(library: &Library) -> Vec<(Lang, String, String)> {
    let all = library.parts.iter().filter(|((lang, name), entry)| {
        is_real(*lang, name, &entry.file, library.text_of(&entry.file))
    });
    all.map(|((lang, name), entry)| (*lang, name.clone(), entry.file.clone()))
        .collect()
}
