use crate::git;
use crate::guard::{Code, Packed, Script, plain};
use serde_json::Value;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// The first part of a script, in which a program shows itself by a zero byte.
const FIRST: u64 = 4096;
/// The most of the rest of a script that is read for the name of a file with values.
const READ: u64 = 256 * 1024;

/// Why the script is not what the base branch holds, read from the work tree that it stands in.
pub(crate) fn unmerged(cwd: &Path, base: Option<&str>, script: &Script) -> Option<String> {
    match script {
        Script::Inline => Some("its code stands in the command, so nobody has reviewed it".into()),
        Script::Hidden => Some("the name of its script is built at run time".into()),
        Script::Module(_) => differs(cwd, base).err(),
        Script::File { folder, path } => {
            let folder = cwd.join(folder);
            // Each file the runner may take is judged.
            let scripts = found(&folder.join(path));
            let top = differs(&folder, base);
            let judged = scripts
                .iter()
                .map(|script| top.clone().and_then(|top| is_kept(&top, script)));
            let faults: Vec<String> = judged.filter_map(Result::err).collect();
            let mut faults = faults.into_iter();
            let first = faults.next()?;
            Some(faults.fold(first, |all, one| {
                if all.contains(&one) {
                    all
                } else {
                    format!("{all}; {one}")
                }
            }))
        }
    }
}

/// The files a script path can name: Node takes `./local/rd` as `rd`, `rd.js`, the `main` of
/// `rd/package.json` or `rd/index.js`, while tsx and bun take `rd.ts`, `rd.tsx`, `rd.mts` or
/// `rd.jsx` before the folder. The runner is not known here, so each that is there counts.
fn found(given: &Path) -> Vec<PathBuf> {
    let is_file = |place: &PathBuf| fs::metadata(place).is_ok_and(|found| found.is_file());
    let with = |place: &Path, ending: &str| {
        let mut place = place.as_os_str().to_owned();
        place.push(ending);
        PathBuf::from(place)
    };
    // A named pipe would hold the guard until another program writes to it.
    let package = Some(given.join("package.json")).filter(is_file);
    let main = package
        .and_then(|package| fs::read(package).ok())
        .and_then(|text| {
            let package: serde_json::Value = serde_json::from_slice(&text).ok()?;
            let main = given.join(package.get("main")?.as_str()?);
            ["", ".js", "/index.js"]
                .iter()
                .map(|ending| with(&main, ending))
                .find(is_file)
        });
    let file = ["", ".js"]
        .iter()
        .map(|ending| with(given, ending))
        .find(is_file);
    let typed = [".ts", ".tsx", ".mts", ".jsx"];
    let typed = typed
        .iter()
        .map(|ending| with(given, ending))
        .filter(is_file);
    let index = || Some(with(given, "/index.js")).filter(is_file);
    let folder = file.is_none().then(|| main.or_else(index)).flatten();
    let all: Vec<PathBuf> = file.into_iter().chain(typed).chain(folder).collect();
    if all.is_empty() {
        vec![given.to_path_buf()]
    } else {
        all
    }
}

/// The file with production values that a script loads by itself, such as a copy that names it.
pub(crate) fn named(cwd: &Path, script: &Script) -> Vec<String> {
    named_in(cwd, script).unwrap_or_default()
}

fn named_in(cwd: &Path, script: &Script) -> Option<Vec<String>> {
    let Script::File { folder, path } = script else {
        return None;
    };
    let given = plain(&cwd.join(folder)).join(path);
    let mut all = Vec::new();
    for place in found(&given) {
        all.extend(named_at(&given, &place, path).unwrap_or_default());
    }
    Some(all)
}

fn named_at(given: &Path, place: &Path, path: &str) -> Option<Vec<String>> {
    let mut named = read_named(place, path)?;
    // Node runs `local/tool` as `local/tool/index.js`: a name beside that file is a name in
    // the folder `tool` beside the path as given.
    let inner = place
        .parent()
        .zip(given.parent())
        .and_then(|(found, beside)| found.strip_prefix(beside).ok())
        .and_then(Path::to_str)
        .filter(|inner| !inner.is_empty());
    if let Some(inner) = inner {
        let inner = named
            .iter()
            .filter(|name| !name.starts_with('/'))
            .map(|name| format!("{inner}/{name}"));
        let inner: Vec<String> = inner.collect();
        named.extend(inner);
    }
    Some(named)
}

fn read_named(place: &Path, path: &str) -> Option<Vec<String>> {
    let name = place
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path);
    let by_ending = match name.rsplit_once('.').map(|(_, ending)| ending) {
        Some("py") => Some(Code::Python),
        Some("js" | "mjs" | "cjs" | "jsx") => Some(Code::JavaScript),
        Some("ts" | "mts" | "cts" | "tsx") => Some(Code::TypeScript),
        Some("sh" | "bash" | "zsh") => Some(Code::Shell),
        _ => None,
    };
    // A named pipe would hold the guard until another program writes to it.
    if !fs::metadata(place).is_ok_and(|found| found.is_file()) {
        return None;
    }
    let mut file = fs::File::open(place).ok()?;
    let mut text = Vec::new();
    (&mut file).take(FIRST).read_to_end(&mut text).ok()?;
    if text.contains(&0) {
        return None;
    }
    // The first line starts the program: a values file its interpreter is given, as in
    // `#!/usr/bin/env -S node --env-file=.env.production`, is loaded.
    let first = text
        .strip_prefix(b"#!")
        .and_then(|rest| rest.split(|byte| *byte == b'\n').next());
    let given = first
        .and_then(|line| std::str::from_utf8(line).ok())
        .and_then(crate::guard::mentioned);
    let given: Vec<String> = given.map(str::to_owned).into_iter().collect();
    // The code is read too: Node skips the first line.
    let Some(code) = by_ending.or_else(|| of_first_line(&text)) else {
        return (!given.is_empty()).then_some(given);
    };
    file.take(READ).read_to_end(&mut text).ok()?;
    // A byte of another encoding in a comment must not hide the code after it.
    let named = if let Ok(valid) = std::str::from_utf8(&text) {
        crate::guard::named_values(code, valid)
    } else {
        let valid: Vec<&str> = text.utf8_chunks().map(|chunk| chunk.valid()).collect();
        crate::guard::named_values(code, &valid.join("\u{fffd}"))
    };
    Some(given.into_iter().chain(named).collect())
}

/// The language of a program with no ending, by the interpreter that its first line names.
fn of_first_line(text: &[u8]) -> Option<Code> {
    let line = text
        .strip_prefix(b"#!")?
        .split(|byte| *byte == b'\n')
        .next()?;
    let line = std::str::from_utf8(line).ok()?;
    // Each word by its last part, so a folder in the path names no language; an option and
    // its value (`--allow-run=/bin/bash`) name none.
    let words = line
        .split_whitespace()
        .filter(|word| !word.starts_with('-') && !word.contains('='))
        .map(|word| {
            word.rsplit('/')
                .next()
                .unwrap_or(word)
                .trim_end_matches(|c: char| c.is_ascii_digit() || c == '.')
        });
    words.rev().find_map(|word| match word {
        // `uv run --script` runs Python.
        "python" | "pypy" | "uv" => Some(Code::Python),
        "node" | "nodejs" | "bun" => Some(Code::JavaScript),
        "tsx" | "ts-node" | "deno" => Some(Code::TypeScript),
        "sh" | "bash" | "zsh" | "dash" | "ksh" | "mksh" | "ash" => Some(Code::Shell),
        _ => None,
    })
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
pub(crate) fn is_live(
    project: &Path,
    folder: &Path,
    name: &str,
    bases: &dyn Fn() -> Vec<String>,
) -> bool {
    // The shell goes into a folder by its words, `cd link/..` being the folder that holds the
    // link, while the folder beside a script is where the link leads: both count.
    let is_through = folder.components().any(|part| part == Component::ParentDir);
    is_live_in(project, &plain(folder), name, bases)
        || is_through && is_live_in(project, folder, name, bases)
}

fn is_live_in(project: &Path, folder: &Path, name: &str, bases: &dyn Fn() -> Vec<String>) -> bool {
    // A named pipe would hold the guard until something writes to it.
    if !folder.join(name).is_file() {
        return false;
    }
    let Ok(now) = fs::read(folder.join(name)) else {
        return true;
    };
    // `./.env`, `a/../.env`, a linked folder and the full path name the file that Git holds as
    // `.env`.
    // Git is asked in the file's own folder, so a command run outside the repository still
    // finds it.
    let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| plain(path));
    let given = folder.join(name);
    let file = real(&given);
    // Only the project's own repository makes a file public: another one that commits it, a
    // submodule, a clone inside or a link into it, does not.
    // The top of a repository is the nearest folder above that holds `.git`: read from the
    // disk, with no Git to start.
    let top = |path: &Path| {
        let mut above = path.ancestors();
        above
            .find(|one| one.join(".git").exists())
            .map(Path::to_path_buf)
    };
    let here = top(&real(project)).or_else(|| file.parent().and_then(top));
    if file.parent().and_then(top) != here {
        return true;
    }
    let (Some(folder), Some(name)) = (file.parent(), file.file_name().and_then(|one| one.to_str()))
    else {
        return true;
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
