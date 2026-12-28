//! A page of a Next, SvelteKit or Astro app uses a template of the library, itself or through its layout.

use crate::covered::walked;
use crate::design_carriers::{carriers, draws_a_frame};
use crate::design_imports::{ALL, Module, Target, Tree, folders_of};
use crate::design_parts::{self as parts, ending};
use crate::verify::is_test_file;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

const PAGE_ENDINGS: [&str; 4] = ["tsx", "jsx", "ts", "js"];
const MARKDOWN: [&str; 2] = ["md", "mdx"];
const FILE_PARTS: [&str; 3] = ["svelte", "vue", "astro"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum App {
    Next,
    Svelte,
    Astro,
}

const APPS: [(App, &str, &str); 3] = [
    (App::Next, "next", "next.config."),
    (App::Svelte, "@sveltejs/kit", "svelte.config."),
    (App::Astro, "astro", "astro.config."),
];

/// If a file with this name starts an app whose pages are judged.
pub(crate) fn starts_app(name: &str) -> bool {
    APPS.iter().any(|(_, _, config)| name.starts_with(config))
}

/// If the text of a `package.json` names one of these apps, or another one with screens.
pub(crate) fn names_app(text: &str) -> bool {
    let quoted = |name: &str| text.contains(&format!("\"{name}\""));
    quoted("react-dom") || quoted("vue") || APPS.iter().any(|(_, needs, _)| quoted(needs))
}

/// If a file can be the start page of an app.
pub(crate) fn is_start(path: &str) -> bool {
    path.rsplit('/').next() == Some("index.html") && !crate::design_parts::is_aside(path)
}

/// A page that loads the script of an app and shows no word and no picture before that runs.
pub(crate) fn is_blank(text: &str) -> bool {
    let low = text.to_ascii_lowercase();
    let Some((_, body)) = low.split_once("<body") else {
        return false;
    };
    let loads = body.contains("<script") && low.contains("type=\"module\"");
    let shown = ["<img", "<svg", "<canvas", "<picture", "<video", "<iframe"];
    let mut rest = body.split_once('>').map_or("", |(_, rest)| rest);
    let mut words = String::new();
    // What stands in these is no part of the first picture.
    let quiet = [
        ("<!--", "-->"),
        ("<script", "</script>"),
        ("<style", "</style>"),
        ("<noscript", "</noscript>"),
        ("<template", "</template>"),
        ("<", ">"),
    ];
    while let Some(at) = rest.find('<') {
        words.push_str(rest.get(..at).unwrap_or_default());
        rest = rest.get(at..).unwrap_or_default();
        if shown.iter().any(|tag| rest.starts_with(tag)) {
            return false;
        }
        let end = quiet.iter().find(|(start, _)| rest.starts_with(start));
        let end = end.and_then(|(_, end)| rest.split_once(end));
        rest = end.map_or("", |(_, rest)| rest);
    }
    words.push_str(rest);
    loads && words.trim().is_empty()
}

/// If the app of a start page has a step of its build that writes the pages.
pub(crate) fn is_drawn_by_the_build(tree: &Tree<'_>, path: &str) -> bool {
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let names = [
        "package.json",
        "vite.config.ts",
        "vite.config.js",
        "vite.config.mts",
        "vite.config.mjs",
    ];
    names.iter().any(|name| {
        let text = walked(folder, name).and_then(|file| (tree.read)(&file));
        text.is_some_and(|text| {
            ["prerender", "react-snap", "vike", "-ssg"]
                .iter()
                .any(|word| text.contains(word))
        })
    })
}

/// The app that holds a file, with its folder.
fn app_of<'p>(tree: &Tree<'_>, path: &'p str) -> Option<(App, &'p str)> {
    folders_of(path).into_iter().find_map(|folder| {
        APPS.iter().find_map(|(app, dependency, config)| {
            let listed = tree
                .packages
                .get(folder)
                .is_some_and(|package| package.needs.contains_key(*dependency));
            let start = walked(folder, config)?;
            let configured = tree
                .files
                .range(start.clone()..)
                .next()
                .is_some_and(|file| file.starts_with(&start));
            (listed || configured).then_some((*app, folder))
        })
    })
}

/// The endings that the settings of a Next app give to its pages. `None`: they cannot be told.
pub(crate) fn page_endings(tree: &Tree<'_>, folder: &str) -> Option<Vec<String>> {
    let usual = || Some(PAGE_ENDINGS.map(str::to_owned).to_vec());
    let Some(start) = walked(folder, "next.config.") else {
        return usual();
    };
    let settings = tree.files.range(start.clone()..);
    let mut found = usual();
    for file in settings.take_while(|file| file.starts_with(&start)) {
        let source = (tree.read)(file)?;
        let read = parts::script(file).and_then(|grammar| parts::parse(&source, &grammar))?;
        let named = parts::nodes(read.root_node()).into_iter().filter(|node| {
            node.child_count() == 0
                && parts::text(&source, *node).trim_matches(['"', '\'']) == "pageExtensions"
        });
        let mut is_named = false;
        let mut listed = None;
        for name in named {
            is_named = true;
            // A string holds its text in a node of its own.
            let holder = name.parent().filter(|it| it.kind() == "string");
            let value = holder.unwrap_or(name).parent();
            let value = value.and_then(|it| it.child_by_field_name("value"));
            listed = listed.or_else(|| words_of(&source, value.map(parts::unwrapped)?));
        }
        if is_named {
            found = listed;
        }
    }
    found
}

/// The words of a list that holds nothing but texts.
fn words_of(source: &str, list: tree_sitter::Node<'_>) -> Option<Vec<String>> {
    if list.kind() != "array" {
        return None;
    }
    let mut cursor = list.walk();
    list.named_children(&mut cursor)
        .filter(|one| one.kind() != "comment")
        .map(|one| {
            let word = parts::text(source, one).trim_matches(['"', '\'']);
            (one.kind() == "string").then(|| word.trim_start_matches('.').to_owned())
        })
        .collect()
}

pub(crate) enum Page {
    No,
    /// A route that the program does not judge, with the reason.
    Unjudged(&'static str),
    Yes(App),
}

/// Whether a file of a page folder is a page, and of which kind of app.
pub(crate) fn page_of(tree: &Tree<'_>, path: &str) -> Page {
    match route_of(tree, path) {
        Page::Yes(_) if MARKDOWN.contains(&ending(path)) => {
            Page::Unjudged("a page in Markdown, which is not read")
        }
        page => page,
    }
}

fn route_of(tree: &Tree<'_>, path: &str) -> Page {
    let name = path.rsplit('/').next().unwrap_or(path);
    let is_script = PAGE_ENDINGS.contains(&ending(name)) || MARKDOWN.contains(&ending(name));
    let looks = is_script || matches!(ending(name), "svelte" | "astro");
    if !looks || is_test_file(path) || name.ends_with(".d.ts") {
        return Page::No;
    }
    let Some((app, folder)) = app_of(tree, path) else {
        let is_page = name.starts_with("page.") || name.starts_with("+page");
        return if is_page || ending(name) == "astro" {
            Page::Unjudged("no Next, SvelteKit or Astro app holds it")
        } else {
            Page::No
        };
    };
    let rest = path
        .strip_prefix(folder)
        .unwrap_or(path)
        .trim_start_matches('/');
    let rest = rest.strip_prefix("src/").unwrap_or(rest);
    let parts: Vec<&str> = rest.split('/').collect();
    let routes = parts
        .get(..parts.len().saturating_sub(1))
        .unwrap_or_default();
    match app {
        App::Svelte if name == "+page.svelte" => Page::Yes(app),
        App::Svelte if name.starts_with("+page@") => {
            Page::Unjudged("a page that leaves its layouts")
        }
        App::Astro if ending(name) == "astro" || MARKDOWN.contains(&ending(name)) => {
            let is_route = parts.contains(&"pages") && !parts.iter().any(|it| it.starts_with('_'));
            if is_route { Page::Yes(app) } else { Page::No }
        }
        App::Next if is_script && routes.contains(&"app") => {
            let looks = name.split('.').next() == Some("page");
            if !looks || routes.iter().any(|it| it.starts_with('_')) {
                return Page::No;
            }
            match stem_of(tree, folder, name) {
                Err(why) => Page::Unjudged(why),
                Ok(Some("page")) => {
                    let is_aside = |it: &&str| it.starts_with('@') || it.starts_with("(.");
                    if routes.iter().any(is_aside) {
                        Page::Unjudged("a slot or an intercepting route")
                    } else {
                        Page::Yes(app)
                    }
                }
                Ok(_) => Page::No,
            }
        }
        App::Next if is_script && parts.first() == Some(&"pages") => {
            let is_other = |stem| matches!(stem, "_app" | "_document" | "_error" | "404" | "500");
            if parts.get(1) == Some(&"api") {
                return Page::No;
            }
            match stem_of(tree, folder, name) {
                Err(why) => Page::Unjudged(why),
                Ok(Some(stem)) if !is_other(stem) => Page::Yes(app),
                Ok(_) => Page::No,
            }
        }
        _ => Page::No,
    }
}

/// The name of a file without the ending that makes it one of the Next app in this folder.
fn stem_of<'n>(
    tree: &Tree<'_>,
    folder: &str,
    name: &'n str,
) -> Result<Option<&'n str>, &'static str> {
    let endings = tree.page_endings(folder);
    let endings =
        endings.ok_or("the program cannot read pageExtensions in the next.config file")?;
    let stems = endings
        .iter()
        .filter_map(|end| name.strip_suffix(end.as_str())?.strip_suffix('.'));
    Ok(stems.min_by_key(|stem| stem.len()))
}

/// The layouts that stand around a page.
fn layouts(tree: &Tree<'_>, app: App, page: &str) -> Vec<String> {
    let has = |name: String| tree.files.contains(&name).then_some(name);
    let folders = folders_of(page);
    let within =
        |folder: &&str| app_of(tree, page).is_some_and(|(_, own)| folder.len() >= own.len());
    let inside = folders.into_iter().filter(within);
    let own = app_of(tree, page).and_then(|(_, own)| tree.page_endings(own));
    let endings = own.unwrap_or_default();
    match app {
        App::Astro => Vec::new(),
        App::Svelte => inside
            .flat_map(|folder| {
                let start = if folder.is_empty() {
                    "+layout".to_owned()
                } else {
                    format!("{folder}/+layout")
                };
                let found = tree.files.range(start.clone()..);
                found
                    .take_while(|file| file.starts_with(&start))
                    .filter(|file| {
                        let rest = file.strip_prefix(&start).unwrap_or_default();
                        !rest.contains('/') && rest.ends_with(".svelte")
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .collect(),
        App::Next => inside
            .flat_map(|folder| {
                let stems = ["layout", "template", "_app"];
                let names = stems
                    .iter()
                    .flat_map(|stem| endings.iter().map(move |end| format!("{stem}.{end}")));
                let is_app = page.split('/').any(|part| part == "app");
                names
                    .filter(|name| is_app != name.starts_with("_app"))
                    .filter_map(|name| has(walked(folder, &name)?))
                    .collect::<Vec<_>>()
            })
            .collect(),
    }
}

/// Whether a layout of the app puts a frame of its own around this page. An app with no template shares its frame so.
pub(crate) fn shares_a_layout(tree: &Tree<'_>, app: App, page: &str) -> bool {
    layouts(tree, app, page).iter().any(|file| {
        let text = (tree.read)(file).unwrap_or_default();
        if ending(file) != "svelte" {
            return draws_a_frame(file, &text);
        }
        // What is left of the markup without the scripts, the styles and the place of the page.
        let mut left = text.as_str();
        while let Some((_, rest)) = left.split_once('<') {
            left = rest;
            if let Some(quiet) = ["script", "style"]
                .iter()
                .find(|name| rest.starts_with(**name))
            {
                left = rest
                    .split_once(&format!("</{quiet}>"))
                    .map_or("", |(_, rest)| rest);
            } else if rest.starts_with(|sign: char| sign.is_alphabetic())
                && !["slot", "svelte:"]
                    .iter()
                    .any(|name| rest.starts_with(name))
            {
                return true;
            }
        }
        false
    })
}

/// The last words of parts that stand inside a page.
const PIECES: &str =
    "Badge Button Card Dialog Drawer Icon Link Menu Modal Popover Row Sheet Tile Toast Tooltip";

pub(crate) struct Template {
    pub name: String,
    pub file: String,
    /// Whether a finding names it: a frame for any page.
    is_frame: bool,
}

impl Template {
    /// Any part of the library, to follow whether a page draws it.
    pub(crate) fn part(name: &str, file: &str) -> Template {
        Template {
            name: name.to_owned(),
            file: file.to_owned(),
            is_frame: false,
        }
    }
}

/// The templates among the files of the library.
pub(crate) fn templates(folders: &[String], files: &[(String, Option<String>)]) -> Vec<Template> {
    let mut found = Vec::new();
    for (file, text) in files {
        let Some(read) = text.as_deref().and_then(|text| parts::read(file, text)) else {
            continue;
        };
        // The document around all pages is no frame of a page. An Astro template holds both.
        if parts::ending(file) != "astro"
            && text.as_deref().is_some_and(|text| text.contains("<html"))
        {
            continue;
        }
        // The folders from the library folder down to the file.
        let from = folders.iter().find_map(|folder| {
            let inner = file.strip_prefix(folder.as_str())?.strip_prefix('/')?;
            let own = folder.rsplit('/').next().unwrap_or(folder);
            Some(format!("{own}/{inner}"))
        });
        let from = from.unwrap_or_else(|| file.clone());
        let in_folder = |names: &[&str]| {
            let mut above = from.split('/').rev().skip(1);
            above.any(|part| names.contains(&part))
        };
        let is_templates = in_folder(&["templates", "template"]);
        let carriers = carriers(file, text.as_deref().unwrap_or_default());
        for part in read.parts.into_iter().filter(|part| part.is_declared) {
            let name = part.name;
            // A card or a dialog that lies in the folder of the templates is no frame of a page.
            let is_piece = PIECES
                .split(' ')
                .any(|piece| name.strip_suffix(piece).is_some());
            if carriers.contains(&name) || is_piece {
                continue;
            }
            let ends = |words: &[&str]| words.iter().any(|word| name.ends_with(word));
            let is_frame = is_templates
                || name == "Page"
                || ends(&["PageFrame", "PageShell", "PageLayout", "Template"])
                || matches!(name.as_str(), "AppShell" | "AppLayout" | "MainLayout");
            if is_frame || in_folder(&["layouts"]) || ends(&["Layout", "Shell"]) {
                found.push(Template {
                    name,
                    file: file.clone(),
                    is_frame,
                });
            }
        }
    }
    found
}

/// The frame that a page of this app can import, the most common name first.
pub(crate) fn usable<'t>(
    tree: &Tree<'_>,
    templates: &'t [Template],
    app: App,
    page: &str,
) -> Option<&'t Template> {
    let home = tree.home(page);
    let needs = tree.packages.get(home).map(|package| &package.needs);
    let is_reached = |folder: &str| {
        folder.is_empty()
            || folders_of(page).contains(&folder)
            || tree
                .packages
                .get(folder)
                .is_some_and(|package| needs.is_some_and(|needs| needs.contains_key(&package.name)))
    };
    let is_of_kind = |file: &str| match app {
        App::Next => !FILE_PARTS.contains(&ending(file)),
        App::Svelte => ending(file) == "svelte",
        App::Astro => ending(file) != "vue" && ending(file) != "svelte",
    };
    let frames = templates
        .iter()
        .filter(|one| one.is_frame && is_of_kind(&one.file) && is_reached(tree.home(&one.file)));
    let common = ["PageFrame", "PageShell", "PageLayout", "Page"];
    frames.min_by_key(|one| {
        let place = common.iter().position(|name| one.name.ends_with(name));
        let is_other = app == App::Astro && ending(&one.file) != "astro";
        (
            is_other,
            place.unwrap_or(common.len()),
            &one.name,
            &one.file,
        )
    })
}

/// What one page reaches.
pub(crate) enum Reached {
    Template,
    /// Markup of its own, and no template.
    Bare,
    /// Only parts from outside the project, or an import that cannot be followed.
    Unjudged(String),
    /// Nothing that shows, such as a page that only sends the reader on.
    Nothing,
}

pub(crate) struct Walker<'a> {
    pub tree: Tree<'a>,
    by_file: BTreeMap<String, BTreeSet<String>>,
    modules: BTreeMap<String, Rc<Module>>,
    carriers: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Default)]
struct Walk {
    found: bool,
    unread: Option<String>,
    draws: bool,
    outside: bool,
    seen: BTreeSet<(String, String, bool)>,
    open: Vec<(String, String, bool)>,
}

impl<'a> Walker<'a> {
    pub(crate) fn new(tree: Tree<'a>, templates: &[Template]) -> Walker<'a> {
        let mut by_file: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for one in templates {
            let names = by_file.entry(one.file.clone()).or_default();
            names.insert(one.name.clone());
        }
        Walker {
            tree,
            by_file,
            modules: BTreeMap::new(),
            carriers: BTreeMap::new(),
        }
    }

    fn module(&mut self, file: &str) -> Rc<Module> {
        if let Some(found) = self.modules.get(file) {
            return Rc::clone(found);
        }
        let module = match (self.tree.read)(file) {
            Some(source) => {
                self.carriers
                    .insert(file.to_owned(), carriers(file, &source));
                Module::read(file, &source)
            }
            None => Module {
                unread: Some("a file that is no regular text file".into()),
                ..Module::default()
            },
        };
        let module = Rc::new(module);
        self.modules.insert(file.to_owned(), Rc::clone(&module));
        module
    }

    fn follow(&mut self, walk: &mut Walk, from: &str, spec: &str, name: &str, shown: bool) {
        match self.tree.target(from, spec) {
            Target::Files(files) => {
                let next = files.into_iter().map(|file| (file, name.to_owned(), shown));
                walk.open.extend(next);
            }
            Target::Outside => {}
            Target::Unknown => {
                let why = format!("the import `{spec}` of {from} cannot be followed");
                walk.unread.get_or_insert(why);
            }
        }
    }

    fn provides(&mut self, file: &str, name: &str, seen: &mut BTreeSet<String>) -> bool {
        if !seen.insert(file.to_owned()) {
            return false;
        }
        let module = self.module(file);
        if module.declared.contains(name) || module.handed.iter().any(|step| step.0 == name) {
            return true;
        }
        module
            .stars
            .iter()
            .any(|spec| match self.tree.target(file, spec) {
                Target::Files(files) => files.iter().any(|next| self.provides(next, name, seen)),
                _ => false,
            })
    }

    /// Reads the holder of one exported name, or with `*` the whole file.
    fn visit(&mut self, walk: &mut Walk, file: &str, name: &str, shown: bool) {
        let held = self.by_file.get(file);
        if held.is_some_and(|names| name == ALL || name == "default" || names.contains(name)) {
            walk.found = true;
            return;
        }
        let module = self.module(file);
        // Its error view is a template too, but no page stands in that one.
        if self
            .carriers
            .get(file)
            .is_some_and(|all| all.contains(name))
        {
            return;
        }
        if name != ALL && !module.declared.contains(name) {
            let steps: Vec<_> = module.handed.iter().filter(|step| step.0 == name).collect();
            if !steps.is_empty() {
                for (_, inner, spec) in steps {
                    self.follow(walk, file, spec, inner, shown);
                }
                return;
            }
            if !module.stars.is_empty() {
                let mut found = false;
                for spec in &module.stars {
                    let Target::Files(files) = self.tree.target(file, spec) else {
                        continue;
                    };
                    for next in files {
                        if self.provides(&next, name, &mut BTreeSet::new()) {
                            found = true;
                            walk.open.push((next, name.to_owned(), shown));
                        }
                    }
                }
                if !found {
                    let why = format!("`{name}` is not found behind the `export *` of {file}");
                    walk.unread.get_or_insert(why);
                }
                return;
            }
        }
        if let Some(why) = &module.unread {
            walk.unread
                .get_or_insert_with(|| format!("{file} holds {why}"));
        }
        walk.draws |= shown && module.draws;
        for import in &module.imports {
            if !module.used.contains(&import.local) {
                continue;
            }
            let visible = shown && import.local.starts_with(|c: char| c.is_uppercase());
            if shown && module.rendered.contains(&import.local) {
                walk.outside |= matches!(self.tree.target(file, &import.spec), Target::Outside);
            }
            self.follow(walk, file, &import.spec, &import.name, visible);
        }
        for spec in &module.effects {
            self.follow(walk, file, spec, ALL, shown);
        }
        if name == ALL {
            for (_, inner, spec) in &module.handed {
                self.follow(walk, file, spec, inner, shown);
            }
            for spec in &module.stars {
                self.follow(walk, file, spec, ALL, shown);
            }
        }
    }

    /// What a file of any app reaches, with the layouts of a Next or SvelteKit page.
    pub(crate) fn any_page(&mut self, page: &str) -> Reached {
        let app = app_of(&self.tree, page).map_or(App::Astro, |(app, _)| app);
        self.page(app, page)
    }

    pub(crate) fn page(&mut self, app: App, page: &str) -> Reached {
        let mut walk = Walk::default();
        walk.open.push((page.to_owned(), ALL.to_owned(), true));
        let around = layouts(&self.tree, app, page);
        walk.open
            .extend(around.into_iter().map(|file| (file, ALL.to_owned(), false)));
        while let Some((file, name, shown)) = walk.open.pop() {
            let step = (file.clone(), name.clone(), shown);
            if walk.found || !walk.seen.insert(step) {
                continue;
            }
            self.visit(&mut walk, &file, &name, shown);
        }
        match walk {
            Walk { found: true, .. } => Reached::Template,
            Walk {
                unread: Some(why), ..
            } => Reached::Unjudged(why),
            Walk { draws: true, .. } => Reached::Bare,
            Walk { outside: true, .. } => {
                Reached::Unjudged("it shows only parts from outside the project".into())
            }
            _ => Reached::Nothing,
        }
    }
}
