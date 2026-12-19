use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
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
pub struct JsonPlaces {
    pub file: String,
    pub line: String,
    pub rule: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonSpec {
    pub required: Vec<(String, JsonType)>,
    pub findings: String,
    pub places: Option<JsonPlaces>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Format {
    Sarif,
    Junit { needed: Vec<String> },
    Lcov,
    Json(JsonSpec),
    Oxfmt,
    Tsc,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub file: String,
    pub line: Option<u32>,
    pub rule: Option<String>,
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
        Format::Oxfmt => parse_oxfmt(&text),
        Format::Tsc => parse_tsc(&text),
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
    if !value
        .get("version")
        .and_then(Value::as_str)
        .is_some_and(|text| !text.trim().is_empty())
    {
        return Err("the report has no SARIF version".into());
    }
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
        let named = run
            .get("tool")
            .and_then(|tool| tool.get("driver"))
            .and_then(|driver| driver.get("name"))
            .and_then(Value::as_str)
            .is_some_and(|name| !name.trim().is_empty());
        if !named {
            return Err("a run does not name its tool".into());
        }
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
    let rule = result
        .get("ruleId")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Some(Location { file, line, rule })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LcovFile {
    pub file: String,
    pub lines: Vec<(u32, u64)>,
}

pub fn lcov_files(path: &Path) -> Result<Vec<LcovFile>, String> {
    let text =
        fs::read_to_string(path).map_err(|error| format!("the report cannot be read: {error}"))?;
    if text.trim().is_empty() {
        return Err("the report is empty".into());
    }
    read_lcov(&text)
}

fn parse_lcov(text: &str) -> Result<Parsed, String> {
    let mut parsed = Parsed {
        count: 0,
        locations: Vec::new(),
    };
    for record in read_lcov(text)? {
        for (number, hits) in &record.lines {
            if *hits == 0 {
                parsed.count += 1;
                parsed.locations.push(Location {
                    file: record.file.clone(),
                    line: Some(*number),
                    rule: None,
                });
            }
        }
    }
    Ok(parsed)
}

fn read_lcov(text: &str) -> Result<Vec<LcovFile>, String> {
    const KNOWN: [&str; 10] = [
        "TN:", "FN:", "FNDA:", "FNF:", "FNH:", "BRDA:", "BRF:", "BRH:", "VER:", "FNL:",
    ];
    struct Record {
        file: String,
        lines: Vec<(u32, u64)>,
        found: Option<usize>,
        hit: Option<usize>,
    }
    let mut files: Vec<LcovFile> = Vec::new();
    let mut open: Option<Record> = None;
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
            files.push(LcovFile {
                file: record.file,
                lines: record.lines,
            });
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
    if files.is_empty() {
        return Err("the report holds no record".into());
    }
    Ok(files)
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
    let items = object
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("the findings key {key} is not a list"))?;
    let mut locations = Vec::new();
    if let Some(places) = &spec.places {
        for item in items {
            locations.push(json_location(item, places)?);
        }
    }
    Ok(Parsed {
        count: items.len(),
        locations,
    })
}

fn json_location(item: &Value, places: &JsonPlaces) -> Result<Location, String> {
    let file = item
        .get(&places.file)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("a finding has no text under {}", places.file))?
        .to_owned();
    let line = item
        .get(&places.line)
        .and_then(Value::as_u64)
        .and_then(|number| u32::try_from(number).ok())
        .ok_or_else(|| format!("a finding has no line number under {}", places.line))?;
    let rule = match &places.rule {
        None => None,
        Some(key) => Some(
            item.get(key)
                .and_then(Value::as_str)
                .ok_or_else(|| format!("a finding has no text under {key}"))?
                .to_owned(),
        ),
    };
    Ok(Location {
        file,
        line: Some(line),
        rule,
    })
}

fn parse_oxfmt(text: &str) -> Result<Parsed, String> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let (first, last) = match (lines.first(), lines.last()) {
        (Some(first), Some(last)) if lines.len() >= 3 => (*first, *last),
        _ => return Err("the report is too short to be a finished check".into()),
    };
    if first != "Checking formatting..." {
        return Err("the report does not start with the check header".into());
    }
    let checked: usize = last
        .strip_prefix("Finished in ")
        .and_then(|rest| rest.split_once(" on "))
        .and_then(|(_, rest)| rest.split_once(" files"))
        .and_then(|(count, _)| count.trim().parse().ok())
        .ok_or("the report does not end with a finished line")?;
    if checked == 0 {
        return Err("the check covered no file".into());
    }
    let mut files = Vec::new();
    let mut all_clean = false;
    let mut declared: Option<usize> = None;
    for line in &lines[1..lines.len() - 1] {
        if *line == "All matched files use the correct format." {
            all_clean = true;
        } else if let Some(rest) = line.strip_prefix("Format issues found in above ") {
            declared = Some(
                rest.split_once(" files")
                    .and_then(|(count, _)| count.trim().parse().ok())
                    .ok_or_else(|| format!("bad summary line: {line}"))?,
            );
        } else if let Some(path) = line
            .strip_suffix("ms)")
            .and_then(|rest| rest.rsplit_once(" ("))
            .map(|(path, _)| path)
            .filter(|path| !path.is_empty())
        {
            files.push(path.to_owned());
        } else {
            return Err(format!("unknown line in the report: {line}"));
        }
    }
    match (all_clean, declared) {
        (true, None) if files.is_empty() => Ok(Parsed {
            count: 0,
            locations: Vec::new(),
        }),
        (false, Some(count)) if count == files.len() && count > 0 => Ok(Parsed {
            count,
            locations: files
                .into_iter()
                .map(|file| Location {
                    file,
                    line: None,
                    rule: Some("format".into()),
                })
                .collect(),
        }),
        _ => Err("the files listed and the summary lines do not agree".into()),
    }
}

fn tsc_diagnostic(line: &str) -> Result<Option<(bool, Option<Location>)>, String> {
    let (place, rest) = match line.split_once("): ") {
        Some((before, after)) if before.contains('(') => (Some(before), after),
        _ => (None, line),
    };
    let Some((severity, after)) = rest.split_once(" TS") else {
        return Ok(None);
    };
    if !matches!(severity, "error" | "warning" | "message") {
        return Ok(None);
    }
    let Some((code, _)) = after.split_once(": ") else {
        return Ok(None);
    };
    if code.is_empty() || !code.chars().all(|c| c.is_ascii_digit()) {
        return Ok(None);
    }
    let location = match place {
        None => None,
        Some(place) => {
            let (file, coordinates) = place
                .rsplit_once('(')
                .ok_or_else(|| format!("bad place in: {line}"))?;
            let number = coordinates
                .split(',')
                .next()
                .and_then(|text| text.parse().ok())
                .ok_or_else(|| format!("bad line number in: {line}"))?;
            Some(Location {
                file: file.to_owned(),
                line: Some(number),
                rule: Some(format!("TS{code}")),
            })
        }
    };
    Ok(Some((severity == "error", location)))
}

fn tsc_statistic(line: &str) -> Option<(&str, bool)> {
    let (key, value) = line.split_once(':')?;
    let plain = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphabetic() || c == ' ' || c == '/' || c == '-');
    (plain && !value.trim().is_empty()).then(|| (key, is_measure(key, value.trim())))
}

fn is_measure(key: &str, value: &str) -> bool {
    let whole = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    if key == "Memory used" {
        return value.strip_suffix('K').is_some_and(whole);
    }
    if key.ends_with(" time") {
        return value.strip_suffix('s').is_some_and(|number| {
            number
                .split_once('.')
                .is_some_and(|(units, parts)| whole(units) && whole(parts))
        });
    }
    whole(value)
}

fn parse_tsc(text: &str) -> Result<Parsed, String> {
    let mut parsed = Parsed {
        count: 0,
        locations: Vec::new(),
    };
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut blocks = 0;
    let mut in_block = false;
    let mut in_diagnostic = false;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        if line.starts_with(char::is_whitespace) {
            if !in_diagnostic {
                return Err(format!("a detail line has no diagnostic: {line}"));
            }
        } else if let Some((is_error, location)) = tsc_diagnostic(line)? {
            if in_block {
                return Err(format!(
                    "a diagnostic sits inside a statistics block: {line}"
                ));
            }
            in_diagnostic = true;
            if is_error && seen.insert(line) {
                parsed.count += 1;
                parsed.locations.extend(location);
            }
        } else if let Some((key, numeric)) = tsc_statistic(line) {
            if !numeric {
                return Err(format!("a statistic is not a number: {line}"));
            }
            in_diagnostic = false;
            match (key, in_block) {
                ("Files", false) => in_block = true,
                ("Total time", true) => {
                    in_block = false;
                    blocks += 1;
                }
                ("Files" | "Total time", _) => {
                    return Err(format!("a statistic is repeated or out of order: {line}"));
                }
                _ => {}
            }
        } else {
            return Err(format!("unknown line in the report: {line}"));
        }
    }
    if blocks == 0 || in_block {
        return Err("the report has no complete statistics block, so the run is not proven".into());
    }
    Ok(parsed)
}

#[derive(Default)]
struct Suite {
    root: bool,
    tests: usize,
    declared_failures: Option<usize>,
    declared_errors: Option<usize>,
    declared_skipped: Option<usize>,
    declared_tests: Option<usize>,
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
        } else if name == "testsuites" {
            return Err("a testsuites element is not the root".into());
        }
        match name.as_str() {
            "testsuites" | "testsuite" => {
                let attrs = attributes(start)?;
                let root = name == "testsuites";
                let declared = count_attribute(&attrs, "tests")?;
                if declared.is_none() && !root {
                    return Err("a suite has no tests count".into());
                }
                self.suites.push(Suite {
                    root,
                    declared_tests: declared,
                    declared_failures: count_attribute(&attrs, "failures")?,
                    declared_errors: count_attribute(&attrs, "errors")?,
                    declared_skipped: count_attribute(&attrs, "skipped")?,
                    ..Suite::default()
                });
            }
            "testcase" => {
                if self.suites.last().is_none_or(|suite| suite.root) || self.case.is_some() {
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
                for suite in &mut self.suites {
                    suite.tests += 1;
                    suite.failures += usize::from(case.failed);
                    suite.errors += usize::from(case.errored);
                    suite.skipped += usize::from(case.skipped);
                }
                self.cases.push(case);
            }
            "testsuites" | "testsuite" => {
                let suite = self.suites.pop().ok_or("a suite closes twice")?;
                if suite.declared_tests.is_some_and(|n| n != suite.tests)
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

pub fn junit_ran_files(path: &Path) -> Result<BTreeSet<String>, String> {
    let text =
        fs::read_to_string(path).map_err(|error| format!("the report cannot be read: {error}"))?;
    Ok(read_junit(&text)?
        .into_iter()
        .filter(|case| !case.skipped)
        .filter_map(|case| case.file)
        .collect())
}

pub fn junit_skipped(path: &Path) -> Result<Vec<Location>, String> {
    let text =
        fs::read_to_string(path).map_err(|error| format!("the report cannot be read: {error}"))?;
    Ok(read_junit(&text)?
        .into_iter()
        .filter(|case| case.skipped)
        .map(|case| Location {
            file: case.file.unwrap_or_default(),
            line: case.line,
            rule: Some(format!("skipped test: {}", case.name)),
        })
        .collect())
}

fn read_junit(text: &str) -> Result<Vec<Case>, String> {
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
    Ok(state.cases)
}

fn parse_junit(text: &str, needed: &[String]) -> Result<Parsed, String> {
    let cases = read_junit(text)?;
    for name in needed {
        let mut matching = cases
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
    for case in cases.iter().filter(|case| case.failed || case.errored) {
        parsed.count += 1;
        if let Some(file) = &case.file {
            parsed.locations.push(Location {
                file: file.clone(),
                line: case.line,
                rule: None,
            });
        }
    }
    Ok(parsed)
}

pub fn oxfmt_failures(text: &str) -> Option<Vec<Vec<String>>> {
    const TRAILER: &str = "Error occurred when checking code style in the above files.";
    let mut failures: Vec<Vec<String>> = Vec::new();
    let mut open = false;
    let mut closed = false;
    for line in text.lines() {
        let trimmed = line.trim_end();
        if trimmed.trim().is_empty() {
            open = false;
        } else if trimmed == TRAILER {
            if closed {
                return None;
            }
            closed = true;
            open = false;
        } else if closed {
            return None;
        } else if trimmed.starts_with("  x ") {
            failures.push(vec![trimmed.to_owned()]);
            open = true;
        } else if open {
            failures.last_mut()?.push(trimmed.to_owned());
        } else {
            return None;
        }
    }
    (closed && !failures.is_empty()).then_some(failures)
}
