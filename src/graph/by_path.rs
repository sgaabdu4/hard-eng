use super::join;
use crate::covered::project_path;
use crate::{git, tsc};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::rc::Rc;

/// Each package that names a file of another one by its path, with that other one.
pub(crate) type ByPath = BTreeSet<(String, String)>;

/// What stands after the `*` of a name, or none for a name without it, and the places that the name means.
type Entry = (Option<String>, Vec<String>);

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
    let mut folder = path;
    loop {
        if let Some(found) = dirs.get(folder) {
            return Some(found);
        }
        if folder.is_empty() {
            return None;
        }
        folder = folder_of(folder);
    }
}

/// The text from each quote to the next one of its kind on the line. A closing quote gives a text too.
fn quoted(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let quotes = text.match_indices(['"', '\'', '`']);
    quotes.filter_map(|(at, quote)| {
        let start = at + quote.len();
        let rest = text.get(start..)?;
        let end = rest.find(|c| c == '\n' || quote.starts_with(c))?;
        let is_closed = rest.get(end..)?.starts_with(quote);
        is_closed.then_some((start + end, rest.get(..end)?))
    })
}

/// A path in parts, such as `"..", "..", "one"`. `end` is the place of the closing quote of the first part.
fn parted(text: &str, end: usize) -> String {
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

/// The names that the settings files give to paths. Files that take them from one base file share them.
struct Settings<'a> {
    place: tsc::Place<'a>,
    by_layer: HashMap<(String, String), Rc<Aliases>>,
    /// Several settings files take their layers from the same file, which is read one time.
    texts: HashMap<String, Vec<u8>>,
}

impl Settings<'_> {
    fn aliases(&mut self, file: &str) -> Option<Rc<Aliases>> {
        let (root, texts) = (self.place.root, &mut self.texts);
        let mut bytes_of = |file: &str| {
            if let Some(text) = texts.get(file) {
                return Ok(text.clone());
            }
            let text = fs::read(root.join(file))?;
            texts.insert(file.to_owned(), text.clone());
            Ok(text)
        };
        let layers = tsc::layers_in(&self.place, file, &mut bytes_of).ok()?;
        let option = |name: &str| {
            let mut layers = layers.iter();
            layers.find_map(|(file, layer)| Some((file, layer.get("compilerOptions")?.get(name)?)))
        };
        let (from, entries) = option("paths")?;
        let base = option("baseUrl")
            .and_then(|(file, base)| project_path(folder_of(file), base.as_str()?));
        let base = base.unwrap_or_else(|| folder_of(from).to_owned());
        let entries = entries.as_object()?;
        let held = self.by_layer.entry((from.clone(), base));
        let new = |(_, base): &(String, String)| Rc::new(Aliases::of(base, entries));
        Some(held.or_insert_with_key(new).clone())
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
) -> ByPath {
    let dirs = packages.iter().copied().flatten().map(String::as_str);
    let dirs: HashSet<&str> = dirs.collect();
    if dirs.len() < 2 {
        return ByPath::new();
    }
    let prefix = tsc::prefix(root);
    let mut settings = Settings {
        place: tsc::Place {
            root,
            prefix: &prefix,
        },
        by_layer: HashMap::new(),
        texts: HashMap::new(),
    };
    let place = |file: &'_ str| holder(&dirs, file).map(str::to_owned);
    let mut held: BTreeMap<String, Vec<Rc<Aliases>>> = BTreeMap::new();
    for file in files.iter().filter(|file| tsc::is_settings(file)) {
        if let Some(aliases) = settings.aliases(file) {
            let dir = place(file).unwrap_or_else(|| folder_of(file).to_owned());
            held.entry(dir).or_default().push(aliases);
        }
    }
    let aliases_of = |dir: &str| {
        let mut folder = dir;
        while !files.contains(&join(folder, "tsconfig.json")) && !folder.is_empty() {
            folder = folder_of(folder);
        }
        let above = held.get(folder).filter(|_| folder != dir);
        let mut seen = HashSet::new();
        let lists = held.get(dir).into_iter().chain(above).flatten();
        let lists = lists.filter(|one| seen.insert(Rc::as_ptr(one)));
        lists.cloned().collect::<Vec<_>>()
    };
    let is_read = |file: &&String| {
        tsc::is_source(file) || tsc::is_settings(file) || file.ends_with("package.json")
    };
    let mut own: HashMap<String, Vec<Rc<Aliases>>> = HashMap::new();
    // A file that no package owns stands for itself, so a path through it still leads on.
    let mut edges: BTreeMap<Node, BTreeSet<Node>> = BTreeMap::new();
    for file in files.iter().filter(is_read) {
        let text = settings.texts.remove(file);
        let text = text.or_else(|| git::read_project_file(root, file));
        let Some(text) = text.and_then(|text| String::from_utf8(text).ok()) else {
            continue;
        };
        let package = place(file);
        let dir = package.as_deref().unwrap_or(folder_of(file));
        let aliases = own.entry(dir.to_owned()).or_insert_with(|| aliases_of(dir));
        let mut places = Vec::new();
        for (end, named) in quoted(&text) {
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
            for one in aliases.iter() {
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
    found
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Package(String),
    File(String),
}

#[cfg(test)]
mod tests {
    use super::{parted, quoted, stem};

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
}
