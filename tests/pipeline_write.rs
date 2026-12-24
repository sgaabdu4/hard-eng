mod command;
mod scratch;

use hard_eng::pipeline::judge;
use std::error::Error;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

type Tested = Result<(), Box<dyn Error>>;

const FILE: &str = ".gitlab-ci.yml";

fn project(name: &str) -> Result<std::path::PathBuf, Box<dyn Error>> {
    let dir = scratch::scratch(name)?;
    let made = hard_eng::work::tool_command(Path::new("git"), &dir)
        .args(["init", "-q"])
        .status()?;
    assert!(made.success());
    fs::create_dir_all(dir.join(".he"))?;
    fs::write(dir.join(".he/fetch.sh"), "#!/bin/sh\n")?;
    fs::write(dir.join(".he/hard-eng.lock"), "hard-eng-lock 1\n")?;
    Ok(dir)
}

fn run(dir: &Path, words: &[&str]) -> Result<(Option<i32>, String), Box<dyn Error>> {
    let mut program = command::program()?;
    program.arg("pipeline").args(words).arg("--root").arg(dir);
    let out = program.output()?;
    Ok((
        out.status.code(),
        String::from_utf8([out.stdout, out.stderr].concat())?,
    ))
}

#[test]
fn the_written_pipeline_passes_the_judge_and_stays() -> Tested {
    let dir = project("pipeline-write")?;
    let (code, said) = run(&dir, &["--write"])?;
    assert_eq!(code, Some(0), "{said}");
    let written = fs::read_to_string(dir.join(FILE))?;
    assert_eq!(judge(&written, &["check", "verify"]), [], "{written}");
    let (code, said) = run(&dir, &[])?;
    assert_eq!(code, Some(0), "{said}");
    let (code, said) = run(&dir, &["--write"])?;
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("unchanged"), "{said}");
    assert_eq!(fs::read_to_string(dir.join(FILE))?, written);
    Ok(())
}

#[test]
fn each_written_job_has_a_time_limit_and_stops_for_a_newer_one() -> Tested {
    let dir = project("pipeline-limits")?;
    let (code, said) = run(&dir, &["--write"])?;
    assert_eq!(code, Some(0), "{said}");
    let mut top: yaml_serde::Value = yaml_serde::from_str(&fs::read_to_string(dir.join(FILE))?)?;
    top.apply_merge()?;
    for name in ["check", "verify"] {
        let job = &top[name];
        assert_eq!(job["interruptible"].as_bool(), Some(true), "{name}");
        assert_eq!(job["timeout"].as_str(), Some("1 hour"), "{name}");
        assert_eq!(job["variables"]["GIT_DEPTH"].as_str(), Some("0"), "{name}");
        assert_eq!(
            job["rules"][0]["if"].as_str(),
            Some("$CI_PIPELINE_SOURCE == \"merge_request_event\""),
            "{name}"
        );
        let cache = &job["cache"];
        assert_eq!(cache["key"]["files"][0].as_str(), Some(".he/hard-eng.lock"));
    }
    Ok(())
}

#[test]
fn another_pipeline_file_is_kept_and_the_text_to_take_over_is_told() -> Tested {
    let dir = project("pipeline-own")?;
    let own = "build:\n  script: [make]\n";
    fs::write(dir.join(FILE), own)?;
    let (code, said) = run(&dir, &["--write"])?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("take over"), "{said}");
    assert!(said.contains("\ncheck:\n"), "{said}");
    assert!(said.contains("\nverify:\n"), "{said}");
    assert_eq!(fs::read_to_string(dir.join(FILE))?, own);

    fs::remove_file(dir.join(FILE))?;
    symlink("elsewhere.yml", dir.join(FILE))?;
    let (code, said) = run(&dir, &["--write"])?;
    assert_eq!(code, Some(1), "{said}");
    assert!(!dir.join("elsewhere.yml").exists(), "{said}");
    Ok(())
}

#[test]
fn a_project_without_the_fetch_script_or_the_lock_file_gets_no_pipeline() -> Tested {
    for missing in [".he/fetch.sh", ".he/hard-eng.lock"] {
        let dir = project(&format!("pipeline-no-{missing}"))?;
        fs::remove_file(dir.join(missing))?;
        let (code, said) = run(&dir, &["--write"])?;
        assert_eq!(code, Some(1), "{said}");
        assert!(said.contains(missing), "{said}");
        assert!(said.contains("release"), "{said}");
        assert!(!dir.join(FILE).exists(), "{said}");
    }
    Ok(())
}

#[test]
fn a_folder_below_the_top_of_the_repository_gets_no_pipeline() -> Tested {
    let dir = project("pipeline-below")?;
    let below = dir.join("app");
    fs::create_dir_all(below.join(".he"))?;
    for name in [".he/fetch.sh", ".he/hard-eng.lock"] {
        fs::copy(dir.join(name), below.join(name))?;
    }
    let (code, said) = run(&below, &["--write"])?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("top"), "{said}");
    assert!(!below.join(FILE).exists());
    Ok(())
}
