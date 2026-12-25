use crate::code::Code;
use fancy_regex::Regex;
use std::sync::LazyLock;

/// Stands for a value that comes from the sign-in token.
const CLAIMS: &str = "\u{1}";
const COLUMN: &str = r"(?i)\bjsonb\b|->>|#>>";
/// The parts of an SQL text that keep a value of the token: a bracket, a cast and a step into it.
const KEEPS: [&str; 4] = [
    r"(?i)\bauth\.jwt\s*\(\s*\)",
    r"(?i)(?<![\w$])\(\s*(?:select\s+)?\x01\s*\)",
    r"(?i)\x01(?:\s*::\s*jsonb?\b)+",
    r"\x01(?:\s*(?:->|#>)(?!>)\s*(?:\\?'[^'\\]*\\?'|\d+))+",
];
const LIST: &str = r"(?i)\bjsonb?_array_elements\s*\(\s*\x01\s*\)\s+(?:as\s+)?(?!(?:on|where|cross|left|right|inner|join|with|group|order|limit|union)\b)(\w+)";
const READ: &str = r"\x01\s*(?:->>|#>>)";

const ROUNDS: usize = 64;

struct Forms {
    column: Regex,
    keeps: Vec<Regex>,
    list: Regex,
    read: Regex,
}

static FORMS: LazyLock<Option<Forms>> = LazyLock::new(|| {
    let read = |form: &str| Regex::new(form).ok();
    Some(Forms {
        column: read(COLUMN)?,
        keeps: KEEPS.iter().map(|form| read(form)).collect::<Option<_>>()?,
        list: read(LIST)?,
        read: read(READ)?,
    })
});

/// Each text on the line reads JSON only from the claims of the sign-in token and from no column.
pub(super) fn are_read(code: Code<'_>, row: usize) -> bool {
    let Some(forms) = FORMS.as_ref() else {
        return false;
    };
    let nodes = code.across(row);
    let is_call = nodes.iter().any(|node| {
        node.start_position().row == row
            && node.kind().contains("identifier")
            && (code.said(*node) == "jsonb" || code.imported(code.said(*node)) == Some("jsonb"))
    });
    let mut texts = nodes
        .iter()
        .filter(|node| matches!(node.kind(), "string" | "template_string" | "string_literal"))
        .map(|node| code.said(*node))
        .filter(|text| forms.column.is_match(text).unwrap_or(true))
        .peekable();
    !is_call && texts.peek().is_some() && texts.all(|text| reads_only_claims(forms, text))
}

fn reads_only_claims(forms: &Forms, text: &str) -> bool {
    let mut text = text.to_owned();
    // Deeper nesting than this keeps the finding, so the time stays in step with the text.
    for _ in 0..ROUNDS {
        let before = text.clone();
        for form in &forms.keeps {
            text = form.replace_all(&text, CLAIMS).into_owned();
        }
        if let Some(named) = element(forms, &text) {
            text = named;
        }
        if text == before {
            break;
        }
    }
    let left = forms.read.replace_all(&text, "");
    !forms.column.is_match(left.as_ref()).unwrap_or(true)
}

/// The text with the name of a list element as a value of the token, when the text gives that name one time.
fn element(forms: &Forms, text: &str) -> Option<String> {
    let found = forms.list.captures(text).ok()??;
    let (whole, name) = (found.get(0)?, found.get(1)?.as_str());
    let start = found.get(1)?.start();
    let step = format!(r"(?<![\w.$]){name}(?:\.value)?(?=\s*(?:->|#>|::))");
    let uses = Regex::new(&step).ok()?;
    let rest = text.get(whole.end()..)?;
    let other = Regex::new(&format!(r"(?i)(?<![\w.$]){name}\b(?!\s*(?:->|#>|::|\.))")).ok()?;
    let is_one = !other.is_match(rest).ok()? && !other.is_match(text.get(..start)?).ok()?;
    // The name ends with the brackets that hold its list.
    let (from, to) = bracket(text, whole.start());
    let inside = uses.replace_all(text.get(from..to)?, CLAIMS);
    let used = format!("{}{inside}{}", text.get(..from)?, text.get(to..)?);
    is_one.then_some(used)
}

/// The inside of the innermost brackets around `at`, or the whole text.
fn bracket(text: &str, at: usize) -> (usize, usize) {
    let mut open = Vec::new();
    let mut around = None;
    for (place, sign) in text.bytes().enumerate() {
        match sign {
            b'(' => open.push(place + 1),
            b')' => {
                let from = open.pop().unwrap_or(0);
                if from <= at && at <= place {
                    around = Some((from, place));
                    break;
                }
            }
            _ => {}
        }
    }
    around.unwrap_or((0, text.len()))
}
