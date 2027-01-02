mod dart_sdk;
mod faults;
mod missing;
mod old;
mod scratch;
mod ws;

use serde_json::Value;
use std::error::Error;
use std::fs;

use ws::{Repo, git, ready, repo, text};

type Fine = Result<(), Box<dyn Error>>;

const DROP_NONE: &str = "export async function load(url: string): Promise<null | number> {\n  const reply = await fetch(url);\n  if (!reply.ok) return null;\n  return reply.status;\n}\n";

struct Told {
    code: Option<i32>,
    said: String,
    report: Value,
}

impl Told {
    fn has(&self, line: &str) -> bool {
        self.said.lines().any(|said| said == line)
    }
}

fn commit(repo: &Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "all"])?;
    Ok(())
}

fn whole(repo: &Repo) -> Result<Told, Box<dyn Error>> {
    whole_with(repo, &[])
}

fn whole_with(repo: &Repo, env: &[(&str, &str)]) -> Result<Told, Box<dyn Error>> {
    if !repo.xdg.exists() {
        ws::command::link_tools(&repo.xdg.join("hard-eng/tools"))?;
    }
    let out = ws::program()?
        .args([
            "whole",
            "--records",
            hard_eng::git::path_text(&repo.records)?,
        ])
        .env("XDG_DATA_HOME", &repo.xdg)
        .envs(env.iter().copied())
        .current_dir(&repo.root)
        .output()?;
    let said = text(&out.stdout) + &text(&out.stderr);
    let folder = ws::single_entry(&repo.records.join("whole"))?.ok_or_else(|| said.clone())?;
    Ok(Told {
        code: out.status.code(),
        report: serde_json::from_slice(&fs::read(folder.join("whole.json"))?)?,
        said,
    })
}

#[test]
fn a_key_that_only_the_history_holds_is_told_and_one_in_a_file_only_once() -> Fine {
    let repo = ready("whole-history")?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let gone = repo.root.join("packages/shared/src/gone.ts");
    let kept = repo.root.join("packages/shared/src/kept.ts");
    fs::write(&gone, "export const gone = \"PLANTED-gone-key\";\n")?;
    fs::write(&kept, "export const kept = \"PLANTED-kept-key\";\n")?;
    commit(&repo)?;
    let added = git(&repo.root, &["rev-parse", "HEAD"])?;
    fs::remove_file(&gone)?;
    commit(&repo)?;
    let told = whole(&repo)?;
    assert_eq!(told.code, Some(1), "{}", told.said);
    let found: Vec<&str> = told
        .said
        .lines()
        .filter(|line| line.contains(" secrets test.planted"))
        .filter(|line| !line.starts_with("count: "))
        .collect();
    // The fingerprint is that of the rule and the planted value.
    let digest = hard_eng::tools::sha256_hex(b"test.planted\nPLANTED-gone-key");
    let key = digest.get(..16).ok_or("digest")?;
    let removed = format!(
        "packages/shared/src/gone.ts:1 secrets test.planted in commit {} of the Git history (key {key}): revoke and replace this key, then list {key} under revoked_keys in hard-eng.json",
        added.get(..12).ok_or("commit")?
    );
    assert_eq!(
        found,
        [
            "packages/shared/src/kept.ts:1 secrets test.planted",
            &removed
        ],
        "{}",
        told.said
    );
    Ok(())
}

#[test]
fn a_history_key_listed_as_revoked_is_not_named_and_one_in_a_file_still_is() -> Fine {
    let repo = ready("whole-revoked")?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let gone = repo.root.join("packages/shared/src/gone.ts");
    let key = "export const gone = \"PLANTED-gone-key\";\n";
    fs::write(&gone, key)?;
    commit(&repo)?;
    fs::remove_file(&gone)?;
    commit(&repo)?;
    let named = |listed: &[&str]| -> Result<(Vec<String>, String), Box<dyn Error>> {
        if !listed.is_empty() {
            repo.edit("hard-eng.json", |text| {
                let mut project: Value = serde_json::from_str(&text).unwrap_or_default();
                project["revoked_keys"] = listed.into();
                project.to_string()
            })?;
        }
        if repo.records.exists() {
            fs::remove_dir_all(&repo.records)?;
        }
        let told = whole(&repo)?;
        let found = told.said.lines();
        // Each secrets rule, so a fingerprint that reads as a key would show here.
        let found = found.filter(|line| line.contains(" secrets "));
        let found = found.filter(|line| !line.starts_with("count: "));
        Ok((found.map(str::to_owned).collect(), told.said))
    };
    let (found, said) = named(&[])?;
    assert!(
        !found.is_empty(),
        "the key of the history is not named: {said}"
    );
    let line = &found[0];
    let key_of = line
        .split_once("(key ")
        .and_then(|(_, rest)| rest.split_once(')'));
    assert!(key_of.is_some(), "the key has no fingerprint: {said}");
    let fingerprint = key_of.ok_or_else(|| said.clone())?.0.to_owned();
    assert_eq!(fingerprint.len(), 16, "{said}");
    assert!(
        line.ends_with(&format!(
            "revoke and replace this key, then list {fingerprint} under revoked_keys in hard-eng.json"
        )),
        "{said}"
    );
    let (_, said) = named(&["PLANTED-gone-key"])?;
    assert!(
        said.contains("entry 1 of revoked_keys is not the"),
        "{said}"
    );
    let (found, said) = named(&["0000000000000000"])?;
    assert_eq!(found.len(), 1, "{said}");
    let (found, said) = named(&[&fingerprint])?;
    assert!(found.is_empty(), "{said}");
    fs::write(&gone, key)?;
    commit(&repo)?;
    let (found, said) = named(&[&fingerprint])?;
    assert_eq!(
        found,
        ["packages/shared/src/gone.ts:1 secrets test.planted"],
        "{said}"
    );
    Ok(())
}

#[test]
fn a_project_folder_in_a_larger_repository_is_searched_only_in_its_own_history() -> Fine {
    let mut repo = ready("whole-inner")?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let top = repo.root.clone();
    repo.root = top.join("web");
    fs::create_dir(&repo.root)?;
    for entry in fs::read_dir(&top)? {
        let name = entry?.file_name();
        if name != ".git" && name != "web" {
            fs::rename(top.join(&name), repo.root.join(&name))?;
        }
    }
    fs::create_dir(top.join("other"))?;
    fs::write(top.join("other/live.py"), "KEY = \"PLANTED-away-key\"\n")?;
    let gone = repo.root.join("packages/shared/src/gone.ts");
    fs::write(&gone, "export const gone = \"PLANTED-gone-key\";\n")?;
    commit(&repo)?;
    fs::remove_file(&gone)?;
    commit(&repo)?;
    let told = whole(&repo)?;
    let found: Vec<&str> = told
        .said
        .lines()
        .filter(|line| line.contains(" of the Git history "))
        .filter_map(|line| line.split_once(" secrets "))
        .map(|(place, _)| place)
        .collect();
    assert_eq!(found, ["packages/shared/src/gone.ts:1"], "{}", told.said);
    assert!(!told.said.contains("live.py"), "{}", told.said);
    Ok(())
}

#[test]
fn a_history_key_that_moved_into_a_file_with_no_finding_is_named() -> Fine {
    let repo = ready("whole-held")?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let first = repo.root.join("packages/shared/src/first.ts");
    let moved = repo.root.join("packages/shared/src/moved.ts");
    fs::write(&first, "export const key = \"PLANTED-moved-key\";\n")?;
    commit(&repo)?;
    fs::remove_file(&first)?;
    // The stand-in scanner drops this line from the files, as a filter of the real one can.
    let line = "export const key = \"PLANTED-moved-key\"; // filtered-from-files\n";
    fs::write(&moved, line)?;
    commit(&repo)?;
    let told = whole(&repo)?;
    assert!(
        told.said
            .contains("packages/shared/src/first.ts:1 secrets test.planted in commit "),
        "{}",
        told.said
    );
    Ok(())
}

#[test]
fn a_history_that_cannot_be_searched_keeps_the_findings_of_the_files() -> Fine {
    let repo = ready("whole-no-history")?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let kept = repo.root.join("packages/shared/src/kept.ts");
    fs::write(&kept, "export const kept = \"PLANTED-kept-key\";\n")?;
    fs::write(repo.root.join("history-fails"), "")?;
    commit(&repo)?;
    let told = whole(&repo)?;
    assert_eq!(told.code, Some(1), "{}", told.said);
    assert!(
        told.has("packages/shared/src/kept.ts:1 secrets test.planted"),
        "{}",
        told.said
    );
    assert!(
        told.said
            .contains("stopped: the Git history is not searched: "),
        "{}",
        told.said
    );
    // The findings of the files are stored, so work on them can start.
    let start = ws::program()?
        .args(["old", "start"])
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root)
        .output()?;
    let refused = text(&start.stderr);
    assert!(
        !refused.contains("no finished run of hard-eng whole"),
        "{refused}"
    );
    Ok(())
}

#[test]
fn a_clone_with_a_cut_history_is_refused() -> Fine {
    let repo = ready("whole-cut")?;
    let base = git(&repo.root, &["rev-parse", "HEAD"])?;
    fs::write(repo.root.join(".git/shallow"), format!("{}\n", base.trim()))?;
    let out = ws::program()?
        .args([
            "whole",
            "--records",
            hard_eng::git::path_text(&repo.records)?,
        ])
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root)
        .output()?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert!(!out.status.success(), "{said}");
    assert!(said.contains("git fetch --unshallow"), "{said}");
    Ok(())
}

#[test]
fn a_fault_that_is_in_the_project_already_is_told_and_counted() -> Fine {
    let mut repo = ready("whole-old")?;
    fs::write(repo.root.join("packages/shared/src/load.ts"), DROP_NONE)?;
    fs::write(repo.root.join("packages/app-one/src/load.ts"), DROP_NONE)?;
    commit(&repo)?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let before = git(&repo.root, &["count-objects", "-v"])?;
    let told = whole(&repo)?;
    assert_eq!(told.code, Some(1), "{}", told.said);
    for package in ["app-one", "shared"] {
        let line = format!("packages/{package}/src/load.ts:3 own-rules silent-drops");
        assert!(told.has(&line), "{}", told.said);
    }
    assert!(told.has("count: 2 own-rules silent-drops"), "{}", told.said);
    assert_eq!(told.report["counts"]["own-rules silent-drops"], 2);
    assert!(!told.said.contains(" old "), "{}", told.said);
    assert!(!told.said.contains("stopped: "), "{}", told.said);
    assert_eq!(git(&repo.root, &["count-objects", "-v"])?, before);
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append("packages/shared/src/load.ts", "export const size = 8;\n")?;
    fs::remove_dir_all(&repo.records)?;
    let checked = repo.run("check")?;
    assert!(checked.status.success(), "{}", text(&checked.stderr));
    assert_eq!(repo.records(&["own-rules"])?.len(), 1);
    Ok(())
}

const ONE_LINE: &str = "export const Card = ({ on }: { on: boolean }) => <p className={on ? \"p-4 font-bold\" : \"p-2 font-thin\"}>a</p>;\n";
const SPLIT: &str = "export const Card = ({ on }: { on: boolean }) => (\n  <p\n    className={\n      on\n        ? \"p-4 font-bold\"\n        : \"p-2 font-thin\"\n    }\n  >\n    a\n  </p>\n);\n";

#[test]
fn a_line_that_is_split_or_joined_changes_no_count() -> Fine {
    let mut counts = Vec::new();
    for (name, card) in [("whole-joined", ONE_LINE), ("whole-split", SPLIT)] {
        let repo = ready(name)?;
        fs::write(repo.root.join("packages/app-one/src/Card.tsx"), card)?;
        commit(&repo)?;
        let told = whole(&repo)?;
        let lines: Vec<String> = told
            .said
            .lines()
            .filter_map(|line| line.strip_prefix("packages/app-one/src/Card.tsx:"))
            .filter(|line| line.contains("ui-screen-styling"))
            .map(str::to_owned)
            .collect();
        counts.push((
            told.report["counts"]["own-rules ui-screen-styling"].clone(),
            lines,
        ));
    }
    let joined = vec!["1 own-rules ui-screen-styling (2 parts of the line)".to_owned()];
    let split = vec![
        "5 own-rules ui-screen-styling".to_owned(),
        "6 own-rules ui-screen-styling".to_owned(),
    ];
    assert_eq!(counts, [(2.into(), joined), (2.into(), split)]);
    Ok(())
}

#[test]
fn a_wrong_flag_gives_the_form_of_this_command() -> Fine {
    let out = ws::program()?.args(["whole", "--all"]).output()?;
    assert_eq!(out.status.code(), Some(2));
    let usage = "usage: hard-eng whole [--root <dir>] [--records <dir>]\n";
    assert!(
        text(&out.stderr).starts_with(usage),
        "{}",
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn a_clean_project_has_no_finding_and_names_each_job_and_what_is_not_judged() -> Fine {
    let repo = ready("whole-clean")?;
    let split = |text: String| text.replace(r"split(/\s+/)", "split(\" \")");
    repo.edit("packages/app-two/src/words.ts", split)?;
    repo.edit("packages/shared/src/text.ts", split)?;
    let unread = "$brand: #336699;\n.a {\n  @include wide(20px);\n}\n";
    fs::write(repo.root.join("packages/shared/src/brand.scss"), unread)?;
    commit(&repo)?;
    let without = whole(&repo)?;
    assert_eq!(without.code, Some(1), "{}", without.said);
    let step = "stopped: packages: not run, there is no list of known faults on this machine. Next step: run hard-eng packages refresh";
    assert!(without.has(step), "{}", without.said);
    fs::remove_dir_all(repo.records.join("whole"))?;
    let bad = repo.root.join("packages/shared/src/wrong.ts");
    fs::write(&bad, "export   const wrong = 1;\n")?;
    git(&repo.root, &["add", "-A"])?;
    let beside = whole(&repo)?;
    assert!(
        beside.has("packages/shared/src/wrong.ts js-format format"),
        "{}",
        beside.said
    );
    assert!(beside.has(step), "{}", beside.said);
    git(&repo.root, &["rm", "-qf", "packages/shared/src/wrong.ts"])?;
    fs::remove_dir_all(repo.records.join("whole"))?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let told = whole(&repo)?;
    assert_eq!(told.code, Some(0), "{}", told.said);
    let numbers = "hard-eng whole: 0 findings. 36 files: 33 judged in full, 1 in part, 2 read only by the secret scan, 0 read by no job. 2 rules not judged. ";
    assert!(
        told.said.lines().any(|line| line.starts_with(numbers)),
        "{}",
        told.said
    );
    assert_eq!(told.report["files_not_judged_in_full"], 1);
    assert_eq!(told.report["rules_not_judged"], 2);
    let by_secrets = &told.report["files_read_only_by_the_secret_scan"];
    assert!(!lists(by_secrets, "bun.lock"), "{}", told.said);
    let jobs = [
        "js-format",
        "js-lint",
        "switch-offs-added",
        "own-rules",
        "js-types",
        "secrets",
        "packages",
        "styles",
        "risky-code",
        "dead-code",
        "missing",
    ];
    assert_eq!(told.report["jobs"], serde_json::json!(jobs));
    let off = "not judged: rule hot-path-sequential-awaits: most findings on real code were waits in an order that the code needs";
    assert!(told.has(off), "{}", told.said);
    assert!(!repo.records.join("js-lint.json").exists());
    Ok(())
}

#[test]
fn a_finding_of_each_other_job_is_told_too() -> Fine {
    let repo = ready("whole-jobs")?;
    let wrong = "// eslint-disable-next-line\nexport const size: string  = 8\n";
    fs::write(repo.root.join("packages/shared/src/wrong.ts"), wrong)?;
    commit(&repo)?;
    let told = whole(&repo)?;
    assert_eq!(told.code, Some(1), "{}", told.said);
    for job in ["js-format", "switch-offs-added switch-off", "js-types"] {
        let is_told =
            |line: &str| line.starts_with("packages/shared/src/wrong.ts") && line.contains(job);
        assert!(told.said.lines().any(is_told), "{job}: {}", told.said);
    }
    Ok(())
}

#[test]
fn a_project_that_the_jobs_refuse_is_still_judged_by_the_rules_and_never_passes() -> Fine {
    let repo = repo("whole-refused", false)?;
    fs::remove_dir_all(repo.root.join("packages"))?;
    fs::write(repo.root.join("bunfig.toml"), "[test]\nmade_up = true\n")?;
    fs::write(repo.root.join("load.ts"), DROP_NONE)?;
    commit(&repo)?;
    let told = whole(&repo)?;
    assert_eq!(told.code, Some(1), "{}", told.said);
    assert!(
        told.has("load.ts:3 own-rules silent-drops"),
        "{}",
        told.said
    );
    assert!(
        told.said.lines().any(|line| line.starts_with("stopped: ")),
        "{}",
        told.said
    );
    assert!(
        told.said.contains("The check is not complete"),
        "{}",
        told.said
    );
    fs::write(repo.root.join("load.ts"), "export const a = 1;\n")?;
    fs::remove_dir_all(&repo.records)?;
    let told = whole(&repo)?;
    assert_eq!(told.code, Some(1), "{}", told.said);
    assert_eq!(told.report["counts"], serde_json::json!({}));
    Ok(())
}

#[test]
fn a_project_with_no_package_names_each_file_that_no_type_job_judged() -> Fine {
    let repo = repo("whole-no-package", false)?;
    fs::remove_dir_all(repo.root.join("packages"))?;
    fs::remove_file(repo.root.join("package.json"))?;
    fs::write(repo.root.join("load.ts"), DROP_NONE)?;
    fs::write(repo.root.join("main.sql"), "select 1;\n")?;
    commit(&repo)?;
    let told = whole(&repo)?;
    assert_eq!(told.code, Some(1), "{}", told.said);
    for part in [
        "load.ts:3 own-rules silent-drops",
        "with no answer of the types job: load.ts",
        "read only by the secret scan: .sql, main.sql",
    ] {
        assert!(told.said.contains(part), "{}", told.said);
    }
    Ok(())
}

#[test]
fn a_dart_app_is_judged_by_the_analyzer_and_by_the_rules() -> Fine {
    let repo = repo("whole-dart", false)?;
    fs::remove_dir_all(repo.root.join("packages"))?;
    fs::remove_file(repo.root.join("package.json"))?;
    fs::write(repo.root.join("pubspec.yaml"), "name: app\n")?;
    fs::create_dir(repo.root.join("lib"))?;
    let dropped = "Future<void> load() async {\n  final reply = await get(url);\n  if (reply.statusCode >= 400) return;\n}\n";
    fs::write(repo.root.join("lib/load.dart"), dropped)?;
    commit(&repo)?;
    let list =
        r#"{"configVersion":2,"packages":[{"name":"app","rootUri":"../","packageUri":"lib/"}]}"#;
    put(&repo, &[(".dart_tool/package_config.json", list)])?;
    let sdk = repo.root.with_file_name("sdk");
    let answer = "echo '{\"version\":1,\"diagnostics\":[{\"code\":\"undefined_function\",\"location\":{\"file\":\"lib/load.dart\",\"range\":{\"start\":{\"line\":2}}}}]}'\nexit 3\n";
    dart_sdk::dart(&sdk.join("bin/dart"), answer)?;
    fs::write(sdk.join("version"), "3.14.2")?;
    let path = format!(
        "{}:/usr/bin:/bin",
        hard_eng::git::path_text(&sdk.join("bin"))?
    );
    let told = whole_with(&repo, &[("PATH", &path)])?;
    assert_eq!(told.code, Some(1), "{}", told.said);
    assert!(
        told.has("lib/load.dart:3 own-rules silent-drops"),
        "{}",
        told.said
    );
    assert_eq!(
        told.report["jobs"],
        serde_json::json!([
            "switch-offs-added",
            "own-rules",
            "dart-format",
            "dart-analyze",
            "secrets",
            "dart-dead-code",
            "missing"
        ])
    );
    assert_eq!(told.report["counts"]["own-rules silent-drops"], 1);
    let is_analyzed =
        |line: &str| line.contains("dart-analyze") && line.contains("undefined_function");
    assert!(told.said.lines().any(is_analyzed), "{}", told.said);
    Ok(())
}

fn put(repo: &Repo, files: &[(&str, &str)]) -> Fine {
    for (file, content) in files {
        let path = repo.root.join(file);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        fs::write(path, content)?;
    }
    commit(repo)
}

#[test]
fn a_file_that_no_job_reads_or_that_a_job_leaves_out_is_named_and_counted() -> Fine {
    let repo = ready("whole-unread")?;
    let dropped = "<script>\nexport async function load(url) {\n  const reply = await fetch(url);\n  if (!reply.ok) return null;\n}\n</script>\n";
    put(
        &repo,
        &[
            ("packages/shared/src/App.vue", dropped),
            (
                "packages/shared/src/brand.ts",
                "// @generated\nexport const  brand=1\n",
            ),
            (
                "packages/shared/vite.config.ts",
                "export default { root: \"src\" };\n",
            ),
            ("tools/m.go", "package main\n"),
            ("tools/a.sql", "select 1;\n"),
            ("tools/run", "#!/usr/bin/env ruby\nexit 0\n"),
            ("vendor/node_modules/x/i.js", "export const x=1\n"),
            ("scripts/bad.ts", "export const wrong: string = 8;\n"),
            ("tools/a.dart", "void main() => undefinedCall();\n"),
        ],
    )?;
    git(&repo.root, &["add", "-f", "vendor"])?;
    let head = git(&repo.root, &["rev-parse", "HEAD"])?;
    let link = format!("160000,{head},packages/module");
    git(&repo.root, &["update-index", "--add", "--cacheinfo", &link])?;
    fs::create_dir(repo.root.join("packages/module"))?;
    git(&repo.root, &["commit", "-q", "-m", "module"])?;
    let told = whole(&repo)?;
    let by_no_job = &told.report["files_read_by_no_job"];
    assert_eq!(
        by_no_job,
        &serde_json::json!(["packages/module"]),
        "{}",
        told.said
    );
    let by_secrets = &told.report["files_read_only_by_the_secret_scan"];
    for file in [
        "packages/shared/src/App.vue",
        "tools/a.sql",
        "tools/m.go",
        "tools/run",
        "vendor/node_modules/x/i.js",
    ] {
        assert!(lists(by_secrets, file), "{file}: {}", told.said);
    }
    for note in [
        "not judged: 1 file read only by the secret scan: .vue, packages/shared/src/App.vue",
        "not judged: 1 file read only by the secret scan: .go, tools/m.go",
        "not judged: 1 file with no types job, no package owns it: scripts/bad.ts",
        "not judged: 1 file with no types job, a setting that a tool reads: packages/shared/vite.config.ts",
        "not judged: 1 file with no analyzer, no Dart package owns it: tools/a.dart",
        "not judged: 1 file with no format, written by a tool or marked: packages/shared/src/brand.ts",
        "not judged: 1 file with no lint, written by a tool: packages/shared/src/brand.ts",
    ] {
        assert!(told.has(note), "{note}: {}", told.said);
    }
    let part = &told.report["files_not_judged_in_full"];
    let none = by_no_job.as_array().map_or(0, Vec::len);
    let secret = by_secrets.as_array().map_or(0, Vec::len);
    let files = told.report["files"].as_u64().unwrap_or(0);
    let full = &told.report["files_judged_in_full"];
    assert_eq!(part, 4, "{}", told.said);
    let sum = full.as_u64().unwrap_or(0) + 4 + u64::try_from(none + secret)?;
    assert_eq!(files, sum, "{}", told.said);
    let numbers = format!(
        "{files} files: {full} judged in full, 4 in part, {secret} read only by the secret scan, {none} read by no job."
    );
    assert!(told.said.contains(&numbers), "{numbers}: {}", told.said);
    Ok(())
}

fn lists(report: &Value, file: &str) -> bool {
    report
        .as_array()
        .is_some_and(|all| all.iter().any(|one| one == file))
}

#[test]
fn a_file_that_only_the_secret_scan_reads_is_not_said_to_be_read_by_no_job() -> Fine {
    let repo = ready("whole-secret-only")?;
    put(&repo, &[("tools/a.sql", "-- PLANTED-key\n")])?;
    let told = whole(&repo)?;
    assert!(
        told.has("tools/a.sql:1 secrets test.planted"),
        "{}",
        told.said
    );
    let note = "not judged: 1 file read only by the secret scan: .sql, tools/a.sql";
    assert!(told.has(note), "{}", told.said);
    let by_secrets = &told.report["files_read_only_by_the_secret_scan"];
    assert!(lists(by_secrets, "tools/a.sql"), "{}", told.said);
    assert!(
        !lists(&told.report["files_read_by_no_job"], "tools/a.sql"),
        "{}",
        told.said
    );

    fs::remove_dir_all(&repo.records)?;
    // The stored answer of the scan would still hold for these files.
    fs::remove_dir_all(repo.xdg.join("hard-eng/store"))?;
    let none = repo.root.with_file_name("no-scanners");
    fs::create_dir(&none)?;
    let without = whole_with(
        &repo,
        &[("HARD_ENG_TEST_SCANNERS", hard_eng::git::path_text(&none)?)],
    )?;
    assert!(
        lists(&without.report["files_read_by_no_job"], "tools/a.sql"),
        "{}",
        without.said
    );
    assert_eq!(
        without.report["files_read_only_by_the_secret_scan"],
        serde_json::json!([]),
        "{}",
        without.said
    );
    Ok(())
}

#[test]
fn a_package_with_refused_type_settings_hides_no_type_error_of_another_one() -> Fine {
    let repo = ready("whole-refused-types")?;
    repo.edit("packages/app-one/tsconfig.json", |text| {
        text.replacen('{', "{\n  \"compilerOptions\": { \"checkJs\": false },", 1)
    })?;
    let wrong = "export const one: string = 8;\n\nexport const two: number = \"a\";\n";
    put(&repo, &[("packages/shared/src/bad.ts", wrong)])?;
    let told = whole(&repo)?;
    assert_eq!(told.code, Some(1), "{}", told.said);
    for line in [1, 3] {
        let place = format!("packages/shared/src/bad.ts:{line} js-types TS2322");
        assert!(
            told.said.lines().any(|said| said.starts_with(&place)),
            "{}",
            told.said
        );
    }
    let settings = "packages/app-one/tsconfig.json js-types checkJs is not on";
    assert!(told.has(settings), "{}", told.said);
    let note = "with no types job, the type settings of its package are refused: packages/app-one/";
    assert!(told.said.contains(note), "{}", told.said);
    Ok(())
}

#[test]
fn a_records_folder_in_the_project_is_refused_unless_git_ignores_it() -> Fine {
    let mut repo = ready("whole-records")?;
    repo.records = repo.root.join("records");
    let out = ws::program()?
        .args(["whole", "--records", "records"])
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root)
        .output()?;
    let said = text(&out.stderr);
    assert!(
        said.contains(
            "the records folder records/whole is in the project, and Git does not ignore it"
        ),
        "{said}"
    );
    assert!(!repo.records.exists(), "{said}");
    repo.append(".gitignore", "/records\n")?;
    commit(&repo)?;
    let told = whole(&repo)?;
    assert!(
        !told.said.contains("changed during the run"),
        "{}",
        told.said
    );
    Ok(())
}

/// The jobs that started a tool, as the booking of memory tells them.
#[cfg(target_os = "linux")]
fn started(said: &str) -> Vec<&'static str> {
    ["js-format", "js-lint", "js-types"]
        .into_iter()
        .filter(|job| {
            said.lines().any(|line| {
                line.starts_with("memory booking: ") && line.contains(&format!(", {job} project "))
            })
        })
        .collect()
}

#[cfg(target_os = "linux")]
const STATS: [(&str, &str); 1] = [("HARD_ENG_STATS", "1")];

#[cfg(target_os = "linux")]
#[test]
fn a_second_run_does_not_repeat_the_jobs_that_finished_and_a_change_repeats_them() -> Fine {
    let repo = ready("whole-again")?;
    fs::write(repo.root.join("packages/shared/src/load.ts"), DROP_NONE)?;
    commit(&repo)?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let first = whole_with(&repo, &STATS)?;
    let all = ["js-format", "js-lint", "js-types"];
    assert_eq!(started(&first.said), all, "{}", first.said);
    fs::remove_dir_all(&repo.records)?;
    let second = whole_with(&repo, &STATS)?;
    assert!(started(&second.said).is_empty(), "{}", second.said);
    assert_eq!(second.code, first.code, "{}", second.said);
    for part in ["counts", "findings", "stopped", "jobs", "not_judged"] {
        assert_eq!(second.report[part], first.report[part], "{part}");
    }
    repo.append("packages/shared/src/load.ts", "export const size = 8;\n")?;
    commit(&repo)?;
    fs::remove_dir_all(&repo.records)?;
    let changed = whole_with(&repo, &STATS)?;
    assert_eq!(started(&changed.said), all, "{}", changed.said);
    fs::remove_dir_all(&repo.records)?;
    let in_ci = whole_with(&repo, &[STATS[0], ("CI", "true")])?;
    assert_eq!(started(&in_ci.said), all, "{}", in_ci.said);
    Ok(())
}

/// The process of the type job below this run.
#[cfg(target_os = "linux")]
fn compiler(run: u32) -> Option<i32> {
    let children = fs::read_dir("/proc").into_iter().flatten().flatten();
    let mut children = children.map(|entry| entry.path());
    let found = children.find(|process| {
        let is_child = fs::read_to_string(process.join("status"))
            .is_ok_and(|status| status.lines().any(|line| line == format!("PPid:\t{run}")));
        let words = fs::read(process.join("cmdline")).unwrap_or_default();
        is_child
            && words
                .split(|byte| *byte == 0)
                .any(|word| word == b"--listFiles")
    })?;
    found.file_name()?.to_str()?.parse().ok()
}

#[cfg(target_os = "linux")]
#[test]
fn a_stopped_run_keeps_its_finished_jobs_and_stores_no_findings() -> Fine {
    use nix::sys::signal::{Signal, kill};
    use nix::unistd::Pid;
    let repo = ready("whole-stopped")?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let mut run = ws::program()?
        .args([
            "whole",
            "--records",
            hard_eng::git::path_text(&repo.records)?,
        ])
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;
    let id = run.id();
    let job = loop {
        if let Some(job) = compiler(id) {
            break Pid::from_raw(job);
        }
        assert!(run.try_wait()?.is_none(), "no type job was seen");
        std::thread::sleep(std::time::Duration::from_millis(1));
    };
    // The job waits until the run has its signal, or it can end first on a machine with much to do.
    kill(job, Signal::SIGSTOP)?;
    kill(Pid::from_raw(i32::try_from(id)?), Signal::SIGINT)?;
    kill(job, Signal::SIGCONT)?;
    let out = run.wait_with_output()?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert!(said.contains("stopped: "), "{said}");
    let start = ws::program()?
        .args(["old", "start"])
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root)
        .output()?;
    let refused = text(&start.stderr);
    assert!(!start.status.success(), "{refused}");
    assert!(
        refused.contains("no finished run of hard-eng whole"),
        "{refused}"
    );
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let next = whole_with(&repo, &STATS)?;
    assert_eq!(started(&next.said), ["js-types"], "{}", next.said);
    assert!(!next.said.contains("stopped: "), "{}", next.said);
    Ok(())
}

#[test]
fn a_repository_with_no_commit_is_told_the_next_step() -> Fine {
    let repo = repo("whole-no-commit", false)?;
    fs::remove_dir_all(repo.root.join(".git"))?;
    git(&repo.root, &["init", "-q"])?;
    let out = ws::program()?
        .arg("whole")
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root)
        .output()?;
    let said = text(&out.stderr);
    assert!(!out.status.success(), "{said}");
    assert!(said.contains("no commit yet. Next step: commit"), "{said}");
    Ok(())
}
