use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use std::collections::BTreeSet;
use std::fmt;

const FILE_FIELDS: [&str; 5] = ["schema_version", "outcome", "scope", "undo", "criteria"];
const ROW_FIELDS: [&str; 3] = ["id", "text", "proof"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    Plan,
    Verify,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    pub base: BTreeSet<String>,
    pub head: BTreeSet<String>,
    pub rules: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub faults: Vec<Fault>,
    pub rows: Vec<Judged>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    pub id: Option<String>,
    pub result: RowResult,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowResult {
    Ready(Row),
    Waiting(Vec<Missing>),
    Faulty(Vec<Fault>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub text: String,
    pub proof: Proof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proof {
    Test(NamedTest),
    Journey(NamedTest),
    Regression {
        test: NamedTest,
        fixes: Vec<String>,
        same_cause: SameCause,
    },
    Rule {
        rule: String,
    },
    Pin(NamedTest),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedTest {
    pub file: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SameCause {
    Places(Vec<String>),
    Search(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    pub field: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    pub field: String,
    pub reason: Reason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    NotJson(String),
    NotObject,
    UnknownVersion,
    UnknownField,
    MissingField,
    RepeatedField,
    Empty,
    NotText,
    NotList,
    UnsupportedKind(String),
    SharedId(String),
    UnknownRule(String),
    NotPlainPath(String),
    NotInBase(String),
    MissingFile(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Ready,
    Waiting,
    Blocked,
}

impl Reading {
    pub fn verdict(&self) -> Verdict {
        let faulty = |row: &Judged| matches!(row.result, RowResult::Faulty(_));
        let ready = |row: &Judged| matches!(row.result, RowResult::Ready(_));
        if !self.faults.is_empty() || self.rows.iter().any(faulty) {
            Verdict::Blocked
        } else if self.rows.iter().all(ready) {
            Verdict::Ready
        } else {
            Verdict::Waiting
        }
    }

    fn ended_by(field: &str, reason: Reason) -> Reading {
        Reading {
            faults: vec![Fault {
                field: field.into(),
                reason,
            }],
            rows: Vec::new(),
        }
    }
}

enum Json {
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
    Whole(u64),
    Other,
}

struct JsonVisitor;

impl<'de> Visitor<'de> for JsonVisitor {
    type Value = Json;

    fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<Json, E> {
        Ok(Json::Other)
    }

    fn visit_bool<E>(self, _: bool) -> Result<Json, E> {
        Ok(Json::Other)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Json, E> {
        Ok(Json::Other)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Json, E> {
        Ok(Json::Other)
    }

    fn visit_u64<E>(self, number: u64) -> Result<Json, E> {
        Ok(Json::Whole(number))
    }

    fn visit_str<E>(self, text: &str) -> Result<Json, E> {
        Ok(Json::Text(text.into()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Json, A::Error> {
        let mut list = Vec::new();
        while let Some(item) = items.next_element()? {
            list.push(item);
        }
        Ok(Json::List(list))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Json, A::Error> {
        let mut object = Vec::new();
        while let Some(entry) = entries.next_entry()? {
            object.push(entry);
        }
        Ok(Json::Object(object))
    }
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Json, D::Error> {
        from.deserialize_any(JsonVisitor)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Test,
    Journey,
    Regression,
    Rule,
    Pin,
}

impl Kind {
    fn of(json: &Json) -> Result<Kind, Reason> {
        let Json::Text(word) = json else {
            return Err(Reason::NotText);
        };
        match word.as_str() {
            "test" => Ok(Kind::Test),
            "journey" => Ok(Kind::Journey),
            "regression" => Ok(Kind::Regression),
            "rule" => Ok(Kind::Rule),
            "pin" => Ok(Kind::Pin),
            "" => Err(Reason::Empty),
            _ => Err(Reason::UnsupportedKind(word.clone())),
        }
    }

    fn fields(self) -> &'static [&'static str] {
        match self {
            Kind::Test | Kind::Journey | Kind::Pin => &["kind", "file", "test"],
            Kind::Regression => &["kind", "file", "test", "fixes", "same_cause"],
            Kind::Rule => &["kind", "rule"],
        }
    }
}

#[derive(Default)]
struct Walk {
    faults: Vec<Fault>,
}

impl Walk {
    fn fault(&mut self, field: &str, reason: Reason) {
        self.faults.push(Fault {
            field: field.into(),
            reason,
        });
    }

    fn fields<'j>(
        &mut self,
        prefix: &str,
        names: &[&str],
        entries: impl Iterator<Item = &'j (String, Json)>,
        mut each: impl FnMut(&mut Self, &str, &str, &'j Json),
    ) {
        let mut seen = BTreeSet::new();
        for (name, value) in entries {
            let field = format!("{prefix}{name}");
            if !names.contains(&name.as_str()) {
                self.fault(&field, Reason::UnknownField);
                continue;
            }
            if !seen.insert(name.as_str()) {
                self.fault(&field, Reason::RepeatedField);
            }
            each(self, name, &field, value);
        }
        for name in names.iter().filter(|name| !seen.contains(*name)) {
            self.fault(&format!("{prefix}{name}"), Reason::MissingField);
        }
    }

    fn entries<'j>(&mut self, field: &str, json: &'j Json) -> Option<&'j [(String, Json)]> {
        if let Json::Object(entries) = json {
            return Some(entries);
        }
        self.fault(field, Reason::NotObject);
        None
    }

    fn any_text(&mut self, field: &str, json: &Json) -> Option<String> {
        if let Json::Text(text) = json {
            return Some(text.clone());
        }
        self.fault(field, Reason::NotText);
        None
    }

    fn text(&mut self, field: &str, json: &Json) -> Option<String> {
        let text = self.any_text(field, json)?;
        if text.is_empty() {
            self.fault(field, Reason::Empty);
            return None;
        }
        Some(text)
    }

    fn list<'j>(&mut self, field: &str, json: &'j Json) -> &'j [Json] {
        let Json::List(items) = json else {
            self.fault(field, Reason::NotList);
            return &[];
        };
        if items.is_empty() {
            self.fault(field, Reason::Empty);
        }
        items
    }

    fn items(
        &mut self,
        field: &str,
        json: &Json,
        mut each: impl FnMut(&mut Self, &str, &Json) -> Option<String>,
    ) -> Vec<String> {
        let mut texts = Vec::new();
        for (index, item) in self.list(field, json).iter().enumerate() {
            texts.extend(each(self, &format!("{field}[{index}]"), item));
        }
        texts
    }

    fn row(mut self, json: &Json) -> Judged {
        let (mut id, mut text, mut proof) = (None, None, None);
        if let Some(entries) = self.entries("row", json) {
            self.fields(
                "",
                &ROW_FIELDS,
                entries.iter(),
                |walk, name, field, value| match name {
                    "id" => id = walk.text(field, value),
                    "text" => text = walk.text(field, value),
                    _ => proof = walk.proof(field, value),
                },
            );
        }
        let row = match (&id, text, proof) {
            (Some(id), Some(text), Some(proof)) => Some(Row {
                id: id.clone(),
                text,
                proof,
            }),
            _ => None,
        };
        let result = match row {
            _ if !self.faults.is_empty() => RowResult::Faulty(self.faults),
            Some(row) => RowResult::Ready(row),
            None => RowResult::Faulty(self.faults),
        };
        Judged { id, result }
    }

    fn proof(&mut self, field: &str, json: &Json) -> Option<Proof> {
        let entries = self.entries(field, json)?;
        let prefix = format!("{field}.");
        let is_kind = |entry: &&(String, Json)| entry.0 == "kind";
        let kind = entries
            .iter()
            .find(is_kind)
            .and_then(|(_, value)| Kind::of(value).ok());
        let Some(kind) = kind else {
            self.fields(
                &prefix,
                &["kind"],
                entries.iter().filter(is_kind),
                Self::kind,
            );
            return None;
        };
        let (mut file, mut name, mut rule) = (None, None, None);
        let (mut fixes, mut same_cause) = (Vec::new(), None);
        self.fields(
            &prefix,
            kind.fields(),
            entries.iter(),
            |walk, key, field, value| match key {
                "kind" => walk.kind(key, field, value),
                "file" => file = walk.any_text(field, value),
                "test" => name = walk.text(field, value),
                "rule" => rule = walk.text(field, value),
                "fixes" => fixes = walk.items(field, value, Self::any_text),
                _ => same_cause = walk.same_cause(field, value),
            },
        );
        let test = file.zip(name).map(|(file, name)| NamedTest { file, name });
        Some(match kind {
            Kind::Test => Proof::Test(test?),
            Kind::Journey => Proof::Journey(test?),
            Kind::Pin => Proof::Pin(test?),
            Kind::Rule => Proof::Rule { rule: rule? },
            Kind::Regression => Proof::Regression {
                test: test?,
                fixes,
                same_cause: same_cause?,
            },
        })
    }

    fn kind(&mut self, _: &str, field: &str, json: &Json) {
        if let Err(reason) = Kind::of(json) {
            self.fault(field, reason);
        }
    }

    fn same_cause(&mut self, field: &str, json: &Json) -> Option<SameCause> {
        if matches!(json, Json::Text(_)) {
            return self.text(field, json).map(SameCause::Search);
        }
        Some(SameCause::Places(self.items(field, json, Self::text)))
    }
}

pub fn judge(text: &str, _moment: Moment, _facts: &Facts) -> Reading {
    let entries = match serde_json::from_str(text) {
        Ok(Json::Object(entries)) => entries,
        Ok(_) => return Reading::ended_by("file", Reason::NotObject),
        Err(error) => return Reading::ended_by("file", Reason::NotJson(error.to_string())),
    };
    if entries
        .iter()
        .any(|(name, value)| name == "schema_version" && !matches!(value, Json::Whole(1)))
    {
        return Reading::ended_by("schema_version", Reason::UnknownVersion);
    }
    let mut walk = Walk::default();
    let mut rows: Vec<&Json> = Vec::new();
    walk.fields(
        "",
        &FILE_FIELDS,
        entries.iter(),
        |walk, name, field, value| match name {
            "schema_version" => {}
            "criteria" => rows.extend(walk.list(field, value)),
            _ => {
                walk.text(field, value);
            }
        },
    );
    Reading {
        faults: walk.faults,
        rows: rows.iter().map(|row| Walk::default().row(row)).collect(),
    }
}
