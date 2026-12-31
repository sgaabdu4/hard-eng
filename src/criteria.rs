#[path = "service_form.rs"]
mod service_form;

use crate::forms::{self, ToldFault};
use crate::json_tree::Json;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FILE_FIELDS: [&str; 6] = [
    "schema_version",
    "outcome",
    "scope",
    "undo",
    "flow",
    "criteria",
];
/// Files from before this field have none.
const FLOW: &str = "flow";
const ROW_FIELDS: [&str; 3] = ["id", "text", "proof"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    Plan,
    Verify,
}

/// `rules` holds the rule IDs that the program holds, each in the one form that the program prints.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    base: BTreeSet<String>,
    head: BTreeSet<String>,
    rules: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    header: Option<Header>,
    faults: Vec<Fault>,
    rows: Vec<RowResult>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Header {
    outcome: String,
    scope: String,
    undo: String,
    flow: Option<Flow>,
}

/// How the way that something works changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Flow {
    /// It stays as it is, in the words of the plan.
    Same(String),
    /// Mermaid texts: the way before, when there was one, and the new way.
    Drawn {
        before: Option<String>,
        after: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowResult {
    Ready(Row),
    Waiting(Vec<Missing>),
    Faulty {
        faults: Vec<Fault>,
        missing: Vec<Missing>,
    },
}

#[derive(Clone, PartialEq, Eq)]
pub struct Row {
    id: String,
    proof: Proof,
    fixes: Vec<String>,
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
    /// A call of a real service that only a run can prove. The `input` of a tool stays in the row.
    Service {
        service: String,
        environment: String,
        call: ServiceCall,
        due: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceCall {
    /// A script of the project that Bun runs.
    Script(String),
    /// The name of an MCP tool that the agent client calls.
    Tool(String),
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
    pub field: Field,
    pub path: String,
    pub not_in: NotIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotIn {
    Head,
    EitherTree,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    pub place: Place,
    pub reason: Reason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    File,
    Row,
    Field(Field),
    /// The entry at `index` (from 0) of the object `file`, `row` or `proof` has a key that is not in the form.
    Entry {
        object: &'static str,
        index: usize,
    },
}

/// `name` is a word of the form, such as `proof.fixes`; `item` counts from 0 in a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    pub name: &'static str,
    pub item: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    NotJson {
        line: usize,
        column: usize,
    },
    NotObject,
    UnknownVersion,
    UnknownField,
    MissingField,
    RepeatedField,
    Empty,
    StrayControl,
    NotText,
    NotList,
    NotTextOrList,
    NotFlow,
    UnsupportedKind,
    /// `first_row` is the index (from 0) of the first row that holds the ID.
    SharedId {
        first_row: usize,
    },
    NotName,
    NotTestName,
    NotRuleId,
    UnknownRule(String),
    NotPlainPath,
    Production,
    NotDate,
    NotScript,
    NotMcpTool,
    ScriptAndTool,
    NoScriptOrTool,
    InputWithoutTool,
    NotInBase(String),
    NotInHead(String),
    NotInEitherTree(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Ready,
    Waiting,
    Blocked,
}

impl Facts {
    pub fn new(base: BTreeSet<String>, head: BTreeSet<String>, rules: BTreeSet<String>) -> Facts {
        Facts { base, head, rules }
    }
}

impl fmt::Debug for Header {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Header")
    }
}

impl fmt::Debug for Row {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Row")
    }
}

impl Header {
    pub fn outcome(&self) -> &str {
        &self.outcome
    }

    pub fn scope(&self) -> &str {
        &self.scope
    }

    pub fn undo(&self) -> &str {
        &self.undo
    }

    pub fn flow(&self) -> Option<&Flow> {
        self.flow.as_ref()
    }
}

impl Row {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn proof(&self) -> &Proof {
        &self.proof
    }

    /// The files that the fix changed, as the row tells them. A row of a test keeps them and is not proved by them.
    pub fn fixes(&self) -> &[String] {
        &self.fixes
    }
}

impl Reading {
    pub fn header(&self) -> Option<&Header> {
        self.header.as_ref()
    }

    pub fn faults(&self) -> &[Fault] {
        &self.faults
    }

    pub fn rows(&self) -> &[RowResult] {
        &self.rows
    }

    pub fn verdict(&self) -> Verdict {
        if !self.faults.is_empty() {
            return Verdict::Blocked;
        }
        let of_row = |row: &RowResult| match row {
            RowResult::Ready(_) => Verdict::Ready,
            RowResult::Waiting(_) => Verdict::Waiting,
            RowResult::Faulty { .. } => Verdict::Blocked,
        };
        self.rows
            .iter()
            .map(of_row)
            .max()
            .unwrap_or(Verdict::Blocked)
    }

    fn ended_by(place: Place, reason: Reason) -> Reading {
        Reading {
            header: None,
            faults: vec![Fault { place, reason }],
            rows: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Test,
    Journey,
    Regression,
    Rule,
    Pin,
    Service,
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
            "service" => Ok(Kind::Service),
            "" => Err(Reason::Empty),
            _ => Err(Reason::UnsupportedKind),
        }
    }

    fn fields(self) -> &'static [&'static str] {
        match self {
            Kind::Test | Kind::Journey | Kind::Pin => &[
                "proof.kind",
                "proof.file",
                "proof.test",
                "proof.fixes",
                "proof.same_cause",
            ],
            Kind::Regression => &[
                "proof.kind",
                "proof.file",
                "proof.test",
                "proof.fixes",
                "proof.same_cause",
            ],
            Kind::Rule => &["proof.kind", "proof.rule"],
            Kind::Service => &service_form::REQUIRED,
        }
    }

    /// What the fix of a row of a test changed can stay in it, and only a regression row is proved by it.
    fn may_lack(self) -> &'static [&'static str] {
        match self {
            Kind::Test | Kind::Journey | Kind::Pin => &["proof.fixes", "proof.same_cause"],
            _ => &[],
        }
    }
}

/// The words that a Mermaid text starts with, behind its settings.
const DRAWINGS: &str = "flowchart graph sequenceDiagram stateDiagram stateDiagram-v2 classDiagram erDiagram journey gantt timeline mindmap gitGraph block block-beta architecture-beta C4Context C4Container";

fn is_drawing(text: &str) -> bool {
    let first = text.split_whitespace().next().unwrap_or_default();
    !text.contains("```")
        && (first == "---"
            || first.starts_with("%%")
            || DRAWINGS.split(' ').any(|one| one == first))
}

struct Walk<'a> {
    moment: Moment,
    facts: &'a Facts,
    shared: &'a BTreeMap<&'a str, usize>,
    faults: Vec<Fault>,
    missing: Vec<Missing>,
}

impl<'a> Walk<'a> {
    fn new(moment: Moment, facts: &'a Facts, shared: &'a BTreeMap<&'a str, usize>) -> Walk<'a> {
        Walk {
            moment,
            facts,
            shared,
            faults: Vec::new(),
            missing: Vec::new(),
        }
    }

    fn fault_at(&mut self, place: Place, reason: Reason) {
        self.faults.push(Fault { place, reason });
    }

    fn fault(&mut self, field: Field, reason: Reason) {
        self.fault_at(Place::Field(field), reason);
    }

    fn fields<'j>(
        &mut self,
        object: &'static str,
        prefix: &str,
        names: &[&'static str],
        may_lack: &[&str],
        entries: impl Iterator<Item = &'j (String, Json)>,
        mut each: impl FnMut(&mut Self, Field, &'j Json),
    ) {
        let mut seen = BTreeSet::new();
        for (index, (key, value)) in entries.enumerate() {
            let is_key = |name: &&&'static str| name.strip_prefix(prefix) == Some(key.as_str());
            let Some(name) = names.iter().find(is_key) else {
                self.fault_at(Place::Entry { object, index }, Reason::UnknownField);
                continue;
            };
            let field = Field { name, item: None };
            if !seen.insert(field.name) {
                self.fault(field, Reason::RepeatedField);
            }
            each(self, field, value);
        }
        let owed = names.iter().filter(|name| !may_lack.contains(*name));
        for name in owed.filter(|name| !seen.contains(*name)) {
            self.fault(Field { name, item: None }, Reason::MissingField);
        }
    }

    fn entries<'j>(&mut self, place: Place, json: &'j Json) -> Option<&'j [(String, Json)]> {
        if let Json::Object(entries) = json {
            return Some(entries);
        }
        self.fault_at(place, Reason::NotObject);
        None
    }

    fn filled_text(&mut self, field: Field, json: &Json) -> Option<String> {
        let Json::Text(text) = json else {
            self.fault(field, Reason::NotText);
            return None;
        };
        if text.is_empty() {
            self.fault(field, Reason::Empty);
            return None;
        }
        Some(text.clone())
    }

    fn formed(
        &mut self,
        field: Field,
        json: &Json,
        takes: fn(&str) -> bool,
        reason: Reason,
    ) -> Option<String> {
        let text = self.filled_text(field, json)?;
        if !takes(&text) {
            self.fault(field, reason);
            return None;
        }
        Some(text)
    }

    fn text(&mut self, field: Field, json: &Json) -> Option<String> {
        let text = self.filled_text(field, json)?;
        let faults = forms::told_faults(&text);
        for fault in &faults {
            let reason = match fault {
                ToldFault::NoWord => Reason::Empty,
                ToldFault::StrayControl => Reason::StrayControl,
            };
            self.fault(field, reason);
        }
        faults.is_empty().then_some(text)
    }

    fn flow(&mut self, field: Field, json: &Json) -> Option<Flow> {
        let flow = if let Json::List(items) = json {
            let mut drawn = Vec::new();
            for item in items {
                drawn.push(self.text(field, item)?);
            }
            let is_form = drawn.iter().all(|one| is_drawing(one));
            let after = drawn.pop();
            let before = drawn.pop();
            let after = after.filter(|_| is_form && drawn.is_empty());
            after.map(|after| Flow::Drawn { before, after })
        } else {
            let said = self.text(field, json)?;
            let marks = ["```", "~~~", "-->", "<", "\n"];
            let is_sentence = !is_drawing(&said)
                && !said.starts_with('#')
                && !marks.iter().any(|mark| said.contains(mark));
            is_sentence.then_some(Flow::Same(said))
        };
        if flow.is_none() {
            self.fault(field, Reason::NotFlow);
        }
        flow
    }

    fn list<'j>(&mut self, field: Field, json: &'j Json) -> &'j [Json] {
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
        field: Field,
        json: &Json,
        mut each: impl FnMut(&mut Self, Field, &Json) -> Option<String>,
    ) -> Vec<String> {
        let mut texts = Vec::new();
        for (index, item) in self.list(field, json).iter().enumerate() {
            texts.extend(each(
                self,
                Field {
                    item: Some(index),
                    ..field
                },
                item,
            ));
        }
        texts
    }

    fn row(mut self, json: &Json) -> RowResult {
        let (mut id, mut text, mut proof) = (None, None, None);
        if let Some(entries) = self.entries(Place::Row, json) {
            self.fields(
                "row",
                "",
                &ROW_FIELDS,
                &[],
                entries.iter(),
                |walk, field, value| match field.name {
                    "id" => id = walk.id(field, value),
                    "text" => text = walk.text(field, value),
                    _ => proof = walk.proof(field, value),
                },
            );
        }
        let row = match (id, text, proof) {
            (Some(id), Some(_), Some((proof, fixes))) => Some(Row { id, proof, fixes }),
            _ => None,
        };
        match row {
            Some(row) if self.faults.is_empty() && self.missing.is_empty() => RowResult::Ready(row),
            Some(_) if self.faults.is_empty() => RowResult::Waiting(self.missing),
            _ => RowResult::Faulty {
                faults: self.faults,
                missing: self.missing,
            },
        }
    }

    fn id(&mut self, field: Field, json: &Json) -> Option<String> {
        let id = self.formed(field, json, forms::is_name, Reason::NotName)?;
        if let Some(&first_row) = self.shared.get(id.as_str()) {
            self.fault(field, Reason::SharedId { first_row });
        }
        Some(id)
    }

    fn proof(&mut self, field: Field, json: &Json) -> Option<(Proof, Vec<String>)> {
        let entries = self.entries(Place::Field(field), json)?;
        let is_kind = |entry: &&(String, Json)| entry.0 == "kind";
        let mut kinds = entries
            .iter()
            .filter(is_kind)
            .map(|(_, value)| Kind::of(value).ok());
        let first = kinds.next().flatten();
        let kind = first.filter(|_| kinds.all(|other| other == first));
        let Some(kind) = kind else {
            self.fields(
                "proof",
                "proof.",
                &["proof.kind"],
                &[],
                entries.iter().filter(is_kind),
                Self::kind,
            );
            return None;
        };
        if kind == Kind::Service {
            return self.service(entries).map(|proof| (proof, Vec::new()));
        }
        let (mut file, mut name, mut rule) = (None, None, None);
        let (mut fixes, mut same_cause) = (Vec::new(), None);
        self.fields(
            "proof",
            "proof.",
            kind.fields(),
            kind.may_lack(),
            entries.iter(),
            |walk, field, value| match field.name {
                "proof.kind" => {}
                "proof.file" => file = walk.test_file(field, value, kind),
                "proof.test" => name = walk.test_name(field, value),
                "proof.rule" => rule = walk.rule(field, value),
                "proof.fixes" => fixes = walk.items(field, value, Self::fix),
                _ => same_cause = walk.same_cause(field, value),
            },
        );
        let test = file.zip(name).map(|(file, name)| NamedTest { file, name });
        let proof = match kind {
            Kind::Service => return None,
            Kind::Test => Proof::Test(test?),
            Kind::Journey => Proof::Journey(test?),
            Kind::Pin => Proof::Pin(test?),
            Kind::Rule => Proof::Rule { rule: rule? },
            Kind::Regression => Proof::Regression {
                test: test?,
                fixes: fixes.clone(),
                same_cause: same_cause?,
            },
        };
        Some((proof, fixes))
    }

    fn kind(&mut self, field: Field, json: &Json) {
        if let Err(reason) = Kind::of(json) {
            self.fault(field, reason);
        }
    }

    fn same_cause(&mut self, field: Field, json: &Json) -> Option<SameCause> {
        match json {
            Json::Text(_) => self.text(field, json).map(SameCause::Search),
            Json::List(_) => Some(SameCause::Places(self.items(field, json, Self::text))),
            _ => {
                self.fault(field, Reason::NotTextOrList);
                None
            }
        }
    }

    fn rule(&mut self, field: Field, json: &Json) -> Option<String> {
        let rule = self.formed(field, json, forms::is_name, Reason::NotRuleId)?;
        if !self.facts.rules.contains(&rule) {
            self.fault(field, Reason::UnknownRule(rule.clone()));
        }
        Some(rule)
    }

    fn path(&mut self, field: Field, json: &Json) -> Option<String> {
        self.formed(field, json, forms::is_path, Reason::NotPlainPath)
    }

    fn test_name(&mut self, field: Field, json: &Json) -> Option<String> {
        self.formed(field, json, forms::is_test_name, Reason::NotTestName)
    }

    fn test_file(&mut self, field: Field, json: &Json, kind: Kind) -> Option<String> {
        let path = self.path(field, json)?;
        if kind == Kind::Pin && !self.facts.base.contains(&path) {
            self.fault(field, Reason::NotInBase(path.clone()));
        }
        if !self.facts.head.contains(&path) {
            self.absent(field, &path, NotIn::Head);
        }
        Some(path)
    }

    fn fix(&mut self, field: Field, json: &Json) -> Option<String> {
        let path = self.path(field, json)?;
        if !self.facts.base.contains(&path) && !self.facts.head.contains(&path) {
            self.absent(field, &path, NotIn::EitherTree);
        }
        Some(path)
    }

    fn absent(&mut self, field: Field, path: &str, not_in: NotIn) {
        match (self.moment, not_in) {
            (Moment::Plan, _) => self.missing.push(Missing {
                field,
                path: path.into(),
                not_in,
            }),
            (Moment::Verify, NotIn::Head) => self.fault(field, Reason::NotInHead(path.into())),
            (Moment::Verify, NotIn::EitherTree) => {
                self.fault(field, Reason::NotInEitherTree(path.into()));
            }
        }
    }
}

fn shared_ids<'j>(rows: &[&'j Json]) -> BTreeMap<&'j str, usize> {
    let mut seen = BTreeMap::new();
    let mut shared = BTreeMap::new();
    for (index, row) in rows.iter().enumerate() {
        let Json::Object(entries) = row else {
            continue;
        };
        for (name, value) in entries {
            let Json::Text(id) = value else {
                continue;
            };
            if name != "id" {
                continue;
            }
            let first_row = *seen.entry(id.as_str()).or_insert(index);
            if first_row != index {
                shared.insert(id.as_str(), first_row);
            }
        }
    }
    shared
}

pub fn judge(text: &str, moment: Moment, facts: &Facts) -> Reading {
    let entries = match serde_json::from_str(text) {
        Ok(Json::Object(entries)) => entries,
        Ok(_) => return Reading::ended_by(Place::File, Reason::NotObject),
        Err(error) => {
            let (line, column) = (error.line(), error.column());
            return Reading::ended_by(Place::File, Reason::NotJson { line, column });
        }
    };
    if entries
        .iter()
        .any(|(name, value)| name == "schema_version" && !matches!(value, Json::Whole(1)))
    {
        return Reading::ended_by(
            Place::Field(Field {
                name: "schema_version",
                item: None,
            }),
            Reason::UnknownVersion,
        );
    }
    let no_id = BTreeMap::new();
    let mut walk = Walk::new(moment, facts, &no_id);
    let mut rows: Vec<&Json> = Vec::new();
    let (mut outcome, mut scope, mut undo, mut flow) = (None, None, None, None);
    walk.fields(
        "file",
        "",
        &FILE_FIELDS,
        &[FLOW],
        entries.iter(),
        |walk, field, value| match field.name {
            "schema_version" => {}
            "criteria" => rows.extend(walk.list(field, value)),
            "outcome" => outcome = walk.text(field, value),
            "scope" => scope = walk.text(field, value),
            FLOW => flow = walk.flow(field, value),
            _ => undo = walk.text(field, value),
        },
    );
    let shared = shared_ids(&rows);
    let header = match (outcome, scope, undo) {
        (Some(outcome), Some(scope), Some(undo)) if walk.faults.is_empty() => Some(Header {
            outcome,
            scope,
            undo,
            flow,
        }),
        _ => None,
    };
    Reading {
        header,
        faults: walk.faults,
        rows: rows
            .iter()
            .map(|row| Walk::new(moment, facts, &shared).row(row))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Reading, Verdict};

    #[test]
    fn a_reading_with_no_row_and_no_fault_is_blocked() {
        let reading = Reading {
            header: None,
            faults: Vec::new(),
            rows: Vec::new(),
        };
        assert_eq!(reading.verdict(), Verdict::Blocked);
    }
}
