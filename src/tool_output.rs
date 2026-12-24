//! Files that a tool wrote, also those that carry no word of it.

use crate::rules;

/// The lines at the start of a file in which the comments of Flutter stand.
const TOP: usize = 100;

pub fn is_generated(path: &str, text: &str) -> bool {
    let top: String = text.split_inclusive('\n').take(TOP).collect();
    rules::is_generated(path, text) || path.ends_with(".dart") && is_translation(&top)
}

/// The comments that Flutter puts above each class of its translations, which have no header.
fn is_translation(text: &str) -> bool {
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let next = lines.peek().copied().unwrap_or_default();
        let of_all = line
            .strip_prefix("/// Callers can lookup localized strings with an instance of ")
            .is_some_and(|name| next == format!("/// returned by `{name}.of(context)`."));
        let of_one = line.starts_with("/// The translations for ")
            && line.ends_with("`).")
            && next.starts_with("class ")
            && next.contains(" extends ");
        if of_all || of_one {
            return true;
        }
    }
    false
}
