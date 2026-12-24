use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

/// A reply that repeats the two texts of its brief.
pub fn reply_to(diff: &str, findings: &str) -> String {
    let end = hard_eng::tools::sha256_hex(format!("end of {diff}").as_bytes());
    let end = end.chars().take(12).collect::<String>();
    format!(r#"{{"diff":"{diff}","end":"{end}","findings":{findings}}}"#)
}

/// Stores one review round of `head` on a branch of its own, and leaves HEAD where it was.
pub fn reviewed(
    mut program: Command,
    root: &Path,
    base: &str,
    head: &str,
    findings: &str,
) -> Result<(), Box<dyn Error>> {
    let git = |args: &[&str]| -> Result<String, Box<dyn Error>> {
        let out = hard_eng::work::tool_command(Path::new("git"), root)
            .args(args)
            .output()?;
        assert!(out.status.success(), "{args:?} {out:?}");
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    };
    let was = git(&["rev-parse", "HEAD"])?;
    git(&["checkout", "-q", "-B", &format!("reviewed-{head}"), head])?;
    let start = git(&["merge-base", base, head])?;
    let reply = Path::new(&git(&["rev-parse", "--absolute-git-dir"])?).join("reply.json");
    fs::write(&reply, reply_to(&format!("{start}..{head}"), findings))?;
    let out = program
        .args(["review", "--base", base, "--reply"])
        .arg(&reply)
        .current_dir(root)
        .output()?;
    assert!(out.stdout.starts_with(b"hard-eng review: "), "{out:?}");
    git(&["checkout", "-q", "--detach", &was])?;
    Ok(())
}
