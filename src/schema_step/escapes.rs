//! Where a word can start behind an escape or a percent code: `\nnick`, `%2Cnick`, `%snick`.
//! These are one more reading beside the written one, so a guess too many only keeps a thing.

fn is_hex(text: &str, from: usize, count: usize) -> bool {
    let digits = text.as_bytes().get(from..from + count);
    digits.is_some_and(|digits| digits.iter().all(u8::is_ascii_hexdigit))
}

fn run(text: &str, from: usize, is_in: impl Fn(u8) -> bool) -> usize {
    let rest = text.as_bytes().get(from..).unwrap_or_default();
    rest.iter().take_while(|byte| is_in(**byte)).count()
}

/// The lengths that an escape after `\` can have: `n`, `x2c`, `u002c`, `U0000002c`, `cJ`, `2c`.
fn backslash(rest: &str) -> [Option<usize>; 4] {
    let first = rest.as_bytes().first().copied().unwrap_or_default();
    let coded = [(b'x', 2), (b'u', 4), (b'U', 8)]
        .into_iter()
        .find(|(mark, count)| *mark == first && is_hex(rest, 1, *count))
        .map(|(_, count)| count + 1);
    let is_control = first == b'c' && rest.as_bytes().get(1).is_some_and(u8::is_ascii_alphabetic);
    // Octal, and the escapes of CSS, are digits of any base up to 16.
    let number = first
        .is_ascii_digit()
        .then(|| run(rest, 0, |byte| byte.is_ascii_hexdigit()).min(6));
    [
        first.is_ascii_alphabetic().then_some(1),
        coded,
        is_control.then_some(2),
        number,
    ]
}

/// The lengths that a code after `%` can have: `2C`, `252C`, `u002C`, and the forms of `printf`
/// such as `s`, `-10ld`, `.2f`, `1$s`, `(name)s` and `[1]s`.
fn percent(rest: &str) -> [Option<usize>; 4] {
    let mut twice = 0;
    while rest.get(twice..).is_some_and(|at| at.starts_with("25")) && is_hex(rest, twice + 2, 2) {
        twice += 2;
    }
    let coded = is_hex(rest, twice, 2).then_some(twice + 2);
    let wide = (rest.starts_with('u') && is_hex(rest, 1, 4)).then_some(5);
    let mut at = [('(', b')'), ('[', b']')]
        .into_iter()
        .find(|(open, _)| rest.starts_with(*open))
        // A name in brackets is short, so a long line of open ones is read once.
        .and_then(|(_, close)| Some(rest.bytes().take(128).position(|byte| byte == close)? + 1))
        .unwrap_or(0);
    at += run(rest, at, |byte| b"-+#*.'$0123456789".contains(&byte));
    let length = run(rest, at, |byte| b"hlqLzjt".contains(&byte)).min(2);
    let is_letter = |at: usize| rest.as_bytes().get(at).is_some_and(u8::is_ascii_alphabetic);
    let short = is_letter(at).then_some(at + 1);
    let long = (length > 0 && is_letter(at + length)).then_some(at + length + 1);
    [coded, wide, short, long]
}

/// The text behind each escape of `part`.
pub(super) fn behind(part: &str) -> impl Iterator<Item = &str> {
    part.match_indices(['\\', '%']).flat_map(move |(at, mark)| {
        let rest = part.get(at + 1..).unwrap_or_default();
        let lengths = if mark == "%" {
            percent(rest)
        } else {
            backslash(rest)
        };
        let tails = lengths.into_iter().flatten();
        tails.filter_map(move |length| rest.get(length..))
    })
}

#[cfg(test)]
mod tests {
    use super::behind;
    use std::time::{Duration, Instant};

    #[test]
    fn a_long_line_of_open_codes_is_read_in_linear_time() {
        let line = "%(".repeat(1 << 20);
        let start = Instant::now();
        assert_eq!(behind(&line).count(), 0);
        assert!(start.elapsed() < Duration::from_secs(30));
        assert!(behind("%(name)snick").any(|tail| tail == "nick"));
    }
}
