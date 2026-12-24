//! The parts of the design library at one state, and what a change does to them.

use crate::approval::is_hidden;
use crate::design_parts::{self as parts, Lang};
use crate::project::Screens;
use crate::tools::sha256_hex;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const RULES_FILE: &str = "DESIGN.md";

/// Each file with its text, or with nothing when it is no regular text file.
pub(crate) type Files = Vec<(String, Option<String>)>;

pub(crate) fn under(folders: &[String], path: &str) -> bool {
    folders.iter().any(|folder| {
        path.strip_prefix(folder.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
    })
}

pub(crate) struct Entry {
    /// The files that declare the part, without the ending of a platform.
    declared: BTreeSet<String>,
    pub file: String,
    line: u32,
    use_line: String,
}

impl Entry {
    fn files(&self) -> BTreeSet<String> {
        if self.declared.is_empty() {
            BTreeSet::from([without_platform(&self.file)])
        } else {
            self.declared.clone()
        }
    }
}

/// The parts of the library folders at one state.
#[derive(Default)]
pub(crate) struct Library {
    pub parts: BTreeMap<(Lang, String), Entry>,
    pub unread: BTreeMap<String, &'static str>,
    /// The lists of variants, by their file and the constant that holds each.
    variants: BTreeMap<(String, String), (BTreeSet<String>, u32)>,
    /// The digest of the text of each file, without the ending of a platform.
    texts: BTreeMap<String, String>,
}

/// `Button.native.tsx` and `Button.tsx` are one part on two platforms.
fn without_platform(path: &str) -> String {
    let (stem, end) = path.rsplit_once('.').unwrap_or((path, ""));
    let platforms = [".web", ".native", ".ios", ".android", ".server", ".client"];
    let stem = platforms
        .iter()
        .find_map(|platform| stem.strip_suffix(platform))
        .unwrap_or(stem);
    format!("{stem}.{end}")
}

/// The files that a relative import can mean.
fn beside(file: &str, spec: &str) -> Option<Vec<String>> {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in spec.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    let path = parts.join("/");
    let endings = ["tsx", "ts", "jsx", "js"];
    let mut found = vec![path.clone()];
    found.extend(endings.iter().map(|end| format!("{path}.{end}")));
    found.extend(endings.iter().map(|end| format!("{path}/index.{end}")));
    Some(found)
}

/// What a file of the library hands out.
struct Given {
    names: BTreeSet<String>,
    has_default: bool,
    stars: Vec<String>,
}

const MOST_STEPS: u8 = 8;

/// Whether the file that an import of `file` names gives a part under this name.
fn gives(all: &BTreeMap<&str, Given>, file: &str, spec: &str, name: &str, steps: u8) -> bool {
    if !spec.starts_with('.') || steps > MOST_STEPS {
        return false;
    }
    let named = beside(file, spec).unwrap_or_default();
    let found = named
        .iter()
        .find_map(|one| Some((one, all.get(one.as_str())?)));
    found.is_some_and(|(at, given)| {
        let is_own = match name {
            "default" => given.has_default,
            "*" => !given.names.is_empty(),
            name => given.names.contains(name),
        };
        is_own
            || name != "default"
                && given
                    .stars
                    .iter()
                    .any(|star| gives(all, at, star, name, steps + 1))
    })
}

impl Library {
    fn add(&mut self, file: &str, part: parts::Part) {
        let key = (part.lang, part.name);
        let entry = self.parts.entry(key).or_insert_with(|| Entry {
            declared: BTreeSet::new(),
            file: file.to_owned(),
            line: part.line,
            use_line: part.use_line.clone(),
        });
        if part.is_declared {
            if entry.declared.is_empty() {
                entry.file = file.to_owned();
                entry.line = part.line;
                entry.use_line = part.use_line;
            }
            entry.declared.insert(without_platform(file));
        }
    }

    /// `other` reads a file outside the library that a `export * from` line names.
    pub(crate) fn read(
        folders: &[String],
        files: &[(String, Option<String>)],
        other: &dyn Fn(&str) -> Option<String>,
    ) -> Library {
        let mut library = Library::default();
        let mut reads = Vec::new();
        let mut handed = BTreeMap::new();
        for (file, text) in files {
            let Some(text) = text else {
                if parts::read(file, "").is_some() {
                    library
                        .unread
                        .insert(file.clone(), "not read, because it is no regular text file");
                }
                continue;
            };
            let Some(read) = parts::read(file, text) else {
                continue;
            };
            let given = Given {
                names: read.parts.iter().map(|part| part.name.clone()).collect(),
                has_default: read.has_default,
                stars: read.stars.clone(),
            };
            handed.insert(file.as_str(), given);
            reads.push((file, text, read));
        }
        // A name for a part that another file of the library gives is no part of its own.
        let is_other_name = |file: &str, part: &parts::Part| {
            let from = part.from.as_ref();
            from.is_some_and(|from| gives(&handed, file, &from.spec, &from.name, 0))
        };
        for (file, text, read) in reads {
            if let Some(why) = read.unread {
                library.unread.insert(file.clone(), why);
            }
            for (name, list) in read.variants {
                library.variants.insert((file.clone(), name), list);
            }
            let digest = sha256_hex(text.as_bytes());
            library.texts.insert(without_platform(file), digest);
            for part in read.parts {
                if !is_other_name(file, &part) {
                    library.add(file, part);
                }
            }
            for spec in read.stars {
                let relative = spec.starts_with('.').then(|| beside(file, &spec)).flatten();
                let Some(candidates) = relative else {
                    let why = "not read in full, because it hands on all names of a package";
                    library.unread.insert(file.clone(), why);
                    continue;
                };
                if candidates.iter().any(|one| under(folders, one)) {
                    continue;
                }
                let found = candidates
                    .iter()
                    .find_map(|one| Some((one, parts::read(one, &other(one)?)?)));
                match found {
                    Some((from, read)) => {
                        for mut part in read.parts {
                            part.is_declared = false;
                            library.add(from, part);
                        }
                    }
                    None => {
                        let why = "not read in full, because a file that it hands on is not found";
                        library.unread.insert(file.clone(), why);
                    }
                }
            }
        }
        library
    }

    /// Whether some part or unread file stands below the folder.
    fn holds(&self, folder: &str) -> bool {
        let folder = [folder.to_owned()];
        let mut files = self.parts.values().flat_map(Entry::files);
        files.any(|file| under(&folder, &file)) || self.unread.keys().any(|one| under(&folder, one))
    }

    /// What stands for the part in one question: its file, or the highest folder that only one of both states has.
    fn component(&self, folders: &[String], file: &str) -> String {
        let root = folder_of(folders, file);
        let mut at = root.clone();
        let rest = file
            .strip_prefix(&root)
            .unwrap_or_default()
            .trim_start_matches('/');
        let mut steps: Vec<&str> = rest.split('/').collect();
        steps.pop();
        for step in steps {
            at = format!("{at}/{step}");
            if !self.holds(&at) {
                return at;
            }
        }
        file.to_owned()
    }

    fn digest_of<'a>(&self, files: impl Iterator<Item = &'a String>) -> String {
        let files: BTreeSet<&String> = files.collect();
        let texts = files.into_iter().filter_map(|file| self.texts.get(file));
        sha256_hex(
            texts
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join("\n")
                .as_bytes(),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum What {
    Added,
    Removed,
    Variant,
    Folder,
    /// A folder whose pages are no longer judged.
    Pages,
    Rules,
}

impl What {
    pub(crate) fn words(self) -> &'static str {
        match self {
            What::Added => "new part",
            What::Removed => "removal of the part",
            What::Variant => "new variant of the part",
            What::Folder => "new library folder",
            What::Pages => "end of the check of the pages in",
            What::Rules => "change of the design rules in",
        }
    }
}

/// One name of a change: a part with its file, or a variant with the file of its list.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Item {
    pub name: String,
    pub file: String,
    /// The files that declare a part of this name after the change.
    pub now_in: BTreeSet<String>,
    /// The library folder of the file.
    pub folder: String,
}

/// One change of the library that needs the person's yes.
#[derive(Clone)]
pub(crate) struct Delta {
    pub what: What,
    /// The part that names the component, the folder, or the file of the rules.
    pub lead: String,
    pub items: Vec<Item>,
    /// The file, or the folder of a component with more files.
    pub place: String,
    pub file: String,
    pub line: Option<u32>,
    pub closest: Option<Nearest>,
    /// The variants that the list has at the base, or both digests of the design rules.
    pub more: String,
    /// The digest of the files that hold the change.
    pub text: String,
}

/// An existing part, as a finding and a question name it.
#[derive(Clone)]
pub(crate) struct Nearest {
    name: String,
    file: String,
    use_line: String,
}

/// The most signs of a comment in a question.
const MOST_USE: usize = 200;

impl Nearest {
    fn of(name: &str, entry: &Entry) -> Nearest {
        // `hard-eng ask` takes no sign that a person cannot see.
        let seen = entry.use_line.chars().map(|sign| match sign {
            sign if sign.is_whitespace() || sign.is_control() => ' ',
            sign if is_hidden(sign) => ' ',
            sign => sign,
        });
        let words: String = seen.collect();
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        Nearest {
            name: name.to_owned(),
            file: entry.file.clone(),
            use_line: words.chars().take(MOST_USE).collect(),
        }
    }

    pub(crate) fn shown(&self) -> String {
        let (name, file) = (&self.name, &self.file);
        if self.use_line.is_empty() {
            format!("{name} ({file})")
        } else {
            format!("{name} ({file}: {})", self.use_line)
        }
    }
}

/// The words of a name such as `PromoSpinner` or `promo_spinner`.
pub(crate) fn words_of(name: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut before = ' ';
    for letter in name.chars() {
        if !letter.is_alphanumeric() {
            before = ' ';
            continue;
        }
        let is_new = before == ' ' || letter.is_uppercase() && before.is_lowercase();
        match words.last_mut() {
            Some(word) if !is_new => word.extend(letter.to_lowercase()),
            _ => words.push(letter.to_lowercase().collect()),
        }
        before = letter;
    }
    words
}

fn closest(library: &Library, lang: Lang, name: &str) -> Option<Nearest> {
    let words = words_of(name);
    let score = |(other_lang, other): &(Lang, String)| {
        let shared = words_of(other)
            .iter()
            .filter(|word| words.contains(word))
            .count();
        let (one, two) = (name.to_lowercase(), other.to_lowercase());
        let letters = similar::TextDiff::from_chars(one.as_str(), two.as_str()).ratio();
        (*other_lang == lang, shared, (letters * 1000.0) as u32)
    };
    let others = library.parts.iter().filter(|((_, other), _)| other != name);
    others
        .max_by_key(|(key, _)| score(key))
        .map(|((_, other), entry)| Nearest::of(other, entry))
}

fn folder_of(folders: &[String], file: &str) -> String {
    let found = folders
        .iter()
        .find(|folder| under(std::slice::from_ref(folder), file));
    found.cloned().unwrap_or_else(|| {
        file.rsplit_once('/')
            .map_or(String::new(), |(folder, _)| folder.to_owned())
    })
}

/// The name that stands for a component: the one of its file or folder, or the shortest.
pub(crate) fn lead_of(place: &str, items: &[Item]) -> String {
    let own = parts::file_name_of(place).to_lowercase();
    let names = items.iter().map(|item| &item.name);
    names
        .min_by_key(|name| (name.to_lowercase() != own, name.len(), *name))
        .cloned()
        .unwrap_or_default()
}

fn folder_delta(what: What, folder: &str) -> Delta {
    Delta {
        what,
        lead: folder.to_owned(),
        items: vec![Item {
            name: folder.to_owned(),
            file: folder.to_owned(),
            now_in: BTreeSet::new(),
            folder: folder.to_owned(),
        }],
        place: folder.to_owned(),
        file: folder.to_owned(),
        line: None,
        closest: None,
        more: String::new(),
        text: sha256_hex(folder.as_bytes()),
    }
}

/// The changes of the parts. The base is read in the folders of both states, so an old part in a new library folder is no new part.
pub(crate) fn deltas(base: &Screens, head: &Screens, old: &Library, new: &Library) -> Vec<Delta> {
    let mut found = Vec::new();
    for folder in &head.library {
        if !base.library.contains(folder) && !under(&base.library, folder) {
            found.push(folder_delta(What::Folder, folder));
        }
    }
    let mut added = Vec::new();
    for (key, entry) in &new.parts {
        let before = old.parts.get(key);
        if before.is_none() && old.unread.contains_key(&entry.file) {
            continue;
        }
        let now_in = entry.files();
        let known = before.map(|old| old.declared.clone()).unwrap_or_default();
        let fresh: Vec<&String> = now_in
            .iter()
            .filter(|file| !known.contains(*file))
            .collect();
        let count = match before {
            None => fresh.len(),
            Some(_) => entry.declared.len().saturating_sub(known.len().max(1)),
        };
        for file in fresh.into_iter().take(count) {
            let item = Item {
                name: key.1.clone(),
                file: file.clone(),
                now_in: now_in.clone(),
                folder: folder_of(&head.library, file),
            };
            added.push((key, item));
        }
    }
    found.extend(components(What::Added, &head.library, added, new, old));
    let mut removed = Vec::new();
    for (key, entry) in &old.parts {
        let is_new_folder = under(&head.library, &entry.file) && !under(&base.library, &entry.file);
        if new.parts.contains_key(key) || new.unread.contains_key(&entry.file) || is_new_folder {
            continue;
        }
        let item = |file: String| Item {
            name: key.1.clone(),
            folder: folder_of(&base.library, &file),
            file,
            now_in: BTreeSet::new(),
        };
        removed.extend(entry.files().into_iter().map(|file| (key, item(file))));
    }
    found.extend(components(What::Removed, &base.library, removed, old, new));
    found.extend(new_variants(&head.library, old, new));
    found
}

/// One change for all parts of one file, or of one folder that the other state does not have.
fn components(
    what: What,
    folders: &[String],
    items: Vec<(&(Lang, String), Item)>,
    own: &Library,
    other: &Library,
) -> Vec<Delta> {
    let mut groups: Vec<((Lang, String), Vec<Item>)> = Vec::new();
    for ((lang, _), item) in items {
        let place = (*lang, other.component(folders, &item.file));
        match groups.iter_mut().find(|(known, _)| *known == place) {
            Some((_, items)) => items.push(item),
            None => groups.push((place, vec![item])),
        }
    }
    let delta = |((lang, place), items): ((Lang, String), Vec<Item>)| {
        let lead = lead_of(&place, &items);
        let key = (lang, lead.clone());
        let first = items.iter().find(|item| item.name == lead);
        let file = first.map_or_else(|| place.clone(), |item| item.file.clone());
        let entry = own.parts.get(&key);
        let entry = entry.filter(|entry| without_platform(&entry.file) == file);
        let line = entry.filter(|_| what == What::Added).map(|it| it.line);
        // A second part of a name is closest to the first one.
        let second = other.parts.get(&key).map(|old| Nearest::of(&lead, old));
        Delta {
            what,
            closest: second.or_else(|| closest(other, lang, &lead)),
            file: entry.map_or(file, |entry| entry.file.clone()),
            line,
            more: String::new(),
            text: own.digest_of(items.iter().map(|item| &item.file)),
            lead,
            items,
            place,
        }
    };
    groups.into_iter().map(delta).collect()
}

/// The variants that a list gains over the base. A list that moved or got another name is found again.
fn new_variants(folders: &[String], old: &Library, new: &Library) -> Vec<Delta> {
    let gone = |key: &(String, String)| !new.variants.contains_key(key);
    let gained = new.variants.iter().filter_map(|(key, (now, line))| {
        let (file, name) = key;
        let moved = || {
            let left = old.variants.iter().filter(|(key, _)| gone(key));
            let shared = |(own, (list, _)): &(&(String, String), &(BTreeSet<String>, u32))| {
                (
                    own.1 == *name,
                    own.0 == *file,
                    list.intersection(now).count(),
                )
            };
            left.filter(|one| shared(one).2 > 0).max_by_key(shared)
        };
        // A part with no written variants at the base only gets a list of what it does.
        let before = old.variants.get(key).or_else(|| Some(moved()?.1))?;
        let lead = owner_of(new, file, name);
        let is_old =
            old.variants.contains_key(key) || old.parts.keys().any(|(_, own)| *own == lead);
        let new_ones: Vec<&String> = now.difference(&before.0).collect();
        if new_ones.is_empty() || !is_old {
            return None;
        }
        let own = without_platform(file);
        let items = new_ones.into_iter().map(|name| Item {
            name: name.clone(),
            file: own.clone(),
            now_in: BTreeSet::from([own.clone()]),
            folder: folder_of(folders, &own),
        });
        let before: Vec<&str> = before.0.iter().map(String::as_str).collect();
        Some(Delta {
            what: What::Variant,
            lead,
            items: items.collect(),
            place: own.clone(),
            file: file.clone(),
            line: Some(*line),
            closest: None,
            more: before.join(" "),
            text: new.digest_of(std::iter::once(&own)),
        })
    });
    gained.collect()
}

/// The part that a list of variants belongs to: `pillVariants` is the one of `Pill`.
fn owner_of(library: &Library, file: &str, list: &str) -> String {
    let words = |name: &str| words_of(name).concat();
    let mut own = words(list);
    for end in ["variants", "styles", "variant", "style", "classes"] {
        if let Some(rest) = own.strip_suffix(end) {
            own = rest.to_owned();
            break;
        }
    }
    let names = library.parts.keys().map(|(_, name)| name);
    if let Some(name) = names.clone().find(|name| words(name) == own) {
        return name.clone();
    }
    let file_of = without_platform(file);
    let declared = library.parts.iter();
    let mut declared = declared.filter(|(_, entry)| entry.declared.contains(&file_of));
    let first = declared.next().map(|((_, name), _)| name.clone());
    first.unwrap_or_else(|| parts::file_name_of(file))
}

/// The words of a text, where both marks of a list are one.
fn rule_words(text: &str) -> Vec<&str> {
    let lines = text.lines().map(|line| {
        let line = line.trim_start();
        line.strip_prefix("* ")
            .map_or(("", line), |rest| ("-", rest))
    });
    lines
        .flat_map(|(mark, rest)| mark.split_whitespace().chain(rest.split_whitespace()))
        .collect()
}

/// The written design rules are a part of the design. A line that only breaks elsewhere is no change.
pub(crate) fn new_rules(before: Option<&str>, now: Option<&str>) -> Option<Delta> {
    let [old, new] = [rule_words(before?), rule_words(now.unwrap_or_default())];
    let digest = |words: &[&str]| {
        let digest = sha256_hex(words.join(" ").as_bytes());
        digest.chars().take(12).collect::<String>()
    };
    (old != new).then(|| Delta {
        what: What::Rules,
        file: RULES_FILE.to_owned(),
        more: format!("{}-{}", digest(&old), digest(&new)),
        ..folder_delta(What::Rules, RULES_FILE)
    })
}

/// The folders whose pages are no longer judged. `is_used` tells whether a folder still holds a file.
pub(crate) fn dropped_pages(
    base: &Screens,
    head: &Screens,
    is_used: &dyn Fn(&str) -> bool,
) -> Vec<Delta> {
    let has_new = head.pages.iter().any(|folder| !base.pages.contains(folder));
    let dropped = base.pages.iter().filter(|folder| {
        let is_kept = head.pages.contains(folder) || under(&head.pages, folder);
        !is_kept && (!has_new || is_used(folder))
    });
    dropped
        .map(|folder| Delta {
            file: "hard-eng.json".to_owned(),
            ..folder_delta(What::Pages, folder)
        })
        .collect()
}
