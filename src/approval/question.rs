use super::reader;
use crate::tools::sha256_hex;
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Choice,
    #[default]
    Act,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Choice {
    pub label: String,
    pub consequence: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Question {
    pub act: String,
    pub scope: String,
    pub question: String,
    pub options: Vec<Choice>,
    /// The number of an option, from 1.
    pub recommended: usize,
    #[serde(default)]
    pub kind: Kind,
}

/// Default_Ignorable_Code_Point and the general category Cf of Unicode 17.0.0
/// (DerivedCoreProperties.txt, DerivedGeneralCategory.txt), with U+2028 and U+2029.
const SHOWS_NOTHING: [RangeInclusive<char>; 25] = [
    '\u{ad}'..='\u{ad}',
    '\u{34f}'..='\u{34f}',
    '\u{600}'..='\u{605}',
    '\u{61c}'..='\u{61c}',
    '\u{6dd}'..='\u{6dd}',
    '\u{70f}'..='\u{70f}',
    '\u{890}'..='\u{891}',
    '\u{8e2}'..='\u{8e2}',
    '\u{115f}'..='\u{1160}',
    '\u{17b4}'..='\u{17b5}',
    '\u{180b}'..='\u{180f}',
    '\u{200b}'..='\u{200f}',
    '\u{2028}'..='\u{202e}',
    '\u{2060}'..='\u{206f}',
    '\u{3164}'..='\u{3164}',
    '\u{fe00}'..='\u{fe0f}',
    '\u{feff}'..='\u{feff}',
    '\u{ffa0}'..='\u{ffa0}',
    '\u{fff0}'..='\u{fffb}',
    '\u{110bd}'..='\u{110bd}',
    '\u{110cd}'..='\u{110cd}',
    '\u{13430}'..='\u{1343f}',
    '\u{1bca0}'..='\u{1bca3}',
    '\u{1d173}'..='\u{1d17a}',
    '\u{e0000}'..='\u{e0fff}',
];

/// Whether a person sees nothing at the place of this character.
pub(crate) fn shows_nothing(c: char) -> bool {
    SHOWS_NOTHING.iter().any(|range| range.contains(&c))
}

/// Characters that change what a terminal or a person sees around them. The sign that only asks for
/// the coloured form of an emoji is none.
pub(crate) fn is_hidden(c: char) -> bool {
    c.is_control() || c != '\u{fe0f}' && shows_nothing(c)
}

impl Question {
    /// The built-in question whose yes lets the recommended option of a choice be taken.
    pub(super) fn standing() -> Question {
        let option = |label: &str, consequence: &str| Choice {
            label: label.into(),
            consequence: consequence.into(),
        };
        Question {
            act: "standing:recommended".into(),
            scope: "this project".into(),
            question: "Take the recommended option from now on?".into(),
            options: vec![
                option(
                    "Yes",
                    "The recommended option of each choice in this project is taken without a question. An act still needs your yes.",
                ),
                option("No", "You are asked each choice."),
            ],
            recommended: 2,
            kind: Kind::Act,
        }
    }

    pub(super) fn read(text: &str) -> Result<Question, String> {
        let question: Question = serde_json::from_str(text).map_err(|why| {
            format!("the question is not a record that `hard-eng ask` reads: {why}. {FORM}")
        })?;
        match question.fault() {
            Some(why) => Err(format!("{why}. {FORM}")),
            None => Ok(question),
        }
    }

    fn fault(&self) -> Option<String> {
        let mut texts = vec![
            ("act", &self.act, 200),
            ("scope", &self.scope, 200),
            ("question", &self.question, 1000),
        ];
        for option in &self.options {
            texts.push(("label", &option.label, 80));
            texts.push(("consequence", &option.consequence, 400));
        }
        for (name, text, most) in texts {
            if text.trim() != text || text.is_empty() {
                return Some(format!("`{name}` is empty, or starts or ends with a space"));
            }
            if text.chars().count() > most {
                return Some(format!("`{name}` has more than {most} characters"));
            }
            if text.contains(is_hidden) {
                return Some(format!(
                    "`{name}` holds a line end or a character that is not seen"
                ));
            }
        }
        if !(2..=4).contains(&self.options.len()) {
            return Some("`options` does not hold 2 to 4 options".into());
        }
        if self.option(self.recommended).is_none() {
            return Some("`recommended` is not the number of an option, from 1".into());
        }
        if self.act.starts_with("standing:") {
            return Some(
                "an act that starts with `standing:` is kept for `hard-eng ask --standing`".into(),
            );
        }
        if is_vague(&self.scope) {
            return Some(format!(
                "the scope {:?} fits each later task too, so name the one that you mean, such as `branch fix/login`",
                self.scope
            ));
        }
        let labels: Vec<String> = self
            .options
            .iter()
            .map(|o| reader::plain(&o.label))
            .collect();
        for (at, label) in labels.iter().enumerate() {
            if labels.iter().skip(at + 1).any(|other| other == label) {
                return Some(format!("two options have the label {label:?}"));
            }
            if label.is_empty() || reader::number(label).is_some() {
                return Some(format!("the label {label:?} is a number or holds no word"));
            }
            if label.contains("recommended") {
                return Some("a label says `recommended`, and the program adds that mark".into());
            }
            let first = label.split(|c: char| !c.is_alphanumeric()).next();
            let says_yes = first == Some("yes");
            if self.kind == Kind::Choice && (says_yes || first == Some("no")) {
                return Some(
                    "a label of a choice starts with yes or no, and such a question is an `act`"
                        .into(),
                );
            }
            if self.kind == Kind::Act && says_yes != (at == 0) {
                return Some("an act has its yes in option 1 only: the label of option 1 starts with `Yes`, and no other label does".into());
            }
        }
        None
    }

    pub(super) fn option(&self, number: usize) -> Option<&Choice> {
        self.options.get(number.checked_sub(1)?)
    }

    pub(super) fn digest(&self) -> String {
        sha256_hex(serde_json::json!(self).to_string().as_bytes())
    }

    pub(super) fn id(&self) -> String {
        self.digest().chars().take(8).collect()
    }

    /// Whether a text is the question, as it was asked or as it is printed.
    pub(super) fn is_shown_as(&self, text: &str) -> bool {
        let text = text.trim();
        text == self.question || text == self.heading()
    }

    fn heading(&self) -> String {
        format!("{} (question {})", self.question, self.id())
    }

    /// The text for the person.
    pub(super) fn text(&self) -> String {
        let id = self.id();
        let mut lines = vec![self.heading()];
        for (option, number) in self.options.iter().zip(1..) {
            let mark = if number == self.recommended {
                " (recommended)"
            } else {
                ""
            };
            lines.push(format!(
                "{number}. {}{mark}: {}",
                option.label, option.consequence
            ));
        }
        lines.push(format!("It covers: {}, for {}.", self.act, self.scope));
        lines.push(format!(
            "Answer with the number of an option, or with `{id} <number>`."
        ));
        lines.join("\n")
    }
}

pub(super) const FORM: &str = r#"Next step: correct the record and run the command again. A record that works: {"act": "skip:real-service", "scope": "branch fix/login", "question": "Skip the run against the real service?", "options": [{"label": "Yes", "consequence": "The change ships without that run."}, {"label": "No", "consequence": "The task waits for the service."}], "recommended": 2, "kind": "act"}. In a `choice`, no label starts with yes or no."#;

/// Whether the scope names no one task, such as `this branch`, `the task` or `here`.
fn is_vague(scope: &str) -> bool {
    let words = reader::plain(scope);
    let mut words = words.split(' ').peekable();
    words.next_if(|word| ["this", "the", "my", "our"].contains(word));
    words.next_if(|word| ["current", "same"].contains(word));
    let kinds = [
        "task", "ticket", "feature", "work", "branch", "session", "change", "pr", "worktree",
        "commit", "here", "now", "it", "this", "that",
    ];
    let is_pull = words.next_if(|word| *word == "pull").is_some();
    let last = words.next().unwrap_or_default();
    let is_kind = kinds.contains(&last) || is_pull && last == "request" || last.is_empty();
    is_kind && words.next().is_none()
}
