//! A page of a Next, SvelteKit or Astro app uses a template of the library, itself or through its layout.

use crate::design_imports::{ALL, Module, Target, Tree, folders_of, join};
use crate::design_parts::{self as parts, ending};
use crate::verify::is_test_file;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

const PAGE_ENDINGS: [&str; 4] = ["tsx", "jsx", "ts", "js"];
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

/// The app that holds a file, with its folder.
fn app_of<'p>(tree: &Tree<'_>, path: &'p str) -> Option<(App, &'p str)> {
    folders_of(path).into_iter().find_map(|folder| {
        APPS.iter().find_map(|(app, dependency, config)| {
            let listed = tree
                .packages
                .get(folder)
                .is_some_and(|package| package.needs.contains_key(*dependency));
            let start = join(folder, config)?;
            let configured = tree
                .files
                .range(start.clone()..)
                .next()
                .is_some_and(|file| file.starts_with(&start));
            (listed || configured).then_some((*app, folder))
        })
    })
}

pub(crate) enum Page {
    No,
    /// A route that the program does not judge, with the reason.
    Unjudged(&'static str),
    Yes(App),
}

/// Whether a file of a page folder is a page, and of which kind of app.
pub(crate) fn page_of(tree: &Tree<'_>, path: &str) -> Page {
    let name = path.rsplit('/').next().unwrap_or(path);
    let is_script = PAGE_ENDINGS.contains(&ending(name));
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
        App::Astro if ending(name) == "astro" => {
            let is_route = parts.contains(&"pages") && !parts.iter().any(|it| it.starts_with('_'));
            if is_route { Page::Yes(app) } else { Page::No }
        }
        App::Next if is_script && routes.contains(&"app") => {
            let is_page = name.split_once('.').is_some_and(|(stem, _)| stem == "page");
            if !is_page || routes.iter().any(|it| it.starts_with('_')) {
                Page::No
            } else if routes
                .iter()
                .any(|it| it.starts_with('@') || it.starts_with("(."))
            {
                Page::Unjudged("a slot or an intercepting route")
            } else {
                Page::Yes(app)
            }
        }
        App::Next if is_script && parts.first() == Some(&"pages") => {
            let stem = name.split('.').next().unwrap_or(name);
            let is_other = matches!(stem, "_app" | "_document" | "_error" | "404" | "500")
                || parts.get(1) == Some(&"api");
            if is_other { Page::No } else { Page::Yes(app) }
        }
        _ => Page::No,
    }
}

/// The layouts that stand around a page.
fn layouts(tree: &Tree<'_>, app: App, page: &str) -> Vec<String> {
    let has = |name: String| tree.files.contains(&name).then_some(name);
    let folders = folders_of(page);
    let within =
        |folder: &&str| app_of(tree, page).is_some_and(|(_, own)| folder.len() >= own.len());
    let inside = folders.into_iter().filter(within);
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
                    .flat_map(|stem| PAGE_ENDINGS.iter().map(move |end| format!("{stem}.{end}")));
                let is_app = page.split('/').any(|part| part == "app");
                names
                    .filter(|name| is_app != name.starts_with("_app"))
                    .filter_map(|name| has(join(folder, &name)?))
                    .collect::<Vec<_>>()
            })
            .collect(),
    }
}

pub(crate) struct Template {
    pub name: String,
    pub file: String,
    /// Whether a finding names it: a frame for any page.
    is_frame: bool,
}

/// The templates among the files of the library.
pub(crate) fn templates(folders: &[String], files: &[(String, Option<String>)]) -> Vec<Template> {
    let mut found = Vec::new();
    for (file, text) in files {
        let Some(read) = text.as_deref().and_then(|text| parts::read(file, text)) else {
            continue;
        };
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
        for part in read.parts.into_iter().filter(|part| part.is_declared) {
            let name = part.name;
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
        }
    }

    fn module(&mut self, file: &str) -> Rc<Module> {
        if let Some(found) = self.modules.get(file) {
            return Rc::clone(found);
        }
        let module = match (self.tree.read)(file) {
            Some(source) => Module::read(file, &source),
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
