const PATH_MARKS: &str = " ._-+@~#%=,()[]{}!$&'";
const NAME_MARKS: &str = "._-/+@#=";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToldFault {
    NoWord,
    StrayControl,
}

/// Segments joined by `/`, each of a closed set of characters.
pub fn is_path(text: &str) -> bool {
    text.split('/').all(is_segment)
}

fn is_segment(segment: &str) -> bool {
    !matches!(segment, "" | "." | "..")
        && has_no_edge_space(segment)
        && segment
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || PATH_MARKS.contains(c))
}

fn has_no_edge_space(text: &str) -> bool {
    !text.starts_with(' ') && !text.ends_with(' ')
}

/// The id of a commit or a tree.
pub fn is_object_id(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The name of a branch, a member, a join, a job, a provider, a rule or a row.
pub fn is_name(text: &str) -> bool {
    text.len() <= 128
        && text.starts_with(|c: char| c.is_ascii_alphanumeric())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || NAME_MARKS.contains(c))
}

pub fn is_test_name(text: &str) -> bool {
    text.len() <= 512
        && has_word(text)
        && has_no_edge_space(text)
        && text.chars().all(|c| matches!(c, ' '..='~'))
}

/// A claim, a reason or other words from a model or a person.
pub fn told_faults(text: &str) -> Vec<ToldFault> {
    let stray = |c: char| c.is_control() && !matches!(c, '\n' | '\t');
    let mut faults = Vec::new();
    if !has_word(text) {
        faults.push(ToldFault::NoWord);
    }
    if text.replace("\r\n", "\n").contains(stray) {
        faults.push(ToldFault::StrayControl);
    }
    faults
}

fn has_word(text: &str) -> bool {
    text.contains(|c: char| c.is_ascii_alphanumeric())
}
