mod program_file;
mod scratch;

use flate2::Compression;
use flate2::write::GzEncoder;
use hard_eng::git::{Added, AddedLine};
use hard_eng::report::{Location, Outcome};
use hard_eng::rule_cache;
use hard_eng::secrets::{File, TIME_LIMIT, compile_rules, rules_folder, scan};
use hard_eng::tools::sha256_hex;
use program_file::program_file;
use scratch::scratch;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::{Cursor, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const FOUND: &str = include_str!("fixtures/supply-chain/secrets-found.sarif");
const PARTS: &str = include_str!("fixtures/supply-chain/secrets-parts.sarif");
const ADDRESSES: &str = include_str!("fixtures/supply-chain/secrets-addresses.sarif");
const PASSWORD: &str = include_str!("fixtures/supply-chain/secrets-password.sarif");
const STRIPE: &str = include_str!("fixtures/supply-chain/secrets-stripe.sarif");
const KEYS: &str = include_str!("fixtures/supply-chain/secrets-keys.sarif");
/// The rules that the scanner had for these two reports.
const PASSWORD_RULES: &str = "5e58f3aa5911331b1ad6291937f41fda4c845109d96b4d550abd8295f7baed11";
// Read with a YAML parser from the rule files of that release of the scanner.
const DISTANCES: &str = include_str!("fixtures/supply-chain/kingfisher-2.23.0-distances.txt");
const STAND_IN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/supply-chain/stand-in-tool"
);
const APP_COPY: u64 = 125;
const KEY_COPY: u64 = 121;
const PAT: &str = "betterleaks.github-pat";
const KEY: &str = "betterleaks.private-key";
const GENERIC: &str = "betterleaks.generic-api-key";

fn read(report: &str, exit: Option<i32>, files: &[File]) -> Outcome {
    hard_eng::secrets::read(report, exit, files, Path::new("no-copies"))
}

fn planted() -> String {
    ["gh", "p_", "x7Kq2mVb9TzR4wLc8NpJ3fHs6DgY1aQe5XuM"].concat()
}

fn changed(path: &str, size: u64, lines: &[u32]) -> File {
    File {
        path: path.to_owned(),
        size,
        named: true,
        added: Some(lines.iter().copied().collect()),
        commit: None,
        is_name: false,
        sent: "".into(),
    }
}

fn files(app: &[u32], key: &[u32]) -> Vec<File> {
    vec![
        changed("src/app.ts", APP_COPY, app),
        changed("src/key.pem", KEY_COPY, key),
    ]
}

fn at(file: &str, line: Option<u32>, rule: &str) -> Location {
    Location {
        file: file.to_owned(),
        line,
        rule: Some(rule.to_owned()),
        message: Some("looks like a secret. Remove it, read it from the environment, and replace the key if it left this machine".to_owned()),
    }
}

fn found(locations: Vec<Location>) -> Outcome {
    Outcome::Findings {
        count: locations.len(),
        locations,
    }
}

fn report(change: impl FnOnce(&mut Value)) -> Result<String, Box<dyn Error>> {
    let mut report: Value = serde_json::from_str(FOUND)?;
    change(&mut report);
    Ok(report.to_string())
}

fn audit(report: &mut Value) -> &mut Value {
    &mut report["runs"][0]["properties"]["repository_audit"]
}

fn folder<'a>(report: &'a mut Value, name: &str) -> &'a mut Value {
    let place = ["m", "n", "p", "q"].iter().position(|one| *one == name);
    &mut audit(report)["repositories"][place.unwrap_or(9)]
}

fn uri(result: &Value) -> String {
    result["locations"][0]["physicalLocation"]["artifactLocation"]["uri"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

/// Sets the count of findings of each folder to the number of its results.
fn count(report: &mut Value) {
    let uris: Vec<String> = report["runs"][0]["results"]
        .as_array()
        .map(|results| results.iter().map(uri).collect())
        .unwrap_or_default();
    for name in ["m", "n", "p", "q"] {
        let start = format!("./{name}/");
        let count = uris.iter().filter(|uri| uri.starts_with(&start)).count();
        folder(report, name)["stats"]["findings"] = json!(count);
    }
}

fn keep(report: &mut Value, wanted: impl Fn(&str) -> bool) {
    if let Some(results) = report["runs"][0]["results"].as_array_mut() {
        results.retain(|result| wanted(&uri(result)));
    }
    count(report);
}

fn clean() -> Result<String, Box<dyn Error>> {
    report(|report| keep(report, |_| false))
}

#[test]
fn a_secret_on_a_changed_line_is_named_by_file_line_and_rule() {
    assert_eq!(
        read(FOUND, Some(200), &files(&[3], &[])),
        found(vec![at("src/app.ts", Some(3), PAT)])
    );
}

#[test]
fn secrets_on_unchanged_lines_are_not_findings_of_this_change() {
    assert_eq!(read(FOUND, Some(200), &files(&[2], &[1])), Outcome::Pass);
}

#[test]
fn a_secret_of_several_lines_counts_when_one_of_them_changed() {
    assert_eq!(
        read(FOUND, Some(200), &files(&[], &[3, 4])),
        found(vec![at("src/key.pem", Some(3), KEY)])
    );
}

#[test]
fn a_file_with_no_line_information_keeps_every_finding() {
    let mut whole = files(&[2], &[]);
    for file in &mut whole {
        file.added = None;
    }
    assert_eq!(
        read(FOUND, Some(200), &whole),
        found(vec![
            at("src/app.ts", None, PAT),
            at("src/key.pem", None, KEY),
        ])
    );
}

#[test]
fn a_finding_of_only_one_of_the_two_copies_counts() -> Result<(), Box<dyn Error>> {
    for copy in [["./n/", "./m/"], ["./p/", "./q/"]] {
        let one = report(|report| {
            keep(report, |uri| copy.iter().any(|copy| uri.starts_with(copy)));
        })?;
        assert_eq!(
            read(&one, Some(200), &files(&[3], &[4])),
            found(vec![
                at("src/app.ts", Some(3), PAT),
                at("src/key.pem", Some(4), KEY),
            ]),
            "{copy:?}"
        );
    }
    Ok(())
}

#[test]
fn a_finding_with_no_line_counts_for_the_file() -> Result<(), Box<dyn Error>> {
    let unknown = report(|report| {
        keep(report, |uri| uri == "./n/1");
        let region = &mut report["runs"][0]["results"][0]["locations"][0]["physicalLocation"];
        region["region"] = json!({ "startLine": 0, "endLine": 0 });
    })?;
    assert_eq!(
        read(&unknown, Some(200), &files(&[1], &[1])),
        found(vec![at("src/key.pem", None, KEY)])
    );
    Ok(())
}

#[test]
fn a_report_with_no_finding_and_every_byte_read_passes() -> Result<(), Box<dyn Error>> {
    assert_eq!(read(&clean()?, Some(0), &files(&[1], &[1])), Outcome::Pass);
    Ok(())
}

#[test]
fn a_part_that_the_scanner_counts_and_does_not_report_is_no_fault() -> Result<(), Box<dyn Error>> {
    let counted = |text: &str| -> Result<String, Box<dyn Error>> {
        let mut report: Value = serde_json::from_str(text)?;
        folder(&mut report, "n")["stats"]["findings"] = json!(7);
        Ok(report.to_string())
    };
    assert_eq!(
        read(&counted(FOUND)?, Some(200), &files(&[3], &[])),
        found(vec![at("src/app.ts", Some(3), PAT)])
    );
    assert_eq!(
        read(&counted(&clean()?)?, Some(0), &files(&[1], &[1])),
        Outcome::Pass
    );
    Ok(())
}

#[test]
fn a_second_secret_that_the_change_completes_on_an_old_line_counts() -> Result<(), Box<dyn Error>> {
    let one = |copies: &'static [(&str, u32)]| {
        report(|report| {
            keep(report, |uri| uri == "./n/0");
            let first = report["runs"][0]["results"][0].clone();
            let results = copies.iter().map(|(uri, column)| {
                let mut result = first.clone();
                let place = &mut result["locations"][0]["physicalLocation"];
                place["artifactLocation"]["uri"] = json!(uri);
                place["region"]["startLine"] = json!(4);
                place["region"]["endLine"] = json!(4);
                place["region"]["startColumn"] = json!(column);
                result
            });
            report["runs"][0]["results"] = results.collect();
            count(report);
        })
        .map(|text| read(&text, Some(200), &files(&[1], &[])))
    };
    assert_eq!(one(&[("./n/0", 9), ("./m/0", 9)])?, Outcome::Pass);
    assert_eq!(
        one(&[("./n/0", 9), ("./n/0", 60), ("./m/0", 9)])?,
        found(vec![at("src/app.ts", Some(3), PAT)])
    );
    Ok(())
}

const AWS: &str = "betterleaks.aws-access-token";
const PROJECT_KEY: &str = "betterleaks.supabase-project-api-key";

#[test]
fn a_secret_of_two_parts_counts_when_the_change_brings_one_of_them() {
    let files = [
        changed("src/aws.ts", 91, &[2]),
        changed("src/base.ts", 125, &[3]),
        changed("src/late.ts", 143, &[12]),
    ];
    assert_eq!(
        read(PARTS, Some(200), &files),
        found(vec![
            at("src/aws.ts", Some(1), AWS),
            at("src/late.ts", Some(1), PROJECT_KEY),
        ])
    );
}

#[test]
fn an_edit_near_the_first_part_of_a_secret_counts() -> Result<(), Box<dyn Error>> {
    let one = |rule: &str, line: u32| {
        report(|report| {
            keep(report, |uri| ["./n/0", "./m/0"].contains(&uri));
            for result in report["runs"][0]["results"]
                .as_array_mut()
                .into_iter()
                .flatten()
            {
                result["ruleId"] = json!(rule);
                let region = &mut result["locations"][0]["physicalLocation"]["region"];
                region["startLine"] = json!(41);
                region["endLine"] = json!(41);
            }
        })
        .map(|text| read(&text, Some(200), &files(&[line], &[])))
    };
    assert!(DISTANCES.lines().count() > 1);
    for rule in DISTANCES.lines() {
        let (rule, distance) = rule.split_once(' ').ok_or("no distance")?;
        let distance: u32 = distance.parse()?;
        for near in [40 - distance, 41, 40 + distance] {
            let counts = found(vec![at("src/app.ts", Some(40), rule)]);
            assert_eq!(one(rule, near)?, counts, "{rule} line {near}");
        }
        for far in [39 - distance, 41 + distance] {
            assert_eq!(one(rule, far)?, Outcome::Pass, "{rule} line {far}");
        }
    }
    assert_eq!(one(PAT, 41)?, Outcome::Pass, "a rule with no parts");
    Ok(())
}

#[test]
fn a_secret_of_the_base_counts_in_a_commit_only_for_a_rule_with_two_parts()
-> Result<(), Box<dyn Error>> {
    let copies = scratch("secrets-sent")?;
    fs::create_dir(copies.join("n"))?;
    let copy = format!("\nconst key = '{}';\n", planted());
    fs::write(copies.join("n/0"), &copy)?;
    let size = u64::try_from(copy.len())?;
    let judged = |rule: &str, sent: String| -> Result<bool, Box<dyn Error>> {
        let mut report: Value = serde_json::from_str(&answer(&[("./n/0", 2)], &[size], 0))?;
        let result = &mut report["runs"][0]["results"][0];
        result["ruleId"] = json!(rule);
        let region = &mut result["locations"][0]["physicalLocation"]["region"];
        region["startColumn"] = json!(14);
        region["endColumn"] = json!(14 + planted().len());
        let file = File {
            named: false,
            commit: Some("a".repeat(40)),
            sent: sent.into(),
            ..changed("src/app.ts", size, &[1])
        };
        let found = hard_eng::secrets::read(&report.to_string(), Some(200), &[file], &copies);
        Ok(found != Outcome::Pass)
    };
    assert!(!judged(PAT, format!("old = \"{}\"", planted()))?);
    assert!(judged(PAT, format!("old = \"{}0\"", planted()))?);
    assert!(judged(PAT, "old = 1".into())?);
    assert!(judged(AWS, format!("old = \"{}\"", planted()))?);
    Ok(())
}

#[test]
fn the_scanner_also_gets_each_file_without_its_changed_lines() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-before")?;
    project.write("src/app.ts", b"one\ntwo\nthree")?;
    project.write("src/new.ts", b"new\n")?;
    let change = added(
        &[("src/app.ts", 1), ("src/app.ts", 3), ("src/new.ts", 1)],
        &[],
    );
    let sizes = [copy_size(b"one\ntwo\nthree"), copy_size(b"new\n")];
    project.answer("report.json", &answer(&[], &sizes, 2))?;
    assert_eq!(project.scan(&change), Outcome::Pass);
    assert_eq!(project.given("m/0")?, b"\n\ntwo\n\n");
    assert_eq!(project.given("q/src/app.ts")?, b"\ntwo\n");
    assert!(project.given("m/1").is_err(), "a new file has no old line");
    assert!(project.given("q/src/new.ts").is_err());
    Ok(())
}

fn not_proved(text: &str, exit: Option<i32>, files: &[File], needle: &str) {
    let outcome = read(text, exit, files);
    assert!(
        matches!(&outcome, Outcome::Invalid(why) if why.contains(needle)),
        "{outcome:?} does not say {needle}"
    );
}

#[test]
fn a_report_that_does_not_prove_the_scan_is_no_pass() -> Result<(), Box<dyn Error>> {
    let all = files(&[2], &[]);
    let clean = clean()?;
    not_proved(&clean, Some(1), &all, "exit code 1");
    not_proved(&clean, Some(205), &all, "exit code 205");
    not_proved(&clean, None, &all, "no exit code");
    not_proved(&clean, Some(200), &all, "disagree");
    not_proved(FOUND, Some(0), &all, "disagree");
    not_proved("", Some(0), &all, "expected SARIF");
    not_proved(&clean.replace('}', ""), Some(0), &all, "expected SARIF");
    type Change = fn(&mut Value);
    let changes: [(Change, &str); 14] = [
        (|report| report["version"] = json!("2.0.0"), "version"),
        (|report| report["runs"] = json!([]), "one run"),
        (
            |report| {
                report["runs"][0]["tool"]["driver"]["semanticVersion"] = json!("2.24.0");
            },
            "not version 2.25.0",
        ),
        (
            |report| audit(report)["schema"] = json!("kingfisher.repository-audit.v2"),
            "audit",
        ),
        (
            |report| audit(report)["summary"]["scan_partial"] = json!(1),
            "did not complete",
        ),
        (
            |report| audit(report)["summary"]["scan_failed"] = json!(1),
            "did not complete",
        ),
        (
            |report| audit(report)["summary"]["pending"] = json!(1),
            "did not complete",
        ),
        (
            |report| audit(report)["summary"]["scan_succeeded"] = json!(3),
            "did not complete",
        ),
        (
            |report| {
                audit(report)["summary"]["discovered"] = json!(5);
                audit(report)["summary"]["scan_succeeded"] = json!(5);
            },
            "did not complete",
        ),
        (
            |report| folder(report, "p")["scan"]["status"] = json!("failed"),
            "did not complete",
        ),
        (
            |report| {
                folder(report, "n")["stats"]["findings"] = json!(2);
                folder(report, "p")["stats"]["findings"] = json!(9);
            },
            "count",
        ),
        (
            |report| folder(report, "n")["stats"]["blobs_scanned"] = json!(1),
            "246 of 246 bytes in 1 of 2 files",
        ),
        (
            |report| folder(report, "n")["stats"]["bytes_scanned"] = json!(125),
            "125 of 246 bytes in 2 of 2 files",
        ),
        (
            |report| folder(report, "n")["repository"] = json!("/tmp/scan/x"),
            "did not read its copies",
        ),
    ];
    for (change, needle) in changes {
        not_proved(&report(change)?, Some(200), &all, needle);
    }
    for unknown in ["./n/2", "./p/src/other.ts", "./x"] {
        let other = report(|report| {
            report["runs"][0]["results"][0]["locations"][0]["physicalLocation"]["artifactLocation"]
                ["uri"] = json!(unknown);
            count(report);
        })?;
        not_proved(&other, Some(200), &all, "not given");
    }
    Ok(())
}

#[test]
fn the_secret_is_in_no_outcome() -> Result<(), Box<dyn Error>> {
    let secret = planted();
    let leaky = report(|report| {
        for result in report["runs"][0]["results"]
            .as_array_mut()
            .into_iter()
            .flatten()
        {
            result["locations"][0]["physicalLocation"]["region"]["snippet"]["text"] = json!(secret);
            result["message"]["text"] = json!(secret);
            result["properties"]["validate_command"] = json!(secret);
        }
    })?;
    let outcome = read(&leaky, Some(200), &files(&[1, 3], &[2]));
    assert!(matches!(outcome, Outcome::Findings { count: 3, .. }));
    assert!(!format!("{outcome:?}").contains(&secret));

    let wrong_type = report(|report| {
        folder(report, "n")["stats"]["bytes_scanned"] = json!(secret);
    })?;
    let outcome = read(&wrong_type, Some(200), &files(&[3], &[]));
    assert!(matches!(outcome, Outcome::Invalid(_)));
    assert!(!format!("{outcome:?}").contains(&secret));
    Ok(())
}

struct Project {
    root: PathBuf,
}

/// A report that the stand-in gives back for the copies that it was handed. `named` is the number
/// of copies that keep their path.
fn answer(findings: &[(&str, u32)], copies: &[u64], named: usize) -> String {
    let results: Vec<Value> = findings
        .iter()
        .map(|(uri, line)| {
            json!({ "ruleId": PAT, "locations": [{ "physicalLocation": {
                "artifactLocation": { "uri": uri },
                "region": { "startLine": line, "endLine": line },
            } }] })
        })
        .collect();
    let repository = |name: &str, blobs: usize, bytes: u64, findings: usize| {
        json!({
            "repository": format!("/somewhere/{name}"),
            "scan": { "status": "completed" },
            "stats": { "findings": findings, "blobs_scanned": blobs, "bytes_scanned": bytes },
        })
    };
    let mut repositories = vec![repository(
        "n",
        copies.len(),
        copies.iter().sum(),
        findings.len(),
    )];
    if named > 0 {
        repositories.push(repository("p", named, 0, 0));
    }
    json!({ "version": "2.1.0", "runs": [{
        "tool": { "driver": { "semanticVersion": "2.25.0" } },
        "results": results,
        "properties": { "repository_audit": {
            "schema": "kingfisher.repository-audit.v1",
            "summary": { "discovered": repositories.len(), "scan_succeeded": repositories.len(), "scan_partial": 0,
                "scan_failed": 0, "pending": 0 },
            "repositories": repositories,
        } },
    }] })
    .to_string()
}

// The copy is a line end, the content and, for an odd length, one more line end.
fn copy_size(content: &[u8]) -> u64 {
    let size = content.len() as u64 + 1;
    size + u64::from(size.is_multiple_of(2))
}

impl Project {
    fn new(name: &str) -> Result<Project, Box<dyn Error>> {
        let root = scratch(name)?;
        fs::create_dir_all(root.join("src"))?;
        fs::create_dir_all(root.join(".fake"))?;
        std::os::unix::fs::symlink(STAND_IN, root.join(".fake/scanner"))?;
        Ok(Project { root })
    }

    fn write(&self, path: &str, content: &[u8]) -> Result<(), Box<dyn Error>> {
        Ok(fs::write(self.root.join(path), content)?)
    }

    fn answer(&self, name: &str, text: &str) -> Result<(), Box<dyn Error>> {
        self.write(&format!(".fake/{name}"), text.as_bytes())
    }

    fn given(&self, path: &str) -> Result<Vec<u8>, Box<dyn Error>> {
        Ok(fs::read(self.root.join(".fake").join(path))?)
    }

    fn args(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let args = String::from_utf8(self.given("args")?)?;
        Ok(args.lines().map(str::to_owned).collect())
    }

    fn scans(&self) -> Result<usize, Box<dyn Error>> {
        Ok(self.args()?.iter().filter(|arg| *arg == "scan").count())
    }

    fn scan(&self, added: &Added) -> Outcome {
        self.scan_within(added, TIME_LIMIT)
    }

    fn scan_within(&self, added: &Added, limit: Duration) -> Outcome {
        scan(
            &self.root.join(".fake/scanner"),
            &self.root,
            (added, None),
            limit,
        )
    }
}

fn added(lines: &[(&str, u32)], unknown: &[&str]) -> Added {
    Added {
        lines: lines
            .iter()
            .map(|(path, line)| AddedLine {
                path: (*path).to_owned(),
                line: *line,
                text: String::new(),
            })
            .collect(),
        unknown: unknown.iter().map(|path| (*path).to_owned()).collect(),
    }
}

fn says(outcome: &Outcome, needle: &str) {
    assert!(
        matches!(outcome, Outcome::Invalid(why) if why.contains(needle)),
        "{outcome:?} does not say {needle}"
    );
}

#[test]
fn the_scanner_gets_copies_that_it_reads_as_they_are_and_only_the_programs_flags()
-> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-start")?;
    let source = b"one\ntwo\n";
    project.write("src/app.ts", source)?;
    project.write("bun.lock", b"{}\n")?;
    project.write("kingfisher.yaml", b"filters:\n  exclude: ['**']\n")?;
    let change = added(&[("src/app.ts", 2), ("bun.lock", 1)], &[]);
    let sizes = [copy_size(b"{}\n"), copy_size(source)];
    project.answer("report.json", &answer(&[], &sizes, 2))?;
    assert_eq!(project.scan(&change), Outcome::Pass);
    assert_eq!(project.given("n/0")?, b"\n{}\n\n");
    assert_eq!(project.given("n/1")?, b"\none\ntwo\n");
    assert_eq!(project.given("p/src/app.ts")?, source);
    assert_eq!(project.given("p/bun.lock")?, b"{}\n");
    let flags = [
        "scan",
        "--no-validate",
        "--no-update-check",
        "--git-history=none",
        "--no-ignore",
        "--no-safe-list",
        "--no-limits",
        "--no-dedup",
        "--no-extract-archives",
        "--confidence=low",
        "--redact",
        "--format=sarif",
    ];
    let copies = ["./n", "./p", "./m", "./q"];
    let list = ["rules", "list", "--format=json", "--no-update-check"];
    let first = [
        "--output=first.sarif",
        "--load-builtins=false",
        "--rules-path=first.yml",
        "--rules-path=rules.yml",
    ];
    let started = [&list[..], &flags, &first, &copies].concat();
    assert_eq!(project.args()?, started);

    let full = ["--output=report.sarif", "--rules-path=rules.yml"];
    let started = [&started, &started[..], &flags, &full, &copies].concat();
    project.answer("report.json", &answer(&[("./n/1", 3)], &sizes, 2))?;
    project.answer("report.exit", "200")?;
    assert_eq!(
        project.scan(&change),
        found(vec![at("src/app.ts", Some(2), PAT)])
    );
    assert_eq!(project.args()?, started);
    Ok(())
}

#[test]
fn the_rules_with_their_filters_decide_about_a_candidate_of_the_first_scan()
-> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-candidate")?;
    project.write("src/app.ts", b"one\n")?;
    let change = added(&[("src/app.ts", 1)], &[]);
    let sizes = [copy_size(b"one\n")];
    project.answer("first.json", &answer(&[("./n/0", 2)], &sizes, 1))?;
    project.answer("first.exit", "200")?;
    project.answer("report.json", &answer(&[], &sizes, 1))?;
    assert_eq!(project.scan(&change), Outcome::Pass);
    assert_eq!(project.scans()?, 2);

    fs::remove_file(project.root.join(".fake/report.json"))?;
    says(&project.scan(&change), "expected SARIF");
    Ok(())
}

#[test]
fn a_first_scan_that_does_not_prove_what_it_read_is_no_pass() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-first-short")?;
    project.write("src/app.ts", b"one\n")?;
    let change = added(&[("src/app.ts", 1)], &[]);
    project.answer("report.json", &answer(&[], &[copy_size(b"one\n")], 1))?;
    project.answer("first.json", &answer(&[], &[2], 1))?;
    says(&project.scan(&change), "read 2 of 5 bytes");
    project.answer("first.json", "{}")?;
    says(&project.scan(&change), "expected SARIF");
    project.answer("first.exit", "1")?;
    says(&project.scan(&change), "exit code 1");
    Ok(())
}

#[test]
fn an_old_line_that_can_hold_a_generic_key_starts_the_second_scan_only_near_a_change()
-> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-generic")?;
    let source = "line\n".repeat(100);
    project.write("src/app.ts", source.as_bytes())?;
    let sizes = [copy_size(source.as_bytes())];
    project.answer("report.json", &answer(&[], &sizes, 1))?;
    project.answer("first.exit", "200")?;
    let mut before = 0;
    // The number of a line in a copy is one higher than in the file.
    for (rule, changed, places, is_second) in [
        (GENERIC, 10, &[("./n/0", 51), ("./m/0", 51)][..], false),
        (GENERIC, 50, &[("./n/0", 51), ("./m/0", 51)], true),
        (GENERIC, 20, &[("./n/0", 51), ("./m/0", 51)], true),
        (GENERIC, 19, &[("./n/0", 51), ("./m/0", 51)], false),
        (GENERIC, 80, &[("./n/0", 51), ("./m/0", 51)], true),
        (GENERIC, 10, &[("./n/0", 51)], true),
        (PAT, 10, &[("./n/0", 51), ("./m/0", 51)], true),
    ] {
        let first = answer(places, &sizes, 1).replace(PAT, rule);
        project.answer("first.json", &first)?;
        let change = added(&[("src/app.ts", changed)], &[]);
        assert_eq!(project.scan(&change), Outcome::Pass);
        let now = project.scans()?;
        assert_eq!(now - before, 1 + usize::from(is_second), "{rule} {changed}");
        before = now;
    }
    Ok(())
}

#[test]
fn the_first_scan_has_the_pattern_of_each_rule_and_no_filter() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-first-rules")?;
    project.write("src/app.ts", b"one\n")?;
    let change = added(&[("src/app.ts", 1)], &[]);
    project.answer("report.json", &answer(&[], &[copy_size(b"one\n")], 1))?;
    let list = json!([
        { "name": "One", "id": "a.one", "pattern": "(o+)", "confidence": "high", "examples": [], "visible": true },
        { "name": "Two", "id": "a.two", "pattern": "(?i)two", "confidence": "low", "examples": [], "visible": false },
        { "name": "Key", "id": GENERIC, "pattern": "key", "confidence": "low", "examples": [], "visible": true },
    ]);
    project.answer("rules.json", &list.to_string())?;
    assert_eq!(project.scan(&change), Outcome::Pass);
    let rules: Value = serde_json::from_slice(&project.given("first.yml")?)?;
    assert_eq!(
        rules,
        json!({ "rules": [
            { "name": "a.one", "id": "a.one", "pattern": "(o+)", "confidence": "high", "visible": true, "min_entropy": -1.0 },
            { "name": "a.two", "id": "a.two", "pattern": "(?i)two", "confidence": "low", "visible": false, "min_entropy": -1.0 },
            { "name": GENERIC, "id": GENERIC, "pattern": "key", "confidence": "low", "visible": true, "min_entropy": 3.49 },
        ] })
    );

    for list in [
        "[]",
        "{",
        r#"[{"id":"a","pattern":"b","confidence":"low","visible":true}]"#,
    ] {
        project.answer("rules.json", list)?;
        says(&project.scan(&change), "list of its rules");
    }
    project.answer("rules.json", &list.to_string())?;
    project.answer("rules.exit", "1")?;
    says(&project.scan(&change), "list of its rules");
    Ok(())
}

#[test]
fn the_copies_with_their_own_names_must_be_read_too() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-named")?;
    project.write("src/app.ts", b"one\n")?;
    project.write("src/notes.zip", b"no zip\n")?;
    let change = added(&[("src/app.ts", 1), ("src/notes.zip", 1)], &[]);
    let sizes = [copy_size(b"one\n"), copy_size(b"no zip\n")];
    project.answer("report.json", &answer(&[], &sizes, 1))?;
    assert_eq!(project.scan(&change), Outcome::Pass);
    assert!(project.given("p/src/notes.zip").is_err());
    for (named, needle) in [(0, "own names"), (2, "2 of 1")] {
        project.answer("report.json", &answer(&[], &sizes, named))?;
        says(&project.scan(&change), needle);
    }
    Ok(())
}

#[test]
fn the_copies_are_closed_to_other_accounts() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-private")?;
    project.write("src/app.ts", b"one\n")?;
    project.answer("report.json", &answer(&[], &[copy_size(b"one\n")], 1))?;
    let change = added(&[("src/app.ts", 1)], &[]);
    assert_eq!(project.scan(&change), Outcome::Pass);
    assert_eq!(project.given("mode")?, b"drwx------\n");
    Ok(())
}

#[test]
fn a_finding_that_names_no_place_is_no_pass() -> Result<(), Box<dyn Error>> {
    let lost = report(|report| {
        keep(report, |uri| uri == "./n/0");
        for result in report["runs"][0]["results"]
            .as_array_mut()
            .into_iter()
            .flatten()
        {
            result["locations"] = json!([]);
        }
    })?;
    not_proved(&lost, Some(200), &files(&[3], &[]), "no place");
    Ok(())
}

#[test]
fn a_scanner_that_does_not_end_is_stopped() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-time")?;
    project.write("src/app.ts", b"one\n")?;
    project.answer("sleep", "30")?;
    let start = Instant::now();
    let limit = Duration::from_secs(1);
    let outcome = project.scan_within(&added(&[("src/app.ts", 1)], &[]), limit);
    says(&outcome, "did not end within 1 seconds");
    assert!(start.elapsed() < Duration::from_secs(20));
    let scanner: i32 = String::from_utf8(project.given("pid")?)?.trim().parse()?;
    let there = nix::sys::signal::kill(nix::unistd::Pid::from_raw(scanner), None);
    assert!(there.is_err(), "the scanner still runs");
    Ok(())
}

#[test]
fn common_passwords_on_changed_lines_are_found_by_the_programs_own_rule()
-> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-password")?;
    let old = "0ld-p1ace";
    let found_ones = ["Passw0rd", "Welcome1", "letmein99", "9f3a7c9b", "aabbcc11"];
    let missed = ["11111111", "it's4fun99", "changeme"];
    let source: String = [old]
        .iter()
        .chain(&found_ones)
        .chain(&missed)
        .map(|value| format!("const db = {{ password: \"{value}\" }};\n"))
        .chain(["const db = { password: process.env.DB_PASSWORD };\n".to_owned()])
        .collect();
    project.write("src/db.ts", source.as_bytes())?;
    project.answer("report.json", PASSWORD)?;
    project.answer("report.exit", "200")?;
    let changed: Vec<_> = (2..=10).map(|line| ("src/db.ts", line)).collect();
    assert_eq!(
        project.scan(&added(&changed, &[])),
        found(
            (2..=6)
                .map(|line| at("src/db.ts", Some(line), "hard-eng.password"))
                .collect()
        )
    );
    let rules = String::from_utf8(project.given("rules.yml")?)?;
    assert!(rules.contains("id: hard-eng.password\n"), "{rules}");
    assert_eq!(
        sha256_hex(rules.as_bytes()),
        PASSWORD_RULES,
        "the recorded report is of other rules: record it again"
    );
    Ok(())
}

/// GitHub refuses a push with a key of this form, also a made-up one that a scanner leaves out.
#[test]
fn a_made_up_stripe_key_in_one_piece_is_found_as_the_host_finds_it() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-stripe")?;
    let in_order = "51Habcdefghijklmnopqrstuvwxyz0123";
    let source = ["sk_live_", "rk_live_", "sk_test_", "rk_test_"]
        .map(|start| format!("found({{ apiSecret: \"{start}{in_order}\" }});\n"))
        .concat()
        + &format!("found({{ apiSecret: \"sk_\" + \"live_\" + \"{in_order}\" }});\n")
        + "// A key starts with sk_live_ and is long.\n"
        + &format!("found({{ apiSecret: \"sk_live_{}\" }});\n", "x".repeat(24))
        + &format!(
            "found({{ apiSecret: \"sk_test_{}\" }});\n",
            "replaceThisWithYourOwnKey"
        )
        + &format!(
            "found({{ apiSecret: \"sk_live_{}\" }});\n",
            "4eC39HqLyjWDarjtT1zdp7dc"
        );
    let test = "src/pay.test.ts";
    project.write(test, source.as_bytes())?;
    project.answer("report.json", STRIPE)?;
    project.answer("report.exit", "200")?;
    let changed: Vec<_> = (1..=9).map(|line| (test, line)).collect();
    let own = "hard-eng.stripe-key";
    let mut all: Vec<_> = (1..=4).map(|line| at(test, Some(line), own)).collect();
    // The scanner has a rule of its own for this form: one line gives one finding.
    all.push(at(test, Some(9), "betterleaks.stripe-access-token"));
    assert_eq!(project.scan(&added(&changed, &[])), found(all));
    Ok(())
}

/// The scanner gets such a value a second time, right behind its name, where its rules look for it.
#[test]
fn a_value_behind_a_type_or_as_a_fallback_is_also_given_behind_its_name()
-> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-fallback")?;
    let value = "q7Rt2LmXv9Zk4BnWc8";
    let cases = [
        (
            "const a = process.env.API_TOKEN ?? '{v}';",
            "const a = '{v}'; API_TOKEN = '{v}';",
        ),
        (
            "a ||= process.env[\"API_TOKEN\"] || \"{v}\";",
            "a ||= \"{v}\"; API_TOKEN = \"{v}\";",
        ),
        (
            "api = os.environ.get('TOKEN') or '{v}'",
            "api = '{v}'; TOKEN = '{v}'",
        ),
        (
            "api = os.getenv(\"TOKEN\", \"{v}\")",
            "api = \"{v}\"; TOKEN = \"{v}\"",
        ),
        (
            "const k = String.fromEnvironment('KEY', defaultValue: '{v}');",
            "const k = '{v}'; KEY = '{v}';",
        ),
        ("options.token ??= `{v}`;", "`{v}`; token = `{v}`;"),
        ("const token: string = \"{v}\";", "const token = \"{v}\";"),
        ("token?: string | undefined = \"{v}\";", "token = \"{v}\";"),
        ("api_token: str = \"{v}\"", "api_token = \"{v}\""),
        (
            "const token = env.TOKEN ??\n  '{v}';",
            "const token = \n'{v}'; TOKEN = '{v}';",
        ),
        (
            "a(\"b\", token || \"{v}\")",
            "a(\"b\", \"{v}\"; token = \"{v}\")",
        ),
    ];
    for (source, wanted) in cases {
        let [source, wanted] = [source, wanted].map(|text| text.replace("{v}", value) + "\n");
        project.write("src/a.ts", source.as_bytes())?;
        let last = u32::try_from(source.lines().count())?;
        let sizes = [copy_size(source.as_bytes()), copy_size(wanted.as_bytes())];
        let report = answer(&[("./n/1", last + 1)], &sizes, 1);
        project.answer("report.json", &report)?;
        project.answer("report.exit", "200")?;
        let lines: Vec<_> = (1..=last).map(|line| ("src/a.ts", line)).collect();
        assert_eq!(
            project.scan(&added(&lines, &[])),
            found(vec![at("src/a.ts", Some(last), PAT)]),
            "{source}"
        );
        let given = String::from_utf8(project.given("n/1")?)?;
        assert_eq!(given.trim_matches('\n'), wanted.trim_matches('\n'));
    }
    // The line did not change, so its secret is an old one.
    let old = format!("const a = process.env.TOKEN ?? '{value}';\nb\n");
    let same = format!("const a = '{value}'; TOKEN = '{value}';\nb\n");
    project.write("src/a.ts", old.as_bytes())?;
    let sizes = [copy_size(old.as_bytes()), copy_size(same.as_bytes())];
    let report = answer(&[("./n/1", 2), ("./m/1", 2)], &sizes, 1);
    project.answer("report.json", &report)?;
    assert_eq!(project.scan(&added(&[("src/a.ts", 2)], &[])), Outcome::Pass);
    let before = String::from_utf8(project.given("m/1")?)?;
    assert_eq!(before.trim_matches('\n'), same.trim_end_matches("\nb\n"));
    // The value keeps its line when the call goes on behind it.
    let call = format!("a = os.getenv(\n  \"TOKEN\",\n  \"{value}\",\n)\nb\n");
    project.write("src/a.py", call.as_bytes())?;
    project.scan(&added(&[("src/a.py", 3)], &[]));
    let given = String::from_utf8(project.given("n/1")?)?;
    let wanted = format!("\na = \n\n\"{value}\"; TOKEN = \"{value}\"\n\nb\n");
    assert_eq!(given.trim_end_matches('\n'), wanted.trim_end_matches('\n'));
    Ok(())
}

#[test]
fn a_text_with_no_such_value_is_given_one_time() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-no-fallback")?;
    for source in [
        "const a = process.env.API_TOKEN ?? \"\";\n",
        "const a: string = process.env.API_TOKEN;\n",
        "const a = first ?? second;\n",
        "if (a || b === \"q7Rt2LmXv9Zk4BnWc8\") {}\n",
        "type A = { mode: string };\n",
    ] {
        project.write("src/a.ts", source.as_bytes())?;
        let sizes = [copy_size(source.as_bytes())];
        project.answer("report.json", &answer(&[], &sizes, 1))?;
        let outcome = project.scan(&added(&[("src/a.ts", 1)], &[]));
        assert_eq!(outcome, Outcome::Pass, "{source}");
    }
    Ok(())
}

#[test]
fn a_large_text_with_many_fallbacks_is_read_in_seconds() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-fallback-time")?;
    for part in ["a.", "a || ", "a ?? \"", "b: string ", "getenv(\"a\", "] {
        let source = part.repeat(1_000_000 / part.len());
        project.write("src/a.ts", source.as_bytes())?;
        let sizes = [copy_size(source.as_bytes())];
        project.answer("report.json", &answer(&[], &sizes, 1))?;
        let start = Instant::now();
        let outcome = project.scan(&added(&[("src/a.ts", 1)], &[]));
        assert_eq!(outcome, Outcome::Pass, "{part}");
        assert!(start.elapsed() < Duration::from_secs(20), "{part}");
    }
    Ok(())
}

/// The rule for a key with a common name also takes an ID or a hash for one.
#[test]
fn an_id_or_a_hash_under_the_name_of_an_id_is_no_finding() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-ids")?;
    let rule = GENERIC;
    let id = "3f2b8c1e-7a4d-4e9b-b1c6-0d5e8f7a9c21";
    let hash = "da39a3ee5e6b4b0d3255bfef95601890afd80709";
    let short = "9f86d081884c7d659a2feaa0c55ad01d";
    let is_found = |path: &str, front: &str, value: &str| -> Result<bool, Box<dyn Error>> {
        let source = format!("{front}\"{value}\",\n");
        project.write(path, source.as_bytes())?;
        let mut report: Value =
            serde_json::from_str(&answer(&[("./n/0", 2)], &[copy_size(source.as_bytes())], 1))?;
        let result = &mut report["runs"][0]["results"][0];
        result["ruleId"] = rule.into();
        let region = &mut result["locations"][0]["physicalLocation"]["region"];
        region["startColumn"] = (front.chars().count() + 2).into();
        region["endColumn"] = (front.chars().count() + 2 + value.len()).into();
        project.answer("report.json", &report.to_string())?;
        project.answer("report.exit", "200")?;
        let outcome = project.scan(&added(&[(path, 1)], &[]));
        if outcome != Outcome::Pass {
            assert_eq!(outcome, found(vec![at(path, Some(1), rule)]));
        }
        Ok(outcome != Outcome::Pass)
    };
    let (code, test) = ("src/a.ts", "src/a.test.ts");
    for front in [
        "authUserId: ",
        "const auth_user_id = ",
        "idempotencyKey: ",
        "é; \"Idempotency-Key\": ",
        "cacheKey = ",
        "tokenHash = ",
        "keyChecksum: ",
    ] {
        for value in [id, hash, short, &id.to_uppercase()] {
            assert!(!is_found(code, front, value)?, "{front} {value}");
        }
    }
    // A tool writes these lines again, with the name of a package and the hash of its files.
    let base64 = "q7Rt2LmXv9Zk4BnWc8+aZ9x7Qf3Hs6DgY1/e5XuMpJ0=";
    let sums = [
        ("ios/Podfile.lock", "  FirebaseAuth: ", hash),
        (
            "functions/deno.lock",
            "https://deno.land/x/djwt@v3.0.2/auth.ts: ",
            short,
        ),
        ("go.sum", "cloud.google.com/go/auth v0.9.3 h1:", base64),
        ("go.work.sum", "cloud.google.com/go/auth v0.9.3 h1:", base64),
        (
            "go.sum",
            "cloud.google.com/go/auth v0.9.3 ",
            &format!("h1:{base64}"),
        ),
    ];
    for (path, front, value) in sums {
        fs::create_dir_all(project.root.join(path).parent().ok_or("no folder")?)?;
        assert!(!is_found(path, front, value)?, "{path}");
        assert!(is_found("conf.yml", front, value)?, "{path}");
        assert!(is_found(path, front, "q7Rt2LmXv9Zk4BnWc8")?, "{path}");
        assert!(is_found(path, front, &format!("{base64}{hash}"))?, "{path}");
    }
    // A key in an address of such a file is no hash of a package.
    let podspec = "    :podspec: https://repo.acme.example/a.podspec?access_token=";
    for (path, front) in [
        ("ios/Podfile.lock", podspec),
        ("ios/Podfile.lock", "    :git: https://auth:"),
        (
            "ios/Podfile.lock",
            "    :git: https://a.example/b?api_key= ",
        ),
        (
            "functions/deno.lock",
            "    \"https://repo.acme.example/a.ts?token=",
        ),
    ] {
        assert!(is_found(path, front, hash)?, "{path}");
        assert!(is_found(path, front, short)?, "{path}");
    }
    // The public half of a web push key is a point: 65 bytes, the first is 4. Each visitor gets it.
    let public = format!("BB1O9l62{}Vrz8JtA", "aZ9_-x7Q".repeat(9));
    let private = "7KKsbnv8Ct0uxADAa6mvCJkUrsZWfkY4TiOFM2Wm4G0";
    for front in ["vapidKey: ", "PUSH_PUBLIC_KEY = "] {
        assert!(!is_found(code, front, &public)?, "{front}");
        assert!(!is_found(code, front, &format!("{public}="))?, "{front}");
        for value in [
            private,
            public.trim_start_matches('B'),
            &format!("{public}A"),
            &public.replacen("BB", "CB", 1),
            &public.replacen("BB", "BQ", 1),
            &public.replacen("tA", "tB", 1),
            &public.replacen('_', "+", 1),
        ] {
            assert!(is_found(code, front, value)?, "{front} {value}");
        }
    }
    for front in [
        "apiKey: ",
        "SERVICE_API_TOKEN = ",
        "paid: x, token: ",
        "secret_grid = ",
        "VAULT_SECRET_ID=",
        "HASHNODE_TOKEN = ",
        "REDIS_CACHE_TOKEN = ",
        "cacheAccessKey: ",
        "cacheApiKey = ",
        "getAgentKey = ",
        "HASH_SECRET = ",
        "PASSWORD_HASH_KEY = ",
        "fingerprintSecret = ",
    ] {
        assert!(is_found(code, front, id)?, "{front}");
        assert!(is_found(test, front, hash)?, "{front}");
        assert!(!is_found(test, front, id)?, "{front}");
    }
    for value in [
        "q7Rt2LmXv9Zk4BnWc8",
        &format!("{id}0"),
        short.trim_end_matches('d'),
    ] {
        assert!(is_found(test, "cacheKey: ", value)?, "{value}");
    }
    Ok(())
}

/// Firebase puts this key into each app that it ships, and its file has to be in the project.
#[test]
fn the_key_in_the_settings_file_of_firebase_is_no_finding() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-firebase")?;
    let source = b"one\n";
    let rule = "betterleaks.gcp-api-key";
    let report = answer(&[("./n/0", 2)], &[copy_size(source)], 1);
    project.answer("report.exit", "200")?;
    let is_found = |path: &str, rule: &str| -> Result<bool, Box<dyn Error>> {
        fs::create_dir_all(project.root.join(path).parent().ok_or("no folder")?)?;
        project.write(path, source)?;
        project.answer("report.json", &report.replace(PAT, rule))?;
        Ok(project.scan(&added(&[(path, 1)], &[])) != Outcome::Pass)
    };
    for path in [
        "android/app/google-services.json",
        "ios/App/GoogleService-Info.plist",
        "lib/firebase_options.dart",
    ] {
        assert!(!is_found(path, rule)?, "{path}");
        assert!(is_found(path, PAT)?, "{path}");
    }
    for path in [
        "src/maps.ts",
        "my-google-services.json",
        "google-services.json/a.ts",
        "public/firebase-messaging-sw.js",
    ] {
        assert!(is_found(path, rule)?, "{path}");
    }
    Ok(())
}

/// No build fills in this file, so the settings of the app stand in it. A person writes it, so
/// another key of Google can stand there too.
#[test]
fn only_the_key_of_the_app_passes_in_the_worker_for_push_messages() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-firebase-worker")?;
    let rule = "betterleaks.gcp-api-key";
    let key = ["AI", "zaq7Rt2LmXv9Zk4BnWc8aZ9x7Qf3Hs6DgY1e5Xu"].concat();
    let is_found = |path: &str, front: &str, behind: &str| -> Result<bool, Box<dyn Error>> {
        let source = format!("{front}{key}{behind}\n");
        let line = front.split('\n').count();
        let column = front.rsplit('\n').next().map_or(0, str::len) + 1;
        fs::create_dir_all(project.root.join("public"))?;
        project.write(path, source.as_bytes())?;
        let number = u32::try_from(line)?;
        let mut report: Value = serde_json::from_str(&answer(
            &[("./n/0", number + 1)],
            &[copy_size(source.as_bytes())],
            1,
        ))?;
        let result = &mut report["runs"][0]["results"][0];
        result["ruleId"] = rule.into();
        let region = &mut result["locations"][0]["physicalLocation"]["region"];
        region["startColumn"] = column.into();
        region["endColumn"] = (column + key.len()).into();
        project.answer("report.json", &report.to_string())?;
        project.answer("report.exit", "200")?;
        Ok(project.scan(&added(&[(path, number)], &[])) != Outcome::Pass)
    };
    let worker = "public/firebase-messaging-sw.js";
    let start = "firebase.initializeApp({\n  apiKey: \"";
    let end = "\",\n  projectId: \"demo\",\n  messagingSenderId: \"1\",\n});";
    assert!(!is_found(worker, start, end)?);
    assert!(!is_found(
        worker,
        "const app = { \"apiKey\": '",
        "', messagingSenderId: '1', appId: '1' }"
    )?);
    for (path, front, behind) in [
        ("public/sw.js", start, end),
        (worker, "const mapsKey = \"", "\";"),
        (
            worker,
            "const a = { apiKey: \"",
            "\" };\nconst b = { projectId: \"a\", messagingSenderId: \"1\" };",
        ),
        (
            worker,
            "const a = { geminiKey: \"",
            "\", projectId: \"a\", messagingSenderId: \"1\" };",
        ),
        (
            worker,
            "const a = { myapiKey: \"",
            "\", projectId: \"a\", messagingSenderId: \"1\" };",
        ),
        (
            worker,
            "const a = { apiKey: \"",
            "\", messagingSenderId: \"1\" };",
        ),
        (
            worker,
            "const a = { apiKey: \"",
            "\", projectId: \"a\", appId: \"1\" };",
        ),
    ] {
        assert!(is_found(path, front, behind)?, "{path} {front} {behind}");
    }
    Ok(())
}

#[test]
fn a_key_in_the_name_of_a_file_or_folder_is_found() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-name")?;
    let key = planted();
    let path = format!("ops/{key}/SG.{key}.tar.gz");
    fs::create_dir_all(project.root.join(&path).parent().ok_or("no folder")?)?;
    project.write(&path, b"a\n")?;
    // Some rules want a line end behind the key, and a key can hold a dot.
    let name = format!("SG.{key}\nSG.{key}.tar\nSG.{key}.tar.gz\n{key}\n{path}\n");
    let sizes = [copy_size(b"a\n"), copy_size(name.as_bytes())];
    project.answer("report.json", &answer(&[("./n/1", 2)], &sizes, 1))?;
    project.answer("report.exit", "200")?;
    let outcome = project.scan(&added(&[(&path, 1)], &[]));
    let rule = format!("{PAT} in the name of the file or of a folder");
    assert_eq!(outcome, found(vec![at(&path, None, &rule)]));
    assert_eq!(project.given("n/1")?.trim_ascii_start(), name.as_bytes());

    // A long name with large and small letters can be a key without a digit too.
    let key = "qRtLmXvZkBnWcaZxQfHsDgYeXuMpJwTb";
    let path = format!("ops/{key}.txt");
    project.write(&path, b"a\n")?;
    let name = format!("{path}\n{key}\n{key}.txt\n");
    let sizes = [copy_size(b"a\n"), copy_size(name.as_bytes())];
    project.answer("report.json", &answer(&[], &sizes, 1))?;
    project.answer("report.exit", "0")?;
    assert_eq!(project.scan(&added(&[(&path, 1)], &[])), Outcome::Pass);
    assert_eq!(
        project.given("n/1")?.trim_ascii(),
        name.trim_ascii_end().as_bytes()
    );
    Ok(())
}

// In two parts, so that this file does not hold such a path itself.
fn folder_of(start: &str, rest: &str) -> String {
    [start, rest].concat()
}

/// The lines with a finding, when a clean scanner reads one new file with these lines.
fn private_lines(name: &str, lines: &[String]) -> Result<Vec<(u32, String)>, Box<dyn Error>> {
    private_lines_in(name, "src/plan.md", lines)
}

fn private_lines_in(
    name: &str,
    path: &str,
    lines: &[String],
) -> Result<Vec<(u32, String)>, Box<dyn Error>> {
    let project = Project::new(name)?;
    fs::create_dir_all(project.root.join(path).parent().ok_or("no folder")?)?;
    let source = lines.concat();
    project.write(path, source.as_bytes())?;
    project.answer(
        "report.json",
        &answer(&[], &[copy_size(source.as_bytes())], 1),
    )?;
    let numbers = (1..).zip(lines).map(|(number, _)| (path, number));
    let numbers: Vec<_> = numbers.collect();
    match project.scan(&added(&numbers, &[])) {
        Outcome::Pass => Ok(Vec::new()),
        Outcome::Findings { locations, .. } => Ok(locations
            .into_iter()
            .filter_map(|one| Some((one.line?, one.rule?)))
            .collect()),
        other => Err(format!("{other:?}").into()),
    }
}

#[test]
fn a_path_of_one_machine_is_named_with_the_way_to_write_it() -> Result<(), Box<dyn Error>> {
    let paths = [
        folder_of("/Us", "ers/marla/shop/src/a.ts"),
        folder_of("file:///Us", "ers/marla/shop"),
        folder_of("(/ho", "me/marla/projects/shop)"),
        folder_of("`/ho", "me/marla/.config/shop`"),
        folder_of("C:\\Us", "ers\\marla\\shop"),
        folder_of("\"D:\\\\Us", "ers\\\\marla\\\\shop\""),
        folder_of("c:/Us", "ers/marla/shop"),
        folder_of("/private/var/fol", "ders/x1/0123456789abcdefghijklmnop/T/a"),
        // An account of an image has no folder on a Mac, but a person can have this name.
        folder_of("/Us", "ers/ruby/shop/x"),
    ];
    let lines: Vec<String> = paths.iter().map(|path| format!("See {path}\n")).collect();
    let found = private_lines("private-paths", &lines)?;
    let rule =
        "hard-eng.private-path, a folder of one machine: write the path from the project root";
    let all: Vec<_> = (1..=9).map(|line| (line, rule.to_owned())).collect();
    assert_eq!(found, all);
    Ok(())
}

#[test]
fn a_path_behind_a_text_tag_a_shell_sign_a_flag_or_with_escaped_slashes_is_named()
-> Result<(), Box<dyn Error>> {
    let paths = [
        folder_of("<code>/Us", "ers/marla/shop/x</code>"),
        folder_of("<string>/Us", "ers/marla/shop</string>"),
        folder_of("<CODE>/Us", "ers/marla/shop</CODE>"),
        folder_of("<td class=\"x\">/ho", "me/marla/projects/x</td>"),
        folder_of("a<br/>/Us", "ers/marla/shop"),
        folder_of("make >/Us", "ers/marla/log"),
        folder_of("make 2>/Us", "ers/marla/log"),
        folder_of("make >>/Us", "ers/marla/log"),
        folder_of("cc -I/Us", "ers/marla/shop/include"),
        folder_of("ld \"-L/Us", "ers/marla/shop/lib\""),
        folder_of("{\"cwd\":\"\\/Us", "ers\\/marla\\/shop\\/x\"}"),
    ];
    let lines: Vec<String> = paths.iter().map(|path| format!("{path}\n")).collect();
    let found = private_lines("private-paths-signs", &lines)?;
    let numbers: Vec<_> = found.iter().map(|(line, _)| *line).collect();
    assert_eq!(numbers, (1..=11).collect::<Vec<_>>());
    let others = [
        folder_of("<root>/Us", "ers/marla/shop"),
        folder_of("<site-code>/Us", "ers/marla/shop"),
        folder_of("${base}-I/Us", "ers/marla/shop"),
        folder_of("x-Lab/Us", "ers/marla/shop"),
        // An address of an app behind a text, and the pattern of one.
        folder_of("<b>shop.example</b>/Us", "ers/marla/edit"),
        folder_of("/^\\/Us", "ers\\/marla\\/edit$/"),
        folder_of("api\\/Us", "ers\\/marla\\/shop"),
    ];
    let lines: Vec<String> = others.iter().map(|path| format!("{path}\n")).collect();
    assert_eq!(private_lines("private-paths-no-signs", &lines)?, []);
    Ok(())
}

#[test]
fn a_path_that_stands_for_anyone_and_a_path_of_a_site_are_no_finding() -> Result<(), Box<dyn Error>>
{
    let paths = [
        folder_of("/Us", "ers/<name>/shop"),
        folder_of("/Us", "ers/${name}/shop"),
        folder_of("/Us", "ers/alice/notes.md"),
        folder_of("C:\\Us", "ers\\sample\\notes.md"),
        folder_of("/Us", "ers/yourname/notes.md"),
        folder_of("/Us", "ers/Shared/notes.md"),
        folder_of("GET /Us", "ers/42/edit"),
        folder_of("https://shop.example/Us", "ers/marla/edit"),
        folder_of("app/Us", "ers/marla/edit"),
        folder_of("/ho", "me/runner/work/shop"),
        folder_of("/ho", "me/homeuser/.ssh/config"),
        folder_of("/ho", "me/appuser/.config/shop"),
        folder_of("/Us", "ers/you/shop"),
        folder_of("/Us", "ers/my-name/shop"),
        folder_of("C:\\Us", "ers\\MyUser\\shop"),
        folder_of("/Us", "ers/testuser/shop"),
        folder_of("/Us", "ers/user1/shop"),
        folder_of("/Us", "ers/JaneSmith/shop"),
        folder_of("/Us", "ers/vsts/work"),
        folder_of("C:\\Us", "ers\\ContainerAdministrator\\shop"),
        folder_of("/ho", "me/jenkins/workspace/shop"),
        folder_of("/ho", "me/azureuser/.ssh/config"),
        folder_of("get(\"/Us", "ers/create/new\")"),
        folder_of("path=\"/Us", "ers/settings/billing\""),
        folder_of("/ho", "me/marla/offers"),
        folder_of("https://shop.example/ho", "me/marla/projects/1"),
        folder_of("/ho", "me/marla"),
        folder_of("C:\\Us", "ers\\firstname\\AppData\\x"),
        folder_of("/Us", "ers/first.last/x"),
        folder_of("/Us", "ers/XXXX/x"),
        folder_of("/ho", "me/ruby/.cache/x"),
        folder_of("/ho", "me/nextjs/.cache/x"),
        folder_of("/ho", "me/pptruser/.cache/puppeteer"),
    ];
    let lines: Vec<String> = paths.iter().map(|path| format!("See {path}\n")).collect();
    assert_eq!(private_lines("private-paths-anyone", &lines)?, []);
    Ok(())
}

#[test]
fn a_made_up_path_in_a_test_is_no_finding_and_a_session_there_is() -> Result<(), Box<dyn Error>> {
    let lines = [
        folder_of("const key = \"/ho", "me/sam/.config/helper/key\";\n"),
        folder_of("const folder = \"/Us", "ers/sam/Library/helper\";\n"),
        folder_of("const id = \"session", "_01AbCdEfGhIjKlMnOpQrStUv\";\n"),
    ];
    let session = "hard-eng.session-id, the ID of an agent session: leave it out";
    for path in ["src/unit.test.ts", "tests/unit.ts", "test/unit_test.dart"] {
        let found = private_lines_in("private-paths-test", path, &lines)?;
        assert_eq!(found, [(3, session.to_owned())], "{path}");
    }
    // The test writes its snapshot, so the same made-up path stands there.
    for path in [
        "src/__snapshots__/unit.test.ts.snap",
        "tests/__snapshots__/unit.json",
        "tests/unit.ambr",
    ] {
        let found = private_lines_in("private-paths-snapshot", path, &lines)?;
        assert_eq!(found, [(3, session.to_owned())], "{path}");
    }
    for path in [
        "src/unit.ts",
        "tests/plan.md",
        "tests/fixtures/answer.json",
        "skills/shop/SKILL.md",
    ] {
        let found = private_lines_in("private-paths-product", path, &lines)?;
        assert_eq!(found.len(), 3, "{path}");
    }
    Ok(())
}

#[test]
fn a_path_of_the_machine_that_a_container_or_ci_file_makes_is_no_finding()
-> Result<(), Box<dyn Error>> {
    let lines = [
        folder_of("COPY /ho", "me/anyname/.local /usr/local\n"),
        folder_of("path: /Us", "ers/anyname/Library/Caches\n"),
    ];
    for path in [
        "Dockerfile",
        "api/Dockerfile.dev",
        "api/web.dockerfile",
        "Containerfile",
        "compose.yaml",
        "docker-compose.test.yml",
        ".github/workflows/ci.yml",
        ".gitlab-ci.yml",
        ".circleci/config.yml",
        ".devcontainer/setup.sh",
        "Jenkinsfile",
        "Dockerfile-dev",
        "docker/dockerfile_test",
        "Dockerfile-web.prod",
        "azure-pipelines.yml",
        "azure-pipelines-release.yml",
        "bitbucket-pipelines.yml",
        ".github/actions/setup/action.yml",
        "tools/setup/action.yaml",
    ] {
        assert_eq!(
            private_lines_in("private-paths-machine", path, &lines)?,
            [],
            "{path}"
        );
    }
    for path in [
        "Dockerfile.md",
        "workflows/ci.yml",
        "composer.yml",
        "docs/entrypoint.md",
        "src/entrypoint.ts",
        "src/dockerfile-parser.ts",
        "src/dockerfile_parser.py",
        "lib/dockerfile-parser.dart",
        "lib/containerfile_reader.swift",
        "docs/dockerfile-notes.html",
        "action.md",
        "k8s/values.md",
    ] {
        let found = private_lines_in("private-paths-no-machine", path, &lines)?;
        assert_eq!(found.len(), 2, "{path}");
    }
    // Such a file names folders in a container, which is a Linux. A folder of a Mac is a person's.
    let start = |kind: &str| ["apiVersion: v1\n".to_owned(), format!("kind: {kind}\n")];
    let of = |start: &[String]| [start, &lines[..]].concat();
    let (pod, config) = (of(&start("Pod")), of(&start("Config")));
    let (map, noted) = (of(&start("ConfigMap")), of(&start("Config # of a person")));
    let (no_kind, no_version) = (of(&start("Pod")[..1]), of(&start("Pod")[1..]));
    for (path, lines, count) in [
        (".devcontainer.json", &lines[..], 1),
        ("docker/entrypoint.sh", &lines, 1),
        ("docker-entrypoint.sh", &lines, 1),
        ("deploy/web.yaml", &pod, 1),
        ("web.yml", &pod, 1),
        ("settings.yaml", &map, 1),
        ("docs/web.md", &pod, 2),
        ("kubeconfig.yaml", &config, 2),
        ("kubeconfig.yaml", &noted, 2),
        ("kubeconfig.yaml", &of(&start("\"Config\"")), 2),
        ("kubeconfig.yaml", &of(&start("'Config' # mine")), 2),
        ("other.yaml", &no_kind, 2),
        ("other.yaml", &no_version, 2),
    ] {
        let found = private_lines_in("private-paths-container", path, lines)?;
        assert_eq!(found.len(), count, "{path}");
    }
    Ok(())
}

#[test]
fn a_path_on_a_line_that_the_change_does_not_touch_is_no_finding() -> Result<(), Box<dyn Error>> {
    let project = Project::new("private-paths-old")?;
    let old = folder_of("See /Us", "ers/marla/shop\n");
    let source = format!("{old}new\n");
    fs::create_dir_all(project.root.join("docs"))?;
    project.write("docs/plan.md", source.as_bytes())?;
    let report = answer(&[], &[copy_size(source.as_bytes())], 1);
    project.answer("report.json", &report)?;
    assert_eq!(
        project.scan(&added(&[("docs/plan.md", 2)], &[])),
        Outcome::Pass
    );
    assert_ne!(
        project.scan(&added(&[("docs/plan.md", 1)], &[])),
        Outcome::Pass
    );
    Ok(())
}

#[test]
fn the_id_of_an_agent_session_is_named_and_no_other_id_of_an_app() -> Result<(), Box<dyn Error>> {
    let lines = [
        folder_of(
            "https://claude.ai/code/session",
            "_01AbCdEfGhIjKlMnOpQrStUv\n",
        ),
        folder_of("id = cse", "_01AbCdEfGhIjKlMnOpQrStUv\n"),
        folder_of("id = session", "_01Ab\n"),
        folder_of("const session", "_length_of_a_long_visit_in_seconds = 1;\n"),
        folder_of("id = my_session", "_id\n"),
        // The ID of a product: a ULID and a TypeID, each with its time in front.
        folder_of("id = session", "_01H93ZY4F80QPBEZ1R5B2SHQG8\n"),
        folder_of("id = session", "_01h455vb4pex5vsknk084sn02q\n"),
        // No ULID and no TypeID: both letter forms, or another length.
        folder_of("id = session", "_01h455vb4pex5vsknk084sn02Q\n"),
        folder_of("id = session", "_01h455vb4pex5vsknk084sn0\n"),
    ];
    let rule = "hard-eng.session-id, the ID of an agent session: leave it out";
    assert_eq!(
        private_lines("private-session", &lines)?,
        [1, 2, 8, 9].map(|line| (line, rule.to_owned()))
    );
    Ok(())
}

#[test]
fn a_made_up_password_in_a_test_or_a_skill_text_is_no_finding() -> Result<(), Box<dyn Error>> {
    let source = b"one\nconst db = { password: \"Passw0rd\" };\n";
    let project = Project::new("secrets-password-test")?;
    let rule = "hard-eng.password";
    let report = answer(&[("./n/0", 3)], &[copy_size(source)], 1).replace(PAT, rule);
    project.answer("report.json", &report)?;
    project.answer("report.exit", "200")?;
    let found_in = |path: &str| -> Result<bool, Box<dyn Error>> {
        fs::create_dir_all(project.root.join(path).parent().ok_or("no folder")?)?;
        project.write(path, source)?;
        let outcome = project.scan(&added(&[(path, 2)], &[]));
        if outcome != Outcome::Pass {
            assert_eq!(outcome, found(vec![at(path, Some(2), rule)]));
        }
        Ok(outcome != Outcome::Pass)
    };
    for path in [
        "src/sign-in.test.ts",
        "src/sign_in_spec.JS",
        "app/test/sign_in_core.dart",
        "Tests/CoreTests/PoolTests.swift",
        "web/__tests__/sign-in.tsx",
        "tools/test_login.py",
        "server/login_test.go",
        ".agents/skills/sign-in/references/guide.md",
    ] {
        assert!(!found_in(path)?, "{path}");
    }
    for path in [
        "src/db.ts",
        "src/latest/db.ts",
        "src/contest.ts",
        "src/test.config/db.ts",
        "tests/settings.json",
        "tests/.env",
        "tests/compose.yml",
        "docs/guide.md",
        ".agents/skills/sign-in/scripts/run.ts",
        "skills.md",
    ] {
        assert!(found_in(path)?, "{path}");
    }
    // A real key stays a finding in a test.
    let test = "src/sign-in.test.ts";
    project.answer("report.json", &report.replace(rule, PAT))?;
    assert_eq!(
        project.scan(&added(&[(test, 2)], &[])),
        found(vec![at(test, Some(2), PAT)])
    );
    // A made-up password alone starts no scan with the filters.
    project.answer("report.json", &report)?;
    let before = project.scans()?;
    assert_eq!(project.scan(&added(&[(test, 2)], &[])), Outcome::Pass);
    assert_eq!(project.scans()?, before + 1);
    Ok(())
}

const LOCAL: [&str; 17] = [
    "DATABASE_URL=postgres://postgres:{p}@localhost:5432/app",
    r#"url: "postgresql://user:{p}@db:5432/app""#,
    "postgresql://postgres:{p}@127.0.0.1:54322/postgres",
    "redis://:{p}@localhost:6379",
    "http://admin:{p}@LOCALHOST:3000",
    "http://u:{p}@127.9.8.7",
    "http://u:{p}@[::1]:3000/",
    "postgresql://USER:{p}@HOST:5432/DATABASE",
    "amqp://u:{p}@my_queue-1;",
    "é中😀😀😀😀😀😀😀😀 postgres://u:{p}@db/x",
    "[local](http://u:{p}@localhost:3000)",
    r#""postgres://u:{p}@db\n""#,
    "<http://u:{p}@localhost:3000>",
    "use redis://:{p}@localhost here",
    "{ url: redis://:{p}@cache}",
    "postgres://u:{p}@localhost:5432/${NAME}?sslmode=disable",
    r##""postgres://u:{p}@db/#{name}""##,
];
// Another host, a second address on the line, or an address that cannot be read.
const NOT_LOCAL: [&str; 20] = [
    "postgresql://USER:{p}@db.HOST.test:5432/DATABASE",
    "http://u:{p}@10.0.0.7:3000/",
    "http://u:{p}@[fd00::1]:3000/",
    "http://u:{p}@localhost.prod.test/",
    "postgres://u:{p}@167772167/x",
    concat!("postgres://localhost:80", "{p}@db.prod.test/x"),
    r#"["postgres://u:{p}@localhost/x", "postgres://u:{p}@db.prod.test/x"]"#,
    r#"["postgres://u:{p}@db.prod.test/x", "postgres://u:{p}@localhost/x"]"#,
    "redis://:{p}@localhost:6379/0,redis://:{p}@db.prod.test:6379/0",
    "mongodb://u:{p}@localhost:27017,db.prod.test:27017/x",
    "mongodb://u:{p}@mongo1,mongo2/x",
    "postgres://u:{p}@localhost/x?host=/cloudsql/a:b:c",
    "mysql://u:{p}@localhost/x?socket=/cloudsql/a:b:c",
    r#""postgres://u:{p}@prod-" + region + ".test/x""#,
    "postgres://u:{p}@db{{stage}}.prod.test/x",
    r##""postgres://u:{p}@db#{stage}.prod.test/x""##,
    "postgres://u:{p}@localhost/${NAME}?host=db.prod.test",
    "postgres://u:{p}@localhost/x?hostaddr=10.0.0.7",
    r#""postgres://u:{p}@prod_" + region + ".test/x""#,
    "http://u:{p}@0.0.0.0:3000/",
];

fn addresses() -> String {
    let lines = LOCAL.iter().chain(&NOT_LOCAL);
    let lines = lines.map(|line| format!("{}\n", line.replace("{p}", "p4sswQz")));
    lines.collect()
}

#[test]
fn a_password_in_an_address_counts_unless_the_host_is_this_machine_or_has_no_dot()
-> Result<(), Box<dyn Error>> {
    let rule = "betterleaks.generic-credential-uri";
    let project = Project::new("secrets-addresses")?;
    let token = format!("redis://:p4sswQz@db https://u:{}@localhost/x\n", planted());
    project.write("compose.yml", (addresses() + &token).as_bytes())?;
    project.answer("report.json", ADDRESSES)?;
    project.answer("report.exit", "200")?;
    let last_local = u32::try_from(LOCAL.len())?;
    let last = last_local + u32::try_from(NOT_LOCAL.len())?;
    let from = |lines: Vec<u32>| {
        let lines = lines.into_iter();
        let lines = lines.map(|line| at("compose.yml", Some(line), rule));
        let token = at("compose.yml", Some(last + 1), PAT);
        found(lines.chain([token]).collect())
    };
    let changed: Vec<_> = (1..=last + 1).map(|line| ("compose.yml", line)).collect();
    let change = added(&changed, &[]);
    assert_eq!(
        project.scan(&change),
        from((last_local + 1..=last).collect())
    );

    let mut no_columns: Value = serde_json::from_str(ADDRESSES)?;
    let results = no_columns["runs"][0]["results"].as_array_mut();
    for result in results.ok_or("no results")? {
        let region = &mut result["locations"][0]["physicalLocation"]["region"];
        *region = json!({ "startLine": region["startLine"], "endLine": region["endLine"] });
    }
    project.answer("report.json", &no_columns.to_string())?;
    assert_eq!(project.scan(&change), from((1..=last + 1).collect()));
    Ok(())
}

// Kingfisher drops the first ones, because its database code cannot read their parameters.
const DATABASE: [&str; 26] = [
    "postgresql://app:correcthorsebattery@db.example.test/app?schema=public",
    "postgresql://app:Password1@db.example.test/app",
    "postgresql://app:secretgarden@db.example.test/app",
    "postgresql://app:App@db.example.test/app",
    "postgresql://app:%41bcdefg@db.example.test/app",
    "DATABASE_URL=postgresql://app:{p}@db.example.test/app?schema=public",
    "postgres://app:{p}@db.example.test:6543/app?pgbouncer=true",
    "url: 'mysql://app:{p}@db.example.test/app?charset=utf8mb4'",
    "mongodb+srv://app:{p}@cluster.example.test/app?unknown=1",
    "POSTGRESQL+asyncpg://app:{p}@10.0.0.7/app",
    "mongodb://app:{p}@localhost:27017,db.example.test:27017/app",
    "postgres://localhost/a postgres://app:{p}@db.example.test/app",
    "postgres://app:%40{p}@db.example.test",
    "postgres://app:{p}@localhost/app?host=db.example.test",
    "postgres://app:{p}@db.example.test:${PORT}/app",
    "postgres://app:{p}@localhost:27017,db.example.test:27017/app",
    "postgres://app:{p}@localhost:${PORT},db.example.test/app",
    "mysql2://app:{p}@db.example.test/app",
    "mariadb://app:{p}@db.example.test/app",
    "postgres://app:my-dog-likes-tests@db.example.test/app",
    "postgres://app:{p}@db.myexample.com/app",
    "postgres://app:{p}@example.com.db.test/app",
    "postgres://app:your-horse-likes-tests@db.example.test/app",
    "postgres://app:YOUR_db_41@db.example.test/app",
    "postgres://app:{p}@example.com?host=db.example.test",
    "postgres://app:{p}@db.example.com/app?a=1&hostaddr=10.0.0.7",
];
const NO_DATABASE_PASSWORD: [&str; 41] = [
    "postgresql://postgres:postgres@db1.example.test/app",
    "postgresql://app1:app1@db1.example.test/app",
    "postgresql://USER:PASSWORD@db1.example.test/app",
    "postgresql://postgres:[YOUR-PASSWORD]@db1.example.test/app",
    "mysql://app:change_me@db1.example.test/app",
    "mysql://app:****@db1.example.test/app",
    "mongodb://app:xxxx@db1.example.test/app",
    "postgresql://app:%s@db1.example.test/app",
    "postgresql://app:{p}@localhost:5432/app?schema=public",
    "postgresql://app:{p}@db/app?schema=public",
    "postgresql://app@db1.example.test/app?schema=public",
    "postgresql://db1.example.test/app?note=a:{p}@b",
    "postgresql://app:@db1.example.test/app",
    "postgresql://user:password@db1.example.test/app",
    "postgresql://app:${PASSWORD_1}@db.example.test/app",
    "postgresql://app:$PASSWORD1@db.example.test/app",
    "postgresql://app:{password1}@db.example.test/app",
    "postgresql://app:<password1>@db.example.test/app",
    "postgresql://app:%(password1)s@db.example.test/app",
    "notpostgres://app:{p}@db.example.test/app",
    "postgres://app:{p}@localhost:${PORT}/app",
    "postgres://app:{p}@localhost:${PORT:-5432}/app?a=1",
    "postgres://app:{p}@localhost:$PORT/app",
    "postgres://app:{p}@localhost:port/app",
    "postgres://app:{p}@localhost:<port>/app",
    "postgres://app:{p}@localhost:%s/app",
    "postgres://app:{p}@127.0.0.1:#{port}/app",
    "postgres://app:{p}@[::1]:${PORT}/app",
    "postgres://app:{p}@db.example.com/app?schema=public",
    "postgres://app:{p}@example.org/app?schema=public",
    "postgres://app:DB_PASS@db.example.test/app",
    "postgres://app:dbpass@db.example.test/app",
    "postgres://app:POSTGRES_PASSWORD@db.example.test/app",
    "postgres://app:YOUR_DB_PASSWORD@db.example.test/app",
    "postgres://app:your-password-here@db.example.test/app",
    "postgres://app:your_postgres_password@db.example.test/app",
    "postgres://app:Your-Strong-Secret@db.example.test/app",
    "postgres://app:xxx-xxx@db.example.test/app",
    "postgres://app:test@db.example.test/app",
    "postgres://app:env(DB_PASSWORD)@db.example.test/app",
    "postgres://app:%d@db.example.test/app",
];

#[test]
fn a_password_in_a_database_address_that_the_scanner_drops_is_found() -> Result<(), Box<dyn Error>>
{
    let project = Project::new("secrets-database")?;
    let lines = DATABASE.iter().chain(&NO_DATABASE_PASSWORD);
    let lines = lines.map(|line| format!("{}\n", line.replace("{p}", "p4sswQz")));
    let mut text = b"caf\xe9 postgres://app:p4sswQz@db.example.test/app?a=1\n".to_vec();
    text.extend(lines.collect::<String>().into_bytes());
    project.write("app.env", &text)?;
    project.answer("report.json", &answer(&[], &[copy_size(&text)], 1))?;
    project.answer("report.exit", "0")?;
    let last = u32::try_from(DATABASE.len())? + 1;
    let all = last + u32::try_from(NO_DATABASE_PASSWORD.len())?;
    let at_line = |line| at("app.env", line, "hard-eng.database-address");
    let first_line = [("app.env", 1)];
    let changed: Vec<_> = (3..=all)
        .map(|line| ("app.env", line))
        .chain(first_line)
        .collect();
    let outcome = project.scan(&added(&changed, &[]));
    let expected = std::iter::once(1).chain(3..=last);
    assert_eq!(
        outcome,
        found(expected.map(|line| at_line(Some(line))).collect())
    );
    assert!(!format!("{outcome:?}").contains("p4sswQz"));
    assert_eq!(
        project.scan(&added(&[], &["app.env"])),
        found(vec![at_line(None)])
    );
    Ok(())
}

// Kingfisher takes a weak password for an example on every host, but this one is on a real one.
const SERVICE: [(&str, &str); 10] = [
    ("https://admin:{p}@shop.prod.test/x", "token123"),
    ("http://admin:{p}@10.0.0.7:3000/", "password"),
    ("redis://:{p}@cache.prod.test:6379", "redis_password"),
    ("rediss://default:{p}@cache.prod.test:6379/0", "p4sswQz"),
    ("amqps://app:{p}@mq.prod.test", "supersecret"),
    ("ldap://cn:{p}@dir.prod.test", "changeme"),
    ("smtp://mail:{p}@mail.prod.test:587", "mail"),
    ("ftp://app:{p}@files.prod.test", "pass"),
    ("ssh://app:{p}@files.prod.test", "test"),
    ("https://app:{p}@shop.prod.test?a=b", "%40pass"),
];
const NO_SERVICE_PASSWORD: [(&str, &str); 14] = [
    ("https://admin:{p}@localhost:3000/x", "token123"),
    ("redis://:{p}@cache:6379", "redis_password"),
    ("https://user:{p}@example.com/", "password"),
    ("https://user:{p}@api.example.org/", "pass"),
    ("https://user:{p}@shop.example/", "pass"),
    ("https://user:{p}@shop.invalid/", "pass"),
    ("https://app:{p}@shop.prod.test", "${TOKEN}"),
    ("https://app:{p}@shop.prod.test", "<token>"),
    ("https://app:{p}@shop.prod.test", "REDIS_PASSWORD"),
    ("https://app:{p}@shop.prod.test", "your-password"),
    ("https://app:{p}@shop.prod.test", "xxxx"),
    ("https://app:{p}@shop.prod.test", "placeholder"),
    ("https://app@shop.prod.test/a:b@c", ""),
    ("https://shop.prod.test/a:b@c", ""),
];

#[test]
fn a_weak_password_in_an_address_that_the_scanner_takes_for_an_example_is_found()
-> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-service")?;
    let weak = [
        ("postgres://app:{p}@db.prod.test/app", "password"),
        ("mysql://app:{p}@db.prod.test/app", "app"),
    ];
    let lines = weak.iter().chain(&SERVICE).chain(&NO_SERVICE_PASSWORD);
    let text: String = lines
        .map(|(line, word)| format!("{}\n", line.replace("{p}", word)))
        .collect();
    project.write("app.env", text.as_bytes())?;
    project.answer(
        "report.json",
        &answer(&[], &[copy_size(text.as_bytes())], 1),
    )?;
    project.answer("report.exit", "0")?;
    let changed: Vec<_> = (1..=26).map(|line| ("app.env", line)).collect();
    let databases = (1..=2).map(|line| at("app.env", Some(line), "hard-eng.database-address"));
    let services = (3..=12).map(|line| at("app.env", Some(line), "hard-eng.service-address"));
    assert_eq!(
        project.scan(&added(&changed, &[])),
        found(databases.chain(services).collect())
    );
    Ok(())
}

/// #2042: the scanner has no word for a host that is reserved for examples, and the own rules leave these out.
#[test]
fn a_login_at_an_example_host_is_no_password_for_the_rule_of_the_scanner_either()
-> Result<(), Box<dyn Error>> {
    let rule = "betterleaks.generic-credential-uri";
    let project = Project::new("secrets-example-hosts")?;
    let rows = [
        ("postgres://svc:", "p4sswQz", "@db.example.com/app", false),
        ("redis://svc:", "p4sswQz", "@cache.invalid:6379", false),
        ("redis://svc:", "password", "@example.test:6379", false),
        ("redis://svc:", "p4sswQz", "@example.test:6379", true),
        ("postgres://svc:", "password", "@db.prod.test/app", true),
        (
            "postgres://svc:",
            "p4sswQz",
            "@db.example.com.prod.test/app",
            true,
        ),
        (
            "postgres://svc:",
            "p4sswQz",
            "@db.example.com/app?host=db.prod.test",
            true,
        ),
        (
            "redis://svc:",
            "p4sswQz",
            "@db.example.com,redis://svc:p4sswQz@db.prod.test",
            true,
        ),
    ];
    let text: String = rows
        .map(|(front, word, after, _)| format!("    let url = \"{front}{word}{after}\";\n"))
        .concat();
    project.write("src/url.rs", text.as_bytes())?;
    let mut report: Value = serde_json::from_str(&answer(&[], &[copy_size(text.as_bytes())], 1))?;
    // The copy starts with a line end.
    let results: Vec<Value> = (2..)
        .zip(&rows)
        .map(|(line, (front, word, ..))| {
            let start = "    let url = \"".len() + front.len() + 1;
            json!({ "ruleId": rule, "locations": [{ "physicalLocation": {
                "artifactLocation": { "uri": "./n/0" },
                "region": { "startLine": line, "endLine": line, "startColumn": start, "endColumn": start + word.len() },
            } }] })
        })
        .collect();
    let run = &mut report["runs"][0];
    run["properties"]["repository_audit"]["repositories"][0]["stats"]["findings"] =
        json!(results.len());
    run["results"] = json!(results);
    project.answer("report.json", &report.to_string())?;
    project.answer("report.exit", "200")?;
    let lines: Vec<_> = (1..)
        .zip(&rows)
        .map(|(line, _)| ("src/url.rs", line))
        .collect();
    let outcome = project.scan(&added(&lines, &[]));
    let Outcome::Findings { locations, .. } = &outcome else {
        return Err(format!("{outcome:?}").into());
    };
    let told = |line| locations.iter().any(|one| one.line == Some(line));
    for (line, (front, word, after, is_told)) in (1..).zip(rows) {
        assert_eq!(told(line), is_told, "{front}{word}{after}");
    }
    Ok(())
}

/// The scanner names such a key only with the address of its service at most 15 lines away.
#[test]
fn a_key_that_stands_far_from_the_address_of_its_service_is_found() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-far-keys")?;
    let long = "aB3dE5gH7jK9mN1pQ3sT5vW7yZ9bC1dF3hJ5kL7nP9rS1tU3wX5zA7cE9gJ1lM3oQ5rT7uW9";
    let part = |length: usize| long.get(..length).unwrap_or_default();
    let supabase = format!("k = \"sb_secret_{}\"\n", part(31));
    let text = format!(
        "{supabase}k = \"AKCp{}\"\nk = \"cmVmd{}\"\nk = \"no key of a service stands on this line.\"\nk = \"sb_secret_short\"\n{}https://abcdefghijklmnopqrst.supabase.co\n{supabase}",
        part(69),
        part(59),
        "\n".repeat(20),
    );
    project.write("app.env", text.as_bytes())?;
    project.answer("report.json", KEYS)?;
    project.answer("report.exit", "200")?;
    let changed: Vec<_> = (1..=27).map(|line| ("app.env", line)).collect();
    let far = (1..=3).map(|line| at("app.env", Some(line), "hard-eng.service-key"));
    // One line gives one finding, by the name of the scanner.
    let near = at("app.env", Some(27), "betterleaks.supabase-project-api-key");
    assert_eq!(
        project.scan(&added(&changed, &[])),
        found(far.chain([near]).collect())
    );
    Ok(())
}

#[test]
fn a_long_line_with_many_addresses_is_read_in_seconds() -> Result<(), Box<dyn Error>> {
    const LIMIT: std::time::Duration = std::time::Duration::from_secs(20);
    for (name, one, wanted) in [
        ("links", "{\"url\":\"https://example.test/page\"},", None),
        (
            "databases",
            "postgres://app:p4sswQz@localhost,",
            Some("hard-eng.database-address"),
        ),
    ] {
        let project = Project::new(&format!("secrets-long-{name}"))?;
        let text = one.repeat(2_000_000 / one.len()) + "\n";
        project.write("app.json", text.as_bytes())?;
        project.answer(
            "report.json",
            &answer(&[], &[copy_size(text.as_bytes())], 1),
        )?;
        project.answer("report.exit", "0")?;
        let (told, heard) = std::sync::mpsc::channel();
        std::thread::spawn(move || told.send(project.scan(&added(&[("app.json", 1)], &[]))));
        let outcome = heard.recv_timeout(LIMIT).map_err(|_| name)?;
        let wanted: Vec<_> = wanted
            .map(|rule| at("app.json", Some(1), rule))
            .into_iter()
            .collect();
        assert_eq!(
            outcome,
            if wanted.is_empty() {
                Outcome::Pass
            } else {
                found(wanted)
            }
        );
    }
    Ok(())
}

#[test]
fn a_database_address_that_the_scanner_names_too_is_one_finding() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-database-twice")?;
    let line = DATABASE[0].replace("{p}", "p4sswQz");
    let text = format!("{line}\n{line}\n");
    project.write("app.env", text.as_bytes())?;
    let copies = [copy_size(text.as_bytes())];
    project.answer("report.json", &answer(&[("./n/0", 2)], &copies, 1))?;
    project.answer("report.exit", "200")?;
    assert_eq!(
        project.scan(&added(&[("app.env", 1), ("app.env", 2)], &[])),
        found(vec![
            at("app.env", Some(1), PAT),
            at("app.env", Some(2), "hard-eng.database-address"),
        ])
    );
    Ok(())
}

#[test]
fn a_key_store_file_is_found_by_its_name_also_in_a_packed_file() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-key-store")?;
    let store = b"0\x82\x01\x01".as_slice();
    let zip = zipped(&[("certs/a.pfx", store)])?;
    let tar = tarred(&[("a.p12", store)])?;
    let named = "hard-eng.pkcs12-file";
    for (name, content, sizes, copies) in [
        ("a.P12", store, vec![copy_size(store)], 1),
        ("a.pfx", store, vec![copy_size(store)], 1),
        ("a.zip", &zip, vec![copy_size(&zip), copy_size(store)], 0),
        ("a.tar", &tar, vec![copy_size(&tar), copy_size(store)], 0),
    ] {
        project.write(name, content)?;
        project.answer("report.json", &answer(&[], &sizes, copies))?;
        assert_eq!(
            project.scan(&added(&[], &[name])),
            found(vec![at(name, None, named)])
        );
    }
    project.write("p12", store)?;
    project.answer("report.json", &answer(&[], &[copy_size(store)], 1))?;
    assert_eq!(
        project.scan(&added(&[], &["p12", "gone.p12"])),
        Outcome::Pass
    );
    Ok(())
}

fn zipped(members: &[(&str, &[u8])]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in members {
        zip.start_file(*name, SimpleFileOptions::default())?;
        zip.write_all(content)?;
    }
    Ok(zip.finish()?.into_inner())
}

fn gzipped(content: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
    gzip.write_all(content)?;
    Ok(gzip.finish()?)
}

#[test]
fn a_zip_and_a_gzip_file_are_opened_at_each_depth() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-packed")?;
    let text = b"a = 1\n";
    let inner = gzipped(text)?;
    let outer = zipped(&[("node_modules/x.gz", &inner)])?;
    project.write("bundle.bin", &outer)?;
    let change = added(&[], &["bundle.bin"]);
    let sizes = [copy_size(&outer), copy_size(&inner), copy_size(text)];
    project.answer("report.json", &answer(&[("./n/2", 2)], &sizes, 0))?;
    project.answer("report.exit", "200")?;
    assert_eq!(
        project.scan(&change),
        found(vec![at("bundle.bin", None, PAT)])
    );
    assert_eq!(project.given("n/2")?, b"\na = 1\n");
    let args = String::from_utf8(project.given("args")?)?;
    assert!(!args.contains("./p"), "{args}");
    Ok(())
}

fn tarred(members: &[(&str, &[u8])]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut tar = tar::Builder::new(Vec::new());
    for (name, content) in members {
        let mut header = tar::Header::new_old();
        header.set_size(content.len() as u64);
        tar.append_data(&mut header, name, *content)?;
    }
    Ok(tar.into_inner()?)
}

const BEFORE: &[u8] = b"#!/bin/sh\nexit 0\n";

#[test]
fn a_packed_file_in_a_tar_or_behind_other_bytes_is_opened() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-hidden")?;
    let text = b"a = 1\n".as_slice();
    let gz = gzipped(text)?;
    let zip = zipped(&[("x.ts", text)])?;
    let tar = tarred(&[("x.gz", &gz)])?;
    let gap = [tar.as_slice(), &[0; 4096], &tarred(&[("y.gz", &gz)])?].concat();
    for (name, content, copies) in [
        ("a.tar", tar.clone(), vec![&tar, &gz]),
        ("a.tgz", gzipped(&tar)?, vec![&gzipped(&tar)?, &tar, &gz]),
        ("two.tar", gap.clone(), vec![&gap, &gz]),
        (
            "a.run",
            [BEFORE, &zip].concat(),
            vec![&[BEFORE, &zip].concat()],
        ),
        (
            "a.sh",
            [BEFORE, &gz].concat(),
            vec![&[BEFORE, &gz].concat()],
        ),
        (
            "a.bin",
            [zip.clone(), zipped(&[("y.ts", b"b\n")])?].concat(),
            vec![&[zip.clone(), zipped(&[("y.ts", b"b\n")])?].concat()],
        ),
    ] {
        project.write(name, &content)?;
        project.answer("report.json", "{}")?;
        project.scan(&added(&[], &[name]));
        for (number, copy) in copies.iter().enumerate() {
            let given = project.given(&format!("n/{number}"))?;
            assert_eq!(given.get(1..=copy.len()), Some(copy.as_slice()), "{name}");
        }
        let last = (0..9).filter_map(|number| project.given(&format!("n/{number}")).ok());
        assert!(
            last.into_iter().any(|copy| copy == b"\na = 1\n"),
            "{name}: the text is in no copy"
        );
        fs::remove_dir_all(project.root.join(".fake/n"))?;
        assert!(project.given("p").is_err(), "{name}");
    }
    Ok(())
}

fn packed_times(content: &[u8], times: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    (0..times).try_fold(content.to_vec(), |inner, _| gzipped(&inner))
}

#[test]
fn a_file_that_is_packed_eight_times_is_opened_to_its_text() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-deep")?;
    project.write("a.gz", &packed_times(b"a = 1\n", 8)?)?;
    project.answer("report.json", "{}")?;
    project.scan(&added(&[], &["a.gz"]));
    assert_eq!(project.given("n/8")?, b"\na = 1\n");
    Ok(())
}

#[test]
fn a_packed_file_counts_whole_also_when_its_changed_lines_are_known() -> Result<(), Box<dyn Error>>
{
    let project = Project::new("secrets-packed-lines")?;
    let zip = zipped(&[("a", b"a = 1\n")])?;
    project.write("a.bin", &zip)?;
    let sizes = [copy_size(&zip), copy_size(b"a = 1\n")];
    project.answer("report.json", &answer(&[("./n/1", 2)], &sizes, 0))?;
    project.answer("report.exit", "200")?;
    assert_eq!(
        project.scan(&added(&[("a.bin", 9)], &[])),
        found(vec![at("a.bin", None, PAT)])
    );
    Ok(())
}

#[test]
fn a_text_with_the_marks_of_a_packed_file_keeps_its_changed_lines() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-marks")?;
    let end = [b"one\nPK\x05\x06".as_slice(), &[0; 18], b"\ntwo\n"].concat();
    let gzip = b"one\n\x1f\x8b\x08\x00\ntwo\n".to_vec();
    for content in [end, gzip] {
        project.write("a.txt", &content)?;
        let size = [copy_size(&content)];
        project.answer("report.json", &answer(&[("./n/0", 2)], &size, 1))?;
        project.answer("report.exit", "200")?;
        assert_eq!(
            project.scan(&added(&[("a.txt", 1)], &[])),
            found(vec![at("a.txt", Some(1), PAT)])
        );
    }
    Ok(())
}

#[test]
fn a_file_that_unpacks_to_more_than_the_budget_is_named() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-budget")?;
    let half = vec![b'a'; 1 << 25];
    let mut zip = zipped(&[("a", &half), ("b", &half), ("c", b"c")])?;
    project.write("over.zip", &zip)?;
    let over = project.scan(&added(&[], &["over.zip"]));
    says(&over, "over.zip unpacks to more than");
    let two_layers = gzipped(&tarred(&[("a", &half)])?)?;
    project.write("layers.tgz", &two_layers)?;
    let layers = project.scan(&added(&[], &["layers.tgz"]));
    says(&layers, "64 MiB");
    says(&layers, "each layer counts");
    // With a broken last member the same file gets that far, so the first two are in the budget.
    let last = zip.windows(4).rposition(|four| four == b"PK\x03\x04");
    *zip.get_mut(last.ok_or("no header")?)
        .ok_or("no header byte")? = b'!';
    project.write("full.zip", &zip)?;
    let full = project.scan(&added(&[], &["full.zip"]));
    says(&full, "full.zip is a zip file that cannot be opened");
    Ok(())
}

#[test]
fn a_packed_file_that_the_program_cannot_open_is_named() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-closed")?;
    let mut cut = zipped(&[("a", b"a = 1\n")])?;
    cut.truncate(cut.len() - 8);
    let mut broken = zipped(&[("a", b"a = 1\n")])?;
    broken
        .iter_mut()
        .skip(12)
        .take(40)
        .for_each(|byte| *byte = b'!');
    let mut no_directory = zipped(&[("a", b"a = 1\n")])?;
    let directory = no_directory
        .windows(4)
        .position(|four| four == b"PK\x01\x02");
    no_directory
        .get_mut(directory.ok_or("no directory")?)
        .into_iter()
        .for_each(|byte| *byte = b'!');
    let mut cut_tar = tarred(&[("a", b"a = 1\n")])?;
    cut_tar.truncate(514);
    let mut header = tar::Header::new_ustar();
    header.set_size(0);
    let mut broken_tar = header.as_bytes().to_vec();
    broken_tar.resize(1536, 0);
    let mut cut_gzip = gzipped(b"a = 1\n")?;
    cut_gzip.truncate(12);
    for (name, content) in [
        ("a.bz2", b"BZh91AY&SY rest".to_vec()),
        ("a.xz", b"\xfd7zXZ\x00rest".to_vec()),
        ("a.zst", b"\x28\xb5\x2f\xfdrest".to_vec()),
        ("a.7z", b"7z\xbc\xaf\x27\x1crest".to_vec()),
        ("a.rar", b"Rar!\x1a\x07\x01\x00rest".to_vec()),
        ("a.tar", tarred(&[("a.bz2", b"BZh91AY&SY rest")])?),
        ("cut.tar", cut_tar),
        ("broken.tar", broken_tar),
        (
            "junk.tar",
            [tarred(&[("a", b"a")])?, vec![b'x'; 600]].concat(),
        ),
        ("cut.run", [BEFORE, &broken].concat()),
        ("lost.run", [BEFORE, &no_directory].concat()),
        ("cut.zip", cut),
        ("cut.gz", cut_gzip),
        ("deep.gz", packed_times(b"a", 9)?),
    ] {
        project.write(name, &content)?;
        says(&project.scan(&added(&[], &[name])), name);
    }
    assert!(project.given("args").is_err(), "the scanner started");
    Ok(())
}

#[test]
fn a_zip_file_that_holds_more_than_its_entries_is_named() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-zip-more")?;
    let zip = zipped(&[("one.env", b"a = 1\n"), ("two.env", b"b = 1\n")])?;
    let gz = gzipped(b"a = 1\n")?;
    let mut same_name = zip.clone();
    while let Some(at) = same_name.windows(7).position(|name| name == b"two.env") {
        same_name.splice(at..at + 7, *b"one.env");
    }
    for (name, content, why) in [
        (
            "behind.zip",
            [zip.as_slice(), &gz].concat(),
            "behind its end",
        ),
        (
            "behind.run",
            [BEFORE, zip.as_slice(), b"\n"].concat(),
            "behind its end",
        ),
        ("same.zip", same_name, "two members with one name"),
    ] {
        project.write(name, &content)?;
        let outcome = project.scan(&added(&[], &[name]));
        says(&outcome, name);
        says(&outcome, why);
    }
    assert!(project.given("args").is_err(), "the scanner started");
    Ok(())
}

#[test]
fn a_marked_utf16_file_is_read_as_its_text() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-utf16")?;
    let text = "a = 1\n";
    let units = |order: fn(u16) -> [u8; 2]| -> Vec<u8> {
        std::iter::once(0xfeff)
            .chain(text.encode_utf16())
            .flat_map(order)
            .collect()
    };
    for (name, content) in [
        ("little.env", units(u16::to_le_bytes)),
        ("big.env", units(u16::to_be_bytes)),
    ] {
        project.write(name, &content)?;
        project.answer(
            "report.json",
            &answer(&[], &[copy_size(text.as_bytes())], 1),
        )?;
        assert_eq!(project.scan(&added(&[], &[name])), Outcome::Pass, "{name}");
        assert_eq!(project.given("n/0")?, b"\na = 1\n", "{name}");
    }
    for (name, content) in [
        ("odd.env", vec![0xff, 0xfe, b'a', 0, b'b']),
        ("lone.env", vec![0xff, 0xfe, 0x00, 0xd8]),
        ("wide.env", vec![0xff, 0xfe, 0, 0, b'a', 0, 0, 0]),
        ("wide-big.env", vec![0, 0, 0xfe, 0xff, 0, 0, 0, b'a']),
    ] {
        project.write(name, &content)?;
        says(&project.scan(&added(&[], &[name])), name);
    }
    Ok(())
}

#[test]
fn text_with_a_zero_beside_each_character_is_also_read_without_the_zeros()
-> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-wide")?;
    let units = |order: fn(u16) -> [u8; 2]| -> Vec<u8> {
        "key = 1\n".encode_utf16().flat_map(order).collect()
    };
    let (little, big) = (units(u16::to_le_bytes), units(u16::to_be_bytes));
    let inside = [b"\x7fELF\0\0\x01\x02".as_slice(), &little, b"\0\0\x03\x04"].concat();
    let odd = [little.as_slice(), b"x"].concat();
    for (name, content, text) in [
        ("little.ts", little, "key = 1\n"),
        ("big.svg", big, "key = 1\n"),
        ("odd.ts", odd, "key = 1\nx"),
        (
            "program.bin",
            inside,
            "\x7fELF\n\x01\x02key = 1\n\n\x03\x04",
        ),
    ] {
        project.write(name, &content)?;
        let sizes = [copy_size(&content), copy_size(text.as_bytes())];
        project.answer("report.json", &answer(&[("./n/1", 2)], &sizes, 1))?;
        project.answer("report.exit", "200")?;
        assert_eq!(
            project.scan(&added(&[(name, 90)], &[])),
            found(vec![at(name, None, PAT)]),
            "{name}"
        );
        let copy = project.given("n/1")?;
        assert_eq!(copy.get(1..=text.len()), Some(text.as_bytes()), "{name}");
    }
    let plain = b"a\0b\0c\0\0text\0\0";
    project.write("plain.bin", plain)?;
    project.answer("report.json", &answer(&[], &[copy_size(plain)], 1))?;
    project.answer("report.exit", "0")?;
    assert_eq!(project.scan(&added(&[], &["plain.bin"])), Outcome::Pass);
    Ok(())
}

#[test]
fn a_change_with_no_file_content_starts_no_scanner() -> Result<(), Box<dyn Error>> {
    let root = scratch("secrets-nothing")?;
    std::os::unix::fs::symlink("elsewhere", root.join("link"))?;
    fs::write(root.join("file"), planted())?;
    std::os::unix::fs::symlink("file", root.join("link-to-file"))?;
    assert_eq!(
        scan(
            &root.join("no-scanner"),
            &root,
            (&added(&[], &["link", "link-to-file", "gone"]), None),
            TIME_LIMIT
        ),
        Outcome::Pass
    );
    Ok(())
}

#[test]
fn a_path_outside_the_project_is_not_copied() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-outside")?;
    let inner = project.root.join("src");
    project.write("x.ts", b"one\n")?;
    let change = added(&[("../x.ts", 1)], &[]);
    let outcome = scan(
        &project.root.join(".fake/scanner"),
        &inner,
        (&change, None),
        TIME_LIMIT,
    );
    says(&outcome, "../x.ts is not a path inside the project");
    Ok(())
}

/// The bytes of a file can be away only while the scan reads, and the state before and after is the same.
#[test]
fn only_the_bytes_of_the_judged_state_are_scanned() -> Result<(), Box<dyn Error>> {
    judged_bytes("sha1")?;
    judged_bytes("sha256")
}

fn judged_bytes(objects: &str) -> Result<(), Box<dyn Error>> {
    let project = Project::new(&format!("secrets-state-{objects}"))?;
    let run = |args: &[&str]| {
        let done = hard_eng::work::tool_command(Path::new("git"), &project.root)
            .args(args)
            .status()?;
        assert!(done.success(), "{args:?}");
        Ok::<_, Box<dyn Error>>(())
    };
    run(&["init", "-q", "--object-format", objects])?;
    let attributes =
        b"*.crlf text eol=crlf\n*.wide text working-tree-encoding=UTF-16LE-BOM\n.fake export-ignore\n";
    project.write(".gitattributes", attributes)?;
    project.write(".gitignore", b".fake\nignored.ts\n")?;
    let wide: Vec<u8> = "\u{feff}one\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let files: [(&str, &[u8]); 7] = [
        ("src/plain.ts", b"one\n"),
        ("src/Icon\r", b"one\n"),
        ("src/line\nend.ts", b"one\n"),
        ("src/ends.crlf", b"one\r\ntwo\r\n"),
        ("src/ends.wide", &wide),
        ("src/mixed.ts", b"one\r\ntwo\n"),
        ("ignored.ts", b"one\n"),
    ];
    for (path, content) in files {
        project.write(path, content)?;
    }
    let tree = hard_eng::git::TreeHasher::new(&project.root).hash()?;
    let judged_in = |root: &Path, path: &str| {
        scan(
            &project.root.join("no-scanner"),
            root,
            (&added(&[(path, 1)], &[]), Some(&tree)),
            TIME_LIMIT,
        )
    };
    let judged = |path: &str| judged_in(&project.root, path);
    // The scanner is absent, so a scan that begins says that.
    for (path, _) in files {
        says(&judged(path), "cannot start");
    }
    for (path, content) in files.iter().take(6) {
        project.write(path, &[content, b"key\n".as_slice()].concat())?;
        says(&judged(path), "changed while the secret check read it");
        project.write(path, content)?;
        says(&judged(path), "cannot start");
    }
    // Git stores this file through a filter of the person, which the check never runs.
    project.write(".gitattributes", b"*.held filter=held\n")?;
    project.write("src/logo.held", b"one\n")?;
    let file = fs::File::options()
        .write(true)
        .open(project.root.join("src/logo.held"))?;
    file.set_modified(SystemTime::now() - Duration::from_secs(10))?;
    run(&[
        "-c",
        "filter.held.clean=cat >/dev/null; echo stored",
        "add",
        ".",
    ])?;
    let stored = hard_eng::git::TreeHasher::new(&project.root).hash()?;
    let judged_stored = || {
        let added = added(&[("src/logo.held", 1)], &[]);
        let none = project.root.join("no-scanner");
        scan(&none, &project.root, (&added, Some(&stored)), TIME_LIMIT)
    };
    says(&judged_stored(), "cannot start");
    project.write("src/logo.held", b"key\n")?;
    says(&judged_stored(), "changed while the secret check read it");
    let inner = project.root.join("src");
    says(&judged_in(&inner, "plain.ts"), "cannot start");
    project.write("src/plain.ts", b"key\n")?;
    says(&judged_in(&inner, "plain.ts"), "changed while");
    Ok(())
}

#[test]
fn a_scanner_that_fails_or_is_absent_is_no_pass_and_its_text_is_not_repeated()
-> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-failed")?;
    project.write("src/app.ts", b"one\n")?;
    let change = added(&[("src/app.ts", 1)], &[]);
    says(&project.scan(&change), "expected SARIF");
    project.answer("report.exit", "1")?;
    project.answer("stderr", &planted())?;
    let failed = project.scan(&change);
    says(&failed, "exit code 1");
    assert!(!format!("{failed:?}").contains(&planted()));
    let absent = scan(
        &project.root.join("no-scanner"),
        &project.root,
        (&change, None),
        TIME_LIMIT,
    );
    says(&absent, "cannot start");
    says(
        &project.scan(&added(&[("src/gone.ts", 1)], &[])),
        "src/gone.ts",
    );
    Ok(())
}

/// Compiles the rules as Kingfisher 2.25.0 does: only into a folder that is closed to others, and
/// not below one that is open.
const STRICT_SCANNER: &str = r#"#!/bin/bash
[ "$1" = rules ] && { printf '[{"id":"betterleaks.generic-api-key","pattern":"key","confidence":"low","visible":true}]'; exit; }
for arg in "$@"; do
    case "$arg" in --rule-cache-dir=*) folder=${arg#*=} ;; esac
done
at=$folder
while :; do
    mode=$(ls -ld "$at" | cut -c 1-10)
    case "$mode" in ?????w????|????????w?) [[ $mode = *[tT] && $at != "$folder" ]] || exit 0 ;; esac
    [ "$at" = / ] && break
    at=$(dirname "$at")
done
umask 077
echo rules > "$folder/one.vscdb"
"#;

#[test]
fn rules_are_compiled_and_used_also_below_a_folder_that_a_group_may_write()
-> Result<(), Box<dyn Error>> {
    let set = |path: &Path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode));
    for (mode, is_direct) in [
        (0o755, true),
        (0o775, false),
        (0o757, false),
        (0o1777, true),
    ] {
        let root = fs::canonicalize(scratch(&format!("secrets-rule-folder-{mode:o}"))?)?;
        let scanner = root.join("scanner");
        program_file(&scanner, STRICT_SCANNER)?;
        set(&root, 0o700)?;
        let (data, temp) = (root.join("share/hard-eng"), root.join("temp"));
        // The folder of this checkout can be open to a group too.
        let is_closed = rule_cache::folder(&root.join("closed"), &root)?.ends_with("closed");
        for folder in [&data, &temp] {
            fs::create_dir_all(folder)?;
        }
        set(&temp, 0o700)?;
        set(&root.join("share"), mode)?;
        compile_rules(&scanner, &data)?;
        let kept = rules_folder(&data, &scanner);
        assert_eq!(fs::read(kept.join("one.vscdb"))?, b"rules\n", "{mode:o}");
        let used = rule_cache::folder(&kept, &temp)?;
        assert_eq!(used == kept, is_direct && is_closed, "{mode:o}");
        // The second scan of one run takes the same folder.
        assert_eq!(rule_cache::folder(&kept, &temp)?, used);
        let rules = fs::metadata(used.join("one.vscdb"))?;
        assert_eq!(rules.mode() & 0o777, 0o600, "{mode:o}");
        assert_eq!(fs::metadata(&used)?.mode() & 0o022, 0, "{mode:o}");
    }
    Ok(())
}

#[test]
fn a_scan_in_an_open_folder_keeps_the_rules_that_it_compiled() -> Result<(), Box<dyn Error>> {
    let root = fs::canonicalize(scratch("secrets-kept-rules")?)?;
    let set = |path: &Path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode));
    let kept = root.join("kept");
    fs::create_dir(&kept)?;
    set(&kept, 0o775)?;
    let mut given = Vec::new();
    // The second one is made again, because the scanner refuses a file that others may write.
    for (at, mode) in [0o600, 0o666, 0o600].into_iter().enumerate() {
        let temp = root.join(format!("temp-{at}"));
        fs::create_dir(&temp)?;
        rule_cache::with_rules(&kept, &temp, |folder| {
            let rules = folder.join("one.vscdb");
            given.push(rules.exists());
            if !rules.exists() {
                fs::write(&rules, "rules").map_err(|error| error.to_string())?;
                set(&rules, mode).map_err(|error| error.to_string())?;
            }
            Ok(())
        })?;
        if at == 0 {
            set(&kept.join("one.vscdb"), 0o666)?;
        }
    }
    assert_eq!(given, [false, false, false]);
    let temp = root.join("temp-last");
    fs::create_dir(&temp)?;
    let has = |folder: &Path| Ok(folder.join("one.vscdb").exists());
    assert!(rule_cache::with_rules(&kept, &temp, has)?);
    Ok(())
}

/// The test itself starts again with the umask of many Linux systems, because a umask holds for the
/// whole program.
#[test]
fn with_an_open_umask_the_own_folders_are_closed_and_an_open_one_above_is_named()
-> Result<(), Box<dyn Error>> {
    const ROOT: &str = "HARD_ENG_TEST_OPEN_UMASK";
    const TEST: &str =
        "secrets::with_an_open_umask_the_own_folders_are_closed_and_an_open_one_above_is_named";
    let set = |path: &Path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode));
    let mode = |path: &Path| fs::metadata(path).map(|found| found.mode() & 0o777);
    let Some(root) = std::env::var_os(ROOT).map(PathBuf::from) else {
        let root = hard_eng::git::temp_dir().join(format!("open-umask-{}", std::process::id()));
        fs::create_dir(&root)?;
        set(&root, 0o700)?;
        let root = fs::canonicalize(root)?;
        let temp = root.join("temp");
        fs::create_dir(&temp)?;
        set(&temp, 0o775)?;
        let out = std::process::Command::new("sh")
            .args(["-c", "umask 002; exec \"$0\" --exact \"$1\""])
            .arg(std::env::current_exe()?)
            .arg(TEST)
            .env(ROOT, &root)
            .env("TMPDIR", &temp)
            .output()?;
        fs::remove_dir_all(&root)?;
        let said = String::from_utf8(out.stdout)?;
        assert!(out.status.success() && said.contains("1 passed"), "{said}");
        return Ok(());
    };
    let scanner = root.join("scanner");
    program_file(&scanner, STRICT_SCANNER)?;
    let own = |data: &Path| {
        let kept = rules_folder(data, &scanner);
        [data.to_owned(), data.join("secret-rules"), kept]
    };

    let data = root.join("new home/share/hard-eng");
    compile_rules(&scanner, &data)?;
    for folder in [root.join("new home"), root.join("new home/share")]
        .iter()
        .chain(&own(&data))
    {
        assert_eq!(mode(folder)?, 0o755, "{}", hard_eng::git::shown(folder));
    }

    // An earlier version left its folders open, and a file there can be of anybody.
    let data = root.join("old/hard-eng");
    let folders = own(&data);
    fs::create_dir_all(&folders[2])?;
    set(&root.join("old"), 0o755)?;
    let planted = folders[2].join("planted.vscdb");
    fs::write(&planted, "")?;
    set(&planted, 0o666)?;
    let (aim, link) = (root.join("aim"), folders[2].join("first-rules"));
    fs::write(&aim, "")?;
    std::os::unix::fs::symlink(&aim, &link)?;
    for folder in &folders {
        assert_eq!(mode(folder)?, 0o775);
    }
    compile_rules(&scanner, &data)?;
    for folder in &folders {
        assert_eq!(mode(folder)?, 0o755, "{}", hard_eng::git::shown(folder));
    }
    assert!(!planted.exists());
    assert!(!link.is_symlink(), "a link gives the rules");

    // A link in the place of the folder: what lies behind it is not of this program.
    let behind = root.join("behind");
    fs::create_dir(&behind)?;
    let text = behind.join("text.vscdb");
    fs::write(&text, "")?;
    set(&text, 0o664)?;
    fs::remove_dir_all(&folders[2])?;
    std::os::unix::fs::symlink(&behind, &folders[2])?;
    compile_rules(&scanner, &data)?;
    assert!(text.exists() && !folders[2].is_symlink());

    let above = root.join("it's open");
    fs::create_dir_all(above.join("share"))?;
    set(&above.join("share"), 0o755)?;
    let data = above.join("share/hard-eng");
    let Err(why) = compile_rules(&scanner, &data) else {
        return Err("no rules, and no error".into());
    };
    let named = hard_eng::git::shell_word(&above);
    let command = format!("Next step: run `chmod go-w {named}`, and then");
    assert!(why.contains(&command), "{why}");
    assert!(!why.contains("TMPDIR"), "{why}");
    assert_eq!(mode(&above)?, 0o775);
    set(&above, 0o755)?;
    Ok(compile_rules(&scanner, &data)?)
}

#[test]
fn rules_that_no_folder_can_hold_name_the_way_out() -> Result<(), Box<dyn Error>> {
    let root = scratch("secrets-no-rule-folder")?;
    let scanner = root.join("scanner");
    program_file(&scanner, &STRICT_SCANNER.replace("echo rules >", "true"))?;
    let Err(why) = compile_rules(&scanner, &root) else {
        return Err("no rules, and no error".into());
    };
    assert!(
        why.contains("left no compiled rules in ") && why.contains("Next step: "),
        "{why}"
    );
    Ok(())
}
