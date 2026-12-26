use super::join;
use crate::covered::project_path;
use crate::{git, tsc};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

/// Each package that names a file of another one by its path, with that other one.
pub(crate) type ByPath = BTreeSet<(String, String)>;

/// The `.json` files that were read, with their texts.
pub(crate) type Texts = HashMap<String, Option<String>>;

/// What stands after the `*` of a name, or none for a name without it, and the places that the name means.
type Entry = (Option<String>, Vec<String>);

/// Other kinds of file that can use a name of the settings.
const NAMING: [&str; 10] = [
    "vue", "svelte", "astro", "mdx", "css", "scss", "sass", "less", "pcss", "styl",
];

/// The modules that the compiler imports from a `jsxImportSource`.
const RUNTIMES: [&str; 2] = ["jsx-runtime", "jsx-dev-runtime"];

/// The names that the settings of one folder give: paths, and the modules of its JSX.
#[derive(Default)]
struct Given {
    aliases: Vec<Arc<Aliases>>,
    runtimes: BTreeSet<String>,
}

/// The `paths` of a settings file by what stands before the `*` of the name.
#[derive(Default)]
struct Aliases {
    entries: HashMap<String, Vec<Entry>>,
    lengths: BTreeSet<usize>,
}

fn folder_of(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The nearest package folder that holds the path.
fn holder<'a>(dirs: &HashSet<&'a str>, path: &str) -> Option<&'a str> {
    let longest = dirs.iter().map(|dir| dir.len()).max().unwrap_or_default();
    let mut folder = path;
    loop {
        // A long text with many slashes would else be hashed once for each of them.
        if let Some(found) = (folder.len() <= longest)
            .then(|| dirs.get(folder))
            .flatten()
        {
            return Some(found);
        }
        if folder.is_empty() {
            return None;
        }
        folder = folder_of(folder);
    }
}

/// The text from each quote to the next one of its kind on the line. A closing quote gives a text too.
pub(crate) fn quoted(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let quotes = text.match_indices(['"', '\'', '`']);
    quotes.filter_map(|(at, quote)| {
        let start = at + quote.len();
        let rest = text.get(start..)?;
        let end = rest.find(|c| c == '\n' || quote.starts_with(c))?;
        let is_closed = rest.get(end..)?.starts_with(quote);
        is_closed.then_some((start + end, rest.get(..end)?))
    })
}

/// The text from each place where a word starts, for a file that writes a name without quotes.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let ends = |c: char| c.is_whitespace() || "\"'`();,<>".contains(c);
    let mut before = ' ';
    text.char_indices().filter_map(move |(at, c)| {
        let is_start = (ends(before) || "~=[]{}:!|".contains(before)) && !ends(c);
        before = c;
        let word = text.get(at..).filter(|_| is_start)?.split(ends).next()?;
        Some((text.len(), word))
    })
}

fn runtimes(source: &str) -> impl Iterator<Item = String> {
    RUNTIMES
        .iter()
        .map(move |module| format!("{source}/{module}"))
}

/// A path in parts, such as `"..", "..", "one"`. `end` is the place of the closing quote of the first part.
pub(crate) fn parted(text: &str, end: usize) -> String {
    let mut path = String::from("..");
    let mut rest = text.get(end + 1..).unwrap_or_default();
    while let Some(next) = rest.trim_start().strip_prefix(',').map(str::trim_start) {
        let Some(quote) = next
            .chars()
            .next()
            .filter(|c| matches!(c, '"' | '\'' | '`'))
        else {
            break;
        };
        let Some((part, after)) = next.get(1..).and_then(|next| next.split_once(quote)) else {
            break;
        };
        path.push('/');
        path.push_str(part);
        rest = after;
    }
    path
}

impl Aliases {
    fn of(folder: &str, entries: &serde_json::Map<String, Value>) -> Self {
        let mut found = Self::default();
        for (name, places) in entries {
            let (before, after) = match name.split_once('*') {
                Some((before, after)) => (before, Some(after.to_owned())),
                None => (name.as_str(), None),
            };
            if before.is_empty() {
                continue;
            }
            let places = places.as_array().into_iter().flatten();
            let places = places.filter_map(Value::as_str);
            let places = places.map(|place| join(folder, place)).collect();
            found.lengths.insert(before.len());
            let held = found.entries.entry(before.to_owned()).or_default();
            held.push((after, places));
        }
        found
    }

    fn places(&self, named: &str, found: &mut Vec<String>) {
        for length in self.lengths.range(..=named.len()) {
            let Some((before, rest)) = named.split_at_checked(*length) else {
                continue;
            };
            for (after, places) in self.entries.get(before).into_iter().flatten() {
                let held = match after {
                    Some(after) => rest.strip_suffix(after.as_str()),
                    None => Some(rest).filter(|rest| rest.is_empty()),
                };
                let Some(held) = held else { continue };
                let places = places.iter().map(|place| place.replacen('*', held, 1));
                found.extend(places.filter_map(|place| project_path("", &place)));
            }
        }
    }
}

/// The object of a settings file, which may hold comments and trailing commas.
fn object(text: &str) -> Option<Map<String, Value>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    match jsonc_parser::parse_to_serde_value(text, &Default::default()) {
        Ok(Value::Object(object)) => Some(object),
        _ => None,
    }
}

fn option<'a>(config: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    config.get("compilerOptions")?.get(name)
}

/// The texts that lead on from a settings file. A list under `paths` is no use of what it lists,
/// and a root file stands for every package, so what it refers to is none of theirs.
fn leading(mut config: Map<String, Value>, is_owned: bool) -> Value {
    config.remove("exclude");
    config.remove("watchOptions");
    if !is_owned {
        config.remove("references");
    }
    let compiler = config.get_mut("compilerOptions");
    if let Some(paths) = compiler.and_then(|options| options.get_mut("paths"))
        && let Some(paths) = paths.as_object_mut()
    {
        // A name that starts with `*` is every bare import, which no list of names can follow.
        paths.retain(|name, _| name.starts_with('*'));
    }
    Value::Object(config)
}

/// The names that the settings files give to paths. Files that take them from one base file share them.
struct Settings<'a> {
    root: &'a Path,
    dirs: &'a HashSet<&'a str>,
    files: &'a BTreeSet<String>,
    by_layer: HashMap<(String, String), Arc<Aliases>>,
    /// Several settings files take their layers from the same file, which is read one time.
    texts: Texts,
    named: Option<HashMap<String, String>>,
}

/// What the settings files of each folder give.
struct Held(BTreeMap<String, Given>);

impl Held {
    /// What a file of the package `dir` can use.
    fn to(&self, dir: &str, files: &BTreeSet<String>) -> Given {
        let mut folder = dir;
        while !files.contains(&join(folder, "tsconfig.json")) && !folder.is_empty() {
            folder = folder_of(folder);
        }
        let above = self.0.get(folder).filter(|_| folder != dir);
        let mut seen = HashSet::new();
        let mut given = Given::default();
        for one in self.0.get(dir).into_iter().chain(above) {
            let new = one
                .aliases
                .iter()
                .filter(|one| seen.insert(Arc::as_ptr(one)));
            given.aliases.extend(new.cloned());
            given.runtimes.extend(one.runtimes.iter().cloned());
        }
        given
    }
}

/// The places that the names of settings files mean, for the scripts of each package.
pub(crate) struct Names(BTreeMap<String, Given>);

impl Names {
    pub(crate) fn of(
        root: &Path,
        packages: &BTreeSet<String>,
        files: &BTreeSet<String>,
        texts: Texts,
    ) -> Self {
        let dirs: HashSet<&str> = packages.iter().map(String::as_str).collect();
        let mut settings = Settings::new(root, &dirs, files);
        settings.texts = texts;
        let held = settings.held();
        let given = packages
            .iter()
            .map(|dir| (dir.clone(), held.to(dir, files)));
        Self(given.collect())
    }

    /// The places that `named` can mean in the package `dir`, with no ending when it has none.
    pub(crate) fn places(&self, dir: &str, named: &str) -> Vec<String> {
        let mut found = Vec::new();
        for one in self.0.get(dir).into_iter().flat_map(|given| &given.aliases) {
            one.places(named, &mut found);
        }
        found
    }
}

impl<'a> Settings<'a> {
    fn new(root: &'a Path, dirs: &'a HashSet<&'a str>, files: &'a BTreeSet<String>) -> Self {
        Self {
            root,
            dirs,
            files,
            by_layer: HashMap::new(),
            texts: HashMap::new(),
            named: None,
        }
    }

    fn held(&mut self) -> Held {
        let mut held: BTreeMap<String, Given> = BTreeMap::new();
        let files = self.files;
        for file in files.iter().filter(|file| tsc::is_settings(file)) {
            let dir = holder(self.dirs, file).unwrap_or_else(|| folder_of(file));
            self.give(file, held.entry(dir.to_owned()).or_default());
        }
        Held(held)
    }

    /// Only the texts of settings files and of `package.json` are kept, which all end in `.json`.
    fn text(&mut self, file: &str) -> Option<String> {
        let root = self.root;
        let read = || String::from_utf8(git::read_project_file(root, file)?).ok();
        if !file.ends_with(".json") {
            return read();
        }
        self.texts
            .entry(file.to_owned())
            .or_insert_with(read)
            .clone()
    }

    /// The settings files of the package of the project that a base names.
    fn of_package(&mut self, base: &str) -> Vec<String> {
        let parts = if base.starts_with('@') { 2 } else { 1 };
        let name: Vec<&str> = base.split('/').take(parts).collect();
        if self.named.is_none() {
            let mut named = HashMap::new();
            for dir in self.dirs {
                let manifest = self.text(&join(dir, "package.json"));
                let manifest = manifest.and_then(|text| object(&text));
                if let Some(name) = manifest.as_ref().and_then(|m| m.get("name")?.as_str()) {
                    named.insert(name.to_owned(), (*dir).to_owned());
                }
            }
            self.named = Some(named);
        }
        let dir = self
            .named
            .iter()
            .find_map(|named| named.get(&name.join("/")));
        let Some(dir) = dir else {
            return Vec::new();
        };
        let files = self.files.iter().filter(|file| file.ends_with(".json"));
        let held = files.filter(|file| holder(self.dirs, file) == Some(dir));
        let held = held.filter(|file| !file.ends_with("package.json"));
        held.cloned().collect()
    }

    /// The settings file and each one of the project that it extends.
    fn layers(&mut self, file: &str) -> Vec<(String, Map<String, Value>)> {
        let mut layers = Vec::new();
        let mut seen = HashSet::new();
        let mut queue = vec![file.to_owned()];
        while let Some(file) = queue.pop() {
            if !seen.insert(file.clone()) {
                continue;
            }
            let Some(config) = self.text(&file).and_then(|text| object(&text)) else {
                continue;
            };
            let bases = match config.get("extends") {
                Some(Value::Array(bases)) => bases.iter().collect(),
                base => base.into_iter().collect::<Vec<_>>(),
            };
            for base in bases.into_iter().filter_map(Value::as_str) {
                if !base.starts_with('.') {
                    queue.extend(self.of_package(base));
                    continue;
                }
                let Some(path) = project_path(folder_of(&file), base) else {
                    continue;
                };
                let with_ending = format!("{path}.json");
                let inside = join(&path, "tsconfig.json");
                let mut found = [path, with_ending, inside].into_iter();
                queue.extend(found.find(|path| self.text(path).is_some()));
            }
            layers.push((file, config));
        }
        layers
    }

    fn give(&mut self, file: &str, given: &mut Given) {
        let layers = self.layers(file);
        let sources = layers
            .iter()
            .filter_map(|(_, config)| option(config, "jsxImportSource")?.as_str());
        given.runtimes.extend(sources.flat_map(runtimes));
        let bases: Vec<String> = layers
            .iter()
            .filter_map(|(file, config)| {
                let base = option(config, "baseUrl")?.as_str()?;
                project_path(folder_of(file), base)
            })
            .collect();
        for (from, config) in &layers {
            let Some(entries) = option(config, "paths").and_then(Value::as_object) else {
                continue;
            };
            let own = [folder_of(from).to_owned()];
            let bases = if bases.is_empty() { &own[..] } else { &bases };
            for base in bases {
                let held = self.by_layer.entry((from.clone(), base.clone()));
                let new = || Arc::new(Aliases::of(base, entries));
                given.aliases.push(held.or_insert_with(new).clone());
            }
        }
    }
}

/// What a path means whatever ending it has, and whether it names the folder or its index file.
fn stem(path: &str) -> &str {
    let is_code = |(_, ending): &(&str, &str)| !ending.contains('/') && ending.len() < 5;
    let stem = path
        .rsplit_once('.')
        .filter(is_code)
        .map_or(path, |(stem, _)| stem);
    stem.strip_suffix("/index").unwrap_or(stem)
}

/// `packages` are those of the base and of the working tree.
pub(crate) fn by_path(
    root: &Path,
    packages: &[&BTreeSet<String>],
    files: &BTreeSet<String>,
) -> (ByPath, Texts) {
    let dirs = packages.iter().copied().flatten().map(String::as_str);
    let dirs: HashSet<&str> = dirs.collect();
    if dirs.len() < 2 {
        return (ByPath::new(), Texts::new());
    }
    let mut settings = Settings::new(root, &dirs, files);
    let place = |file: &'_ str| holder(&dirs, file).map(str::to_owned);
    let held = settings.held();
    let is_naming = |file: &str| {
        let ending = file.rsplit_once('.').map(|(_, ending)| ending);
        ending.is_some_and(|ending| NAMING.contains(&ending))
    };
    let has_no_ending = |file: &str| !file.rsplit('/').next().unwrap_or(file).contains('.');
    let is_read = |file: &&String| {
        tsc::is_source(file)
            || tsc::is_settings(file)
            || file.ends_with("package.json")
            || file.ends_with("bunfig.toml")
            || is_naming(file)
            || has_no_ending(file)
    };
    let mut own: HashMap<String, Given> = HashMap::new();
    // A file that no package owns stands for itself, so a path through it still leads on.
    let mut edges: BTreeMap<Node, BTreeSet<Node>> = BTreeMap::new();
    for file in files.iter().filter(is_read) {
        // Of a file with no ending only a link is read: it leads to its target as an import does.
        let text = if has_no_ending(file) {
            None
        } else {
            settings.text(file)
        };
        let text = text.or_else(|| {
            let target = fs::read_link(root.join(file)).ok()?;
            Some(format!("\"{}\"", target.to_str()?))
        });
        let Some(mut text) = text else {
            continue;
        };
        let package = place(file);
        let dir = package.as_deref().unwrap_or(folder_of(file));
        let given = own
            .entry(dir.to_owned())
            .or_insert_with(|| held.to(dir, files));
        // A settings file that cannot be parsed is read like a script, which picks more.
        if tsc::is_settings(file)
            && let Some(config) = object(&text)
        {
            text = format!("{:#}", leading(config, package.is_some()));
        }
        let mut places = Vec::new();
        let comments = text.split("@jsxImportSource").skip(1);
        let comments = comments.filter_map(|rest| rest.split_whitespace().next());
        let modules: Vec<String> = comments
            .flat_map(|source| runtimes(source.trim_end_matches("*/")))
            .chain(given.runtimes.iter().cloned())
            .collect();
        let modules = modules.iter().map(|module| (text.len(), module.as_str()));
        let bare = is_naming(file).then(|| words(&text)).into_iter().flatten();
        for (end, named) in quoted(&text).chain(bare).chain(modules) {
            if named == ".." {
                places.extend(project_path(folder_of(file), &parted(&text, end)));
            } else if named.starts_with('.')
                && (named.contains("../") || package.is_none() && named.starts_with("./"))
            {
                places.extend(project_path(folder_of(file), named));
            }
            // After a folder that the program finds at run time, such as `${import.meta.dir}/../two`.
            if let Some((_, rest)) = named.split_once("/../").filter(|_| !named.starts_with('.')) {
                places.extend(project_path(folder_of(file), &format!("../{rest}")));
            }
            // From the project root.
            if named.contains('/') && holder(&dirs, named).is_some() {
                places.push(named.to_owned());
            }
            for one in &given.aliases {
                one.places(named, &mut places);
            }
        }
        let node = |path: &str| match holder(&dirs, path) {
            Some(dir) => Node::Package(dir.to_owned()),
            None => Node::File(stem(path).to_owned()),
        };
        let from = node(file);
        let to: BTreeSet<Node> = places.iter().map(|path| node(path)).collect();
        edges.entry(from).or_default().extend(to);
    }
    let mut found = ByPath::new();
    for (from, to) in &edges {
        let Node::Package(package) = from else {
            continue;
        };
        let mut seen: BTreeSet<&Node> = BTreeSet::new();
        let mut queue: Vec<&Node> = to.iter().collect();
        while let Some(node) = queue.pop() {
            if !seen.insert(node) {
                continue;
            }
            match node {
                Node::Package(other) if other != package => {
                    found.insert((package.clone(), other.clone()));
                }
                Node::Package(_) => {}
                Node::File(_) => queue.extend(edges.get(node).into_iter().flatten()),
            }
        }
    }
    (found, settings.texts)
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Package(String),
    File(String),
}

#[cfg(test)]
mod tests {
    use super::{by_path, parted, quoted, stem};
    use crate::work::{CheckError, TempFolder, io};
    use std::collections::BTreeSet;
    use std::fs;
    use std::os::unix::fs::symlink;

    #[test]
    fn a_path_with_and_without_its_ending_is_one() {
        for path in ["tools/a", "tools/a.ts", "tools/a.js", "tools/a/index.mts"] {
            assert_eq!(stem(path), "tools/a");
        }
    }

    #[test]
    fn a_path_in_parts_is_read_as_one() {
        let text = "join(here, \"..\", '..', `two`, \"src\", name)";
        let found = quoted(text).find(|(_, named)| *named == "..");
        let path = found.map(|(end, _)| parted(text, end));
        assert_eq!(path.as_deref(), Some("../../two/src"));
        assert_eq!(parted("\"..\")", 3), "..");
    }

    #[test]
    fn a_link_and_a_test_setup_file_lead_into_the_other_package() -> Result<(), CheckError> {
        let place = TempFolder::create("hard-eng-by-path")?;
        let root = place.path();
        let packages: BTreeSet<String> = ["file", "folder", "setup", "other", "none"]
            .map(|one| format!("p/{one}"))
            .into();
        for package in &packages {
            fs::create_dir_all(root.join(package)).map_err(io)?;
        }
        fs::write(root.join("p/other/half.ts"), "").map_err(io)?;
        symlink("../other/half.ts", root.join("p/file/half.ts")).map_err(io)?;
        symlink("../other", root.join("p/folder/shared")).map_err(io)?;
        symlink("../README.md", root.join("p/none/README")).map_err(io)?;
        let preload = "[test]\npreload = [\"../other/half.ts\"]\n";
        fs::write(root.join("p/setup/bunfig.toml"), preload).map_err(io)?;
        let files = [
            "p/file/half.ts",
            "p/folder/shared",
            "p/none/README",
            "p/other/half.ts",
            "p/setup/bunfig.toml",
        ];
        let (found, _) = by_path(root, &[&packages], &files.map(str::to_owned).into());
        let from: Vec<&str> = found.iter().map(|(from, _)| from.as_str()).collect();
        assert_eq!(from, ["p/file", "p/folder", "p/setup"], "{found:?}");
        assert!(found.iter().all(|(_, to)| to == "p/other"), "{found:?}");
        Ok(())
    }
}
