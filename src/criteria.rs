use std::collections::BTreeSet;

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
        Verdict::Blocked
    }
}

pub fn judge(_text: &str, _moment: Moment, _facts: &Facts) -> Reading {
    Reading {
        faults: Vec::new(),
        rows: Vec::new(),
    }
}
