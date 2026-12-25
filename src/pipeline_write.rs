use crate::git;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

const TEXT: &str = include_str!("../text/gitlab-ci.yml");
const FILE: &str = ".gitlab-ci.yml";
const NEEDED: [&str; 2] = [".he/fetch.sh", ".he/hard-eng.lock"];

pub(crate) fn command(root: &Path) -> ExitCode {
    match write(root) {
        Ok(done) => {
            println!("hard-eng pipeline: {done}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            let (why, text) = why
                .split_once(TEXT)
                .map_or((&*why, ""), |(why, _)| (why, TEXT));
            eprintln!("hard-eng pipeline: {}", why.trim_end());
            crate::start::file_shown(text);
            ExitCode::FAILURE
        }
    }
}

fn write(root: &Path) -> Result<String, String> {
    let below = git::prefix(root).map_err(|error| error.to_string())?;
    if !below.is_empty() {
        return Err(format!(
            "GitLab reads {FILE} at the top of the repository, and this folder is {below} below it. Next step: give --root the top folder."
        ));
    }
    let missing: Vec<&str> = NEEDED
        .into_iter()
        .filter(|name| !git::is_project_file(root, name))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "the jobs take the program through the script and lock file of the project, and it has no file {}. Next step: put the lock file of a release at .he/hard-eng.lock, run `hard-eng install`, which writes .he/fetch.sh, and commit both (README, \"The pinned program of a project\"), then run this again.",
            missing.join(" and no file ")
        ));
    }
    let path = root.join(FILE);
    let failed = |error: io::Error| format!("{FILE} was not written: {error}.");
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let mut file = fs::File::create_new(&path).map_err(failed)?;
            file.write_all(TEXT.as_bytes()).map_err(failed)?;
            Ok(format!(
                "wrote {FILE}. Commit it with .he/fetch.sh and .he/hard-eng.lock."
            ))
        }
        Err(error) => Err(failed(error)),
        Ok(_)
            if git::is_project_file(root, FILE)
                && fs::read(&path).map_err(failed)? == TEXT.as_bytes() =>
        {
            Ok("unchanged".into())
        }
        Ok(_) => Err(format!(
            "{FILE} is there already and is not this text, so nothing was changed. Next step: take over this text into it yourself, then run hard-eng pipeline.\n{TEXT}"
        )),
    }
}
