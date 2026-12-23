mod scratch;

use hard_eng::git::{Added, AddedLine};
use hard_eng::report::{Location, Outcome};
use hard_eng::secrets::{File, read, scan};
use scratch::scratch;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

const FOUND: &str = include_str!("fixtures/supply-chain/secrets-found.json");
const STAND_IN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/supply-chain/stand-in-tool"
);
const APP_BYTES: u64 = 93;
const KEY_BYTES: u64 = 334;

fn planted() -> String {
    ["AK", "IA", "Q7ZT3MNV5XWJ2KPR"].concat()
}

fn changed(path: &str, size: u64, lines: &[u32]) -> File {
    File {
        path: path.to_owned(),
        size,
        added: Some(lines.iter().copied().collect()),
    }
}

fn files(app: &[u32], key: &[u32]) -> Vec<File> {
    vec![
        changed("src/app.ts", APP_BYTES, app),
        changed("src/key.pem", KEY_BYTES, key),
    ]
}

fn at(file: &str, line: Option<u32>, rule: &str) -> Location {
    Location {
        file: file.to_owned(),
        line,
        rule: Some(rule.to_owned()),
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

#[test]
fn a_secret_on_a_changed_line_is_named_by_file_line_and_rule() {
    assert_eq!(
        read(FOUND, Some(10), &files(&[3], &[])),
        found(vec![at("src/app.ts", Some(3), "aws-access-token")])
    );
}

#[test]
fn secrets_on_unchanged_lines_are_not_findings_of_this_change() {
    assert_eq!(read(FOUND, Some(10), &files(&[2], &[])), Outcome::Pass);
}

#[test]
fn a_secret_of_several_lines_counts_when_one_of_them_changed() {
    assert_eq!(
        read(FOUND, Some(10), &files(&[], &[4, 5])),
        found(vec![at("src/key.pem", Some(4), "private-key")])
    );
}

#[test]
fn a_file_with_no_line_information_keeps_every_finding() {
    let mut whole = files(&[2], &[]);
    for file in &mut whole {
        file.added = None;
    }
    assert_eq!(
        read(FOUND, Some(10), &whole),
        found(vec![
            at("src/app.ts", None, "aws-access-token"),
            at("src/key.pem", None, "private-key"),
        ])
    );
}

#[test]
fn a_finding_inside_an_archive_is_named_by_the_archive() -> Result<(), Box<dyn Error>> {
    let inside = report(|report| {
        report["findings"][0]["location"]["path"] = json!("./src/app.ts!inner/a.env");
    })?;
    let mut whole = files(&[], &[]);
    for file in &mut whole {
        file.added = None;
    }
    assert_eq!(
        read(&inside, Some(10), &whole),
        found(vec![
            at("src/app.ts", None, "aws-access-token"),
            at("src/key.pem", None, "private-key"),
        ])
    );
    Ok(())
}

#[test]
fn a_report_with_no_finding_and_every_byte_read_passes() -> Result<(), Box<dyn Error>> {
    let clean = report(|report| {
        report["findings"] = json!([]);
        report["scan"]["num_findings"] = json!(0);
    })?;
    assert_eq!(read(&clean, Some(0), &files(&[1], &[1])), Outcome::Pass);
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
    let clean = report(|report| {
        report["findings"] = json!([]);
        report["scan"]["num_findings"] = json!(0);
    })?;
    not_proved(&clean, Some(1), &all, "exit code 1");
    not_proved(&clean, None, &all, "no exit code");
    not_proved(&clean, Some(10), &all, "disagree");
    not_proved(FOUND, Some(0), &all, "disagree");
    not_proved("", Some(0), &all, "expected JSON");
    not_proved(&clean.replace('}', ""), Some(0), &all, "expected JSON");
    let other = report(|report| report["schema_version"] = json!("2"))?;
    not_proved(&other, Some(10), &all, "schema");
    let stopped = report(|report| report["scan"]["state"] = json!("partial"))?;
    not_proved(&stopped, Some(10), &all, "did not complete");
    let miscounted = report(|report| report["scan"]["num_findings"] = json!(4))?;
    not_proved(&miscounted, Some(10), &all, "count");
    let short = report(|report| report["scan"]["bytes_scanned"] = json!(APP_BYTES))?;
    not_proved(&short, Some(10), &all, "93 of 427 bytes");
    not_proved(
        FOUND,
        Some(10),
        &[changed("src/app.ts", 427, &[1])],
        "not given",
    );
    Ok(())
}

#[test]
fn the_secret_is_in_no_outcome() -> Result<(), Box<dyn Error>> {
    let secret = planted();
    let leaky = report(|report| {
        for finding in report["findings"].as_array_mut().into_iter().flatten() {
            finding["match"]["value"] = json!(secret);
            finding["match"]["full"] = json!(format!("key = {secret}"));
            finding["description"] = json!(secret);
        }
    })?;
    let outcome = read(&leaky, Some(10), &files(&[1, 3], &[1]));
    assert!(matches!(outcome, Outcome::Findings { count: 3, .. }));
    assert!(!format!("{outcome:?}").contains(&secret));

    let wrong_type = report(|report| report["scan"]["bytes_scanned"] = json!(secret))?;
    let outcome = read(&wrong_type, Some(10), &files(&[3], &[]));
    assert!(matches!(outcome, Outcome::Invalid(_)));
    assert!(!format!("{outcome:?}").contains(&secret));
    Ok(())
}

#[test]
fn a_path_that_the_scanner_redacted_is_still_reported() -> Result<(), Box<dyn Error>> {
    let one = [changed("src/password.ts", APP_BYTES + KEY_BYTES, &[3])];
    let only = report(|report| {
        for finding in report["findings"].as_array_mut().into_iter().flatten() {
            finding["location"]["path"] = json!("./src/REDACTED.ts");
        }
    })?;
    assert_eq!(
        read(&only, Some(10), &one),
        found(vec![
            at("src/password.ts", Some(3), "aws-access-token"),
            at("src/password.ts", Some(3), "private-key"),
        ])
    );
    let two = [
        changed("src/password.ts", APP_BYTES, &[3]),
        changed("src/passwd.ts", KEY_BYTES, &[]),
    ];
    assert_eq!(
        read(&only, Some(10), &two),
        found(vec![
            at("src/REDACTED.ts", Some(1), "aws-access-token"),
            at("src/REDACTED.ts", Some(1), "private-key"),
            at("src/REDACTED.ts", Some(3), "aws-access-token"),
        ])
    );
    Ok(())
}

struct Project {
    root: PathBuf,
}

impl Project {
    fn new(name: &str) -> Result<Project, Box<dyn Error>> {
        let root = scratch(name)?;
        fs::create_dir_all(root.join("src"))?;
        fs::create_dir_all(root.join(".fake"))?;
        let secret = planted();
        fs::write(
            root.join("src/app.ts"),
            format!("const old = \"{secret}\";\nexport const one = 1;\nconst id = \"{secret}\";\n"),
        )?;
        let project = Project { root };
        project.answer(
            "config.toml",
            "title = \"stand-in\"\nprefilter = '''\nmatchesAny(attributes[\"path\"], [`bun\\.lock$`])\n'''\nfilter = 'false'\n",
        )?;
        project.answer("report.exit", "10")?;
        project.answer(
            "report.json",
            &report(|report| {
                let findings = report["findings"].as_array_mut();
                findings.into_iter().for_each(|list| list.truncate(2));
                report["scan"]["num_findings"] = json!(2);
                report["scan"]["bytes_scanned"] = json!(APP_BYTES);
            })?,
        )?;
        Ok(project)
    }

    fn answer(&self, name: &str, text: &str) -> Result<(), Box<dyn Error>> {
        Ok(fs::write(self.root.join(".fake").join(name), text)?)
    }

    fn said(&self, name: &str) -> Result<String, Box<dyn Error>> {
        Ok(fs::read_to_string(self.root.join(".fake").join(name))?)
    }

    fn scan(&self, added: &Added) -> Outcome {
        scan(Path::new(STAND_IN), &self.root, added)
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

#[test]
fn the_scan_uses_the_programs_settings_and_no_skipped_paths() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-start")?;
    assert_eq!(
        project.scan(&added(&[("src/app.ts", 3)], &[])),
        found(vec![at("src/app.ts", Some(3), "aws-access-token")])
    );
    assert_eq!(
        project.said("used-config")?,
        "title = \"stand-in\"\n\nfilter = 'false'\n"
    );
    let args = project.said("args")?;
    let args: BTreeSet<&str> = args.lines().collect();
    for flag in [
        "filesystem",
        "--redact",
        "--validate=false",
        "--no-allow-signatures",
        "--exit-code=10",
        "--max-archive-depth=0",
        "./src/app.ts",
    ] {
        assert!(args.contains(flag), "{flag} is missing from {args:?}");
    }
    assert!(!project.said("env")?.contains("BETTERLEAKS"));
    Ok(())
}

#[test]
fn a_binary_file_gets_its_own_run_with_archives_opened() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-binary")?;
    fs::write(project.root.join("logo.bin"), [0xff, 0x00, 0x01])?;
    let whole = report(|report| {
        report["findings"] = json!([report["findings"][0].clone()]);
        report["findings"][0]["location"]["path"] = json!("./logo.bin");
        report["scan"]["num_findings"] = json!(1);
    })?;
    project.answer("whole.json", &whole)?;
    project.answer("whole.exit", "10")?;
    assert_eq!(
        project.scan(&added(&[("src/app.ts", 3)], &["logo.bin"])),
        found(vec![
            at("logo.bin", None, "aws-access-token"),
            at("src/app.ts", Some(3), "aws-access-token"),
        ])
    );
    project.answer("whole.exit", "2")?;
    assert!(matches!(
        project.scan(&added(&[("src/app.ts", 3)], &["logo.bin"])),
        Outcome::Invalid(_)
    ));
    Ok(())
}

#[test]
fn a_change_with_no_file_content_starts_no_scanner() -> Result<(), Box<dyn Error>> {
    let root = scratch("secrets-nothing")?;
    std::os::unix::fs::symlink("elsewhere", root.join("link"))?;
    assert_eq!(
        scan(
            &root.join("no-scanner"),
            &root,
            &added(&[], &["link", "gone"])
        ),
        Outcome::Pass
    );
    Ok(())
}

#[test]
fn a_scanner_that_fails_or_is_absent_is_no_pass_and_its_text_is_not_repeated()
-> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-failed")?;
    let change = added(&[("src/app.ts", 3)], &[]);
    project.answer("report.exit", "1")?;
    project.answer("stderr", &planted())?;
    let failed = project.scan(&change);
    assert!(
        matches!(&failed, Outcome::Invalid(why) if why.contains("exit code 1")),
        "{failed:?}"
    );
    assert!(!format!("{failed:?}").contains(&planted()));
    let absent = scan(&project.root.join("no-scanner"), &project.root, &change);
    assert!(
        matches!(&absent, Outcome::Invalid(why) if why.contains("cannot start")),
        "{absent:?}"
    );
    Ok(())
}

#[test]
fn text_that_the_scanner_cannot_read_is_named() -> Result<(), Box<dyn Error>> {
    let project = Project::new("secrets-utf16")?;
    fs::write(project.root.join("wide.env"), [0xff, 0xfe, b'a', 0x00])?;
    let outcome = project.scan(&added(&[], &["wide.env"]));
    assert!(
        matches!(&outcome, Outcome::Invalid(why) if why.contains("wide.env") && why.contains("UTF-16")),
        "{outcome:?}"
    );
    Ok(())
}
