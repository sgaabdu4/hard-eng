pub(crate) mod format;
mod names;
mod native;
mod test_only;

use crate::added_places::has;
use crate::design_parts;
use crate::git::{self, DetachedCheckout};
use crate::graph;
use crate::graph::{
    Resolver, join, literal, local, relative, script_grammar, script_spec, visit, walk,
};
use crate::work::{self, CheckError};
use ast_grep_core::tree_sitter::LanguageExt;
use ast_grep_language::SupportLang;
use names::Packages;
pub(crate) use native::NATIVE;
use native::{NATIVE_ENDINGS, is_native};
use serde_json::Value;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::Node;

type Paths = BTreeSet<String>;

/// The words of a router that show the page inside a layout, each with the packages of the routers that have it.
/// With no package named, every app has them.
const WRAPS: [(&str, &str); 7] = [
    (
        "",
        "<Outlet <RouterView <router-view <router-outlet <NuxtPage <NuxtLayout <nuxt-page <nuxt-layout {{outlet",
    ),
    ("nuxt", "<Nuxt <NuxtChild <nuxt-child"),
    ("expo-router", "<Slot <Stack <Tabs <Drawer"),
    ("@builder.io/qwik-city", "<RouterOutlet <Slot"),
    ("vitepress vuepress", "<Content"),
    ("preact-router svelte-spa-router svelte-routing", "<Router"),
    // A layout of Nuxt shows the page where it has its slot.
    ("nuxt", "<slot"),
];
const SHEETS: &str = "scss sass less styl";
const SCRIPTS: &str = "ts tsx js jsx mts cts mjs cjs";
/// Packages whose pages the program does not read: their routes are in code or in a form of their own.
const UNREAD: &str = "nuxt gatsby expo expo-router react-native @remix-run/react @remix-run/node react-router \
    react-router-dom @react-router/dev @tanstack/react-router @tanstack/react-start \
    vue-router wouter preact-router svelte-spa-router svelte-routing @solidjs/router \
    @solidjs/start @angular/core @builder.io/qwik-city @docusaurus/core vitepress vuepress \
    @11ty/eleventy ember-source";
/// Those of them whose app is loaded by the `index.html`, when nothing else of the list is there.
const CLIENT_ROUTERS: &str = "react-router react-router-dom @tanstack/react-router vue-router wouter preact-router \
    svelte-spa-router svelte-routing @solidjs/router";
/// Build tools that start from the scripts of the `index.html`.
const FROM_INDEX: &str = "vite parcel";
/// Tools that import a part of the app where a page uses its name, so no import tells it.
const IMPORTERS: &str = "unplugin-auto-import unplugin-vue-components unplugin-svelte-components \
    vite-plugin-components sveltekit-autoimport astro-auto-import \
    @generouted/react-router generouted";
const BUILT_IN: &str = "assert async_hooks buffer child_process crypto dns events fs http https module net os \
    path process querystring readline stream timers tls url util worker_threads zlib";
const CONFIGS: &str = "next.config. astro.config. svelte.config. vite.config. postcss.config. tailwind.config. \
    uno.config. babel.config. webpack.config. rsbuild.config.";
const APP_WIDE: &str = "bun.lock bun.lockb package-lock.json npm-shrinkwrap.json yarn.lock pnpm-lock.yaml \
    pnpm-workspace.yaml bunfig.toml .npmrc .browserslistrc .babelrc .postcssrc";

const START: &str = "--start";
/// An HTML file in one of these is data of a test and no page of the app.
const TEST_FOLDERS: &str = "test tests __tests__ e2e fixtures __fixtures__";
const SHELLS: &str = "sh bash zsh dash";
const RUNNERS: &str = "bun node npm pnpm yarn deno tsx ts-node nodemon";
/// Programs that serve the pages themselves, from files that the pages tell.
const KNOWN_STARTS: &str = "next vite astro svelte-kit parcel webpack webpack-dev-server rspack rsbuild serve \
    http-server http.server live-server sirv";
/// Words that start a program from another file or folder.
const ELSEWHERE: &str =
    "make just task docker docker-compose podman turbo nx lerna foreman overmind --prefix --cwd -C";
/// The folders of a project and of an app whose files are for its host or for agents.
const OF_TOOLS: &str = ".github .he .agents .codex .claude";
const NO_APP: &str =
    "the app has no framework that the program knows and no index.html in its folder";
const DATA: &str = "it answers with data, and no import tells which page asks for it";

/// Whether a file of the app is an address of Next, Astro or `SvelteKit` that is no page.
fn gives_data(app: &str, path: &str) -> bool {
    let Ok(below) = Path::new(path).strip_prefix(app) else {
        return false;
    };
    let below = below.strip_prefix("src").unwrap_or(below);
    let name = below.file_stem().and_then(|stem| stem.to_str());
    let is_script = below
        .extension()
        .is_some_and(|ending| SCRIPTS.split(' ').any(|one| ending == one));
    is_script
        && (below.starts_with("app") && name == Some("route")
            || below.starts_with("pages/api")
            || below.starts_with("routes") && name == Some("+server"))
}

/// Files at the top of a project that no page can use.
const NO_PAGE_READS: [&str; 2] = [crate::old::FILE, crate::deploy_start::GITLAB_FILE];

/// The project can be a folder of the repository. Deeper in the app a folder of such a name can hold a page.
fn is_of_tools(app: &str, path: &str) -> bool {
    let is_one = |name: &str| OF_TOOLS.split(' ').any(|one| one == name);
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let mut folders = folder.split('/');
    NO_PAGE_READS.contains(&name)
        || match Path::new(path).strip_prefix(app) {
            Ok(below) => {
                let first = below.iter().next().and_then(|first| first.to_str());
                first.is_some_and(|first| is_one(first) && first != name)
            }
            Err(_) => folders.any(is_one),
        }
}

/// Whether a file that no page uses can be a part of a server whose start is not known.
fn can_serve(app: &str, path: &str) -> bool {
    !(is_of_tools(app, path)
        || path.ends_with(".md")
        || path.ends_with("LICENSE")
        || crate::verify::is_test_file(path)
        || gives_data(app, path)
        || NATIVE_ENDINGS.split(' ').any(|end| path.ends_with(end)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwedPage {
    pub route: String,
    pub is_pattern: bool,
    /// One changed file, with the reason when the page only may use it.
    pub because: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Owed {
    pub pages: Vec<OwedPage>,
    pub not_judged: Vec<String>,
    /// Why every page is owed. With no page in `pages`, the pages of this app cannot be named.
    pub all: Option<String>,
    /// A changed file that draws a part of a page.
    pub drawn: Option<String>,
    /// Each page of the app at HEAD: a route that one of these fits better covers no other page.
    pub every: BTreeSet<String>,
    /// Those of them that the base has too.
    pub old: BTreeSet<String>,
    /// A changed file that no page names. A server can still read it by a path that nobody can follow.
    pub loose: Option<String>,
    /// A changed file that wraps the pages of a router that the program does not read.
    pub layout: Option<String>,
}

impl Owed {
    fn covered(&self, routes: &BTreeSet<String>) -> Paths {
        routes
            .iter()
            .flat_map(|route| {
                let path = segments(route.split(['?', '#']).next().unwrap_or_default());
                let fitting = self
                    .every
                    .iter()
                    .filter(move |page| fits(&segments(page), &path));
                let best = fitting.clone().map(|page| rank(page)).max();
                fitting.filter(move |page| Some(rank(page)) == best)
            })
            .cloned()
            .collect()
    }

    /// An old page to measure when each of `routes` is new: only a page of the base can show that a
    /// fault of a part that the pages share is old. The nearest address has the most parts in common.
    pub fn beside(&self, routes: &BTreeSet<String>) -> Option<&String> {
        let first = routes.first()?;
        if !self.covered(routes).is_disjoint(&self.old) {
            return None;
        }
        let near = |page: &&String| {
            let same = page.chars().zip(first.chars());
            let same = same.take_while(|(one, other)| one == other).count();
            (same, std::cmp::Reverse(page.len()))
        };
        let plain = self.old.iter().filter(|page| !page.contains('['));
        plain.max_by_key(near)
    }

    /// Whether no file of this change can alter the page at this address: each one is for tools or tests, or other pages
    /// name it. A page that is not known leaves that open.
    pub(crate) fn leaves(&self, route: &str) -> bool {
        let covered = self.covered(&BTreeSet::from([route.to_owned()]));
        !covered.is_empty()
            && self.all.is_none()
            && self.not_judged.is_empty()
            && self.loose.is_none()
            && !self.pages.iter().any(|page| covered.contains(&page.route))
    }

    pub fn missing(&self, routes: &BTreeSet<String>) -> Vec<&OwedPage> {
        let covered = self.covered(routes);
        self.pages
            .iter()
            .filter(|page| !covered.contains(&page.route))
            .collect()
    }
}

/// Whether only an import brings the file into a page. A server can use a plain script for its data, or read a text by a path
/// that nobody can follow, also when another page names the file.
fn is_only_drawn(path: &str) -> bool {
    let ending = path.rsplit_once('.').map_or("", |(_, ending)| ending);
    has("css scss sass less pcss tsx jsx vue svelte astro", ending)
}

/// A file that can draw, by its ending: a style, a page or a part with markup. A helper, a test and a story draw nothing that a person sees.
const DRAWS: &str = "css scss sass less tsx jsx vue svelte astro html mdx";

/// Which of these changed files draw something at HEAD or at the base. The base is read with two starts of Git for all of them.
pub(crate) fn drawing<'a>(root: &Path, from: &str, paths: impl Iterator<Item = &'a str>) -> Paths {
    let has_markup = |bytes: &[u8]| {
        std::str::from_utf8(bytes).is_ok_and(|text| text.contains("</") || text.contains("/>"))
    };
    let (mut drawing, mut open) = (Paths::new(), Vec::new());
    for path in paths {
        let (stem, ending) = path.rsplit_once('.').unwrap_or((path, ""));
        let is_apart = crate::verify::is_test_file(path)
            || stem.ends_with(".stories")
            || path.split('/').any(|part| has(TEST_FOLDERS, part));
        if is_apart || !has(DRAWS, ending) {
            continue;
        }
        if !matches!(ending, "tsx" | "jsx")
            || git::read_project_file(root, path).is_some_and(|bytes| has_markup(&bytes))
        {
            drawing.insert(path.to_owned());
        } else {
            open.push(path.to_owned());
        }
    }
    let before = git::texts_at(root, from, &open).unwrap_or_default();
    let before = before.into_iter().filter(|(_, bytes)| has_markup(bytes));
    drawing.extend(before.map(|(path, _)| path));
    drawing
}

fn segments(route: &str) -> Vec<&str> {
    route.split('/').filter(|part| !part.is_empty()).collect()
}

fn fits(page: &[&str], path: &[&str]) -> bool {
    let Some((first, rest)) = page.split_first() else {
        return path.is_empty();
    };
    let taken = if first.starts_with("[[...") {
        0..=path.len()
    } else if first.starts_with("[...") {
        1..=path.len()
    } else if first.starts_with("[[") {
        0..=path.len().min(1)
    } else {
        let one = path.first().is_some_and(|part| {
            match (first.split_once('['), first.rsplit_once(']')) {
                (Some((before, _)), Some((_, after))) => {
                    part.len() > before.len() + after.len()
                        && part.starts_with(before)
                        && part.ends_with(after)
                }
                _ => part == first,
            }
        });
        return one && fits(rest, path.get(1..).unwrap_or_default());
    };
    taken
        .into_iter()
        .any(|count| path.get(count..).is_some_and(|left| fits(rest, left)))
}

/// A server gives an address to the page with the most exact parts, from the left.
fn rank(page: &str) -> Vec<u8> {
    let part = |part: &str| match part {
        part if part.starts_with("[[...") => 0,
        part if part.starts_with("[...") || part.starts_with("[[") => 1,
        part if part.starts_with('[') && part.ends_with(']') => 2,
        part if part.contains('[') => 3,
        _ => 4,
    };
    let parts = segments(page).into_iter().map(part);
    parts.chain([5]).collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Framework {
    Next,
    Astro,
    Svelte,
    Html,
}

fn json(bytes: Option<Vec<u8>>) -> Option<Value> {
    let text = String::from_utf8(bytes?).ok()?;
    jsonc_parser::parse_to_serde_value(&text, &Default::default()).ok()
}

fn dependencies(manifest: &Value) -> Vec<String> {
    let sections = "dependencies devDependencies optionalDependencies peerDependencies";
    sections
        .split(' ')
        .filter_map(|section| manifest.get(section)?.as_object())
        .flat_map(|table| table.keys().cloned())
        .collect()
}

fn unread(name: &str) -> String {
    format!("the program does not read the pages of {name}")
}

/// The folder of the app and each one around it, up to the top.
fn folders_up(app: &str) -> impl Iterator<Item = &str> {
    Path::new(app).ancestors().filter_map(Path::to_str)
}

/// Whether the file shows other pages inside it, for a router of one of the `named` packages.
fn wraps(root: &Path, path: &str, named: &[String]) -> bool {
    let text = git::project_text(root, path).unwrap_or_default();
    let in_layouts = path.split('/').any(|part| part == "layouts");
    WRAPS.iter().any(|(packages, words)| {
        let is_used = packages.is_empty()
            || packages
                .split(' ')
                .any(|package| named.iter().any(|one| one == package));
        is_used
            && words.split(' ').any(|word| {
                (word != "<slot" || in_layouts)
                    && text.split(word).skip(1).any(|rest| {
                        let next = rest.chars().next();
                        next.is_some_and(|next| next.is_whitespace() || "/>}".contains(next))
                    })
            })
    })
}

fn own_manifest(app: &str, files: &Paths) -> Option<String> {
    folders_up(app)
        .map(|dir| join(dir, "package.json"))
        .find(|path| files.contains(path))
}

fn framework(root: &Path, app: &str, files: &Paths) -> Result<Framework, String> {
    let Some(path) = own_manifest(app, files) else {
        return Ok(Framework::Html);
    };
    let manifest = json(git::read_project_file(root, &path))
        .ok_or_else(|| format!("{path} cannot be read"))?;
    let named = dependencies(&manifest);
    let has = |name: &str| named.iter().any(|one| one == name);
    // It adds pages that no file of the framework names.
    if has("@astrojs/starlight") {
        return Err(unread("@astrojs/starlight"));
    }
    let found = [
        ("next", Framework::Next),
        ("astro", Framework::Astro),
        ("@sveltejs/kit", Framework::Svelte),
    ];
    let found = found.into_iter().find(|(name, _)| has(name));
    let found = match found {
        Some((_, found)) => found,
        None => {
            if let Some(name) = UNREAD.split(' ').find(|name| has(name)) {
                return Err(unread(name));
            }
            if !files.contains(&join(app, "index.html")) {
                return Err(NO_APP.into());
            }
            Framework::Html
        }
    };
    moved(root, app, files, found).map_or(Ok(found), Err)
}

/// A setting that gives the pages other addresses than their files have.
fn moved(root: &Path, app: &str, files: &Paths, framework: Framework) -> Option<String> {
    let (config, keys): (_, &[&str]) = match framework {
        Framework::Next => ("next.config.", &["pageExtensions", "basePath", "i18n"]),
        Framework::Astro => ("astro.config.", &["base", "srcDir", "i18n"]),
        Framework::Svelte => ("svelte.config.", &["routes", "base"]),
        Framework::Html => ("vite.config.", &["base", "root"]),
    };
    let start = join(app, config);
    for file in files.iter().filter(|file| file.starts_with(&start)) {
        let source = git::project_text(root, file);
        let mut found = None;
        let read = source.as_deref().and_then(|source| {
            visit(source, script_grammar("x.tsx"), |node| {
                let is_name = matches!(
                    node.kind(),
                    "property_identifier" | "shorthand_property_identifier" | "string_fragment"
                );
                let key = source.get(node.byte_range())?;
                if is_name && keys.contains(&key) {
                    let pair = node.parent().filter(|pair| pair.kind() == "pair");
                    let value = pair.and_then(|pair| pair.child_by_field_name("value"));
                    let value = value.and_then(|value| source.get(value.byte_range()));
                    if !(key == "base" && matches!(value.and_then(literal), Some("/" | "./" | "")))
                    {
                        found = Some(format!("{file} sets {key}, which moves the pages"));
                    }
                }
                Some(())
            })
        });
        if read.is_none() {
            return Some(format!("{file} cannot be read, and it can move the pages"));
        }
        if found.is_some() {
            return found;
        }
    }
    None
}

#[derive(Default)]
struct Pages {
    /// The files that each page starts from.
    entries: BTreeMap<String, Paths>,
    /// The files that act on every page.
    wide: Paths,
}

/// A file that a framework applies to the pages below a folder, or to the pages of one folder.
struct Around {
    folder: String,
    is_exact: bool,
    file: String,
}

fn pages(framework: Framework, app: &str, files: &Paths) -> Pages {
    let mut found = Pages::default();
    let mut around = Vec::new();
    let mut own: Vec<(String, String, String)> = Vec::new();
    let inside = if app.is_empty() {
        String::new()
    } else {
        format!("{app}/")
    };
    for file in files {
        let Some(path) = file.strip_prefix(&inside) else {
            continue;
        };
        let (stem, ending) = path.rsplit_once('.').unwrap_or((path, ""));
        let is_script = SCRIPTS.split(' ').any(|one| one == ending) && !stem.ends_with(".d");
        let below_src = path.strip_prefix("src/").unwrap_or(path);
        let is_config = CONFIGS.split(' ').any(|config| path.starts_with(config));
        let is_wide = match framework {
            Framework::Next => {
                let stem = below_src.rsplit_once('.').map_or("", |(stem, _)| stem);
                // next-intl loads its `i18n/request` by the name.
                matches!(
                    stem,
                    "i18n/request"
                        | "middleware"
                        | "proxy"
                        | "instrumentation"
                        | "instrumentation-client"
                        | "mdx-components"
                )
            }
            Framework::Astro => path.starts_with("src/middleware"),
            Framework::Svelte => {
                matches!(path, "src/app.html" | "src/error.html")
                    || path.starts_with("src/hooks")
                    || path.starts_with("src/params/")
            }
            Framework::Html => false,
        };
        if is_config || is_wide {
            found.wide.insert(file.clone());
        }
        let mut add = |folder: &[&str], name: &str, raw: &str| {
            let route: Vec<&str> = folder
                .iter()
                .filter(|part| !part.starts_with(['(', '@']))
                .copied()
                .chain((!name.is_empty()).then_some(name))
                .collect();
            let route = format!("/{}", route.join("/"));
            own.push((route, raw.to_owned(), file.clone()));
        };
        match framework {
            Framework::Next => {
                let is_page = is_script || matches!(ending, "md" | "mdx");
                if let Some(rest) = below_src.strip_prefix("app/").filter(|_| is_page) {
                    let mut folder: Vec<&str> = rest.split('/').collect();
                    let name = folder.pop().unwrap_or_default();
                    let kind = name.rsplit_once('.').map_or("", |(stem, _)| stem);
                    let special = matches!(
                        kind,
                        "layout"
                            | "template"
                            | "loading"
                            | "error"
                            | "not-found"
                            | "default"
                            | "forbidden"
                            | "unauthorized"
                            | "global-error"
                            | "global-not-found"
                    );
                    // A slot and a page that takes the place of another act on the folder around them.
                    let aside = folder
                        .iter()
                        .position(|part| part.starts_with('@') || part.starts_with("(."));
                    if special || kind == "page" && aside.is_some() {
                        let kept = folder.get(..aside.unwrap_or(folder.len()));
                        around.push(Around {
                            folder: format!("app/{}", kept.unwrap_or_default().join("/")),
                            is_exact: false,
                            file: file.clone(),
                        });
                    }
                    let is_route = !folder
                        .iter()
                        .any(|part| part.starts_with('_') || part.starts_with("(."));
                    if kind == "page" && is_route {
                        add(&folder, "", &format!("app/{}", folder.join("/")));
                    }
                }
                if let Some(rest) = below_src.strip_prefix("pages/").filter(|_| is_page) {
                    let (rest, _) = rest.rsplit_once('.').unwrap_or((rest, ""));
                    let mut folder: Vec<&str> = rest.split('/').collect();
                    let name = folder.pop().unwrap_or_default();
                    if matches!(name, "_app" | "_document" | "_error") && folder.is_empty() {
                        around.push(Around {
                            folder: "pages".into(),
                            is_exact: false,
                            file: file.clone(),
                        });
                    } else if folder.first() != Some(&"api")
                        && !(folder.is_empty() && name == "api")
                    {
                        let name = if name == "index" { "" } else { name };
                        add(&folder, name, "pages");
                    }
                }
            }
            Framework::Astro => {
                let is_page = matches!(ending, "astro" | "md" | "mdx" | "markdown" | "html");
                let rest = stem.strip_prefix("src/pages/").filter(|_| is_page);
                if let Some(rest) = rest.filter(|rest| !rest.split('/').any(|p| p.starts_with('_')))
                {
                    let rest = optional_rest(rest);
                    let mut folder: Vec<&str> = rest.split('/').collect();
                    let name = folder.pop().unwrap_or_default();
                    add(&folder, if name == "index" { "" } else { name }, "");
                }
            }
            Framework::Svelte => {
                let Some(rest) = path.strip_prefix("src/routes/") else {
                    continue;
                };
                let rest = optional_rest(rest);
                let mut folder: Vec<&str> = rest.split('/').collect();
                let name = folder.pop().unwrap_or_default();
                let raw = format!("src/routes/{}", folder.join("/"));
                let is_page =
                    name.starts_with("+page") && !SCRIPTS.split(' ').any(|one| one == ending);
                if is_page {
                    add(&folder, "", &raw);
                } else if name.starts_with('+') && !name.starts_with("+server.") {
                    around.push(Around {
                        folder: raw,
                        is_exact: name.starts_with("+page."),
                        file: file.clone(),
                    });
                }
            }
            Framework::Html => {
                let is_of_tests = Path::new(path)
                    .parent()
                    .into_iter()
                    .flat_map(Path::iter)
                    .any(|part| part.to_str().is_some_and(|part| has(TEST_FOLDERS, part)));
                let is_page = !path.starts_with("public/") && !is_of_tests;
                if matches!(ending, "html" | "htm") && is_page {
                    let mut folder: Vec<&str> = path.split('/').collect();
                    let name = folder.pop().unwrap_or_default();
                    let name = if name == "index.html" { "" } else { name };
                    let route = folder.into_iter().chain((!name.is_empty()).then_some(name));
                    let route = format!("/{}", route.collect::<Vec<_>>().join("/"));
                    own.push((route, String::new(), file.clone()));
                }
            }
        }
    }
    for (route, folder, file) in own {
        let applied = around.iter().filter(|around| {
            if around.is_exact {
                folder == around.folder
            } else {
                Path::new(&folder).starts_with(around.folder.trim_end_matches('/'))
            }
        });
        let entry = found.entries.entry(route).or_default();
        entry.extend(applied.map(|around| around.file.clone()));
        entry.insert(file);
    }
    found
}

/// From where the files of an app are found whose pages are not read.
#[derive(Clone, Copy)]
enum Start {
    /// The `index.html` loads all of it.
    Index,
    /// Nothing tells where it starts, so each file in its folder can be a part of it, but for tests and notes.
    Folder,
}

/// Where such an app starts. `None`: its folder holds the whole repository, so each file can be a part.
fn start(root: &Path, app: &str, files: &Paths) -> Option<Start> {
    let manifest = own_manifest(app, files)?;
    let named = dependencies(&json(git::read_project_file(root, &manifest))?);
    let is_there = |list: &str| named.iter().any(|name| has(list, name));
    if !is_there(UNREAD) {
        return None;
    }
    let is_client = named
        .iter()
        .all(|name| !has(UNREAD, name) || has(CLIENT_ROUTERS, name));
    let index = join(app, "index.html");
    if is_client
        && is_there(FROM_INDEX)
        && files.contains(&index)
        && moved(root, app, files, Framework::Html).is_none()
    {
        let tree = Tree::new(root, app, Framework::Html, files);
        let is_start = |file: &String| {
            let ending = file.rsplit_once('.').map_or("", |(_, ending)| ending);
            has(SCRIPTS, ending) && !Path::new(file).starts_with(&tree.public)
        };
        if tree.read(&index).found.iter().any(is_start) {
            return Some(Start::Index);
        }
    }
    (!app.is_empty()).then_some(Start::Folder)
}

impl Start {
    /// The files of the app, under one address when its pages have no names.
    fn pages(self, app: &str, files: &Paths) -> Pages {
        let mut found = pages(Framework::Html, app, files);
        if matches!(self, Self::Folder) {
            let is_part = |file: &&String| {
                let name = file.rsplit('/').next().unwrap_or(file);
                Path::new(file).starts_with(app) && can_serve("", file) && setting(name).is_none()
            };
            let parts = files.iter().filter(is_part).cloned().collect();
            found.entries = BTreeMap::from([("/".to_owned(), parts)]);
        }
        found
    }
}

/// A rest parameter of Astro and `SvelteKit` also takes no part, unlike one of Next.
fn optional_rest(path: &str) -> String {
    let optional = |part: &str| {
        let (before, rest) = part.split_once("[...")?;
        let (name, after) = rest.split_once(']')?;
        (!before.ends_with('[')).then(|| format!("{before}[[...{name}]]{after}"))
    };
    let parts = path
        .split('/')
        .map(|part| optional(part).unwrap_or_else(|| part.to_owned()));
    parts.collect::<Vec<_>>().join("/")
}

#[derive(Default)]
struct Read {
    found: Paths,
    source: String,
    is_unknown: bool,
    reads_content: bool,
}

/// The imports of one state of the project, read once for each file.
struct Tree<'a> {
    root: &'a Path,
    app: &'a str,
    /// The folder whose files a server gives under their own path.
    public: String,
    /// The folders of the pages of a plain app, from which its scripts load by a path.
    bases: Paths,
    /// Where the content lies that `astro:content` gives.
    content: Vec<String>,
    files: &'a Paths,
    resolver: Resolver<'a>,
    packages: Packages,
    /// The folders of the packages that the app depends on.
    depended: Paths,
    /// The tool of the app that imports by itself.
    importer: Option<String>,
    reads: BTreeMap<String, Read>,
    seen: test_only::Seen,
}

#[derive(Default)]
struct Used {
    files: Paths,
    unknown: Option<String>,
    reads_content: bool,
}

impl<'a> Tree<'a> {
    fn new(root: &'a Path, app: &'a str, framework: Framework, files: &'a Paths) -> Self {
        let mut resolver = Resolver::new(root, files, &graph::separate(root));
        let manifest = |dir: &str| {
            json(git::read_project_file(root, &join(dir, "package.json")))
                .map(|held| dependencies(&held))
        };
        let around: Vec<&str> = folders_up(app).collect();
        let packages = Packages::new(root, files, &around);
        let own: Vec<_> = around
            .into_iter()
            .map(|dir| (dir, manifest(dir).unwrap_or_default()))
            .collect();
        let named: Vec<String> = own.iter().flat_map(|(_, names)| names.clone()).collect();
        // A folder around the app holds the packages that all below it use.
        let shared: Vec<String> = own
            .iter()
            .filter(|(dir, _)| *dir != app || dir.is_empty())
            .flat_map(|(_, names)| names.clone())
            .collect();
        let is_importer = |name: &&String| IMPORTERS.split(' ').any(|one| one == *name);
        let importer = named.iter().find(is_importer).cloned();
        let depended = packages.depended(named);
        for (dir, mut names) in own.into_iter().chain(packages.imports()) {
            names.extend(shared.iter().cloned());
            resolver.declare(dir, names);
        }
        Self {
            root,
            app,
            public: join(app, served(framework)),
            bases: if framework == Framework::Html {
                names::folders(files, app)
            } else {
                Paths::new()
            },
            content: names::content(root, files, app),
            files,
            resolver,
            packages,
            depended,
            importer,
            reads: BTreeMap::new(),
            seen: test_only::Seen::default(),
        }
    }

    fn used(&mut self, entries: &Paths) -> Used {
        let mut used = Used {
            unknown: self.importer.clone(),
            ..Used::default()
        };
        let mut pending: Vec<String> = entries.iter().cloned().collect();
        while let Some(file) = pending.pop() {
            if !used.files.insert(file.clone()) {
                continue;
            }
            if !self.reads.contains_key(&file) {
                let read = self.read(&file);
                self.reads.insert(file.clone(), read);
            }
            if let Some(read) = self.reads.get(&file) {
                pending.extend(read.found.iter().cloned());
                used.reads_content |= read.reads_content;
                if read.is_unknown && used.unknown.as_ref().is_none_or(|first| file < *first) {
                    used.unknown = Some(file);
                }
            }
        }
        used
    }

    fn read(&self, file: &str) -> Read {
        let mut read = Read::default();
        let ending = file.rsplit_once('.').map_or("", |(_, ending)| ending);
        let is_code = SCRIPTS.split(' ').any(|one| one == ending)
            || matches!(
                ending,
                "css"
                    | "scss"
                    | "sass"
                    | "less"
                    | "styl"
                    | "pcss"
                    | "postcss"
                    | "html"
                    | "htm"
                    | "vue"
                    | "svelte"
                    | "astro"
                    | "md"
                    | "mdx"
                    | "markdown"
            );
        if !is_code {
            return read;
        }
        let Some(source) = git::project_text(self.root, file) else {
            read.is_unknown = true;
            return read;
        };
        let found = match ending {
            "css" => self.style(file, &source, true, &mut read),
            "scss" | "sass" | "less" | "styl" | "pcss" | "postcss" => {
                self.style(file, &source, false, &mut read)
            }
            "html" | "htm" | "vue" | "svelte" => self.markup(file, &source, &mut read),
            "astro" => match source.trim_start().strip_prefix("---") {
                Some(rest) => rest.split_once("\n---").and_then(|(script, markup)| {
                    self.script(file, script, script_grammar("x.ts"), &mut read)?;
                    self.markup(file, markup, &mut read)
                }),
                None => self.markup(file, &source, &mut read),
            },
            "md" | "mdx" | "markdown" => self.markdown(file, &source, &mut read),
            "ts" | "mts" | "cts" => self.script(file, &source, script_grammar(file), &mut read),
            _ => self.script(file, &source, script_grammar("x.tsx"), &mut read),
        };
        read.is_unknown |= found.is_none();
        let named = names::named(self.files, &self.bases, file, &source);
        read.found.extend(named);
        read.source = source;
        read
    }

    fn script(
        &self,
        file: &str,
        source: &str,
        grammar: tree_sitter::Language,
        read: &mut Read,
    ) -> Option<()> {
        let is_config = CONFIGS.split(' ').any(|config| {
            let name = file.rsplit('/').next().unwrap_or(file);
            name.starts_with(config)
        });
        visit(source, grammar, |node| {
            // An import that cannot be read does not end the reading of the file.
            let is_read = self.load(file, source, node, is_config, read);
            read.is_unknown |= is_read.is_none();
            Some(())
        })
    }

    /// What one node of a script loads.
    fn load(
        &self,
        file: &str,
        source: &str,
        node: Node<'_>,
        is_config: bool,
        read: &mut Read,
    ) -> Option<()> {
        let text = |node: Node<'_>| source.get(node.byte_range());
        // A font, a worker or a data file can be loaded by its path, with no import.
        if node.kind() == "string"
            && let Some(path) = text(node).and_then(literal)
            && path.starts_with('.')
        {
            read.found.extend(self.beside(file, path));
        }
        if matches!(node.kind(), "import_statement" | "export_statement") {
            let mut cursor = node.walk();
            if node
                .children(&mut cursor)
                .any(|child| child.kind() == "type")
            {
                return Some(());
            }
        }
        if node.kind() == "call_expression" {
            let call = text(node.child_by_field_name("function")?)?;
            let globs = ["import.meta.glob", "require.context", "Astro.glob"];
            if globs.iter().any(|glob| call.starts_with(glob)) {
                return None;
            }
            let arguments = node.child_by_field_name("arguments")?;
            let first = arguments
                .named_children(&mut arguments.walk())
                .find(|one| one.kind() != "comment");
            if matches!(call, "require" | "import" | "require.resolve")
                && let Some(template) = first.filter(|first| first.kind() == "template_string")
            {
                return self.template(file, source, template, read);
            }
        }
        if node.kind() == "new_expression"
            && !is_config
            && text(node.child_by_field_name("constructor")?)? == "URL"
        {
            let arguments = node.child_by_field_name("arguments")?;
            let second = arguments.named_child(1).and_then(text);
            if second == Some("import.meta.url") {
                let first = arguments.named_child(0)?;
                if first.kind() == "template_string" {
                    return self.template(file, source, first, read);
                }
                let spec = literal(text(first)?)?;
                self.follow(file, &format!("./{}", spec.trim_start_matches("./")), read)?;
            }
        }
        match script_spec(source, node)? {
            Some(spec) => self.follow(file, spec, read),
            None => Some(()),
        }
    }

    /// `import(`../a/${b}.json`)` loads any file that fits the fixed start and end of the name.
    fn template(&self, file: &str, source: &str, node: Node<'_>, read: &mut Read) -> Option<()> {
        let mut cursor = node.walk();
        let holes: Vec<Node<'_>> = node
            .children(&mut cursor)
            .filter(|child| child.kind() == "template_substitution")
            .collect();
        let (from, to) = (node.start_byte() + 1, node.end_byte() - 1);
        let Some((first, last)) = holes.first().zip(holes.last()) else {
            return self.follow(file, source.get(from..to)?, read);
        };
        let start = source.get(from..first.start_byte())?;
        let end = source.get(last.end_byte()..to)?;
        let (dir, name) = start.rsplit_once('/')?;
        let starts = if start.starts_with("./") || start.starts_with("../") {
            vec![join(&local(Path::new(file).parent()?, dir)?, name)]
        } else if let Some(rest) = start.strip_prefix('/') {
            vec![join(self.app, rest), join(&self.public, rest)]
        } else {
            let aliases = names::aliased(self.root, self.files, self.app, file, start);
            if aliases.is_empty() {
                // A folder of a package from outside holds no file of the project.
                let is_held = self.packages.files(self.files, start).is_some();
                let outside = self.resolver.script(file, start, &mut read.found);
                return outside.filter(|()| !is_held);
            }
            aliases
        };
        let found = names::fitting(self.files, &starts, end);
        let is_found = !found.is_empty();
        read.found.extend(found);
        is_found.then_some(())
    }

    fn follow(&self, file: &str, spec: &str, read: &mut Read) -> Option<()> {
        let spec = spec.split('?').next()?;
        read.reads_content |= spec == "astro:content";
        let virtual_module = ["astro:", "$app", "$env", "$service-worker"];
        // Routes that a plugin makes from the files of a folder.
        if matches!(spec, "vue-router/auto" | "vue-router/auto-routes") {
            return None;
        }
        let is_virtual = virtual_module.iter().any(|start| spec.starts_with(start));
        if is_virtual || spec.ends_with("/$types") {
            return Some(());
        }
        let aliases = names::aliased(self.root, self.files, self.app, file, spec);
        let found: Paths = aliases.iter().flat_map(|path| self.found(path)).collect();
        if !found.is_empty() {
            read.found.extend(found);
            return Some(());
        }
        if let Some(found) = self.packages.files(self.files, spec) {
            let is_found = !found.is_empty();
            read.found.extend(found);
            return is_found.then_some(());
        }
        if BUILT_IN
            .split(' ')
            .any(|one| spec.split('/').next() == Some(one))
        {
            return Some(());
        }
        if let Some(rest) = spec.strip_prefix('/') {
            let found = self.found(&join(self.app, rest));
            let found = if found.is_empty() {
                self.found(&join(&self.public, rest))
            } else {
                found
            };
            let is_found = !found.is_empty();
            read.found.extend(found);
            return is_found.then_some(());
        }
        self.resolver.script(file, spec, &mut read.found)
    }

    /// The file that a relative path names exactly, when it is there.
    fn beside(&self, file: &str, path: &str) -> Option<String> {
        let dir = Path::new(file).parent()?;
        local(dir, path).filter(|path| self.files.contains(path))
    }

    /// The files that a path from the root of the project can mean.
    fn found(&self, path: &str) -> Paths {
        relative(self.files, "_", &format!("./{path}")).unwrap_or_default()
    }

    /// An address in a style or in markup: a file of the app, a package, or one on a server.
    fn asset(&self, file: &str, value: &str, read: &mut Read) -> Option<()> {
        let path = value.split(['?', '#']).next()?;
        let is_remote = ["//", "data:", "about:", "blob:", "javascript:", "mailto:"]
            .iter()
            .any(|start| value.starts_with(start));
        if path.is_empty() || is_remote || value.contains("://") || value.contains('{') {
            return Some(());
        }
        if let Some(rest) = path.strip_prefix('/') {
            for dir in [self.app, &self.public] {
                let target = join(dir, rest);
                read.found.extend(self.files.get(&target).cloned());
            }
            return Some(());
        }
        let path = path.trim_start_matches('~');
        let near = if path.starts_with('.') {
            path.to_owned()
        } else {
            format!("./{path}")
        };
        match relative(self.files, file, &near) {
            Some(found) if !found.is_empty() => {
                read.found.extend(found);
                Some(())
            }
            _ => self.follow(file, path, read),
        }
    }

    /// A file that the parser cannot read in full may import each file whose name it holds.
    fn mentioned(&self, source: &str, is_style: bool) -> Paths {
        let is_held = |file: &&String| {
            let path = Path::new(file.as_str());
            let is_sheet = path
                .extension()
                .is_some_and(|ending| SHEETS.split(' ').any(|one| ending == one));
            // Sass names a part with no `_` and no ending, and an index file by its folder.
            let stem = path.file_stem().and_then(|stem| stem.to_str());
            let stem = match stem.map(|stem| stem.trim_start_matches('_')) {
                Some("index") => path.parent().and_then(Path::file_name)?.to_str(),
                stem => stem,
            };
            let name = path.file_name().and_then(|name| name.to_str());
            Some(
                name.is_some_and(|name| source.contains(name))
                    || is_style && is_sheet && stem.is_some_and(|stem| source.contains(stem)),
            )
        };
        let mut found: Paths = self
            .files
            .iter()
            .filter(|file| is_held(file) == Some(true))
            .cloned()
            .collect();
        for dir in self.packages.held_in(source).filter(|_| is_style) {
            let inside = self.files.iter().filter(|f| Path::new(f).starts_with(dir));
            found.extend(inside.cloned());
        }
        found
    }

    fn style(&self, file: &str, source: &str, is_css: bool, read: &mut Read) -> Option<()> {
        let lower = source.to_ascii_lowercase();
        let words = [
            "@import",
            "url(",
            "@use",
            "@forward",
            "@plugin",
            "@config",
            "@reference",
            "composes",
        ];
        if !words.iter().any(|word| lower.contains(word)) {
            return Some(());
        }
        let tree =
            design_parts::parse(source, &SupportLang::Css.get_ts_language()).filter(|_| is_css);
        let Some(tree) = tree.filter(|tree| !tree.root_node().has_error()) else {
            read.found.extend(self.mentioned(source, true));
            return Some(());
        };
        let text = |node: Node<'_>| source.get(node.byte_range());
        walk(tree.root_node(), &mut |node| {
            if !matches!(node.kind(), "string_value" | "plain_value") {
                return Some(());
            }
            let value = text(node)?;
            let value = literal(value).unwrap_or(value);
            let parent = node.parent()?;
            let is_loaded = match parent.kind() {
                "import_statement" => true,
                "arguments" => text(parent.parent()?.named_child(0)?)?.eq_ignore_ascii_case("url"),
                "at_rule" => {
                    let rule = text(parent)?;
                    ["@plugin", "@config", "@reference"]
                        .iter()
                        .any(|start| rule.starts_with(start))
                }
                "declaration" => {
                    node.kind() == "string_value" && text(parent.named_child(0)?)? == "composes"
                }
                _ => false,
            };
            if is_loaded {
                let is_read = self.asset(file, value, read);
                read.is_unknown |= is_read.is_none();
            }
            Some(())
        })
    }

    fn markup(&self, file: &str, source: &str, read: &mut Read) -> Option<()> {
        let text = |node: Node<'_>| source.get(node.byte_range());
        let tree = design_parts::parse(source, &SupportLang::Html.get_ts_language())?;
        let mut blocks = Vec::new();
        walk(tree.root_node(), &mut |node| {
            match node.kind() {
                "comment" => blocks.push(node.byte_range()),
                "script_element" | "style_element" => {
                    blocks.push(node.byte_range());
                    let start = text(node.named_child(0)?)?;
                    let body = node.named_child(1).filter(|body| body.kind() == "raw_text");
                    let Some(body) = body.and_then(text) else {
                        return Some(());
                    };
                    if node.kind() == "style_element" {
                        return self.style(file, body, !start.contains("lang="), read);
                    }
                    if start.contains("importmap") {
                        return None;
                    }
                    if !start.contains("json") {
                        let grammar = if start.contains("sx") {
                            "x.tsx"
                        } else {
                            "x.ts"
                        };
                        self.script(file, body, script_grammar(grammar), read)?;
                    }
                }
                "attribute" => {
                    let tag = text(node.parent()?.named_child(0)?)?;
                    let name = text(node.named_child(0)?)?;
                    let Some(value) = node.named_child(1).and_then(text) else {
                        return Some(());
                    };
                    let value = value.trim_matches(['\'', '"']);
                    if name == "style" {
                        let css = value.replace("&quot;", "\"").replace("&#39;", "'");
                        return self.style(file, &format!("a{{{css}}}"), true, read);
                    }
                    let loads = match name {
                        "src" => matches!(
                            tag,
                            "script"
                                | "img"
                                | "source"
                                | "audio"
                                | "video"
                                | "iframe"
                                | "embed"
                                | "track"
                                | "input"
                        ),
                        "href" => matches!(tag, "link" | "use" | "image" | "feImage"),
                        "data" => tag == "object",
                        "poster" => tag == "video",
                        "xlink:href" => true,
                        _ => false,
                    };
                    let values: Vec<&str> = match name {
                        _ if loads => vec![value],
                        "srcset" | "imagesrcset" => value
                            .split(',')
                            .filter_map(|one| one.split_whitespace().next())
                            .collect(),
                        _ => Vec::new(),
                    };
                    for value in values {
                        let is_read = self.asset(file, value, read);
                        read.is_unknown |= is_read.is_none();
                    }
                }
                _ => {}
            }
            Some(())
        })?;
        if tree.root_node().has_error() {
            read.found.extend(self.mentioned(source, false));
        }
        // A block or a late import that the parser did not take as one is not read.
        let lower = source.to_ascii_lowercase();
        let is_hidden = ["<script", "<style", "import("].iter().any(|word| {
            lower
                .match_indices(word)
                .any(|(at, _)| !blocks.iter().any(|block| block.contains(&at)))
        });
        (!is_hidden).then_some(())
    }

    fn markdown(&self, file: &str, source: &str, read: &mut Read) -> Option<()> {
        if file.ends_with(".mdx") && source.contains("import ") {
            return None;
        }
        let Some(rest) = source.strip_prefix("---") else {
            return Some(());
        };
        let (front, _) = rest.split_once("\n---")?;
        let front: Value = yaml_serde::from_str(front).ok()?;
        match front["layout"].as_str() {
            Some(layout) => self.follow(file, layout, read),
            None => Some(()),
        }
    }

    /// Whether a page with these files uses the file, or names it.
    fn ties(&self, used: &Used, file: &str) -> bool {
        let name = file.rsplit('/').next().unwrap_or(file);
        let address = self.address(file);
        used.files.contains(file)
            || used.files.iter().any(|one| {
                let is_text = one.ends_with(".md") || one.ends_with(".mdx");
                self.reads.get(one).is_some_and(|read| {
                    is_text && read.source.contains(name)
                        || address
                            .as_deref()
                            .is_some_and(|address| holds(&read.source, address))
                })
            })
    }

    /// The first changed file that a page with these files uses, or may use.
    fn hit(&self, used: &Used, changed: &Paths, folders: &[(String, String)]) -> Option<String> {
        let direct = changed.iter().find(|file| {
            used.reads_content && self.content.iter().any(|start| file.starts_with(start))
                || self.ties(used, file)
        });
        let shared = || {
            let inside = |dir: &str| used.files.iter().any(|one| Path::new(one).starts_with(dir));
            folders
                .iter()
                .find(|(dir, _)| inside(dir))
                .map(|(_, file)| file.clone())
        };
        direct.cloned().or_else(shared).or_else(|| {
            let unread = used.unknown.as_ref()?;
            let can_load = |file: &&String| {
                names::loadable(file)
                    && self
                        .packages
                        .near(self.app, &self.depended, &used.files, file)
                    && !self.is_apart(file)
            };
            let first = changed.iter().find(can_load)?;
            Some(format!("{first}: an import of {unread} cannot be read"))
        })
    }

    /// The address under which a server gives a file of the public folder.
    fn address(&self, file: &str) -> Option<String> {
        let rest = file.strip_prefix(&self.public)?.strip_prefix('/')?;
        Some(format!("/{rest}"))
    }
}

fn served(framework: Framework) -> &'static str {
    match framework {
        Framework::Svelte => "static",
        _ => "public",
    }
}

/// Whether a source holds an address as a whole word.
fn holds(source: &str, address: &str) -> bool {
    source.match_indices(address).any(|(at, _)| {
        let before = source.get(..at).and_then(|text| text.chars().next_back());
        let after = source
            .get(at + address.len()..)
            .and_then(|text| text.chars().next());
        before.is_some_and(|c| "\"'`(= ,".contains(c))
            && after.is_none_or(|c| "\"'`)?# ,>".contains(c))
    })
}

const MANIFEST_KEYS: &str = "dependencies devDependencies optionalDependencies peerDependencies overrides resolutions \
    pnpm workspaces browserslist postcss babel type imports exports main module";

/// The keys of a settings file that pages depend on. No key: each change of the file counts.
fn setting(name: &str) -> Option<&'static str> {
    if name == "package.json" {
        return Some(MANIFEST_KEYS);
    }
    if (name.starts_with("tsconfig") || name == "jsconfig.json") && name.ends_with(".json") {
        return Some("compilerOptions extends references");
    }
    let is_env = name.starts_with(".env")
        && ![".example", ".sample", ".template"]
            .iter()
            .any(|end| name.ends_with(end));
    let is_setting = is_env
        || APP_WIDE.split(' ').any(|one| one == name)
        || CONFIGS.split(' ').any(|config| name.starts_with(config))
        || name.starts_with(".babelrc.")
        || name.starts_with(".postcssrc.");
    is_setting.then_some("")
}

const OPTIONS: &str =
    "paths baseUrl jsx jsxImportSource jsxFactory jsxFragmentFactory experimentalDecorators";

fn part(keys: &str, bytes: Option<Vec<u8>>) -> Option<Vec<Value>> {
    let held = json(bytes)?;
    let part = |key: &str| {
        let mut value = held[key].clone();
        if key == "compilerOptions"
            && let Some(options) = value.as_object_mut()
        {
            options.retain(|key, _| OPTIONS.split(' ').any(|one| one == key));
        }
        value
    };
    Some(keys.split(' ').map(part).collect())
}

/// Whether a folder is a web app, and why its pages cannot be named. It takes no look at the change, so a package that is no web app costs nothing.
pub(crate) fn web_app(root: &Path, app: &str, files: &Paths) -> Option<Option<String>> {
    match framework(root, app, files) {
        Ok(framework) => (!pages(framework, app, files).entries.is_empty()).then_some(None),
        Err(reason) => (reason != NO_APP).then_some(Some(reason)),
    }
}

/// The words of an entry that builds and starts the app, read from its own `package.json`. None: nothing there says how it starts.
pub(crate) fn entry_words(root: &Path, app: &str, is_named: bool) -> Option<Vec<String>> {
    let manifest = json(git::read_project_file(root, &join(app, "package.json")))?;
    let named = dependencies(&manifest);
    let is_there = |name: &str| named.iter().any(|one| one == name);
    if ["expo", "react-native"].into_iter().any(is_there) {
        return None;
    }
    let script = |name: &str| manifest["scripts"][name].is_string();
    let config = ["js", "mjs", "ts", "cjs"]
        .iter()
        .find_map(|end| git::project_text(root, &join(app, &format!("next.config.{end}"))));
    let is_export = config.is_some_and(|text| {
        text.split_once("output:")
            .is_some_and(|(_, rest)| rest.trim_start().get(1..7) == Some("export"))
    });
    let start = if is_there("next") {
        let word = if is_export { "dev" } else { "start" };
        format!("next {word} --port {{port}}")
    } else if is_there("@react-router/dev") && script("start") {
        "bun run start".into()
    } else if let Some(tool) = ["astro", "vite"].into_iter().find(|name| is_there(name)) {
        format!("{tool} preview --host 127.0.0.1 --port {{port}}")
    } else if script("start") {
        "bun run start".into()
    } else {
        return None;
    };
    let mut words = Vec::new();
    if script("build") && !start.starts_with("next dev") {
        words.extend(["--build".to_owned(), "bun run build".to_owned()]);
    }
    words.extend([START.to_owned(), start]);
    if !is_named {
        words.extend(["--route".to_owned(), "/".to_owned()]);
    }
    Some(words)
}

/// The changed files that draw a screen of a native app.
pub(crate) fn native_screens<'a>(
    root: &Path,
    paths: impl Iterator<Item = &'a str>,
) -> Vec<&'a str> {
    let is_one = |path: &&str| {
        NATIVE_ENDINGS.split(' ').any(|end| path.ends_with(end))
            && !path.split('/').any(|part| has(TEST_FOLDERS, part))
            && git::read_project_file(root, path).is_some_and(|source| is_native(path, &source))
    };
    paths.filter(is_one).collect()
}

/// The files of the base, checked out one time for all apps of a run.
pub(crate) type Before = OnceCell<DetachedCheckout>;

/// What builds and starts the app: the scripts of its `package.json` that the words name, the files, and those that a named shell file names. `read` gives the text of a file.
fn starting(
    manifest: Option<&Value>,
    app: &str,
    files: &Paths,
    words: &[&str],
    read: &dyn Fn(&str) -> Option<String>,
) -> Starting {
    let is_apart = |c: char| c.is_whitespace() || "'\"`;&|()=,".contains(c);
    let split = |text: &str| -> Vec<String> {
        let words = text.split(is_apart).filter(|word| !word.is_empty());
        words.map(str::to_owned).collect()
    };
    let scripts = manifest.and_then(|held| held["scripts"].as_object());
    let mut found = Starting::default();
    let mut is_known = false;
    let mut pending: Vec<Vec<String>> = vec![words.iter().flat_map(|word| split(word)).collect()];
    while let Some(words) = pending.pop() {
        for (at, word) in words.iter().enumerate() {
            let before = at.checked_sub(1).map(|before| words[before].as_str());
            is_known |= has(KNOWN_STARTS, word);
            if has(ELSEWHERE, word) {
                found.unfollowed.get_or_insert_with(|| word.clone());
            }
            let name = match word.split_once(':') {
                Some((runner, name)) if has(RUNNERS, runner) => name,
                _ => word,
            };
            let own = [name.to_owned(), format!("pre{name}"), format!("post{name}")];
            for (script, text) in scripts.into_iter().flatten() {
                let is_named = own.contains(script)
                    || name
                        .split_once('*')
                        .is_some_and(|(start, _)| !start.is_empty() && script.starts_with(start));
                if let Some(text) = text.as_str().filter(|_| is_named)
                    && found
                        .scripts
                        .insert(script.clone(), text.to_owned())
                        .is_none()
                {
                    pending.push(split(text));
                }
            }
            let main = (word == "." && before.is_some_and(|before| has(RUNNERS, before)))
                .then(|| manifest?["main"].as_str().or(manifest?["module"].as_str()));
            let path = main.flatten().unwrap_or(word).trim_start_matches("./");
            if path.is_empty() || path == "." {
                continue;
            }
            let near = relative(files, &join(app, "package.json"), &format!("./{path}"));
            let near = near.unwrap_or_default();
            let ending = path.rsplit_once('.').map_or("", |(_, ending)| ending);
            let is_script = has(SCRIPTS, ending) || has(SHELLS, ending);
            if near.is_empty() && is_script && !path.starts_with('-') {
                found.unfollowed.get_or_insert_with(|| word.clone());
            }
            for file in near {
                let is_shell = before.is_some_and(|before| has(SHELLS, before))
                    || file
                        .rsplit_once('.')
                        .is_some_and(|(_, end)| has(SHELLS, end));
                is_known |= !file.ends_with(".json");
                if found.files.insert(file.clone())
                    && is_shell
                    && let Some(text) = read(&file)
                {
                    pending.push(split(&text));
                }
            }
        }
    }
    if !is_known && !words.is_empty() {
        found.unfollowed.get_or_insert_with(|| words.join(" "));
    }
    found
}

#[derive(Default)]
struct Starting {
    scripts: BTreeMap<String, String>,
    files: Paths,
    /// The first word that can start a program which no import of these files tells.
    unfollowed: Option<String>,
}

/// The pages of an app that the change since `base` can alter. `starts` are the words that build and start it.
pub fn owed(root: &Path, base: &str, app: &str, starts: &[&str]) -> Result<Owed, CheckError> {
    owed_since(root, base, app, [starts, starts], &Before::new())
}

/// As `owed`, with the words that start the app at the base and those at HEAD.
pub(crate) fn owed_since(
    root: &Path,
    base: &str,
    app: &str,
    starts: [&[&str]; 2],
    checkout: &Before,
) -> Result<Owed, CheckError> {
    let from = git::compared(root, base)?.from;
    owed_between(root, &from, app, starts, checkout)
}

/// The pages of an app that differ by a file between `from` itself and the files on the disk.
pub(crate) fn owed_between(
    root: &Path,
    from: &str,
    app: &str,
    [starts_before, starts]: [&[&str]; 2],
    checkout: &Before,
) -> Result<Owed, CheckError> {
    // A page can use a file outside the folder of the project, so the whole repository is read.
    let inside = git::prefix(root)?;
    let root = git::repository(root)?;
    let app = app.trim_start_matches("./").trim_matches('/');
    let app = if app == "." { "" } else { app };
    let app = &join(inside.trim_end_matches('/'), app);
    let app = app.trim_end_matches('/');
    if !root.join(app).is_dir() {
        return Err(CheckError(format!("the app folder {app} is not there")));
    }
    let changes = git::changes(&root, from)?;
    let mut owed = Owed::default();
    for change in &changes {
        if !NATIVE_ENDINGS
            .split(' ')
            .any(|end| change.path.ends_with(end))
        {
            continue;
        }
        let source = if change.deleted {
            git::file_at(&root, from, &change.path)?
        } else {
            git::read_project_file(&root, &change.path)
        };
        if source.is_none_or(|source| is_native(&change.path, &source)) {
            owed.not_judged.push(format!("{}: {NATIVE}", change.path));
        }
    }
    let mut changed: Paths = changes.iter().map(|change| change.path.clone()).collect();
    let is_script = |path: &&String| {
        let own = path.rsplit_once('.').map(|(_, own)| own);
        own.is_some_and(|own| SCRIPTS.split(' ').any(|end| own == end))
    };
    let scripts: Vec<String> = changed.iter().filter(is_script).cloned().collect();
    for (path, before) in git::texts_at(&root, from, &scripts)? {
        let now = git::read_project_file(&root, &path);
        if now.is_some_and(|now| format::is_same_code(&path, &before, &now)) {
            changed.remove(&path);
        }
    }
    let data = changed.iter().filter(|path| gives_data(app, path));
    owed.not_judged
        .extend(data.map(|path| format!("{path}: {DATA}")));
    let drawing = drawing(&root, from, changed.iter().map(String::as_str));
    let in_app = drawing.iter().find(|path| Path::new(path).starts_with(app));
    let files: Paths = git::tree_paths(&root, ".")?.into_iter().collect();
    // With no page to name, a change that is more than native code and text owes each page.
    let is_apart = changed.iter().all(|path| {
        is_of_tools(app, path)
            || path.ends_with(".md")
            || NATIVE_ENDINGS.split(' ').any(|end| path.ends_with(end))
    });
    let is_restarted = starts_before != starts;
    let is_apart = is_apart && !is_restarted;
    let (framework, unnamed) = match framework(&root, app, &files) {
        Ok(framework) => (framework, None),
        Err(reason) => {
            let start = start(&root, app, &files).filter(|_| !is_apart);
            let Some(start) = start else {
                owed.all = (!is_apart).then_some(reason);
                owed.drawn = in_app.cloned();
                return Ok(owed);
            };
            (Framework::Html, Some((start, reason)))
        }
    };
    let pages_of = |files: &Paths| match &unnamed {
        Some((start, _)) => start.pages(app, files),
        None => pages(framework, app, files),
    };
    let mut head = pages_of(&files);
    if head.entries.is_empty() {
        let is_native_app = files.contains(&join(app, "pubspec.yaml"));
        owed.all = (!is_apart && !is_native_app)
            .then(|| "no page is found in the app folder, so its pages are not known".into());
        return Ok(owed);
    }
    owed.every = head.entries.keys().cloned().collect();
    let old_files: Paths = git::files_at(&root, from, ".")?.into_iter().collect();
    let mut before = pages_of(&old_files);
    let is_old = |route: &&String| before.entries.contains_key(*route);
    owed.old = owed.every.iter().filter(is_old).cloned().collect();

    let manifest = join(app, "package.json");
    let new = json(git::read_project_file(&root, &manifest));
    let now = |path: &str| git::project_text(&root, path);
    let started = starting(new.as_ref(), app, &files, starts, &now);
    let unfollowed = started.unfollowed;
    head.wide.extend(started.files);
    let old = if changed.contains(&manifest) {
        json(git::file_at(&root, from, &manifest)?)
    } else {
        new
    };
    let then = |path: &str| {
        let text = git::file_at(&root, from, path).ok().flatten()?;
        String::from_utf8(text).ok()
    };
    let started_before = |files: &Paths| starting(old.as_ref(), app, files, starts_before, &then);
    let mut wide_cause = is_restarted.then(|| format!("{START}: other words than at the base"));
    wide_cause = wide_cause.or_else(|| {
        (started.scripts != started_before(&files).scripts)
            .then(|| format!("{manifest}: a script that builds or starts the app"))
    });
    // Settings of a folder around the app act on every page, those of a package on the pages that use it.
    let mut folders = Vec::new();
    for path in &changed {
        let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
        let Some(keys) = setting(name) else {
            continue;
        };
        if !keys.is_empty() {
            let before = part(keys, git::file_at(&root, from, path)?);
            if before.is_some() && before == part(keys, git::read_project_file(&root, path)) {
                continue;
            }
        }
        if Path::new(app).starts_with(dir) {
            wide_cause.get_or_insert_with(|| format!("{path}: a setting of the whole app"));
        } else {
            folders.push((dir.to_owned(), path.clone()));
        }
    }

    // A deleted file is used only by the state that still holds it.
    let mut states = vec![(root.clone(), files.clone(), head)];
    if changes.iter().any(|change| change.deleted) {
        let held = match checkout.get() {
            Some(held) => held,
            None => {
                let dir = git::temp_dir().join(format!(
                    "hard-eng-owed-{}-{}",
                    std::process::id(),
                    work::unique()
                ));
                let held = DetachedCheckout::unfiltered(&root, &dir, from)?;
                checkout.get_or_init(|| held)
            }
        };
        let old = held.path().to_owned();
        before.wide.extend(started_before(&old_files).files);
        states.push((old, old_files, before));
    }

    let served = join(app, served(framework));
    let public: Paths = changed
        .iter()
        .filter(|path| Path::new(path).starts_with(&served))
        .cloned()
        .collect();
    let mut because: BTreeMap<String, String> = BTreeMap::new();
    let mut unused: Paths = match &unfollowed {
        Some(_) => changed
            .iter()
            .filter(|path| can_serve(app, path))
            .cloned()
            .collect(),
        None => Paths::new(),
    };
    let can_show = |path: &&String| !is_of_tools(app, path) && !crate::verify::is_test_file(path);
    let mut loose: Paths = changed.iter().filter(can_show).cloned().collect();
    let mut tied = Paths::new();
    let mut serving = Paths::new();
    let layouts: Paths = match &unnamed {
        Some(_) => {
            let named = own_manifest(app, &files)
                .and_then(|path| json(git::read_project_file(&root, &path)))
                .map(|manifest| dependencies(&manifest))
                .unwrap_or_default();
            changed
                .iter()
                .filter(can_show)
                .filter(|path| wraps(&root, path, &named))
                .cloned()
                .collect()
        }
        None => Paths::new(),
    };
    let mut layout = None;
    for (at, files, pages) in &states {
        let mut tree = Tree::new(at, app, framework, files);
        let own;
        let pages = if matches!(unnamed, Some((Start::Folder, _))) {
            own = tree.without_tests(pages);
            &own
        } else {
            pages
        };
        let wide = tree.used(&pages.wide);
        owed.drawn = owed.drawn.or_else(|| tree.hit(&wide, &drawing, &[]));
        if let Some(file) = tree.hit(&wide, &changed, &[]) {
            wide_cause.get_or_insert_with(|| format!("{file}: it acts on every page"));
        }
        tied.extend(public.iter().filter(|file| tree.ties(&wide, file)).cloned());
        for (route, entries) in &pages.entries {
            if !owed.every.contains(route) {
                continue;
            }
            let used = tree.used(entries);
            tied.extend(public.iter().filter(|file| tree.ties(&used, file)).cloned());
            owed.drawn = owed.drawn.or_else(|| tree.hit(&used, &drawing, &[]));
            loose.retain(|file| !is_only_drawn(file) || !tree.ties(&used, file));
            unused.retain(|file| tree.hit(&used, &Paths::from([file.clone()]), &[]).is_none());
            if let Some(file) = tree.hit(&used, &changed, &folders) {
                because.entry(route.clone()).or_insert(file);
            }
            layout = layout.or_else(|| layouts.iter().find(|file| tree.ties(&used, file)).cloned());
        }
        let held = unused.iter().filter(|file| files.contains(*file));
        serving.extend(held.filter(|file| !tree.is_apart(file)).cloned());
    }
    if let Some(file) = public.difference(&tied).next() {
        wide_cause.get_or_insert_with(|| format!("{file}: no page names its address"));
    }

    if let Some((file, word)) = unused.intersection(&serving).next().zip(unfollowed) {
        wide_cause.get_or_insert_with(|| {
            format!("{file}: no page uses it, and what {word:?} starts cannot be followed")
        });
    }

    if let Some((_, reason)) = unnamed {
        let is_owed = wide_cause.is_some() || !because.is_empty();
        return Ok(Owed {
            all: is_owed.then_some(reason),
            drawn: in_app.cloned().filter(|_| is_owed),
            layout,
            not_judged: owed.not_judged,
            ..Owed::default()
        });
    }

    if let Some(cause) = &wide_cause {
        let file = cause.split(": ").next().unwrap_or(cause);
        for route in &owed.every {
            because.insert(route.clone(), file.to_owned());
        }
    }
    owed.all = wide_cause;
    owed.loose = loose.pop_first();
    owed.pages = because
        .into_iter()
        .map(|(route, because)| OwedPage {
            is_pattern: route.contains('['),
            route,
            because,
        })
        .collect();
    Ok(owed)
}
