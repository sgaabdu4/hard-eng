use super::{Around, Rounds, UNKNOWN_SECONDS, Wait};
use std::iter::Peekable;
use std::str::CharIndices;

/// A part of a Perl or Ruby text. The text of a string, a pattern or a comment is left out.
#[derive(Clone, Copy, PartialEq)]
enum Token<'t> {
    Word(&'t str),
    Sign(char),
    Text,
}

/// Words after which a `/` starts a pattern.
const BEFORE_PATTERN: [&str; 12] = [
    "and", "grep", "if", "not", "or", "print", "return", "split", "unless", "until", "when",
    "while",
];
const QUOTES: [&str; 9] = ["m", "q", "qq", "qr", "qw", "qx", "s", "tr", "y"];

struct Signs<'t> {
    text: &'t str,
    rest: Peekable<CharIndices<'t>>,
}

impl<'t> Signs<'t> {
    fn word(&mut self, from: usize) -> &'t str {
        let text = self.text.get(from..).unwrap_or_default();
        let is_number = text.starts_with(|c: char| c.is_ascii_digit());
        let mut end = self.text.len();
        while let Some((at, c)) = self.rest.peek().copied() {
            let after = self.text.get(at..).and_then(|rest| rest.chars().nth(1));
            let is_point = is_number && c == '.' && after.is_some_and(|c| c.is_ascii_digit());
            if !(c.is_alphanumeric() || c == '_' || is_point) {
                end = at;
                break;
            }
            self.rest.next();
        }
        self.text.get(from..end).unwrap_or_default()
    }

    /// Goes past a quoted part whose first sign is taken already.
    fn skip(&mut self, open: char) {
        let close = match open {
            '(' => ')',
            '[' => ']',
            '{' => '}',
            '<' => '>',
            same => same,
        };
        let mut depth = 1;
        while let Some((_, c)) = self.rest.next() {
            if c == '\\' {
                self.rest.next();
            } else if c == close {
                depth -= 1;
                if depth == 0 {
                    return;
                }
            } else if c == open {
                depth += 1;
            }
        }
    }

    /// Goes past the text of `s/…/…/`, `m{…}` and the like; false when the word is a name.
    fn quoted(&mut self, word: &str) -> bool {
        let mut ahead = self.rest.clone();
        let next = ahead.find(|(_, c)| *c != ' ');
        let is_mark = |c: char| c.is_ascii_punctuation() && !"=,;)}.$@_".contains(c);
        let Some((_, open)) = next.filter(|(_, c)| is_mark(*c)) else {
            return false;
        };
        self.rest = ahead;
        self.skip(open);
        if ["s", "tr", "y"].contains(&word) {
            if "([{<".contains(open) {
                let second = self.rest.find(|(_, c)| !c.is_whitespace());
                self.skip(second.map_or(open, |(_, c)| c));
            } else {
                self.skip(open);
            }
        }
        true
    }
}

fn tokens(text: &str) -> Vec<Token<'_>> {
    let mut signs = Signs {
        text,
        rest: text.char_indices().peekable(),
    };
    let mut found = vec![Token::Sign('\n')];
    while let Some((at, c)) = signs.rest.next() {
        let last = found.last().copied().unwrap_or(Token::Text);
        let token = match c {
            '\'' | '"' | '`' => {
                signs.skip(c);
                Token::Text
            }
            '#' if text.get(..at).is_some_and(|before| {
                before.is_empty() || before.ends_with(char::is_whitespace)
            }) =>
            {
                while signs.rest.peek().is_some_and(|(_, c)| *c != '\n') {
                    signs.rest.next();
                }
                continue;
            }
            '/' if starts_pattern(last) => {
                signs.skip(c);
                Token::Text
            }
            _ if c.is_alphanumeric() || c == '_' => {
                let word = signs.word(at);
                let is_name = matches!(last, Token::Sign('$' | '@' | '%' | '-' | '.' | '&' | ':'));
                if QUOTES.contains(&word) && !is_name && signs.quoted(word) {
                    Token::Text
                } else {
                    Token::Word(word)
                }
            }
            _ if c.is_whitespace() && c != '\n' => continue,
            _ => Token::Sign(c),
        };
        found.push(token);
    }
    found
}

fn starts_pattern(last: Token<'_>) -> bool {
    match last {
        Token::Word(word) => BEFORE_PATTERN.contains(&word),
        Token::Sign(sign) => !matches!(sign, ')' | ']' | '}'),
        Token::Text => false,
    }
}

struct Block {
    around: Around,
    /// The first wait of the statement when the block is that of `do`, which a loop word can follow.
    statement: Option<usize>,
}

/// Perl and Ruby have no grammar here: a wait counts only where a statement starts.
pub(super) fn waits(text: &str) -> Vec<Wait> {
    let tokens = tokens(text);
    let mut found: Vec<(Around, f64)> = Vec::new();
    let mut blocks: Vec<Block> = Vec::new();
    let mut around = Around::NONE;
    let mut next = None;
    let (mut statement, mut is_start, mut after_do) = (0, true, false);
    let mut at = 0;
    while let Some(token) = tokens.get(at).copied() {
        let last = at.checked_sub(1).map(|last| tokens[last]);
        let is_name = matches!(last, Some(Token::Sign('$' | '@' | '%' | '-' | '&' | '>')));
        at += 1;
        let ahead = &tokens[at..];
        let was_do = std::mem::take(&mut after_do);
        match token {
            Token::Sign('{') => {
                let is_do = last == Some(Token::Word("do"));
                blocks.push(Block {
                    around,
                    statement: is_do.then_some(statement),
                });
                around = around.with(next.take().unwrap_or(Rounds::Known(1.0)));
                (statement, is_start) = (found.len(), true);
            }
            Token::Sign('}') => {
                let block = blocks.pop();
                let first = block.as_ref().and_then(|block| block.statement);
                around = block.map_or(Around::NONE, |block| block.around);
                (statement, is_start) = (first.unwrap_or(found.len()), true);
                after_do = first.is_some();
            }
            Token::Sign(';' | '\n') => (statement, is_start) = (found.len(), true),
            Token::Word(word @ ("while" | "until" | "for" | "foreach")) if !is_name => {
                let is_after = !is_start || was_do;
                let head = head(ahead, is_after);
                let rounds = head_rounds(word, &ahead[..head]);
                if is_after {
                    for (around, _) in &mut found[statement..] {
                        *around = around.with(rounds);
                    }
                } else {
                    around = begun(ahead.get(head), rounds, around, &mut next);
                }
                at += head;
                is_start = false;
            }
            Token::Word("loop") if !is_name => {
                around = begun(ahead.first(), Rounds::Endless, around, &mut next);
                is_start = false;
            }
            Token::Word("times") if last == Some(Token::Sign('.')) => {
                let count = at.checked_sub(3).map(|at| tokens[at]).and_then(number);
                let rounds = count.map_or(Rounds::Unknown, Rounds::Known);
                around = begun(ahead.first(), rounds, around, &mut next);
                is_start = false;
            }
            Token::Word(name @ ("sleep" | "usleep" | "select"))
                if is_start || last == Some(Token::Sign(':')) =>
            {
                found.extend(slept(name, ahead).map(|seconds| (around, seconds)));
                is_start = false;
            }
            Token::Word("and" | "or" | "do" | "then" | "else" | "begin")
            | Token::Sign('&' | '|') => is_start = true,
            _ => is_start = false,
        }
    }
    let waits = found.into_iter();
    waits
        .map(|(around, seconds)| around.wait(seconds))
        .collect()
}

/// A loop word before its body. Without a brace, as in Ruby, the loop holds all that follows.
fn begun(
    body: Option<&Token<'_>>,
    rounds: Rounds,
    around: Around,
    next: &mut Option<Rounds>,
) -> Around {
    match body {
        Some(Token::Sign('{')) => {
            *next = Some(rounds);
            around
        }
        Some(Token::Word("do") | Token::Sign('\n' | ';')) => around.with(rounds),
        _ => around,
    }
}

/// The length of what stands between a loop word and its body, or the end of its statement.
fn head(ahead: &[Token<'_>], is_after: bool) -> usize {
    let mut depth = 0_usize;
    let end = ahead.iter().position(|token| match token {
        Token::Sign('{') if depth == 0 && !is_after => true,
        Token::Sign('(' | '[' | '{') => {
            depth += 1;
            false
        }
        Token::Sign(')' | ']' | '}') if depth > 0 => {
            depth -= 1;
            false
        }
        Token::Sign(';' | '\n' | '}') | Token::Word("do") => depth == 0,
        _ => false,
    });
    end.unwrap_or(ahead.len())
}

fn head_rounds(word: &str, head: &[Token<'_>]) -> Rounds {
    let compares = head.windows(2).any(|two| {
        matches!(two, [Token::Sign('<' | '>'), after]
            if !matches!(after, Token::Word("STDIN")) && *after != Token::Sign('>'))
    });
    if ["while", "until"].contains(&word) {
        return if compares {
            Rounds::Unknown
        } else {
            Rounds::Endless
        };
    }
    let is_empty = |two: &[Token<'_>]| matches!(two, [Token::Sign(';'), Token::Sign(';')]);
    if head.windows(2).any(is_empty) {
        return Rounds::Endless;
    }
    let mut parts = head.windows(4);
    let range = parts.find_map(|part| match part {
        [from, Token::Sign('.'), Token::Sign('.'), to] => {
            Some(number(*from)?.mul_add(-1.0, number(*to)?) + 1.0)
        }
        _ => None,
    });
    let is_plain = |token: &Token<'_>| {
        matches!(token, Token::Text | Token::Sign(',' | '(' | ')')) || number(*token).is_some()
    };
    let from = head.iter().position(|token| *token == Token::Sign('('));
    let list = head.get(from.unwrap_or(head.len())..).unwrap_or_default();
    let list = list.iter().filter(|_| list.iter().all(is_plain));
    let commas = list.map(|token| match token {
        Token::Sign('(' | ',') => 1.0,
        _ => 0.0,
    });
    let count = range.unwrap_or_else(|| commas.sum());
    if count > 0.0 {
        Rounds::Known(count)
    } else {
        Rounds::Unknown
    }
}

fn number(token: Token<'_>) -> Option<f64> {
    let Token::Word(word) = token else {
        return None;
    };
    let starts = word.starts_with(|c: char| c.is_ascii_digit());
    word.replace('_', "").parse().ok().filter(|_| starts)
}

/// The seconds of a wait; none for a `select` that waits for something else.
fn slept(name: &str, after: &[Token<'_>]) -> Option<f64> {
    let mut after = after.iter().copied().peekable();
    after.next_if_eq(&Token::Sign('('));
    if name == "select" {
        for _ in 0..3 {
            after.next_if_eq(&Token::Word("undef"))?;
            after.next_if_eq(&Token::Sign(','))?;
        }
    }
    let mut seconds = after.next().and_then(number);
    while after.next_if_eq(&Token::Sign('*')).is_some() {
        let by = after.next().and_then(number);
        seconds = seconds.zip(by).map(|(seconds, by)| seconds * by);
    }
    let unit = if name == "usleep" { 1e6 } else { 1.0 };
    Some(seconds.map_or(UNKNOWN_SECONDS, |seconds| seconds / unit))
}
