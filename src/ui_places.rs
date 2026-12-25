//! Which files draw a screen, which of them hold the shared parts, and what the rules for them ask of other files.

use crate::design_library::under;
use crate::design_parts::{self as parts, ending};
use crate::git;
use crate::project::{Project, Screens};
use crate::report::Location;
use crate::rules::{Context, Engine};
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
const SCREENS: [&str; 7] = [
    "screens", "screen", "pages", "page", "routes", "views", "features",
];
const COLOURS: &str = "ui-typed-values";
const LOADING: &str = "ui-loading-states";
const SKELETON: [&str; 3] = ["keleton", "himmer", "animate-pulse"];
/// How many parts deep a loading view is followed.
const DEPTH: u8 = 2;
/// How far below its condition a loading view can start.
const REACH: usize = 3;

/// The screen folders of a project, without the files that only a finding needs.
#[derive(Default)]
pub(crate) struct Places(Screens);

impl Places {
    pub(crate) fn of(root: &Path) -> Result<Places, CheckError> {
        let named = Project::screens(root).map_err(|why| CheckError(why.to_string()))?;
        Ok(Places(named.unwrap_or_default()))
    }

    fn is_library(&self, path: &str) -> bool {
        if !self.0.library.is_empty() {
            return under(&self.0.library, path);
        }
        let folders: Vec<&str> = path.rsplit('/').skip(1).collect();
        for (at, folder) in folders.iter().enumerate() {
            if SCREENS.contains(folder) {
                return false;
            }
            let above = folders.get(at + 1);
            let is_shared =
                PARTS.contains(folder) && above.is_some_and(|above| SHARED.contains(above));
            if is_shared || LIBRARY.contains(folder) {
                return true;
            }
        }
        false
    }

    pub(crate) fn context(&self, path: &str, text: &str) -> Context {
        let library = self.is_library(path);
        Context {
            ui: draws(path, text) || under(&self.0.pages, path) || under(&self.0.library, path),
            library,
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

/// What other files of the project say about a finding, read when the first finding asks for it.
pub(crate) struct Beyond {
    root: PathBuf,
    colours: OnceCell<BTreeSet<String>>,
    declared: RefCell<BTreeMap<String, Vec<String>>>,
}

impl Beyond {
    pub(crate) fn new(root: &Path) -> Beyond {
        Beyond {
            root: root.to_path_buf(),
            colours: OnceCell::new(),
            declared: RefCell::default(),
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
        let typed = if is_script && has(COLOURS) {
            let known = with_tokens(text, self.colours()?);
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
        let mut kept = Vec::new();
        for place in found {
            let line = place.line.unwrap_or(1);
            let is_free = match place.rule.as_deref() {
                Some(COLOURS) => typed.as_ref().is_some_and(|lines| !lines.contains(&line)),
                Some(LOADING) if is_script => self.shows_shapes(text, line)?,
                _ => false,
            };
            if !is_free {
                kept.push(place);
            }
        }
        Ok(kept)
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
        for file in git::files_now_holding(&self.root, "--color-", &styles)? {
            names.extend(theme_colours(&self.read(&file)));
        }
        let settings = ["tailwind.config.*", "*/tailwind.config.*"];
        for file in git::files_now_holding(&self.root, "colors", &settings)? {
            names.extend(config_colours(&file, &self.read(&file)));
        }
        Ok(self.colours.get_or_init(|| names))
    }

    /// Whether the view of a loading branch draws a skeleton in a part of this file or of another one,
    /// or its condition also holds when nothing loads.
    fn shows_shapes(&self, text: &str, line: u32) -> Result<bool, CheckError> {
        let at = usize::try_from(line).unwrap_or(1).saturating_sub(1);
        let lines: Vec<&str> = text.lines().skip(at).take(REACH).collect();
        if lines
            .first()
            .is_some_and(|first| is_mixed(first) || is_loaded(first))
        {
            return Ok(true);
        }
        let branch = lines.join("\n");
        if draws_nothing(&branch) {
            let body = declaration_at(text, at).unwrap_or(text);
            return Ok(!["</", "/>"].iter().any(|tag| body.contains(tag)));
        }
        let Some((_, name)) = first_part(&branch) else {
            return Ok(false);
        };
        // The rule itself knows a skeleton by the name of its part, so such a finding has another cause.
        Ok(!has_shapes(name) && self.draws_shapes(text, name, DEPTH)?)
    }

    fn draws_shapes(&self, text: &str, name: &str, depth: u8) -> Result<bool, CheckError> {
        if has_shapes(name) {
            return Ok(true);
        }
        let mut texts = vec![text.to_owned()];
        if body_of(text, name).is_none() {
            texts = self.declaring(name)?;
        }
        for text in &texts {
            let Some(body) = body_of(text, name) else {
                continue;
            };
            if has_shapes(body) {
                return Ok(true);
            }
            if depth > 1 {
                let mut rest = body;
                while let Some((before, inner)) = first_part(rest) {
                    if self.draws_shapes(text, inner, depth - 1)? {
                        return Ok(true);
                    }
                    rest = rest.get(before.len() + 1..).unwrap_or_default();
                }
            }
        }
        Ok(false)
    }

    /// The text of each script that declares a part of this name.
    fn declaring(&self, name: &str) -> Result<Vec<String>, CheckError> {
        if let Some(known) = self.declared.borrow().get(name) {
            return Ok(known.clone());
        }
        let files = git::files_now_holding(&self.root, name, &["*.tsx", "*.jsx", "*.js"])?;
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

fn has_shapes(text: &str) -> bool {
    SKELETON.iter().any(|word| text.contains(word))
}

fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '$')
}

/// An `||` with a side that is neither a loading test nor a test for no data.
fn is_mixed(line: &str) -> bool {
    let condition = line.split(" ? ").next().unwrap_or(line);
    let sides: Vec<&str> = condition.split("||").collect();
    let is_waiting = |side: &&str| {
        ["oading", "ending", "null", "undefined"]
            .iter()
            .any(|word| side.contains(word))
            || side.contains('!')
    };
    sides.len() > 1 && !sides.iter().all(is_waiting)
}

/// The first part that JSX text draws, with the text before its tag.
fn first_part(text: &str) -> Option<(&str, &str)> {
    text.match_indices('<').find_map(|(at, _)| {
        let rest = text.get(at + 1..)?;
        let name = rest.split(|c| !is_name(c)).next()?;
        let is_part = name.starts_with(|c: char| c.is_ascii_uppercase());
        (is_part && !matches!(name, "Suspense" | "React" | "Fragment"))
            .then(|| Some((text.get(..at)?, name)))?
    })
}

/// `if (!isLoading)` starts the branch that shows what has arrived.
fn is_loaded(line: &str) -> bool {
    line.trim_start()
        .strip_prefix("if (!")
        .and_then(|rest| rest.split_once(')'))
        .is_some_and(|(name, _)| name.chars().all(|c| is_name(c) || c == '.'))
}

/// The branch gives `null` or the like back in the place of a view.
fn draws_nothing(branch: &str) -> bool {
    let starts = ["return", " ? ", "fallback={"];
    let views = starts
        .iter()
        .filter_map(|start| Some((branch.find(start)?, start.len())));
    let view = views.min().and_then(|(at, len)| branch.get(at + len..));
    view.is_some_and(|view| {
        let view = view.trim_start_matches(|c: char| c.is_whitespace() || c == '(');
        ["null", "false", "undefined"]
            .iter()
            .any(|word| view.starts_with(word))
    })
}

/// Each declaration at the start of a line, with its first line and its text up to the next one.
fn declarations(text: &str) -> Vec<(String, usize, &str)> {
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
    for (number, line) in text.split_inclusive('\n').enumerate() {
        if !line.starts_with([' ', '\t'])
            && let Some(name) = declares(line)
        {
            starts.push((name, number, at));
        }
        at += line.len();
    }
    let ends: Vec<usize> = starts.iter().skip(1).map(|one| one.2).chain([at]).collect();
    starts
        .into_iter()
        .zip(ends)
        .filter_map(|((name, number, from), end)| Some((name, number, text.get(from..end)?)))
        .collect()
}

fn declaration_at(text: &str, line: usize) -> Option<&str> {
    let mut all = declarations(text).into_iter().rev();
    all.find(|one| one.1 <= line).map(|one| one.2)
}

fn body_of<'t>(text: &'t str, name: &str) -> Option<&'t str> {
    let mut all = declarations(text).into_iter();
    all.find(|one| one.0 == name).map(|one| one.2)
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
