use super::{Field, Json, Kind, Place, Proof, Reason, ServiceCall, Walk};
use crate::forms;
use crate::tsc::is_source;

pub(super) const REQUIRED: [&str; 3] = ["proof.kind", "proof.service", "proof.environment"];
const OPTIONAL: [&str; 4] = ["proof.script", "proof.tool", "proof.input", "proof.due"];
/// The names of an environment that mean production.
const PRODUCTION: [&str; 4] = ["production", "prod", "prd", "live"];

impl Walk<'_> {
    pub(super) fn service(&mut self, entries: &[(String, Json)]) -> Option<Proof> {
        let has = |name: &&str| {
            let is_key = |(key, _): &(String, Json)| name.strip_prefix("proof.") == Some(key);
            entries.iter().any(is_key)
        };
        let [script, tool, input] = ["proof.script", "proof.tool", "proof.input"].map(|n| has(&n));
        let mut names = Kind::Service.fields().to_vec();
        names.extend(OPTIONAL.into_iter().filter(has));
        let (mut service, mut environment, mut due) = (None, None, None);
        let (mut path, mut called) = (None, None);
        self.fields(
            "proof",
            "proof.",
            &names,
            &[],
            entries.iter(),
            |walk, field, value| match field.name {
                "proof.kind" => {}
                "proof.service" => {
                    service = walk.formed(field, value, forms::is_name, Reason::NotName);
                }
                "proof.environment" => environment = walk.environment(field, value),
                "proof.script" => path = walk.script(field, value),
                "proof.tool" => called = walk.formed(field, value, is_tool, Reason::NotMcpTool),
                "proof.input" => {
                    walk.entries(Place::Field(field), value);
                }
                _ => due = walk.formed(field, value, is_date, Reason::NotDate),
            },
        );
        let whole = |name| Field { name, item: None };
        match (script, tool) {
            (true, true) => self.fault(whole("proof"), Reason::ScriptAndTool),
            (false, false) => self.fault(whole("proof"), Reason::NoScriptOrTool),
            (false, true) if !input => self.fault(whole("proof.input"), Reason::MissingField),
            _ => {}
        }
        if input && !tool {
            self.fault(whole("proof.input"), Reason::InputWithoutTool);
        }
        let call = path
            .map(ServiceCall::Script)
            .or(called.map(ServiceCall::Tool));
        Some(Proof::Service {
            service: service?,
            environment: environment?,
            call: call?,
            due,
        })
    }

    fn environment(&mut self, field: Field, json: &Json) -> Option<String> {
        let name = self.formed(field, json, forms::is_name, Reason::NotName)?;
        if PRODUCTION.contains(&name.to_ascii_lowercase().as_str()) {
            self.fault(field, Reason::Production);
        }
        Some(name)
    }

    fn script(&mut self, field: Field, json: &Json) -> Option<String> {
        let path = self.path(field, json)?;
        if !is_source(&path) {
            self.fault(field, Reason::NotScript);
        }
        Some(path)
    }
}

/// `mcp__<server>__<tool>`, as the clients name an MCP tool.
fn is_tool(name: &str) -> bool {
    let parts = name
        .strip_prefix("mcp__")
        .and_then(|rest| rest.split_once("__"));
    let is_word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.');
    parts.is_some_and(|(server, tool)| {
        !server.is_empty() && !tool.is_empty() && name.chars().all(is_word)
    })
}

/// A day of the calendar as `YYYY-MM-DD`.
fn is_date(text: &str) -> bool {
    let number = |part: &str, length: usize| {
        let is_plain = part.len() == length && part.bytes().all(|b| b.is_ascii_digit());
        is_plain.then(|| part.parse::<u32>().ok()).flatten()
    };
    let mut parts = text.split('-');
    let mut next = |length| parts.next().and_then(|part| number(part, length));
    let (Some(year), Some(month), Some(day)) = (next(4), next(2), next(2)) else {
        return false;
    };
    let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap => 29,
        2 => 28,
        _ => return false,
    };
    parts.next().is_none() && (1..=days).contains(&day)
}
