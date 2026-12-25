//! What a `DO` block does: its plain statements, and the ones that it puts together from strings.

use super::names::OPEN;
use super::state::State;
use super::{Code, Dialect, Lines, pieces};
use sqlparser::tokenizer::Token;

/// A block in a string of a block is read, but not without an end.
const DEPTH: usize = 3;

fn string(token: &Token) -> Option<&str> {
    match token {
        Token::DollarQuotedString(body) => Some(&body.value),
        Token::SingleQuotedString(body) | Token::EscapedStringLiteral(body) => Some(body),
        _ => None,
    }
}

/// The strings of a statement.
pub(super) fn strings(code: &Code<'_>) -> Vec<String> {
    let tokens = (0..code.len()).filter_map(|at| code.token(at));
    tokens.filter_map(string).map(str::to_owned).collect()
}

pub(super) fn strings_of(body: &str, dialect: Dialect) -> Vec<String> {
    let sources = pieces::sources(body, dialect);
    let lines = Lines::of(&sources.text);
    let codes = sources
        .statements
        .iter()
        .map(|one| Code::new(&sources.text, &lines, one, sources.dialect, "", 0));
    codes.flat_map(|code| strings(&code)).collect()
}

pub(super) fn run(state: &mut State, code: &Code<'_>, path: &str) {
    for at in 0..code.len() {
        if let Some(body) = code.token(at).and_then(string) {
            let above = code.line(at).saturating_sub(1);
            inside(state, body, path, above, DEPTH);
        }
    }
}

/// Whether a statement that counts starts at `at`.
fn starts(code: &Code<'_>, at: usize) -> bool {
    let next = code.word(at + 1);
    match code.word(at).as_str() {
        "CREATE" | "ALTER" | "DROP" => !next.is_empty(),
        "EXECUTE" => !matches!(next.as_str(), "FUNCTION" | "PROCEDURE"),
        "PERFORM" => true,
        _ => false,
    }
}

fn inside(state: &mut State, body: &str, path: &str, above: u32, depth: usize) {
    let sources = pieces::sources(body, state.dialect);
    let lines = Lines::of(&sources.text);
    for tokens in &sources.statements {
        let code = Code::new(&sources.text, &lines, tokens, sources.dialect, path, above);
        let Some(at) = (0..code.len()).find(|at| starts(&code, *at)) else {
            state.statement(&code, path);
            continue;
        };
        let code = code.from(at);
        if code.word(0) != "EXECUTE" {
            state.statement(&code, path);
            continue;
        }
        let built = built(&code);
        let line = code.line(0);
        if built.contains(OPEN) {
            let flat = built.split_whitespace().collect::<Vec<_>>().join(" ");
            let flat = flat.to_lowercase();
            for (words, is_on) in [
                ("enable row level security", true),
                ("disable row level security", false),
            ] {
                if flat.contains(words) {
                    let said = strings_of(body, state.dialect);
                    state.guard(&said, body, is_on, &(path.to_owned(), line));
                }
            }
        }
        if depth > 0 {
            inside(state, &built, path, line.saturating_sub(1), depth - 1);
        }
    }
}

/// The text that `EXECUTE` runs, where a part that is no string is an open name.
fn built(code: &Code<'_>) -> String {
    let is_format = code.ident(1).as_deref() == Some("format");
    if is_format && code.token(2) == Some(&Token::LParen) {
        let mut parts = code.list(3..code.close(2)).into_iter();
        let text = parts.next().and_then(|one| code.token(one.start));
        let text = text.and_then(string).unwrap_or_default();
        let given = parts.map(|one| {
            let said = code.token(one.start).and_then(string);
            said.filter(|_| one.len() == 1).unwrap_or(OPEN).to_owned()
        });
        return filled(text, &given.collect::<Vec<_>>());
    }
    let mut found = String::new();
    let end = (1..code.len())
        .find(|at| matches!(code.word(*at).as_str(), "USING" | "INTO"))
        .unwrap_or(code.len());
    let mut is_open = false;
    let mut depth = 0_usize;
    for at in 1..end {
        match code.token(at) {
            Some(Token::LParen) => depth += 1,
            Some(Token::RParen) => depth = depth.saturating_sub(1),
            Some(Token::StringConcat) if depth == 0 => is_open = false,
            Some(token) => match string(token).filter(|_| depth == 0) {
                Some(text) => found.push_str(text),
                None if !is_open => {
                    found.push_str(OPEN);
                    is_open = true;
                }
                None => {}
            },
            None => {}
        }
    }
    found
}

/// The text of `format` with its values in place of `%I`, `%s`, `%L` and `%1$I`.
fn filled(text: &str, given: &[String]) -> String {
    let mut found = String::new();
    let mut next = 0;
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        found.push_str(before);
        let behind = after.trim_start_matches(|c: char| c.is_ascii_digit());
        let number = after.strip_suffix(behind).unwrap_or_default();
        let (place, behind) = match (number.parse::<usize>(), behind.strip_prefix('$')) {
            (Ok(number), Some(behind)) => (number.saturating_sub(1), behind),
            _ => (next, behind),
        };
        let mut letters = behind.chars();
        match letters.next() {
            Some('%') => found.push('%'),
            Some('L') => {
                found.push('\'');
                found.push_str(given.get(place).map_or(OPEN, String::as_str));
                found.push('\'');
                next = place + 1;
            }
            Some(_) => {
                found.push_str(given.get(place).map_or(OPEN, String::as_str));
                next = place + 1;
            }
            None => {}
        }
        rest = letters.as_str();
    }
    found.push_str(rest);
    found
}

#[cfg(test)]
mod tests {
    use super::filled;

    #[test]
    fn the_values_of_format_stand_in_their_places() {
        let given = ["notes".to_owned(), "x".to_owned()];
        assert_eq!(
            filled("alter table %I %% %L", &given),
            "alter table notes % 'x'"
        );
        assert_eq!(filled("a %2$s %1$I", &given), "a x notes");
        assert_eq!(filled("a %I", &[]), "a open_name");
    }
}
