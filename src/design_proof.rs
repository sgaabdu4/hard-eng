//! What an agent has to show for a new part or variant: why the present ones cannot do its job, and a screen that uses it.

use crate::covered::walked;
use crate::design_library::{Delta, Item, Library, What, lead_of, likeness, pieces, under};
use crate::design_parts::{Lang, ending, file_name_of, is_aside};
use std::collections::{BTreeMap, BTreeSet};

/// A sentence of fewer words says nothing exact.
const LEAST_WORDS: usize = 5;
/// So many different words have to be left when the ones that fit each part are taken out.
const LEAST_OWN: usize = 2;
const GENERAL: &str = "a able additional additionally all also an and any approach are as at be because been better beyond but by call calls can cannot case clean cleaner clearer complicated component could current custom design did different do does doing done easier elegant elsewhere enough exist existing exists experience explain explained feature features fit fits fitting flexible for from functional functionality general generic good had handle handles has have here how implement implementation implements improved in inflexible into is isn it its job jobs just lacks later legacy like limited look looks make makes match matter matters meet modern more my need needed needs new nice nicer no not of old older on one only option options or order other our outdated overly own part parts please possible present prettier pretty prop proper props provide provides purpose quite reason reasons require required requirements requires right same screen see should simple simpler size sizes so solution some somehow something special specific step steps style styles such suit suitable suited support supports task than that the their them then there these they thing things this to todo too ui unique unsuitable us use used user uses using version very want wanted was way we what when which will wish with work works would wrong";
/// Two texts that share this part of their pieces are copies.
const COPY: f64 = 0.8;
/// A shorter text, such as a wrapper of one line, is a copy of many. The review looks at it.
const LEAST_COPY: usize = 50;
/// A part that goes and one that comes are one part with another name.
const RENAMED: f64 = 0.6;

pub(crate) struct Fault {
    pub file: String,
    pub line: Option<u32>,
    pub message: String,
}

/// The text of a comment line, or nothing for a line of code.
fn comment_line<'t>(line: &'t str, is_inside: &mut bool) -> Option<&'t str> {
    let line = line.trim();
    let starts = ["/*", "{/*", "<!--"]
        .iter()
        .any(|mark| line.starts_with(mark));
    let is_comment = *is_inside || starts || line.starts_with("//");
    if starts {
        *is_inside = true;
    }
    if line.contains("*/") || line.contains("-->") {
        *is_inside = false;
    }
    let line = line.trim_start_matches(['/', '*', '{', '<', '!', '-', ' ']);
    let line = line.trim_end_matches(['/', '*', '}', '>', '-', ' ']);
    is_comment.then_some(line)
}

/// Whether a line only gives parts of other files another place.
fn is_handing_on(line: &str) -> bool {
    line.strip_prefix("export ").is_some_and(|rest| {
        rest.contains(" from ") || rest.trim_start().starts_with(['{', '*', '\'', '"'])
    })
}

/// The code of a file without its comments and imports.
pub(crate) fn code_of(text: &str) -> String {
    let (mut code, mut is_inside, mut is_import) = (String::new(), false, false);
    for line in text.lines() {
        if comment_line(line, &mut is_inside).is_some() {
            continue;
        }
        let start = line.trim_start();
        let opens =
            start.starts_with("import ") || start.starts_with("part ") || is_handing_on(start);
        is_import |= opens;
        if is_import {
            // Its last line holds the name of the file. Swift has no quotes there.
            is_import = !line.contains(['"', '\'', ';']) && line.contains(['{', ',']);
            continue;
        }
        code.push_str(line);
        code.push('\n');
    }
    code
}

/// The sentences in the comments of a file: `Not Spinner: ...` and `Variant tone=danger: ...`, with their lines.
fn sentences(text: &str) -> BTreeMap<String, (u32, String)> {
    let mut found: BTreeMap<String, (u32, String)> = BTreeMap::new();
    let (mut is_inside, mut open) = (false, Vec::new());
    for (at, line) in text.lines().enumerate() {
        let Some(line) = comment_line(line, &mut is_inside) else {
            open.clear();
            continue;
        };
        let cut = if line.starts_with("Not ") {
            [":", " - ", " – ", " — "].iter()
        } else {
            [":"].iter()
        };
        let cut = cut.filter_map(|sign| line.split_once(sign));
        let head = cut
            .min_by_key(|(head, _)| head.len())
            .and_then(|(head, rest)| {
                let (word, names) = head.split_once(' ')?;
                let is_mark = |sign| matches!(sign, '`' | '<' | '>' | '/' | '"' | '*');
                let names = names
                    .split_whitespace()
                    .map(|name| name.trim_matches(is_mark));
                let names: Vec<&str> = names.filter(|name| !name.is_empty()).collect();
                let is_one = word == "Not" && names.len() == 1;
                let is_known =
                    is_one || word == "Variant" && names.iter().all(|one| one.contains('='));
                (is_known && !names.is_empty()).then_some((names, rest.trim()))
            });
        if let Some((names, rest)) = head {
            open = names.into_iter().map(str::to_owned).collect();
            for name in &open {
                let line = u32::try_from(at + 1).unwrap_or(u32::MAX);
                found.insert(name.clone(), (line, rest.to_owned()));
            }
        } else if line.is_empty() || line.starts_with('@') {
            open.clear();
        } else {
            for name in &open {
                if let Some((_, said)) = found.get_mut(name) {
                    said.push(' ');
                    said.push_str(line);
                }
            }
        }
    }
    found
}

/// Why a sentence shows nothing. Each sentence is judged by its words alone, so the answer is the same each time.
fn is_weak(said: &str, names: &[&str]) -> Option<&'static str> {
    let words = said.split(|sign: char| !sign.is_alphanumeric());
    let words: Vec<String> = words
        .filter(|word| word.len() > 1)
        .map(str::to_lowercase)
        .collect();
    if words.len() < LEAST_WORDS {
        return Some("is too short to say what exactly is missing");
    }
    let is_name = |word: &str| names.iter().any(|name| name.to_lowercase().contains(word));
    let own: BTreeSet<&str> = words
        .iter()
        .map(String::as_str)
        .filter(|word| !GENERAL.split(' ').any(|one| one == *word) && !is_name(word))
        .collect();
    (own.len() < LEAST_OWN).then_some("holds only words that fit each part")
}

/// The words of a sentence without the names in it, to find one that stands for several parts.
fn bare(said: &str, names: &[&str]) -> BTreeSet<String> {
    let words = said.split(|sign: char| !sign.is_alphanumeric());
    let words = words.filter(|word| !word.is_empty() && !names.contains(word));
    words.map(str::to_lowercase).collect()
}

/// One word more or less makes no other sentence.
fn is_same(one: &BTreeSet<String>, two: &BTreeSet<String>) -> bool {
    one.symmetric_difference(two).count() <= 1
}

fn is_word(sign: char) -> bool {
    sign.is_alphanumeric() || sign == '_'
}

fn is_drawn(path: &str) -> bool {
    matches!(
        ending(path),
        "tsx" | "jsx" | "js" | "vue" | "svelte" | "astro" | "dart" | "swift" | "mdx"
    )
}

/// The path that an import names for a file.
fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    let end = name
        .find('.')
        .map_or("", |at| name.get(at..).unwrap_or_default());
    let path = path.strip_suffix(end).unwrap_or(path);
    path.strip_suffix("/index").unwrap_or(path)
}

/// Each name that stands in a file, also in an import or a text, and each path by its last step. Only a line that is wholly a comment does not count.
fn mention(file: &str, text: &str, used: &mut BTreeSet<String>) {
    let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
    let lines = text.lines();
    for line in lines.filter(|line| !line.trim_start().starts_with("//")) {
        let words = line.split(|sign| !is_word(sign));
        used.extend(words.filter(|word| !word.is_empty()).map(str::to_owned));
        // In markup `<promo-tile>` is `PromoTile`.
        let tags = line.split(|sign| !is_word(sign) && sign != '-');
        used.extend(tags.filter(|tag| tag.contains('-')).map(file_name_of));
        let paths = line.split(['"', '\'', '`']);
        let paths = paths.filter(|path| path.contains('/') && !path.contains(' '));
        used.extend(paths.map(|path| {
            let beside = path
                .starts_with('.')
                .then(|| walked(folder, path))
                .flatten();
            beside.map_or_else(
                || format!("/{}", file_name_of(path)),
                |path| format!("={}", stem(&path)),
            )
        }));
    }
}

/// The names under which others can use a file: its path, the name of its folder and its own in one, and what it declares at the start of a line.
fn handles(file: &str, text: &str) -> BTreeSet<String> {
    let own = file_name_of(file);
    let folder = file.rsplit('/').nth(1).unwrap_or_default();
    let mut found = BTreeSet::from([
        format!("/{own}"),
        format!("={}", stem(file)),
        file_name_of(folder) + &own,
    ]);
    let is_outer = |line: &&str| !line.starts_with([' ', '\t', '/', '*', '}', ')', '<']);
    for line in text.lines().filter(is_outer) {
        let ends = line.match_indices(['(', '=', ':']).map(|(at, _)| at);
        let mut heads = ends.filter_map(|at| line.get(..at));
        found.extend(heads.find_map(|head| {
            let word = head.trim_end().rsplit(|sign| !is_word(sign)).next()?;
            (!word.is_empty()).then(|| word.to_owned())
        }));
    }
    found
}

/// The files of the library that nothing outside it leads to, for certain: no name of theirs stands anywhere. Nothing when the project holds no screen outside it.
fn unused(shown: &Shown<'_>) -> Option<BTreeSet<String>> {
    let library = shown.new;
    // A file outside the folders whose parts the library hands on is one of the library.
    let own: BTreeSet<String> = library
        .parts
        .values()
        .flat_map(|entry| entry.files())
        .collect();
    let is_read = |path: &String| (is_drawn(path) || ending(path) == "ts") && !is_aside(path);
    let (inside, outside): (Vec<&String>, Vec<&String>) = shown
        .files
        .iter()
        .filter(|path| is_read(path))
        .partition(|path| under(shown.folders, path) || own.contains(*path));
    let (mut used, mut has_screen) = (BTreeSet::new(), false);
    for path in outside {
        if let Some(text) = (shown.read)(path) {
            let is_plain = matches!(ending(path), "js" | "ts");
            has_screen |=
                is_drawn(path) && (!is_plain || text.contains("/>") || text.contains("</"));
            mention(path, &text, &mut used);
        }
    }
    if !has_screen {
        return None;
    }
    let mut names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for ((_, name), entry) in &library.parts {
        for file in entry.files() {
            names.entry(file).or_default().insert(name.clone());
        }
    }
    let mut left: Vec<(String, String, BTreeSet<String>)> = Vec::new();
    let paths: BTreeSet<String> = inside.into_iter().cloned().chain(own).collect();
    for path in paths {
        let known = library.text(&path);
        let text = if known.is_empty() {
            (shown.read)(&path).unwrap_or_default()
        } else {
            known.to_owned()
        };
        let mut all = handles(&path, &text);
        all.extend(names.remove(&path).unwrap_or_default());
        left.push((path, text, all));
    }
    loop {
        let before = left.len();
        left.retain(|(path, text, all)| {
            let is_used = !all.is_disjoint(&used);
            if is_used {
                // A file that only hands on the others uses none of them.
                let lines = text.lines().filter(|line| !is_handing_on(line));
                mention(path, &lines.collect::<Vec<_>>().join("\n"), &mut used);
            }
            !is_used
        });
        if left.len() == before {
            return Some(left.into_iter().map(|(path, ..)| path).collect());
        }
    }
}

/// Everything that the judgement reads.
pub(crate) struct Shown<'a> {
    pub old: &'a Library,
    pub new: &'a Library,
    pub folders: &'a [String],
    pub files: &'a BTreeSet<String>,
    pub read: &'a dyn Fn(&str) -> Option<String>,
}

/// The new parts and variants that are really new: not the ones that landed before, and no part that only got another name.
pub(crate) fn owed(all: Vec<Delta>, landed: &[Delta], old: &Library, new: &Library) -> Vec<Delta> {
    let landed_in = |delta: &Delta| -> Vec<Item> {
        let same = landed
            .iter()
            .filter(|one| one.what == delta.what && one.lang == delta.lang);
        let same = same.filter(|one| one.what == What::Added || one.lead == delta.lead);
        same.flat_map(|one| one.items.clone()).collect()
    };
    let gone = old
        .parts
        .iter()
        .filter(|(key, _)| !new.parts.contains_key(*key));
    let mut gone: Vec<(Lang, &str, String)> = gone
        .map(|((lang, name), entry)| {
            (
                *lang,
                name.as_str(),
                entry.files().into_iter().next().unwrap_or_default(),
            )
        })
        .collect();
    let mut found = Vec::new();
    for mut delta in all {
        let before = landed_in(&delta);
        delta.items.retain(|item| !before.contains(item));
        if delta.what == What::Added {
            delta.items.retain(|item| {
                let now = pieces(new.text(&item.file), &item.name);
                let from = gone.iter().position(|(lang, name, file)| {
                    let was = pieces(old.text(file), name);
                    *lang == delta.lang && (was == now || likeness(&was, &now) >= RENAMED)
                });
                from.map(|at| gone.remove(at)).is_none()
            });
        }
        if delta.items.is_empty() {
            continue;
        }
        if delta.what == What::Added && !delta.items.iter().any(|item| item.name == delta.lead) {
            delta.lead = lead_of(&delta.file, &delta.items);
            delta.line = None;
        }
        found.push(delta);
    }
    found
}

fn files_of(delta: &Delta) -> BTreeSet<&str> {
    delta.items.iter().map(|item| item.file.as_str()).collect()
}

fn proof_of(delta: &Delta, new: &Library) -> BTreeMap<String, (u32, String)> {
    let mut found = BTreeMap::new();
    for file in files_of(delta) {
        found.extend(sentences(new.text(file)));
    }
    found
}

/// A new part with its sentences, for the review and for the text of the request.
pub(crate) fn told(delta: &Delta, new: &Library) -> (String, Vec<String>) {
    let names: Vec<&str> = delta.items.iter().map(|item| item.name.as_str()).collect();
    let name = match delta.what {
        What::Added => format!("{} ({})", delta.lead, delta.file),
        What::Variant => format!("{} {} ({})", delta.lead, names.join(" "), delta.file),
    };
    let own = proof_of(delta, new);
    let own = own.iter().filter(|(of, _)| match delta.what {
        What::Added => !of.contains('='),
        What::Variant => names.contains(&of.as_str()),
    });
    let said = own
        .map(|(of, (_, said))| format!("Not {of}: {}", said.chars().take(300).collect::<String>()));
    let maybe = delta
        .maybe
        .iter()
        .map(|near| format!("Maybe the same as {near}"));
    (name, said.chain(maybe).collect())
}

pub(crate) fn judge(deltas: &[Delta], shown: &Shown<'_>) -> Vec<Fault> {
    let mut found = Vec::new();
    let mut known: Vec<(BTreeSet<String>, String)> = Vec::new();
    for (file, text) in shown.old.texts() {
        // A sentence that left with its part, or that moved out of its file with it, is free again.
        let now = sentences(shown.new.text(file));
        let old = sentences(text).into_iter();
        let old = old.filter(|(name, (_, said))| now.get(name).is_some_and(|(_, one)| one == said));
        known.extend(
            old.map(|(name, (_, said))| {
                (bare(&said, &[&name]), format!("{name} in a present part"))
            }),
        );
    }
    let is_added = deltas.iter().any(|delta| delta.what == What::Added);
    let unused = is_added.then(|| unused(shown)).flatten();
    for delta in deltas {
        let own = proof_of(delta, shown.new);
        let mut fault = |message: String| {
            found.push(Fault {
                file: delta.file.clone(),
                line: delta.line,
                message,
            });
        };
        let mut weak = |of: &str, said: &str, fault: &mut dyn FnMut(String)| {
            let why = is_weak(said, &[of, &delta.lead])
                .map(str::to_owned)
                .or_else(|| {
                    let own = bare(said, &[of, &delta.lead]);
                    let other = known.iter().find(|(one, _)| is_same(one, &own));
                    let why = other.map(|(_, name)| format!("is the same as the one for {name}"));
                    known.push((own, of.to_owned()));
                    why
                });
            if let Some(why) = why {
                fault(format!(
                    "the sentence for {of} {why}. Say which job of {} it cannot do and by which of its props, sizes or steps, or use {of}",
                    delta.lead
                ));
            }
        };
        if delta.what == What::Variant {
            let mut missing = Vec::new();
            let mut judged = BTreeSet::new();
            for item in &delta.items {
                match own.get(&item.name) {
                    Some((line, said)) if judged.insert(line) => weak(&item.name, said, &mut fault),
                    Some(_) => {}
                    None => missing.push(item.name.as_str()),
                }
            }
            if !missing.is_empty() {
                let names = missing.join(" ");
                fault(format!(
                    "new variant {names} of {}: use a variant that exists, or write in the comment above the list why none of them does the job: `Variant {names}: <what exactly they cannot do>`",
                    delta.lead
                ));
            }
            continue;
        }
        let missing: Vec<String> = delta
            .closest
            .iter()
            .filter(|near| !own.contains_key(&near.name))
            .map(|near| near.shown())
            .collect();
        if !missing.is_empty() {
            fault(format!(
                "new part {}: use a part that exists, or write in the comment above it why each close one cannot do the job, one line each: `Not {}: <what exactly it cannot do>`. Close are: {}",
                delta.lead,
                delta
                    .closest
                    .iter()
                    .find(|near| !own.contains_key(&near.name))
                    .map_or("", |near| &near.name),
                missing.join(", ")
            ));
        }
        for near in &delta.closest {
            if let Some((_, said)) = own.get(&near.name) {
                weak(&near.name, said, &mut fault);
            }
        }
        if let Some(unused) = &unused
            && delta.items.iter().all(|item| unused.contains(&item.file))
        {
            fault(format!(
                "no screen uses the new part {}. Use it in the change that adds it, or take it away",
                delta.lead
            ));
        }
        let files = files_of(delta);
        let own_file = files.first().copied().unwrap_or_default();
        let text = pieces(shown.new.text(own_file), &delta.lead);
        let copy = shown.new.parts.iter().find(|((lang, name), entry)| {
            let theirs = entry.files();
            let is_first =
                shown.old.parts.contains_key(&(*lang, name.clone())) || *name < delta.lead;
            *lang == delta.lang
                && is_first
                && !theirs.iter().any(|file| files.contains(file.as_str()))
                && !theirs
                    .iter()
                    .any(|file| draws_other(shown.new, own_file, file))
                && text.len() >= LEAST_COPY
                && likeness(&text, shown.new.pieces_of(name, entry)) >= COPY
        });
        if let Some(((_, name), entry)) = copy {
            fault(format!(
                "the new part {} is nearly a copy of {name} ({}). Give {name} what is missing, and use it",
                delta.lead, entry.file
            ));
        }
    }
    found.extend(stale(shown));
    found
}

/// What stands inside the first drawing of a part.
fn drawing<'t>(library: &'t Library, file: &str) -> Option<&'t str> {
    let (_, rest) = library.text(file).split_once("<svg")?;
    let (inside, _) = rest.split_once("</svg>")?;
    inside.split_once('>').map(|(_, shapes)| shapes.trim())
}

/// Two icons share their frame and differ only in what they draw, so they are no copies.
fn draws_other(library: &Library, one: &str, two: &str) -> bool {
    let both = drawing(library, one).zip(drawing(library, two));
    both.is_some_and(|(one, two)| one != two)
}

/// The sentences about a part that is gone.
fn stale(shown: &Shown<'_>) -> Vec<Fault> {
    let has = |library: &Library, name: &str| library.parts.keys().any(|(_, one)| one == name);
    let gone = shown.old.parts.keys().map(|(_, name)| name);
    let gone: BTreeSet<&String> = gone.filter(|name| !has(shown.new, name)).collect();
    if gone.is_empty() {
        return Vec::new();
    }
    let files = shown.new.texts();
    let all =
        files.flat_map(|(file, text)| sentences(text).into_iter().map(move |one| (file, one)));
    let all = all.filter(|(_, (name, _))| gone.contains(name));
    all.map(|(file, (name, (line, _)))| Fault {
        file: file.clone(),
        line: Some(line),
        message: format!("the part {name} is gone, so take the sentence about it away"),
    })
    .collect()
}
