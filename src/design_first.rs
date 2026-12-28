//! A new project has its design system before its pages: the first page is drawn from real parts of the library.

use crate::design_carriers::carriers;
use crate::design_imports::{Module, Tree};
use crate::design_library::{Library, under};
use crate::design_own::{Drawn, FLUTTER_DIALOGS, FLUTTER_FRAMES, dart_calls, more, tags_of};
use crate::design_pages::{self as pages, Reached, Template, Walker};
use crate::design_parts::{self as parts, Lang, ending};
use crate::design_proof::code_of;
use crate::git::{self, Change};
use crate::project::Project;
use crate::report::Location;
use crate::ui_places::{SCREENS, holds_copies, prints};
use crate::work::CheckError;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const RULE: &str = "design-first";
const FILE: &str = "hard-eng.json";
/// The page that a new app starts with is no sign of a grown project.
const START_PAGES: usize = 1;
const FLUTTER_CONTROLS: [&str; 20] = [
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
const CONSTRUCTORS: [&str; 7] = [
    "adaptive", "extended", "filled", "icon", "large", "outlined", "tonal",
];
const FLUTTER_TEXT: [&str; 2] = ["RichText", "Text"];
const WEB_CONTROLS: [&str; 4] = ["button", "input", "select", "textarea"];
/// Calls that show nothing, so a part made of them alone is an empty shell.
const SHELLS: [&str; 6] = [
    "EmptyView",
    "Key",
    "Placeholder",
    "SizedBox",
    "Spacer",
    "ValueKey",
];

type Read<'a> = &'a dyn Fn(&str) -> Option<String>;

/// A file of a kind that can draw a screen of the app.
fn can_draw(path: &str) -> bool {
    let ends = [
        "tsx", "jsx", "js", "vue", "svelte", "astro", "dart", "swift",
    ];
    ends.contains(&ending(path)) && !parts::is_aside(path)
}

/// Whether the place or the name of a file says that it is a whole page.
fn is_named_page(path: &str) -> bool {
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    if name.starts_with("+page.") || name.starts_with("page.") {
        return true;
    }
    let stem = parts::file_name_of(path);
    ["Page", "Screen"].iter().any(|end| stem.ends_with(end))
        || folders
            .split('/')
            .any(|folder| folder != "features" && SCREENS.contains(&&*folder.to_lowercase()))
}

/// Whether a file draws something of the app itself.
fn draws(path: &str, text: &str) -> bool {
    match ending(path) {
        "dart" => {
            let shows = || {
                draws_dart(text)
                    || is_named_page(path) && has_capital_call(&body_of(text, "Widget build("))
            };
            text.contains("Widget build(") && !prints(text) && shows()
        }
        "swift" => parts::read(path, text).is_some_and(|read| !read.parts.is_empty()),
        "js" if !text.contains("/>") && !text.contains("</") => false,
        _ if holds_copies(text) => false,
        _ => {
            let module = Module::read(path, text);
            module.draws || is_named_page(path) && !module.rendered.is_empty()
        }
    }
}

fn draws_dart(text: &str) -> bool {
    [
        &FLUTTER_FRAMES[..],
        &FLUTTER_DIALOGS,
        &FLUTTER_CONTROLS,
        &FLUTTER_TEXT,
    ]
    .iter()
    .any(|names| !dart_calls(text, names, &CONSTRUCTORS).is_empty())
}

fn is_page(tree: &Tree<'_>, path: &str, text: &str) -> bool {
    let is_whole = || match ending(path) {
        "dart" => !dart_calls(text, &FLUTTER_FRAMES, &[]).is_empty(),
        // A package of views alone is a library, and only an app has pages.
        "swift" => tree.files.iter().any(|file| file.contains(".xcodeproj/")),
        _ => {
            matches!(pages::page_of(tree, path), pages::Page::Yes(_))
                || parts::file_name_of(path) == "App"
        }
    };
    (is_named_page(path) || is_whole()) && draws(path, text)
}

/// Whether a code text makes a widget or a view that shows something.
fn has_capital_call(code: &str) -> bool {
    makes(code, &|word| !SHELLS.contains(&word))
}

/// Whether a code text calls such a name, also through a named constructor.
fn makes(code: &str, is_wanted: &dyn Fn(&str) -> bool) -> bool {
    let is_word = |sign: char| sign.is_alphanumeric() || sign == '_';
    code.match_indices(['(', '{', '.']).any(|(at, _)| {
        let before = code.get(..at).unwrap_or_default().trim_end();
        let word = before.rsplit(|sign| !is_word(sign)).next();
        let word = word.unwrap_or_default();
        let ahead = before.strip_suffix(word).unwrap_or_default().trim_end();
        let is_told = ["class", "struct", "extends"]
            .iter()
            .any(|mark| ahead.ends_with(mark));
        word.starts_with(|sign: char| sign.is_uppercase()) && is_wanted(word) && !is_told
    })
}

/// Whether a part of the library shows something itself or hands on the part of a package. An empty shell does not.
fn is_real(lang: Lang, name: &str, file: &str, text: &str) -> bool {
    match lang {
        Lang::Dart => draws_dart(text) || has_capital_call(&body_of(text, "Widget build(")),
        Lang::Swift => has_capital_call(&body_of(text, "var body")),
        Lang::Web => {
            let module = Module::read(file, text);
            let is_handed = module
                .handed
                .iter()
                .any(|(shown, _, spec)| shown == name && !spec.starts_with('.'));
            let is_drawn = module.draws || !module.rendered.is_empty() || text.contains("styled");
            is_handed || is_drawn && !carriers(file, text).contains(name)
        }
    }
}

fn body_of(text: &str, start: &str) -> String {
    let code = code_of(text);
    let body = code.split_once(start).map(|(_, body)| body.to_owned());
    body.unwrap_or_default()
}

/// The parts of the library that are no empty shell.
fn real_parts(library: &Library) -> Vec<(Lang, String, String)> {
    let all = library.parts.iter().filter(|((lang, name), entry)| {
        is_real(*lang, name, &entry.file, library.text_of(&entry.file))
    });
    all.map(|((lang, name), entry)| (*lang, name.clone(), entry.file.clone()))
        .collect()
}

/// Whether a screen draws one of the parts, itself or through the files that it imports. `None`: it cannot be followed.
fn takes(
    walker: &mut Walker<'_>,
    real: &[(Lang, String, String)],
    path: &str,
    text: &str,
) -> Option<bool> {
    let named = |lang: Lang| {
        let own = real.iter().filter(move |one| one.0 == lang);
        let names: Vec<&str> = own.map(|one| one.1.as_str()).collect();
        makes(&code_of(text), &|word| names.contains(&word))
    };
    match ending(path) {
        "dart" => Some(named(Lang::Dart)),
        "swift" => Some(named(Lang::Swift)),
        _ => match walker.any_page(path) {
            Reached::Template => Some(true),
            Reached::Unjudged(_) => None,
            Reached::Bare | Reached::Nothing => Some(false),
        },
    }
}

/// The files outside the library that draw, up to one more than a new app starts with.
fn screens<'f>(
    files: impl Iterator<Item = &'f String>,
    library: &[String],
    read: Read<'_>,
) -> Vec<String> {
    files
        .filter(|path| can_draw(path) && !under(library, path))
        .filter(|path| read(path).is_some_and(|text| draws(path, &text)))
        .take(START_PAGES + 1)
        .cloned()
        .collect()
}

/// Whether no page stands on the design system yet: at most the start page of the app, and it draws no part of the library.
fn is_before_pages(tree: &Tree<'_>, folders: &[String], library: &Library, read: Read<'_>) -> bool {
    let found = screens(tree.files.iter(), folders, read);
    if found.len() > START_PAGES {
        return false;
    }
    let real = real_parts(library);
    if real.is_empty() || found.is_empty() {
        return true;
    }
    let mut walker = walker_of(tree, &real);
    found.iter().all(|path| {
        let text = read(path).unwrap_or_default();
        takes(&mut walker, &real, path, &text) == Some(false)
    })
}

fn walker_of<'a>(tree: &Tree<'a>, real: &[(Lang, String, String)]) -> Walker<'a> {
    let web = real.iter().filter(|one| one.0 == Lang::Web);
    let web = web.map(|(_, name, file)| Template::part(name, file));
    Walker::new(
        Tree::new(tree.files.clone(), tree.read),
        &web.collect::<Vec<_>>(),
    )
}

fn library_now(folders: &[String], files: &BTreeSet<String>, read: Read<'_>) -> Library {
    let inside = files.iter().filter(|path| under(folders, path));
    let texts: Vec<_> = inside.map(|path| (path.clone(), read(path))).collect();
    Library::read(folders, &texts, read)
}

/// The library while no page draws from it yet. Its parts then wait for their first page.
#[derive(Default)]
pub(crate) struct Waiting {
    folders: Vec<String>,
    /// The source files of the library.
    pub files: BTreeSet<String>,
}

impl Waiting {
    pub(crate) fn of(root: &Path) -> Result<Waiting, CheckError> {
        let read = |path: &str| git::project_text(root, path);
        let tree = Tree::new(git::tree_paths(root, ".")?.into_iter().collect(), &read);
        let folders = folders_now(root, &tree.files)?;
        let library = library_now(&folders, &tree.files, &read);
        // A folder with such a name and no part in it is no design system.
        let waits =
            !real_parts(&library).is_empty() && is_before_pages(&tree, &folders, &library, &read);
        if !waits {
            return Ok(Waiting::default());
        }
        let inside = tree.files.iter().filter(|path| under(&folders, path));
        let files = inside
            .filter(|path| !parts::is_aside(path))
            .cloned()
            .collect();
        Ok(Waiting { folders, files })
    }

    pub(crate) fn holds(&self, path: &str) -> bool {
        under(&self.folders, path)
    }
}

fn folders_now(root: &Path, files: &BTreeSet<String>) -> Result<Vec<String>, CheckError> {
    let named = Project::screens(root).map_err(|why| CheckError(why.to_string()))?;
    Ok(crate::design::library_of(&named.unwrap_or_default(), files))
}

/// Whether an edit can bring a first page, by the name of a file that is not there yet.
pub(crate) fn may_open(edited: &[PathBuf]) -> bool {
    edited.iter().any(|path| {
        let named = path.to_str();
        named.is_some_and(|name| can_draw(name) && is_named_page(name)) && !path.exists()
    })
}

/// Why an agent cannot write this page yet: the project has no page and no part of a design system.
pub(crate) fn refusal(root: &Path, edited: &[PathBuf]) -> Option<String> {
    let paths = edited.iter().filter(|path| !path.exists());
    let paths = paths.filter_map(|path| path.strip_prefix(root).ok()?.to_str());
    let new: BTreeSet<String> = paths.map(str::to_owned).collect();
    if !new.iter().any(|path| can_draw(path) && is_named_page(path)) {
        return None;
    }
    let read = |path: &str| git::project_text(root, path);
    let files: BTreeSet<String> = git::tree_paths(root, ".").ok()?.into_iter().collect();
    let all: BTreeSet<String> = files.union(&new).cloned().collect();
    let folders = folders_now(root, &all).ok()?;
    if all
        .iter()
        .any(|path| under(&folders, path) && can_draw(path))
    {
        return None;
    }
    let page = new
        .iter()
        .find(|path| can_draw(path) && is_named_page(path) && !under(&folders, path))?;
    let is_grown = screens(files.iter(), &folders, &read).len() > START_PAGES;
    (!is_grown).then(|| {
        format!(
            "{page} would be the first page, and the project has no design system yet. {}",
            step(page)
        )
    })
}

/// The next step, with a folder for the parts beside the page.
fn step(page: &str) -> String {
    let place = match ending(page) {
        "dart" => "lib/ui/atoms",
        "swift" => "a folder such as DesignSystem",
        _ => "components/atoms",
    };
    format!(
        "Decide the parts that all pages share first, such as button, field, text and page frame: write them into {place}, then draw the page from them. Another folder goes into `library` of `screens` in {FILE}"
    )
}

/// The project at the base, as far as the first pages of a change need it.
pub(crate) struct Before<'a> {
    pub root: &'a Path,
    pub base: &'a str,
    pub changes: &'a [Change],
}

impl Before<'_> {
    fn read(&self, path: &str) -> Option<String> {
        if self.changes.iter().any(|change| change.path == path) {
            let bytes = git::file_at(self.root, self.base, path).ok().flatten()?;
            return String::from_utf8(bytes).ok();
        }
        git::project_text(self.root, path)
    }

    /// Whether the base has no page on a design system.
    fn is_before_pages(&self, files: &BTreeSet<String>, folders: &[String]) -> bool {
        let read = |path: &str| self.read(path);
        let mut all = files.clone();
        all.extend(self.changes.iter().map(|change| change.path.clone()));
        let named = self
            .read(FILE)
            .and_then(|text| Project::partial(&text).ok());
        let named = named
            .and_then(|project| project.screens)
            .unwrap_or_default();
        let mut own = crate::design::library_of(&named, &all);
        own.extend(folders.iter().cloned());
        let tree = Tree::new(all, &read);
        let library = library_now(&own, &tree.files, &read);
        is_before_pages(&tree, &own, &library, &read)
    }

    /// If the change brings the first page of a project whose app the other rules do not know.
    pub(crate) fn opens(&self) -> Result<bool, CheckError> {
        let is_new = |change: &&Change| !change.deleted && can_draw(&change.path);
        let new: Vec<&Change> = self.changes.iter().filter(is_new).collect();
        if new.is_empty() || git::resolve(self.root, self.base).is_err() {
            return Ok(false);
        }
        let read = |path: &str| git::project_text(self.root, path);
        let files = git::tree_paths(self.root, ".")?.into_iter().collect();
        let folders = folders_now(self.root, &files)?;
        let tree = Tree::new(files, &read);
        let is_first = |change: &&Change| {
            !under(&folders, &change.path)
                && read(&change.path).is_some_and(|text| is_page(&tree, &change.path, &text))
        };
        Ok(new.iter().any(is_first) && self.is_before_pages(&tree.files, &folders))
    }
}

/// The findings of a change, and the pages whose imports cannot be followed.
pub(crate) fn judge(
    before: &Before<'_>,
    folders: &[String],
    head: &Library,
    tree: &Tree<'_>,
) -> Result<(Vec<Location>, Vec<String>), CheckError> {
    let changed = before.changes.iter().filter(|change| {
        !change.deleted && can_draw(&change.path) && !under(folders, &change.path)
    });
    let texts: Vec<(&str, String)> = changed
        .filter_map(|change| Some((change.path.as_str(), (tree.read)(&change.path)?)))
        .collect();
    let mut found = Vec::new();
    let mut unread = Vec::new();
    let is_new = |path: &str| {
        let old = before.read(path);
        old.is_none_or(|text| !draws(path, &text))
    };
    let new: Vec<&(&str, String)> = texts
        .iter()
        .filter(|(path, text)| is_page(tree, path, text) && is_new(path))
        .collect();
    // A page that only moves is no first one.
    let gone = before.changes.iter().filter(|change| {
        let old = || before.read(&change.path);
        change.deleted
            && can_draw(&change.path)
            && old().is_some_and(|text| draws(&change.path, &text))
    });
    let is_start = new.len() > gone.count() && before.is_before_pages(&tree.files, folders);
    if is_start && let Some((first, _)) = new.first() {
        let real = real_parts(head);
        let mut walker = walker_of(tree, &real);
        let all = new.iter().map(|(path, text)| {
            let is_taken = takes(&mut walker, &real, path, text);
            if is_taken.is_none() {
                unread.push((*path).to_owned());
            }
            is_taken
        });
        // Each page is asked, so that each one that cannot be followed is named.
        let all: Vec<Option<bool>> = all.collect();
        if all.iter().all(|one| *one == Some(false)) {
            let why = if head.parts.is_empty() {
                "this is the first page, and the project has no design system yet"
            } else if real.is_empty() {
                "this is the first page, and each part of the library is an empty shell that shows nothing"
            } else {
                "this is the first page, and no new page draws a part of the library that shows something"
            };
            found.push(Location {
                file: (*first).to_owned(),
                line: None,
                rule: Some(RULE.to_owned()),
                message: Some(format!("{why}. {}", step(first))),
            });
        }
    }
    // One step repairs both, so the page is named one time.
    if found.is_empty() && (is_start || !head.parts.is_empty()) {
        found.extend(controls(before, folders, tree, &texts, is_start)?);
    }
    Ok((found, unread))
}

/// The buttons and fields that a file draws itself. The rules for React files name theirs already.
fn own_controls(path: &str, text: &str) -> Vec<Drawn> {
    match ending(path) {
        "dart" => dart_calls(text, &FLUTTER_CONTROLS, &CONSTRUCTORS),
        "vue" | "svelte" | "astro" => {
            let all = tags_of(path, text).into_iter();
            all.filter(|(name, one)| {
                let is_hidden = one.words.contains("hidden") && name == "input";
                WEB_CONTROLS.contains(&name.as_str()) && !is_hidden
            })
            .map(|(_, one)| one)
            .collect()
        }
        _ => Vec::new(),
    }
}

/// The controls that a change draws outside the library, while no old screen of this language does so.
fn controls(
    before: &Before<'_>,
    folders: &[String],
    tree: &Tree<'_>,
    texts: &[(&str, String)],
    is_start: bool,
) -> Result<Vec<Location>, CheckError> {
    let mut found = Vec::new();
    let mut clean: BTreeMap<bool, bool> = BTreeMap::new();
    let has_part = |is_dart: bool| {
        let mut inside = tree.files.iter().filter(|path| under(folders, path));
        inside.any(|path| can_draw(path) && (ending(path) == "dart") == is_dart)
    };
    for (path, text) in texts {
        let now = own_controls(path, text);
        if now.is_empty() {
            continue;
        }
        let is_dart = ending(path) == "dart";
        let is_clean = *clean.entry(is_dart).or_insert_with(|| {
            let same = tree.files.iter().filter(|other| {
                (ending(other) == "dart") == is_dart && can_draw(other) && !under(folders, other)
            });
            let has_own = |other: &String| {
                let old = before.read(other);
                old.is_some_and(|text| !own_controls(other, &text).is_empty())
            };
            is_start || has_part(is_dart) && !same.into_iter().any(has_own)
        });
        if !is_clean {
            continue;
        }
        let old = before.read(path);
        let old = old.map_or_else(Vec::new, |text| own_controls(path, &text));
        found.extend(more(now, &old).into_iter().map(|one| Location {
            file: (*path).to_owned(),
            line: Some(one.line),
            rule: Some(RULE.to_owned()),
            message: Some("a button or field outside the design library, and no other screen draws its own. Use the part of the library, or add the kind that this page needs there".to_owned()),
        }));
    }
    Ok(found)
}
