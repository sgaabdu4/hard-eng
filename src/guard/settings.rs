use super::options::{Argument, Form, scan};
use super::shell::{self, Call, RUN_TIME, Reading, Word};
use super::{SHELLS, program, shell_texts, unwrap, values};
use std::collections::BTreeSet;

/// What a shell text sets, and the parts of it that cannot be read.
#[derive(Debug, Default)]
pub(crate) struct Settings {
    pub names: BTreeSet<String>,
    pub unread: BTreeSet<String>,
}

/// The most shell texts that the calls of one text may hold.
const MOST_NESTED: usize = 100;
const DECLARES: [&str; 5] = ["export", "declare", "typeset", "readonly", "local"];

/// Each variable that the text, or a shell text inside it, gives a value or takes away.
pub(crate) fn settings(text: &str) -> Settings {
    let mut found = Settings::default();
    let mut left = values::MOST;
    // The grammar keeps the halves of a word that a backslash splits, so the joined text is read too.
    let mut texts = vec![text.replace("\\\n", ""), text.to_owned()];
    let mut nested = 0;
    while let Some(text) = texts.pop() {
        let reading = match shell::read(&text) {
            Ok(reading) => reading,
            Err(why) => {
                found.cannot(&why);
                continue;
            }
        };
        if !reading.unread.is_empty() {
            found.cannot("a part that the shell grammar cannot read");
        }
        texts.extend(reading.quoted.iter().cloned());
        found.kept(&reading);
        for call in &reading.calls {
            for made in values::calls(&reading, call, &mut left) {
                let before = texts.len();
                found.call(&reading, made, &mut texts);
                nested += texts.len().saturating_sub(before);
                if nested > MOST_NESTED {
                    found.cannot("more shell texts inside the text than are read");
                    return found;
                }
            }
        }
    }
    found
}

impl Settings {
    fn cannot(&mut self, what: &str) {
        self.unread.insert(what.to_owned());
    }

    fn unset(&mut self, word: &Word) {
        if word.is_known() {
            self.set(&word.text);
        } else {
            self.cannot("a variable whose name is built at run time");
        }
    }

    /// Takes a word such as `NAME=value`, `NAME+=value` or a name alone.
    fn set(&mut self, word: &str) {
        let name = word.split(['=', '[', '+']).next().unwrap_or_default();
        if name.contains(RUN_TIME) || name.contains('{') {
            self.cannot("a variable whose name is built at run time");
        } else if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            self.names.insert(name.to_owned());
        }
    }

    fn declared(&mut self, word: &Word) {
        let text = &word.text;
        if text.starts_with('-') && !text.starts_with("--") && text.contains('n') {
            self.cannot("a `-n` declaration, which names another variable");
        }
        let name = text.split('=').next().unwrap_or_default();
        if text.contains('=') || name.contains(RUN_TIME) {
            self.set(text);
        }
    }

    fn kept(&mut self, reading: &Reading) {
        reading.kept.iter().for_each(|word| self.declared(word));
        if reading.unset_unknown {
            self.cannot("a variable whose name is built at run time");
        }
        for one in &reading.assigned {
            self.set(&one.name);
        }
        for name in &reading.unfollowed {
            match name.as_str() {
                "*" => self.cannot("a variable whose name is built at run time"),
                name => self.set(name),
            }
        }
    }

    fn call(&mut self, reading: &Reading, mut call: Call, texts: &mut Vec<String>) {
        let at = call.at;
        for option in unwrap(&mut call, texts) {
            match option {
                Argument::Value(flag, word) if flag == "-u" || flag == "--unset" => {
                    self.unset(&word);
                }
                Argument::Flag(flag) if flag == "-i" || flag == "--ignore-environment" => {
                    self.cannot("an `env` that takes every variable away");
                }
                _ => {}
            }
        }
        for word in &call.assignments {
            match word.text.as_str() {
                "-" => self.cannot("an `env` that takes every variable away"),
                text => self.set(text),
            }
        }
        let mut words = &call.words[..];
        while let [first, rest @ ..] = words
            && first.text == "builtin"
        {
            words = rest;
        }
        let Some((first, words)) = words.split_first() else {
            return;
        };
        match program(&first.text) {
            name if DECLARES.contains(&name) => {
                words.iter().for_each(|word| self.declared(word));
            }
            "unset" => {
                let named = words.iter().filter(|word| !word.text.starts_with('-'));
                named.for_each(|word| self.unset(word));
            }
            "source" | "." => self.cannot("a file that `source` or `.` reads"),
            "read" | "mapfile" | "readarray" | "getopts" => {
                let form = Form {
                    values: "adinNptuOsCc",
                    ..Form::default()
                };
                let (arguments, _) = scan(words, form, false);
                for argument in arguments {
                    match argument {
                        Argument::Operand(word) if !word.is_known() => {
                            self.cannot("a variable whose name is built at run time");
                        }
                        Argument::Operand(word) => self.set(&word.text),
                        Argument::Value(flag, word) if flag == "-a" => self.set(&word.text),
                        Argument::Unreadable => self.cannot("an option built at run time"),
                        _ => {}
                    }
                }
            }
            "wait" => {
                let form = Form {
                    values: "p",
                    ..Form::default()
                };
                for argument in scan(words, form, false).0 {
                    match argument {
                        Argument::Value(flag, word) if flag == "-p" => self.unset(&word),
                        Argument::Unreadable => self.cannot("an option built at run time"),
                        _ => {}
                    }
                }
            }
            "eval" => {
                if words.iter().any(|word| !word.is_known()) {
                    self.cannot("an `eval` of text that is built at run time");
                } else {
                    let words: Vec<&str> = words.iter().map(|word| &*word.text).collect();
                    texts.push(words.join(" "));
                }
            }
            "trap" => texts.extend(words.first().map(|word| word.text.clone())),
            name if SHELLS.contains(&name) => {
                let mut made = call.clone();
                made.piped = reading.piped(at);
                for text in shell_texts(words, &made) {
                    if !text.is_empty() && text.trim().chars().all(|c| c == RUN_TIME) {
                        self.cannot("a shell text that is built at run time");
                    }
                    texts.push(text);
                }
            }
            _ => {}
        }
    }
}
