use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonType {
    Object,
    Array,
    String,
    Number,
    Bool,
    Null,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonSpec {
    pub required: Vec<(String, JsonType)>,
    pub findings: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Format {
    Sarif,
    Junit { needed: Vec<String> },
    Lcov,
    Json(JsonSpec),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub file: String,
    pub line: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Findings {
        count: usize,
        locations: Vec<Location>,
    },
    Invalid(String),
}

struct Parsed {
    count: usize,
    locations: Vec<Location>,
}

pub fn read(format: &Format, exit_code: Option<i32>, path: &Path) -> Outcome {
    let Some(code) = exit_code else {
        return Outcome::Invalid("the tool ended with no exit code".into());
    };
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => return Outcome::Invalid(format!("the report cannot be read: {error}")),
    };
    if text.trim().is_empty() {
        return Outcome::Invalid("the report is empty".into());
    }
    let parsed = match format {
        Format::Sarif => parse_sarif(&text),
        Format::Junit { needed } => parse_junit(&text, needed),
        Format::Lcov => parse_lcov(&text),
        Format::Json(spec) => parse_json(&text, spec),
    };
    match parsed {
        Err(reason) => Outcome::Invalid(reason),
        Ok(found) if found.count > 0 => Outcome::Findings {
            count: found.count,
            locations: found.locations,
        },
        Ok(_) if code == 0 => Outcome::Pass,
        Ok(_) => Outcome::Invalid(format!(
            "the tool exited with code {code} and the report shows no finding"
        )),
    }
}

fn parse_sarif(text: &str) -> Result<Parsed, String> {
    let value: Value = serde_json::from_str(text).map_err(|error| format!("not JSON: {error}"))?;
    let runs = value
        .get("runs")
        .and_then(Value::as_array)
        .ok_or("no runs list")?;
    if runs.is_empty() {
        return Err("the runs list is empty".into());
    }
    let mut parsed = Parsed {
        count: 0,
        locations: Vec::new(),
    };
    for run in runs {
        let results = run
            .get("results")
            .and_then(Value::as_array)
            .ok_or("a run has no results list")?;
        let failed_invocation = run
            .get("invocations")
            .and_then(Value::as_array)
            .is_some_and(|list| {
                list.iter()
                    .any(|item| item.get("executionSuccessful") == Some(&Value::Bool(false)))
            });
        if failed_invocation {
            return Err("a run reports that the tool did not finish".into());
        }
        for result in results {
            parsed.count += 1;
            if let Some(location) = sarif_location(result) {
                parsed.locations.push(location);
            }
        }
    }
    Ok(parsed)
}

fn sarif_location(result: &Value) -> Option<Location> {
    let physical = result.get("locations")?.get(0)?.get("physicalLocation")?;
    let file = physical
        .get("artifactLocation")?
        .get("uri")?
        .as_str()?
        .to_owned();
    let line = physical
        .get("region")
        .and_then(|region| region.get("startLine"))
        .and_then(Value::as_u64)
        .and_then(|line| u32::try_from(line).ok());
    Some(Location { file, line })
}

fn parse_lcov(text: &str) -> Result<Parsed, String> {
    const KNOWN: [&str; 10] = [
        "TN:", "FN:", "FNDA:", "FNF:", "FNH:", "BRDA:", "BRF:", "BRH:", "VER:", "FNL:",
    ];
    struct Record {
        file: String,
        lines: Vec<(u32, u64)>,
        found: Option<usize>,
        hit: Option<usize>,
    }
    let mut parsed = Parsed {
        count: 0,
        locations: Vec::new(),
    };
    let mut open: Option<Record> = None;
    let mut records = 0;
    for line in text
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
    {
        if line == "end_of_record" {
            let record = open.take().ok_or("end_of_record with no record")?;
            if record
                .found
                .is_some_and(|found| found != record.lines.len())
            {
                return Err(format!("{}: LF does not match the DA lines", record.file));
            }
            let covered = record.lines.iter().filter(|(_, hits)| *hits > 0).count();
            if record.hit.is_some_and(|hit| hit != covered) {
                return Err(format!("{}: LH does not match the DA lines", record.file));
            }
            for (number, hits) in &record.lines {
                if *hits == 0 {
                    parsed.count += 1;
                    parsed.locations.push(Location {
                        file: record.file.clone(),
                        line: Some(*number),
                    });
                }
            }
            records += 1;
        } else if let Some(file) = line.strip_prefix("SF:") {
            if open.is_some() {
                return Err("a record starts before the last one has end_of_record".into());
            }
            open = Some(Record {
                file: file.to_owned(),
                lines: Vec::new(),
                found: None,
                hit: None,
            });
        } else if let Some(record) = open.as_mut() {
            if let Some(rest) = line.strip_prefix("DA:") {
                record.lines.push(lcov_line(rest)?);
            } else if let Some(rest) = line.strip_prefix("LF:") {
                record.found = Some(rest.parse().map_err(|_| format!("bad LF line: {line}"))?);
            } else if let Some(rest) = line.strip_prefix("LH:") {
                record.hit = Some(rest.parse().map_err(|_| format!("bad LH line: {line}"))?);
            } else if !KNOWN.iter().any(|prefix| line.starts_with(prefix)) {
                return Err(format!("unknown line in a record: {line}"));
            }
        } else if !line.starts_with("TN:") {
            return Err(format!("line outside a record: {line}"));
        }
    }
    if open.is_some() {
        return Err("the last record has no end_of_record".into());
    }
    if records == 0 {
        return Err("the report holds no record".into());
    }
    Ok(parsed)
}

fn lcov_line(rest: &str) -> Result<(u32, u64), String> {
    let mut parts = rest.split(',');
    let number = parts.next().and_then(|part| part.parse().ok());
    let hits = parts.next().and_then(|part| part.parse().ok());
    match (number, hits) {
        (Some(number), Some(hits)) => Ok((number, hits)),
        _ => Err(format!("bad DA line: DA:{rest}")),
    }
}

fn parse_json(text: &str, spec: &JsonSpec) -> Result<Parsed, String> {
    let value: Value = serde_json::from_str(text).map_err(|error| format!("not JSON: {error}"))?;
    let object = value.as_object().ok_or("the top level is not an object")?;
    for (key, wanted) in &spec.required {
        let found = object
            .get(key)
            .ok_or_else(|| format!("the key {key} is missing"))?;
        let matches = match wanted {
            JsonType::Object => found.is_object(),
            JsonType::Array => found.is_array(),
            JsonType::String => found.is_string(),
            JsonType::Number => found.is_number(),
            JsonType::Bool => found.is_boolean(),
            JsonType::Null => found.is_null(),
        };
        if !matches {
            return Err(format!("the key {key} has the wrong type"));
        }
    }
    let key = &spec.findings;
    let count = object
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("the findings key {key} is not a list"))?
        .len();
    Ok(Parsed {
        count,
        locations: Vec::new(),
    })
}

#[derive(Default)]
struct Suite {
    tests: usize,
    declared_failures: Option<usize>,
    declared_errors: Option<usize>,
    declared_skipped: Option<usize>,
    declared_tests: usize,
    failures: usize,
    errors: usize,
    skipped: usize,
}

#[derive(Default)]
struct Case {
    name: String,
    classname: String,
    file: Option<String>,
    line: Option<u32>,
    failed: bool,
    errored: bool,
    skipped: bool,
}

fn attributes(start: &BytesStart<'_>) -> Result<BTreeMap<String, String>, String> {
    let mut found = BTreeMap::new();
    for attribute in start.attributes() {
        let attribute = attribute.map_err(|error| format!("bad attribute: {error}"))?;
        let key = attribute.key.as_ref().to_owned();
        let value = attribute
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|error| format!("bad attribute value: {error}"))?
            .into_owned();
        found.insert(key, value);
    }
    Ok(found)
}

fn count_attribute(attrs: &BTreeMap<String, String>, key: &str) -> Result<Option<usize>, String> {
    match attrs.get(key) {
        None => Ok(None),
        Some(text) => text
            .trim()
            .parse()
            .map(Some)
            .map_err(|_| format!("the {key} count is not a number")),
    }
}

struct JunitState {
    open: Vec<String>,
    suites: Vec<Suite>,
    case: Option<Case>,
    cases: Vec<Case>,
    root_seen: bool,
}

impl JunitState {
    fn open(&mut self, start: &BytesStart<'_>) -> Result<(), String> {
        let name = start.local_name().as_ref().to_owned();
        if self.open.is_empty() {
            if name != "testsuites" && name != "testsuite" {
                return Err(format!("the root element is {name}, not a JUnit report"));
            }
            self.root_seen = true;
        }
        match name.as_str() {
            "testsuite" => {
                let attrs = attributes(start)?;
                let declared =
                    count_attribute(&attrs, "tests")?.ok_or("a suite has no tests count")?;
                self.suites.push(Suite {
                    declared_tests: declared,
                    declared_failures: count_attribute(&attrs, "failures")?,
                    declared_errors: count_attribute(&attrs, "errors")?,
                    declared_skipped: count_attribute(&attrs, "skipped")?,
                    ..Suite::default()
                });
            }
            "testcase" => {
                if self.suites.is_empty() || self.case.is_some() {
                    return Err("a test case is outside a suite".into());
                }
                let attrs = attributes(start)?;
                self.case = Some(Case {
                    name: attrs.get("name").cloned().unwrap_or_default(),
                    classname: attrs.get("classname").cloned().unwrap_or_default(),
                    file: attrs.get("file").cloned(),
                    line: attrs.get("line").and_then(|text| text.parse().ok()),
                    ..Case::default()
                });
            }
            "failure" | "error" | "skipped" => {
                let case = self
                    .case
                    .as_mut()
                    .ok_or("a result is outside a test case")?;
                match name.as_str() {
                    "failure" => case.failed = true,
                    "error" => case.errored = true,
                    _ => case.skipped = true,
                }
            }
            _ => {}
        }
        self.open.push(name);
        Ok(())
    }

    fn close(&mut self) -> Result<(), String> {
        let name = self.open.pop().ok_or("an end tag with no start tag")?;
        match name.as_str() {
            "testcase" => {
                let case = self.case.take().ok_or("a test case closes twice")?;
                let suite = self.suites.last_mut().ok_or("a test case has no suite")?;
                suite.tests += 1;
                suite.failures += usize::from(case.failed);
                suite.errors += usize::from(case.errored);
                suite.skipped += usize::from(case.skipped);
                self.cases.push(case);
            }
            "testsuite" => {
                let suite = self.suites.pop().ok_or("a suite closes twice")?;
                if suite.declared_tests != suite.tests
                    || suite.declared_failures.is_some_and(|n| n != suite.failures)
                    || suite.declared_errors.is_some_and(|n| n != suite.errors)
                    || suite.declared_skipped.is_some_and(|n| n != suite.skipped)
                {
                    return Err("a suite has counts that do not match its cases".into());
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn parse_junit(text: &str, needed: &[String]) -> Result<Parsed, String> {
    let mut reader = Reader::from_str(text);
    let mut state = JunitState {
        open: Vec::new(),
        suites: Vec::new(),
        case: None,
        cases: Vec::new(),
        root_seen: false,
    };
    loop {
        match reader
            .read_event()
            .map_err(|error| format!("not XML: {error}"))?
        {
            Event::Start(start) => state.open(&start)?,
            Event::Empty(start) => {
                state.open(&start)?;
                state.close()?;
            }
            Event::End(_) => state.close()?,
            Event::Eof => break,
            _ => {}
        }
    }
    if !state.open.is_empty() {
        return Err("the report is cut off: an element is not closed".into());
    }
    if !state.root_seen {
        return Err("the report has no root element".into());
    }
    if state.cases.is_empty() {
        return Err("the report holds no test case".into());
    }
    for name in needed {
        let mut matching = state
            .cases
            .iter()
            .filter(|case| {
                case.name == *name || format!("{}.{}", case.classname, case.name) == *name
            })
            .peekable();
        if matching.peek().is_none() {
            return Err(format!("the needed test {name} is not in the report"));
        }
        if matching.any(|case| case.skipped) {
            return Err(format!("the needed test {name} was skipped"));
        }
    }
    let mut parsed = Parsed {
        count: 0,
        locations: Vec::new(),
    };
    for case in state
        .cases
        .iter()
        .filter(|case| case.failed || case.errored)
    {
        parsed.count += 1;
        if let Some(file) = &case.file {
            parsed.locations.push(Location {
                file: file.clone(),
                line: case.line,
            });
        }
    }
    Ok(parsed)
}
