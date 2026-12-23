mod scratch;

use hard_eng::packages::{Advisory, Checked, Package, advisories, lock, read_advisories};
use scratch::scratch;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

const FOUND: &str = include_str!("fixtures/supply-chain/advisories-found.json");
const OFFLINE: &str = include_str!("fixtures/supply-chain/advisories-offline.json");
const STAND_IN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/supply-chain/stand-in-tool"
);

fn entry(key: &str, name: &str, version: &str) -> String {
    format!("\"{key}\": [\"{name}@{version}\", \"\", {{}}, \"sha512-{name}-{version}\"],")
}

fn lock_of(entries: &[String]) -> String {
    format!(
        "{{\n \"lockfileVersion\": 2,\n \"workspaces\": {{ \"\": {{}}, }},\n \"packages\": {{\n{}\n }}\n}}\n",
        entries.join("\n")
    )
}

fn recorded_lock() -> String {
    lock_of(&[
        "\"@rec/own\": [\"@rec/own@workspace:packages/own\"],".to_owned(),
        entry("bad", "minimist", "1.2.0"),
        entry("flatmap-stream", "flatmap-stream", "0.1.1"),
        entry("wrappy", "wrappy", "1.0.1"),
    ])
}

fn package(name: &str, version: &str) -> Package {
    Package {
        name: name.to_owned(),
        version: version.to_owned(),
        integrity: format!("sha512-{name}-{version}"),
    }
}

fn advisory(package: &str, version: &str, id: &str, severity: &str) -> Advisory {
    Advisory {
        package: package.to_owned(),
        version: version.to_owned(),
        id: id.to_owned(),
        severity: severity.to_owned(),
    }
}

fn says<T: std::fmt::Debug>(checked: &Checked<T>, needle: &str) {
    assert!(
        checked.unproved.iter().any(|why| why.contains(needle)),
        "{checked:?} does not say {needle}"
    );
    assert!(!checked.passed());
}

struct Project {
    root: PathBuf,
}

impl Project {
    fn new(name: &str) -> Result<Project, Box<dyn Error>> {
        let root = scratch(name)?;
        fs::create_dir_all(root.join(".fake"))?;
        Ok(Project { root })
    }

    fn write(&self, path: &str, text: &str) -> Result<(), Box<dyn Error>> {
        Ok(fs::write(self.root.join(path), text)?)
    }

    fn said(&self, name: &str) -> Result<String, Box<dyn Error>> {
        Ok(fs::read_to_string(self.root.join(".fake").join(name))?)
    }

    fn advisories(&self) -> Checked<Advisory> {
        advisories(Path::new(STAND_IN), &self.root)
    }
}

#[test]
fn a_lock_names_published_packages_own_code_and_other_sources() -> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-lock")?;
    fs::create_dir_all(project.root.join("local"))?;
    let text = lock_of(&[
        entry("a", "@scope/a", "1.0.0"),
        entry("alias", "real", "2.0.0-rc.1"),
        "\"own\": [\"own@workspace:packages/own\"],".to_owned(),
        "\"top\": [\"top@root:\", {}],".to_owned(),
        "\"local\": [\"local@file:local\", {}],".to_owned(),
        "\"away\": [\"away@file:../away\", {}],".to_owned(),
        "\"tar\": [\"tar@./vendor/tar-1.0.0.tgz\", {}, \"sha512-x\"],".to_owned(),
        "\"web\": [\"web@https://example.invalid/web.tgz\", {}, \"sha512-x\"],".to_owned(),
        "\"git\": [\"git@github:owner/git#abc1234\", {}, \"owner-git-abc1234\"],".to_owned(),
    ]);
    let read = lock(&project.root, &text)?;
    assert_eq!(
        read.published,
        BTreeSet::from([package("@scope/a", "1.0.0"), package("real", "2.0.0-rc.1")])
    );
    let other: Vec<&str> = read.other.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(other, ["away", "git", "tar", "web"]);
    Ok(())
}

#[test]
fn a_lock_that_the_program_does_not_understand_is_refused() -> Result<(), Box<dyn Error>> {
    let root = scratch("packages-bad-lock")?;
    for (text, needle) in [
        ("{", "bun.lock"),
        (r#"{"packages": {}}"#, "version"),
        (r#"{"lockfileVersion": 9, "packages": {}}"#, "version"),
        (r#"{"lockfileVersion": 2}"#, "packages"),
        (
            r#"{"lockfileVersion": 2, "packages": {"a": "a@1.0.0"}}"#,
            "the entry a",
        ),
        (
            r#"{"lockfileVersion": 2, "packages": {"a": []}}"#,
            "the entry a",
        ),
        (
            r#"{"lockfileVersion": 2, "packages": {"a": ["a"]}}"#,
            "the entry a",
        ),
    ] {
        let refused = lock(&root, text).err();
        assert!(
            refused.as_deref().is_some_and(|why| why.contains(needle)),
            "{text}: {refused:?}"
        );
    }
    Ok(())
}

#[test]
fn each_advisory_names_package_version_id_and_severity() -> Result<(), Box<dyn Error>> {
    let root = scratch("packages-found")?;
    let checked = read_advisories(FOUND, Some(1), &lock(&root, &recorded_lock())?);
    assert_eq!(checked.unproved, Vec::<String>::new());
    assert_eq!(
        checked.found,
        [
            advisory("flatmap-stream", "0.1.1", "GHSA-9x64-5r7x-2q53", "CRITICAL"),
            advisory("flatmap-stream", "0.1.1", "GHSA-mh6f-8j2x-4483", "CRITICAL"),
            advisory(
                "flatmap-stream",
                "0.1.1",
                "MAL-2025-20690",
                "malicious package"
            ),
            advisory("minimist", "1.2.0", "GHSA-vh95-rmgr-6w4m", "MODERATE"),
            advisory("minimist", "1.2.0", "GHSA-xvch-5gv4-984h", "CRITICAL"),
        ]
    );
    assert_eq!(
        checked.found.first().map(ToString::to_string).as_deref(),
        Some("flatmap-stream@0.1.1: GHSA-9x64-5r7x-2q53 (CRITICAL)")
    );
    Ok(())
}

fn clean() -> Result<Value, Box<dyn Error>> {
    let mut report: Value = serde_json::from_str(FOUND)?;
    for package in report["results"][0]["packages"]
        .as_array_mut()
        .into_iter()
        .flatten()
    {
        if let Some(fields) = package.as_object_mut() {
            fields.remove("vulnerabilities");
            fields.remove("groups");
        }
    }
    Ok(report)
}

#[test]
fn a_report_of_every_package_with_no_advisory_passes() -> Result<(), Box<dyn Error>> {
    let root = scratch("packages-clean")?;
    let lock = lock(&root, &recorded_lock())?;
    let checked = read_advisories(&clean()?.to_string(), Some(0), &lock);
    assert!(checked.passed(), "{checked:?}");
    Ok(())
}

#[test]
fn a_report_that_does_not_cover_the_lock_is_no_pass() -> Result<(), Box<dyn Error>> {
    let root = scratch("packages-short")?;
    let lock = lock(&root, &recorded_lock())?;
    let mut short = clean()?;
    short["results"][0]["packages"]
        .as_array_mut()
        .into_iter()
        .for_each(|list| list.retain(|one| one["package"]["name"] != "wrappy"));
    says(
        &read_advisories(&short.to_string(), Some(0), &lock),
        "1 of 3 packages: wrappy@1.0.1",
    );
    let mut other = clean()?;
    other["results"][0]["packages"][3]["package"]["version"] = json!("1.0.2");
    says(
        &read_advisories(&other.to_string(), Some(0), &lock),
        "wrappy@1.0.1",
    );
    says(
        &read_advisories(r#"{"results": []}"#, Some(0), &lock),
        "3 of 3 packages",
    );
    Ok(())
}

#[test]
fn a_failed_network_or_a_broken_report_is_no_pass() -> Result<(), Box<dyn Error>> {
    let root = scratch("packages-offline")?;
    let lock = lock(&root, &recorded_lock())?;
    says(&read_advisories(OFFLINE, Some(127), &lock), "exit code 127");
    says(&read_advisories("", Some(128), &lock), "exit code 128");
    says(&read_advisories(OFFLINE, None, &lock), "no exit code");
    says(&read_advisories("<html>", Some(0), &lock), "expected JSON");
    says(&read_advisories("{}", Some(0), &lock), "expected JSON");
    says(
        &read_advisories(&clean()?.to_string(), Some(1), &lock),
        "disagree",
    );
    let found = read_advisories(FOUND, Some(0), &lock);
    says(&found, "disagree");
    assert_eq!(found.found.len(), 5);
    Ok(())
}

#[test]
fn the_scan_reads_the_lock_with_no_setting_of_the_project() -> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-scan")?;
    project.write("bun.lock", &recorded_lock())?;
    project.write("osv-scanner.toml", "[[PackageOverrides]]\nignore = true\n")?;
    project.write(".fake/report.json", FOUND)?;
    project.write(".fake/report.exit", "1")?;
    let checked = project.advisories();
    assert_eq!((checked.found.len(), checked.unproved.len()), (5, 0));
    let args = project.said("args")?;
    assert_eq!(
        args.lines().collect::<Vec<_>>(),
        [
            "scan",
            "source",
            "--config=/dev/null",
            "--lockfile=bun.lock",
            "--format=json",
            "--all-packages",
        ]
    );
    Ok(())
}

#[test]
fn a_package_from_outside_a_registry_is_not_proved() -> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-outside")?;
    project.write(
        "bun.lock",
        &lock_of(&["\"git\": [\"git@github:owner/git#abc1234\", {}, \"x\"],".to_owned()]),
    )?;
    let checked = advisories(&project.root.join("no-scanner"), &project.root);
    says(&checked, "git@github:owner/git#abc1234");
    assert_eq!(checked.unproved.len(), 1);
    Ok(())
}

#[test]
fn a_project_with_no_readable_lock_is_no_pass() -> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-no-lock")?;
    assert!(project.advisories().passed());
    project.write("package.json", r#"{"name": "a", "dependencies": {}}"#)?;
    assert!(project.advisories().passed());
    project.write("package.json", r#"{"devDependencies": {"b": "1.0.0"}}"#)?;
    says(&project.advisories(), "there is no bun.lock");
    project.write("package.json", r#"{"workspaces": ["packages/*"]}"#)?;
    says(&project.advisories(), "there is no bun.lock");
    project.write("bun.lockb", "")?;
    says(&project.advisories(), "bun.lockb");
    Ok(())
}

#[test]
fn a_scanner_that_is_absent_is_no_pass() -> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-absent")?;
    project.write("bun.lock", &recorded_lock())?;
    says(
        &advisories(&project.root.join("no-scanner"), &project.root),
        "cannot start",
    );
    Ok(())
}
