//! Whether a text may stand in public. A list of names can never name each private one, so it is turned round: only the words of a public list may leave.

use crate::git::{self, GitError};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Words about programs, their checks and their speed. None is about a business, a person or a place.
const PUBLIC: &str = include_str!("../text/public_words.txt");
/// What stands in the files of Hard Eng, which are public, and names of made-up things.
const OF_EXAMPLES: &str = include_str!("../text/example_words.txt");
/// Hosts that are nobody's, and those of public lists that a settings file names.
const FREE_HOSTS: [&str; 13] = [
    "0.0.0.0",
    "127.0.0.1",
    "biomejs.dev",
    "example.com",
    "example.net",
    "example.org",
    "github.com",
    "json-schema.org",
    "json.schemastore.org",
    "localhost",
    "pypi.org",
    "registry.npmjs.org",
    "www.w3.org",
];
/// The longest number that is no telephone number and no number of a person.
const LONGEST_NUMBER: usize = 6;
/// A key of 40 random signs needs two reports of this length.
const MOST_WORDS: usize = 12;
/// Mail hosts of everybody. Any other one can name a company.
const MAIL_HOSTS: [&str; 6] = [
    "gmail.com",
    "hotmail.com",
    "icloud.com",
    "outlook.com",
    "proton.me",
    "users.noreply.github.com",
];
/// Programs that sign commits, and no person of the project.
const MACHINES: [&str; 2] = ["<noreply@anthropic.com>", "<noreply@github.com>"];
const MOST_PEOPLE: &str = "--max-count=2000";
/// A shorter part of a name is an ordinary word too often, and one that is none is not in the list.
const SHORTEST: usize = 4;

/// `StaffList2` gives `staff`, `list` and `2`.
fn parts(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut last = ' ';
    for c in text.chars() {
        let is_new = !last.is_alphanumeric()
            || last.is_numeric() != c.is_numeric()
            || last.is_lowercase() && c.is_uppercase();
        if c.is_alphanumeric() {
            if is_new {
                found.push(String::new());
            }
            if let Some(part) = found.last_mut() {
                part.extend(c.to_lowercase());
            }
        }
        last = c;
    }
    found
}

/// The name that a package gives itself.
fn package(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    text.lines().take(60).find_map(|line| {
        let (field, value) = line.split_once([':', '='])?;
        let is_name = field.trim().trim_matches('"') == "name";
        is_name.then(|| value.to_owned())
    })
}

/// What this project is called: its remotes, its people, its packages and its folder.
fn called(root: &Path) -> Result<Vec<String>, GitError> {
    const PACKAGES: [&str; 4] = [
        "Cargo.toml",
        "package.json",
        "pubspec.yaml",
        "pyproject.toml",
    ];
    let top = git::repository(root)?;
    // The scheme of an address and who signs in there name no project, and neither does a mail host.
    let address = |full: &String| {
        let rest = full.split_once("://").map_or(&**full, |(_, rest)| rest);
        let user = rest.split_once('@').filter(|(user, _)| !user.contains('/'));
        let rest = user.map_or(rest, |(_, on)| on);
        rest.trim_end_matches(".git").to_owned()
    };
    let mut all: Vec<String> = git::remote_addresses(&top)?.iter().map(address).collect();
    // Before the first commit nobody has written anything.
    let people = match git::resolve(&top, "HEAD") {
        Ok(_) => git::people(&top, MOST_PEOPLE)?,
        Err(_) => BTreeSet::new(),
    }
    .into_iter();
    let own = |one: String| match one.trim_end_matches('>').rsplit_once('@') {
        Some((own, host)) if MAIL_HOSTS.contains(&host) => own.to_owned(),
        _ => one,
    };
    let is_machine =
        |one: &String| one.contains("[bot]") || MACHINES.iter().any(|mail| one.contains(mail));
    all.extend(people.filter(|one| !is_machine(one)).map(own));
    let folder = top.file_name().and_then(|name| name.to_str());
    all.extend(folder.map(str::to_owned));
    for path in git::tracked(&top)? {
        if PACKAGES.contains(&path.rsplit('/').next().unwrap_or_default()) {
            all.extend(package(&top.join(&path)));
        }
    }
    Ok(all)
}

/// Each word of these names, which can be a public word.
fn names(called: &[String]) -> BTreeSet<String> {
    // Each address names its host, and that is no name of the project.
    let is_name = |part: &String| part.len() >= SHORTEST && part != "github" && part != "gitlab";
    let all = called.iter().flat_map(|name| parts(name));
    all.filter(is_name).collect()
}

/// What in a text names the project or a person: their words, their whole names, mail addresses and folders of a home.
fn named(root: &Path, text: &str) -> Result<BTreeSet<String>, GitError> {
    let called = called(root)?;
    let public: BTreeSet<&str> = PUBLIC.split_whitespace().collect();
    let names: BTreeSet<String> = names(&called)
        .into_iter()
        .filter(|name| !public.contains(&**name))
        .collect();
    // The address of the program that the text is about.
    let text = text.replace("sgaabdu4/hard-eng", " ");
    let words = parts(&text);
    let mut found: BTreeSet<String> = words
        .iter()
        .filter(|word| names.contains(*word))
        .cloned()
        .collect();
    // `core` and `server` are words of every project, and `core-server` is the name of one.
    for whole in called
        .iter()
        .flat_map(|name| name.split(['/', '@', ':', '<', '>', '"']))
    {
        let whole_parts = parts(whole);
        let is_public = ["github.com", "gitlab.com", "hard-eng"].contains(&whole);
        if whole_parts.len() > 1
            && !is_public
            && words
                .windows(whole_parts.len())
                .any(|run| run == whole_parts)
        {
            found.insert(whole.trim().to_owned());
        }
    }
    for word in text.split(ends_word) {
        let host = word
            .rsplit_once('@')
            .filter(|(user, _)| !user.is_empty())
            .map(|(_, host)| host);
        let is_mail = host.is_some_and(|host| {
            let host = host.split(['/', ':', '?']).next().unwrap_or_default();
            let starts = host.starts_with(|c: char| c.is_ascii_alphabetic());
            // `checkout@v4.2.2` names a version.
            let ends = host
                .rsplit('.')
                .next()
                .is_some_and(|end| end.chars().all(|c| c.is_ascii_alphabetic()));
            starts && ends && host.contains('.') && !is_free(host)
        });
        let is_home = ["/Users/", "/home/", "/root/", "\\Users\\"]
            .iter()
            .any(|home| word.contains(home));
        if is_mail || is_home {
            found.insert(word.to_owned());
        }
    }
    Ok(found)
}

fn is_free(host: &str) -> bool {
    let end = host.rsplit('.').next().unwrap_or_default();
    ["example", "invalid", "test"].contains(&end)
        || FREE_HOSTS.iter().any(|free| {
            host == *free || host.ends_with(&format!(".{free}")) && free.starts_with("example")
        })
}

/// What a report in free words may not say. It stops an accident and nobody who means to give something away: a name that Git does not know passes.
pub(crate) fn private_in(root: &Path, text: &str) -> Result<Vec<String>, GitError> {
    const INSIDE: [&str; 5] = ["corp", "internal", "intranet", "lan", "local"];
    // Outside of a project there is no name to give away.
    let mut found = match git::repository(root) {
        Ok(_) => named(root, text)?,
        Err(why) if git::is_outside(&why) => BTreeSet::new(),
        Err(why) => return Err(why),
    };
    // The ID of a commit and a sum are public words here.
    let is_id = |word: &str| {
        word.bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    };
    found.extend(keys(text).filter(|word| !is_id(word)).map(str::to_owned));
    found.extend(text.lines().flat_map(numbers_of_someone));
    let is_inside = |word: &&str| ends_in(word, &INSIDE);
    found.extend(text.split(ends_word).filter(is_inside).map(str::to_owned));
    Ok(found.into_iter().collect())
}

fn ends_word(c: char) -> bool {
    c.is_whitespace() || "\"'`<>(),;".contains(c)
}

fn keys(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| is_key(word))
}

/// `uses: owner/name@<commit>` without the commit, which a workflow has to name.
fn without_pins(text: &str) -> String {
    let line = |line: &str| match line.split_once('@') {
        Some((before, rest)) if before.contains("uses: ") => {
            let after = rest.trim_start_matches(|c: char| c.is_ascii_hexdigit());
            match rest.len() - after.len() {
                40 => format!("{before}{after}"),
                _ => line.to_owned(),
            }
        }
        _ => line.to_owned(),
    };
    text.lines().map(line).collect::<Vec<_>>().join("\n")
}

/// What a made-up example may not hold: each word stands in the public files of Hard Eng, so a name, a path or a key of a project stands out.
pub(crate) fn private_in_example(root: &Path, text: &str) -> Result<Vec<String>, GitError> {
    let mut found = named(root, text)?;
    let text = &without_pins(text);
    let public: BTreeSet<&str> = PUBLIC
        .split_whitespace()
        .chain(OF_EXAMPLES.split_whitespace())
        .collect();
    for part in parts(text) {
        let is_number = part.chars().all(|c| c.is_ascii_digit());
        let is_known = match is_number {
            // `86400000` is the number of a day and of nobody.
            true => part.trim_end_matches('0').len() <= LONGEST_NUMBER,
            false => part.len() == 1 && part.is_ascii() || public.contains(&*part),
        };
        if !is_known {
            found.insert(part);
        }
    }
    for word in text.split(ends_word) {
        let address = word.split_once("://").map(|(_, rest)| rest);
        let host = address.map(|rest| {
            let rest = rest.split(['/', '?', '#']).next().unwrap_or_default();
            let rest = rest.rsplit_once('@').map_or(rest, |(_, host)| host);
            rest.split(':').next().unwrap_or_default()
        });
        if host.is_some_and(|host| !host.is_empty() && !host.contains(['$', '{']) && !is_free(host))
        {
            found.insert(word.to_owned());
        }
        if is_bare_host(word) {
            found.insert(word.to_owned());
        }
    }
    found.extend(keys(text).map(str::to_owned));
    found.extend(text.lines().flat_map(numbers_of_someone));
    Ok(found.into_iter().collect())
}

/// A long word of letters and digits, as a key or a sum is.
fn is_key(word: &str) -> bool {
    let has = |is: fn(&char) -> bool| word.chars().any(|c| is(&c));
    let bytes = word.as_bytes();
    let changes = bytes
        .windows(2)
        .filter(|pair| matches!(pair, [a, b] if a.is_ascii_digit() != b.is_ascii_digit()))
        .count();
    // `f5f5f5` is a colour.
    changes > 4 && word.len() > 6
        || word.len() >= 20 && has(char::is_ascii_digit) && has(char::is_ascii_alphabetic)
}

/// Telephones, cards, places and addresses of machines.
fn numbers_of_someone(line: &str) -> Vec<String> {
    let mut found = numbers_in_groups(line);
    found.extend(machines(line));
    found.extend(place(line));
    found
}

/// `2a02:8388:1:2::5` and `3c:22:4b:4a:9b:1e`, and no time of a day.
fn machines(line: &str) -> Vec<String> {
    let words = line.split(|c: char| !c.is_ascii_hexdigit() && c != ':');
    let is_machine = |word: &&str| {
        let groups: Vec<&str> = word.split(':').filter(|group| !group.is_empty()).collect();
        let first = groups.first().copied().unwrap_or_default();
        let is_short = first.len() > 2
            && word.contains("::")
            && first.contains(|c: char| c.is_ascii_digit())
            && groups.len() > 1;
        groups.iter().all(|group| group.len() <= 4) && (groups.len() > 4 || is_short)
    };
    words.filter(is_machine).map(str::to_owned).collect()
}

/// `48.2082, 16.3738` is a place on the map.
fn place(line: &str) -> Option<String> {
    let is_degree = |word: &&str| {
        word.trim_start_matches('-')
            .split_once('.')
            .is_some_and(|(whole, part)| {
                (1..=3).contains(&whole.len())
                    && whole != "0"
                    && part.len() > 3
                    && whole
                        .chars()
                        .chain(part.chars())
                        .all(|c| c.is_ascii_digit())
            })
    };
    let words: Vec<&str> = line
        .split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
        .filter(|word| !word.is_empty())
        .collect();
    let found = words.windows(2).find(|pair| pair.iter().all(is_degree));
    found.map(|pair| pair.join(", "))
}

/// `0664 123 4567`, `(415) 555-2671` and `81.2.69.142`, and no version, no date and no local address.
fn numbers_in_groups(line: &str) -> Vec<String> {
    // `980-1020` can be lines or milliseconds too.
    let lower = line.to_ascii_lowercase();
    let is_called = ["phone", "tel", "mobile", "fax", "call"]
        .iter()
        .any(|word| lower.contains(word));
    let is_of_number = |c: char| c.is_ascii_digit() || " .-/()+_".contains(c);
    let found = line.split(|c| !is_of_number(c)).filter(|run| {
        let run = run.trim_matches(|c: char| !c.is_ascii_digit() && c != '+');
        let groups: Vec<&str> = run
            .split(|c: char| !c.is_ascii_digit())
            .filter(|group| !group.is_empty())
            .collect();
        let digits: usize = groups.iter().map(|group| group.len()).sum();
        let address = run.split('/').next().unwrap_or_default();
        let is_address = address.split('.').filter(|group| !group.is_empty()).count() == 4
            && !address.contains(' ');
        let is_local = [
            "0.0.0.0", "1.2.3.4", "10.0.0.", "127.0.0.", "192.0.2.", "192.168.",
        ]
        .iter()
        .any(|local| address.starts_with(local));
        let lengths: Vec<usize> = groups.iter().map(|group| group.len()).collect();
        let is_dialled = run.starts_with('+')
            || groups
                .first()
                .is_some_and(|first| first.len() > 1 && first.starts_with('0'))
            || lengths.ends_with(&[3, 3, 4]);
        // A card or an account, and a number of a citizen.
        let is_of_person = lengths.windows(4).any(|run| run == [4; 4]) || lengths == [3, 2, 4];
        let is_one = |sign: char| run.chars().all(|c| c.is_ascii_digit() || c == sign);
        // `01/12/2026`, and `0.5 0.25 0.125`.
        let is_date = [&[2, 2, 4], &[4, 2, 2]]
            .iter()
            .any(|date| lengths == **date)
            && ['.', '/', '-', '_'].into_iter().any(is_one);
        let is_decimal = run.contains('.') && !(is_one('.') && groups.len() > 2);
        let is_telephone = (7..=15).contains(&digits) && groups.len() > 1;
        // `81-2-69-142` in the name of a host, and `555-2671`.
        let is_tied = is_one('-')
            && (lengths == [3, 4] && is_called
                || digits > 6
                    && groups.len() == 4
                    && groups.iter().all(|group| group.parse::<u8>().is_ok()));
        is_address && !is_local
            || is_dialled && is_telephone && !is_date && !is_decimal
            || is_of_person
            || is_tied
    });
    found.map(|run| run.trim().to_owned()).collect()
}

/// `db.shop.io` with no scheme before it.
fn is_bare_host(word: &str) -> bool {
    const ENDS: [&str; 16] = [
        "at", "ch", "cloud", "co", "com", "de", "dev", "eu", "fr", "internal", "io", "local",
        "net", "nl", "org", "uk",
    ];
    /// `test.it` and `ctx.app` are code.
    const OF_CODE: [&str; 2] = ["app", "it"];
    ends_in(word, &ENDS) || word.matches('.').count() > 1 && ends_in(word, &OF_CODE)
}

fn ends_in(word: &str, ends: &[&str]) -> bool {
    let host = word.split(['/', ':']).next().unwrap_or_default();
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
    // `.env.local` is a file.
    host.rsplit_once('.')
        .is_some_and(|(name, end)| !name.is_empty() && ends.contains(&end))
        && !host.starts_with('.')
        && host.chars().all(is_plain)
        && !is_free(host)
}

/// The sentence as it may go out, or what in it may not. Only words of the public list pass, in one form: one line, no capitals, no digits and no signs, because each choice more can carry something out.
pub(crate) fn plain(root: &Path, text: &str) -> Result<Result<String, Vec<String>>, GitError> {
    let public: BTreeSet<&str> = PUBLIC.split_whitespace().collect();
    let names = names(&called(root)?);
    let is_known = |word: &str| {
        let is_word = word == "a" || word.len() > 1;
        is_word && public.contains(word) && !names.contains(word)
    };
    let text = text.trim();
    let words: Vec<String> = text
        .strip_suffix('.')
        .unwrap_or(text)
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect();
    let private = |word: &&String| !word.split('-').all(is_known);
    let mut found: BTreeSet<String> = words.iter().filter(private).cloned().collect();
    if words.iter().flat_map(|word| word.split('-')).count() > MOST_WORDS {
        found.insert(format!("more than {MOST_WORDS} words"));
    }
    Ok(match found.is_empty() {
        true => Ok(words.join(" ")),
        false => Err(found.into_iter().collect()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_of_people_and_machines_stand_out() {
        for private in [
            "phone: 0664 123 4567",
            "81.2.69.142",
            "+44 (0)20 7946 0958",
            "415.555.2671",
            "0664.123.4567",
            "0664_123_4567",
            "Phone 555-2671",
            "81-2-69-142",
            "2a02:8388:1:2::5",
            "2a02::5",
            "3c:22:4b:4a:9b:1e",
            "[48.2082, 16.3738]",
        ] {
            assert!(!numbers_of_someone(private).is_empty(), "{private}");
        }
        for plain in [
            "1.26.3",
            "2026-12-29",
            "127.0.0.1:3000",
            "margin: 12 24 8 16",
            "x = 10 - 200",
            "01/12/2026",
            "01.12.2026",
            "192.168.1.1",
            "1.2.3.4",
            "0.5 0.25 0.125",
            "1_000_000",
            "at 12:30:45",
            "std::fs::read a::b",
            "scale(1.25, 2.5)",
            "lines 980-1020",
            "it takes 300-1500 ms",
        ] {
            assert_eq!(numbers_of_someone(plain), Vec::<String>::new());
        }
        assert!(is_key("a1b2c3d4e5f6a7b8c9d0e1"));
        assert!(!is_key("internationalization") && !is_key("f5f5f5"));
        for host in ["db.shop.dev:5432", "orange.internal", "api.orange.it"] {
            assert!(is_bare_host(host), "{host}");
        }
        for code in ["test.it", "ctx.app", ".env.local", "total.local.ts"] {
            assert!(!is_bare_host(code), "{code}");
        }
        let id = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(
            without_pins(&format!("- uses: actions/checkout@{id} # v6")),
            "- uses: actions/checkout # v6"
        );
        assert_eq!(without_pins(id), id);
    }

    #[test]
    fn an_address_is_free_only_where_it_is_nobodys() {
        assert!(is_free("example.com") && is_free("shop.example.com") && is_free("db.test"));
        assert!(!is_free("notexample.com") && !is_free("clinic.io") && !is_free("raw.github.com"));
    }
}
