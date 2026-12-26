use std::collections::BTreeMap;

/// A value of a settings file, as far as its text gives it.
#[derive(Clone, Debug)]
pub(super) enum Js {
    Text(String),
    Number(f64),
    Flag,
    Empty,
    Map(Map),
    List(Vec<Field>),
    /// Both results of a condition that is not about CI.
    Either(Box<Js>, Box<Js>),
    /// The value behind `||` or `??`, and the whole text.
    Fallback(Box<Js>, String),
    /// The `devices` of Playwright, which set no trace.
    Devices,
    /// A regular expression as it stands in the file.
    Pattern(String),
    /// The text that cannot be read.
    Unread(String),
}

#[derive(Clone, Debug)]
pub(super) struct Field {
    pub(super) value: Js,
    /// The line in the settings file itself; 0 for a value of another file.
    pub(super) line: u32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Map {
    pub(super) fields: BTreeMap<String, Field>,
    /// The spread parts that cannot be read.
    pub(super) unread: Vec<String>,
}

impl Map {
    pub(super) fn get(&self, name: &str) -> Option<&Js> {
        self.fields.get(name).map(|field| &field.value)
    }

    pub(super) fn line(&self, name: &str) -> Option<u32> {
        let line = self.fields.get(name)?.line;
        (line > 0).then_some(line)
    }

    pub(super) fn spread(&mut self, value: Js) {
        match value {
            Js::Map(other) => {
                self.fields.extend(other.fields);
                self.unread.extend(other.unread);
            }
            Js::Unread(text) => self.unread.push(text),
            _ => {}
        }
    }

    /// `defineConfig` joins `use` of its arguments, and a later part wins.
    pub(super) fn defined(&mut self, value: Js) {
        let before = self.fields.get("use").cloned();
        self.spread(value);
        if let Some(Field {
            value: Js::Map(mut joined),
            ..
        }) = before
            && let Some(after) = self.fields.get_mut("use")
            && let Js::Map(later) = &after.value
        {
            joined.spread(Js::Map(later.clone()));
            after.value = Js::Map(joined);
        }
    }
}
