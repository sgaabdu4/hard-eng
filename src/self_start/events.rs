#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Database,
    Bucket,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Create,
    Update,
    Upsert,
    Delete,
}

/// The database, table and row of a write, or its bucket and file. `None` is an id that the code does not tell.
pub(super) type Ids = Vec<Option<String>>;

/// The writes that fire one event. `None` stands for each id and for each action.
pub(super) struct Event {
    kind: Kind,
    ids: Vec<Option<String>>,
    action: Option<Action>,
}

pub(super) enum Parsed {
    Fired(Event),
    /// An event that no write to a row or a file fires.
    ByNoWrite,
    NotUnderstood,
}

#[derive(PartialEq, Eq)]
pub(super) enum Fit {
    No,
    NotKnown,
    Yes,
}

fn action(word: &str) -> Option<Action> {
    match word {
        "create" => Some(Action::Create),
        "update" => Some(Action::Update),
        "upsert" => Some(Action::Upsert),
        "delete" => Some(Action::Delete),
        _ => None,
    }
}

fn id(part: &str) -> Option<String> {
    (part != "*").then(|| part.to_owned())
}

pub(super) fn parse(event: &str) -> Parsed {
    let parts: Vec<&str> = event.split('.').collect();
    if parts.iter().any(|part| part.is_empty()) {
        return Parsed::NotUnderstood;
    }
    let (kind, levels): (Kind, &[&[&str]]) = match parts.first().copied() {
        Some("databases" | "tablesdb") => (
            Kind::Database,
            &[&["collections", "tables"], &["documents", "rows"]],
        ),
        Some("buckets") => (Kind::Bucket, &[&["files"]]),
        Some("users" | "teams" | "functions" | "sites" | "messaging") => return Parsed::ByNoWrite,
        _ => return Parsed::NotUnderstood,
    };
    let Some(first) = parts.get(1) else {
        return Parsed::NotUnderstood;
    };
    let fired = |mut ids: Vec<Option<String>>, action| {
        ids.resize(levels.len() + 1, None);
        Parsed::Fired(Event { kind, ids, action })
    };
    let mut ids = vec![id(first)];
    let mut rest = parts.get(2..).unwrap_or_default();
    for words in levels {
        match rest {
            [] | ["*"] => return fired(ids, None),
            [word, after @ ..] if words.contains(word) => {
                let Some((next, left)) = after.split_first() else {
                    return fired(ids, None);
                };
                ids.push(id(next));
                rest = left;
            }
            // The database, table or bucket itself changed.
            [word] if action(word).is_some() => return Parsed::ByNoWrite,
            ["attributes" | "columns" | "indexes", ..] => return Parsed::ByNoWrite,
            _ => return Parsed::NotUnderstood,
        }
    }
    match rest {
        [] | ["*"] => fired(ids, None),
        [word] => match action(word) {
            Some(one) => fired(ids, Some(one)),
            None => Parsed::NotUnderstood,
        },
        _ => Parsed::NotUnderstood,
    }
}

impl Event {
    fn is_fired_by(&self, write: Action) -> bool {
        self.action.is_none_or(|wanted| {
            wanted == write
                || write == Action::Upsert && matches!(wanted, Action::Create | Action::Update)
        })
    }

    /// `ids` is `None` for a call that does not show its target.
    pub(super) fn fit(&self, kind: Kind, action: Action, ids: Option<&Ids>) -> Fit {
        if self.kind != kind || !self.is_fired_by(action) {
            return Fit::No;
        }
        let Some(ids) = ids else {
            return Fit::NotKnown;
        };
        let mut fit = Fit::Yes;
        for (wanted, got) in self.ids.iter().zip(ids) {
            match (wanted, got) {
                (Some(wanted), Some(got)) if wanted != got => return Fit::No,
                (Some(_), None) => fit = Fit::NotKnown,
                _ => {}
            }
        }
        fit
    }
}
