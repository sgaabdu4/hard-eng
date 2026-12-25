use super::shell::{RUN_TIME, Word};

/// The options of one program that take a value.
#[derive(Clone, Copy, Default)]
pub(super) struct Form {
    /// Letters whose value is the rest of the group, or else the next word.
    pub values: &'static str,
    /// Letters whose value can only be the rest of the group.
    pub attached: &'static str,
    pub long: &'static [&'static str],
    /// Git accepts the start of a long option for the whole one.
    pub short_forms: bool,
}

#[derive(Debug, Clone)]
pub(super) enum Argument {
    Flag(String),
    Value(String, Word),
    Operand(Word),
    Unreadable,
}

/// Whether a value surely switches its option on, as `--help=true` does.
pub(super) fn is_on(value: &str) -> bool {
    ["1", "t", "T", "true", "TRUE", "True"].contains(&value)
}

/// Whether a value surely switches its option off.
pub(super) fn is_off(value: &str) -> bool {
    ["0", "f", "F", "false", "FALSE", "False"].contains(&value)
}

/// The arguments up to the end, or up to the first operand and its place.
pub(super) fn scan(words: &[Word], form: Form, stop: bool) -> (Vec<Argument>, usize) {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(word) = words.get(at) {
        at += 1;
        if word.text == "--" {
            if !stop {
                let rest = words.get(at..).unwrap_or_default().iter().cloned();
                found.extend(rest.map(Argument::Operand));
                at = words.len();
            }
            break;
        }
        if let Some(name) = word.text.strip_prefix("--") {
            at += usize::from(long(name, word, words.get(at), form, &mut found));
        } else if word.text.len() > 1 && word.text.starts_with('-') {
            at += usize::from(group(word, words.get(at), form, &mut found));
        } else if stop {
            at -= 1;
            break;
        } else {
            found.push(Argument::Operand(word.clone()));
        }
    }
    (found, at)
}

fn long(
    name: &str,
    word: &Word,
    next: Option<&Word>,
    form: Form,
    found: &mut Vec<Argument>,
) -> bool {
    let (name, value) = match name.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (name, None),
    };
    if name.contains(RUN_TIME) {
        found.push(Argument::Unreadable);
        return false;
    }
    let takes = form
        .long
        .iter()
        .any(|full| *full == name || form.short_forms && name.len() > 2 && full.starts_with(name));
    let name = format!("--{name}");
    let (value, used) = match (value, next) {
        (Some(value), _) => (Some(word.with(value.to_owned())), false),
        (None, Some(next)) if takes => (Some(next.clone()), true),
        _ => (None, false),
    };
    found.push(match value {
        Some(value) => Argument::Value(name, value),
        None => Argument::Flag(name),
    });
    used
}

fn group(word: &Word, next: Option<&Word>, form: Form, found: &mut Vec<Argument>) -> bool {
    let mut letters = word.text.chars();
    letters.next();
    while let Some(letter) = letters.next() {
        if letter == RUN_TIME {
            found.push(Argument::Unreadable);
            return false;
        }
        let name = format!("-{letter}");
        let rest = letters.as_str();
        if form.attached.contains(letter) {
            found.push(Argument::Flag(name));
            return false;
        }
        if !form.short_forms
            && let Some(value) = rest.strip_prefix('=')
            && !form.values.contains(letter)
        {
            found.push(Argument::Value(name, word.with(value.to_owned())));
            return false;
        }
        if form.values.contains(letter) {
            let used = rest.is_empty();
            let value = if used {
                next.cloned().unwrap_or_default()
            } else {
                word.with(rest.strip_prefix('=').unwrap_or(rest).to_owned())
            };
            found.push(Argument::Value(name, value));
            return used;
        }
        found.push(Argument::Flag(name));
    }
    false
}
