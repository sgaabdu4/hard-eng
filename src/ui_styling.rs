//! Styling in a file of a screen that is no look of the screen: the stylesheet of the whole app, the parts of a PDF or
//! a drawn picture, which can read neither classes nor tokens, and paddings in Dart and Swift.

use crate::design_imports::join;
use crate::design_parts::{self as parts, ending, is_aside, nodes};
use crate::git;
use crate::ui_places::{body_of, is_name};
use crate::work::CheckError;
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use tree_sitter::Node;

const PDF: &str = "@react-pdf/renderer";
const PICTURES: [&str; 2] = ["next/og", "@vercel/og"];
const SCRIPTS: [&str; 4] = ["*.ts", "*.tsx", "*.js", "*.jsx"];
/// Parts of a PDF. A file of a PDF draws with one of the first five.
const PDF_PARTS: [&str; 5] = ["View", "Page", "Document", "Text", "Svg"];
/// What a stylesheet holds that sets up the whole app.
const WHOLE: [&str; 5] = [
    "@import \"tailwindcss",
    "@import 'tailwindcss",
    "@tailwind ",
    "@theme",
    ":root",
];
/// How many stylesheets deep `@import` is followed.
const DEPTH: usize = 3;
/// Looks in Dart and Swift. A line of the rule with none of them holds only a padding.
const LOOKS: [&str; 13] = [
    "BoxDecoration",
    "BoxShadow",
    "TextStyle",
    "BorderRadius",
    "Border.",
    "cornerRadius",
    "shadow",
    "foregroundColor",
    "foregroundStyle",
    "background",
    "border",
    "clipShape",
    "font",
];

/// How a file is drawn when no browser shows it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Drawn {
    Pdf,
    Picture,
}

/// The files that draw a PDF or a picture, read when a finding asks for them.
pub(crate) struct Drawings {
    root: PathBuf,
    pdf: OnceCell<BTreeSet<String>>,
    pictures: OnceCell<Vec<(String, String)>>,
}

impl Drawings {
    pub(crate) fn new(root: &Path) -> Drawings {
        Drawings {
            root: root.to_path_buf(),
            pdf: OnceCell::new(),
            pictures: OnceCell::new(),
        }
    }

    pub(crate) fn drawn(&self, path: &str, text: &str) -> Result<Option<Drawn>, CheckError> {
        let Some(tree) = parts::script(path).and_then(|grammar| parts::parse(text, &grammar))
        else {
            return Ok(None);
        };
        let all = nodes(tree.root_node());
        if self.is_pdf(path, text, &all)? {
            return Ok(Some(Drawn::Pdf));
        }
        Ok(self.is_picture(path, text)?.then_some(Drawn::Picture))
    }

    /// Whether the file gets the parts of the PDF package in another way than by an `import` of its own, and draws with them.
    fn is_pdf(&self, path: &str, text: &str, all: &[Node<'_>]) -> Result<bool, CheckError> {
        let known = match self.pdf.get() {
            Some(known) => known,
            None => {
                let files = git::files_now_holding(&self.root, PDF, &SCRIPTS)?;
                self.pdf.get_or_init(|| files.into_iter().collect())
            }
        };
        let is_named = || {
            let sources = all.iter().filter(|node| node.kind() == "import_statement");
            sources
                .filter_map(|node| node.child_by_field_name("source"))
                .map(|source| parts::text(text, source).trim_matches(['"', '\'']))
                .any(|spec| files_of(path, spec).iter().any(|file| ends(known, file)))
        };
        if known.is_empty() || !(text.contains(PDF) || is_named()) {
            return Ok(false);
        }
        let tags: Vec<&str> = all
            .iter()
            .filter(|node| {
                matches!(
                    node.kind(),
                    "jsx_opening_element" | "jsx_self_closing_element"
                )
            })
            .filter_map(|node| node.child_by_field_name("name"))
            .map(|name| parts::text(text, name))
            .collect();
        let is_taken = |part: &str| {
            all.iter().any(|node| {
                node.kind() == "shorthand_property_identifier_pattern"
                    && parts::text(text, *node) == part
            })
        };
        let is_part = |tag: &&str| match tag.split_once('.') {
            Some((_, part)) => PDF_PARTS.contains(&part),
            None => PDF_PARTS.contains(tag) && is_taken(tag),
        };
        let is_of_page =
            |tag: &&str| tag.starts_with(|c: char| c.is_ascii_lowercase()) && !tag.contains('.');
        // No part of a PDF reads a class, so a file with one draws for a browser too.
        let has_class = all.iter().any(|node| {
            node.kind() == "property_identifier" && parts::text(text, *node) == "className"
        });
        Ok(!has_class
            && !tags.iter().any(is_of_page)
            && (tags.iter().any(is_part) || (tags.is_empty() && ending(path) == "ts")))
    }

    /// Whether each file that draws a part of this file draws a picture.
    fn is_picture(&self, path: &str, text: &str) -> Result<bool, CheckError> {
        let known = match self.pictures.get() {
            Some(known) => known,
            None => {
                let mut files = BTreeSet::new();
                for name in PICTURES {
                    files.extend(git::files_now_holding(&self.root, name, &SCRIPTS)?);
                }
                let read = |file: String| {
                    let text = fs::read_to_string(self.root.join(&file)).unwrap_or_default();
                    (text.contains("ImageResponse") && !is_aside(&file)).then_some((file, text))
                };
                self.pictures
                    .get_or_init(|| files.into_iter().filter_map(read).collect())
            }
        };
        if known.iter().any(|(file, _)| file == path) {
            return Ok(true);
        }
        let names: BTreeSet<&str> = known
            .iter()
            .flat_map(|(_, other)| drawn_parts(other))
            .filter(|name| body_of(text, name).is_some())
            .collect();
        // Each part of the file must be free of pages, not only the one of the picture.
        let words = text.split(|c| !is_name(c));
        let declared = words
            .filter(|word| word.starts_with(|c: char| c.is_ascii_uppercase()))
            .filter(|word| body_of(text, word).is_some());
        let declared: BTreeSet<&str> = declared.collect();
        for name in names.union(&declared) {
            let files = git::files_now_holding(&self.root, &format!("<{name}"), &SCRIPTS)?;
            for file in files.iter().filter(|file| *file != path && !is_aside(file)) {
                let other = fs::read_to_string(self.root.join(file)).unwrap_or_default();
                let is_known = known.iter().any(|(one, _)| one == file);
                if !is_known && drawn_parts(&other).contains(name) {
                    return Ok(false);
                }
            }
        }
        Ok(!names.is_empty())
    }

    /// Whether the line only loads the stylesheet that sets up the whole app.
    pub(crate) fn loads_whole_sheet(&self, path: &str, line: &str) -> Result<bool, CheckError> {
        let named = line.trim().strip_prefix("import").map(str::trim_start);
        let Some(spec) = named.filter(|rest| rest.starts_with(['"', '\''])) else {
            return Ok(false);
        };
        let spec = spec.trim_end_matches(';').trim_matches(['"', '\'']);
        self.sets_up(path, spec, DEPTH)
    }

    fn sets_up(&self, from: &str, spec: &str, depth: usize) -> Result<bool, CheckError> {
        let name = spec.rsplit('/').next().unwrap_or(spec);
        if depth == 0 || !matches!(ending(name), "css" | "scss" | "less") {
            return Ok(false);
        }
        if let Some(asked) = files_of(from, spec) {
            for file in git::files_now_holding(&self.root, "", &[&format!("*{name}")])? {
                if !is_file(&file, &asked) {
                    continue;
                }
                let sheet = fs::read_to_string(self.root.join(&file)).unwrap_or_default();
                let lines = || sheet.lines().map(str::trim_start);
                if lines().any(|line| WHOLE.iter().any(|sign| line.starts_with(sign))) {
                    return Ok(true);
                }
                for inner in lines().filter_map(|line| line.strip_prefix("@import")) {
                    let quoted = inner.trim_start().split(['"', '\'']).nth(1);
                    if let Some(spec) = quoted
                        && self.sets_up(&file, spec, depth - 1)?
                    {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }
}

/// Whether what a line of Dart or Swift holds for the rule for screens is only a padding, without a number of its own.
pub(crate) fn is_padding(path: &str, text: &str, line: usize) -> bool {
    let words: &[&str] = match ending(path) {
        "dart" => &["Padding(", "Padding.new", "EdgeInsets"],
        "swift" => &[".padding("],
        _ => return false,
    };
    let start = text.split_inclusive('\n').take(line).map(str::len).sum();
    let rest: &str = text.get(start..).unwrap_or_default();
    let row = rest.lines().next().unwrap_or_default();
    let has_number = |word: &str| {
        row.match_indices(word).any(|(at, _)| {
            word != "Padding("
                && rest
                    .get(at..)
                    .is_some_and(|call| holds_number(arguments(call)))
        })
    };
    words.iter().any(|word| row.contains(word))
        && !LOOKS.iter().any(|look| row.contains(look))
        && !words.iter().any(|word| has_number(word))
}

/// What stands in the first parentheses of a text.
fn arguments(call: &str) -> &str {
    let from = call.find('(').map_or(call.len(), |at| at + 1);
    let mut depth = 1_usize;
    let end = call
        .char_indices()
        .skip_while(|(at, _)| *at < from)
        .find(|(_, c)| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            depth == 0
        });
    call.get(from..end.map_or(call.len(), |(at, _)| at))
        .unwrap_or_default()
}

/// Whether a text holds a number other than zero that is no part of a name.
fn holds_number(text: &str) -> bool {
    text.split(|c: char| !is_name(c) && c != '.')
        .filter(|word| word.starts_with(|c: char| c.is_ascii_digit() || c == '.'))
        .any(|word| word.parse::<f64>().is_ok_and(|number| number > 0.0))
}

/// The names of the parts that a text draws, as `<Name`.
fn drawn_parts(text: &str) -> BTreeSet<&str> {
    let after = text.split('<').skip(1);
    after
        .filter_map(|rest| rest.get(..rest.find(|c| !is_name(c))?))
        .filter(|name| name.starts_with(|c: char| c.is_ascii_uppercase()))
        .collect()
}

/// The file that an import names: from the folder of `path`, or the end of a path behind `@/` and `~/`.
fn files_of(path: &str, spec: &str) -> Option<String> {
    if let Some(rest) = spec.strip_prefix("@/").or_else(|| spec.strip_prefix("~/")) {
        return Some(format!("/{rest}"));
    }
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    spec.starts_with('.').then(|| join(folder, spec))?
}

/// Whether `file` is the asked one, with or without its ending.
fn is_file(file: &str, asked: &str) -> bool {
    let bare = file.rsplit_once('.').map_or(file, |(bare, _)| bare);
    [file, bare, bare.trim_end_matches("/index")]
        .iter()
        .any(|name| {
            *name == asked || (asked.starts_with('/') && (format!("/{name}")).ends_with(asked))
        })
}

fn ends(known: &BTreeSet<String>, asked: &str) -> bool {
    known.iter().any(|file| is_file(file, asked))
}
