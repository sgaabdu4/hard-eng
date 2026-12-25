use crate::git;
use crate::guard::{Packed, Script};
use serde_json::Value;
use std::fs;
use std::path::Path;

/// Why the script is not what the base branch holds, read from the work tree that it stands in.
pub(crate) fn unmerged(cwd: &Path, base: Option<&str>, script: &Script) -> Option<String> {
    match script {
        Script::Inline => Some("its code stands in the command, so nobody has reviewed it".into()),
        Script::Hidden => Some("the name of its script is built at run time".into()),
        Script::Module(_) => differs(cwd, base).err(),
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

/// If the folder has this file of production values, and not as a commit holds it. Values that the
/// base branch holds are public, such as those of a web build.
pub(crate) fn is_live(folder: &Path, name: &str, bases: &dyn Fn() -> Vec<String>) -> bool {
    let Ok(now) = fs::read(folder.join(name)) else {
        return folder.join(name).is_file();
    };
    let at = |rev: &str| git::file_at(folder, rev, name).ok().flatten();
    let bases = bases();
    let is_public = !bases.is_empty()
        && at("HEAD").is_some_and(|held| held == now)
        && bases
            .iter()
            .all(|base| at(&format!("refs/remotes/origin/{base}")).is_some());
    !is_public
}

/// The folder and the text of each script of a package that the name can mean.
pub(crate) fn packaged(cwd: &Path, wanted: &Packed) -> Vec<(String, String)> {
    let folder = cwd.join(&wanted.folder);
    let Some(package) = &wanted.package else {
        let names: &[&str] = if wanted.is_deno {
            &["deno.json", "deno.jsonc", "package.json"]
        } else {
            &["package.json"]
        };
        let above = folder.ancestors().find_map(|above| {
            let mut all = names.iter().filter(|name| above.join(name).is_file());
            all.find_map(|name| texts_of(above, name, wanted))
        });
        return above.unwrap_or_default();
    };
    let Ok(top) = git::repository(&folder) else {
        return Vec::new();
    };
    let files = git::tree_files(&top, ".").unwrap_or_default();
    let packages: Vec<&str> = files
        .iter()
        .filter_map(|file| file.strip_suffix("package.json"))
        .filter(|below| below.is_empty() || below.ends_with('/'))
        .collect();
    let of = |below: &str| texts_of(&top.join(below), "package.json", wanted);
    let named = package.trim_start_matches("./").trim_end_matches('/');
    let is_it = |below: &str| {
        let name = manifest(&top.join(below), "package.json")
            .and_then(|it| Some(it.get("name")?.as_str()?.to_owned()));
        let is_name = |name: String| name == named || name.ends_with(&format!("/{named}"));
        below.trim_end_matches('/') == named || name.is_some_and(is_name)
    };
    let own: Vec<&str> = packages.iter().copied().filter(|one| is_it(one)).collect();
    // A pattern can mean any package.
    let all = if named.is_empty() || own.is_empty() {
        packages
    } else {
        own
    };
    all.into_iter().filter_map(of).flatten().collect()
}

fn manifest(folder: &Path, file: &str) -> Option<Value> {
    let text = fs::read_to_string(folder.join(file)).ok()?;
    jsonc_parser::parse_to_serde_value(&text, &Default::default()).ok()
}

/// The text with the words of the call, and the scripts that a package manager starts before and after it.
fn texts_of(folder: &Path, file: &str, wanted: &Packed) -> Option<Vec<(String, String)>> {
    let manifest = manifest(folder, file)?;
    let list = if file == "package.json" {
        "scripts"
    } else {
        "tasks"
    };
    let scripts = manifest.get(list)?;
    let text_of = |name: &str| {
        let held = scripts.get(name)?;
        held.as_str().or_else(|| held.get("command")?.as_str())
    };
    let after = wanted.after.iter();
    let after = after.map(|word| format!(" {}", git::shell_word(Path::new(word))));
    let own = text_of(&wanted.name)?.to_owned() + &after.collect::<String>();
    let around = ["pre", "post"].map(|part| text_of(&format!("{part}{}", wanted.name)));
    let folder = folder.to_str()?;
    let all = std::iter::once(own).chain(around.into_iter().flatten().map(str::to_owned));
    Some(all.map(|text| (folder.to_owned(), text)).collect())
}
