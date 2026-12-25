//! Files that a tool wrote, also those that carry no word of it.

use crate::{rules, untrusted_types};

/// The lines at the start of a file in which the comments of Flutter stand.
const TOP: usize = 100;

pub fn is_generated(path: &str, text: &str) -> bool {
    rules::is_generated(path, text)
        || path.ends_with(".dart") && is_translation(text)
        || untrusted_types::is_own(path, text)
}

/// The comments that Flutter puts above each class of its translations, which have no header.
fn is_translation(text: &str) -> bool {
    // One import stands above the comment for each language, so imports do not count.
    let own = text.lines().filter(|line| !line.starts_with("import "));
    let lines: Vec<&str> = own.take(TOP).collect();
    lines.iter().enumerate().any(|(at, line)| {
        let after = |step| lines.get(at + step).copied().unwrap_or_default();
        let next = after(1);
        let of_all = line
            .strip_prefix("/// Callers can lookup localized strings with an instance of ")
            .is_some_and(|name| next == format!("/// returned by `{name}.of(context)`."));
        let of_one = line.starts_with("/// The translations for ")
            && line.ends_with("`).")
            && next.starts_with("class ")
            && (next.contains(" extends ") || after(2).trim_start().starts_with("extends "));
        of_all || of_one
    })
}
