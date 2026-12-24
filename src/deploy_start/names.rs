//! Names of branches that the filters, patterns and conditions of a pipeline can let in.

use super::expr::{Can, Expr, Pattern, Value};
use regex_syntax::hir::{Class, Hir, HirKind, Look};
use std::collections::BTreeSet;

const MOST_SAMPLES: usize = 64;
const MOST_NAMES: usize = 400;
/// A class with so few characters gives a name for each of them.
const FEW: usize = 6;
const LONGEST: usize = 200;

/// The host takes a branch with this name.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() < LONGEST
        && name != "@"
        && !name.contains("..")
        && !name.contains("@{")
        && !name.starts_with('-')
        && !name.ends_with('.')
        && !name.contains(|c: char| c.is_control() || " ~^:?*[\\".contains(c))
        && name
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock"))
}

fn letters(class: &Class) -> Vec<char> {
    let ranges: Vec<(char, char)> = match class {
        Class::Unicode(class) => class.iter().map(|it| (it.start(), it.end())).collect(),
        Class::Bytes(class) => class
            .iter()
            .map(|it| (char::from(it.start()), char::from(it.end())))
            .collect(),
    };
    let mut few: Vec<char> = ranges
        .iter()
        .flat_map(|(start, end)| (*start..=*end).take(FEW + 1))
        .take(FEW + 1)
        .collect();
    if few.len() <= FEW {
        let all = few.clone();
        few.retain(|c| c.is_lowercase() || !c.to_lowercase().all(|low| all.contains(&low)));
        return few;
    }
    let has = |c: char| {
        ranges
            .iter()
            .any(|(start, end)| (*start..=*end).contains(&c))
    };
    let usual = "xabcdefghijklmnopqrstuvwyz1023456789XABCDEFGHIJKLMNOPQRSTUVWYZ_/-.";
    match usual.chars().find(|c| has(*c)) {
        Some(c) => vec![c],
        None => few.into_iter().take(1).collect(),
    }
}

/// Texts that the pattern lets in, with `filler` where it lets in any text. `None` when they are too many.
fn made(hir: &Hir, filler: &str) -> Option<Vec<String>> {
    let all = match hir.kind() {
        HirKind::Empty | HirKind::Look(_) => vec![String::new()],
        HirKind::Literal(text) => vec![std::str::from_utf8(&text.0).ok()?.to_owned()],
        HirKind::Class(class) => letters(class).into_iter().map(String::from).collect(),
        HirKind::Capture(inner) => made(&inner.sub, filler)?,
        HirKind::Repetition(inner) => {
            let mut all = Vec::new();
            if inner.min == 0 {
                all.push(String::new());
            }
            let is_any =
                matches!(inner.sub.kind(), HirKind::Class(class) if letters(class) == ['x']);
            if is_any && inner.max.is_none() && inner.min < 2 {
                all.push(filler.to_owned());
            } else {
                let times = usize::try_from(inner.min.max(1)).ok()?;
                if times > LONGEST {
                    return None;
                }
                all.extend(
                    made(&inner.sub, filler)?
                        .iter()
                        .map(|one| one.repeat(times)),
                );
            }
            all
        }
        HirKind::Concat(parts) => {
            let mut all = vec![String::new()];
            for part in parts {
                let ends = made(part, filler)?;
                if all.len() * ends.len() > MOST_SAMPLES {
                    return None;
                }
                all = all
                    .iter()
                    .flat_map(|text| ends.iter().map(move |end| format!("{text}{end}")))
                    .collect();
            }
            all
        }
        HirKind::Alternation(parts) => {
            let mut all = Vec::new();
            for part in parts {
                all.extend(made(part, filler)?);
            }
            all
        }
    };
    (all.len() <= MOST_SAMPLES && all.iter().all(|one| one.len() <= LONGEST)).then_some(all)
}

fn before(text: &str) -> String {
    let is_joined = text.starts_with(char::is_alphanumeric);
    format!("{}{text}", if is_joined { "x-" } else { "x" })
}

fn after(text: &str) -> String {
    let is_joined = text.ends_with(char::is_alphanumeric);
    format!("{text}{}", if is_joined { "-x" } else { "x" })
}

/// Branches that a pattern lets in. None of them when no name could be made.
fn of_pattern(pattern: &Pattern, fillers: &BTreeSet<String>) -> Vec<String> {
    let Ok(hir) = regex_syntax::Parser::new().parse(&pattern.body) else {
        return Vec::new();
    };
    let is_bound = |look: Look, hir: &Hir| {
        let looks = hir.properties();
        match look {
            Look::Start => looks.look_set_prefix().contains(look),
            _ => looks.look_set_suffix().contains(look),
        }
    };
    let mut found: Vec<String> = Vec::new();
    for filler in std::iter::once("x").chain(fillers.iter().map(String::as_str)) {
        for one in made(&hir, filler).unwrap_or_default() {
            let mut longer = one.clone();
            if !is_bound(Look::Start, &hir) {
                longer = before(&longer);
            }
            if !is_bound(Look::End, &hir) {
                longer = after(&longer);
            }
            found.extend([one, longer]);
        }
    }
    found.retain(|one| is_name(one) && pattern.matches(one) == Can::YES);
    let is_cut = |one: &String| one.ends_with(['-', '_', '.']);
    if found.iter().any(|one| !is_cut(one)) {
        found.retain(|one| !is_cut(one));
    }
    found
}

#[derive(Default)]
pub(super) struct Names {
    exact: BTreeSet<String>,
    starts: BTreeSet<String>,
    parts: BTreeSet<String>,
    ends: BTreeSet<String>,
    /// What the starts, parts and ends of one condition give together.
    joined: BTreeSet<String>,
    patterns: Vec<Pattern>,
    /// A condition compares a part of the branch with a value from another place.
    is_open: bool,
}

/// The branch in a text such as `refs/heads/main`. `None` for a tag.
fn branch(text: &str) -> Option<&str> {
    let is_under = |place: &str| {
        text.get(..place.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(place))
    };
    if is_under("refs/heads/") {
        text.get("refs/heads/".len()..)
    } else {
        (!is_under("refs/")).then_some(text)
    }
}

impl Names {
    pub(super) fn pattern(&mut self, pattern: Pattern) {
        self.patterns.push(pattern);
    }

    /// A text that can be a branch, a list of them or a pattern.
    pub(super) fn text(&mut self, text: &str) {
        if text.starts_with(['[', '{'])
            && let Ok(value) = serde_json::from_str::<serde_json::Value>(text)
        {
            self.json(&value);
            return;
        }
        if let Some(pattern) = Pattern::read(text) {
            self.patterns.push(pattern);
        }
        let words = text.split(|c: char| c.is_whitespace() || ",;|".contains(c));
        self.exact.extend(
            words
                .chain([text])
                .filter_map(branch)
                .filter(|name| !name.is_empty())
                .map(str::to_owned),
        );
    }

    fn json(&mut self, value: &serde_json::Value) {
        match value {
            serde_json::Value::String(text) => {
                self.exact.extend(branch(text).map(str::to_owned));
            }
            serde_json::Value::Array(all) => all.iter().for_each(|one| self.json(one)),
            serde_json::Value::Object(all) => {
                for (key, one) in all {
                    self.exact.extend(branch(key).map(str::to_owned));
                    self.json(one);
                }
            }
            _ => {}
        }
    }

    pub(super) fn condition(&mut self, read: &Expr) {
        let (mut start, mut parts, mut end) = (None, Vec::new(), None);
        read.visit(&mut |one| match one {
            Expr::Literal(Value::Text(text)) => self.text(text),
            Expr::Pattern(pattern) => self.patterns.push(pattern.clone()),
            Expr::Call(name, given) => {
                let place = match name.as_str() {
                    "startswith" => &mut self.starts,
                    "contains" => &mut self.parts,
                    "endswith" => &mut self.ends,
                    _ => return,
                };
                let Some(Expr::Literal(Value::Text(text))) = given.get(1) else {
                    self.is_open |= given.get(1).is_some();
                    return;
                };
                let Some(text) = branch(text).filter(|text| !text.is_empty()) else {
                    return;
                };
                place.insert(text.to_owned());
                match name.as_str() {
                    "startswith" => start = start.or(Some(text)),
                    "endswith" => end = end.or(Some(text)),
                    _ => parts.push(text),
                }
            }
            _ => {}
        });
        let all: Vec<&str> = start.into_iter().chain(parts).chain(end).collect();
        if all.len() > 1 {
            self.joined.insert(all.join("-"));
        }
    }

    /// The names to try, and the patterns for which there is none.
    pub(super) fn made(mut self) -> (BTreeSet<String>, Vec<String>) {
        if self.is_open {
            for place in [&mut self.starts, &mut self.parts, &mut self.ends] {
                place.extend(self.exact.iter().cloned());
            }
        }
        let mut longer: BTreeSet<String> = self.starts.iter().map(|it| after(it)).collect();
        longer.extend(self.ends.iter().map(|it| before(it)));
        longer.extend(self.parts.iter().map(|it| after(&before(it))));
        longer.append(&mut self.joined);
        let mut names = self.exact;
        names.retain(|name| is_name(name));
        let mut unclear = Vec::new();
        for pattern in &self.patterns {
            let found = of_pattern(pattern, &longer);
            if found.is_empty() {
                unclear.push(pattern.body.clone());
            }
            names.extend(found);
        }
        names.extend(longer.into_iter().filter(|name| is_name(name)));
        if names.len() > MOST_NAMES {
            unclear.push(format!("one of {} names", names.len()));
        }
        (names.into_iter().take(MOST_NAMES).collect(), unclear)
    }
}

/// If a name is the other one with the letters that this file puts around it.
pub(super) fn is_longer(name: &str, than: &str) -> bool {
    name != than
        && [before(than), after(than), after(&before(than))]
            .iter()
            .any(|it| it == name)
}
