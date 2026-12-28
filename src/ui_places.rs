//! Which files draw a screen, which of them hold the shared parts, and what the rules for them ask of other files.

use crate::added_places::is_test;
use crate::design_library::under;
use crate::design_parts::{self as parts, ending};
use crate::git;
use crate::graph;
use crate::project::{Project, Screens};
use crate::report::Location;
use crate::rules::{Context, Engine};
use crate::ui_loading;
use crate::ui_names::{self, Names};
use crate::ui_styling::{self, Drawings, Drawn};
use crate::work::CheckError;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Folders that hold shared parts in a project that names none.
const LIBRARY: [&str; 9] = [
    "ui",
    "atom",
    "atoms",
    "molecule",
    "molecules",
    "organism",
    "organisms",
    "design-system",
    "design_system",
];
const PARTS: [&str; 3] = ["widgets", "components", "templates"];
/// Where a folder of `PARTS` is shared, and not of one screen.
const SHARED: [&str; 6] = [
    "core",
    "shared",
    "common",
    "design",
    "widgets",
    "components",
];
/// Folders of whole screens, also inside a folder such as `ui`.
pub(crate) const SCREENS: [&str; 7] = [
    "screens", "screen", "pages", "page", "routes", "views", "features",
];
const SETTINGS: [&str; 2] = ["tailwind.config.*", "*/tailwind.config.*"];
const COLOURS: &str = "ui-typed-values";
pub(crate) const LOADING: &str = "ui-loading-states";
const STYLING: &str = "ui-screen-styling";
const UNKNOWN: &str = "ui-unknown-colour";
/// Words in the name of a part that shows that something loads. A skeleton needs no leave.
const WAITING: [&str; 3] = ["Spin", "Load", "Progress"];
const SKELETONS: [&str; 2] = ["Skeleton", "Shimmer"];
/// The first words of the point of the design that says what a screen shows while it waits.
const WAITING_POINT: [&str; 2] = ["Loading", "Waiting"];
/// Words that turn a sentence about a part into a ban.
const BANS: [&str; 7] = ["never", "not", "no", "avoid", "without", "don't", "instead"];

/// Whether a file is a shared part in a project that names no library.
pub(crate) fn is_usual_library(path: &str) -> bool {
    let folders: Vec<&str> = path.rsplit('/').skip(1).collect();
    for (at, folder) in folders.iter().enumerate() {
        if SCREENS.contains(folder) {
            return false;
        }
        let above = folders.get(at + 1);
        let is_shared = PARTS.contains(folder) && above.is_some_and(|above| SHARED.contains(above));
        if is_shared || LIBRARY.contains(folder) {
            return true;
        }
    }
    false
}

/// The screen folders of a project, without the files that only a finding needs.
#[derive(Default)]
pub(crate) struct Places(Screens);

impl Places {
    pub(crate) fn of(root: &Path) -> Result<Places, CheckError> {
        let named = Project::screens(root).map_err(|why| CheckError(why.to_string()))?;
        Ok(Places(named.unwrap_or_default()))
    }

    fn is_library(&self, path: &str) -> bool {
        if self.0.library.is_empty() {
            is_usual_library(path)
        } else {
            under(&self.0.library, path)
        }
    }

    pub(crate) fn context(&self, path: &str, text: &str) -> Context {
        let library = self.is_library(path);
        Context {
            ui: draws(path, text) || under(&self.0.pages, path) || under(&self.0.library, path),
            library,
            pdf_part: ending(path) == "dart" && prints(text),
            ..Context::default()
        }
    }
}

fn draws(path: &str, text: &str) -> bool {
    match ending(path) {
        "jsx" | "tsx" => true,
        "dart" => {
            text.contains("Widget build(")
                || ["material", "widgets", "cupertino"]
                    .iter()
                    .any(|name| text.contains(&format!("package:flutter/{name}.dart")))
        }
        "swift" => ["SwiftUI", "UIKit", "AppKit", "WidgetKit"]
            .iter()
            .any(|name| text.contains(&format!("import {name}"))),
        _ => false,
    }
}

/// A Dart file that draws a printed page.
pub(crate) fn prints(text: &str) -> bool {
    text.lines().any(|line| {
        let named = line
            .trim_start()
            .strip_prefix("import")
            .map(str::trim_start);
        named.is_some_and(|name| {
            let name = name.trim_start_matches(['"', '\'']);
            name.starts_with("package:pdf/") || name.starts_with("package:printing/")
        })
    })
}

/// Mail and drawn pictures cannot read the tokens of the project, so they hold copies of them.
pub(crate) fn holds_copies(text: &str) -> bool {
    ["@react-email/", "mjml", "next/og", "@vercel/og"]
        .iter()
        .any(|name| {
            text.contains(&format!("from \"{name}")) || text.contains(&format!("from '{name}"))
        })
}

/// What other files of the project say about a finding, read when the first finding asks for it.
pub(crate) struct Beyond {
    root: PathBuf,
    colours: OnceCell<BTreeSet<String>>,
    names: OnceCell<Option<Names>>,
    declared: RefCell<BTreeMap<String, Vec<String>>>,
    agreed: OnceCell<BTreeSet<String>>,
    drawings: Drawings,
}

impl Beyond {
    pub(crate) fn new(root: &Path) -> Beyond {
        Beyond {
            root: root.to_path_buf(),
            colours: OnceCell::new(),
            names: OnceCell::new(),
            declared: RefCell::default(),
            agreed: OnceCell::new(),
            drawings: Drawings::new(root),
        }
    }

    /// The findings that stay when the colour names and the parts of other files are known.
    pub(crate) fn kept(
        &self,
        engine: &Engine,
        places: &Places,
        path: &str,
        text: &str,
        found: Vec<Location>,
    ) -> Result<Vec<Location>, CheckError> {
        let has = |rule: &str| found.iter().any(|it| it.rule.as_deref() == Some(rule));
        let is_script = parts::script(path).is_some();
        let drawn = if has(COLOURS) || has(STYLING) {
            self.drawings.drawn(path, text)?
        } else {
            None
        };
        let typed = if drawn == Some(Drawn::Pdf) {
            Some(BTreeSet::new())
        } else if is_script && has(COLOURS) {
            let mut known = with_tokens(text, self.colours()?);
            if drawn.is_some() || holds_copies(text) {
                known = without_copies(&known, &self.values()?);
            }
            if drawn.is_some() {
                known = without_lengths(&known);
            }
            let scan = engine
                .scan_with_context([(path, known.as_str(), places.context(path, text))])
                .map_err(CheckError)?;
            let lines = scan.into_parts().0;
            Some(
                lines
                    .into_iter()
                    .filter(|it| it.rule.as_deref() == Some(COLOURS))
                    .filter_map(|it| it.line)
                    .collect::<BTreeSet<u32>>(),
            )
        } else {
            None
        };
        let has_view = ui_loading::can_wait(path, text)
            && engine.reads(LOADING, path, places.context(path, text));
        let waiting = if has_view {
            let of_rule = found
                .iter()
                .filter(|it| it.rule.as_deref() == Some(LOADING));
            let lines = of_rule.filter_map(|it| it.line).collect();
            Some(ui_loading::lines(self, path, text, lines)?)
        } else {
            None
        };
        let mut kept = Vec::new();
        for place in found {
            let line = place.line.unwrap_or(1);
            let is_free = match place.rule.as_deref() {
                Some(COLOURS) => typed.as_ref().is_some_and(|lines| !lines.contains(&line)),
                Some(LOADING) if waiting.is_some() => true,
                Some(STYLING) => {
                    let at = usize::try_from(line).unwrap_or(1).saturating_sub(1);
                    let row = text.lines().nth(at).unwrap_or_default();
                    drawn.is_some()
                        || ui_styling::is_padding(path, text, at)
                        || (is_script && self.drawings.loads_whole_sheet(path, row)?)
                }
                _ => false,
            };
            if !is_free {
                kept.push(place);
            }
        }
        kept.extend(waiting.into_iter().flatten().map(|line| Location {
            file: path.to_owned(),
            line: Some(line),
            rule: Some(LOADING.to_owned()),
            message: None,
        }));
        // The names stand in other files, so no pattern of one file finds these.
        if engine.reads(COLOURS, path, places.context(path, text)) {
            let unknown = ui_names::lines(path, text, || self.names())?;
            kept.extend(unknown.into_iter().map(|line| Location {
                file: path.to_owned(),
                line: Some(line),
                rule: Some(UNKNOWN.to_owned()),
                message: None,
            }));
        }
        Ok(kept)
    }

    /// The skeleton parts that the shared folders of the project give to other files, each with its file.
    pub(crate) fn skeletons(&self) -> Result<Vec<(String, String)>, CheckError> {
        let files = git::files_now_holding(&self.root, &SKELETONS, &["*.tsx", "*.jsx"])?;
        let mut known = Vec::new();
        for file in files {
            if is_test(&file) || file.contains(".stories.") || !is_usual_library(&file) {
                continue;
            }
            let text = self.read(&file);
            for (name, body) in declarations(&text) {
                if name.starts_with(|c: char| c.is_ascii_uppercase())
                    && SKELETONS.iter().any(|word| name.contains(word))
                    && (body.contains("/>") || body.contains("</"))
                    && is_given(&text, &name)
                {
                    known.push((name, file.clone()));
                }
            }
        }
        Ok(known)
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.root.join(file)).unwrap_or_default()
    }

    /// The names of the colours that the style files and the settings of Tailwind define.
    fn colours(&self) -> Result<&BTreeSet<String>, CheckError> {
        if let Some(known) = self.colours.get() {
            return Ok(known);
        }
        let mut names = BTreeSet::new();
        let styles = ["*.css", "*.scss", "*.less"];
        for file in git::files_now_holding(&self.root, &["--color-"], &styles)? {
            names.extend(theme_colours(&self.read(&file)));
        }
        for file in git::files_now_holding(&self.root, &["colors"], &SETTINGS)? {
            names.extend(config_colours(&file, &self.read(&file)));
        }
        Ok(self.colours.get_or_init(|| names))
    }

    /// What the style files define, when Tailwind 4 draws the project.
    fn names(&self) -> Result<Option<&Names>, CheckError> {
        if let Some(known) = self.names.get() {
            return Ok(known.as_ref());
        }
        let names = Names::of(&self.root)?;
        Ok(self.names.get_or_init(|| names).as_ref())
    }

    /// The colours and the lengths that the token files define.
    fn values(&self) -> Result<BTreeSet<String>, CheckError> {
        let mut found = BTreeSet::new();
        for file in git::files_now_holding(&self.root, &["--"], &["*.css", "*.scss", "*.less"])? {
            let text = self.read(&file);
            let named = text.split("--").skip(1);
            let set = named.filter_map(|rest| rest.split_once(':')?.1.split([';', '}']).next());
            found.extend(set.flat_map(values));
        }
        for file in git::files_now_holding(&self.root, &["theme"], &SETTINGS)? {
            found.extend(values(&self.read(&file)));
        }
        Ok(found)
    }

    /// The parts that the point about waiting in the design of the project names, such as `SpinnerStatus`.
    pub(crate) fn agreed(&self) -> Result<&BTreeSet<String>, CheckError> {
        if let Some(known) = self.agreed.get() {
            return Ok(known);
        }
        let mut names = BTreeSet::new();
        for file in git::files_now_holding(&self.root, &["`"], &["DESIGN.md", "*/DESIGN.md"])? {
            let text = self.read(&file);
            let is_part = |name: &&str| {
                name.starts_with(|c: char| c.is_ascii_uppercase())
                    && name.chars().all(is_name)
                    && !name.contains("Skeleton")
                    && WAITING.iter().any(|word| name.contains(word))
            };
            let points = waiting_points(&text);
            let sentences = points.iter().flat_map(|point| point.split(['.', ';']));
            let allowed = sentences.filter(|said| {
                let mut words = said.split(|c: char| !c.is_alphabetic() && c != '\'');
                !words.any(|word| BANS.contains(&word.to_lowercase().as_str()))
            });
            let quoted = allowed.flat_map(|said| said.split('`').skip(1).step_by(2));
            names.extend(quoted.filter(is_part).map(str::to_owned));
        }
        Ok(self.agreed.get_or_init(|| names))
    }

    /// The text of each script that declares a part of this name.
    pub(crate) fn declaring(&self, name: &str) -> Result<Vec<String>, CheckError> {
        if let Some(known) = self.declared.borrow().get(name) {
            return Ok(known.clone());
        }
        let files = git::files_now_holding(&self.root, &[name], &["*.tsx", "*.jsx", "*.js"])?;
        let texts: Vec<String> = files
            .iter()
            .map(|file| self.read(file))
            .filter(|text| body_of(text, name).is_some())
            .collect();
        let mut declared = self.declared.borrow_mut();
        declared.insert(name.to_owned(), texts.clone());
        Ok(texts)
    }
}

pub(crate) fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '$')
}

/// Each declaration at the start of a line, with its text up to the next one.
fn declarations(text: &str) -> Vec<(String, &str)> {
    let declares = |line: &str| {
        let mut words = line.split(|c| !is_name(c)).filter(|word| !word.is_empty());
        words
            .by_ref()
            .find(|word| !matches!(*word, "export" | "default" | "async"))
            .filter(|word| matches!(*word, "function" | "class" | "const" | "let"))
            .and_then(|_| words.next().map(str::to_owned))
    };
    let mut starts = Vec::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if !line.starts_with([' ', '\t'])
            && let Some(name) = declares(line)
        {
            starts.push((name, at));
        }
        at += line.len();
    }
    let ends: Vec<usize> = starts.iter().skip(1).map(|one| one.1).chain([at]).collect();
    starts
        .into_iter()
        .zip(ends)
        .filter_map(|((name, from), end)| Some((name, text.get(from..end)?)))
        .collect()
}

/// Whether the file exports this name of its own.
fn is_given(text: &str, name: &str) -> bool {
    let holds = |said: &str| said.split(|c| !is_name(c)).any(|word| word == name);
    let mut given = text
        .split("export")
        .skip(1)
        .map(|rest| match rest.trim_start() {
            list if list.starts_with('{') => list.split('}').next().unwrap_or_default(),
            one => one
                .split(['(', '=', ';', '\n', ':'])
                .next()
                .unwrap_or_default(),
        });
    given.any(holds)
}

/// The skeleton part for a file: one of its own package, else one of a package without screens.
pub(crate) fn skeleton_for<'s>(
    skeletons: &'s [(String, String)],
    listed: &BTreeSet<String>,
    file: &str,
) -> Option<&'s (String, String)> {
    let package = |file: &str| {
        let mut above = graph::folder_of(file);
        while !above.is_empty() && !listed.contains(&graph::join(above, "package.json")) {
            above = graph::folder_of(above);
        }
        above.to_owned()
    };
    let own = package(file);
    let has_screens = |home: &str| {
        let is_screen = |file: &&String| file.split('/').any(|part| SCREENS.contains(&part));
        listed
            .iter()
            .filter(is_screen)
            .any(|file| package(file) == home)
    };
    let shortest = |found: Vec<&'s (String, String)>| found.into_iter().min_by_key(|it| it.0.len());
    let (near, far): (Vec<_>, Vec<_>) = skeletons.iter().partition(|it| package(&it.1) == own);
    shortest(near).or_else(|| {
        let shared = far.into_iter().filter(|it| !has_screens(&package(&it.1)));
        shortest(shared.collect())
    })
}

pub(crate) fn body_of<'t>(text: &'t str, name: &str) -> Option<&'t str> {
    let mut all = declarations(text).into_iter();
    all.find(|one| one.0 == name).map(|one| one.1)
}

/// `gray-700` of `--color-gray-700: #334455;`.
fn theme_colours(text: &str) -> BTreeSet<String> {
    let named = text.split("--color-").skip(1).filter_map(|rest| {
        let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '-')?;
        let is_set = rest.get(end..)?.trim_start().starts_with(':');
        is_set.then(|| rest.get(..end).map(str::to_owned))?
    });
    named.collect()
}

/// `gray-700` of `colors: { gray: { 700: "#334455" } }`.
fn config_colours(path: &str, text: &str) -> BTreeSet<String> {
    let Some(tree) = parts::script(path).and_then(|grammar| parts::parse(text, &grammar)) else {
        return BTreeSet::new();
    };
    let key = |pair: tree_sitter::Node<'_>| {
        let key = pair.child_by_field_name("key")?;
        Some(parts::text(text, key).trim_matches(['"', '\'']).to_owned())
    };
    let leaves = parts::nodes(tree.root_node()).into_iter().filter(|node| {
        node.kind() == "pair"
            && node
                .child_by_field_name("value")
                .is_some_and(|value| value.kind() != "object")
    });
    leaves
        .filter_map(|leaf| {
            let mut names = Vec::new();
            let mut node = Some(leaf);
            while let Some(one) = node {
                if one.kind() == "pair" {
                    let name = key(one)?;
                    if name == "colors" {
                        names.reverse();
                        return Some(names.join("-"));
                    }
                    if name != "DEFAULT" {
                        names.push(name);
                    }
                }
                node = one.parent();
            }
            None
        })
        .collect()
}

/// The text with each defined colour name replaced by a word of the same length that no palette holds.
fn with_tokens(text: &str, colours: &BTreeSet<String>) -> String {
    let mut known = String::with_capacity(text.len());
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '-';
    for part in text.split_inclusive(|c| !is_word(c)) {
        let word = part.trim_end_matches(|c| !is_word(c));
        let name = word.match_indices('-').find_map(|(at, _)| {
            let name = word.get(at + 1..)?;
            colours.contains(name).then_some((at + 1, name.len()))
        });
        match name {
            Some((at, len)) => {
                known.push_str(word.get(..at).unwrap_or_default());
                known.extend(std::iter::repeat_n('x', len));
                known.push_str(part.get(word.len()..).unwrap_or_default());
            }
            None => known.push_str(part),
        }
    }
    known
}

fn is_part_of_value(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '#' | '.')
}

/// `aabbcc` of `#ABC`, and `24px` of `1.5rem`.
fn value(word: &str) -> Option<String> {
    let word = word.to_ascii_lowercase();
    if let Some(digits) = word.strip_prefix('#') {
        let is_colour =
            matches!(digits.len(), 3 | 4 | 6 | 8) && digits.chars().all(|c| c.is_ascii_hexdigit());
        let times = if digits.len() < 5 { 2 } else { 1 };
        let whole = digits.chars().flat_map(|c| std::iter::repeat_n(c, times));
        return is_colour.then(|| whole.collect());
    }
    let (number, times) = match word.strip_suffix("rem") {
        Some(number) => (number, 16.0),
        None => (word.strip_suffix("px")?, 1.0),
    };
    let length = number.parse::<f64>().ok()? * times;
    (length > 0.0).then(|| format!("{length}px"))
}

fn values(text: &str) -> Vec<String> {
    let words = text.split(|c| !is_part_of_value(c));
    words.filter_map(value).collect()
}

/// The text with a `0` in the place of each value that a token holds too.
fn without_copies(text: &str, known: &BTreeSet<String>) -> String {
    let mut plain = String::with_capacity(text.len());
    for part in text.split_inclusive(|c| !is_part_of_value(c)) {
        let word = part.trim_end_matches(|c| !is_part_of_value(c));
        match value(word) {
            Some(value) if known.contains(&value) => {
                plain.push('0');
                plain.push_str(part.get(word.len()..).unwrap_or_default());
            }
            _ => plain.push_str(part),
        }
    }
    plain
}

/// The text with a `0` in the place of each length. A drawn picture has a fixed size in pixels, so no token fits it.
fn without_lengths(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    for part in text.split_inclusive(|c| !is_part_of_value(c)) {
        let word = part.trim_end_matches(|c| !is_part_of_value(c));
        let is_length = word.trim_end_matches("px").parse::<f64>().is_ok();
        plain.push_str(if is_length { "0" } else { word });
        plain.push_str(part.get(word.len()..).unwrap_or_default());
    }
    plain
}

/// Each point or paragraph of a design that begins with `Loading` or `Waiting`, in one line.
fn waiting_points(design: &str) -> Vec<String> {
    let mut points: Vec<String> = Vec::new();
    let mut is_open = false;
    for line in design.lines() {
        let line = line.trim();
        let bare = line.trim_start_matches(['-', '*', '#', ' ']);
        if line.is_empty() || line.starts_with(['-', '*', '#']) {
            is_open = false;
        }
        if !is_open && WAITING_POINT.iter().any(|word| bare.starts_with(word)) {
            is_open = true;
            points.push(String::new());
        }
        if is_open && let Some(point) = points.last_mut() {
            point.push_str(bare);
            point.push(' ');
        }
    }
    points
}
