use crate::git;
use crate::guard::Script;
use serde_json::Value;
use std::fs;
use std::path::Path;

/// Why the script is not what the base branch holds, read from the work tree that it stands in.
pub(crate) fn unmerged(cwd: &Path, base: Option<&str>, script: &Script) -> Option<String> {
    match script {
        Script::Inline => Some("its code stands in the command, so nobody has reviewed it".into()),
        Script::Hidden => Some("the name of its script is built at run time".into()),
        Script::Module => differs(cwd, base).err(),
        Script::File { folder, path } => {
            let folder = cwd.join(folder);
            let judged = differs(&folder, base).and_then(|top| is_kept(&top, &folder.join(path)));
            judged.err()
        }
    }
}

fn differs(folder: &Path, base: Option<&str>) -> Result<std::path::PathBuf, String> {
    let told = |error: git::GitError| format!("Git does not answer: {}", error.0);
    let top = git::repository(folder).map_err(told)?;
    let base = base.ok_or("the base branch of the project is not known")?;
    if let Some(file) = git::uncommitted(&top).map_err(told)?.first() {
        return Err(format!(
            "the folder has changes that are not committed, such as `{file}`"
        ));
    }
    let resolved = |rev: &str| git::resolve(&top, rev).map_err(told);
    let head = resolved("HEAD")?;
    let merged = resolved(&format!("refs/remotes/origin/{base}"))?;
    if git::merge_base(&top, &head, &merged).as_ref() == Ok(&head) {
        Ok(top)
    } else {
        Err(format!(
            "the present commit is not on `origin/{base}`, so its script is not merged"
        ))
    }
}

fn is_kept(top: &Path, script: &Path) -> Result<(), String> {
    let shown = git::shown(script);
    let real = fs::canonicalize(script)
        .map_err(|error| format!("its script `{shown}` cannot be read: {error}"))?;
    let real_top = fs::canonicalize(top).map_err(|error| error.to_string())?;
    if !real.starts_with(&real_top) {
        return Err(format!("its script `{shown}` is outside the repository"));
    }
    match git::is_ignored(&real_top, &real) {
        Ok(false) => Ok(()),
        Ok(true) => Err(format!(
            "Git ignores its script `{shown}`, so no commit holds it"
        )),
        Err(error) => Err(format!("Git does not answer: {}", error.0)),
    }
}

/// The text of a script in the nearest `package.json`.
pub(crate) fn packaged(cwd: &Path, folder: &str, name: &str) -> Option<String> {
    let folder = cwd.join(folder);
    let found = folder
        .ancestors()
        .find_map(|above| fs::read(above.join("package.json")).ok())?;
    let package: Value = serde_json::from_slice(&found).ok()?;
    Some(package.get("scripts")?.get(name)?.as_str()?.to_owned())
}
