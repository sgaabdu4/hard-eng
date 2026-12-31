use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

#[path = "../walked/mod.rs"]
mod walked;

/// A reply that repeats the two texts of its brief. With no finding it names the first changed line it walked.
pub fn reply_to(root: &Path, diff: &str, findings: &str) -> Result<String, Box<dyn Error>> {
    let end = hard_eng::tools::sha256_hex(format!("end of {diff}").as_bytes());
    let end = end.chars().take(12).collect::<String>();
    let range = diff.split(' ').next().unwrap_or(diff);
    let checked = match walked::line(root, range)? {
        Some(at) if findings == "[]" => format!(r#","checked":["{at}"]"#),
        _ => String::new(),
    };
    Ok(format!(
        r#"{{"diff":"{diff}","end":"{end}","findings":{findings}{checked}}}"#
    ))
}

/// Hands in the stored reply. A round after the one of another branch reads only what came since:
/// the program then names that diff, and the reply repeats it.
pub fn handed_in(
    mut program: Command,
    root: &Path,
    base: &str,
    reply: &Path,
    findings: &str,
) -> Result<Output, Box<dyn Error>> {
    program
        .args(["review", "--base", base, "--reply"])
        .arg(reply)
        .current_dir(root);
    let out = program.output()?;
    let told = String::from_utf8(out.stderr.clone())?;
    let Some((_, asked)) = told.split_once("and the diff to review is ") else {
        return Ok(out);
    };
    let (diff, _) = asked
        .split_once(". Next step")
        .ok_or("no end of the diff")?;
    fs::write(reply, reply_to(root, diff, findings)?)?;
    Ok(program.output()?)
}

/// Stores one review round of `head` on a branch of its own, and leaves HEAD where it was.
pub fn reviewed(
    program: Command,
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
    fs::write(
        &reply,
        reply_to(root, &format!("{start}..{head}"), findings)?,
    )?;
    let out = handed_in(program, root, base, &reply, findings)?;
    assert!(out.stdout.starts_with(b"hard-eng review: "), "{out:?}");
    git(&["checkout", "-q", "--detach", &was])?;
    Ok(())
}
