mod scratch;
mod ws;

use serde_json::Value;
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;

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
        ws::link_tree(
            &ws::command::bun_dir()?,
            &repo.xdg.join("hard-eng/tools/bun"),
        )?;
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
fn a_fault_that_is_in_the_project_already_is_told_and_counted() -> Fine {
    let mut repo = ready("whole-old")?;
    fs::write(repo.root.join("packages/shared/src/load.ts"), DROP_NONE)?;
    fs::write(repo.root.join("packages/app-one/src/load.ts"), DROP_NONE)?;
    commit(&repo)?;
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
    let told = whole(&repo)?;
    assert_eq!(told.code, Some(0), "{}", told.said);
    let numbers =
        "hard-eng whole: 0 findings in 36 files. Not judged in full: 1 file and 6 rules. ";
    assert!(
        told.said.lines().any(|line| line.starts_with(numbers)),
        "{}",
        told.said
    );
    assert_eq!(told.report["files_not_judged_in_full"], 1);
    assert_eq!(told.report["rules_not_judged"], 6);
    let jobs = [
        "js-format",
        "js-lint",
        "switch-offs-added",
        "own-rules",
        "js-types",
    ];
    assert_eq!(told.report["jobs"], serde_json::json!(jobs));
    assert!(told.has("not judged: rule ui-typed-values: the project names no screen folders"));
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
    fs::remove_file(repo.root.join("package.json"))?;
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
fn a_dart_app_is_judged_by_the_analyzer_and_by_the_rules() -> Fine {
    let repo = repo("whole-dart", false)?;
    fs::remove_dir_all(repo.root.join("packages"))?;
    fs::remove_file(repo.root.join("package.json"))?;
    fs::write(repo.root.join("pubspec.yaml"), "name: app\n")?;
    fs::create_dir(repo.root.join("lib"))?;
    let dropped = "Future<void> load() async {\n  final reply = await get(url);\n  if (reply.statusCode >= 400) return;\n}\n";
    fs::write(repo.root.join("lib/load.dart"), dropped)?;
    commit(&repo)?;
    let sdk = repo.root.with_file_name("sdk");
    fs::create_dir_all(sdk.join("bin"))?;
    fs::write(sdk.join("version"), "3.14.2")?;
    let answer = "#!/bin/sh\necho '{\"version\":1,\"diagnostics\":[{\"code\":\"undefined_function\",\"location\":{\"file\":\"lib/load.dart\",\"range\":{\"start\":{\"line\":2}}}}]}'\nexit 3\n";
    fs::write(sdk.join("bin/dart"), answer)?;
    fs::set_permissions(sdk.join("bin/dart"), fs::Permissions::from_mode(0o755))?;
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
        serde_json::json!(["dart-analyze", "own-rules"])
    );
    assert_eq!(told.report["counts"]["own-rules silent-drops"], 1);
    let is_analyzed =
        |line: &str| line.contains("dart-analyze") && line.contains("undefined_function");
    assert!(told.said.lines().any(is_analyzed), "{}", told.said);
    Ok(())
}
