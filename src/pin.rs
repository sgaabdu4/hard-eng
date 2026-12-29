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
use crate::plain::{first_of, one_line};
use crate::prepared::{Copies, Prepared, lend_python};
use crate::project::{FILE as SETTINGS, Project};
use crate::review_run::written_by_install;
use crate::secrets;
use crate::stack::find::split;
use crate::tools::{platform, sha256_hex};
use crate::verify::Tools;
use crate::version_only::joined;
use crate::version_only::number::Version;
use crate::whole::{self, some};
use crate::work::{CheckError, io, tool_command};
use crate::{analyzer, dart_format, dart_jobs};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

pub(crate) const USAGE: &str = "usage: hard-eng pin --base <commit> [--root <dir>] [--write]";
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
    let known = |builds: &Builds| -> BTreeSet<Option<(String, String)>> {
        let read = |(platform, build): (&String, &Build)| {
            let (repo, version) = of_address(platform, &build.address)?;
            Some((repo.to_owned(), version.to_owned()))
        };
        builds.iter().map(read).collect()
    };
    if known(after).len() > 1 {
        return Err(format!(
            "{LOCK} names more than one release. {}",
            whole_release()
        ));
    }
    let mut moved = after.iter().filter_map(|(name, build)| {
        let old = before.get(name)?;
        Some(old.program != build.program)
    });
    let Some(first) = moved.next() else {
        return Err(format!(
            "{LOCK} names no platform that the base commit names too, so the two versions cannot be compared. {}",
            whole_release()
        ));
    };
    if moved.any(|other| other != first) {
        return Err(format!(
            "{LOCK} names one program that moves and one that does not, so it names no single version. {}",
            whole_release()
        ));
    }
    // A platform that comes or goes beside a program that stays is of the same release, or it is
    // not known what it is.
    let is_same_release = release(before).is_ok_and(|old| release(after) == Ok(old));
    if !first && !before.keys().eq(after.keys()) && !is_same_release {
        return Err(format!(
            "{LOCK} takes a platform out or adds one, and the program of the others stays, so it names no single version. {}",
            whole_release()
        ));
    }
    Ok(first)
}

fn whole_release() -> String {
    format!("Next step: take each line of {LOCK} from one release")
}

/// A branch can hold an older lock file than its base, such as after a rebase by hand. When the
/// base names a release, the order of the two must be known.
pub(crate) fn refuse_older(before: &Builds, after: &Builds) -> Result<(), String> {
    let Ok((repo, old)) = release(before) else {
        return Ok(());
    };
    let Some(before) = Version::read(&old) else {
        return Ok(());
    };
    let (new_repo, new) = release(after).map_err(|why| {
        format!(
            "the base commit names hard-eng {old} of {repo}, and in {LOCK} of now {why}, so it is not known which is newer. {}",
            whole_release()
        )
    })?;
    if new_repo != repo {
        return Err(format!(
            "{LOCK} names a release of {new_repo}, and the base commit names one of {repo}, so it is not known which is newer. Next step: first name the same program at the new address, in a request of its own"
        ));
    }
    let Some(after) = Version::read(&new) else {
        return Err(format!(
            "the version {new} in {LOCK} is not of the form 1.2.3, so it is not known if it is newer than {old} of the base commit. {}",
            whole_release()
        ));
    };
    if after < before {
        return Err(format!(
            "{LOCK} names hard-eng {new}, and the base commit names {old}, which is newer. {}",
            from_base()
        ));
    }
    Ok(())
}

fn from_base() -> String {
    format!("Next step: take {LOCK} from the base branch")
}

/// Why the program of the lock file may not follow that of the base commit. A lock file that went
/// or that cannot be read is refused too, when the base commit has a good one.
pub(crate) fn refused(root: &Path, base: &str) -> Option<String> {
    let Locks { before, after, .. } = match seen(root, base) {
        Ok(Seen::Both(locks)) => locks,
        Ok(Seen::Still(_)) => return None,
        Err(why) => {
            let there = git::file_at(root, base, LOCK).ok().flatten()?;
            return read_builds(there).is_ok().then_some(why);
        }
    };
    let does_move = moves(&before, &after);
    does_move
        .and_then(|does_move| match does_move {
            true => refuse_older(&before, &after),
            false => Ok(()),
        })
        .err()
}

/// What the lock file of a commit pins, when that is not known to be this program or an older one.
pub(crate) fn later_than_this(root: &Path, commit: &str) -> Result<Option<String>, CheckError> {
    let Some(lock) = git::file_at(root, commit, LOCK)? else {
        return Ok(None);
    };
    let Ok(builds) = read_builds(lock) else {
        return Ok(Some(format!("a {LOCK} that this program cannot read")));
    };
    let version = release(&builds).ok().map(|(_, version)| version);
    let read = version.as_deref().and_then(Version::read);
    if read.is_some_and(|there| {
        Version::read(env!("CARGO_PKG_VERSION")).is_some_and(|own| there <= own)
    }) {
        return Ok(None);
    }
    let own = std::env::current_exe()
        .and_then(std::fs::read)
        .map_err(io)?;
    let own = sha256_hex(&own);
    let pinned = platform().and_then(|name| builds.get(name));
    if pinned.is_some_and(|pinned| pinned.program == own) {
        return Ok(None);
    }
    Ok(Some(version.map_or_else(
        || "another version of the program".to_owned(),
        |version| format!("hard-eng {version}"),
    )))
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

fn read_builds(bytes: Vec<u8>) -> Result<Builds, String> {
    let text = String::from_utf8(bytes).map_err(|_| "it is no UTF-8 text".to_owned())?;
    builds(&text)
}

/// The lock files of the base commit and of now.
struct Locks {
    before: Builds,
    after: Builds,
    /// The folder of the project on the base commit, when the request renames it.
    place: Option<String>,
}

/// What the two lock files say about the version.
enum Seen {
    Both(Locks),
    /// No version can move, and why.
    Still(&'static str),
}

const SAME: &str = "the version does not move";
const FIRST: &str = "the base commit has no lock file of this folder, so no version moves";
const BROKEN: &str = "the lock file of the base commit cannot be read, so no version moves";

fn seen(root: &Path, base: &str) -> Result<Seen, String> {
    let of_git = |error: git::GitError| error.0;
    let mut there = git::file_at(root, base, LOCK).map_err(of_git)?;
    let here = git::read_project_file(root, LOCK);
    let mut place = None;
    if there.is_none() && here.is_some() {
        let top = git::repository(root).map_err(of_git)?;
        let now = TreeHasher::new(root).hash().map_err(of_git)?;
        // How many files moved says nothing here: new files in the renamed folder would hide it.
        let now = git::files_at(&top, &now, ".").map_err(of_git)?;
        let gone = git::files_at(&top, base, ".")
            .map_err(of_git)?
            .into_iter()
            .filter(|file| file.ends_with(LOCK) && !now.contains(file))
            .filter_map(|file| Some(file.strip_suffix(LOCK)?.to_owned()))
            .filter(|from| from.is_empty() || from.ends_with('/'))
            .collect::<Vec<_>>();
        if let [from] = &gone[..] {
            there = git::file_at(&top, base, &format!("{from}{LOCK}")).map_err(of_git)?;
            place = Some(if from.is_empty() { "./" } else { from }.to_owned());
        } else if !gone.is_empty() {
            let names: Vec<String> = gone
                .iter()
                .map(|from| one_line(&format!("{from}{LOCK}")))
                .collect();
            return Err(format!(
                "the base commit has no {LOCK} in this folder, and this request takes away {}, so it is not known which one it follows. Next step: move each project folder in a request of its own",
                names.join(" and ")
            ));
        }
    }
    if there == here {
        return Ok(Seen::Still(SAME));
    }
    let Some(there) = there else {
        return Ok(Seen::Still(FIRST));
    };
    let here = here.ok_or_else(|| {
        format!(
            "there is no {LOCK} that is a regular file, and the base commit has one. {}",
            from_base()
        )
    })?;
    let after = read_builds(here)
        .map_err(|why| format!("{LOCK} is refused: {why}. {}", whole_release()))?;
    // A request that repairs a broken file must be able to pass.
    let Ok(before) = read_builds(there) else {
        return Ok(Seen::Still(BROKEN));
    };
    Ok(Seen::Both(Locks {
        before,
        after,
        place,
    }))
}

/// None when the request moves the program of the lock file, seen from the base commit, and else
/// why no version moves. When it moves, the running program must be the one that the present file
/// names.
fn stays(root: &Path, base: &str) -> Result<Option<&'static str>, String> {
    let Locks {
        before,
        after,
        place,
    } = match seen(root, base)? {
        Seen::Both(locks) => locks,
        Seen::Still(why) => return Ok(Some(why)),
    };
    if !moves(&before, &after)? {
        return Ok(Some(SAME));
    }
    refuse_older(&before, &after)?;
    if let Some(place) = place {
        return Err(format!(
            "this request moves the program and also the project folder, which was {} on the base commit. Next step: move the folder in a request of its own",
            one_line(&place)
        ));
    }
    const STEP: &str =
        "Next step: sh .he/fetch.sh .he/hard-eng.lock <new file>, then run that program";
    let name = platform().ok_or("this platform has no build of the program")?;
    let wanted = after
        .get(name)
        .ok_or_else(|| format!("{LOCK} has no line for {name}. {}", whole_release()))?;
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
    Ok(None)
}

pub(crate) fn is_moved(root: &Path, base: &str) -> Result<bool, String> {
    Ok(stays(root, base)?.is_none())
}

/// The version of each of the two lock files, where the address of its release names one.
pub(crate) fn versions(root: &Path, base: &str) -> Option<(Option<String>, Option<String>)> {
    let Ok(Seen::Both(locks)) = seen(root, base) else {
        return None;
    };
    let version = |builds: &Builds| release(builds).ok().map(|(_, version)| version);
    Some((version(&locks.before), version(&locks.after)))
}

/// What is not known about the order of the two versions. A later commit of the base can name a
/// newer release than the one where the branch started.
fn order(root: &Path, from: &str, tip: &str) -> Result<Option<String>, String> {
    let Some(after) = git::read_project_file(root, LOCK).and_then(|here| read_builds(here).ok())
    else {
        return Ok(None);
    };
    let at = |commit: &str| -> Result<Option<Builds>, String> {
        let bytes = git::file_at(root, commit, LOCK).map_err(|error| error.0)?;
        Ok(bytes.and_then(|bytes| read_builds(bytes).ok()))
    };
    if let Some(later) = at(tip)?.filter(|_| tip != from)
        && refuse_older(&later, &after).is_err()
    {
        return Err(format!(
            "a later commit of the base names another release in {LOCK}, and that of this request is older or its order is not known. Next step: bring the branch up to date"
        ));
    }
    let is_known = at(from)?.is_some_and(|before| {
        release(&before).is_ok_and(|(_, version)| Version::read(&version).is_some())
    });
    Ok((!is_known).then(|| {
        "It is not known if this version is newer, because the base commit names no release whose version can be read".into()
    }))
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
    let git::Compared {
        asked: tip, from, ..
    } = git::compared(&root, &asked.base)?;
    if git::read_project_file(&root, LOCK).is_none() && git::file_at(&root, &from, LOCK)?.is_none()
    {
        return Err(CheckError(format!(
            "there is no {LOCK} in this folder, so no version is named here"
        )));
    }
    if let Some(same) = stays(&root, &from).map_err(CheckError)? {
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
    let order = order(&root, &from, &tip).map_err(CheckError)?;
    let ground = old::ground(&root, &from, &tip)?;
    let of_base = match of_commit(&root, &from, options)? {
        Ok(set) => set,
        Err(mut lines) => {
            lines.push("hard-eng pin: it is not known what this version finds on the base commit, because the run is not complete, so nothing is written. A request that repairs this keeps the first counts of the base commit, and the check of the host judges it with them".into());
            return Ok(Said {
                lines,
                code: NOT_JUDGED,
            });
        }
    };
    let tree = TreeHasher::new(&root).hash()?;
    let of_present = old::known(&root, &tree)?;
    let judged = old::judge(&ground.base, &of_base, of_present.as_ref()).map_err(CheckError)?;
    let is_known = of_present.is_some();
    let mut said = told(
        &root,
        asked,
        (&from, &of_base),
        &ground,
        (&judged, is_known),
    )?;
    said.lines.extend(order);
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
    let top = git::repository(root)?;
    let written = written_by_install(&top, root, (from, tree))?;
    let is_own = |file: &String| {
        let name = file.strip_prefix(&place);
        written.contains(file)
            || name.is_some_and(|name| name == old::FILE || install::pin::FILES.contains(&name))
    };
    let count = changed.iter().filter(|file| !is_own(file)).count();
    Ok(u64::try_from(count).unwrap_or(u64::MAX))
}

/// The base commit can hold settings that this version refuses. Then they are those of now, which
/// this request repairs, else no request could ever move the version.
fn settings_of_now(root: &Path, place: &Path) -> Result<bool, CheckError> {
    let is_refused = |root: &Path| Project::optional(root).is_err();
    if !is_refused(place) || is_refused(root) {
        return Ok(false);
    }
    let to = place.join(SETTINGS);
    // The base commit can hold a link there, and a write would go through it.
    fs::remove_file(&to).map_err(io)?;
    if let Ok(text) = fs::read(root.join(SETTINGS)) {
        fs::write(to, text).map_err(io)?;
    }
    println!(
        "hard-eng pin: this version refuses the {SETTINGS} of the base commit, so it judges that commit with the present one"
    );
    Ok(true)
}

fn differs_only_in(place: &Path, files: &BTreeSet<String>) -> Result<bool, CheckError> {
    let changed = git::changes(place, "HEAD")?;
    Ok(changed.iter().all(|change| files.contains(&change.path)))
}

/// The findings of the base commit by this program, from its own checkout. The inner error holds
/// the lines of the jobs that stopped.
pub(crate) fn of_commit(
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
    let (prepared, mut written) = booking::run(root, jobs::TEST, no_unit, |lease| {
        lease.partial();
        let prepared = Prepared::new(root, commit, &bun, |install| lease.output(install))?;
        let locks = resolve(prepared.root(), commit, |get| lease.output(get))?;
        Ok::<_, CheckError>((prepared, locks))
    })?;
    let place = prepared.root();
    if settings_of_now(root, place)? {
        written.insert(SETTINGS.to_owned());
    }
    let generated = lend(root, place, commit)?;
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
    let judged = TreeHasher::new(place).hash()?;
    let has_changed = judged != tree && !differs_only_in(place, &written)?;
    if !has_changed {
        // The findings of the base commit are kept under its own tree, where `check` looks.
        if let Some(set) = old::known(root, &judged)? {
            set.save(root, &tree)?;
        }
    }
    if let Some(mut set) = old::known(root, &tree)? {
        let (changed, made) = changed_with(root, commit, &generated)?;
        if !made.is_empty() {
            old::save_lent(&set, root, &tree, made)?;
        }
        let left = set.leave_out(jobs::ANALYZE, &changed);
        if !left.is_empty() {
            println!(
                "hard-eng pin: this request changes what generated files are made from, and that commit was judged with those of now. So these are not counted as old: {}. When one of them is old, repair it here, or change that file in a request of its own",
                first_of(&left, PLACES)
            );
        }
        return Ok(Ok(set));
    }
    let is_why =
        |line: &String| line.starts_with("stopped: ") || line.starts_with("old findings: ");
    let mut lines: Vec<String> = summary.lines.into_iter().filter(is_why).collect();
    if has_changed {
        lines.insert(0, "the files of the commit changed during the install or the run, so its findings are not stored. Next step: let Git ignore what an install writes, or commit it, in a request that lands before this one".into());
    } else if !generated.is_empty() {
        lines.push("the generated files there are those of now. When this request also changes what they are made from, bring that change in a request of its own".into());
    }
    Ok(Err(lines))
}

/// A checkout has no file that a code generator wrote and no Python package, and without them a job stops.
fn lend(root: &Path, place: &Path, commit: &str) -> Result<BTreeSet<String>, CheckError> {
    let copies = Copies::read(root, &BTreeSet::from([commit]))?;
    let files = copies.lend(place)?;
    let mut lent = Vec::new();
    if !files.is_empty() {
        lent.push(some(files.len(), "generated file"));
    }
    if lend_python(root, place)? {
        lent.push("the Python packages".to_owned());
    }
    if !lent.is_empty() {
        println!(
            "hard-eng pin: judges that commit with {} of now, because Git holds none of its own",
            lent.join(" and ")
        );
    }
    if copies.none_because.is_some() {
        println!(
            "hard-eng pin: the project has too many files that Git ignores, so that commit gets none of them"
        );
    }
    Ok(files)
}

/// The files that changed since the commit and the Dart files that a generator made from one of them, as
/// `lib/a.g.dart` from `lib/a.dart`, and then the made ones alone. None when it made nothing from a changed file.
pub(crate) fn changed_with(
    root: &Path,
    commit: &str,
    generated: &BTreeSet<String>,
) -> Result<(BTreeSet<String>, BTreeSet<String>), CheckError> {
    let place = git::prefix(root)?;
    let now = TreeHasher::new(root).hash()?;
    let changed = git::changed_between(root, commit, &now, &place)?;
    let mut changed: BTreeSet<String> = changed
        .iter()
        .filter_map(|file| Some(file.strip_prefix(&place)?.to_owned()))
        .collect();
    let is_made_new = |file: &&String| {
        let (folder, name) = split(file);
        let stem = name.strip_suffix(".dart").unwrap_or_default();
        let mut stems = stem.match_indices('.').filter_map(|(at, _)| stem.get(..at));
        stems.any(|stem| changed.contains(&joined(folder, &format!("{stem}.dart"))))
    };
    let made: BTreeSet<String> = generated.iter().filter(is_made_new).cloned().collect();
    if made.is_empty() {
        changed.clear();
    }
    changed.extend(made.iter().cloned());
    Ok((changed, made))
}

/// The jobs of Dart read the packages that `pub get` names, each package its own list. It starts no
/// code of a package. A package of a workspace takes the list of the workspace above it. The answer names the lock
/// files that `pub get` may have written: a package can have none, or one that does not fit.
fn resolve(
    root: &Path,
    commit: &str,
    mut start: impl FnMut(Command) -> std::io::Result<Output>,
) -> Result<BTreeSet<String>, CheckError> {
    let is_member = |folder: &String| {
        let spec = git::read_project_file(&root.join(folder), "pubspec.yaml");
        spec.is_some_and(|spec| crate::version_only::is_member(&spec))
    };
    let (members, own): (Vec<String>, Vec<String>) =
        dart_jobs::packages(root)?.into_iter().partition(is_member);
    let lock_of = |folder: &String| match folder.as_str() {
        "" => "pubspec.lock".to_owned(),
        _ => format!("{folder}/pubspec.lock"),
    };
    let locks = own.iter().map(lock_of).collect();
    let own = own.iter().map(|folder| (folder, false));
    for (folder, is_member) in own.chain(members.iter().map(|folder| (folder, true))) {
        let place = root.join(folder);
        if dart_format::has_list(&place) || is_member && dart_format::resolved(&place) {
            continue;
        }
        let sdk = analyzer::dart_sdk(root, None)?;
        let program = sdk.flutter().unwrap_or_else(|| sdk.dart());
        let has_lock = git::is_project_file(&place, "pubspec.lock");
        // The `example` folder is a package of its own here, with its own lock file.
        let mut get = tool_command(&program, &place);
        get.args(["pub", "get", "--no-example"]);
        if has_lock {
            get.arg("--enforce-lockfile");
        }
        let done = start(get).map_err(io)?;
        let mut is_resolved = done.status.success();
        if !is_resolved && has_lock && does_not_fit(&done) {
            // The base commit is landed, so no request can repair its lock file.
            let mut get = tool_command(&program, &place);
            get.args(["pub", "get", "--no-example"]);
            is_resolved = start(get).map_err(io)?.status.success();
            if is_resolved {
                println!(
                    "hard-eng pin: the pubspec.lock of the base commit in the folder {} does not fit its pubspec.yaml, so that commit is judged with the packages that pubspec.yaml allows today",
                    shown(folder)
                );
            }
        }
        if !is_resolved {
            return Err(CheckError(format!(
                "the Dart packages of the commit {commit} cannot be resolved in the folder {}. Next step: check out that commit in another folder with git worktree add, and run {} pub get there to see the reason",
                shown(folder),
                if sdk.flutter().is_some() {
                    "flutter"
                } else {
                    "dart"
                }
            )));
        }
    }
    Ok(locks)
}

fn shown(folder: &str) -> &str {
    if folder.is_empty() { "." } else { folder }
}

/// What pub says when a lock file does not hold what `pubspec.yaml` asks for. A package with other bytes than the lock
/// names, or a server that does not answer, has other words.
fn does_not_fit(done: &Output) -> bool {
    let words = b"Unable to satisfy `pubspec.yaml` using `pubspec.lock`.";
    let mut said = done.stderr.windows(words.len());
    said.any(|part| part == words)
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

fn told(
    root: &Path,
    asked: &Asked,
    (from, of_base): (&str, &Set),
    ground: &old::Ground,
    (judged, is_known): (&[Judged], bool),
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
            git::root_flag(&asked.root)
        ));
    }
    if has(Fate::Never) {
        lines.push(format!(
            "a finding of the jobs secrets and switch-offs-added is never old. Clear it in this request, then run hard-eng whole{}",
            git::root_flag(&asked.root)
        ));
        let is_address = |one: &Judged| {
            one.fate == Fate::Never
                && secrets::ADDRESS_RULES
                    .iter()
                    .any(|rule| one.rule.ends_with(rule))
        };
        if judged.iter().any(is_address) {
            lines.push("A made-up login passes in an address at a host that is reserved for examples, such as db.example.com".into());
        }
    }
    let wanted = old::wanted(judged);
    let file = old::FILE;
    let present = ground.present.as_deref().unwrap_or_default();
    let mut is_held = old::fitting(judged, present).is_some();
    if !is_known {
        lines.push(format!(
            "It is not known if this request brings a finding of its own, because no finished run of hard-eng whole is stored for the present files. Next step: hard-eng whole{}, then this command again",
            git::root_flag(&asked.root)
        ));
    }
    if asked.is_write && !is_held {
        old::renew(root, &wanted)?;
        lines.push(format!(
            "{file} is written. Next step: commit it with {LOCK}"
        ));
        is_held = true;
    } else if is_held && has(Fate::Counted) {
        lines.push(format!("{file} holds the first counts of this version"));
    } else if !is_held {
        let step = format!(
            "{} --write",
            step(&asked.base, &git::root_flag(&asked.root))
        );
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
    // With `--write` the answer is that the file is written, and that changes the present files.
    let code = if is_free && !is_known && !asked.is_write {
        NOT_JUDGED
    } else {
        u8::from(!is_free)
    };
    Ok(Said { lines, code })
}
