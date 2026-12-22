const PATH_MARKS: &[u8] = b" ._-+@~#=,()[]{}!$&'";
const NAME_MARKS: &str = "._-/+@#=";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToldFault {
    NoWord,
    StrayControl,
}

/// Segments joined by `/`. A byte that cannot stand as itself is `%XX`, so one file name has one text.
pub fn is_path(text: &str) -> bool {
    text.split('/').all(is_segment)
}

fn is_segment(segment: &str) -> bool {
    !matches!(segment, "" | "." | "..")
        && has_no_edge_space(segment)
        && segment.bytes().all(|byte| byte == b'%' || may_stand(byte))
        && segment
            .match_indices('%')
            .all(|(at, _)| is_needed_escape(segment, at))
}

fn may_stand(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || PATH_MARKS.contains(&byte)
}

fn is_needed_escape(segment: &str, at: usize) -> bool {
    let end = at + 3;
    let digits = segment.get(at + 1..end).unwrap_or_default();
    let is_upper_hex = |c| matches!(c, '0'..='9' | 'A'..='F');
    let byte = u8::from_str_radix(digits, 16);
    digits.chars().all(is_upper_hex)
        && match byte {
            Err(_) | Ok(0 | b'/') => false,
            Ok(b' ') => at == 0 || end == segment.len(),
            Ok(byte) => !may_stand(byte),
        }
}

fn has_no_edge_space(text: &str) -> bool {
    !text.starts_with(' ') && !text.ends_with(' ')
}

/// The id of a commit or a tree.
pub fn is_object_id(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && is_hex(text)
}

/// The name of a branch, a member, a join, a rule, a row or a job of a batch.
pub fn is_name(text: &str) -> bool {
    text.len() <= 128
        && text.starts_with(|c: char| c.is_ascii_alphanumeric())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || NAME_MARKS.contains(c))
}

pub fn is_digest(text: &str) -> bool {
    text.len() == 64 && is_hex(text)
}

fn is_hex(text: &str) -> bool {
    text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A job or a provider of the blocked record: words of small letters and digits, joined by one hyphen.
pub fn is_job_or_provider_name(text: &str) -> bool {
    let is_word = |word: &str| {
        !word.is_empty()
            && word
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    text.len() <= 64 && text.split('-').all(is_word)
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
