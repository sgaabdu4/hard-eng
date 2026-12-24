//! What a new version of the program finds on the base commit, told in the request that moves
//! the lock file of a project.

use crate::booking;
use crate::check::Options;
use crate::clean_run;
use crate::debt::Cohort;
use crate::git::{self, TreeHasher, shell_word};
use crate::host::is_repo_name;
use crate::install::{self, pin::LOCK};
use crate::jobs;
use crate::old::{self, Fate, Judged, Set};
use crate::plain::one_line;
use crate::prepared::Prepared;
use crate::tools::{platform, sha256_hex};
use crate::verify::Tools;
use crate::version_only::number::Version;
use crate::whole::{self, some};
use crate::work::{CheckError, io, tool_command};
use crate::{analyzer, dart_format, dart_jobs};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

const USAGE: &str = "usage: hard-eng pin --base <commit> [--root <dir>] [--write]";
/// The start of the tag of a release, before its version.
pub(crate) const TAG: &str = "hard-eng-";
const HOST: &str = "https://github.com/";
const FIRST_LINE: &str = "hard-eng-lock 1";
const PLATFORMS: [&str; 2] = ["linux-x64", "darwin-arm64"];
const PLACES: usize = 3;
const NOT_JUDGED: u8 = 2;

/// One line of the lock file: a build of the program for one platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Build {
    pub(crate) program: String,
    pub(crate) address: String,
}

pub(crate) type Builds = BTreeMap<String, Build>;

/// The same form as `release/fetch.sh` reads.
pub(crate) fn builds(text: &str) -> Result<Builds, String> {
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || b" ./:_-\n".contains(&byte);
    let is_digest = |word: &str| {
        let is_hex = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
        word.len() == 64 && word.bytes().all(is_hex)
    };
    let mut lines = text.strip_suffix('\n').unwrap_or(text).split('\n');
    if lines.next() != Some(FIRST_LINE) {
        return Err(format!("the first line is not '{FIRST_LINE}'"));
    }
    let mut found = Builds::new();
    for line in lines {
        if !line.bytes().all(is_plain) {
            return Err("a line holds a character that no line may hold".into());
        }
        let words: Vec<&str> = line.split(' ').collect();
        let [name, archive, program, address] = words.as_slice() else {
            return Err("a line is not '<platform> <SHA-256 of the archive> <SHA-256 of the program> <address>'".into());
        };
        if !PLATFORMS.contains(name) {
            return Err(format!(
                "it names '{name}', and the builds are {}",
                PLATFORMS.join(" and ")
            ));
        }
        if !is_digest(archive) || !is_digest(program) {
            return Err("a line is not '<platform> <SHA-256 of the archive> <SHA-256 of the program> <address>'".into());
        }
        if address.strip_prefix("https://").is_none_or(str::is_empty) {
            return Err(format!("the address {address} is not https"));
        }
        let build = Build {
            program: (*program).to_owned(),
            address: (*address).to_owned(),
        };
        if found.insert((*name).to_owned(), build).is_some() {
            return Err(format!("it has two lines for {name}"));
        }
    }
    if found.is_empty() {
        return Err("it names no program".into());
    }
    Ok(found)
}

/// If the program is another one than on the base commit. One release has the builds of all
/// platforms, so a lock in which only one of them moves is no version.
fn moves(before: &Builds, after: &Builds) -> Result<bool, String> {
    let mut moved = after.iter().filter_map(|(name, build)| {
        let old = before.get(name)?;
        Some(old.program != build.program)
    });
    let Some(first) = moved.next() else {
        return Err(format!(
            "{LOCK} names no platform that the base commit names too, so the two versions cannot be compared"
        ));
    };
    if moved.any(|other| other != first) {
        return Err(format!(
            "{LOCK} names one program that moves and one that does not, so it names no single version"
        ));
    }
    Ok(first)
}

/// A branch can hold an older lock file than its base, such as after a rebase by hand.
fn refuse_older(before: &Builds, after: &Builds) -> Result<(), String> {
    let of = |builds: &Builds| release(builds).ok().map(|(_, version)| version);
    let (Some(old), Some(new)) = (of(before), of(after)) else {
        return Ok(());
    };
    let is_older = match (Version::read(&old), Version::read(&new)) {
        (Some(old), Some(new)) => new < old,
        _ => false,
    };
    if !is_older {
        return Ok(());
    }
    Err(format!(
        "{LOCK} names hard-eng {new}, and the base commit names {old}, which is newer. Next step: take {LOCK} from the base branch"
    ))
}

/// The repository and the version of the one release that all lines name.
pub(crate) fn release(builds: &Builds) -> Result<(String, String), String> {
    let mut found = BTreeSet::new();
    for (platform, Build { address, .. }) in builds {
        found.insert(of_address(platform, address).ok_or_else(|| {
            format!("the program comes from {address}, and no list of its releases is known")
        })?);
    }
    let mut found = found.into_iter();
    let (Some((repo, version)), None) = (found.next(), found.next()) else {
        return Err("its lines name more than one release".into());
    };
    Ok((repo.to_owned(), version.to_owned()))
}

/// The repository and the version of an address that `release/join.sh` writes.
fn of_address<'a>(platform: &str, address: &'a str) -> Option<(&'a str, &'a str)> {
    let (repo, rest) = address
        .strip_prefix(HOST)?
        .split_once("/releases/download/")?;
    let (tag, archive) = rest.split_once('/')?;
    let version = tag.strip_prefix(TAG)?;
    let is_ours = archive == format!("{tag}-{platform}.gz") && is_repo_name(repo);
    is_ours.then_some((repo, version))
}

/// If the request moves the program of the lock file, seen from the base commit. When it does,
/// the running program must be the one that the present file names.
pub(crate) fn is_moved(root: &Path, base: &str) -> Result<bool, String> {
    let there = git::file_at(root, base, LOCK).map_err(|error| error.0)?;
    let here = git::read_project_file(root, LOCK);
    if there == here {
        return Ok(false);
    }
    let read = |bytes: Vec<u8>| {
        let text = String::from_utf8(bytes);
        let text = text.map_err(|_| format!("{LOCK} is no UTF-8 text"))?;
        builds(&text).map_err(|why| format!("{LOCK} is refused: {why}"))
    };
    let Some(there) = there else {
        return Ok(false);
    };
    let here = here.ok_or_else(|| {
        format!("there is no {LOCK} that is a regular file, and the base commit has one")
    })?;
    let here = read(here)?;
    let there = read(there).map_err(|why| format!("on the base commit, {why}"))?;
    if !moves(&there, &here)? {
        return Ok(false);
    }
    refuse_older(&there, &here)?;
    const STEP: &str =
        "Next step: sh .he/fetch.sh .he/hard-eng.lock <new file>, then run that program";
    let name = platform().ok_or("this platform has no build of the program")?;
    let wanted = here
        .get(name)
        .ok_or_else(|| format!("{LOCK} has no line for {name}"))?;
    let own = std::env::current_exe()
        .and_then(std::fs::read)
        .map_err(|error| format!("the running program cannot be read: {}", error.kind()))?;
    let own = sha256_hex(&own);
    if own != wanted.program {
        return Err(format!(
            "{LOCK} names the program {} for {name}, and the running one is {own}. {STEP}",
            wanted.program
        ));
    }
    Ok(true)
}

struct Asked {
    root: PathBuf,
    base: String,
    is_write: bool,
}

struct Said {
    lines: Vec<String>,
    code: u8,
}

pub(crate) fn command(
    words: &[&str],
    options: impl FnOnce(PathBuf) -> Result<Options, String>,
) -> ExitCode {
    let Some(asked) = parse(words) else {
        eprintln!("{USAGE}");
        return ExitCode::from(NOT_JUDGED);
    };
    match judge(&asked, options) {
        Ok(said) => {
            for line in said.lines {
                println!("{}", one_line(&line));
            }
            ExitCode::from(said.code)
        }
        Err(CheckError(why)) => {
            eprintln!("hard-eng pin: {}", one_line(&why));
            ExitCode::from(NOT_JUDGED)
        }
    }
}

fn parse(words: &[&str]) -> Option<Asked> {
    let (mut root, mut base, mut is_write) = (None, None, false);
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let slot = match *flag {
            "--write" if !is_write => {
                is_write = true;
                continue;
            }
            "--root" => &mut root,
            "--base" => &mut base,
            _ => return None,
        };
        if slot.replace(*rest.next()?).is_some() {
            return None;
        }
    }
    Some(Asked {
        root: PathBuf::from(root.unwrap_or(".")),
        base: base?.to_owned(),
        is_write,
    })
}

impl Asked {
    fn root_flag(&self) -> String {
        if self.root == Path::new(".") {
            String::new()
        } else {
            format!(" --root {}", shell_word(&self.root))
        }
    }
}

/// The command that tells the cost of a new version.
pub(crate) fn step(base: &str, root_flag: &str) -> String {
    format!(
        "hard-eng pin --base {}{root_flag}",
        shell_word(Path::new(base))
    )
}

fn judge(
    asked: &Asked,
    options: impl FnOnce(PathBuf) -> Result<Options, String>,
) -> Result<Said, CheckError> {
    let root = asked.root.canonicalize().map_err(io)?;
    let git::Compared { asked: tip, from } = git::compared(&root, &asked.base)?;
    if git::read_project_file(&root, LOCK).is_none() && git::file_at(&root, &from, LOCK)?.is_none()
    {
        return Err(CheckError(format!(
            "there is no {LOCK} in this folder, so no version is named here"
        )));
    }
    if !is_moved(&root, &from).map_err(CheckError)? {
        let same = "the version does not move";
        if asked.is_write {
            return Err(CheckError(format!(
                "nothing is written, because {same}, and no command raises a first count without that"
            )));
        }
        return Ok(Said {
            lines: vec![format!("hard-eng pin: {same}")],
            code: 0,
        });
    }
    let ground = old::ground(&root, &from, &tip)?;
    let of_base = match of_commit(&root, &from, options)? {
        Ok(set) => set,
        Err(mut lines) => {
            lines.push("hard-eng pin: it is not known what this version finds on the base commit, because the run is not complete, so nothing is written".into());
            return Ok(Said {
                lines,
                code: NOT_JUDGED,
            });
        }
    };
    let tree = TreeHasher::new(&root).hash()?;
    let of_present = old::known(&root, &tree)?;
    let judged = old::judge(&ground.base, &of_base, of_present.as_ref()).map_err(CheckError)?;
    let mut said = told(&root, asked, (&from, &of_base), &ground, &judged)?;
    let others = others(&root, &from, &tree)?;
    if others > 0 {
        said.lines.push(format!(
            "this request changes {} too. Keep it to the repairs of this version, because it owes no old finding",
            some(others, "other file")
        ));
    }
    Ok(said)
}

/// The files that the request changes beside the first counts and those of a new program.
fn others(root: &Path, from: &str, tree: &str) -> Result<u64, CheckError> {
    let place = git::prefix(root)?;
    let changed = git::changed_between(root, from, tree, "")?;
    let is_own = |file: &String| {
        let file = file.strip_prefix(&place);
        file.is_some_and(|file| file == old::FILE || install::is_written(file))
    };
    let count = changed.iter().filter(|file| !is_own(file)).count();
    Ok(u64::try_from(count).unwrap_or(u64::MAX))
}

/// The findings of the base commit by this program, from its own checkout. The inner error holds
/// the lines of the jobs that stopped.
fn of_commit(
    root: &Path,
    commit: &str,
    options: impl FnOnce(PathBuf) -> Result<Options, String>,
) -> Result<Result<Set, Vec<String>>, CheckError> {
    let tree = git::tree_of(root, commit)?;
    if let Some(set) = old::known(root, &tree)? {
        return Ok(Ok(set));
    }
    clean_run::leftovers();
    let options = options(root.to_owned()).map_err(CheckError)?;
    println!("hard-eng pin: puts the base commit {commit} into a folder of its own");
    let bun = options.tools.bun.fresh_path()?;
    let no_unit: [&str; 0] = [];
    let prepared = booking::run(root, jobs::TEST, no_unit, |lease| {
        lease.partial();
        let prepared = Prepared::new(root, commit, &bun, |install| lease.output(install))?;
        resolve(prepared.root(), commit, |get| lease.output(get))?;
        Ok::<_, CheckError>(prepared)
    })?;
    println!("hard-eng pin: runs hard-eng whole there. In a large project this takes some minutes");
    let summary = whole::run(&Options {
        root: prepared.root().to_owned(),
        base: git::EMPTY_TREE.to_owned(),
        records: options.records.join("pin"),
        tools: Tools {
            store: None,
            ..options.tools
        },
    })?;
    if let Some(set) = old::known(root, &tree)? {
        return Ok(Ok(set));
    }
    let is_why =
        |line: &String| line.starts_with("stopped: ") || line.starts_with("old findings: ");
    let mut lines: Vec<String> = summary.lines.into_iter().filter(is_why).collect();
    if lines.is_empty() {
        lines.push("the files of the commit changed during the install or the run, so its findings are not stored. Next step: let Git ignore the folders that an install writes".into());
    }
    Ok(Err(lines))
}

/// The jobs of Dart read the packages that `pub get` names. It starts no code of a package.
fn resolve(
    root: &Path,
    commit: &str,
    mut start: impl FnMut(Command) -> std::io::Result<Output>,
) -> Result<(), CheckError> {
    for folder in dart_jobs::roots(root)? {
        let place = root.join(folder);
        if dart_format::resolved(&place) {
            continue;
        }
        let sdk = analyzer::dart_sdk(root, None)?;
        let program = sdk.flutter().unwrap_or_else(|| sdk.dart());
        let mut get = tool_command(&program, &place);
        get.args(["pub", "get"]);
        if git::is_project_file(&place, "pubspec.lock") {
            get.arg("--enforce-lockfile");
        }
        if !start(get).map_err(io)?.status.success() {
            return Err(CheckError(format!(
                "the Dart packages of the commit {commit} cannot be resolved. Next step: check out that commit in another folder with git worktree add, and run {} pub get there to see the reason",
                if sdk.flutter().is_some() {
                    "flutter"
                } else {
                    "dart"
                }
            )));
        }
    }
    Ok(())
}

fn row(one: &Judged) -> String {
    let Judged {
        rule, held, now, ..
    } = one;
    let said = match held {
        Some(Cohort { first, counted, .. }) => format!(
            "now {now}, first {first}, counted {counted}, allowed {}",
            one.allowed
        ),
        None => format!("now {now}, no first count, so none is allowed"),
    };
    let new = if one.fate == Fate::Kept {
        ""
    } else {
        ": new with this version"
    };
    format!("{rule}: {said}{new}")
}

fn is_of(rule: &str, job: &str) -> bool {
    rule.split(' ').next() == Some(job)
}

fn told(
    root: &Path,
    asked: &Asked,
    (from, of_base): (&str, &Set),
    ground: &old::Ground,
    judged: &[Judged],
) -> Result<Said, CheckError> {
    let has = |fate: Fate| judged.iter().any(|one| one.fate == fate);
    let mut lines = vec![format!(
        "hard-eng pin: {LOCK} names this program, and it finds {} on the base commit {from}",
        some(of_base.total(), "finding")
    )];
    for one in judged
        .iter()
        .filter(|one| one.held.is_some() || one.now > 0)
    {
        lines.push(row(one));
        if one.fate == Fate::Kept {
            continue;
        }
        let places = of_base.told(|rule| rule == one.rule);
        let more = places.len().saturating_sub(PLACES);
        lines.extend(
            places
                .into_iter()
                .take(PLACES)
                .map(|line| format!("  {line}")),
        );
        if more > 0 {
            lines.push(format!("  and {more} more"));
        }
        if one.fate == Fate::Cleared {
            lines.push("  repaired in this request, by the stored run of the present files".into());
        } else if is_of(&one.rule, jobs::LINT) {
            lines.push("  js-lint judges a changed file whole, so these stop the first change of each file named here".into());
        }
    }
    let own: Vec<String> = judged
        .iter()
        .filter(|one| one.beyond() > 0)
        .map(|one| {
            let (more, verb) = (one.beyond(), if one.beyond() == 1 { "is" } else { "are" });
            format!(
                "{}: the present files hold {}, so at least {} {verb} not old and {verb} of this request",
                one.rule,
                one.present.unwrap_or_default(),
                some(more, "finding")
            )
        })
        .collect();
    let is_own = !own.is_empty();
    lines.extend(own);
    if has(Fate::Repair) {
        lines.push(format!(
            "js-format and js-types are never counted as old here. Repair them in this request: hard-eng setup{0}, then hard-eng whole{0}",
            asked.root_flag()
        ));
    }
    if has(Fate::Never) {
        lines.push(format!(
            "a finding of the jobs secrets and switch-offs-added is never old. Clear it in this request, then run hard-eng whole{}",
            asked.root_flag()
        ));
    }
    let wanted = old::wanted(judged);
    let file = old::FILE;
    let present = ground.present.as_deref().unwrap_or_default();
    let mut is_held = old::fitting(judged, present).is_some();
    if asked.is_write && !is_held {
        old::renew(root, &wanted)?;
        lines.push(format!(
            "{file} is written. Next step: commit it with {LOCK}"
        ));
        is_held = true;
    } else if is_held && has(Fate::Counted) {
        lines.push(format!("{file} holds the first counts of this version"));
    } else if !is_held {
        let step = format!("{} --write", step(&asked.base, &asked.root_flag()));
        lines.push(if present == ground.base {
            format!("Next step: {step}, or repair the findings that are new with this version")
        } else {
            format!("{file} is not what this run gives. Next step: {step}")
        });
    }
    if !judged.iter().any(|one| one.fate != Fate::Kept) && !is_own {
        lines.push("hard-eng pin: this version finds nothing new on the base commit".into());
    }
    let is_free = is_held && !is_own && !has(Fate::Repair) && !has(Fate::Never);
    Ok(Said {
        lines,
        code: u8::from(!is_free),
    })
}
