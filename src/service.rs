//! A criteria row of the kind service: who calls it proved, and what its line says.

use crate::approval::date;
use crate::criteria::{self, Moment, Reading, RowResult, ServiceCall};
use crate::git::{self, shell_word};
use crate::plan_run;
use crate::service_record::{self as record, Found, Inputs, Place, Record};
use crate::work::{CheckError, io};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

/// A row of the kind service that is in form.
pub(crate) struct ServiceRow<'a> {
    /// Counts from 0 in the file.
    at: usize,
    pub(crate) id: &'a str,
    pub(crate) service: &'a str,
    pub(crate) environment: &'a str,
    pub(crate) call: &'a ServiceCall,
    due: Option<&'a str>,
    pub(crate) raw: Value,
}

impl ServiceRow<'_> {
    fn name(&self) -> String {
        format!("row {} ({})", self.at + 1, self.id)
    }
}

/// The form of a service row does not depend on the files of a tree or on the rules.
pub(crate) fn read(text: &str) -> Result<Reading, CheckError> {
    let none = BTreeSet::new;
    let facts = criteria::Facts::new(none(), none(), none())
        .map_err(|_| CheckError("no fact is not in form".into()))?;
    Ok(criteria::judge(text, Moment::Plan, &facts))
}

pub(crate) fn rows<'a>(reading: &'a Reading, text: &str) -> Vec<ServiceRow<'a>> {
    let mut raw = plan_run::rows_of(text);
    let of_row = |(at, result): (usize, &'a RowResult)| {
        let RowResult::Ready(row) = result else {
            return None;
        };
        let criteria::Proof::Service {
            service,
            environment,
            call,
            due,
        } = row.proof()
        else {
            return None;
        };
        Some(ServiceRow {
            at,
            id: row.id(),
            service,
            environment,
            call,
            due: due.as_deref(),
            raw: raw.get_mut(at)?.take(),
        })
    };
    reading
        .rows()
        .iter()
        .enumerate()
        .filter_map(of_row)
        .collect()
}

/// The commits whose rows have landed: the base, and what `plan` counts as landed beside it.
fn landed(root: &Path, base: &str) -> Result<Vec<String>, CheckError> {
    let base = git::compared(root, base)?.from;
    let mut landed = plan_run::landed_elsewhere(root, &base, &git::resolve(root, "HEAD")?)?;
    landed.insert(0, base);
    Ok(landed)
}

/// Whether a landed commit holds this row, unchanged, in the same file.
pub(crate) fn is_settled(
    root: &Path,
    landed: &[String],
    file: &str,
    row: &Value,
) -> Result<bool, CheckError> {
    let name = git::name_of(file).unwrap_or_default();
    for commit in landed {
        let bytes = git::file_at(root, commit, &name)?;
        let Some(text) = bytes.and_then(|bytes| String::from_utf8(bytes).ok()) else {
            continue;
        };
        if plan_run::rows_of(&text).contains(row) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The script that a row names and that the work still adds.
pub(crate) fn waiting(head: &BTreeSet<String>, proof: &criteria::Proof) -> Option<String> {
    match proof {
        criteria::Proof::Service {
            call: ServiceCall::Script(script),
            ..
        } if !head.contains(script) => Some(format!(
            "proof.script names {script}; this tree does not hold it yet"
        )),
        _ => None,
    }
}

/// What the person does so that a row is proved.
pub(crate) enum Step {
    /// The words of the command, with no root.
    Run(String),
    Say(String),
}

pub(crate) struct Owed {
    pub(crate) what: String,
    pub(crate) step: Step,
}

enum Verdict {
    Proved(String),
    Owed(Owed),
}

struct Asked<'a> {
    root: &'a Path,
    /// The folder of the person, which holds the files that Git ignores. `root` can be a new checkout.
    disk: &'a Path,
    landed: &'a [String],
    base: &'a str,
    file: &'a str,
}

impl Asked<'_> {
    /// The line of a row that has landed. The base is the first of the landed commits.
    fn settled(&self, row: &Value) -> Result<Option<&'static str>, CheckError> {
        let Some((base, others)) = self.landed.split_first() else {
            return Ok(None);
        };
        if is_settled(self.root, std::slice::from_ref(base), self.file, row)? {
            return Ok(Some("unchanged since the base, no run needed"));
        }
        let elsewhere = is_settled(self.root, others, self.file, row)?;
        Ok(elsewhere.then_some(
            "unchanged on the default branch or the base branch of the project, no run needed",
        ))
    }

    fn verdict(&self, row: &ServiceRow<'_>) -> Result<Verdict, CheckError> {
        if let Some(line) = self.settled(&row.raw)? {
            return Ok(Verdict::Proved(line.into()));
        }
        let step = match row.call {
            ServiceCall::Script(_) => {
                let file = shell_word(Path::new(self.file));
                let id = shell_word(Path::new(row.id));
                Step::Run(format!(
                    "hard-eng service --base {} --file {file} --row {id}",
                    self.base
                ))
            }
            ServiceCall::Tool(tool) => Step::Say(format!(
                "call the tool {tool} in the agent client with the input of the row, with the agent working in the folder that holds this row, so the hook of Hard Eng writes the record; it hears no other working tree. Then run the same command again."
            )),
        };
        let owed = |what: String| Ok(Verdict::Owed(Owed { what, step }));
        let now = match row.call {
            ServiceCall::Tool(_) => None,
            ServiceCall::Script(script) => match record::script_name(self.root, script)? {
                Some(name) => {
                    let inputs = record::inputs(self.root, &name)?;
                    Some((name, inputs))
                }
                None => {
                    return Ok(Verdict::Owed(Owed {
                        what: format!(
                            "proof.script names {script}, and this tree does not hold it as a file"
                        ),
                        step: Step::Say("add the script, or name the right one.".into()),
                    }));
                }
            },
        };
        let target = format!("{} ({})", row.service, row.environment);
        let found = match Place::of(self.root, self.file, &row.raw)?.read() {
            Found::Record(found) if !is_of(&found, row.call) => Found::Unreadable,
            found => found,
        };
        Ok(match found {
            Found::Nothing => return owed(no_record(row, &target)),
            Found::Unreadable => {
                return owed(format!(
                    "the record of the run against {target} cannot be read"
                ));
            }
            Found::Record(found) => {
                if let Some(why) = &found.failure {
                    return owed(format!(
                        "the last run against {target}, at the commit {}, failed: {why}",
                        found.commit
                    ));
                }
                let what = match &now {
                    Some((name, now)) => match changed(&found.inputs, now) {
                        Some(what) => Some(what),
                        None => record::changed_beside(self.root, self.disk, name, &found.beside)?
                            .map(|name| format!("{name} changed since")),
                    },
                    None => None,
                };
                if let Some(what) = what {
                    return owed(format!(
                        "the record of the run at the commit {} is stale: {what}",
                        found.commit
                    ));
                }
                Verdict::Proved(proved(&found, row, &target))
            }
        })
    }
}

/// Whether the record is one that this kind of call writes.
fn is_of(found: &Record, call: &ServiceCall) -> bool {
    let is_complete = found.failure.is_some() || !found.calls.is_empty();
    is_complete
        && match (call, &found.inputs) {
            (ServiceCall::Tool(tool), Inputs::Tool(called)) => tool == called,
            (ServiceCall::Script(_), inputs) => !matches!(inputs, Inputs::Tool(_)),
            (ServiceCall::Tool(_), _) => false,
        }
}

fn no_record(row: &ServiceRow<'_>, target: &str) -> String {
    let (run, missing) = match row.call {
        ServiceCall::Script(_) => (
            format!("run against {target}"),
            format!("no run against {target} is on record"),
        ),
        ServiceCall::Tool(tool) => (
            format!("call of {tool} with the input of the row"),
            format!("no call of {tool} with the input of the row is on record"),
        ),
    };
    let today = date(record::now());
    match row.due {
        Some(due) if due < today.get(..10).unwrap_or_default() => {
            format!("the {run} was due on {due}, and none is on record")
        }
        Some(due) => format!("{missing}; it is due on {due}"),
        None => format!("{missing} for this row"),
    }
}

fn changed(then: &Inputs, now: &Inputs) -> Option<String> {
    if then == now {
        return None;
    }
    Some(match (then, now) {
        (Inputs::Files(then), Inputs::Files(now)) => {
            let mut names = then.keys().chain(now.keys());
            let name = names.find(|name| then.get(*name) != now.get(*name));
            format!("{} changed since", name.map_or("a file", String::as_str))
        }
        (_, Inputs::Tree { unread, .. }) => format!(
            "the imports of {unread} cannot be followed, so a record holds only for the files of its run, and they changed since (import a committed file of the project by a relative path, write node: before a module of Node.js, name each package in a package.json, and use require only in a call with a literal name, with no createRequire)"
        ),
        _ => "what the script imports changed since".into(),
    })
}

fn proved(found: &Record, row: &ServiceRow<'_>, target: &str) -> String {
    let on = date(found.at);
    match row.call {
        ServiceCall::Tool(tool) => format!("proved; a call of {tool} on {on}"),
        ServiceCall::Script(_) => {
            let calls = found.calls.len();
            let plural = if calls == 1 { "call" } else { "calls" };
            format!(
                "proved; a run against {target} on {on} at the commit {} made {calls} {plural}, all ok",
                found.commit
            )
        }
    }
}

/// The lines of the rows that are not proved, and the lines of those that are.
pub(crate) fn lines(
    (root, disk): (&Path, &Path),
    landed: &[String],
    base: &str,
    file: &str,
    text: &str,
    reading: &Reading,
) -> Result<(Vec<String>, Vec<String>), CheckError> {
    let asked = Asked {
        root,
        disk,
        landed,
        base,
        file,
    };
    let (mut faults, mut proved) = (Vec::new(), Vec::new());
    for row in rows(reading, text) {
        let name = row.name();
        match asked.verdict(&row)? {
            Verdict::Proved(line) => proved.push(format!("{name}: {line}")),
            Verdict::Owed(Owed { what, step }) => {
                let step = match step {
                    Step::Run(words) => format!("`{words} --root {}`", shell_word(root)),
                    Step::Say(step) => step,
                };
                faults.push(format!("{name}: {what}. Next step: {step}"));
            }
        }
    }
    Ok((faults, proved))
}

pub(crate) fn has_rows(text: &str) -> bool {
    plan_run::rows_of(text)
        .iter()
        .any(|row| row["proof"]["kind"] == "service")
}

/// The first row of the file at HEAD of `root` that is not proved. `disk` is the folder of the person.
pub(crate) fn owed(
    root: &Path,
    disk: &Path,
    base: &str,
    file: &str,
) -> Result<Option<Owed>, CheckError> {
    let root = root.canonicalize().map_err(io)?;
    let Some(text) = git::name_of(file)
        .and_then(|name| git::read_project_file(&root, &name))
        .and_then(|bytes| String::from_utf8(bytes).ok())
    else {
        return Ok(None);
    };
    if !has_rows(&text) {
        return Ok(None);
    }
    let landed = landed(&root, base)?;
    let start = landed.first().cloned().unwrap_or_default();
    let asked = Asked {
        root: &root,
        disk,
        landed: &landed,
        base: &start,
        file,
    };
    let reading = read(&text)?;
    for row in rows(&reading, &text) {
        if let Verdict::Owed(Owed { what, step }) = asked.verdict(&row)? {
            let what = format!("{}: {what}", row.name());
            return Ok(Some(Owed { what, step }));
        }
    }
    Ok(None)
}

/// Whether each service row of the file is proved for the files of HEAD. When this is not known, it is not.
pub(crate) fn all_held(root: &Path, base: &str, file: &str) -> bool {
    matches!(owed(root, root, base, file), Ok(None))
}
