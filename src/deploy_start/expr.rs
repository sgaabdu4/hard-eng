//! The conditions of the two hosts, read into one tree and worked out with every value that can occur.

use fancy_regex::Regex;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Value {
    Null,
    /// A variable of GitLab that nobody sets. It is not equal to an empty text.
    Absent,
    Bool(bool),
    Number(f64),
    Text(String),
    /// A text with `UNKNOWN` in each place that the files do not tell.
    Shaped(String),
    List(Vec<Value>),
    /// Any value: a person or the content of the change sets it.
    Free,
    /// True, and nothing else is known.
    Truthy,
    /// A value that can depend on how the run started.
    Hidden,
}

/// Every value that one expression can have in one kind of run.
pub(super) type Values = Vec<Value>;

const MOST_VALUES: usize = 128;
/// Stands in no text of a YAML file.
pub(super) const UNKNOWN: char = '\0';

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Can {
    pub(super) yes: bool,
    pub(super) no: bool,
    pub(super) hidden: bool,
}

impl Can {
    pub(super) const YES: Can = Can {
        yes: true,
        no: false,
        hidden: false,
    };
    pub(super) const NO: Can = Can {
        yes: false,
        no: true,
        hidden: false,
    };
    pub(super) const FREE: Can = Can {
        yes: true,
        no: true,
        hidden: false,
    };
    pub(super) const HIDDEN: Can = Can {
        yes: false,
        no: false,
        hidden: true,
    };

    pub(super) fn of(values: &[Value]) -> Can {
        let mut can = Can::default();
        for value in values {
            match value {
                Value::Free => {
                    can.yes = true;
                    can.no = true;
                }
                Value::Hidden => can.hidden = true,
                Value::Null | Value::Absent | Value::Bool(false) => can.no = true,
                Value::Number(number) if *number == 0.0 || number.is_nan() => can.no = true,
                Value::Text(text) if text.is_empty() => can.no = true,
                _ => can.yes = true,
            }
        }
        can
    }

    fn is_only_no(self) -> bool {
        self == Can::NO
    }

    pub(super) fn and(self, other: Can) -> Can {
        if self.is_only_no() || other.is_only_no() {
            return Can::NO;
        }
        Can {
            yes: self.yes && other.yes,
            no: self.no || other.no,
            hidden: (self.hidden && (other.yes || other.hidden)) || (other.hidden && self.yes),
        }
    }

    pub(super) fn or(self, other: Can) -> Can {
        self.not().and(other.not()).not()
    }

    pub(super) fn not(self) -> Can {
        Can {
            yes: self.no,
            no: self.yes,
            hidden: self.hidden,
        }
    }

    pub(super) fn values(self) -> Values {
        let mut values = Values::new();
        if self.yes {
            values.push(Value::Bool(true));
        }
        if self.no {
            values.push(Value::Bool(false));
        }
        if self.hidden {
            values.push(Value::Hidden);
        }
        values
    }
}

pub(super) fn text(value: &str) -> Values {
    vec![Value::Text(value.to_owned())]
}

fn settled(values: Values) -> Values {
    let mut kept = Values::new();
    for value in values {
        if !kept.contains(&value) {
            kept.push(value);
        }
    }
    if kept.len() > MOST_VALUES {
        return vec![Value::Hidden];
    }
    kept
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialect {
    GitHub,
    GitLab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sign {
    Equal,
    Unequal,
    Matches,
    Differs,
    Order,
}

/// A pattern between slashes. The host refuses one that it cannot read.
#[derive(Debug, Clone)]
pub(super) struct Pattern {
    pub(super) body: String,
    made: Option<Regex>,
}

impl PartialEq for Pattern {
    fn eq(&self, other: &Pattern) -> bool {
        self.body == other.body
    }
}

impl Pattern {
    pub(super) fn of(body: String) -> Pattern {
        Pattern {
            made: Regex::new(&body).ok(),
            body,
        }
    }

    /// The pattern that a text such as `/^main$/i` holds.
    pub(super) fn read(text: &str) -> Option<Pattern> {
        let (body, left) = pattern(text.strip_prefix('/')?)?;
        left.is_empty().then(|| Pattern::of(body))
    }

    pub(super) fn matches(&self, text: &str) -> Can {
        let answer = self.made.as_ref().and_then(|it| it.is_match(text).ok());
        answer.map_or(Can::HIDDEN, is)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Expr {
    Literal(Value),
    Pattern(Pattern),
    Name(String),
    Call(String, Vec<Expr>),
    Not(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Compare(Box<Expr>, Sign, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Literal(Value),
    Pattern(Pattern),
    Name(String),
    Mark(&'static str),
}

const MARKS: [&str; 15] = [
    "&&", "||", "==", "!=", "=~", "!~", "<=", ">=", "<", ">", "!", "(", ")", ",", "[",
];

fn tokens(source: &str, dialect: Dialect) -> Option<Vec<Token>> {
    let mut found = Vec::new();
    let mut rest = source.trim_start();
    while let Some(first) = rest.chars().next() {
        let after = rest.get(first.len_utf8()..)?;
        let is_pattern = first == '/' && dialect == Dialect::GitLab;
        if is_pattern {
            let (body, left) = pattern(after)?;
            found.push(Token::Pattern(Pattern::of(body)));
            rest = left;
        } else if first == '\'' || (first == '"' && dialect == Dialect::GitLab) {
            let (body, left) = quoted(after, first, dialect)?;
            found.push(Token::Literal(Value::Text(body)));
            rest = left;
        } else if let Some(mark) = MARKS.iter().find(|mark| rest.starts_with(**mark)) {
            found.push(Token::Mark(mark));
            rest = rest.get(mark.len()..)?;
        } else if matches!(first, ']' | '.' | '*') {
            found.push(Token::Mark(match first {
                ']' => "]",
                '.' => ".",
                _ => "*",
            }));
            rest = after;
        } else {
            let is_word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-');
            let start = usize::from(first == '$' || first == '-' || first == '+');
            let is_number = rest.get(start..)?.starts_with(|c: char| c.is_ascii_digit());
            let length = rest
                .get(start..)?
                .find(|c: char| !is_word(c) && !(is_number && c == '.'))
                .map_or(rest.len(), |end| end + start);
            if length <= start {
                return None;
            }
            found.push(word(rest.get(..length)?, dialect)?);
            rest = rest.get(length..)?;
        }
        rest = rest.trim_start();
    }
    Some(found)
}

fn pattern(after: &str) -> Option<(String, &str)> {
    let mut is_escaped = false;
    let end = after.char_indices().find_map(|(at, c)| {
        let is_end = c == '/' && !is_escaped;
        is_escaped = c == '\\' && !is_escaped;
        is_end.then_some(at)
    })?;
    let body = after.get(..end)?.replace("\\/", "/");
    let left = after.get(end + 1..)?;
    let flags = left
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(left.len());
    let set = left.get(..flags)?;
    let head = if set.is_empty() {
        String::new()
    } else {
        format!("(?{set})")
    };
    Some((head + &body, left.get(flags..)?))
}

fn quoted(after: &str, mark: char, dialect: Dialect) -> Option<(String, &str)> {
    let mut body = String::new();
    let mut rest = after;
    loop {
        let end = rest.find(mark)?;
        body.push_str(rest.get(..end)?);
        rest = rest.get(end + 1..)?;
        if dialect == Dialect::GitLab || !rest.starts_with(mark) {
            return Some((body, rest));
        }
        body.push(mark);
        rest = rest.get(1..)?;
    }
}

fn word(text: &str, dialect: Dialect) -> Option<Token> {
    if let Some(name) = text.strip_prefix('$') {
        return (dialect == Dialect::GitLab).then(|| Token::Name(name.to_owned()));
    }
    Some(match text {
        "null" if dialect == Dialect::GitLab => Token::Literal(Value::Absent),
        "null" => Token::Literal(Value::Null),
        "true" if dialect == Dialect::GitHub => Token::Literal(Value::Bool(true)),
        "false" if dialect == Dialect::GitHub => Token::Literal(Value::Bool(false)),
        _ if dialect == Dialect::GitLab => return None,
        _ => match text.parse::<f64>() {
            Ok(number) if text.starts_with(|c: char| !c.is_ascii_alphabetic()) => {
                Token::Literal(Value::Number(number))
            }
            _ if text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') => {
                Token::Name(text.to_ascii_lowercase())
            }
            _ => return None,
        },
    })
}

struct Reader {
    tokens: std::iter::Peekable<std::vec::IntoIter<Token>>,
    depth: usize,
    links: usize,
}

const DEEPEST: usize = 60;
/// A chain of conditions is as deep as it is long.
const MOST_LINKS: usize = 400;

impl Reader {
    fn takes(&mut self, mark: &'static str) -> bool {
        self.tokens.next_if_eq(&Token::Mark(mark)).is_some()
    }

    fn joins(&mut self, mark: &'static str) -> bool {
        let is_next = self.links < MOST_LINKS && self.takes(mark);
        self.links += usize::from(is_next);
        is_next
    }

    fn either(&mut self) -> Option<Expr> {
        let mut left = self.both()?;
        while self.joins("||") {
            left = Expr::Or(Box::new(left), Box::new(self.both()?));
        }
        Some(left)
    }

    fn both(&mut self) -> Option<Expr> {
        let mut left = self.compared()?;
        while self.joins("&&") {
            left = Expr::And(Box::new(left), Box::new(self.compared()?));
        }
        Some(left)
    }

    fn compared(&mut self) -> Option<Expr> {
        let mut left = self.single()?;
        while let Some((sign, _)) = [
            (Sign::Equal, "=="),
            (Sign::Unequal, "!="),
            (Sign::Matches, "=~"),
            (Sign::Differs, "!~"),
            (Sign::Order, "<="),
            (Sign::Order, ">="),
            (Sign::Order, "<"),
            (Sign::Order, ">"),
        ]
        .into_iter()
        .find(|(_, mark)| self.joins(mark))
        {
            left = Expr::Compare(Box::new(left), sign, Box::new(self.single()?));
        }
        Some(left)
    }

    fn single(&mut self) -> Option<Expr> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return None;
        }
        let found = match self.tokens.next()? {
            Token::Mark("!") => Expr::Not(Box::new(self.single()?)),
            Token::Mark("(") => {
                let inner = self.either()?;
                self.takes(")").then_some(inner)?
            }
            Token::Literal(value) => Expr::Literal(value),
            Token::Pattern(body) => Expr::Pattern(body),
            Token::Name(name) => self.named(name)?,
            Token::Mark(_) => return None,
        };
        self.depth -= 1;
        Some(found)
    }

    fn named(&mut self, mut name: String) -> Option<Expr> {
        if self.takes("(") {
            let mut given = Vec::new();
            while !self.takes(")") {
                if !given.is_empty() && !self.takes(",") {
                    return None;
                }
                given.push(self.either()?);
            }
            // A field of a result, such as `fromJSON(x).name`, is not followed.
            let mut is_field = false;
            while self.takes(".") || self.takes("[") {
                is_field = true;
                self.tokens.next()?;
                self.takes("]");
            }
            return Some(if is_field {
                Expr::Literal(Value::Hidden)
            } else {
                Expr::Call(name, given)
            });
        }
        loop {
            if self.takes(".") {
                match self.tokens.next()? {
                    Token::Name(part) => name = format!("{name}.{part}"),
                    Token::Mark("*") => name.push_str(".*"),
                    _ => return None,
                }
            } else if self.takes("[") {
                let part = match self.either()? {
                    Expr::Literal(Value::Text(part)) => part.to_ascii_lowercase(),
                    _ => "*".to_owned(),
                };
                name = format!("{name}.{part}");
                if !self.takes("]") {
                    return None;
                }
            } else {
                return Some(Expr::Name(name));
            }
        }
    }
}

pub(super) fn parse(source: &str, dialect: Dialect) -> Option<Expr> {
    let tokens = tokens(source, dialect)?;
    let mut reader = Reader {
        tokens: tokens.into_iter().peekable(),
        depth: 0,
        links: 0,
    };
    let read = reader.either()?;
    reader.tokens.next().is_none().then_some(read)
}

impl Expr {
    /// This expression and each one in it.
    pub(super) fn visit<'a>(&'a self, see: &mut dyn FnMut(&'a Expr)) {
        see(self);
        match self {
            Expr::Literal(_) | Expr::Name(_) | Expr::Pattern(_) => {}
            Expr::Call(_, given) => given.iter().for_each(|one| one.visit(see)),
            Expr::Not(one) => one.visit(see),
            Expr::And(one, two) | Expr::Or(one, two) | Expr::Compare(one, _, two) => {
                one.visit(see);
                two.visit(see);
            }
        }
    }

    pub(super) fn has_call(&self, names: &[&str]) -> bool {
        let mut is_found = false;
        self.visit(&mut |one| {
            is_found |= matches!(one, Expr::Call(name, _) if names.contains(&name.as_str()));
        });
        is_found
    }
}

/// What a host knows in one kind of run.
pub(super) trait World {
    fn name(&self, name: &str) -> Values;
    fn call(&self, name: &str) -> Option<Can>;
}

pub(super) fn worked(expr: &Expr, world: &dyn World) -> Values {
    settled(match expr {
        Expr::Literal(value) => vec![value.clone()],
        Expr::Pattern(_) => vec![Value::Hidden],
        Expr::Name(name) => world.name(name),
        Expr::Not(one) => Can::of(&worked(one, world)).not().values(),
        Expr::And(one, two) => joined(worked(one, world), &worked(two, world), true),
        Expr::Or(one, two) => joined(worked(one, world), &worked(two, world), false),
        Expr::Compare(one, sign, two) => compared(one, *sign, two, world),
        Expr::Call(name, given) => match world.call(name) {
            Some(can) => can.values(),
            None => {
                let given: Vec<Values> = given.iter().map(|one| worked(one, world)).collect();
                called(name, &given)
            }
        },
    })
}

/// `and` gives the left value when it is false and the right one when it is true; `or` the other way round.
fn joined(left: Values, right: &Values, is_and: bool) -> Values {
    let mut found = Values::new();
    let passes = |can: Can| if is_and { can } else { can.not() };
    let settles = passes(Can::of(right)).is_only_no();
    for value in left {
        let can = passes(Can::of(std::slice::from_ref(&value)));
        if can.hidden {
            let is_plain = right.iter().all(|one| matches!(one, Value::Bool(_)));
            if settles && (is_and || is_plain) {
                found.extend(right.iter().cloned());
            } else if settles {
                found.push(Value::Truthy);
            } else {
                found.push(Value::Hidden);
            }
            continue;
        }
        if can.no {
            found.push(value);
        }
        if can.yes {
            found.extend(right.iter().cloned());
        }
    }
    found
}

fn number(value: &Value) -> f64 {
    match value {
        Value::Null | Value::Absent => 0.0,
        Value::Bool(is_true) => f64::from(u8::from(*is_true)),
        Value::Number(number) => *number,
        Value::Text(text) if text.trim().is_empty() => 0.0,
        Value::Text(text) => text.trim().parse().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

fn is_equal(one: &Value, two: &Value) -> Can {
    let is_hidden = |one: &Value| matches!(one, Value::Hidden | Value::Shaped(_));
    let is_empty =
        |one: &Value| !matches!(one, Value::Free) && Can::of(std::slice::from_ref(one)) == Can::NO;
    match (one, two) {
        (Value::Truthy, other) | (other, Value::Truthy) if is_empty(other) => Can::NO,
        (one, two) if is_hidden(one) || is_hidden(two) => Can::HIDDEN,
        (Value::Truthy, _) | (_, Value::Truthy) => Can::HIDDEN,
        (Value::Free, _) | (_, Value::Free) => Can::FREE,
        (Value::Text(one), Value::Text(two)) => is(one.to_lowercase() == two.to_lowercase()),
        (Value::Absent, other) | (other, Value::Absent) => is(*other == Value::Absent),
        (Value::Null, Value::Null) => Can::YES,
        _ => is(number(one) == number(two)),
    }
}

fn is(answer: bool) -> Can {
    if answer { Can::YES } else { Can::NO }
}

/// The answers for each pair of values, in one.
fn across(one: &[Value], two: &[Value], ask: impl Fn(&Value, &Value) -> Can) -> Can {
    let mut all = Can::default();
    for left in one {
        for right in two {
            let can = ask(left, right);
            all.yes |= can.yes;
            all.no |= can.no;
            all.hidden |= can.hidden;
        }
    }
    all
}

fn compared(one: &Expr, sign: Sign, two: &Expr, world: &dyn World) -> Values {
    let left = worked(one, world);
    let can = match sign {
        Sign::Equal => across(&left, &worked(two, world), is_equal),
        Sign::Unequal => across(&left, &worked(two, world), is_equal).not(),
        Sign::Order => Can::HIDDEN,
        Sign::Matches | Sign::Differs => {
            let can = match two {
                Expr::Pattern(pattern) => matched(&left, pattern),
                other => across(&left, &worked(other, world), |left, right| match right {
                    Value::Text(text) => Pattern::read(text).map_or(Can::HIDDEN, |pattern| {
                        matched(std::slice::from_ref(left), &pattern)
                    }),
                    _ => Can::HIDDEN,
                }),
            };
            if sign == Sign::Matches {
                can
            } else {
                can.not()
            }
        }
    };
    can.values()
}

fn matched(values: &[Value], pattern: &Pattern) -> Can {
    across(values, &[Value::Null], |value, _| match value {
        Value::Free => Can::FREE,
        Value::Hidden | Value::Truthy | Value::Shaped(_) => Can::HIDDEN,
        Value::Text(text) => pattern.matches(text),
        _ => Can::NO,
    })
}

pub(super) fn plain(value: &Value) -> Option<String> {
    match value {
        Value::Null | Value::Absent => Some(String::new()),
        Value::Bool(is_true) => Some(is_true.to_string()),
        Value::Number(number) => Some(number.to_string()),
        Value::Text(text) => Some(text.clone()),
        Value::List(_) | Value::Free | Value::Truthy | Value::Hidden | Value::Shaped(_) => None,
    }
}

fn called(name: &str, given: &[Values]) -> Values {
    let asked = |ask: fn(&str, &str) -> bool| {
        let [one, two] = given else {
            return Can::HIDDEN;
        };
        across(one, two, |left, right| {
            let holds = |left: &Value| match (plain(left), plain(right)) {
                (Some(left), Some(right)) => is(ask(&left.to_lowercase(), &right.to_lowercase())),
                _ if matches!(left, Value::Free) || matches!(right, Value::Free) => Can::FREE,
                _ => Can::HIDDEN,
            };
            match left {
                Value::List(items) => items
                    .iter()
                    .map(|item| is_equal(item, right))
                    .fold(Can::NO, Can::or),
                _ => holds(left),
            }
        })
    };
    match name {
        "contains" => asked(|one, two| one.contains(two)).values(),
        "startswith" => asked(|one, two| one.starts_with(two)).values(),
        "endswith" => asked(|one, two| one.ends_with(two)).values(),
        "format" => formatted(given),
        "tojson" => vec![Value::Truthy],
        "fromjson" => match given {
            [one] => one.iter().map(from_json).collect(),
            _ => vec![Value::Hidden],
        },
        _ => vec![Value::Hidden],
    }
}

fn from_json(value: &Value) -> Value {
    let read = |value: &serde_json::Value| match value {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(is_true) => Value::Bool(*is_true),
        serde_json::Value::Number(number) => number.as_f64().map_or(Value::Hidden, Value::Number),
        serde_json::Value::String(text) => Value::Text(text.clone()),
        serde_json::Value::Array(_) | serde_json::Value::Object(_) => Value::Hidden,
    };
    let Value::Text(text) = value else {
        return Value::Hidden;
    };
    match serde_json::from_str(text) {
        Ok(serde_json::Value::Array(items)) => Value::List(items.iter().map(read).collect()),
        Ok(one) => read(&one),
        Err(_) => Value::Hidden,
    }
}

fn formatted(given: &[Values]) -> Values {
    let hidden = || vec![Value::Hidden];
    let Some((shape, parts)) = given.split_first() else {
        return hidden();
    };
    let [Value::Text(shape)] = shape.as_slice() else {
        return hidden();
    };
    let mut pieces = Vec::new();
    let mut rest = shape.as_str();
    while let Some(at) = rest.find(['{', '}']) {
        let Some((before, after)) = rest.split_at_checked(at) else {
            return hidden();
        };
        pieces.push(text(before));
        if let Some(left) = after.strip_prefix("{{").or(after.strip_prefix("}}")) {
            pieces.push(text(after.get(..1).unwrap_or_default()));
            rest = left;
            continue;
        }
        let place = after.strip_prefix('{').and_then(|it| it.split_once('}'));
        let Some((number, left)) = place else {
            return hidden();
        };
        let Some(values) = number.parse::<usize>().ok().and_then(|at| parts.get(at)) else {
            return hidden();
        };
        pieces.push(values.clone());
        rest = left;
    }
    pieces.push(text(rest));
    pieced(&pieces)
}

/// Each text that the pieces can give, one after the other.
pub(super) fn pieced(pieces: &[Values]) -> Values {
    let mut made = vec![String::new()];
    for values in pieces {
        let words: Vec<String> = values
            .iter()
            .map(|value| match value {
                Value::Shaped(text) => text.clone(),
                other => plain(other).unwrap_or_else(|| UNKNOWN.to_string()),
            })
            .collect();
        if made.len() * words.len() > MOST_VALUES {
            return vec![Value::Hidden];
        }
        made = made
            .iter()
            .flat_map(|text| words.iter().map(move |word| format!("{text}{word}")))
            .collect();
    }
    let read = |text: String| {
        if !text.contains(UNKNOWN) {
            Value::Text(text)
        } else if text.contains(char::is_alphabetic) {
            Value::Shaped(text)
        } else {
            Value::Hidden
        }
    };
    settled(made.into_iter().map(read).collect())
}
