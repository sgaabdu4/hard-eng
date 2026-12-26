//! The changed files of test folders of which no report can show a line: helpers of browser tests, which no job starts, and scripts that a test starts with Node.

use crate::graph::stem;
use crate::graph::{
    self, dependencies, join, literal, local, relative, script_grammar, script_spec,
};
use crate::tsc;
use crate::verify::is_test_file;
use crate::work::{Loaded, has_modules_folder};
use serde_json::Value;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const FOLDERS: [&str; 9] = [
    "test",
    "tests",
    "__tests__",
    "__mocks__",
    "__fixtures__",
    "e2e",
    "playwright",
    "spec",
    "specs",
];
/// In these folders the name of a folder is an address of the app.
const ROUTES: [&str; 4] = ["app", "pages", "routes", "api"];
const PAGES: [&str; 5] = [".vue", ".svelte", ".astro", ".html", ".mdx"];
/// Behind these words of a command stands a file that is loaded before the tests.
const LOADS: [&str; 4] = ["--preload", "--require", "--import", "-r"];
/// The fields of a manifest that hand a file to the users of the package.
const HANDED_OUT: [&str; 6] = ["main", "module", "browser", "exports", "imports", "bin"];

/// The files of `changed` in a test folder that no code of the product uses: first those that a browser test loads, then those that a test starts by their path.
pub(crate) fn found(loaded: &Loaded, changed: &BTreeSet<String>) -> [BTreeSet<String>; 2] {
    let wanted: Vec<&String> = changed
        .iter()
        .filter(|file| is_in_test_folder(loaded, file))
        .collect();
    let mut found = [BTreeSet::new(), BTreeSet::new()];
    if wanted.is_empty() {
        return found;
    }
    let users = Users::new(loaded);
    let [helpers, started] = &mut found;
    for file in wanted {
        let Some(seen) = users.only_tests(file) else {
            continue;
        };
        if loaded.names_playwright() && users.has_browser_test(&seen) {
            helpers.insert(file.clone());
        } else if !seen.iter().any(|one| is_test_file(one)) && users.is_named(&seen) {
            // A test that imports the file puts its lines into the report.
            started.insert(file.clone());
        }
    }
    found
}

/// `files` without those in a test folder that no code of the product uses. A package whose own folder has the name of one is
/// no such folder, because no test is asked for here.
pub(crate) fn without_test_scripts(loaded: &Loaded, files: &[String]) -> Vec<String> {
    let is_script = |file: &&String| inside(loaded, file).1 == Some(true);
    if !files.iter().any(|file| is_script(&file)) {
        return files.to_vec();
    }
    let users = Users::new(loaded);
    let is_product = |file: &&String| !is_script(file) || users.only_tests(file).is_none();
    files.iter().filter(is_product).cloned().collect()
}

fn is_in_test_folder(loaded: &Loaded, file: &str) -> bool {
    let (package, is_inside) = inside(loaded, file);
    let is_test_package = || package.split('/').any(is_test_name);
    is_inside.unwrap_or_else(is_test_package)
}

/// The package of the file, and whether the first folder below it with a known name is one of tests.
fn inside<'l>(loaded: &'l Loaded, file: &str) -> (&'l str, Option<bool>) {
    let package = graph::owner(loaded.head_packages.iter(), file).map_or("", String::as_str);
    let inside = file.strip_prefix(package).unwrap_or(file);
    (package, lies_with_tests(inside))
}

/// Whether the first folder of the path with a known name is one of tests, and no address of an app.
pub(crate) fn lies_with_tests(path: &str) -> Option<bool> {
    let folders = path.rsplit_once('/').map_or("", |(folders, _)| folders);
    let known = folders
        .split('/')
        .find(|part| is_test_name(part) || ROUTES.contains(part));
    known.map(|part| !ROUTES.contains(&part))
}

fn is_test_name(folder: &str) -> bool {
    FOLDERS.contains(&folder) || folder.ends_with("-e2e")
}

fn is_browser_config(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.starts_with("playwright.") && name.contains(".config.")
}

struct Script {
    text: String,
    /// What the file imports, read one time and only when a name in the text asks for it. The second part is false when an import cannot be read.
    imports: OnceCell<(Vec<String>, bool)>,
}

impl Script {
    fn new(text: String) -> Self {
        let imports = OnceCell::new();
        Self { text, imports }
    }

    fn imports(&self, file: &str) -> &(Vec<String>, bool) {
        let text = &self.text;
        let is_config = is_browser_config(file);
        self.imports.get_or_init(|| {
            let mut specs = Vec::new();
            let read = graph::visit(text, script_grammar(file), |node| {
                let named = if is_config && node.kind() == "string" {
                    text.get(node.byte_range()).map(literal)
                } else {
                    script_spec(text, node)
                }?;
                specs.extend(named.map(str::to_owned));
                Some(())
            });
            (specs, read.is_some())
        })
    }
}

struct Users<'a> {
    loaded: &'a Loaded,
    scripts: BTreeMap<&'a str, Script>,
    /// The users of each file that was asked for. Many helpers have the same ones.
    known: RefCell<BTreeMap<String, Vec<&'a str>>>,
    /// Whether Playwright runs each file that was asked for.
    played: RefCell<BTreeMap<String, bool>>,
    /// The packages that each folder may import from outside the project.
    foreign: RefCell<BTreeMap<String, Vec<String>>>,
    own: BTreeSet<String>,
    pages: Vec<String>,
    /// The folder of each manifest with the fields that hand files out.
    manifests: Vec<(&'a str, String)>,
    /// The folder of each manifest with each of its test scripts.
    test_scripts: Vec<(&'a str, String)>,
    /// The paths that tests and test scripts name, read one time and only when a script asks.
    named: OnceCell<BTreeSet<String>>,
}

impl<'a> Users<'a> {
    fn new(loaded: &'a Loaded) -> Self {
        let mut users = Self {
            loaded,
            scripts: BTreeMap::new(),
            known: RefCell::default(),
            played: RefCell::default(),
            foreign: RefCell::default(),
            own: BTreeSet::new(),
            pages: Vec::new(),
            manifests: Vec::new(),
            test_scripts: Vec::new(),
            named: OnceCell::new(),
        };
        for file in loaded
            .listed
            .iter()
            .filter(|file| !has_modules_folder(file))
        {
            if tsc::is_source(file) {
                users.scripts.extend(
                    loaded
                        .text(file)
                        .map(|text| (file.as_str(), Script::new(text))),
                );
            } else if PAGES.iter().any(|end| file.ends_with(end)) {
                users.pages.extend(loaded.text(file));
            } else if let Some(dir) = file.strip_suffix("package.json") {
                let text = loaded.text(file).unwrap_or_default();
                users
                    .manifests
                    .extend(handed_out(&text).map(|fields| (dir, fields)));
                let scripts = test_scripts(&text).into_iter();
                users.test_scripts.extend(scripts.map(|one| (dir, one)));
            }
        }
        for dir in &loaded.head_packages {
            let text = loaded.text(&join(dir, "package.json"));
            let manifest = text.and_then(|text| serde_json::from_str::<Value>(&text).ok());
            let name = manifest.and_then(|manifest| Some(manifest["name"].as_str()?.to_owned()));
            users.own.extend(name);
        }
        users
    }

    /// The helper and all that use it, up to the tests. `None`: the product uses it too.
    fn only_tests(&self, helper: &str) -> Option<BTreeSet<String>> {
        let mut seen = BTreeSet::from([helper.to_owned()]);
        let mut pending = vec![helper.to_owned()];
        while let Some(target) = pending.pop() {
            if is_browser_config(&target) || is_test_file(&target) {
                continue;
            }
            if self.is_handed_out(&target) {
                return None;
            }
            for file in self.users_of(&target) {
                if seen.contains(file) {
                    continue;
                }
                let is_test = is_test_file(file)
                    || is_browser_config(file)
                    || is_in_test_folder(self.loaded, file);
                if !is_test {
                    return None;
                }
                seen.insert(file.to_owned());
                pending.push(file.to_owned());
            }
        }
        Some(seen)
    }

    /// Whether a test or a test script names one of these files by its path, as it does to start it.
    fn is_named(&self, files: &BTreeSet<String>) -> bool {
        let named = self.named.get_or_init(|| self.named_paths());
        !files.is_disjoint(named)
    }

    fn named_paths(&self) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        for (file, script) in self.scripts.iter().filter(|(file, _)| is_test_file(file)) {
            let packages = self.loaded.head_packages.iter();
            let package = graph::owner(packages, file).map_or("", String::as_str);
            let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
            graph::visit(&script.text, script_grammar(file), |node| {
                if matches!(node.kind(), "string" | "template_string") {
                    for word in words(script.text.get(node.byte_range())?) {
                        let from = [
                            Some(""),
                            Some(package),
                            word.starts_with('.').then_some(folder),
                        ];
                        let paths = from.into_iter().flatten();
                        found.extend(paths.filter_map(|dir| local(Path::new(dir), word)));
                    }
                }
                Some(())
            });
        }
        for (dir, command) in &self.test_scripts {
            let mut before = "";
            found.extend(words(command).filter_map(|word| {
                let flag = std::mem::replace(&mut before, word);
                // The runner loads such a file itself, so its lines can be in the report.
                let path = (!LOADS.contains(&flag)).then(|| local(Path::new(dir), word));
                path.flatten()
            }));
        }
        found
    }

    fn has_browser_test(&self, files: &BTreeSet<String>) -> bool {
        if files.iter().any(|file| is_browser_config(file)) {
            return true;
        }
        let mut known = self.played.borrow_mut();
        let new: Vec<&String> = files
            .iter()
            .filter(|file| !known.contains_key(*file))
            .collect();
        let played = self.loaded.played(new.iter().copied());
        known.extend(
            new.into_iter()
                .map(|file| (file.clone(), played.contains(file))),
        );
        files.iter().any(|file| known.get(file) == Some(&true))
    }

    fn users_of(&self, target: &str) -> Vec<&'a str> {
        if let Some(users) = self.known.borrow().get(target) {
            return users.clone();
        }
        let all = self.scripts.iter();
        let users: Vec<&'a str> = all
            .filter(|(file, script)| self.uses(file, script, target))
            .map(|(file, _)| *file)
            .collect();
        self.known
            .borrow_mut()
            .insert(target.to_owned(), users.clone());
        users
    }

    fn is_handed_out(&self, target: &str) -> bool {
        let name = stem(target);
        let in_page = [
            format!("/{name}."),
            format!("/{name}\""),
            format!("/{name}'"),
        ];
        let folder = target.rsplit_once('/').map_or("", |(folder, _)| folder);
        self.pages
            .iter()
            .any(|text| in_page.iter().any(|one| text.contains(one)))
            || self.manifests.iter().any(|(dir, fields)| {
                let is_named = |path: &str| {
                    path.strip_prefix(dir)
                        .is_some_and(|path| !path.is_empty() && fields.contains(path))
                };
                is_named(target)
                    || Path::new(folder)
                        .ancestors()
                        .filter_map(Path::to_str)
                        .any(|folder| !folder.is_empty() && is_named(&format!("{folder}/*")))
            })
    }

    /// A name that an alias can turn into the target counts as its use, and so does an import that cannot be read.
    fn uses(&self, file: &str, script: &Script, target: &str) -> bool {
        let text = &script.text;
        let name = stem(target);
        let folder = target.rsplit_once('/').map_or("", |(folder, _)| folder);
        let folder = folder.rsplit('/').next().unwrap_or(folder);
        let is_index = name == "index";
        let is_folder = || [folder, "\".", "'."].iter().any(|one| text.contains(one));
        if !text.contains(name) && !(is_index && is_folder()) {
            return false;
        }
        let is_named = |spec: &str| {
            if spec.starts_with('.') {
                return relative(&self.loaded.listed, file, spec)
                    .is_some_and(|files| files.contains(target));
            }
            let mut parts = spec.rsplit('/');
            let last = parts.next().unwrap_or(spec);
            let last = if tsc::is_source(last) {
                stem(last)
            } else {
                last
            };
            let above = parts.next();
            let is_file = last == name && (parts.next().is_none() || above == Some(folder));
            (is_file || is_index && last == folder) && !self.is_package(file, spec)
        };
        let is_config = is_browser_config(file);
        let (specs, is_read) = script.imports(file);
        let mut specs = specs.iter();
        !is_read || specs.any(|spec| is_named(spec) || is_config && is_beside(file, spec, target))
    }

    /// Whether a manifest above the file asks for the package from outside the project.
    fn is_package(&self, file: &str, spec: &str) -> bool {
        spec.starts_with("node:")
            || spec.starts_with("bun:")
            || self.foreign_of(file).iter().any(|name| {
                let rest = spec.strip_prefix(name.as_str());
                rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })
    }

    fn foreign_of(&self, file: &str) -> Vec<String> {
        let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
        let mut known = self.foreign.borrow_mut();
        let names = known.entry(folder.to_owned()).or_insert_with(|| {
            Path::new(folder)
                .ancestors()
                .filter_map(Path::to_str)
                .flat_map(|dir| dependencies(&self.loaded.root, dir))
                .filter(|name| !self.own.contains(name))
                .collect()
        });
        names.clone()
    }
}

/// The settings name a file from their own folder, also with no dot before it.
fn is_beside(file: &str, spec: &str, target: &str) -> bool {
    let dir = Path::new(file).parent().unwrap_or(Path::new(""));
    local(dir, spec).is_some_and(|path| path == target)
}

fn handed_out(manifest: &str) -> Option<String> {
    let manifest: Value = serde_json::from_str(manifest).ok()?;
    let fields = HANDED_OUT.iter().filter_map(|field| manifest.get(field));
    let fields: Vec<String> = fields.map(ToString::to_string).collect();
    (!fields.is_empty()).then(|| fields.join(" "))
}

/// The parts of a command or of a text that can be a path.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || "\"'`(){}=,;&|<>".contains(c))
        .map(|word| word.trim_start_matches('/'))
        .filter(|word| !word.is_empty())
}

fn test_scripts(manifest: &str) -> Vec<String> {
    let manifest: Value = serde_json::from_str(manifest).unwrap_or_default();
    let scripts = manifest["scripts"].as_object().into_iter().flatten();
    scripts
        .filter(|(name, _)| name.starts_with("test"))
        .filter_map(|(_, command)| command.as_str().map(str::to_owned))
        .collect()
}
