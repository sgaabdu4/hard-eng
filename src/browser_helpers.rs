//! The changed helper files of browser tests. No job starts a browser test, so no report can show a line of such a file.

use crate::graph::{
    self, dependencies, join, literal, local, relative, script_grammar, script_spec,
};
use crate::verify::is_test_file;
use crate::work::{Loaded, has_modules_folder};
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
/// The fields of a manifest that hand a file to the users of the package.
const HANDED_OUT: [&str; 6] = ["main", "module", "browser", "exports", "imports", "bin"];

/// The files of `changed` in a test folder that a browser test loads and no code of the product.
pub(crate) fn found(loaded: &Loaded, changed: &BTreeSet<String>) -> BTreeSet<String> {
    let wanted: Vec<&String> = changed
        .iter()
        .filter(|file| is_in_test_folder(loaded, file))
        .collect();
    if wanted.is_empty() || !loaded.names_playwright() {
        return BTreeSet::new();
    }
    let users = Users::new(loaded);
    wanted
        .into_iter()
        .filter(|file| users.are_only_tests(file))
        .cloned()
        .collect()
}

fn is_in_test_folder(loaded: &Loaded, file: &str) -> bool {
    let package = graph::owner(loaded.head_packages.iter(), file).map_or("", String::as_str);
    let inside = file.strip_prefix(package).unwrap_or(file);
    let folders = inside.rsplit_once('/').map_or("", |(folders, _)| folders);
    let first = folders
        .split('/')
        .find(|part| FOLDERS.contains(part) || part.ends_with("-e2e") || ROUTES.contains(part));
    let is_test_package = || {
        let mut parts = package.split('/');
        parts.any(|part| FOLDERS.contains(&part) || part.ends_with("-e2e"))
    };
    first.map_or_else(is_test_package, |part| !ROUTES.contains(&part))
}

fn is_browser_config(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.starts_with("playwright.") && name.contains(".config.")
}

fn stem(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

struct Users<'a> {
    loaded: &'a Loaded,
    scripts: BTreeMap<&'a str, String>,
    pages: Vec<String>,
    /// The folder of each manifest with the fields that hand files out.
    manifests: Vec<(&'a str, String)>,
}

impl<'a> Users<'a> {
    fn new(loaded: &'a Loaded) -> Self {
        let mut users = Self {
            loaded,
            scripts: BTreeMap::new(),
            pages: Vec::new(),
            manifests: Vec::new(),
        };
        for file in loaded
            .listed
            .iter()
            .filter(|file| !has_modules_folder(file))
        {
            if graph::is_script(file) {
                users
                    .scripts
                    .extend(loaded.text(file).map(|text| (file.as_str(), text)));
            } else if PAGES.iter().any(|end| file.ends_with(end)) {
                users.pages.extend(loaded.text(file));
            } else if let Some(dir) = file.strip_suffix("package.json") {
                let fields = loaded.text(file).and_then(|text| handed_out(&text));
                users.manifests.extend(fields.map(|fields| (dir, fields)));
            }
        }
        users
    }

    /// Follows the imports from the helper up to the tests. A user outside the tests ends it.
    fn are_only_tests(&self, helper: &str) -> bool {
        let mut seen = BTreeSet::from([helper.to_owned()]);
        let mut pending = vec![helper.to_owned()];
        let mut has_config = false;
        while let Some(target) = pending.pop() {
            if is_browser_config(&target) {
                has_config = true;
                continue;
            }
            if is_test_file(&target) {
                continue;
            }
            if self.is_handed_out(&target) {
                return false;
            }
            for (&file, text) in &self.scripts {
                if seen.contains(file) || !self.uses(file, text, &target) {
                    continue;
                }
                let is_test = is_test_file(file)
                    || is_browser_config(file)
                    || is_in_test_folder(self.loaded, file);
                if !is_test {
                    return false;
                }
                seen.insert(file.to_owned());
                pending.push(file.to_owned());
            }
        }
        has_config || !self.loaded.played(seen.iter()).is_empty()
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
    fn uses(&self, file: &str, text: &str, target: &str) -> bool {
        let name = stem(target);
        let folder = target.rsplit_once('/').map_or("", |(folder, _)| folder);
        let folder = folder.rsplit('/').next().unwrap_or(folder);
        let is_index = name == "index";
        if !text.contains(name) && !(is_index && (text.contains(folder) || text.contains("\"."))) {
            return false;
        }
        let is_named = |spec: &str| {
            if spec.starts_with('.') {
                return relative(&self.loaded.listed, file, spec)
                    .is_some_and(|files| files.contains(target));
            }
            let mut parts = spec.rsplit('/');
            let last = parts.next().unwrap_or(spec);
            let last = if graph::is_script(last) {
                stem(last)
            } else {
                last
            };
            let above = parts.next();
            let is_file = last == name && (parts.next().is_none() || above == Some(folder));
            (is_file || is_index && last == folder) && !self.is_package(file, spec)
        };
        let is_config = is_browser_config(file);
        let mut is_found = false;
        let read = graph::visit(text, script_grammar(file), |node| {
            let named = if is_config && node.kind() == "string" {
                text.get(node.byte_range()).map(literal)
            } else {
                script_spec(text, node)
            }?;
            is_found |= named
                .is_some_and(|spec| is_named(spec) || is_config && is_beside(file, spec, target));
            Some(())
        });
        is_found || read.is_none()
    }

    /// Whether a manifest above the file asks for the package from outside the project.
    fn is_package(&self, file: &str, spec: &str) -> bool {
        let own = |name: &str| {
            self.loaded.head_packages.iter().any(|dir| {
                let text = self.loaded.text(&join(dir, "package.json"));
                text.and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
                    .is_some_and(|manifest| manifest["name"] == name)
            })
        };
        spec.starts_with("node:")
            || spec.starts_with("bun:")
            || Path::new(file)
                .ancestors()
                .skip(1)
                .filter_map(Path::to_str)
                .flat_map(|dir| dependencies(&self.loaded.root, dir))
                .any(|name| {
                    let rest = spec.strip_prefix(name.as_str());
                    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/')) && !own(&name)
                })
    }
}

/// The settings name a file from their own folder, also with no dot before it.
fn is_beside(file: &str, spec: &str, target: &str) -> bool {
    let dir = Path::new(file).parent().unwrap_or(Path::new(""));
    local(dir, spec).is_some_and(|path| path == target)
}

fn handed_out(manifest: &str) -> Option<String> {
    let manifest: serde_json::Value = serde_json::from_str(manifest).ok()?;
    let fields = HANDED_OUT.iter().filter_map(|field| manifest.get(field));
    let fields: Vec<String> = fields.map(ToString::to_string).collect();
    (!fields.is_empty()).then(|| fields.join(" "))
}
