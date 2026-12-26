mod scratch;

use hard_eng::packages::{
    Advisory, Checked, LIST_AGE_LIMIT, List, Package, RELEASE_AGE_FLOOR, ReleaseAge, Scanner,
    Young, advisories, base_lock, lock, read_advisories, read_release, refresh, release_age, young,
};
use hard_eng::work::{tool_command, unique};
use scratch::scratch;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FOUND: &str = include_str!("fixtures/supply-chain/advisories-found.json");
const NO_LIST: &str = include_str!("fixtures/supply-chain/advisories-no-list.json");
const STAND_IN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/supply-chain/stand-in-tool"
);
const PUBLISHED: &str = "2018-04-09T01:10:45.796Z";
const PUBLISHED_SECONDS: u64 = 1_523_236_245;
const DAY: u64 = 86_400;
const NOW: u64 = 1_798_000_000;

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

fn published(id: &str) -> Option<&'static str> {
    let report: &'static str = FOUND;
    let entry = report
        .split("\"id\": \"")
        .find(|part| part.starts_with(id))?;
    let time = entry.split("\"published\": \"").nth(1)?;
    time.split('"').next()
}

fn advisory(package: &str, version: &str, id: &str, severity: &str) -> Advisory {
    Advisory {
        package: package.to_owned(),
        version: version.to_owned(),
        id: id.to_owned(),
        severity: severity.to_owned(),
        fixed: package == "minimist",
        release: match id {
            "GHSA-vh95-rmgr-6w4m" => Some("1.2.3".to_owned()),
            "GHSA-xvch-5gv4-984h" => Some("1.2.6".to_owned()),
            _ => None,
        },
        malware: package == "flatmap-stream",
        published: published(id).map(str::to_owned),
    }
}

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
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
        std::os::unix::fs::symlink(STAND_IN, root.join(".fake/scanner"))?;
        Ok(Project { root })
    }

    fn write(&self, path: &str, text: &str) -> Result<(), Box<dyn Error>> {
        Ok(fs::write(self.root.join(path), text)?)
    }

    fn said(&self, name: &str) -> Result<String, Box<dyn Error>> {
        Ok(fs::read_to_string(self.root.join(".fake").join(name))?)
    }

    fn program(&self) -> PathBuf {
        self.root.join(".fake/scanner")
    }

    fn list(&self) -> PathBuf {
        self.root.join("list")
    }

    /// What the stand-in gives for a list download: the file, and then a report that names the
    /// known bad package.
    fn serve(&self, file: &str) -> Result<(), Box<dyn Error>> {
        self.write(".fake/all.zip", file)?;
        self.write(".fake/download.json", "{}")?;
        self.write(".fake/download.exit", "1")?;
        self.write(".fake/elsewhere.json", FOUND)?;
        self.write(".fake/elsewhere.exit", "1")
    }

    fn refresh(&self, now: u64) -> Result<(), Box<dyn Error>> {
        let program = self.program();
        let scanner = Scanner {
            program: &program,
            list: &self.list(),
        };
        Ok(refresh(&scanner, List::Npm, at(now))?)
    }

    fn scanned(&self, now: u64) -> Result<Checked<Advisory>, Box<dyn Error>> {
        let program = self.program();
        let scanner = Scanner {
            program: &program,
            list: &self.list(),
        };
        Ok(advisories(&scanner, &self.root, at(now)))
    }

    fn advisories(&self) -> Result<Checked<Advisory>, Box<dyn Error>> {
        self.serve("the list")?;
        self.refresh(NOW)?;
        for log in ["args", "env"] {
            fs::remove_file(self.root.join(".fake").join(log))?;
        }
        self.scanned(NOW)
    }

    fn young(&self, base: Option<&str>, now: SystemTime) -> Checked<Young> {
        let (program, list) = (self.program(), self.list());
        let scanner = Scanner {
            program: &program,
            list: &list,
        };
        young(Path::new(STAND_IN), &scanner, &self.root, base, now)
    }
}

#[test]
fn a_lock_names_published_packages_own_code_and_other_sources() -> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-lock")?;
    let root = project.root.join("app");
    fs::create_dir_all(root.join("local"))?;
    fs::create_dir_all(project.root.join("away"))?;
    fs::write(root.join("packed.tgz"), "")?;
    let text = lock_of(&[
        entry("a", "@scope/a", "1.0.0"),
        entry("alias", "real", "2.0.0-rc.1"),
        "\"own\": [\"own@workspace:packages/own\"],".to_owned(),
        "\"top\": [\"top@root:\", {}],".to_owned(),
        "\"local\": [\"local@file:local\", {}],".to_owned(),
        "\"away\": [\"away@file:../away\", {}],".to_owned(),
        "\"gone\": [\"gone@file:gone\", {}],".to_owned(),
        "\"packed\": [\"packed@file:packed.tgz\", {}],".to_owned(),
        "\"tar\": [\"tar@./vendor/tar-1.0.0.tgz\", {}, \"sha512-x\"],".to_owned(),
        "\"web\": [\"web@https://example.invalid/web.tgz\", {}, \"sha512-x\"],".to_owned(),
        "\"git\": [\"git@github:owner/git#abc1234\", {}, \"owner-git-abc1234\"],".to_owned(),
    ]);
    let read = lock(&root, &text)?;
    assert_eq!(
        read.published,
        BTreeSet::from([package("@scope/a", "1.0.0"), package("real", "2.0.0-rc.1")])
    );
    let other: Vec<&str> = read.other.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(other, ["away", "git", "gone", "packed", "tar", "web"]);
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
        (
            r#"{"lockfileVersion": 2, "packages": {"a": ["--a@1.0.0", "", {}, "sha512-a"]}}"#,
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
fn each_advisory_names_package_version_id_severity_and_the_release_that_fixes_it()
-> Result<(), Box<dyn Error>> {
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
    let shown: Vec<String> = checked.found.iter().map(ToString::to_string).collect();
    assert_eq!(
        [shown.first(), shown.last()].map(|line| line.map(String::as_str)),
        [
            Some(
                "flatmap-stream@0.1.1: GHSA-9x64-5r7x-2q53 (CRITICAL), the advisory names no fixed release that the program can read"
            ),
            Some("minimist@1.2.0: GHSA-xvch-5gv4-984h (CRITICAL), fixed in 1.2.6"),
        ]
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
    let mut elsewhere = clean()?;
    elsewhere["results"][0]["packages"][3]["package"]["ecosystem"] = json!("PyPI");
    says(
        &read_advisories(&elsewhere.to_string(), Some(0), &lock),
        "wrappy@1.0.1",
    );
    says(
        &read_advisories(r#"{"results": []}"#, Some(0), &lock),
        "3 of 3 packages",
    );
    Ok(())
}

#[test]
fn a_failed_scan_or_a_broken_report_is_no_pass() -> Result<(), Box<dyn Error>> {
    let root = scratch("packages-offline")?;
    let lock = lock(&root, &recorded_lock())?;
    says(&read_advisories(NO_LIST, Some(127), &lock), "exit code 127");
    says(&read_advisories("", Some(128), &lock), "exit code 128");
    says(&read_advisories(NO_LIST, None, &lock), "no exit code");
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
fn the_scan_is_offline_and_reads_the_local_list_and_no_setting_of_the_project()
-> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-scan")?;
    project.write("bun.lock", &recorded_lock())?;
    project.write("osv-scanner.toml", "[[PackageOverrides]]\nignore = true\n")?;
    project.write(".fake/report.json", FOUND)?;
    project.write(".fake/report.exit", "1")?;
    let checked = project.advisories()?;
    assert_eq!((checked.found.len(), checked.unproved.len()), (5, 0));
    let args = project.said("args")?;
    assert_eq!(
        args.lines().collect::<Vec<_>>(),
        [
            "scan",
            "source",
            "--offline",
            "--config=/dev/null",
            "--lockfile=bun.lock",
            "--format=json",
            "--all-packages",
        ]
    );
    let list = project.list();
    let list = list.to_str().ok_or("not UTF-8")?;
    assert_eq!(project.said("env")?, format!("{list} none\n"));
    Ok(())
}

#[test]
fn a_download_sends_only_the_known_bad_package_and_proves_the_stored_list()
-> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-refresh")?;
    project.write("bun.lock", &recorded_lock())?;
    project.serve("the list")?;
    project.refresh(NOW)?;
    let sent = lock(&project.root, &project.said("download.lock")?)?;
    let sent: Vec<&str> = sent.published.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(sent, ["flatmap-stream"]);
    let args = project.said("args")?;
    assert_eq!(
        args.lines().collect::<Vec<_>>(),
        [
            "scan",
            "source",
            "--offline-vulnerabilities",
            "--download-offline-databases",
            "--no-resolve",
            "--config=/dev/null",
            "--lockfile=bun.lock",
            "--format=json",
            "--all-packages",
            "scan",
            "source",
            "--offline",
            "--config=/dev/null",
            "--lockfile=bun.lock",
            "--format=json",
            "--all-packages",
        ]
    );
    assert_eq!(
        fs::read_to_string(project.list().join("osv-scalibr/npm/all.zip"))?,
        "the list"
    );
    let left: Vec<_> = fs::read_dir(project.list())?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<Result<_, _>>()?;
    assert_eq!(left.len(), 2, "{left:?}");
    Ok(())
}

#[test]
fn a_download_that_a_killed_run_left_is_removed() -> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-refresh-left")?;
    project.serve("the list")?;
    let made = |run: u32| project.list().join(format!("new-{run}-{}", unique()));
    let killed = made(1);
    fs::create_dir_all(killed.join("osv-scalibr"))?;
    let other = project.list().join("new-1");
    fs::create_dir(&other)?;
    let live = made(2);
    fs::create_dir_all(&live)?;
    let held = fs::File::open(&live)?;
    held.try_lock()?;
    project.refresh(NOW)?;
    assert!(!killed.exists(), "a download of a killed run is left");
    assert!(other.exists(), "a folder that no run made is gone");
    assert!(live.exists(), "a download that goes on is gone");
    Ok(())
}

#[test]
fn a_download_that_does_not_prove_its_list_keeps_the_old_one() -> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-refresh-failed")?;
    project.write("bun.lock", &recorded_lock())?;
    project.serve("the old list")?;
    project.refresh(NOW)?;
    let refused = |needle: &str| {
        let why = project.refresh(NOW + DAY).err().map(|why| why.to_string());
        assert!(
            why.as_deref().is_some_and(|why| why.contains(needle)),
            "{why:?} does not say {needle}"
        );
    };
    project.write(".fake/all.zip", "the new list")?;
    project.write(".fake/download.exit", "127")?;
    refused("exit code 127");
    project.write(".fake/download.exit", "1")?;
    project.write(".fake/elsewhere.json", &clean()?.to_string())?;
    project.write(".fake/elsewhere.exit", "0")?;
    refused("does not name the known bad package");
    project.write(".fake/elsewhere.json", NO_LIST)?;
    project.write(".fake/elsewhere.exit", "127")?;
    refused("does not name the known bad package");
    project.write(".fake/elsewhere.json", FOUND)?;
    project.write(".fake/elsewhere.exit", "0")?;
    refused("does not name the known bad package");
    project.serve("the new list")?;
    fs::remove_file(project.root.join(".fake/all.zip"))?;
    refused("stored no list");
    assert_eq!(
        fs::read_to_string(project.list().join("osv-scalibr/npm/all.zip"))?,
        "the old list"
    );
    let old = project.scanned(NOW + DAY + 1)?;
    says(&old, "86401 seconds old");
    Ok(())
}

#[test]
fn a_list_that_is_missing_damaged_old_or_from_later_is_not_proved() -> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-list")?;
    project.write("bun.lock", &recorded_lock())?;
    project.write(".fake/report.json", &clean()?.to_string())?;
    says(&project.scanned(NOW)?, "no local advisory list");
    assert!(project.said("args").is_err(), "the scanner started");

    project.serve("the list")?;
    project.refresh(NOW)?;
    assert_eq!(LIST_AGE_LIMIT, DAY);
    let last = project.scanned(NOW + DAY)?;
    assert!(last.passed(), "{last:?}");
    says(&project.scanned(NOW + DAY + 1)?, "86401 seconds old");
    says(&project.scanned(NOW - 1)?, "later than the clock");

    project.write("list/osv-scalibr/npm/all.zip", "the lisT")?;
    says(&project.scanned(NOW)?, "damaged");
    fs::remove_file(project.list().join("osv-scalibr/npm/all.zip"))?;
    says(&project.scanned(NOW)?, "no local advisory list");
    project.refresh(NOW)?;
    project.write("list/npm.json", "{")?;
    says(&project.scanned(NOW)?, "no local advisory list");
    Ok(())
}

#[test]
fn a_package_from_outside_a_registry_is_not_proved() -> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-outside")?;
    project.write(
        "bun.lock",
        &lock_of(&["\"git\": [\"git@github:owner/git#abc1234\", {}, \"x\"],".to_owned()]),
    )?;
    let checked = project.scanned(NOW)?;
    says(&checked, "git@github:owner/git#abc1234");
    assert_eq!(checked.unproved.len(), 1);
    Ok(())
}

#[test]
fn a_project_with_no_readable_lock_is_no_pass() -> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-no-lock")?;
    assert!(project.scanned(NOW)?.passed());
    project.write("package.json", r#"{"name": "a", "dependencies": {}}"#)?;
    assert!(project.scanned(NOW)?.passed());
    project.write("package.json", r#"{"devDependencies": {"b": "1.0.0"}}"#)?;
    says(&project.scanned(NOW)?, "there is no bun.lock");
    says(&project.young(None, UNIX_EPOCH), "there is no bun.lock");
    project.write("package.json", r#"{"workspaces": ["packages/*"]}"#)?;
    says(&project.scanned(NOW)?, "there is no bun.lock");
    project.write("bun.lockb", "")?;
    says(&project.scanned(NOW)?, "bun.lockb");
    Ok(())
}

#[test]
fn a_scanner_that_is_absent_is_no_pass() -> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-absent")?;
    project.write("bun.lock", &recorded_lock())?;
    project.serve("the list")?;
    project.refresh(NOW)?;
    let scanner = Scanner {
        program: &project.root.join("no-scanner"),
        list: &project.list(),
    };
    says(
        &advisories(&scanner, &project.root, at(NOW)),
        "cannot start",
    );
    assert!(refresh(&scanner, List::Npm, at(NOW)).is_err());
    Ok(())
}

#[test]
fn the_release_age_is_the_projects_own_setting() -> Result<(), Box<dyn Error>> {
    let age = |seconds: u64, excludes: &[&str]| ReleaseAge {
        seconds,
        excludes: excludes.iter().map(|one| (*one).to_owned()).collect(),
    };
    assert_eq!(
        release_age("[install]\nminimumReleaseAge = 259200\n")?,
        Some(age(259_200, &[]))
    );
    assert_eq!(
        release_age(
            "install.minimumReleaseAge = 1.5\ninstall.minimumReleaseAgeExcludes = [\"a\"]\n"
        )?,
        Some(age(2, &["a"]))
    );
    assert_eq!(release_age("[install]\nexact = true\n")?, None);
    assert_eq!(release_age("[test]\n")?, None);
    for refused in [
        "[install]\nminimumReleaseAge = \"3d\"\n",
        "[install]\nminimumReleaseAge = -1\n",
        "[install]\nminimumReleaseAge = inf\n",
        "[install]\nminimumReleaseAge = 1\nminimumReleaseAgeExcludes = \"a\"\n",
        "[install",
    ] {
        assert!(release_age(refused).is_err(), "{refused}");
    }
    Ok(())
}

#[test]
fn a_package_is_excluded_in_the_forms_that_bun_reads() {
    let age = ReleaseAge {
        seconds: 1,
        excludes: [
            "all",
            "@s/all",
            "one@1.0.0",
            "@s/two@1.0.0 || 1.0.1",
            "range@^1.0.0",
        ]
        .map(str::to_owned)
        .to_vec(),
    };
    for (name, version) in [
        ("all", "9.0.0"),
        ("@s/all", "1.0.0"),
        ("one", "1.0.0"),
        ("@s/two", "1.0.1"),
    ] {
        assert!(age.excludes_version(name, version), "{name}@{version}");
    }
    for (name, version) in [
        ("al", "1.0.0"),
        ("one", "1.0.1"),
        ("@s/two", "2.0.0"),
        ("range", "1.0.0"),
        ("@s", "1.0.0"),
    ] {
        assert!(!age.excludes_version(name, version), "{name}@{version}");
    }
}

fn info(name: &str, version: &str, published: &str) -> String {
    json!({
        "name": name,
        "version": version,
        "dist": { "integrity": format!("sha512-{name}-{version}") },
        "time": { "created": "2001-01-01T00:00:00.000Z", version: published },
    })
    .to_string()
}

fn after(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(PUBLISHED_SECONDS + seconds)
}

#[test]
fn a_version_younger_than_the_setting_is_named_and_an_older_one_passes()
-> Result<(), Box<dyn Error>> {
    let pad = package("left-pad", "1.3.0");
    let report = info("left-pad", "1.3.0", PUBLISHED);
    let read = |now: u64| read_release(&report, Some(0), &pad, 3 * DAY, after(now));
    assert_eq!(read(3 * DAY)?, None);
    let young = read(3 * DAY - 1)?.ok_or("not young")?;
    assert_eq!((young.age, young.required), (3 * DAY - 1, 3 * DAY));
    assert_eq!(
        young.to_string(),
        format!(
            "left-pad@1.3.0: published {PUBLISHED}, 2 days and 23 hours ago; the check asks for 3 days. Next step: wait 1 minute, or take an older version."
        )
    );
    for (age, required, said) in [
        (
            0,
            3 * DAY,
            "0 minutes ago; the check asks for 3 days. Next step: wait 3 days,",
        ),
        (
            59 * 60,
            7 * DAY,
            "59 minutes ago; the check asks for 7 days. Next step: wait 7 days,",
        ),
        (
            DAY + 1,
            3 * DAY,
            " 1 day ago; the check asks for 3 days. Next step: wait 2 days,",
        ),
        (
            3 * DAY - 2 * 3600,
            3 * DAY,
            "2 days and 22 hours ago; the check asks for 3 days. Next step: wait 2 hours,",
        ),
        (
            3 * DAY,
            3 * DAY + 5400,
            " 3 days ago; the check asks for 3 days and 1 hour. Next step: wait 2 hours,",
        ),
    ] {
        let young =
            read_release(&report, Some(0), &pad, required, after(age))?.ok_or("not young")?;
        assert!(young.to_string().contains(said), "{young}");
    }
    // A time that is still to come is waited for too.
    let before = UNIX_EPOCH + Duration::from_secs(PUBLISHED_SECONDS - 10 * DAY);
    let early = read_release(&report, Some(0), &pad, 3 * DAY, before)?.ok_or("not young")?;
    assert!(early.to_string().contains("wait 13 days,"), "{early}");
    let offset = info("left-pad", "1.3.0", "2018-04-09T03:10:45+02:00");
    assert_eq!(
        read_release(&offset, Some(0), &pad, 10, after(9))?.map(|young| young.age),
        Some(9)
    );
    let leap = info("left-pad", "1.3.0", "2000-03-01T00:00:00Z");
    let march = UNIX_EPOCH + Duration::from_secs(951_868_800 + 5);
    assert_eq!(
        read_release(&leap, Some(0), &pad, 10, march)?.map(|young| young.age),
        Some(5)
    );
    assert_eq!(
        read_release(&report, Some(0), &pad, 10, UNIX_EPOCH)?.map(|young| young.age),
        Some(0)
    );
    Ok(())
}

#[test]
fn a_publish_time_that_is_not_known_is_no_pass() {
    let pad = package("left-pad", "1.3.0");
    let good = info("left-pad", "1.3.0", PUBLISHED);
    for (report, exit, needle) in [
        (good.clone(), Some(1), "no answer"),
        (good.clone(), None, "no answer"),
        (String::new(), Some(0), "expected JSON"),
        ("{}".to_owned(), Some(0), "expected JSON"),
        (
            info("right-pad", "1.3.0", PUBLISHED),
            Some(0),
            "another package",
        ),
        (
            info("left-pad", "1.3.1", PUBLISHED),
            Some(0),
            "another package",
        ),
        (
            info("left-pad", "1.3.0", "yesterday"),
            Some(0),
            "no publish time",
        ),
        (
            info("left-pad", "1.3.0", "2018-04-09"),
            Some(0),
            "no publish time",
        ),
        (
            good.replace("\"1.3.0\":", "\"1.2.0\":"),
            Some(0),
            "no publish time",
        ),
        (
            good.replace("sha512-left-pad", "sha512-other"),
            Some(0),
            "integrity",
        ),
    ] {
        let refused = read_release(&report, exit, &pad, 1, after(100)).err();
        assert!(
            refused.as_deref().is_some_and(|why| why.contains(needle)),
            "{report}: {refused:?}"
        );
    }
}

fn aged(name: &str) -> Result<Project, Box<dyn Error>> {
    let project = Project::new(name)?;
    project.write(
        "bunfig.toml",
        "[install]\nminimumReleaseAge = 259200\nminimumReleaseAgeExcludes = [\"trusted\"]\n",
    )?;
    project.write(
        "bun.lock",
        &lock_of(&[
            entry("kept", "kept", "1.0.0"),
            entry("moved", "moved", "2.0.0"),
            entry("@s/new", "@s/new", "1.0.0"),
            entry("trusted", "trusted", "1.0.0"),
        ]),
    )?;
    project.write(
        ".fake/@s_new@1.0.0.json",
        &info("@s/new", "1.0.0", PUBLISHED),
    )?;
    project.write(".fake/moved@2.0.0.json", &info("moved", "2.0.0", PUBLISHED))?;
    let trusted = info("trusted", "1.0.0", PUBLISHED);
    project.write(".fake/trusted@1.0.0.json", &trusted)?;
    Ok(project)
}

fn base() -> String {
    lock_of(&[
        entry("kept", "kept", "1.0.0"),
        entry("moved", "moved", "1.0.0"),
    ])
}

#[test]
fn only_added_and_updated_packages_are_held_to_the_age() -> Result<(), Box<dyn Error>> {
    let project = aged("packages-age")?;
    let old = project.young(Some(&base()), after(3 * DAY));
    assert!(old.passed(), "{old:?}");
    let args = project.said("args")?;
    assert_eq!(
        args.lines().collect::<Vec<_>>(),
        [
            "info",
            "@s/new@1.0.0",
            "--json",
            "info",
            "moved@2.0.0",
            "--json",
            "info",
            "trusted@1.0.0",
            "--json"
        ]
    );
    let young = project.young(Some(&base()), after(DAY));
    let names: Vec<&str> = young.found.iter().map(|one| one.package.as_str()).collect();
    assert_eq!(names, ["@s/new", "moved", "trusted"]);
    says(&young, "no local advisory list");
    assert_eq!(young.unproved.len(), 1);
    Ok(())
}

#[test]
fn a_registry_that_gives_no_answer_is_no_pass() -> Result<(), Box<dyn Error>> {
    let project = aged("packages-age-offline")?;
    project.write(".fake/moved@2.0.0.exit", "1")?;
    let checked = project.young(Some(&base()), after(3 * DAY));
    says(&checked, "moved@2.0.0");
    assert_eq!(checked.unproved.len(), 1);
    Ok(())
}

#[test]
fn a_change_with_no_new_package_needs_no_setting_and_no_registry() -> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-age-same")?;
    project.write("bun.lock", &base())?;
    let scanner = Scanner {
        program: &project.root.join("no-scanner"),
        list: &project.list(),
    };
    let same = young(
        &project.root.join("no-bun"),
        &scanner,
        &project.root,
        Some(&base()),
        UNIX_EPOCH,
    );
    assert!(same.passed(), "{same:?}");
    Ok(())
}

fn held(checked: &Checked<Young>) -> Vec<(&str, u64)> {
    checked
        .found
        .iter()
        .map(|one| (one.package.as_str(), one.required))
        .collect()
}

#[test]
fn a_project_with_no_setting_is_held_to_three_days() -> Result<(), Box<dyn Error>> {
    let project = aged("packages-age-unset")?;
    fs::remove_file(project.root.join("bunfig.toml"))?;
    assert_eq!(RELEASE_AGE_FLOOR, 3 * DAY);
    let three_days = [
        ("@s/new", 3 * DAY),
        ("moved", 3 * DAY),
        ("trusted", 3 * DAY),
    ];
    for settings in [None, Some("[install]\nexact = true\n")] {
        if let Some(settings) = settings {
            project.write("bunfig.toml", settings)?;
        }
        let young = project.young(Some(&base()), after(3 * DAY - 1));
        assert_eq!(held(&young), three_days, "{settings:?}");
        let old = project.young(Some(&base()), after(3 * DAY));
        assert!(old.passed(), "{old:?}");
    }
    project.write("bunfig.toml", "[install]\nminimumReleaseAge = \"3d\"\n")?;
    says(
        &project.young(Some(&base()), after(DAY)),
        "number of seconds",
    );
    Ok(())
}

#[test]
fn a_setting_can_ask_for_more_than_three_days_and_never_for_less() -> Result<(), Box<dyn Error>> {
    let project = aged("packages-age-floor")?;
    let settings = |seconds: u64| {
        project.write(
            "bunfig.toml",
            &format!(
                "[install]\nminimumReleaseAge = {seconds}\nminimumReleaseAgeExcludes = [\"trusted\"]\n"
            ),
        )
    };
    settings(60)?;
    let young = project.young(Some(&base()), after(DAY));
    assert_eq!(
        held(&young),
        [
            ("@s/new", 3 * DAY),
            ("moved", 3 * DAY),
            ("trusted", 3 * DAY)
        ]
    );
    settings(7 * DAY)?;
    let young = project.young(Some(&base()), after(3 * DAY));
    assert_eq!(held(&young), [("@s/new", 7 * DAY), ("moved", 7 * DAY)]);
    let old = project.young(Some(&base()), after(7 * DAY));
    assert!(old.passed(), "{old:?}");
    Ok(())
}

#[test]
fn a_new_source_outside_a_registry_has_no_publish_time() -> Result<(), Box<dyn Error>> {
    let project = aged("packages-age-git")?;
    let outside = "\"git\": [\"git@github:owner/git#abc1234\", {}, \"x\"],".to_owned();
    project.write("bun.lock", &lock_of(std::slice::from_ref(&outside)))?;
    says(
        &project.young(None, after(DAY)),
        "git@github:owner/git#abc1234",
    );
    let kept = project.young(Some(&lock_of(&[outside])), after(DAY));
    assert!(kept.passed(), "{kept:?}");
    let excluded = "\"trusted\": [\"trusted@git+ssh://example.invalid/t#abc\", {}, \"x\"],";
    project.write("bun.lock", &lock_of(&[excluded.to_owned()]))?;
    says(&project.young(None, after(DAY)), "trusted@git+ssh");
    Ok(())
}

#[test]
fn a_base_lock_that_cannot_be_read_holds_every_package_to_the_age() -> Result<(), Box<dyn Error>> {
    let project = aged("packages-age-bad-base")?;
    project.write(".fake/kept@1.0.0.json", &info("kept", "1.0.0", PUBLISHED))?;
    let checked = project.young(Some("not a lock"), after(DAY));
    assert_eq!(checked.found.len(), 4, "{checked:?}");
    Ok(())
}

const OUTSIDE: &str = "\"git\": [\"git@github:owner/git#abc1234\", {}, \"x\"],";

/// The recorded lock as the base, and a head that updates one of its packages.
fn update(name: &str, key: &str, package: &str, version: &str) -> Result<Project, Box<dyn Error>> {
    let project = Project::new(name)?;
    let mut entries = vec![
        entry("bad", "minimist", "1.2.0"),
        entry("flatmap-stream", "flatmap-stream", "0.1.1"),
        entry("wrappy", "wrappy", "1.0.1"),
        OUTSIDE.to_owned(),
    ];
    for one in entries
        .iter_mut()
        .filter(|one| one.starts_with(&format!("\"{key}\"")))
    {
        *one = entry(key, package, version);
    }
    project.write("bun.lock", &lock_of(&entries))?;
    project.write(
        &format!(".fake/{package}@{version}.json"),
        &info(package, version, PUBLISHED),
    )?;
    project.serve("the list")?;
    project.refresh(PUBLISHED_SECONDS + DAY)?;
    let mut head = serde_json::from_str::<Value>(FOUND)?;
    let fixed = report_of(&mut head, package).ok_or("not in the report")?;
    fixed["package"]["version"] = json!(version);
    forget(fixed);
    project.head_report(&head)?;
    Ok(project)
}

fn report_of<'a>(report: &'a mut Value, package: &str) -> Option<&'a mut Value> {
    report["results"][0]["packages"]
        .as_array_mut()?
        .iter_mut()
        .find(|one| one["package"]["name"] == package)
}

fn forget(scanned: &mut Value) {
    if let Some(fields) = scanned.as_object_mut() {
        fields.remove("vulnerabilities");
        fields.remove("groups");
    }
}

fn old_base() -> String {
    let base = recorded_lock();
    base.replace("\n }\n}", &format!("\n{OUTSIDE}\n }}\n}}"))
}

impl Project {
    fn head_report(&self, report: &Value) -> Result<(), Box<dyn Error>> {
        self.write(".fake/report.json", &report.to_string())?;
        self.write(".fake/report.exit", "1")
    }

    fn base_report(&self, report: &Value) -> Result<(), Box<dyn Error>> {
        self.write(".fake/elsewhere.json", &report.to_string())
    }

    fn updated(&self) -> Checked<Young> {
        self.young(Some(&old_base()), after(DAY))
    }
}

fn stays_young(project: &Project, case: &str) {
    let checked = project.updated();
    assert_eq!(checked.found.len(), 1, "{case}: {checked:?}");
    assert!(checked.unproved.is_empty(), "{case}: {checked:?}");
}

/// The recorded report with a change to each affected range of the advisories of minimist.
fn ranges(change: impl Fn(&mut Value)) -> Result<Value, Box<dyn Error>> {
    let mut report = serde_json::from_str::<Value>(FOUND)?;
    let minimist = report_of(&mut report, "minimist").ok_or("no minimist")?;
    for advisory in minimist["vulnerabilities"]
        .as_array_mut()
        .into_iter()
        .flatten()
    {
        for affected in advisory["affected"].as_array_mut().into_iter().flatten() {
            for range in affected["ranges"].as_array_mut().into_iter().flatten() {
                change(range);
            }
        }
    }
    Ok(report)
}

#[test]
fn a_young_version_that_leaves_a_known_fault_behind_passes() -> Result<(), Box<dyn Error>> {
    let project = update("packages-fix", "bad", "minimist", "1.2.8")?;
    let checked = project.updated();
    assert!(checked.passed(), "{checked:?}");
    project.base_report(&ranges(|range| {
        range["events"] = json!([{ "introduced": "0" }, { "last_affected": "1.2.5" }]);
    })?)?;
    let checked = project.updated();
    assert!(checked.passed(), "{checked:?}");
    Ok(())
}

#[test]
fn a_range_of_commits_beside_the_one_of_versions_hides_no_repair() -> Result<(), Box<dyn Error>> {
    let root = scratch("packages-commits")?;
    let commits = json!({ "type": "GIT", "repo": "https://git.example/a",
        "events": [{ "introduced": "0" }, { "fixed": "7efb22a518e53b06f5b02a1038a88bd6290c2846" }] });
    let mut report: Value = serde_json::from_str(FOUND)?;
    let minimist = report_of(&mut report, "minimist").ok_or("no minimist")?;
    for advisory in minimist["vulnerabilities"]
        .as_array_mut()
        .into_iter()
        .flatten()
    {
        for affected in advisory["affected"].as_array_mut().into_iter().flatten() {
            if let Some(ranges) = affected["ranges"].as_array_mut() {
                ranges.push(commits.clone());
            }
        }
    }
    let lock = lock(&root, &recorded_lock())?;
    let checked = read_advisories(&report.to_string(), Some(1), &lock);
    let shown = checked.found.last().map(ToString::to_string);
    let wanted = "minimist@1.2.0: GHSA-xvch-5gv4-984h (CRITICAL), fixed in 1.2.6";
    assert_eq!(shown.as_deref(), Some(wanted));
    Ok(())
}

/// The recorded report with one more advisory for minimist.
fn with_advisory(advisory: &Value) -> Result<Value, Box<dyn Error>> {
    let mut report: Value = serde_json::from_str(FOUND)?;
    report_of(&mut report, "minimist").ok_or("no minimist")?["vulnerabilities"]
        .as_array_mut()
        .ok_or("no advisories")?
        .push(advisory.clone());
    Ok(report)
}

#[test]
fn a_young_version_passes_only_when_each_version_that_it_replaces_was_faulty()
-> Result<(), Box<dyn Error>> {
    let project = Project::new("packages-fix-several")?;
    project.serve("the list")?;
    project.refresh(PUBLISHED_SECONDS + DAY)?;
    let fault = report_of(&mut serde_json::from_str(FOUND)?, "minimist")
        .ok_or("no minimist")?
        .clone();
    let parts = |id: &'static str| id.split_once('@').unwrap_or_default();
    let side = |versions: &[(&'static str, bool)]| {
        let entries: Vec<String> = versions
            .iter()
            .map(|(id, _)| entry(id, parts(id).0, parts(id).1))
            .collect();
        let packages: Vec<Value> = versions
            .iter()
            .map(|(id, is_faulty)| {
                let (name, version) = parts(id);
                let mut one = fault.clone();
                one["package"]["name"] = json!(name);
                one["package"]["version"] = json!(version);
                if !is_faulty {
                    forget(&mut one);
                }
                one
            })
            .collect();
        let is_faulty = versions.iter().any(|(_, is_faulty)| *is_faulty);
        let report = json!({ "results": [{ "packages": packages }] });
        (lock_of(&entries), report.to_string(), u8::from(is_faulty))
    };
    let young = |base: &[(&'static str, bool)], head: &[(&'static str, bool)]| {
        let (base, report, exit) = side(base);
        project.write(".fake/elsewhere.json", &report)?;
        project.write(".fake/elsewhere.exit", &exit.to_string())?;
        for (id, _) in head {
            let published = info(parts(id).0, parts(id).1, PUBLISHED);
            project.write(&format!(".fake/{id}.json"), &published)?;
        }
        let (head, report, exit) = side(head);
        project.write("bun.lock", &head)?;
        project.write(".fake/report.json", &report)?;
        project.write(".fake/report.exit", &exit.to_string())?;
        let base = base.replace("sha512-moved", "sha512-before");
        let checked = project.young(Some(&base), after(DAY));
        assert!(checked.unproved.is_empty(), "{checked:?}");
        let found = checked.found.into_iter();
        let found = found.map(|one| format!("{}@{}", one.package, one.version));
        Ok::<Vec<String>, Box<dyn Error>>(found.collect())
    };
    let (faulty, clean) = (("minimist@1.2.0", true), ("minimist@1.2.8", false));
    let none: [&str; 0] = [];
    assert_eq!(young(&[faulty], &[("minimist@1.9.0", false)])?, none);
    assert_eq!(
        young(&[faulty, clean], &[("minimist@1.9.0", false)])?,
        ["minimist@1.9.0"]
    );
    assert_eq!(
        young(&[faulty, clean], &[clean, ("minimist@1.9.0", false)])?,
        none
    );
    assert_eq!(
        young(
            &[faulty, ("minimist@0.2.0", true)],
            &[("minimist@1.9.0", false)]
        )?,
        none
    );
    assert_eq!(
        young(
            &[faulty],
            &[("minimist@1.9.0", false), ("minimist@9.9.9", false)]
        )?,
        ["minimist@1.9.0", "minimist@9.9.9"],
        "one fault does not free two versions"
    );
    assert_eq!(
        young(
            &[faulty, ("minimist@0.2.0", true)],
            &[("minimist@0.2.4", false), ("minimist@1.9.0", false)]
        )?,
        none
    );
    let kept = ("wrappy@1.2.0", false);
    let new = ("minimist@1.9.0", false);
    assert_eq!(
        young(&[faulty, clean], &[faulty, new])?,
        ["minimist@1.9.0"],
        "the fault of a version that stays does not count"
    );
    assert_eq!(
        young(&[faulty, kept], &[faulty, ("wrappy@1.9.0", false)])?,
        ["wrappy@1.9.0"],
        "the fault of another package with the same version does not count"
    );
    assert_eq!(young(&[faulty, kept], &[kept, new])?, none);
    assert_eq!(
        young(&[faulty], &[new, ("fresh@1.0.0", false)])?,
        ["fresh@1.0.0"],
        "a package that replaces nothing stays young"
    );
    let moved = ("moved@1.0.0", false);
    assert_eq!(
        young(&[faulty, moved], &[new, moved])?,
        ["moved@1.0.0"],
        "a version with a new integrity replaces no version"
    );
    Ok(())
}

#[test]
fn a_young_version_with_no_proof_of_a_fix_stays_young() -> Result<(), Box<dyn Error>> {
    let project = update("packages-no-fix", "bad", "minimist", "1.2.8")?;
    let base: Value = serde_json::from_str(FOUND)?;

    let mut same = base.clone();
    let kept = report_of(&mut same, "minimist").ok_or("no minimist")?;
    kept["package"]["version"] = json!("1.2.8");
    project.head_report(&same)?;
    stays_young(&project, "the new version has the same advisories");

    let mut other = base.clone();
    let new = report_of(&mut other, "minimist").ok_or("no minimist")?;
    new["package"]["version"] = json!("1.2.8");
    new["vulnerabilities"] = json!([{ "id": "GHSA-new" }]);
    project.head_report(&other)?;
    stays_young(&project, "the new version has a fault of its own");

    let project = update("packages-no-fix-base", "bad", "minimist", "1.2.8")?;
    project.base_report(&ranges(|range| {
        range["events"] = json!([{ "introduced": "0" }]);
    })?)?;
    stays_young(&project, "no advisory states a fix");

    let mut clean_base = base.clone();
    forget(report_of(&mut clean_base, "minimist").ok_or("no minimist")?);
    project.base_report(&clean_base)?;
    stays_young(&project, "the old version had no advisory");

    let fault = json!({ "id": "GHSA-1", "database_specific": { "cwe_ids": ["CWE-1321"] } });
    project.base_report(&with_advisory(&fault)?)?;
    let checked = project.updated();
    assert!(checked.passed(), "one more plain fault: {checked:?}");
    for malware in [
        json!({ "id": "MAL-2026-1", "database_specific": { "cwe_ids": ["CWE-1321"] } }),
        json!({ "id": "GHSA-1", "database_specific": { "cwe_ids": ["CWE-20", "CWE-506"] } }),
        json!({ "id": "GHSA-1", "database_specific": { "cwe_ids": ["CWE-912"] } }),
        json!({ "id": "GHSA-1", "database_specific": { "cwe_ids": [] } }),
        json!({ "id": "GHSA-1", "database_specific": { "severity": "CRITICAL" } }),
    ] {
        project.base_report(&with_advisory(&malware)?)?;
        stays_young(
            &project,
            &format!("the old version held malware: {malware}"),
        );
    }

    for package in [
        json!({ "name": "minimist-other", "ecosystem": "npm" }),
        json!({ "name": "minimist", "ecosystem": "PyPI" }),
    ] {
        let mut elsewhere: Value = serde_json::from_str(FOUND)?;
        let advisories = &mut report_of(&mut elsewhere, "minimist").ok_or("no minimist")?;
        for advisory in advisories["vulnerabilities"]
            .as_array_mut()
            .into_iter()
            .flatten()
        {
            for affected in advisory["affected"].as_array_mut().into_iter().flatten() {
                affected["package"] = package.clone();
            }
        }
        project.base_report(&elsewhere)?;
        stays_young(&project, &format!("the fix is for {package}"));
    }

    let project = update("packages-no-fix-kept", "wrappy", "wrappy", "1.0.2")?;
    stays_young(&project, "the old version had no fault");
    project.write(
        "bun.lock",
        &lock_of(&[
            entry("bad", "minimist", "1.2.0"),
            entry("new", "minimist", "1.2.8"),
            OUTSIDE.to_owned(),
        ]),
    )?;
    project.write(
        ".fake/minimist@1.2.8.json",
        &info("minimist", "1.2.8", PUBLISHED),
    )?;
    let mut both: Value = serde_json::from_str(FOUND)?;
    let mut added = report_of(&mut both, "minimist")
        .ok_or("no minimist")?
        .clone();
    added["package"]["version"] = json!("1.2.8");
    forget(&mut added);
    both["results"][0]["packages"]
        .as_array_mut()
        .ok_or("no packages")?
        .push(added);
    project.head_report(&both)?;
    stays_young(&project, "the faulty version is still in the lock");
    Ok(())
}

#[test]
fn a_fix_that_cannot_be_checked_is_not_proved() -> Result<(), Box<dyn Error>> {
    let unproved = |project: &Project, needle: &str| {
        let checked = project.updated();
        says(&checked, needle);
        assert_eq!(checked.found.len(), 1, "{checked:?}");
    };
    let project = update("packages-fix-unproved", "bad", "minimist", "1.2.8")?;
    project.write(".fake/report.exit", "127")?;
    unproved(&project, "exit code 127");
    project.write(".fake/report.exit", "1")?;
    project.write(".fake/elsewhere.exit", "127")?;
    unproved(&project, "exit code 127");
    project.write(".fake/elsewhere.exit", "1")?;
    project.head_report(&serde_json::from_str(FOUND)?)?;
    unproved(&project, "does not cover 1 of 3 packages: minimist@1.2.8");
    fs::remove_file(project.list().join("npm.json"))?;
    unproved(&project, "no local advisory list");
    Ok(())
}

#[test]
fn a_young_package_that_replaces_nothing_needs_no_advisory_list() -> Result<(), Box<dyn Error>> {
    let project = aged("packages-fix-none")?;
    project.write("bun.lock", &lock_of(&[entry("@s/new", "@s/new", "1.0.0")]))?;
    let checked = project.young(Some(&base()), after(DAY));
    assert_eq!(checked.found.len(), 1, "{checked:?}");
    assert!(checked.unproved.is_empty(), "{checked:?}");
    Ok(())
}

#[test]
fn the_base_lock_is_the_one_of_the_base_commit_in_the_project_folder() -> Result<(), Box<dyn Error>>
{
    let top = scratch("packages-base")?;
    let root = top.join("app");
    fs::create_dir_all(&root)?;
    let git = |args: &[&str]| -> Result<(), Box<dyn Error>> {
        let out = tool_command(Path::new("git"), &top)
            .args([
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
            ])
            .args(args)
            .output()?;
        if !out.status.success() {
            return Err(format!("git {args:?} failed").into());
        }
        Ok(())
    };
    git(&["init", "-q"])?;
    git(&["commit", "-q", "--allow-empty", "-m", "empty"])?;
    assert_eq!(base_lock(&root, "HEAD")?, None);
    fs::write(root.join("bun.lock"), base())?;
    fs::write(top.join("bun.lock"), "the lock of another project\n")?;
    git(&["add", "-A"])?;
    git(&["commit", "-q", "-m", "lock"])?;
    fs::write(root.join("bun.lock"), recorded_lock())?;
    assert_eq!(base_lock(&root, "HEAD")?, Some(base()));
    assert!(base_lock(&root, "no-such-commit").is_err());
    Ok(())
}
