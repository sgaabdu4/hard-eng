//! The `DELIMITER` lines of the `mysql` client, which the server never sees.

/// Stands for the stated delimiter.
pub(super) const END: char = '\u{1}';
/// Stands for a `;` that the stated delimiter keeps inside a statement.
pub(super) const INNER: char = '\u{2}';

/// The word that a `DELIMITER` line states. One with letters or quotes counts only between statements.
fn stated(line: &str, is_between: bool) -> Option<&str> {
    let mut words = line.split_whitespace();
    if !words.next()?.eq_ignore_ascii_case("delimiter") {
        return None;
    }
    let word = words.next()?;
    let is_alone = words
        .next()
        .is_none_or(|next| next.starts_with("--") || next.starts_with('#'));
    let is_mark = !word.starts_with(['\'', '"', '`'])
        && !word.contains(|c: char| c.is_alphanumeric() || c == ',');
    (is_alone && (is_between || is_mark)).then_some(word)
}

/// The length of the string or comment that starts `rest`, or 0.
fn skipped(rest: &str) -> usize {
    let through = |from: usize, end: &str| {
        let found = rest.get(from..).and_then(|after| after.find(end));
        found.map_or(rest.len(), |at| from + at + end.len())
    };
    match rest.as_bytes() {
        [b'-', b'-', ..] | [b'#', ..] => rest.find('\n').unwrap_or(rest.len()),
        [b'/', b'*', ..] => through(2, "*/"),
        [quote @ (b'\'' | b'"' | b'`'), ..] => {
            let mut bytes = rest.bytes().enumerate().skip(1);
            while let Some((at, byte)) = bytes.next() {
                if byte == *quote {
                    return at + 1;
                }
                if byte == b'\\' && *quote != b'`' {
                    bytes.next();
                }
            }
            rest.len()
        }
        _ => 0,
    }
}

/// The text with each stated delimiter marked and each `DELIMITER` line emptied, or `None` for a
/// text with no such line. The lines stay where they are.
pub(super) fn mark(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let (mut delimiter, mut is_between, mut is_line_start) = (";", true, true);
    let mut has_one = false;
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        if is_line_start {
            let line = rest.split('\n').next().unwrap_or_default();
            if let Some(word) = stated(line, is_between) {
                (delimiter, is_between, has_one) = (word, true, true);
                rest = rest.get(line.len()..).unwrap_or_default();
                is_line_start = false;
                continue;
            }
        }
        is_line_start = first == '\n';
        let length = if delimiter != ";" && rest.starts_with(delimiter) {
            out.push(END);
            is_between = true;
            delimiter.len()
        } else if first == ';' {
            is_between |= delimiter == ";";
            out.push(if delimiter == ";" { ';' } else { INNER });
            1
        } else {
            let skipped = skipped(rest);
            let length = skipped.max(first.len_utf8());
            let part = rest.get(..length).unwrap_or_default();
            let is_comment =
                part.starts_with("--") || part.starts_with('#') || part.starts_with("/*");
            is_between &= is_comment || first.is_whitespace();
            out.push_str(part);
            length
        };
        rest = rest.get(length..).unwrap_or_default();
    }
    has_one.then_some(out)
}
