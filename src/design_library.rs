//! The parts of the design library at one state, and what a change does to them.

use crate::design_parts::{self as parts, Lang};
use crate::tools::sha256_hex;
use std::cell::OnceCell;
use std::cmp::Reverse;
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
    /// Its code in pieces, cut one time for all that compare with it.
    pieces: OnceCell<BTreeSet<String>>,
}

impl Entry {
    pub(crate) fn files(&self) -> BTreeSet<String> {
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
    /// The text of each file, without the ending of a platform.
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
            pieces: OnceCell::new(),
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
            library.texts.insert(without_platform(file), text.clone());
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
                        let text = other(from).unwrap_or_default();
                        library.texts.insert(without_platform(from), text);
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

    pub(crate) fn pieces_of<'e>(&self, name: &str, entry: &'e Entry) -> &'e BTreeSet<String> {
        let text = || self.text(&without_platform(&entry.file));
        entry.pieces.get_or_init(|| pieces(text(), name))
    }

    pub(crate) fn text(&self, file: &str) -> &str {
        self.texts.get(file).map_or("", String::as_str)
    }

    pub(crate) fn texts(&self) -> impl Iterator<Item = (&String, &String)> {
        self.texts.iter()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum What {
    Added,
    Variant,
}

/// One name of a change: a part with its file, or a variant with the file of its list.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Item {
    pub name: String,
    pub file: String,
}

/// A new part or new variants of a part.
#[derive(Clone)]
pub(crate) struct Delta {
    pub what: What,
    pub lang: Lang,
    /// The part that names the component.
    pub lead: String,
    pub items: Vec<Item>,
    pub file: String,
    pub line: Option<u32>,
    /// The parts of the base that are really close.
    pub closest: Vec<Nearest>,
    /// Parts of the base whose names only seem to say the same. The review looks at them.
    pub maybe: Vec<String>,
}

/// An existing part, as a finding names it.
#[derive(Clone)]
pub(crate) struct Nearest {
    pub name: String,
    file: String,
    use_line: String,
}

/// The most signs of a comment in a finding.
const MOST_USE: usize = 200;

impl Nearest {
    fn of(name: &str, entry: &Entry) -> Nearest {
        let words = entry.use_line.split_whitespace().collect::<Vec<_>>();
        Nearest {
            name: name.to_owned(),
            file: entry.file.clone(),
            use_line: words.join(" ").chars().take(MOST_USE).collect(),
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

/// Words of a name that say nothing about the job of a part.
const PLAIN_WORDS: &str = "a an and app base block box component container content custom default element for group inner item my new of outer page part root screen section shared simple the ui view widget with wrapper";
const MOST_CLOSE: usize = 3;
/// Two texts that share this part of their pieces do nearly the same.
const CLOSE_TEXT: f64 = 0.4;
/// So many present parts with one last word, such as `Row`, make that word a kind of part and no job. Then the code has to be a little alike too.
const MANY_OF_A_KIND: usize = 3;
const KIN_TEXT: f64 = 0.2;

fn job_words(name: &str) -> Vec<String> {
    let mut words = words_of(name);
    words.retain(|word| !PLAIN_WORDS.split(' ').any(|plain| plain == word));
    words
}

/// Words of size or look, which make no other part.
const LOOK_WORDS: &str = "alt big compact dark large light long mini narrow plus primary pro secondary short small thin tiny v wide window";

/// The words of a name without a number, a size or a look, each in one form: `Buttons2`, `ButtonLarge` and `Btn` are `button`.
fn core_words(name: &str) -> Vec<String> {
    let words = job_words(name).into_iter().filter_map(|word| {
        let word = word.trim_end_matches(|sign: char| sign.is_ascii_digit());
        let word = match word.strip_suffix('s') {
            Some(one) if !one.ends_with('s') => one,
            _ => word,
        };
        let word = match word {
            "btn" => "button",
            "modal" | "popup" | "overlay" => "dialog",
            "img" => "image",
            "dropdown" => "select",
            word => word,
        };
        let is_kept = !word.is_empty() && !LOOK_WORDS.split(' ').any(|look| look == word);
        is_kept.then(|| word.to_owned())
    });
    words.collect()
}

/// Present parts whose names say the same as this one when numbers, sizes and like words count for nothing. Names alone prove nothing.
fn maybe_same(
    [library, now]: [&Library; 2],
    lang: Lang,
    name: &str,
    closest: &[Nearest],
) -> Vec<String> {
    let own = core_words(name);
    let all = library.parts.iter().filter(|(key, _)| {
        let (of, other) = key;
        *of == lang && !own.is_empty() && core_words(other) == own && now.parts.contains_key(*key)
    });
    let all = all.filter(|((_, other), _)| !closest.iter().any(|near| near.name == *other));
    all.take(MOST_CLOSE)
        .map(|((_, other), entry)| format!("{other} ({})", entry.file))
        .collect()
}

/// The parts of the library that are close to a new one, by a word of the name or by the code. The closest stands first.
/// A part that is gone `now` is none, because the new one takes its place.
fn closest([library, now]: [&Library; 2], lang: Lang, name: &str, text: &str) -> Vec<Nearest> {
    let words = job_words(name);
    let own = pieces(text, name);
    let is_of_a_table = is_piece_of_a_table(text, name);
    let drawn = drawn_names(text, name);
    let ends_alike =
        |other: &str| words.last().is_some() && job_words(other).last() == words.last();
    let kin = library.parts.keys();
    let kin = kin.filter(|(of, other)| *of == lang && other != name && ends_alike(other));
    let is_a_kind = kin.count() >= MANY_OF_A_KIND;
    let mut found: Vec<(usize, bool, usize, &str, &Entry)> = Vec::new();
    for (key, entry) in &library.parts {
        let (of, other) = key;
        if *of != lang || !now.parts.contains_key(key) {
            continue;
        }
        let its = job_words(other);
        let shared = words.iter().filter(|word| its.contains(word)).count();
        // One shared word in front, such as `ReviewHeader` and `ReviewList`, is no like job.
        let is_like = words.last() == its.last() || shared * 2 > words.len().max(its.len());
        // Only a table can hold its rows, so its row is no like job for a row of a list.
        let is_like =
            is_like && (is_of_a_table || !is_piece_of_a_table(library.text(&entry.file), other));
        let alike = likeness(&own, library.pieces_of(other, entry));
        let is_general = its.len() == 1;
        let is_like = is_like
            && (!is_a_kind
                || shared > 1
                || is_general
                || alike >= KIN_TEXT
                || draws_alike(&drawn, &drawn_names(library.text(&entry.file), other)));
        let shared = match is_like {
            _ if other == name => usize::MAX,
            true => shared,
            false => 0,
        };
        let is_alike = alike >= CLOSE_TEXT;
        if shared > 0 || is_alike {
            found.push((shared, is_alike, its.len(), other, entry));
        }
    }
    // Of like names the one with more words in common goes first, also plain ones, and then the shortest.
    let all = words_of(name);
    found.sort_by_key(|(shared, is_alike, words, name, _)| {
        let its = words_of(name);
        let plain = all.iter().filter(|word| its.contains(word)).count();
        (
            Reverse(*shared),
            Reverse(*is_alike),
            Reverse(plain),
            *words,
            *name,
        )
    });
    // One word in common makes one part close, not each of a family.
    let found = found.into_iter().enumerate();
    let found = found.filter(|(at, (shared, is_alike, ..))| *at == 0 || *shared > 1 || *is_alike);
    found
        .take(MOST_CLOSE)
        .map(|(_, (.., name, entry))| Nearest::of(name, entry))
        .collect()
}

/// The blocks of a file that declare a part, or all of it when none names the part.
fn own_code(code: &str, name: &str) -> String {
    let (mut own, mut is_own) = (String::new(), false);
    for line in code.lines() {
        if line.starts_with(|sign: char| sign.is_alphabetic() || matches!(sign, '@' | '_')) {
            is_own = line.contains(name);
        }
        if is_own {
            own.push_str(line);
            own.push('\n');
        }
    }
    if own.is_empty() { code.to_owned() } else { own }
}

/// Elements that say nothing about the job of a part.
const PLAIN_ELEMENTS: &str = "a b br div em h1 h2 h3 h4 h5 h6 i p section small span strong";

/// The names of the elements and parts that a part draws, without the plain ones.
fn drawn_names(text: &str, name: &str) -> BTreeSet<String> {
    let code = own_code(&crate::design_proof::code_of(text), name);
    let is_part = |sign: char| sign.is_alphanumeric() || matches!(sign, '_' | '.');
    let mut found = BTreeSet::new();
    let mut before = ' ';
    // The text before the first sign opens nothing.
    for (at, piece) in code.split('<').enumerate() {
        let end = piece.find(|sign| !is_part(sign)).unwrap_or(piece.len());
        let tag = piece.get(..end).unwrap_or_default();
        // A letter before the sign makes it a type, such as `useState<Step>`.
        if at > 0
            && !before.is_alphanumeric()
            && !tag.is_empty()
            && !PLAIN_ELEMENTS.split(' ').any(|plain| plain == tag)
        {
            found.insert(tag.to_owned());
        }
        before = piece.chars().last().unwrap_or(' ');
    }
    found
}

/// Whether two parts draw mostly the same things, at least two of them.
fn draws_alike(one: &BTreeSet<String>, two: &BTreeSet<String>) -> bool {
    let shared = one.intersection(two).count();
    shared > 1 && shared * 2 >= one.union(two).count()
}

/// Whether a part draws a row, a cell or a section of an HTML table without the table around it.
fn is_piece_of_a_table(text: &str, name: &str) -> bool {
    let code = own_code(&crate::design_proof::code_of(text), name);
    let has = |tag: &str| {
        let mut all = code.split(tag).skip(1);
        all.any(|rest| {
            rest.starts_with(|sign: char| sign == '>' || sign == '/' || sign.is_whitespace())
        })
    };
    let pieces = ["<tr", "<td", "<th", "<tbody", "<thead", "<tfoot"];
    pieces.into_iter().any(has) && !has("<table")
}

/// A line that each widget of Flutter has.
fn is_frame(line: &str) -> bool {
    let line = line.trim();
    line == "@override"
        || line.starts_with("Widget build(")
        || line.contains("({super.key")
        || line.starts_with("class ") && line.contains(" extends ")
}

/// The words and signs of a code text in groups of four, with its own name left out. A comment and an import count for nothing.
pub(crate) fn pieces(text: &str, name: &str) -> BTreeSet<String> {
    let code = own_code(&crate::design_proof::code_of(text), name);
    let is_word = |sign: char| sign.is_alphanumeric() || sign == '_';
    let words: Vec<&str> = code
        .lines()
        .filter(|line| !is_frame(line))
        .flat_map(|line| line.split_inclusive(|sign| !is_word(sign)))
        .flat_map(|piece| {
            let word = piece.trim_end_matches(|sign| !is_word(sign));
            [word, piece.strip_prefix(word).unwrap_or_default().trim()]
        })
        .filter(|word| !word.is_empty())
        .map(|word| if word == name { "it" } else { word })
        .collect();
    words.windows(4).map(|four| four.join(" ")).collect()
}

/// The shared part of two sets of pieces, from 0 to 1. A very short text is like none.
pub(crate) fn likeness(one: &BTreeSet<String>, two: &BTreeSet<String>) -> f64 {
    const LEAST: usize = 24;
    if one.len() < LEAST || two.len() < LEAST {
        return 0.0;
    }
    let shared = one.intersection(two).count();
    shared as f64 / (one.len() + two.len() - shared) as f64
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

/// The new parts and variants. The base is read in the folders of both states, so an old part in a new library folder is no new part.
pub(crate) fn deltas(library: &[String], old: &Library, new: &Library) -> Vec<Delta> {
    let mut added = Vec::new();
    for (key, entry) in &new.parts {
        let before = old.parts.get(key);
        if before.is_none() && old.unread.contains_key(&entry.file) {
            continue;
        }
        let known = before.map(|old| old.declared.clone()).unwrap_or_default();
        let fresh: Vec<String> = entry.files().difference(&known).cloned().collect();
        let count = match before {
            None => fresh.len(),
            Some(_) => entry.declared.len().saturating_sub(known.len().max(1)),
        };
        for file in fresh.into_iter().take(count) {
            let name = key.1.clone();
            added.push((key, Item { name, file }));
        }
    }
    let mut found = components(library, added, new, old);
    found.extend(new_variants(old, new));
    found
}

/// Whether the present part draws a new one of these, or one of them draws it.
fn is_tied(library: &Library, near: &Nearest, items: &[Item]) -> bool {
    let has = |text: &str, name: &str| {
        let is_word = |sign: char| sign.is_alphanumeric() || sign == '_';
        text.split(|sign| !is_word(sign)).any(|word| word == name)
    };
    let of = |file: &str, name: &str| {
        let code = crate::design_proof::code_of(library.text(&without_platform(file)));
        own_code(&code, name)
    };
    let its = of(&near.file, &near.name);
    items
        .iter()
        .filter(|item| item.name != near.name)
        .any(|item| has(&its, &item.name) || has(&of(&item.file, &item.name), &near.name))
}

/// One change for all parts of one file, or of one folder that the base does not have.
fn components(
    folders: &[String],
    items: Vec<(&(Lang, String), Item)>,
    own: &Library,
    other: &Library,
) -> Vec<Delta> {
    let mut groups: Vec<((Lang, String), Vec<Item>)> = Vec::new();
    // A folder is one component when it holds the part of its name, as `card` with `Card` does and `atoms` does not.
    let is_named = |place: &str| {
        let name = parts::file_name_of(place).to_lowercase();
        let inside = [place.to_owned()];
        let mut own = items.iter();
        own.any(|(_, item)| item.name.to_lowercase() == name && under(&inside, &item.file))
    };
    let places: Vec<String> = items
        .iter()
        .map(|(_, item)| {
            let place = other.component(folders, &item.file);
            if is_named(&place) {
                place
            } else {
                item.file.clone()
            }
        })
        .collect();
    for (((lang, _), item), place) in items.into_iter().zip(places) {
        let place = (*lang, place);
        match groups.iter_mut().find(|(known, _)| *known == place) {
            Some((_, items)) => items.push(item),
            None => groups.push((place, vec![item])),
        }
    }
    let delta = |((lang, place), items): ((Lang, String), Vec<Item>)| {
        let lead = lead_of(&place, &items);
        let first = items.iter().find(|item| item.name == lead);
        let file = first.map_or_else(|| place.clone(), |item| item.file.clone());
        let entry = own.parts.get(&(lang, lead.clone()));
        let entry = entry.filter(|entry| without_platform(&entry.file) == file);
        let mut near = closest([other, own], lang, &lead, own.text(&file));
        let mut maybe = maybe_same([other, own], lang, &lead, &near);
        // A part of another job that stands beside it is judged by its own name.
        let family = job_words(&lead);
        for item in items.iter().filter(|item| item.name != lead) {
            let its_words = job_words(&item.name);
            if !its_words.iter().any(|word| family.contains(word)) {
                let its = closest([other, own], lang, &item.name, "");
                maybe.extend(maybe_same([other, own], lang, &item.name, &its));
                near.extend(its.into_iter().take(1));
            }
        }
        // A part that uses the present one, or that was cut out of it, is no second version of it.
        let (tied, mut near): (Vec<Nearest>, Vec<Nearest>) =
            near.into_iter().partition(|one| is_tied(own, one, &items));
        maybe.extend(
            tied.iter()
                .map(|one| format!("{} ({})", one.name, one.file)),
        );
        let mut seen = BTreeSet::new();
        near.retain(|one| seen.insert(one.name.clone()));
        near.truncate(MOST_CLOSE);
        Delta {
            what: What::Added,
            lang,
            closest: near,
            maybe,
            file: entry.map_or(file, |entry| entry.file.clone()),
            line: entry.map(|entry| entry.line),
            lead,
            items,
        }
    };
    groups.into_iter().map(delta).collect()
}

/// The variants that a list gains over the base. A list that moved or got another name is found again.
fn new_variants(old: &Library, new: &Library) -> Vec<Delta> {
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
        });
        Some(Delta {
            what: What::Variant,
            lang: Lang::Web,
            lead,
            items: items.collect(),
            file: file.clone(),
            line: Some(*line),
            closest: Vec::new(),
            maybe: Vec::new(),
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

/// A plainly new look: more than half of the words of the design rules go. It gives the digests of both texts.
pub(crate) fn new_look(before: Option<&str>, now: Option<&str>) -> Option<String> {
    let [old, new] = [rule_words(before?), rule_words(now.unwrap_or_default())];
    let mut left: BTreeMap<&str, usize> = BTreeMap::new();
    for word in &new {
        *left.entry(word).or_default() += 1;
    }
    let is_kept = |word: &&&str| {
        let left = left.get_mut(**word).filter(|count| **count > 0);
        left.map(|count| *count -= 1).is_some()
    };
    let kept = old.iter().filter(is_kept).count();
    let digest = |words: &[&str]| {
        let digest = sha256_hex(words.join(" ").as_bytes());
        digest.chars().take(12).collect::<String>()
    };
    (kept * 2 < old.len()).then(|| format!("{}-{}", digest(&old), digest(&new)))
}

/// The folders that leave the settings, still hold a file and have no folder inside them that is named now.
pub(crate) fn dropped<'f>(
    base: &'f [String],
    head: &[String],
    is_used: &dyn Fn(&str) -> bool,
) -> Vec<&'f str> {
    let is_kept = |folder: &String| {
        let inside = std::slice::from_ref(folder);
        head.contains(folder) || under(head, folder) || head.iter().any(|one| under(inside, one))
    };
    let all = base
        .iter()
        .filter(|folder| !is_kept(folder) && is_used(folder));
    all.map(String::as_str).collect()
}
