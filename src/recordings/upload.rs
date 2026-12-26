//! Whether an upload keeps a folder, and whether its condition lets it run after a failed test.

use globset::GlobBuilder;

const ROOTS: [&str; 4] = [
    "${{ github.workspace }}",
    "${{github.workspace}}",
    "${CI_PROJECT_DIR}",
    "$CI_PROJECT_DIR",
];

/// A part that only the run knows counts as any name.
fn pattern(path: &str) -> Vec<String> {
    let mut path = path.trim().to_owned();
    for root in ROOTS {
        path = path.replace(root, ".");
    }
    while let Some(start) = path.find("${{")
        && let Some(length) = path.get(start..).and_then(|rest| rest.find("}}"))
    {
        path.replace_range(start..start + length + 2, "*");
    }
    path.split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .map(|part| {
            if part.contains('$') {
                "*".to_owned()
            } else {
                part.to_owned()
            }
        })
        .collect()
}

/// A name against a pattern with `*`.
pub(super) fn like(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    let Some(mut rest) = parts.next().and_then(|head| name.strip_prefix(head)) else {
        return false;
    };
    let mut parts: Vec<&str> = parts.collect();
    let Some(tail) = parts.pop() else {
        return rest.is_empty();
    };
    for part in parts {
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = rest.get(at + part.len()..).unwrap_or_default();
    }
    rest.ends_with(tail)
}

/// The pattern names the path or a folder above it, so all below the path is taken.
fn takes(pattern: &[String], path: &[&str]) -> bool {
    let Some((first, rest)) = pattern.split_first() else {
        return true;
    };
    if first == "**" {
        return takes(rest, path)
            || path
                .split_first()
                .is_some_and(|(_, below)| takes(pattern, below));
    }
    match path.split_first() {
        Some((name, below)) => like(first, name) && takes(rest, below),
        None => pattern.iter().all(|part| part == "*" || part == "**"),
    }
}

/// Whether a GitLab `exclude` pattern matches this file. `None` for a variable or a bad glob.
pub(super) fn matches(pattern: &str, file: &str) -> Option<bool> {
    let mut pattern = pattern.trim().to_owned();
    for root in ROOTS {
        pattern = pattern.replace(root, ".");
    }
    let pattern = pattern.trim_start_matches("./");
    if pattern.contains('$') {
        return None;
    }
    let glob = GlobBuilder::new(pattern).literal_separator(true).build();
    Some(glob.ok()?.compile_matcher().is_match(file))
}

/// `None` when a path of the upload is only a value of the run.
pub(super) fn holds(paths: &[String], folder: &str) -> Option<bool> {
    let parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    let mut is_unknown = false;
    let mut is_held = false;
    for path in paths {
        if let Some(left_out) = path.trim().strip_prefix('!') {
            if takes(&pattern(left_out), &parts) {
                return Some(false);
            }
            continue;
        }
        let found = pattern(path);
        if !found.is_empty() && found.iter().all(|part| part == "*") && path.contains('$') {
            is_unknown = true;
        } else if !path.trim().is_empty() && takes(&found, &parts) {
            is_held = true;
        }
    }
    (is_held || !is_unknown).then_some(is_held)
}

/// The state of a job whose test step failed.
pub(super) struct Failed<'a> {
    /// The id of the step that runs the tests.
    pub(super) step: Option<&'a str>,
    /// The job goes on and counts as passed.
    pub(super) is_allowed: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Word(String),
    Text(String),
    Sign(&'static str),
}

const SIGNS: [&str; 11] = ["&&", "||", "==", "!=", "<=", ">=", "!", "(", ")", "<", ">"];

fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut rest = text.trim();
    let mut found = Vec::new();
    while !rest.is_empty() {
        if let Some(sign) = SIGNS.iter().find(|sign| rest.starts_with(**sign)) {
            found.push(Token::Sign(sign));
            rest = rest.strip_prefix(sign)?.trim_start();
        } else if let Some(after) = rest.strip_prefix('\'') {
            let (inside, after) = after.split_once('\'')?;
            found.push(Token::Text(inside.to_owned()));
            rest = after.trim_start();
        } else if let Some(after) = rest.strip_prefix(',') {
            rest = after.trim_start();
        } else {
            let is_word = |c: char| c.is_alphanumeric() || "_-.[]*'".contains(c);
            let end = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
            if end == 0 {
                return None;
            }
            let (word, after) = rest.split_at_checked(end)?;
            found.push(Token::Word(word.to_owned()));
            rest = after.trim_start();
        }
    }
    Some(found)
}

/// A value of the expression: a truth, a text, or one that only the run knows.
#[derive(Clone)]
enum Value {
    Truth(Option<bool>),
    Text(String),
}

impl Value {
    fn truth(&self) -> Option<bool> {
        match self {
            Value::Truth(truth) => *truth,
            Value::Text(text) => Some(!text.is_empty()),
        }
    }
}

const DEEPEST: usize = 60;

struct Reader<'a> {
    tokens: Vec<Token>,
    at: usize,
    depth: usize,
    is_cut: bool,
    state: &'a Failed<'a>,
}

impl Reader<'_> {
    fn eat(&mut self, sign: &str) -> bool {
        let is_next = matches!(self.tokens.get(self.at), Some(Token::Sign(next)) if *next == sign);
        self.at += usize::from(is_next);
        is_next
    }

    fn either(&mut self) -> Value {
        let mut value = self.both();
        while self.eat("||") {
            let other = self.both().truth();
            let joined = match (value.truth(), other) {
                (Some(true), _) | (_, Some(true)) => Some(true),
                (Some(false), Some(false)) => Some(false),
                _ => None,
            };
            value = Value::Truth(joined);
        }
        value
    }

    fn both(&mut self) -> Value {
        let mut value = self.compared();
        while self.eat("&&") {
            let other = self.compared().truth();
            let joined = match (value.truth(), other) {
                (Some(false), _) | (_, Some(false)) => Some(false),
                (Some(true), Some(true)) => Some(true),
                _ => None,
            };
            value = Value::Truth(joined);
        }
        value
    }

    fn compared(&mut self) -> Value {
        let value = self.one();
        for (sign, is_equal) in [("==", true), ("!=", false)] {
            if self.eat(sign) {
                let other = self.one();
                return Value::Truth(match (value, other) {
                    (Value::Text(one), Value::Text(two)) => {
                        Some(one.eq_ignore_ascii_case(&two) == is_equal)
                    }
                    (Value::Truth(Some(one)), Value::Truth(Some(two))) => {
                        Some((one == two) == is_equal)
                    }
                    _ => None,
                });
            }
        }
        value
    }

    /// Below `DEEPEST` nothing more is read, and the whole condition has no answer.
    fn one(&mut self) -> Value {
        if self.depth == DEEPEST {
            self.at = self.tokens.len();
            self.is_cut = true;
            return Value::Truth(None);
        }
        self.depth += 1;
        let value = self.inner();
        self.depth -= 1;
        value
    }

    fn inner(&mut self) -> Value {
        if self.eat("!") {
            return Value::Truth(self.one().truth().map(|truth| !truth));
        }
        if self.eat("(") {
            let value = self.either();
            self.eat(")");
            return value;
        }
        let token = self.tokens.get(self.at).cloned();
        self.at += 1;
        match token {
            Some(Token::Text(text)) => Value::Text(text),
            Some(Token::Word(word)) => {
                if self.eat("(") {
                    while self.at < self.tokens.len() && !self.eat(")") {
                        self.either();
                    }
                    return Value::Truth(self.status(&word));
                }
                self.word(&word)
            }
            _ => Value::Truth(None),
        }
    }

    fn status(&self, name: &str) -> Option<bool> {
        match name.to_ascii_lowercase().as_str() {
            "always" => Some(true),
            "failure" => Some(!self.state.is_allowed),
            "success" => Some(self.state.is_allowed),
            "cancelled" => Some(false),
            _ => None,
        }
    }

    fn word(&self, word: &str) -> Value {
        match word {
            "true" => return Value::Truth(Some(true)),
            "false" => return Value::Truth(Some(false)),
            _ => {}
        }
        let of_test = self.state.step.and_then(|step| {
            word.strip_prefix("steps.")?
                .strip_prefix(step)?
                .strip_prefix('.')
        });
        match of_test {
            Some("outcome") => Value::Text("failure".into()),
            Some("conclusion") if self.state.is_allowed => Value::Text("success".into()),
            Some("conclusion") => Value::Text("failure".into()),
            _ => Value::Truth(None),
        }
    }
}

/// Whether a step with this `if` runs after the failed test. `None` when only the run knows.
pub(super) fn runs(condition: Option<&str>, state: &Failed<'_>) -> Option<bool> {
    let text = condition.unwrap_or("success()").trim();
    let text = text
        .strip_prefix("${{")
        .and_then(|inner| inner.strip_suffix("}}"))
        .unwrap_or(text);
    let tokens = tokens(text)?;
    let asks_status = tokens.iter().any(|token| {
        matches!(token, Token::Word(word) if ["always", "failure", "success", "cancelled"]
            .contains(&word.to_ascii_lowercase().as_str()))
    });
    let mut reader = Reader {
        tokens,
        at: 0,
        depth: 0,
        is_cut: false,
        state,
    };
    let truth = reader.either().truth();
    if reader.is_cut || reader.at < reader.tokens.len() {
        return None;
    }
    // A host runs a step with no status function only while the job passes.
    match (asks_status, state.is_allowed) {
        (true, _) | (false, true) => truth,
        (false, false) => Some(false),
    }
}
