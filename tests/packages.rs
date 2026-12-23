mod scratch;

use hard_eng::packages::{
    Advisory, Checked, Package, ReleaseAge, Young, advisories, base_lock, lock, read_advisories,
    read_release, release_age, young,
};
use hard_eng::work::tool_command;
use scratch::scratch;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FOUND: &str = include_str!("fixtures/supply-chain/advisories-found.json");
const OFFLINE: &str = include_str!("fixtures/supply-chain/advisories-offline.json");
const STAND_IN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/supply-chain/stand-in-tool"
);
const PUBLISHED: &str = "2018-04-09T01:10:45.796Z";
const PUBLISHED_SECONDS: u64 = 1_523_236_245;
const DAY: u64 = 86_400;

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

    fn young(&self, base: Option<&str>, now: SystemTime) -> Checked<Young> {
        young(Path::new(STAND_IN), &self.root, base, now)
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
    says(&project.young(None, UNIX_EPOCH), "there is no bun.lock");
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
            "left-pad@1.3.0: published {PUBLISHED}, 259199 seconds ago; the project asks for 259200"
        )
    );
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
            "--json"
        ]
    );
    let young = project.young(Some(&base()), after(DAY));
    let names: Vec<&str> = young.found.iter().map(|one| one.package.as_str()).collect();
    assert_eq!(names, ["@s/new", "moved"]);
    assert!(young.unproved.is_empty(), "{young:?}");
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
    let same = young(
        &project.root.join("no-bun"),
        &project.root,
        Some(&base()),
        UNIX_EPOCH,
    );
    assert!(same.passed(), "{same:?}");
    Ok(())
}

#[test]
fn a_new_package_with_no_setting_is_no_pass() -> Result<(), Box<dyn Error>> {
    let project = aged("packages-age-unset")?;
    fs::remove_file(project.root.join("bunfig.toml"))?;
    says(
        &project.young(Some(&base()), after(DAY)),
        "minimumReleaseAge",
    );
    project.write("bunfig.toml", "[install]\nminimumReleaseAge = \"3d\"\n")?;
    says(
        &project.young(Some(&base()), after(DAY)),
        "number of seconds",
    );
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
    Ok(())
}

#[test]
fn a_base_lock_that_cannot_be_read_holds_every_package_to_the_age() -> Result<(), Box<dyn Error>> {
    let project = aged("packages-age-bad-base")?;
    project.write(".fake/kept@1.0.0.json", &info("kept", "1.0.0", PUBLISHED))?;
    let checked = project.young(Some("not a lock"), after(DAY));
    assert_eq!(checked.found.len(), 3, "{checked:?}");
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
