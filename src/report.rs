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
    DartAnalyzer,
    Junit {
        folder: String,
        needed: BTreeSet<String>,
    },
    Json(JsonSpec),
    BunFmt(usize),
    BunLint(usize),
    BunCheck,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Location {
    pub file: String,
    pub line: Option<u32>,
    pub rule: Option<String>,
    pub message: Option<String>,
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
    read_with(exit_code, path, |text| match format {
        Format::Sarif => parse_sarif(text),
        Format::DartAnalyzer => parse_analyzer(text),
        Format::Junit { folder, needed } => parse_junit(&read_junit(text)?, folder, needed),
        Format::Json(spec) => parse_json(text, spec),
        Format::BunFmt(expected) => parse_format(text, *expected),
        Format::BunLint(expected) => parse_lint(text, *expected),
        Format::BunCheck => parse_check(text),
    })
}

fn read_with(
    exit_code: Option<i32>,
    path: &Path,
    parse: impl FnOnce(&str) -> Result<Parsed, String>,
) -> Outcome {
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
    match parse(&text) {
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
        if let Some(invocations) = run.get("invocations") {
            for item in invocations.as_array().ok_or("invocations is not a list")? {
                if item.get("executionSuccessful").and_then(Value::as_bool) != Some(true) {
                    return Err("a run has no successful completion".into());
                }
            }
        }
        for result in results {
            if !result.is_object() {
                return Err("a SARIF result is not an object".into());
            }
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
    let message = result
        .get("message")
        .and_then(|message| message.get("text"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    Some(Location {
        file,
        line,
        rule,
        message,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LcovFile {
    pub file: String,
    pub(crate) project_path: Option<String>,
    pub lines: Vec<(u32, u64)>,
}

#[derive(Debug)]
pub enum LcovError {
    Invalid(String),
    Missing {
        files: BTreeSet<String>,
        records: Vec<LcovFile>,
    },
}

pub fn lcov_files<'a>(
    root: &Path,
    parts: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    expected: &BTreeSet<String>,
) -> Result<Vec<LcovFile>, LcovError> {
    let mut missing = expected.clone();
    let mut records = Vec::new();
    for (folder, bytes) in parts {
        let text = std::str::from_utf8(bytes).map_err(|e| LcovError::Invalid(e.to_string()))?;
        for mut record in read_lcov(text).map_err(LcovError::Invalid)? {
            let name = Path::new(&record.file)
                .strip_prefix(root)
                .ok()
                .and_then(Path::to_str)
                .map(str::to_owned)
                .or_else(|| crate::covered::project_path(folder, &record.file));
            if !record.lines.is_empty()
                && let Some(path) = &name
            {
                missing.remove(path);
            }
            record.project_path = name;
            record.file = crate::covered::in_folder(folder, &record.file);
            records.push(record);
        }
    }
    if missing.is_empty() {
        Ok(records)
    } else {
        Err(LcovError::Missing {
            files: missing,
            records,
        })
    }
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
            if record.found.is_some() != record.hit.is_some() {
                return Err("the line totals are incomplete".into());
            }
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
                project_path: None,
                lines: record.lines,
            });
        } else if let Some(file) = line.strip_prefix("SF:") {
            if file.trim().is_empty() {
                return Err("a coverage record has no file name".into());
            }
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
                if record.found.is_some() {
                    return Err("duplicate LF total".into());
                }
                record.found = Some(rest.parse().map_err(|_| format!("bad LF line: {line}"))?);
            } else if let Some(rest) = line.strip_prefix("LH:") {
                if record.hit.is_some() {
                    return Err("duplicate LH total".into());
                }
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
        (Some(number), Some(hits))
            if number > 0
                && parts.next().is_none_or(|checksum| !checksum.is_empty())
                && parts.next().is_none() =>
        {
            Ok((number, hits))
        }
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
    let message = item
        .get("message")
        .map(|said| {
            said.as_str()
                .ok_or("a finding has a message that is no text")
        })
        .transpose()?
        .map(str::to_owned);
    Ok(Location {
        file,
        line: Some(line),
        rule,
        message,
    })
}

fn parse_lint(text: &str, expected: usize) -> Result<Parsed, String> {
    let value: Value = serde_json::from_str(text).map_err(|error| format!("not JSON: {error}"))?;
    let pinned: Value = serde_json::from_str(crate::check::LINT_SETTINGS)
        .map_err(|error| format!("the pinned lint rules are not JSON: {error}"))?;
    let rules = pinned["rules"].as_object().map(serde_json::Map::len);
    if expected == 0
        || value["number_of_files"] != expected
        || value["number_of_rules"].as_u64() != rules.and_then(|count| u64::try_from(count).ok())
    {
        return Err("bun lint did not check every file with the pinned rules".into());
    }
    let mut locations = Vec::new();
    for item in value["diagnostics"]
        .as_array()
        .ok_or("no diagnostics list")?
    {
        let file = item["filename"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("missing lint filename")?;
        let line = item["labels"][0]["span"]["line"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 0)
            .ok_or("missing lint line")?;
        let rule = item["code"]
            .as_str()
            .or_else(|| item["message"].as_str())
            .ok_or("missing lint diagnostic")?;
        locations.push(Location {
            file: file.to_owned(),
            line: Some(line),
            rule: Some(rule.to_owned()),
            message: joined(
                item["code"].as_str().and(item["message"].as_str()),
                item["help"].as_str(),
            ),
        });
    }
    Ok(Parsed {
        count: locations.len(),
        locations,
    })
}

/// The message of a tool and its advice, as one text.
fn joined(message: Option<&str>, advice: Option<&str>) -> Option<String> {
    let Some(advice) = advice else {
        return message.map(str::to_owned);
    };
    let message = message.unwrap_or_default().trim_end();
    let stop = if message.is_empty() || message.ends_with(['.', '!', '?', ':']) {
        ""
    } else {
        "."
    };
    Some(format!("{message}{stop} {advice}"))
}

/// The last line of the format tool, for this number of files with another format.
pub(crate) fn format_summary(count: usize, expected: usize) -> String {
    match count {
        0 if expected == 1 => "1 file is formatted.".into(),
        0 => format!("All {expected} files are formatted."),
        1 => "1 file needs formatting. Run bun fmt to fix it.".into(),
        n => format!("{n} files need formatting. Run bun fmt to fix them."),
    }
}

fn parse_format(text: &str, expected: usize) -> Result<Parsed, String> {
    // The report then holds only the names of the files that a tool wrote.
    if expected == 0 {
        return Ok(Parsed {
            count: 0,
            locations: Vec::new(),
        });
    }
    let mut lines = crate::old_format::of_tool(text).lines();
    let summary = lines.next_back().ok_or("missing format summary")?;
    let locations: Vec<_> = lines
        .map(|file| Location {
            file: file.to_owned(),
            line: None,
            rule: Some("format".into()),
            message: Some(
                "not in the standard format. `hard-eng format` with the same --base repairs it"
                    .into(),
            ),
        })
        .collect();
    let count = locations.len();
    if expected == 0 || count > expected || summary != format_summary(count, expected) {
        return Err(format!("incomplete format report: {summary}"));
    }
    Ok(Parsed { count, locations })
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
    let Some((code, said)) = after.split_once(": ") else {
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
                message: Some(said.to_owned()),
            })
        }
    };
    Ok(Some((severity == "error", location)))
}

/// A count as the checker prints it: `999`, or `1,000` in groups of three.
fn count(text: &str) -> Option<usize> {
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
    if let Some((first, rest)) = text.split_once(',')
        && (first.len() > 3
            || first.starts_with('0')
            || !is_number(first)
            || !rest
                .split(',')
                .all(|group| group.len() == 3 && is_number(group)))
    {
        return None;
    }
    let digits = text.replace(',', "");
    is_number(&digits).then(|| digits.parse().ok())?
}

fn file_count(text: &str) -> Option<usize> {
    if text == "1 file" {
        return Some(1);
    }
    count(text.strip_suffix(" files")?).filter(|n| *n > 1)
}

fn check_summary(line: &str, errors: usize) -> bool {
    let Some((summary, time)) = line
        .strip_suffix(']')
        .and_then(|line| line.rsplit_once(" ["))
    else {
        return false;
    };
    let number = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    if !time
        .strip_suffix("ms")
        .or_else(|| time.strip_suffix('s'))
        .and_then(|n| n.split_once('.'))
        .is_some_and(|(a, b)| number(a) && number(b))
    {
        return false;
    }
    let files = if errors == 0 {
        summary.strip_prefix("✓ No type errors in ")
    } else {
        let Some((found, checked)) = summary.split_once(", checked ") else {
            return false;
        };
        let label = if errors == 1 { " error" } else { " errors" };
        let (prefix, files) = found
            .split_once(" in ")
            .map_or((found, None), |(a, b)| (a, Some(b)));
        let told = prefix.strip_prefix("Found ");
        let told = told.and_then(|told| count(told.strip_suffix(label)?));
        if told != Some(errors)
            || files.is_some_and(|names| file_count(names).is_none_or(|n| n > errors))
        {
            return false;
        }
        Some(checked)
    };
    files.and_then(file_count).is_some()
}

fn file_summary(line: &str) -> bool {
    let Some((errors, place)) = line.trim_start().split_once("  ") else {
        return false;
    };
    let Some((file, number)) = place.rsplit_once(':') else {
        return false;
    };
    !file.is_empty()
        && count(errors).is_some_and(|n| n > 0)
        && number.parse::<usize>().is_ok_and(|n| n > 0)
}

/// Bun writes one of these above the summary when an error names something of Bun. Beside each stands the repair.
const NO_BUN_TYPES: [(&str, &str); 2] = [
    (
        "note: Bun's type definitions (console, fetch, Bun, bun:test) are not installed. Run: bun add -d @types/bun",
        "Run `bun add -d @types/bun` in this package, and name bun in the types of its settings file.",
    ),
    (
        "note: Bun's type definitions (console, fetch, Bun, bun:test) are installed, but tsconfig.json does not include them. Add to compilerOptions: \"types\": [\"bun\"]",
        "Add bun to the types in compilerOptions of the settings file of this package.",
    ),
];

fn parse_check(text: &str) -> Result<Parsed, String> {
    let mut parsed = Parsed {
        count: 0,
        locations: Vec::new(),
    };
    let mut seen = BTreeSet::new();
    let mut errors = 0;
    let mut complete = false;
    let mut has_breakdown = false;
    let said = crate::old_types::of_tool(text).lines();
    for line in said.filter(|line| !line.trim().is_empty()) {
        if let Some((true, location)) = tsc_diagnostic(line)? {
            errors += 1;
            complete = false;
            if seen.insert(line) {
                parsed.count += 1;
                parsed.locations.extend(location);
            }
        } else if line.starts_with(char::is_whitespace)
            && (errors > 0 || (has_breakdown && file_summary(line)))
        {
            continue;
        } else if check_summary(line, errors) {
            has_breakdown = errors > 1;
            errors = 0;
            complete = true;
        } else if errors > 0
            && let Some((_, step)) = NO_BUN_TYPES.iter().find(|(note, _)| *note == line)
        {
            for place in &mut parsed.locations {
                let of_bun = |said: &String| said.starts_with("Cannot find module 'bun");
                if let Some(said) = place.message.as_mut().filter(|said| of_bun(said)) {
                    said.push(' ');
                    said.push_str(step);
                }
            }
        } else {
            return Err(format!("unknown line in the report: {line}"));
        }
    }
    if !complete {
        return Err("the type check has no complete summary".into());
    }
    Ok(parsed)
}

/// The error that begins at this line of a report of the type check, with the lines that explain it.
fn whole_error(lines: &[&str], start: usize) -> String {
    let all = lines.get(start..).unwrap_or_default();
    let more = all
        .iter()
        .skip(1)
        .take_while(|line| line.starts_with(char::is_whitespace));
    let all: Vec<&str> = all.iter().take(1).chain(more).copied().collect();
    all.join("\n")
}

/// The errors of the type check that name a line, each as it stands in the report. The words of
/// the place are all that is behind the number of its line: the column, the error and its reasons.
pub(crate) fn type_errors(text: &str) -> Vec<(String, Location)> {
    let lines: Vec<&str> = text.lines().collect();
    let one = |(index, line): (usize, &&str)| {
        let Ok(Some((true, Some(mut at)))) = tsc_diagnostic(line) else {
            return None;
        };
        let whole = whole_error(&lines, index);
        let place = format!("{}({},", at.file, at.line?);
        at.message = Some(whole.strip_prefix(&place)?.to_owned());
        Some((whole, at))
    };
    lines.iter().enumerate().filter_map(one).collect()
}

/// The report of one run of the type check without these errors, with a summary that fits the rest.
pub(crate) fn without_type_errors(text: &str, gone: &BTreeSet<&str>) -> String {
    let (mut errors, mut left) = (0, 0);
    let (mut is_gone, mut is_over) = (false, false);
    let mut kept = String::new();
    let lines: Vec<&str> = text.lines().collect();
    for (index, line) in lines.iter().copied().enumerate() {
        if let Ok(Some((is_error, _))) = tsc_diagnostic(line) {
            is_gone = is_error && gone.contains(whole_error(&lines, index).as_str());
            errors += usize::from(is_error);
            left += usize::from(is_error && !is_gone);
        } else if check_summary(line, errors) {
            is_over = true;
            let checked = line.split_once(", checked ").map(|(_, checked)| checked);
            let own = checked.map(|checked| match left {
                0 => format!("✓ No type errors in {checked}\n"),
                1 => format!("Found 1 error, checked {checked}\n"),
                _ => format!("Found {left} errors, checked {checked}\n"),
            });
            kept.push_str(&own.unwrap_or_else(|| format!("{line}\n")));
            continue;
        } else if !line.starts_with(char::is_whitespace) {
            // A note of the compiler about its errors.
            is_gone = left == 0;
        }
        if !is_gone && !is_over {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    kept
}

#[derive(Default)]
struct Suite {
    name: String,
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
    /// The names of the suites around it, below the one of the file.
    groups: Vec<String>,
    suite: String,
    name: String,
    file: Option<String>,
    line: Option<u32>,
    failed: bool,
    errored: bool,
    skipped: bool,
    kind: Option<String>,
    said: Option<String>,
    time: Option<String>,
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
    /// The file and the time of each suite that names a file.
    timed: Vec<(String, Option<String>)>,
    root_seen: bool,
}

impl JunitState {
    fn open(&mut self, start: &BytesStart<'_>) -> Result<(), String> {
        let name = start.local_name().as_ref().to_owned();
        if self.open.is_empty() {
            if name != "testsuites" && name != "testsuite" {
                return Err(format!("the root element is {name}, not a JUnit report"));
            }
            if self.root_seen {
                return Err("more than one JUnit root".into());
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
                if let Some(file) = attrs.get("file") {
                    self.timed.push((file.clone(), attrs.get("time").cloned()));
                }
                self.suites.push(Suite {
                    name: attrs.get("name").cloned().unwrap_or_default(),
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
                let suite = self.suites.iter().find(|suite| !suite.root);
                let suite = suite.map(|suite| suite.name.clone()).unwrap_or_default();
                let around = self.suites.iter().filter(|suite| !suite.root).skip(1);
                self.case = Some(Case {
                    suite,
                    groups: around.map(|suite| suite.name.clone()).collect(),
                    name: attrs
                        .get("name")
                        .filter(|name| !name.trim().is_empty())
                        .ok_or("a case has no name")?
                        .clone(),
                    file: attrs.get("file").cloned(),
                    line: attrs
                        .get("line")
                        .map(|text| text.parse().map_err(|_| "invalid test line"))
                        .transpose()?,
                    time: attrs.get("time").cloned(),
                    ..Case::default()
                });
            }
            "failure" | "error" | "skipped" => {
                let case = self
                    .case
                    .as_mut()
                    .ok_or("a result is outside a test case")?;
                if case.name == "(unhandled error)"
                    && case.line.is_none()
                    && attributes(start)?
                        .get("type")
                        .is_some_and(|kind| kind == "BuildMessage")
                {
                    return Err(format!(
                        "could not load {}",
                        case.file.as_deref().unwrap_or("test file")
                    ));
                }
                match name.as_str() {
                    "failure" => {
                        case.failed = true;
                        let mut attrs = attributes(start)?;
                        case.kind = attrs.remove("type");
                        case.said = attrs.remove("message");
                    }
                    "error" => {
                        case.errored = true;
                        case.said = attributes(start)?.remove("message");
                    }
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

/// What one case of a JUnit report says. `Failed` holds the type of the failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaseEnd {
    Passed,
    Failed(Option<String>),
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ended {
    pub(crate) file: Option<String>,
    pub(crate) groups: Vec<String>,
    /// The outermost suite, which Deno names by its file.
    pub(crate) suite: String,
    pub(crate) said: Option<String>,
    pub(crate) name: String,
    /// The line of the title of the test call.
    pub(crate) line: Option<u32>,
    pub(crate) end: CaseEnd,
}

/// Each case of the report with its name, in the order of the report.
pub fn junit_cases(text: &str) -> Result<Vec<(String, CaseEnd)>, String> {
    let named = |case: Ended| (case.name, case.end);
    Ok(junit_ended(text)?.into_iter().map(named).collect())
}

pub(crate) fn junit_ended(text: &str) -> Result<Vec<Ended>, String> {
    let end = |case: &Case| match case {
        Case { errored: true, .. } => CaseEnd::Failed(None),
        Case { failed: true, .. } => CaseEnd::Failed(case.kind.clone()),
        Case { skipped: true, .. } => CaseEnd::Skipped,
        _ => CaseEnd::Passed,
    };
    let ended = |case: Case| Ended {
        end: end(&case),
        file: case.file,
        groups: case.groups,
        suite: case.suite,
        said: case.said,
        name: case.name,
        line: case.line,
    };
    Ok(read_junit(text)?.into_iter().map(ended).collect())
}

/// The times of a report as it writes them, each with its file.
pub(crate) struct JunitTimes {
    pub(crate) cases: Vec<(String, Option<String>)>,
    pub(crate) suites: Vec<(String, Option<String>)>,
}

pub(crate) fn junit_times(text: &str) -> Result<JunitTimes, String> {
    let state = junit_state(text)?;
    let cases = state
        .cases
        .into_iter()
        .map(|case| {
            let name = case.name;
            let file = case
                .file
                .ok_or_else(|| format!("the JUnit report names no file for the case {name}"))?;
            Ok((file, case.time))
        })
        .collect::<Result<_, String>>()?;
    Ok(JunitTimes {
        cases,
        suites: state.timed,
    })
}

fn read_junit(text: &str) -> Result<Vec<Case>, String> {
    Ok(junit_state(text)?.cases)
}

fn junit_state(text: &str) -> Result<JunitState, String> {
    let mut reader = Reader::from_str(text);
    let mut state = JunitState {
        open: Vec::new(),
        suites: Vec::new(),
        case: None,
        cases: Vec::new(),
        timed: Vec::new(),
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
    Ok(state)
}

/// The advice of Bun switches the rule off, and a snapshot that nobody read proves nothing.
fn said(case: &Case, file: &str) -> Option<String> {
    let said = case.said.as_ref().or(case.kind.as_ref())?;
    // "Snapshot creation" of a file, "Inline snapshot creation" of a text in the test.
    if !said.contains("napshot creation is disabled") {
        return Some(said.clone());
    }
    Some(format!(
        "this snapshot is not in the project yet, and verify writes none. Write it with `bun test {file}`, read it, and keep it with the test"
    ))
}

fn parse_junit(cases: &[Case], folder: &str, needed: &BTreeSet<String>) -> Result<Parsed, String> {
    let mut missing = needed.clone();
    let mut parsed = Parsed {
        count: 0,
        locations: Vec::new(),
    };
    for case in cases {
        if !case.skipped
            && let Some(path) = case
                .file
                .as_ref()
                .and_then(|f| crate::covered::project_path(folder, f))
        {
            missing.remove(&path);
        }
        if case.skipped || case.failed || case.errored {
            parsed.count += 1;
            if let Some(file) = &case.file {
                parsed.locations.push(Location {
                    file: crate::covered::in_folder(folder, file),
                    line: case.line,
                    rule: Some(if case.skipped {
                        format!("skipped test: {}", case.name)
                    } else {
                        format!("failed test: {}", case.name)
                    }),
                    message: said(case, file),
                });
            }
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "no test ran in these files: {}",
            missing.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    Ok(parsed)
}

pub(crate) fn analyzer_passes(text: &str) -> bool {
    parse_analyzer(text).is_ok_and(|p| p.count == 0)
}

fn parse_analyzer(text: &str) -> Result<Parsed, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if value["version"] != 1 {
        return Err("unknown analyzer report version".into());
    }
    let diagnostics = value["diagnostics"]
        .as_array()
        .ok_or("missing diagnostics")?;
    let mut locations = Vec::new();
    for item in diagnostics {
        let place = &item["location"];
        let line = place["range"]["start"]["line"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 0)
            .ok_or("invalid diagnostic line")?;
        let file = place["file"].as_str().ok_or("missing diagnostic file")?;
        let rule = item["code"].as_str().ok_or("missing diagnostic code")?;
        locations.push(Location {
            file: file.to_owned(),
            line: Some(line),
            rule: Some(rule.to_owned()),
            message: joined(
                item["problemMessage"].as_str(),
                item["correctionMessage"].as_str(),
            ),
        });
    }
    Ok(Parsed {
        count: locations.len(),
        locations,
    })
}
