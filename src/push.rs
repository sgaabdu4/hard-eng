//! What the pre-push hook of Git runs. No test, lint or install starts here: each pushed branch is
//! judged from the records of `check` and `verify` with a secret scan of its history, or by the scan alone.

mod versions;

use crate::deploy_start::WORK;
use crate::git::{self, MergeBaseError, TreeHasher, shell_word, short};
use crate::install::old_version;
use crate::jobs;
use crate::of_tree::OfTree;
use crate::pin_files;
use crate::private::PrivateFolder;
use crate::project::Project;
use crate::report::{Location, Outcome};
use crate::small_change::{is_documents, parts};
use crate::supply::SecretScanner;
use crate::work::{CheckError, Summary, io};
use crate::{
    cli, forms, hook, owed, pin, plain, plan_owed, project, secrets, settled_review, signed,
    stored_proof, version_only,
};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use versions::{Pushed, Step, written};

const MOST_COMMITS: usize = 100;
/// Commits that may follow a pushed branch of the most commits, so that it can repair its own checks.
const REPAIRS: usize = 10;
const AGAIN: &str = "then push again.";

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let (root, remote) = match words {
        ["--root", root, remote, _] => (*root, *remote),
        [remote, _] => (".", *remote),
        _ => {
            eprintln!("usage: hard-eng {}", cli::usage_of("push"));
            return ExitCode::from(2);
        }
    };
    let done = without_git_variables(words).unwrap_or_else(|| {
        git::stop_fetches();
        let mut refs = String::new();
        std::io::stdin().read_to_string(&mut refs).map_err(io)?;
        let summary = run(Path::new(root), remote, &refs)?;
        for line in &summary.lines {
            if summary.passed {
                println!("{line}");
            } else {
                eprintln!("{line}");
            }
        }
        Ok(u8::from(!summary.passed))
    });
    match done {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("hard-eng push: refused, {error}");
            ExitCode::FAILURE
        }
    }
}

/// Git points each child of a hook at the repository and hands it the settings of `git -c`, so the
/// program starts again without those variables, and gives the exit code of that start.
fn without_git_variables(words: &[&str]) -> Option<Result<u8, CheckError>> {
    std::env::var_os("GIT_EXEC_PATH")?;
    Some((|| {
        let mut again = Command::new(std::env::current_exe().map_err(io)?);
        again.arg("push").args(words).env_remove("GIT_EXEC_PATH");
        for name in git::local_vars(Path::new("."))? {
            again.env_remove(name);
        }
        let status = again.status().map_err(io)?;
        Ok(status
            .code()
            .and_then(|code| code.try_into().ok())
            .unwrap_or(1))
    })())
}

/// One line of what Git gives the hook.
struct Update<'a> {
    local: &'a str,
    commit: &'a str,
    remote: &'a str,
    remote_commit: &'a str,
}

fn is_none(commit: &str) -> bool {
    commit.bytes().all(|byte| byte == b'0')
}

impl<'a> Update<'a> {
    fn read(line: &'a str) -> Result<Self, CheckError> {
        // The local name is what the person typed, which can hold spaces, so the line is read from its end.
        let mut words = line.rsplitn(4, ' ');
        match (words.next(), words.next(), words.next(), words.next()) {
            (Some(remote_commit), Some(remote), Some(commit), Some(local))
                if forms::is_object_id(commit)
                    && forms::is_object_id(remote_commit)
                    && remote.starts_with("refs/") =>
            {
                Ok(Self {
                    local,
                    commit,
                    remote,
                    remote_commit,
                })
            }
            _ => Err(CheckError(format!(
                "Git gave a line of refs that is not understood: {line:?}"
            ))),
        }
    }

    /// The branch that gets a commit. A deleted ref and a ref that is no branch get none to judge.
    fn branch(&self) -> Option<&'a str> {
        let name = self.remote.strip_prefix("refs/heads/")?;
        (!is_none(self.commit)).then_some(name)
    }

    /// The branch that the remote holds already, and that gets another commit or is deleted.
    fn changed(&self) -> Option<&'a str> {
        let name = self.remote.strip_prefix("refs/heads/")?;
        (!is_none(self.remote_commit)).then_some(name)
    }
}

/// Refuses each direct change of a base branch, also a forced one and one by a person.
fn of_a_base(updates: &[Update<'_>], bases: &[String]) -> Option<Summary> {
    let lines: Vec<String> = updates
        .iter()
        .filter_map(|update| {
            let name = update.changed()?;
            let is_base = bases.iter().any(|base| base == name);
            is_base.then(|| if is_none(update.commit) {
                format!("hard-eng push: {name}: refused, this deletes the base branch. Next step: leave that branch in place.")
            } else {
                format!("hard-eng push: {name}: refused, this changes the base branch with no pull request. Next step: run `git switch -c <task branch>`, push that branch and open a pull request.")
            })
        })
        .collect();
    (!lines.is_empty()).then_some(Summary {
        passed: false,
        lines,
    })
}

fn passed(line: String) -> Summary {
    Summary {
        passed: true,
        lines: vec![line],
    }
}

fn run(root: &Path, remote: &str, refs: &str) -> Result<Summary, CheckError> {
    let updates: Vec<Update<'_>> = refs.lines().map(Update::read).collect::<Result<_, _>>()?;
    if updates.is_empty() {
        return Ok(passed(
            "hard-eng push: Git named no ref, so nothing was judged".into(),
        ));
    }
    let branches: Vec<(&Update<'_>, &str)> = updates
        .iter()
        .filter_map(|update| Some((update, update.branch()?)))
        .collect();
    let full = root.canonicalize();
    let is_of_origin = remote == "origin";
    let changes = updates.iter().any(|update| update.changed().is_some());
    let mut work = None;
    if let Ok(full) = &full
        && (changes || is_of_origin && !branches.is_empty())
    {
        let default = git::origin_default(full)?;
        work = match &default {
            Some(default) => Work::of(full, default)?,
            None => None,
        };
        let own = match is_of_origin {
            true => None,
            false if git::has_remote(full, remote)? => git::remote_default(full, remote)?,
            false => None,
        };
        let base = work.as_ref().map(|work| work.named.clone()).or(default);
        let bases: Vec<String> = base.into_iter().chain(own).collect();
        if let Some(refused) = of_a_base(&updates, &bases) {
            return Ok(refused);
        }
    }
    if branches.is_empty() {
        return Ok(passed(
            "hard-eng push: no branch gets a commit, so nothing is judged".into(),
        ));
    }
    let full = full.map_err(|error| {
        CheckError(format!(
            "the project folder {} is not in the checked-out files: {error}. Next step: check out a branch that holds it, or, when the project is gone, take its line out of the pre-push hook, {AGAIN}",
            git::shown(root)
        ))
    })?;
    let is_all_new = branches
        .iter()
        .all(|(update, _)| is_none(update.remote_commit));
    let push = Push {
        root,
        top: git::repository(&full)?,
        default: Default::of(&full, remote, is_all_new)?,
        work: work.filter(|_| is_of_origin),
        full,
        remote,
    };
    let mut all = Summary {
        passed: true,
        lines: Vec::new(),
    };
    let mut clean: BTreeMap<Judged<'_>, &str> = BTreeMap::new();
    for (update, name) in branches {
        let branch = Branch { update, name };
        // These two names have a base of their own, and so does one that Git's setting sends to the default branch. Their
        // judgement counts for no other name.
        let own = push
            .work
            .as_ref()
            .is_some_and(|work| name == work.default || name == work.named)
            || push
                .target_setting(&branch)?
                .is_some_and(|(_, is_named)| is_named);
        let id = (update.commit, branch.is_proto(), own.then_some(name));
        let judged = match clean.get(&id) {
            Some(first) => branch.passed(&format!("the same commit as {first}")),
            None => push.judge(&branch)?,
        };
        if judged.passed {
            clean.entry(id).or_insert(name);
        }
        all.passed &= judged.passed;
        all.lines.extend(judged.lines);
    }
    Ok(all)
}

/// What this clone knows of the branches of a remote that it has a name for.
#[derive(PartialEq)]
pub(crate) enum RemoteHead {
    Named(String),
    /// Branches are known, and none is named as the default.
    Unnamed,
    /// No branch is known, as before the first push.
    NoBranch,
}

pub(crate) fn remote_head(root: &Path, remote: &str) -> Result<RemoteHead, git::GitError> {
    Ok(match git::remote_default(root, remote)? {
        Some(name) => RemoteHead::Named(name),
        None if git::has_remote_branches(root, remote)? => RemoteHead::Unnamed,
        None => RemoteHead::NoBranch,
    })
}

/// The commit, whether its name is a proto branch, and the name when it has a base of its own.
type Judged<'a> = (&'a str, bool, Option<&'a str>);

/// What is known here about the default branch of the remote.
enum Default {
    Tip(String),
    /// The remote has no branch yet, as far as this clone can tell.
    Empty,
    Unknown(String),
}

impl Default {
    fn of(root: &Path, remote: &str, is_all_new: bool) -> Result<Self, CheckError> {
        let is_named = git::has_remote(root, remote)?;
        let word = shell_word(Path::new(remote));
        let step = format!(
            "run `git fetch {word}` and `git remote set-head {word} --auto`. When Git finds no HEAD there, run `git remote set-branches --add {word} <default branch>`, `git fetch {word}` and `git remote set-head {word} <default branch>`,"
        );
        if is_named {
            match remote_head(root, remote)? {
                RemoteHead::Named(name) => {
                    let tip = git::resolve(root, &format!("refs/remotes/{remote}/{name}"));
                    return Ok(tip.map_or(Self::Unknown(step), Self::Tip));
                }
                RemoteHead::Unnamed => return Ok(Self::Unknown(step)),
                RemoteHead::NoBranch => {}
            }
        }
        Ok(match (is_all_new, is_named) {
            (true, _) => Self::Empty,
            (false, true) => Self::Unknown(step),
            // The address of a remote can hold a password, so it is not printed.
            (false, false) => Self::Unknown(
                "give the address a name with `git remote add`, run `git fetch` and `git remote set-head <name> --auto`, and push to that name,".into(),
            ),
        })
    }
}

/// The branch that the work of this project goes to, when `hard-eng.json` of the default branch of
/// `origin` names another one.
struct Work {
    default: String,
    named: String,
    tip: Option<String>,
}

impl Work {
    fn of(root: &Path, default: &str) -> Result<Option<Self>, CheckError> {
        let text = |rev: &str, name: &str| -> Result<Option<String>, git::GitError> {
            let file = git::file_at(root, rev, name)?;
            Ok(file.and_then(|file| String::from_utf8(file).ok()))
        };
        let names = |rev: &str| -> Result<Option<String>, git::GitError> {
            Ok(text(rev, project::FILE)?.and_then(|text| project::named_base(&text)))
        };
        let landed = format!("refs/remotes/origin/{default}");
        // The file of the pushed branch could name that branch itself, and nothing would be left.
        let named = match names(&landed)? {
            Some(named) => Some(named),
            // Before the first release only the work branch holds the field, and there it names itself.
            // The first push of a move finds the name in the older settings that the default branch holds.
            None => match names("HEAD")? {
                Some(own) => {
                    let itself = names(&format!("refs/remotes/origin/{own}")).ok().flatten();
                    let older = text(&landed, old_version::GATES)?;
                    let older = older.and_then(|text| old_version::named_base(&text));
                    [itself, older].contains(&Some(own.clone())).then_some(own)
                }
                None => None,
            },
        };
        // A proto branch is pushed with no rule, so it is the base of nothing.
        let named = named.filter(|named| named != default && !is_proto(named));
        Ok(named.map(|named| {
            let tip = git::resolve(root, &format!("refs/remotes/origin/{named}")).ok();
            Self {
                default: default.to_owned(),
                named,
                tip,
            }
        }))
    }
}

/// What the pushed commit is compared with.
struct Base {
    /// The shared commit, or the empty tree.
    id: String,
    /// None when no commit is shared.
    commit: Option<String>,
    is_empty_remote: bool,
}

struct Branch<'a> {
    update: &'a Update<'a>,
    name: &'a str,
}

impl Branch<'_> {
    fn passed(&self, words: &str) -> Summary {
        passed(format!("hard-eng push: {}: pass, {words}", self.name))
    }

    fn refused(&self, words: &str) -> Summary {
        Summary {
            passed: false,
            lines: vec![format!("hard-eng push: {}: refused, {words}", self.name)],
        }
    }

    fn is_proto(&self) -> bool {
        is_proto(self.name)
    }
}

/// The default branch as the target of a request, when requests go to another branch. A release goes there.
struct IntoDefault<'a> {
    name: &'a str,
    shared: String,
    /// `gh pr create` reads the target of a request from this setting of Git too.
    setting: String,
    is_named: bool,
}

struct Push<'a> {
    /// As the hook line names it, for the commands that are told.
    root: &'a Path,
    full: PathBuf,
    top: PathBuf,
    remote: &'a str,
    default: Default,
    work: Option<Work>,
}

pub(crate) fn is_proto(branch: &str) -> bool {
    matches!(branch.split_once('/'), Some(("proto", _)))
}

impl Push<'_> {
    /// The base, or why it is not known.
    fn base(&self, commit: &str, name: &str) -> Result<Result<Base, String>, CheckError> {
        let empty = || git::compared(&self.full, git::EMPTY_TREE).map(|none| none.from);
        let shared = |id: String| Base {
            commit: Some(id.clone()),
            id,
            is_empty_remote: false,
        };
        let of_work = match &self.work {
            Some(work) if name != work.default => match &work.tip {
                Some(tip) => Some(tip),
                // The first push of that branch itself has no tip of its own yet.
                None if name == work.named => None,
                None => {
                    return Ok(Err(format!(
                        "{} names the base branch {}, which is not known here. Next step: run `{}`, {AGAIN}",
                        project::FILE,
                        plain::one_line(&work.named),
                        hook::fetch_step(&work.named)
                    )));
                }
            },
            _ => None,
        };
        let default = match of_work {
            Some(tip) => &Default::Tip(tip.clone()),
            None => &self.default,
        };
        let tip = match default {
            Default::Tip(tip) => tip,
            Default::Empty => {
                return Ok(Ok(Base {
                    id: empty()?,
                    commit: None,
                    is_empty_remote: true,
                }));
            }
            Default::Unknown(step) => {
                let remote = if git::has_remote(&self.full, self.remote)? {
                    self.remote
                } else {
                    "the remote"
                };
                return Ok(Err(format!(
                    "the default branch of {remote} is not known here, so the changes of this branch are not known. Next step: {step} {AGAIN}"
                )));
            }
        };
        Ok(match git::merge_base(&self.full, commit, tip) {
            Ok(one) => Ok(shared(one)),
            Err(MergeBaseError::Several) => Ok(shared(tip.clone())),
            Err(MergeBaseError::None) if git::is_shallow(&self.full) => Err(format!(
                "this checkout holds only a part of the history. Next step: run `git fetch --unshallow`, {AGAIN}"
            )),
            Err(MergeBaseError::None) => Ok(Base {
                id: empty()?,
                commit: None,
                is_empty_remote: false,
            }),
            Err(MergeBaseError::BadCommit) => Err(format!("{commit} is not a commit")),
            Err(MergeBaseError::Git(error)) => return Err(error.into()),
        })
    }

    fn judge(&self, branch: &Branch<'_>) -> Result<Summary, CheckError> {
        let commit = git::resolve(&self.full, branch.update.commit)?;
        let base = match self.base(&commit, branch.name)? {
            Ok(base) => base,
            Err(why) => return Ok(branch.refused(&why)),
        };
        if let Some(why) = signed::at(&self.full, base.commit.as_deref(), &commit)? {
            return Ok(branch.refused(&format!("{why}, {AGAIN}")));
        }
        if branch.is_proto() {
            let words = "a proto branch, so only the secret scan of its added lines ran";
            return self.scanned_alone(branch, &base, &commit, words);
        }
        if !base.is_empty_remote
            && let Some(refusal) = self.too_long(branch, &base, &commit)?
        {
            return Ok(refusal);
        }
        let edits = git::edits_between(&self.full, &base.id, &commit)?;
        if edits.is_empty() {
            return self.scanned_alone(branch, &base, &commit, "no file changed since the base");
        }
        if is_documents(&edits, &parts(&self.full, &commit, &edits)?) {
            let words = "only documents changed, so nothing is verified beyond the secret scan of the added lines";
            return self.scanned_alone(branch, &base, &commit, words);
        }
        if base.is_empty_remote {
            let strange = pin_files::of_first_push(&self.full)?;
            if !strange.is_empty() {
                let mut refused =
                    branch.refused("files of Hard Eng are not as install writes them");
                refused.lines.extend(strange);
                return Ok(refused);
            }
        }
        let bases = self.bases(&base);
        // The two read different things, so the push does not get longer.
        let (told, open) = std::thread::scope(|scope| {
            let open = scope.spawn(|| match &bases {
                Ok(bases) => {
                    let pushed = (&*base.id, &*commit, branch.name);
                    settled_review::owed_at_push(&self.full, bases, pushed, &edits)
                }
                Err(_) => Ok(Vec::new()),
            });
            let told = self.stored(branch, &base, &commit);
            (told, open.join())
        });
        let mut told = told?;
        // Told beside each answer. It stops nothing.
        told.lines.extend(version_only::pushed_native_locks(
            self.root,
            &self.full,
            (&base.id, &commit),
            edits.iter().map(|edit| edit.path.as_str()),
        ));
        // Another branch has no say: compared with one from before the move, all of this is a first version.
        match plan_owed::missing(&self.full, (&base.id, &commit), edits) {
            Ok(Some(why)) => told.lines.push(format!(
                "no plan yet: the change is big, because {why}. A merge needs a criteria file. Next step: {}",
                plan_owed::NEXT
            )),
            Ok(None) => {}
            Err(error) => told.lines.push(format!("no plan is looked for: {error}")),
        }
        let owed = bases.and_then(|bases| stored_proof::owed_at_push(&self.full, &bases, &commit));
        match owed {
            Ok(lines) => told.lines.extend(lines),
            Err(error) => told.lines.push(format!(
                "not proved yet: the criteria files cannot be judged: {error}"
            )),
        }
        let open = open.map_err(|_| CheckError("the reader of the reviews stopped".into()))?;
        match open {
            Ok(lines) => told.lines.extend(lines),
            Err(error) => told.lines.push(format!(
                "not settled yet: it is not known if a review is owed: {error}"
            )),
        }
        Ok(told)
    }

    /// The commits that a pull request of this branch can be compared with, those of the base branch that the project names first.
    fn bases(&self, base: &Base) -> Result<Vec<String>, CheckError> {
        let Some(shared) = &base.commit else {
            return Ok(Vec::new());
        };
        let mut found = Vec::new();
        let named = Project::base_branch(&self.full).map_err(|why| CheckError(why.to_string()))?;
        if let Some(name) = named
            && let Ok(tip) =
                git::resolve(&self.full, &format!("refs/remotes/{}/{name}", self.remote))
        {
            found.extend(git::merge_base(&self.full, &tip, shared).ok());
            found.push(tip);
        }
        found.push(shared.clone());
        if let Default::Tip(tip) = &self.default {
            found.push(tip.clone());
        }
        let mut seen = BTreeSet::new();
        found.retain(|one| seen.insert(one.clone()));
        Ok(found)
    }

    fn too_long(
        &self,
        branch: &Branch<'_>,
        base: &Base,
        commit: &str,
    ) -> Result<Option<Summary>, CheckError> {
        let commits = git::commits(&self.full, base.commit.as_deref(), commit)?;
        let Some((last, _)) = commits.get(MOST_COMMITS - 1) else {
            return Ok(None);
        };
        if commits.len() <= MOST_COMMITS || self.repairs_pushed(branch, &commits)? {
            return Ok(None);
        }
        let part = shell_word(Path::new(&format!("{}-part-1", branch.name)));
        let mut refused = branch.refused(&format!(
            "{} commits since the base, and more than {MOST_COMMITS} are too many for one pull request (a pushed branch within the limit may take {REPAIRS} more). Next step: {}split the branch. Run `git switch -c {part} {}`, check and push that part, and merge it first.",
            commits.len(),
            self.unnamed_work(branch, &commits, commit)?,
            short(last)
        ));
        refused.lines.extend(self.saved_alone(branch, commit)?);
        Ok(Some(refused))
    }

    /// Whether the commits over the limit only follow this branch as it was pushed within it, such as repairs of its own checks.
    fn repairs_pushed(
        &self,
        branch: &Branch<'_>,
        commits: &[(String, Vec<String>)],
    ) -> Result<bool, CheckError> {
        let pushed = format!("refs/remotes/{}/{}", self.remote, branch.name);
        let Ok(tip) = git::resolve(&self.full, &pushed) else {
            return Ok(false);
        };
        // Only a branch pushed at the limit or over it takes the repairs; one pushed well within it keeps the limit. A branch over
        // the limit was only pushed with such repairs, so each later push may finish them.
        let at = commits.iter().position(|(one, _)| *one == tip);
        Ok(commits.len() <= MOST_COMMITS + REPAIRS && at.is_some_and(|at| at + 1 >= MOST_COMMITS))
    }

    /// A branch such as `develop` that already holds a part of these commits, when no file names it as the base branch.
    fn unnamed_work(
        &self,
        branch: &Branch<'_>,
        commits: &[(String, Vec<String>)],
        commit: &str,
    ) -> Result<String, CheckError> {
        if self.work.is_some() || self.remote != "origin" {
            return Ok(String::new());
        }
        for name in WORK {
            let Ok(tip) = git::resolve(&self.full, &format!("refs/remotes/{}/{name}", self.remote))
            else {
                continue;
            };
            let shared = git::merge_base(&self.full, commit, &tip).ok();
            if !shared.is_some_and(|shared| commits.iter().any(|(id, _)| *id == shared)) {
                continue;
            }
            let own = if branch.name == name {
                format!(". Push it as another branch then, and open a pull request into {name}")
            } else {
                String::new()
            };
            return Ok(format!(
                "when the work goes to {name} first, say so on the default branch, with a small pull request that sets `\"base_branch\": \"{name}\"` in {}; a new file needs `\"schema_version\": 1` too, and the host must still ask for a pull request there. Then run `git fetch origin`, and this branch is counted from {name}{own}. Else ",
                project::FILE
            ));
        }
        Ok(String::new())
    }

    /// How work that is not ready gets to the remote all the same. The address of a remote can hold a password, so
    /// only a name is told.
    fn saved_alone(&self, branch: &Branch<'_>, commit: &str) -> Result<Option<String>, CheckError> {
        if !git::has_remote(&self.full, self.remote)? {
            return Ok(None);
        }
        let to = format!("{}:refs/heads/proto/{}", short(commit), branch.name);
        Ok(Some(format!(
            "Only to save unfinished work: `git push {} {}` scans for secrets and checks nothing else. No request from a proto branch is merged, and everyone who can read the repository sees it.",
            shell_word(Path::new(self.remote)),
            shell_word(Path::new(&to))
        )))
    }

    /// With no stored result, only the program that runs judges the commit, so it may not be an
    /// older one than the commit pins.
    fn scanned_alone(
        &self,
        branch: &Branch<'_>,
        base: &Base,
        commit: &str,
        words: &str,
    ) -> Result<Summary, CheckError> {
        let Some(pinned) = pin::later_than_this(&self.full, commit)? else {
            return self.scanned(branch, base, commit, words);
        };
        Ok(branch.refused(&format!(
            "{} pins {pinned}, and the program that runs here is not that one, so it is not judged here. Next step: {}",
            short(commit),
            self.step_to(branch, commit)?
        )))
    }

    /// How a push of this commit is judged with its own files.
    fn step_to(&self, branch: &Branch<'_>, commit: &str) -> Result<String, CheckError> {
        if git::resolve(&self.full, "HEAD")? == commit {
            let own = self.root.join(".he");
            let own = shell_word(own.strip_prefix(".").unwrap_or(&own));
            return Ok(format!("run `git stash push -- {own}`, {AGAIN}"));
        }
        if let Some((folder, _)) = git::branches_checked_out(&self.full, commit)?.first() {
            return Ok(format!(
                "run the same push in {}, which has this commit checked out.",
                shell_word(folder)
            ));
        }
        let back = match branch.update.local.strip_prefix("refs/heads/") {
            Some(name) => format!("git switch {}", shell_word(Path::new(name))),
            None => format!("git switch --detach {}", short(commit)),
        };
        Ok(format!("run `{back}`, {AGAIN}"))
    }

    /// Judges by the secret scan alone, on the added lines of each pushed commit.
    fn scanned(
        &self,
        branch: &Branch<'_>,
        base: &Base,
        commit: &str,
        words: &str,
    ) -> Result<Summary, CheckError> {
        let folder = PrivateFolder::create(&git::temp_dir(), "hard-eng-push").map_err(io)?;
        let steps = Step::of(&self.top, base, commit)?;
        let whole = Step::whole(base, commit);
        let read = steps.iter().chain([&whole]);
        let pushed = Pushed::write(folder.path(), written(&self.top, read)?)?;
        self.judged_by_scan(branch, base, folder.path(), &pushed, words)
    }

    /// The scan beside a stored pass of the secret job. That job read what `HEAD` adds in the
    /// project folder, so the scan reads the rest: older versions and files outside that folder.
    fn history(
        &self,
        branch: &Branch<'_>,
        base: &Base,
        commit: &str,
        words: &str,
    ) -> Result<Summary, CheckError> {
        let mut judged = written(&self.top, [&Step::whole(base, commit)])?;
        judged.retain(|version| self.top.join(&version.path).starts_with(&self.full));
        let mut versions = written(&self.top, &Step::of(&self.top, base, commit)?)?;
        versions.retain(|version| !judged.iter().any(|whole| whole.holds(version)));
        let folder = PrivateFolder::create(&git::temp_dir(), "hard-eng-push").map_err(io)?;
        let pushed = Pushed::write(folder.path(), versions)?;
        self.judged_by_scan(branch, base, folder.path(), &pushed, words)
    }

    fn judged_by_scan(
        &self,
        branch: &Branch<'_>,
        base: &Base,
        folder: &Path,
        pushed: &Pushed,
        words: &str,
    ) -> Result<Summary, CheckError> {
        if pushed.added.lines.is_empty() && pushed.added.unknown.is_empty() {
            return Ok(branch.passed(words));
        }
        let scanner = match SecretScanner::find(true, crate::tools::Proof::Content)? {
            Ok(scanner) => scanner,
            Err(owed) => {
                return Ok(branch.refused(&format!(
                    "the secret scan did not run: {}. Next step: run `{}`, {AGAIN}",
                    owed.said, owed.command
                )));
            }
        };
        let (outcome, _, texts) = scanner.scan(&self.full, (folder, None), (&pushed.added, &[]))?;
        Ok(match outcome {
            Outcome::Pass => branch.passed(words),
            Outcome::Invalid(why) => branch.refused(&format!(
                "the secret scan cannot be trusted: {why}. Next step: repair that, {AGAIN}"
            )),
            Outcome::Findings { locations, .. } => {
                let mut new = Vec::new();
                for place in &locations {
                    if !self.is_old(base, place, &texts)? {
                        new.push(place);
                    }
                }
                if new.is_empty() {
                    return Ok(branch.passed(words));
                }
                let mut refused = branch.refused(
                    "the pushed commits hold what looks like a secret. Next step: take it out of each of these commits, replace the key if it left this machine, then push again.",
                );
                let told = new.into_iter().map(|place| pushed.line(place));
                refused.lines.extend(told);
                refused
            }
        })
    }

    /// Whether the base holds each secret of this finding already, so that no commit brings one.
    fn is_old(
        &self,
        base: &Base,
        place: &Location,
        texts: &secrets::Texts,
    ) -> Result<bool, CheckError> {
        const SHORTEST: usize = 8;
        let (Some(commit), Some(rule)) = (&base.commit, &place.rule) else {
            return Ok(false);
        };
        let key = (place.file.clone(), place.line, rule.clone());
        let Some(found) = texts.get(&key).filter(|_| secrets::is_whole(rule)) else {
            return Ok(false);
        };
        for text in found {
            let Some(text) = text.as_ref().filter(|text| text.len() >= SHORTEST) else {
                return Ok(false);
            };
            if !git::holds(&self.top, commit, text)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Judges by the records of `check` and `verify` for the checked-out commit.
    fn stored(
        &self,
        branch: &Branch<'_>,
        base: &Base,
        commit: &str,
    ) -> Result<Summary, CheckError> {
        if git::resolve(&self.full, "HEAD")? != commit {
            return Ok(branch.refused(&format!(
                "{} is not the checked-out commit, so no stored result can be judged for it. Next step: {}",
                short(commit),
                self.step_to(branch, commit)?
            )));
        }
        let tree = TreeHasher::new(&self.full).hash()?;
        let committed = git::tree_of(&self.full, "HEAD")?;
        let is_same = tree == committed;
        let differ = if is_same {
            Vec::new()
        } else {
            git::paths_between(&self.full, &committed, &tree)?
        };
        if !is_same && !git::is_clean_for_the_person(&self.full, &committed, &differ)? {
            return Ok(branch.refused(&format!(
                "the working tree differs from HEAD ({} files, first {}), so what would be judged is not what is pushed. Next step: commit the change, or run `git stash push --include-untracked`, {AGAIN} When only your own ignore list hides that file, write it into .gitignore or commit it.",
                differ.len(),
                differ.first().map_or("", String::as_str)
            )));
        }
        let named = (self.root != Path::new(".")).then_some(self.root);
        let into = self.default_target(branch, base, commit)?;
        let mut target = into.as_ref().filter(|into| into.is_named);
        let mut judged = target.map_or(&base.id, |into| &into.shared);
        let mut found = OfTree::read(&self.full, &tree, judged, named)?;
        let is_open = |line: &owed::Line| line.state != owed::State::Passed;
        // The setting adds a way to go, and passes against the branch for requests count as without it.
        if target.is_some() && found.lines.iter().any(is_open) {
            let usual = OfTree::read(&self.full, &tree, &base.id, named)?;
            if !usual.lines.iter().any(is_open) {
                (found, target, judged) = (usual, None, &base.id);
            }
        }
        if let Some(why) = self.unbuilt(judged, &tree)? {
            return Ok(branch.refused(&why));
        }
        if found.lines.is_empty() {
            return self.scanned(branch, base, commit, "no job is owed for this change");
        }
        let lines = &found.lines;
        let open: Vec<&owed::Line> = lines.iter().filter(|line| is_open(line)).collect();
        if open.is_empty() {
            let into = target.map(|into| format!(" against {}, for a request into it", into.name));
            let into = into.unwrap_or_default();
            let words = format!("{} jobs have a stored pass{into}", lines.len());
            return self.with_passes(branch, base, commit, (lines, is_same), &words);
        }
        let commands = |lines: &[&owed::Line], base: &str| {
            let mut commands: Vec<String> = Vec::new();
            for line in lines {
                if let Some(command) = owed::command(&line.job, base, named, None) {
                    let command = format!("`{command}`");
                    if !commands.contains(&command) {
                        commands.push(command);
                    }
                }
            }
            commands.join(" and ")
        };
        let fix = if open.iter().any(|line| line.state == owed::State::Failed) {
            "fix the findings, "
        } else {
            ""
        };
        let mut refused = branch.refused(&owed::end_line(lines));
        if base.is_empty_remote {
            refused.lines.push(format!(
                "{} has no branch known here, so the whole tree is judged.",
                self.remote
            ));
        }
        if found.are_elsewhere {
            refused.lines.push(format!(
                "These files have results of another folder of the repository, and those do not count here. Run the commands in {}.",
                git::shown(&self.full)
            ));
        }
        refused.lines.push(format!(
            "Next step: {fix}run {}, {AGAIN}",
            commands(&open, judged)
        ));
        let is_elsewhere = |line: &&owed::Line| matches!(&line.state, owed::State::Owed { why, .. } if *why == owed::Why::OtherBase);
        // Without its passes against the default branch the setting alone would let no release go.
        if let Some(into) = into.filter(|into| !into.is_named)
            && open.iter().any(is_elsewhere)
            && !OfTree::read(&self.full, &tree, &into.shared, named)?
                .lines
                .iter()
                .any(is_open)
        {
            refused.lines.push(format!(
                "Only for a release, whose request goes into {}: run `git config {} {}`, {AGAIN}",
                into.name,
                shell_word(Path::new(&into.setting)),
                shell_word(Path::new(into.name))
            ));
        }
        refused.lines.extend(self.saved_alone(branch, commit)?);
        Ok(refused)
    }

    fn with_passes(
        &self,
        branch: &Branch<'_>,
        base: &Base,
        commit: &str,
        (lines, is_same): (&[owed::Line], bool),
        words: &str,
    ) -> Result<Summary, CheckError> {
        // The secret job read the disk, so where that differs it did not read `HEAD`.
        if is_same && lines.iter().any(|line| line.job == jobs::SECRETS) {
            self.history(branch, base, commit, words)
        } else {
            self.scanned(branch, base, commit, words)
        }
    }

    /// A changed program that no job builds or tests and that hard-eng.json does not name.
    fn unbuilt(&self, judged: &str, tree: &str) -> Result<Option<String>, CheckError> {
        let paths = git::paths_between(&self.full, judged, tree)?;
        let root = self.full.join(self.root);
        let inside = |path: &String| {
            let path = Path::new(path)
                .strip_prefix(self.root)
                .unwrap_or(Path::new(path));
            path.to_str().map(str::to_owned)
        };
        let changes: Vec<git::Change> = paths
            .iter()
            .filter(|path| self.root == Path::new(".") || Path::new(path).starts_with(self.root))
            .filter_map(inside)
            .map(|path| git::Change {
                deleted: std::fs::symlink_metadata(root.join(&path)).is_err(),
                path,
            })
            .collect();
        let on_mac = || {
            let loaded = crate::work::load(&root, judged);
            loaded
                .map(|loaded| crate::apple::judged(&loaded))
                .unwrap_or_default()
        };
        Ok(crate::unjudged::programs_in(&root, judged, &changes, &on_mac).0)
    }

    /// The setting that names the target of a request from this branch, the default branch with its shared commit, and
    /// whether the setting names it. None for a branch that has only one possible target.
    fn default_target(
        &self,
        branch: &Branch<'_>,
        base: &Base,
        commit: &str,
    ) -> Result<Option<IntoDefault<'_>>, CheckError> {
        let (Some(work), Default::Tip(tip)) = (&self.work, &self.default) else {
            return Ok(None);
        };
        let Some((setting, is_named)) = self.target_setting(branch)? else {
            return Ok(None);
        };
        let Ok(shared) = git::merge_base(&self.full, commit, tip) else {
            return Ok(None);
        };
        Ok((shared != base.id).then(|| IntoDefault {
            name: &work.default,
            shared,
            setting,
            is_named,
        }))
    }

    /// The setting of Git that names the target of a request from this branch, and whether it names the default branch.
    fn target_setting(&self, branch: &Branch<'_>) -> Result<Option<(String, bool)>, CheckError> {
        let Some(work) = &self.work else {
            return Ok(None);
        };
        let has_own = branch.name == work.default || branch.name == work.named;
        let (Some(local), false) = (git::branch(&self.full)?, has_own) else {
            return Ok(None);
        };
        // The setting is for the request of this branch, and a push can send its commit to another one.
        let is_upstream = || -> Result<bool, git::GitError> {
            let upstream = git::setting(&self.full, &format!("branch.{local}.merge"))?;
            Ok(upstream.is_some_and(|name| name.strip_prefix("refs/heads/") == Some(branch.name)))
        };
        if branch.name != local && !is_upstream()? {
            return Ok(None);
        }
        let setting = format!("branch.{local}.gh-merge-base");
        let is_named = git::setting(&self.full, &setting)?.as_ref() == Some(&work.default);
        Ok(Some((setting, is_named)))
    }
}
