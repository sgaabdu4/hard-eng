//! A new project has its design system before its pages: the first page is drawn from real parts of the library.

use crate::design_imports::{Module, Target, Tree, folders_of};
use crate::design_library::{Library, under};
use crate::design_own::{Drawn, FLUTTER_FRAMES, dart_calls, more, tags_of};
use crate::design_pages::{self as pages, Reached, Template, Walker};
use crate::design_parts::{self as parts, Lang, ending};
use crate::design_real::{
    CONSTRUCTORS, FLUTTER_CONTROLS, bare_code, body_of, calls, draws_dart, draws_web, real_parts,
    shows,
};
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
/// So many files that draw are a grown project too, whatever their names say.
const GROWN: usize = 5;
const WEB_CONTROLS: [&str; 4] = ["button", "input", "select", "textarea"];
/// Packages of an app that shows pages.
const WEB_APPS: [&str; 11] = [
    "@sveltejs/kit",
    "astro",
    "next",
    "nuxt",
    "preact",
    "react",
    "react-dom",
    "react-native",
    "solid-js",
    "svelte",
    "vue",
];
/// Pages that a server writes from a template, or by hand.
const TEMPLATES: [&str; 13] = [
    "blade.php",
    "cshtml",
    "ejs",
    "erb",
    "haml",
    "hbs",
    "html",
    "j2",
    "jinja",
    "jsp",
    "liquid",
    "pug",
    "twig",
];
/// Folders of what is no page, although its name can say so.
const NO_PAGES: [&str; 6] = ["api", "email", "emails", "examples", "mail", "mails"];
/// Files that stand around a page.
const AROUND: [&str; 6] = [
    "+error",
    "+layout",
    "__root",
    "_app",
    "_document",
    "_layout",
];
/// Folders of small parts, whose names can end like the name of a page.
const ATOMIC: [&str; 8] = [
    "atom",
    "atoms",
    "molecule",
    "molecules",
    "organism",
    "organisms",
    "template",
    "templates",
];

type Read<'a> = &'a dyn Fn(&str) -> Option<String>;
type Real = [(Lang, String, String)];

/// A file of a kind that can draw a screen of the app.
fn can_draw(path: &str) -> bool {
    let ends = [
        "tsx", "jsx", "js", "vue", "svelte", "astro", "dart", "swift",
    ];
    ends.contains(&ending(path)) && !parts::is_aside(path)
}

fn is_in(path: &str, names: &[&str]) -> bool {
    let mut folders = path.rsplit('/').skip(1);
    folders.any(|folder| names.contains(&&*folder.to_lowercase()))
}

fn ends_like_a_page(path: &str) -> bool {
    let stem = parts::file_name_of(path);
    let is_longer = |end: &str| stem.strip_suffix(end).is_some_and(|rest| !rest.is_empty());
    ["Page", "Screen"].iter().any(|end| is_longer(end))
}

/// Whether a file stands in the library and is no page there. A folder such as `ui` can hold whole screens too.
fn is_shared(library: &[String], path: &str) -> bool {
    under(library, path) && (!ends_like_a_page(path) || is_in(path, &ATOMIC))
}

/// Whether the place or the name of a file says that it is a whole page.
fn is_named_page(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let is_route = name.starts_with("+page.") || name.starts_with("page.");
    let is_screen = |folder: &&&str| **folder != "features";
    let screens: Vec<&str> = SCREENS.iter().filter(is_screen).copied().collect();
    let stem = name.split(['.', '@']).next().unwrap_or(name);
    !is_in(path, &NO_PAGES)
        && !AROUND.contains(&stem)
        && !parts::file_name_of(path).ends_with("Layout")
        && (is_route
            || matches!(&*parts::file_name_of(path), "Page" | "Screen")
            || ends_like_a_page(path)
            || is_in(path, &screens))
}

/// The texts of the files with this name in the folders above a path, the nearest first.
fn above(files: &BTreeSet<String>, read: Read<'_>, path: &str, name: &str) -> Vec<String> {
    let folders = folders_of(path).into_iter();
    let all = folders.map(|folder| crate::graph::join(folder, name));
    all.filter(|file| files.contains(file))
        .filter_map(|file| read(&file))
        .collect()
}

/// Whether Expo makes a page of each file in the folder of the app.
fn is_expo_route(tree: &Tree<'_>, path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let is_route = is_in(path, &["app"]) && !name.starts_with(['_', '+']);
    is_route && ["tsx", "jsx"].contains(&ending(path)) && {
        let own = above(&tree.files, tree.read, path, "package.json");
        own.first()
            .is_some_and(|text| text.contains("\"expo-router\""))
    }
}

/// Whether an app with pages holds the file, and not a server or a tool.
fn is_in_app(files: &BTreeSet<String>, read: Read<'_>, path: &str) -> bool {
    let above = |name: &str| above(files, read, path, name);
    match ending(path) {
        "dart" => {
            let own = above("pubspec.yaml");
            own.first()
                .is_some_and(|text| text.contains("sdk: flutter"))
        }
        // A package of views alone is a library, and only an app has pages.
        "swift" => files.iter().any(|file| file.contains(".xcodeproj/")),
        _ => above("package.json").iter().any(|text| {
            let mut names = WEB_APPS.iter();
            names.any(|name| text.contains(&format!("\"{name}\"")))
        }),
    }
}

/// Whether a file draws something of the app itself.
fn draws(path: &str, text: &str) -> bool {
    match ending(path) {
        "dart" => {
            let is_built = || {
                draws_dart(text)
                    || is_named_page(path) && shows(body_of(&bare_code(text), "Widget build("))
            };
            text.contains("Widget build(") && !prints(text) && is_built()
        }
        "swift" => parts::read(path, text).is_some_and(|read| !read.parts.is_empty()),
        "js" if !text.contains("/>") && !text.contains("</") => false,
        _ => !holds_copies(text) && draws_web(&Module::read(path, text)),
    }
}

fn is_page(tree: &Tree<'_>, path: &str, text: &str) -> bool {
    let is_whole = || match ending(path) {
        "dart" => {
            ["Page extends ", "Screen extends "]
                .iter()
                .any(|mark| text.contains(mark))
                || !dart_calls(text, &FLUTTER_FRAMES, &[]).is_empty()
        }
        "swift" => !is_in(path, &["components", "designsystem"]),
        _ => {
            matches!(pages::page_of(tree, path), pages::Page::Yes(_))
                || parts::file_name_of(path) == "App"
                || is_expo_route(tree, path)
        }
    };
    let is_drawn = || match ending(path) {
        "dart" | "swift" => draws(path, text),
        // What it reaches through its imports says whether it shows something.
        _ => !holds_copies(text),
    };
    // The page of a route can stand in a second file, beside the one that loads its data.
    let is_lazy = || {
        let lazy = path
            .rsplit_once('.')
            .map(|(stem, end)| format!("{stem}.lazy.{end}"));
        lazy.is_some_and(|lazy| tree.files.contains(&lazy))
    };
    (is_named_page(path) || is_whole())
        && !is_lazy()
        && is_drawn()
        && is_in_app(&tree.files, tree.read, path)
}

/// What a page has from the library.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Takes {
    Part,
    /// It shows something, and no part.
    None,
    /// It cannot be followed.
    Unknown,
    /// It shows nothing, such as a page that only sends the reader on.
    Blank,
}

struct Pages<'t, 'a> {
    tree: &'t Tree<'a>,
    library: &'t [String],
    real: &'t Real,
    walker: Walker<'a>,
    /// The code of each Dart or Swift file outside the library, by the names that it declares.
    declared: BTreeMap<&'static str, BTreeMap<String, String>>,
}

impl<'t, 'a> Pages<'t, 'a> {
    fn new(tree: &'t Tree<'a>, library: &'t [String], real: &'t Real) -> Self {
        let web = real.iter().filter(|one| one.0 == Lang::Web);
        let web = web.map(|(_, name, file)| Template::part(name, file));
        let walked = Tree::new(tree.files.clone(), tree.read);
        Pages {
            tree,
            library,
            real,
            walker: Walker::new(walked, &web.collect::<Vec<_>>()),
            declared: BTreeMap::new(),
        }
    }

    fn names(&self, lang: Lang) -> Vec<&'t str> {
        let own = self.real.iter().filter(|one| one.0 == lang);
        own.map(|one| one.1.as_str()).collect()
    }

    /// Whether a screen draws one of the parts, itself or through what it is made of.
    fn takes(&mut self, path: &str, text: &str) -> Takes {
        match ending(path) {
            "dart" | "swift" if !draws(path, text) && !hands_on(path, text) => Takes::Blank,
            "dart" => self.by_name(Lang::Dart, "dart", "class ", text),
            "swift" => self.by_name(Lang::Swift, "swift", "struct ", text),
            _ => self.on_the_web(path, text),
        }
    }

    fn on_the_web(&mut self, path: &str, text: &str) -> Takes {
        let names = self.names(Lang::Web);
        // What no import can bring in must be drawn here, whatever else the page imports.
        if names.is_empty() && draws_web(&Module::read(path, text)) {
            return Takes::None;
        }
        // Nuxt finds the parts of a template by their name, with the folder before it.
        let is_named = |tag: &str| {
            let tag = parts::file_name_of(tag);
            names.iter().any(|name| tag.ends_with(name))
        };
        if ending(path) == "vue" && tags_of(path, text).iter().any(|(tag, _)| is_named(tag)) {
            return Takes::Part;
        }
        match self.walker.any_page(path) {
            Reached::Template => Takes::Part,
            Reached::Unjudged(_) => Takes::Unknown,
            Reached::Bare => Takes::None,
            // A page of empty shells is a page too.
            Reached::Nothing if !Module::read(path, text).rendered.is_empty() => Takes::None,
            Reached::Nothing => Takes::Blank,
        }
    }

    /// Whether a page draws a file that stands beside it or below it.
    fn has_piece(&self, page: &str, text: &str, piece: &str) -> bool {
        let folder = page.rsplit_once('/').map_or("", |(folder, _)| folder);
        let is_far = !folder.is_empty() && !under(&[folder.to_owned()], piece);
        // The start of an app, and a page that leads to others, draw whole pages and no pieces.
        let is_start = matches!(&*parts::file_name_of(page), "App" | "Main");
        let is_route = matches!(pages::page_of(self.tree, piece), pages::Page::Yes(_));
        let leads = [
            "NavigationLink",
            "navigationDestination",
            "TabView",
            ".sheet(",
        ];
        let is_led_to = parts::file_name_of(piece).ends_with("View")
            && leads.iter().any(|mark| text.contains(mark));
        if is_far || is_start || is_route || is_led_to || ends_like_a_page(piece) {
            return false;
        }
        let mark = match ending(page) {
            "dart" => "class ",
            "swift" => "struct ",
            _ => {
                let module = Module::read(page, text);
                let drawn = module.imports.iter();
                let mut drawn = drawn.filter(|import| module.rendered.contains(&import.local));
                return drawn.any(|import| {
                    let target = self.tree.target(page, &import.spec);
                    matches!(target, Target::Files(files) if files.iter().any(|file| file == piece))
                });
            }
        };
        let told = bare_code(&(self.tree.read)(piece).unwrap_or_default());
        let told: BTreeSet<String> = told.split(mark).skip(1).map(first_word).collect();
        calls(&bare_code(text))
            .iter()
            .any(|(name, _)| told.contains(*name))
    }

    fn by_name(&mut self, lang: Lang, end: &'static str, mark: &str, text: &str) -> Takes {
        let names = self.names(lang);
        if names.is_empty() {
            return Takes::None;
        }
        let (tree, library) = (self.tree, self.library);
        let declared = self.declared.entry(end).or_insert_with(|| {
            let own = tree
                .files
                .iter()
                .filter(|path| ending(path) == end && can_draw(path) && !is_shared(library, path));
            let codes = own.filter_map(|path| Some(bare_code(&(tree.read)(path)?)));
            codes
                .flat_map(|code| {
                    let told: Vec<String> = code.split(mark).skip(1).map(first_word).collect();
                    told.into_iter().map(move |name| (name, code.clone()))
                })
                .collect()
        });
        let mut seen = BTreeSet::new();
        let mut open = vec![bare_code(text)];
        while let Some(code) = open.pop() {
            for (name, _) in calls(&code) {
                if names.contains(&name) {
                    return Takes::Part;
                }
                if seen.insert(name.to_owned()) {
                    open.extend(declared.get(name).cloned());
                }
            }
        }
        Takes::None
    }
}

fn first_word(text: &str) -> String {
    let is_word = |sign: &char| sign.is_alphanumeric() || *sign == '_';
    text.chars().take_while(is_word).collect()
}

/// The files outside the library that draw, while the project has no more pages than a new app starts with.
fn start_of(tree: &Tree<'_>, library: &[String]) -> Option<Vec<(String, String)>> {
    let is_view = |path: &&String| {
        let is_start = path.rsplit('/').next() == Some("index.html");
        let mut ends = TEMPLATES.iter();
        ends.any(|end| {
            path.strip_suffix(end)
                .is_some_and(|rest| rest.ends_with('.'))
        }) && !is_start
            && !parts::is_aside(path)
            && !is_in(path, &NO_PAGES)
    };
    let mut pages = tree
        .files
        .iter()
        .filter(is_view)
        .take(START_PAGES + 1)
        .count();
    let mut found = Vec::new();
    for path in &tree.files {
        if pages > START_PAGES || found.len() >= GROWN {
            return None;
        }
        if !can_draw(path) || is_shared(library, path) {
            continue;
        }
        let Some(text) = (tree.read)(path) else {
            continue;
        };
        let is_page = is_page(tree, path, &text);
        if is_page || draws(path, &text) {
            pages += usize::from(is_page);
            found.push((path.clone(), text));
        }
    }
    (pages <= START_PAGES && found.len() < GROWN).then_some(found)
}

fn parts_of(library: &[String], tree: &Tree<'_>) -> Vec<(Lang, String, String)> {
    let inside = tree.files.iter().filter(|path| is_shared(library, path));
    let texts: Vec<_> = inside
        .map(|path| (path.clone(), (tree.read)(path)))
        .collect();
    shared_parts(&Library::read(library, &texts, tree.read), library)
}

fn shared_parts(read: &Library, library: &[String]) -> Vec<(Lang, String, String)> {
    let mut real = real_parts(read);
    real.retain(|(_, _, file)| !under(library, file) || is_shared(library, file));
    real
}

/// Whether a file starts the app: it draws nothing itself and hands the screen on.
fn hands_on(path: &str, text: &str) -> bool {
    match ending(path) {
        "dart" => text.contains("runApp("),
        "swift" => text.contains("@main"),
        "vue" | "svelte" | "astro" => false,
        _ => ["createRoot(", "hydrateRoot(", "createApp(", "ReactDOM"]
            .iter()
            .any(|mark| text.contains(mark)),
    }
}

/// Whether no page stands on the design system yet: at most the start page of the app, and it draws no part of the library.
fn is_before_pages(tree: &Tree<'_>, library: &[String]) -> bool {
    // A grown project ends here, before its library is read.
    let Some(mut found) = start_of(tree, library) else {
        return false;
    };
    // The screens of an app can stand in the folder of the library, and then its start draws from there.
    let texts = tree
        .files
        .iter()
        .filter(|path| can_draw(path) && !is_shared(library, path));
    let texts = texts.filter_map(|path| Some((path.clone(), (tree.read)(path)?)));
    found.extend(texts.filter(|(path, text)| hands_on(path, text)));
    let real = if found.is_empty() {
        Vec::new()
    } else {
        parts_of(library, tree)
    };
    if real.is_empty() {
        return true;
    }
    let mut pages = Pages::new(tree, library, &real);
    found
        .iter()
        .all(|(path, text)| matches!(pages.takes(path, text), Takes::None | Takes::Blank))
}

/// The files of a design system that no page draws from yet.
#[derive(Default)]
pub(crate) struct Waiting {
    /// All of them. What they import is no dead code.
    pub starts: BTreeSet<String>,
    /// Those that the change brings.
    pub new: BTreeSet<String>,
}

/// The files of a design system that no page draws from yet. They wait for their first page.
pub(crate) fn waiting(
    before: &Before<'_>,
    unused: &BTreeSet<String>,
) -> Result<Waiting, CheckError> {
    let root = before.root;
    let read = |path: &str| git::project_text(root, path);
    let files: BTreeSet<String> = git::tree_paths(root, ".")?.into_iter().collect();
    let library = library_now(root, &files)?;
    if !unused.iter().any(|path| is_shared(&library, path)) {
        return Ok(Waiting::default());
    }
    let tree = Tree::new(files, &read);
    let real = parts_of(&library, &tree);
    // One part that something uses shows that the library is in use, and then an unused part is dead.
    let waits = !real.is_empty()
        && real.iter().all(|(_, _, file)| unused.contains(file))
        && is_before_pages(&tree, &library);
    if !waits {
        return Ok(Waiting::default());
    }
    // The list of the parts, which hands them on.
    let is_index = |path: &&String| {
        let name = path.rsplit('/').next().unwrap_or(path);
        name.starts_with("index.")
            || ending(path) == "dart" && {
                let code = read(path).unwrap_or_default();
                bare_code(&code).trim().is_empty() && code.contains("export ")
            }
    };
    let lists = unused.iter().filter(|path| is_shared(&library, path));
    let lists = lists.filter(is_index).cloned();
    let starts: BTreeSet<String> = real.iter().map(|one| one.2.clone()).chain(lists).collect();
    // What the base has is an old finding, or it lost its last use now and waits for nothing.
    let new = starts.iter().filter(|path| before.read(path).is_none());
    Ok(Waiting {
        new: new.cloned().collect(),
        starts,
    })
}

fn library_now(root: &Path, files: &BTreeSet<String>) -> Result<Vec<String>, CheckError> {
    let named = Project::screens(root).map_err(|why| CheckError(why.to_string()))?;
    Ok(crate::design::library_of(&named.unwrap_or_default(), files))
}

/// Whether the name alone says that this file is a page of an app. A script can be the route of a server.
fn is_surely_a_page(path: &str) -> bool {
    can_draw(path) && ending(path) != "js" && is_named_page(path)
}

/// Whether an edit can bring a first page, by the name of a file that is not there yet.
pub(crate) fn may_open(edited: &[PathBuf]) -> bool {
    edited
        .iter()
        .any(|path| path.to_str().is_some_and(is_surely_a_page) && !path.exists())
}

/// Why an agent cannot write this page yet: the project has no page and no part of a design system.
pub(crate) fn refusal(root: &Path, edited: &[PathBuf]) -> Option<String> {
    let paths = edited.iter().filter(|path| !path.exists());
    let paths = paths.filter_map(|path| path.strip_prefix(root).ok()?.to_str());
    let new: BTreeSet<String> = paths.map(str::to_owned).collect();
    if !new.iter().any(|path| is_surely_a_page(path)) {
        return None;
    }
    let read = |path: &str| git::project_text(root, path);
    let files: BTreeSet<String> = git::tree_paths(root, ".").ok()?.into_iter().collect();
    let all: BTreeSet<String> = files.union(&new).cloned().collect();
    let library = library_now(root, &all).ok()?;
    if all
        .iter()
        .any(|path| can_draw(path) && is_shared(&library, path))
    {
        return None;
    }
    let page = new
        .iter()
        .find(|path| is_surely_a_page(path) && is_in_app(&all, &read, path))?;
    start_of(&Tree::new(files, &read), &library)?;
    Some(format!(
        "{page} would be the first page, and the project has no design system yet. {}",
        step(page)
    ))
}

/// The next step, with a folder for the parts beside the page.
fn step(page: &str) -> String {
    let place = match ending(page) {
        "dart" => "lib/ui/atoms",
        "swift" => "a folder named design-system",
        _ => "components/atoms",
    };
    format!(
        "Decide the parts that all pages share first, such as button, field, text and page frame. Write those that this page needs into {place}, then draw the page from them. If the shared parts stand in another folder, name it in `library` of `screens` in {FILE}"
    )
}

/// The words of a text, so that a new layout of the same code is no new text.
fn words(text: &str) -> BTreeSet<&str> {
    text.split(|sign: char| !sign.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect()
}

/// The code of a page without the sentences that it shows, which can stand in another language.
fn markup(path: &str, text: &str) -> String {
    if matches!(ending(path), "dart" | "swift") {
        return bare_code(text);
    }
    let mut parts = text.split('>');
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |code, part| {
        let shown = part.split_once('<');
        let is_sentence = |text: &str| !text.contains(['{', '}', '(', ')', '=', ';']);
        let left = shown.filter(|(text, _)| is_sentence(text));
        code + " " + left.map_or(part, |(_, rest)| rest)
    })
}

/// Whether most of a page is new or most of the old one is gone, as when the start page of a new app becomes its first real page.
/// What the page lost to one of the `others` is only split.
fn is_rewritten(path: &str, old: &str, new: &str, others: &[String]) -> bool {
    let (was, now) = (words(old), words(new));
    let split: BTreeSet<&str> = others.iter().flat_map(|text| words(text)).collect();
    let fresh = now.difference(&was).count();
    let gone = was
        .difference(&now)
        .filter(|word| !split.contains(*word))
        .count();
    let is_new = fresh * 2 > now.len() || gone * 2 > was.len() && fresh * 5 > now.len();
    is_new && {
        let (old, new) = (markup(path, old), markup(path, new));
        let (was, now) = (words(&old), words(&new));
        was.symmetric_difference(&now).count() * 5 > was.union(&now).count()
    }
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
    fn is_before_pages(&self, files: &BTreeSet<String>, library: &[String]) -> bool {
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
        own.extend(library.iter().cloned());
        is_before_pages(&Tree::new(all, &read), &own)
    }

    /// The pages that a change brings, and those that it writes anew.
    fn new_pages(&self, library: &[String], tree: &Tree<'_>) -> Vec<(String, String)> {
        let changed = self.changes.iter().filter(|change| {
            !change.deleted && can_draw(&change.path) && !is_shared(library, &change.path)
        });
        let texts =
            changed.filter_map(|change| Some((change.path.clone(), (tree.read)(&change.path)?)));
        let texts: Vec<(String, String)> = texts.collect();
        let added = texts.iter().filter(|(path, _)| self.read(path).is_none());
        let added: Vec<String> = added.map(|(_, text)| text.clone()).collect();
        let is_new = |path: &str, text: &str| {
            let old = self.read(path);
            old.is_none_or(|old| is_rewritten(path, &old, text, &added))
        };
        texts
            .into_iter()
            .filter(|(path, text)| is_page(tree, path, text) && is_new(path, text))
            .collect()
    }

    /// If the change brings the first page of a project whose app the other rules do not know.
    pub(crate) fn opens(&self) -> Result<bool, CheckError> {
        let is_new = |change: &Change| !change.deleted && can_draw(&change.path);
        if !self.changes.iter().any(is_new) || git::resolve(self.root, self.base).is_err() {
            return Ok(false);
        }
        let read = |path: &str| git::project_text(self.root, path);
        let files = git::tree_paths(self.root, ".")?.into_iter().collect();
        let library = library_now(self.root, &files)?;
        let tree = Tree::new(files, &read);
        Ok(!self.new_pages(&library, &tree).is_empty()
            && self.is_before_pages(&tree.files, &library))
    }
}

/// The findings of a change, and the pages whose imports cannot be followed.
pub(crate) fn judge(
    before: &Before<'_>,
    library: &[String],
    head: &Library,
    tree: &Tree<'_>,
) -> (Vec<Location>, Vec<String>) {
    let mut found = Vec::new();
    let mut unread = Vec::new();
    let mut new = before.new_pages(library, tree);
    let is_start = !new.is_empty() && before.is_before_pages(&tree.files, library);
    if is_start {
        // A page that only moves is no first one.
        let gone = before.changes.iter().filter(|change| change.deleted);
        let gone = gone.filter(|change| can_draw(&change.path));
        let gone: Vec<String> = gone
            .filter_map(|change| before.read(&change.path))
            .collect();
        new.retain(|(path, text)| gone.iter().all(|old| is_rewritten(path, old, text, &[])));
        let real = shared_parts(head, library);
        let mut pages = Pages::new(tree, library, &real);
        for (path, text) in &new {
            match pages.takes(path, text) {
                Takes::Part | Takes::Blank => {}
                Takes::Unknown => unread.push(path.clone()),
                Takes::None => found.push(path),
            }
        }
        // What a good page beside or above it draws is a piece of that page.
        let good: Vec<&(String, String)> = new
            .iter()
            .filter(|(path, text)| pages.takes(path, text) == Takes::Part)
            .collect();
        found.retain(|path| {
            !good
                .iter()
                .any(|(page, text)| pages.has_piece(page, text, path))
        });
        // With no part at all one step repairs all pages.
        if real.is_empty() {
            found.truncate(1);
        }
        let why = if !real.is_empty() {
            "this is a first page, and it draws no part of the library that shows something"
        } else if head
            .parts
            .values()
            .any(|part| is_shared(library, &part.file))
        {
            "this is the first page, and each part of the library is an empty shell that shows nothing"
        } else {
            "this is the first page, and the project has no design system yet"
        };
        let told = found.into_iter().enumerate().map(|(at, path)| Location {
            file: path.clone(),
            line: None,
            rule: Some(RULE.to_owned()),
            message: Some(if at == 0 {
                format!("{why}. {}", step(path))
            } else {
                why.to_owned()
            }),
        });
        let told: Vec<Location> = told.collect();
        // One step repairs both, so the page is named one time.
        if !told.is_empty() {
            return (told, unread);
        }
    }
    (controls(before, library, (head, tree), is_start), unread)
}

/// The buttons and fields that a file draws itself. The rules for React files name theirs already.
fn own_controls(path: &str, text: &str) -> Vec<Drawn> {
    match ending(path) {
        "dart" => dart_calls(text, &FLUTTER_CONTROLS, &CONSTRUCTORS),
        "vue" | "svelte" | "astro"
            if WEB_CONTROLS
                .iter()
                .any(|name| text.contains(&format!("<{name}"))) =>
        {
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

/// The plain names of a part that stands for a control. A part with a job of its own, such as `SearchField`, is none.
fn names_for(control: &str) -> &'static [&'static str] {
    let name = first_word(control.trim_start_matches('<'));
    let is_of = |kinds: &[&str]| {
        let mut kinds = kinds.iter();
        kinds.any(|kind| control.contains(&format!("type=\"{kind}\"")))
    };
    let is_text = !control.contains("type=")
        || is_of(&[
            "email", "number", "password", "search", "tel", "text", "url",
        ]);
    match name.as_str() {
        "button" | "CupertinoButton" | "ElevatedButton" | "FilledButton" | "MaterialButton"
        | "OutlinedButton" | "TextButton" => &["Button"],
        "IconButton" => &["IconButton"],
        "input" if is_text => &["Input", "TextInput", "TextField"],
        "input" if is_of(&["checkbox"]) => &["Checkbox"],
        "input" if is_of(&["radio"]) => &["Radio"],
        "CupertinoTextField" | "TextField" | "TextFormField" => {
            &["TextField", "Input", "TextInput"]
        }
        "textarea" => &["TextArea", "Textarea"],
        "select" => &["Select"],
        "Checkbox" => &["Checkbox"],
        "CupertinoSwitch" | "Switch" => &["Switch"],
        "Radio" => &["Radio"],
        "Slider" => &["Slider"],
        _ => &[],
    }
}

/// Words that a project puts before the plain name of a part.
const PLAIN: [&str; 5] = ["", "App", "Base", "Custom", "Ui"];

/// The controls that the first pages draw outside the library, and later each one whose part the library has, while no old screen draws its own.
fn controls(
    before: &Before<'_>,
    folders: &[String],
    (head, tree): (&Library, &Tree<'_>),
    is_start: bool,
) -> Vec<Location> {
    let mut found = Vec::new();
    let mut clean: BTreeMap<bool, bool> = BTreeMap::new();
    let changed = before.changes.iter().filter(|change| {
        !change.deleted && can_draw(&change.path) && !is_shared(folders, &change.path)
    });
    for path in changed.map(|change| &change.path) {
        let now = own_controls(path, &(tree.read)(path).unwrap_or_default());
        if now.is_empty() {
            continue;
        }
        let is_dart = ending(path) == "dart";
        let part_for = |control: &str| {
            let wanted = names_for(control).iter();
            let wanted: Vec<String> = wanted
                .flat_map(|name| PLAIN.map(|word| format!("{word}{name}")))
                .collect();
            let mut parts = head.parts.iter().filter(|((lang, _), part)| {
                (*lang == Lang::Dart) == is_dart && is_shared(folders, &part.file)
            });
            parts.find(|((_, name), _)| wanted.contains(name))
        };
        let old = before.read(path);
        let old = old.map_or_else(Vec::new, |text| own_controls(path, &text));
        let new = more(now, &old).into_iter();
        let new: Vec<_> = new
            .map(|one| (part_for(&one.words), one))
            .filter(|(part, _)| is_start || part.is_some())
            .collect();
        if new.is_empty() {
            continue;
        }
        let is_clean = *clean.entry(is_dart).or_insert_with(|| {
            let mut same = tree.files.iter().filter(|other| {
                (ending(other) == "dart") == is_dart
                    && can_draw(other)
                    && !is_shared(folders, other)
            });
            let has_own = |other: &String| {
                let old = before.read(other);
                old.is_some_and(|text| !own_controls(other, &text).is_empty())
            };
            is_start || !same.any(has_own)
        });
        if !is_clean {
            continue;
        }
        found.extend(new.into_iter().map(|(part, one)| {
            let next = part.map_or_else(
                || "Add the kind that this page needs to the library, and use it".to_owned(),
                |((_, name), part)| format!("Use {name} ({})", part.file),
            );
            Location {
                file: path.clone(),
                line: Some(one.line),
                rule: Some(RULE.to_owned()),
                message: Some(format!(
                    "a button or field drawn outside the design library. {next}"
                )),
            }
        }));
    }
    found
}
