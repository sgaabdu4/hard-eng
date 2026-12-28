//! Runs the graders' self test and the eval runner's own tests. Neither calls a model or the network.

mod command;

use std::error::Error;
use std::path::PathBuf;
use std::process::Command;

fn pinned_bun() -> Result<PathBuf, Box<dyn Error>> {
    let found = command::program()?
        .args(["tools", "path", "bun"])
        .output()?;
    let path = PathBuf::from(String::from_utf8(found.stdout)?.trim_end());
    if !found.status.success() || !path.is_file() {
        return Err("bun is not installed: run `hard-eng tools install`".into());
    }
    Ok(path)
}

fn python(words: &[&str]) -> Result<(bool, String), Box<dyn Error>> {
    let out = Command::new("python3")
        .args(["-I", "-B"])
        .args(words)
        .env("HARD_ENG_EVALS_BUN", pinned_bun()?)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()?;
    let said = [out.stdout, out.stderr].concat();
    Ok((out.status.success(), String::from_utf8(said)?))
}

#[test]
fn every_task_has_a_grader_that_passes_the_sound_end_state_and_refuses_the_flawed_one()
-> Result<(), Box<dyn Error>> {
    let (passed, said) = python(&["evals/run.py", "selftest"])?;
    assert!(passed, "{said}");
    assert!(said.contains("selftest: 24 tasks"), "{said}");
    assert!(said.contains(" 0 graded wrong"), "{said}");

    let (passed, said) = python(&["evals/run.py", "selftest", "--tasks", "no-such-task"])?;
    assert!(!passed, "{said}");
    Ok(())
}

#[test]
fn the_runner_keeps_its_rules_for_money_resume_and_verdict() -> Result<(), Box<dyn Error>> {
    let (passed, said) = python(&["evals/tests/test_runner.py"])?;
    assert!(passed, "{said}");
    assert!(said.trim_end().ends_with("OK"), "{said}");
    assert!(!said.contains("Ran 0 tests"), "{said}");
    Ok(())
}

#[test]
fn a_version_that_got_worse_is_refused_until_a_commit_says_why() -> Result<(), Box<dyn Error>> {
    let (passed, said) = python(&["evals/tests/test_versions.py"])?;
    assert!(passed, "{said}");
    assert!(said.trim_end().ends_with("OK"), "{said}");
    assert!(!said.contains("Ran 0 tests"), "{said}");
    Ok(())
}
