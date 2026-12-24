//! What the pre-push hook of Git runs. No test, lint or install starts here: each pushed branch is
//! judged from the records of `check` and `verify` with a secret scan of its history, or by the scan alone.

use crate::git::{self, Added, AddedLine, MergeBaseError, TreeHasher, shell_word};
use crate::jobs::{self, Expected};
use crate::private::PrivateFolder;
use crate::project::Project;
use crate::record::Record;
use crate::report::{Location, Outcome};
use crate::small_change::{is_documents, package_folders};
use crate::supply::SecretScanner;
use crate::tools::sha256_hex;
use crate::work::{self, CheckError, Summary, io};
use crate::{check, cli, covered, forms, owed, plain, stored_proof, verify};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const MOST_COMMITS: usize = 100;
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
    let done = in_the_shell_of_the_person(words).unwrap_or_else(|| {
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

/// In a hook, Git puts its own folder first on `PATH`, husky one more, and Git points each child at
/// the repository. The keys of the stored results hold `PATH`, so the program starts again with the
/// `PATH` of the person and without those variables, and gives the exit code of that start.
fn in_the_shell_of_the_person(words: &[&str]) -> Option<Result<u8, CheckError>> {
    let exec = PathBuf::from(std::env::var_os("GIT_EXEC_PATH")?);
    Some((|| {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut folders: Vec<PathBuf> = std::env::split_paths(&path).collect();
        let husky = Path::new("node_modules/.bin");
        if matches!(folders.as_slice(), [first, second, ..] if first == husky && *second == exec) {
            folders.remove(0);
        }
        if folders.first() == Some(&exec) {
            folders.remove(0);
        }
        let path = std::env::join_paths(folders).map_err(|error| CheckError(error.to_string()))?;
        let mut again = Command::new(std::env::current_exe().map_err(io)?);
        again.arg("push").args(words).env("PATH", path);
        again.env_remove("GIT_EXEC_PATH");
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
    if branches.is_empty() {
        return Ok(passed(
            "hard-eng push: no branch gets a commit, so nothing is judged".into(),
        ));
    }
    let full = root.canonicalize().map_err(|error| {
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
        full,
        remote,
    };
    let mut all = Summary {
        passed: true,
        lines: Vec::new(),
    };
    let mut clean: BTreeMap<(&str, bool), &str> = BTreeMap::new();
    for (update, name) in branches {
        let branch = Branch { update, name };
        let id = (update.commit, branch.is_proto());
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
            if let Some(name) = git::remote_default(root, remote)? {
                let tip = git::resolve(root, &format!("refs/remotes/{remote}/{name}"));
                return Ok(tip.map_or(Self::Unknown(step), Self::Tip));
            }
            if git::has_remote_branches(root, remote)? {
                return Ok(Self::Unknown(step));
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
        matches!(self.name.split_once('/'), Some(("proto", _)))
    }
}

struct Push<'a> {
    /// As the hook line names it, for the commands that are told.
    root: &'a Path,
    full: PathBuf,
    top: PathBuf,
    remote: &'a str,
    default: Default,
}

/// The first twelve digits of a commit.
fn short(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}

impl Push<'_> {
    /// The base, or why it is not known.
    fn base(&self, commit: &str) -> Result<Result<Base, String>, CheckError> {
        let empty = || git::compared(&self.full, git::EMPTY_TREE).map(|none| none.from);
        let shared = |id: String| Base {
            commit: Some(id.clone()),
            id,
            is_empty_remote: false,
        };
        let tip = match &self.default {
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
        let base = match self.base(&commit)? {
            Ok(base) => base,
            Err(why) => return Ok(branch.refused(&why)),
        };
        if branch.is_proto() {
            let words = "a proto branch, so only the secret scan of its added lines ran";
            return self.scanned(branch, &base, &commit, words);
        }
        if !base.is_empty_remote
            && let Some(refusal) = self.too_long(branch, &base, &commit)?
        {
            return Ok(refusal);
        }
        let edits = git::edits_between(&self.full, &base.id, &commit)?;
        if edits.is_empty() {
            return self.scanned(branch, &base, &commit, "no file changed since the base");
        }
        if is_documents(&edits, &package_folders(&self.full, &commit)?) {
            let words = "only documents changed, so nothing is verified beyond the secret scan of the added lines";
            return self.scanned(branch, &base, &commit, words);
        }
        let mut told = self.stored(branch, &base, &commit)?;
        let owed = self
            .bases(&base)
            .and_then(|bases| stored_proof::owed_at_push(&self.full, &bases, &commit));
        match owed {
            Ok(lines) => told.lines.extend(lines),
            Err(error) => told.lines.push(format!(
                "not proved yet: the criteria files cannot be judged: {error}"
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
        if commits.len() <= MOST_COMMITS {
            return Ok(None);
        }
        let part = shell_word(Path::new(&format!("{}-part-1", branch.name)));
        Ok(Some(branch.refused(&format!(
            "{} commits since the base, and more than {MOST_COMMITS} are too many for one pull request. Next step: split the branch. Run `git switch -c {part} {}`, check and push that part, and merge it first.",
            commits.len(),
            short(last)
        ))))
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
        self.judged_by_scan(branch, folder.path(), &pushed, words)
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
        self.judged_by_scan(branch, folder.path(), &pushed, words)
    }

    fn judged_by_scan(
        &self,
        branch: &Branch<'_>,
        folder: &Path,
        pushed: &Pushed,
        words: &str,
    ) -> Result<Summary, CheckError> {
        if pushed.added.lines.is_empty() && pushed.added.unknown.is_empty() {
            return Ok(branch.passed(words));
        }
        let scanner = match SecretScanner::find(true)? {
            Ok(scanner) => scanner,
            Err(owed) => {
                return Ok(branch.refused(&format!(
                    "the secret scan did not run: {}. Next step: run `{}`, {AGAIN}",
                    owed.said, owed.command
                )));
            }
        };
        let (outcome, _) = scanner.scan(&self.full, folder, (&pushed.added, &[]))?;
        Ok(match outcome {
            Outcome::Pass => branch.passed(words),
            Outcome::Invalid(why) => branch.refused(&format!(
                "the secret scan cannot be trusted: {why}. Next step: repair that, {AGAIN}"
            )),
            Outcome::Findings { locations, .. } => {
                let mut refused = branch.refused(
                    "the pushed commits hold what looks like a secret. Next step: take it out of each of these commits, replace the key if it left this machine, then push again.",
                );
                let told = locations.iter().map(|place| pushed.line(place));
                refused.lines.extend(told);
                refused
            }
        })
    }

    /// Judges by the records of `check` and `verify` for the checked-out commit.
    fn stored(
        &self,
        branch: &Branch<'_>,
        base: &Base,
        commit: &str,
    ) -> Result<Summary, CheckError> {
        if git::resolve(&self.full, "HEAD")? != commit {
            let back = match branch.update.local.strip_prefix("refs/heads/") {
                Some(name) => format!("git switch {}", shell_word(Path::new(name))),
                None => format!("git switch --detach {}", short(commit)),
            };
            return Ok(branch.refused(&format!(
                "{} is not the checked-out commit, so no stored result can be judged for it. Next step: run `{back}`, {AGAIN}",
                short(commit)
            )));
        }
        let tree = TreeHasher::new(&self.full).hash()?;
        let committed = git::tree_of(&self.full, "HEAD")?;
        if tree != committed {
            let differ = git::paths_between(&self.full, &committed, &tree)?;
            return Ok(branch.refused(&format!(
                "the working tree differs from HEAD ({} files, first {}), so what would be judged is not what is pushed. Next step: commit the change, or run `git stash push --include-untracked`, {AGAIN}",
                differ.len(),
                differ.first().map_or("", String::as_str)
            )));
        }
        let options = cli::job_options(self.root, &base.id).map_err(CheckError)?;
        let dir = options.records.join(&tree);
        let Judging {
            expected,
            keys,
            causes,
        } = self.workspace(&options, &tree, &dir)?;
        if expected.is_empty() {
            return self.scanned(branch, base, commit, "no job is owed for this change");
        }
        let records = self.records(&expected, &dir, &base.id);
        let named = (self.root != Path::new(".")).then_some(self.root);
        let lines = owed::ledger(&expected, &records, &keys, &tree, &base.id, named, None);
        let open: Vec<&owed::Line> = lines
            .iter()
            .filter(|line| line.state != owed::State::Passed)
            .collect();
        if open.is_empty() {
            let words = format!("{} jobs have a stored pass", lines.len());
            return if lines.iter().any(|line| line.job == jobs::SECRETS) {
                self.history(branch, base, commit, &words)
            } else {
                self.scanned(branch, base, commit, &words)
            };
        }
        let mut commands: Vec<String> = Vec::new();
        for line in &open {
            if let Some(command) = owed::command(&line.job, &base.id, named, None) {
                let command = format!("`{command}`");
                if !commands.contains(&command) {
                    commands.push(command);
                }
            }
        }
        let fix = if open.iter().any(|line| line.state == owed::State::Failed) {
            "fix the findings, "
        } else {
            ""
        };
        let mut refused = branch.refused(&owed::end_line(&lines));
        if base.is_empty_remote {
            refused.lines.push(format!(
                "{} has no branch known here, so the whole tree is judged.",
                self.remote
            ));
        }
        refused.lines.extend(causes);
        refused.lines.push(format!(
            "Next step: {fix}run {}, {AGAIN}",
            commands.join(" and ")
        ));
        Ok(refused)
    }

    /// The records of the tree. A record that names another commit of the same base counts for it.
    fn records(
        &self,
        expected: &[Expected],
        dir: &Path,
        base: &str,
    ) -> BTreeMap<String, Result<Record, String>> {
        let mut found = BTreeMap::new();
        for item in expected {
            let Some(mut record) = work::read_record(dir, &item.job) else {
                continue;
            };
            if let Ok(record) = &mut record
                && git::compared(&self.full, &record.subject.base)
                    .is_ok_and(|named| named.from == base)
            {
                base.clone_into(&mut record.subject.base);
            }
            found.insert(item.job.clone(), record);
        }
        found
    }

    fn workspace(
        &self,
        options: &check::Options,
        tree: &str,
        dir: &Path,
    ) -> Result<Judging, CheckError> {
        let loaded = work::load(&options.root, &options.base)?;
        let expected = jobs::expected(&loaded)?;
        let is_of = |host| {
            expected
                .iter()
                .any(|item| jobs::host_job(&item.job) == Some(host))
        };
        let mut owners = Vec::new();
        if is_of(jobs::CHECK_HOST) {
            owners.push(check::keys(
                &options.root,
                &options.base,
                &options.tools.bun,
            )?);
        }
        if is_of(jobs::VERIFY_HOST) {
            owners.push(verify::keys(options, &reports(dir, tree)?)?);
        }
        let mut keys = BTreeMap::new();
        let mut causes = BTreeMap::new();
        let mut refused = BTreeSet::new();
        for owner in owners {
            if let Some(cause) = owner.refused {
                refused.insert(cause);
            } else if owner.tree != tree {
                return Err(CheckError(format!(
                    "a file changed while the push ran, {AGAIN}"
                )));
            }
            for (job, key) in owner.jobs {
                let key = key.map_err(|cause| causes.insert(job.clone(), cause)).ok();
                keys.insert(job, key);
            }
        }
        if expected.iter().any(|item| item.job == jobs::COVERED)
            && verify::scope(&loaded)?.tests.is_empty()
        {
            causes.remove(jobs::COVERED);
            let inputs = covered::inputs_without_run(&loaded)?;
            keys.insert(jobs::COVERED.to_owned(), Some(inputs));
        }
        refused.extend(causes.into_values());
        Ok(Judging {
            expected,
            keys,
            causes: refused,
        })
    }
}

/// The jobs of a change, their keys as the files are now, and why a key is not known.
struct Judging {
    expected: Vec<Expected>,
    keys: BTreeMap<String, Option<String>>,
    causes: BTreeSet<String>,
}

/// The coverage reports beside the records, which the key of the coverage job holds.
fn reports(dir: &Path, tree: &str) -> Result<verify::Reports, CheckError> {
    let mut found = verify::Reports::new();
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(found),
        Err(error) => return Err(io(error)),
    };
    for entry in entries {
        let name = entry.map_err(io)?.file_name();
        let report = name.to_str().map(|name| format!("{tree}/{name}/lcov.info"));
        if let Some((_, number)) = report.as_deref().and_then(verify::report_of) {
            match fs::read(dir.join(&name).join("lcov.info")) {
                Ok(bytes) => {
                    found.insert(number, bytes);
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(io(error)),
            }
        }
    }
    Ok(found)
}

/// The files that the pushed commits write, copied to a folder of their own.
struct Pushed {
    added: Added,
    /// The name and the commit of the copy in the folder with that number.
    copies: Vec<(String, String)>,
}

/// One version of a file, and its added lines, or none when they are not known.
struct Version {
    commit: String,
    path: String,
    bytes: Vec<u8>,
    lines: Option<BTreeMap<u32, String>>,
}

impl Version {
    /// A scan of this version read each line that the other one adds.
    fn holds(&self, other: &Version) -> bool {
        self.path == other.path
            && self.bytes == other.bytes
            && match (&self.lines, &other.lines) {
                (None, _) => true,
                (Some(_), None) => false,
                (Some(all), Some(some)) => some.keys().all(|line| all.contains_key(line)),
            }
    }
}

/// A commit, and what its files are compared with.
struct Step {
    from: Vec<String>,
    commit: String,
}

impl Step {
    fn whole(base: &Base, head: &str) -> Self {
        Self {
            from: vec![base.id.clone()],
            commit: head.to_owned(),
        }
    }

    /// Each commit since the base against its parents, so a secret that a later commit removes is found.
    fn of(top: &Path, base: &Base, head: &str) -> Result<Vec<Self>, CheckError> {
        let empty = git::compared(top, git::EMPTY_TREE)?.from;
        let commits = git::commits(top, base.commit.as_deref(), head)?;
        let step = |(commit, mut from): (String, Vec<String>)| {
            if from.is_empty() {
                from.push(empty.clone());
            }
            Self { from, commit }
        };
        Ok(commits.into_iter().map(step).collect())
    }

    /// The files that the commit writes. Of a merge, the lines that no parent holds.
    fn written(&self, top: &Path) -> Result<Vec<Version>, CheckError> {
        let mut parents = self.from.iter();
        let mut versions: Vec<Version> = Vec::new();
        if let Some(first) = parents.next() {
            for file in git::written_between(top, first, &self.commit)? {
                versions.push(Version {
                    commit: self.commit.clone(),
                    path: file.path,
                    bytes: file.bytes,
                    lines: file.lines.map(|lines| lines.into_iter().collect()),
                });
            }
        }
        for parent in parents {
            let mut others: BTreeMap<String, Option<BTreeSet<u32>>> =
                git::written_between(top, parent, &self.commit)?
                    .into_iter()
                    .map(|file| {
                        let lines = file.lines;
                        let numbers = lines.map(|all| all.into_iter().map(|one| one.0).collect());
                        (file.path, numbers)
                    })
                    .collect();
            versions.retain_mut(|version| match others.remove(&version.path) {
                None => false,
                Some(None) => true,
                Some(Some(other)) => match &mut version.lines {
                    Some(lines) => {
                        lines.retain(|line, _| other.contains(line));
                        !lines.is_empty()
                    }
                    None => true,
                },
            });
        }
        Ok(versions)
    }
}

/// The versions of the files that the steps write, each one time.
fn written<'a>(
    top: &Path,
    steps: impl IntoIterator<Item = &'a Step>,
) -> Result<Vec<Version>, CheckError> {
    let mut versions: Vec<Version> = Vec::new();
    let mut known: BTreeMap<(String, String), usize> = BTreeMap::new();
    for step in steps {
        for version in step.written(top)? {
            let id = (version.path.clone(), sha256_hex(&version.bytes));
            match known.get(&id).and_then(|at| versions.get_mut(*at)) {
                Some(old) => match (&mut old.lines, version.lines) {
                    (Some(old), Some(more)) => old.extend(more),
                    (old, _) => *old = None,
                },
                None => {
                    known.insert(id, versions.len());
                    versions.push(version);
                }
            }
        }
    }
    Ok(versions)
}

impl Pushed {
    fn write(folder: &Path, versions: Vec<Version>) -> Result<Self, CheckError> {
        let mut pushed = Pushed {
            added: Added {
                lines: Vec::new(),
                unknown: Vec::new(),
            },
            copies: Vec::new(),
        };
        for (number, version) in versions.into_iter().enumerate() {
            pushed.copy(folder, number, version)?;
        }
        Ok(pushed)
    }

    fn copy(&mut self, folder: &Path, number: usize, version: Version) -> Result<(), CheckError> {
        if version.lines.as_ref().is_some_and(BTreeMap::is_empty) {
            self.copies.push((version.path, version.commit));
            return Ok(());
        }
        let name = format!("{number}/{}", version.path);
        if !plain::is_inside(Path::new(&name)) {
            return Err(CheckError(format!(
                "{name} is not a path inside the project"
            )));
        }
        let target = folder.join(&name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(io)?;
        }
        fs::write(target, version.bytes).map_err(io)?;
        match version.lines {
            Some(lines) => self
                .added
                .lines
                .extend(lines.into_iter().map(|(line, text)| AddedLine {
                    path: name.clone(),
                    line,
                    text,
                })),
            None => self.added.unknown.push(name),
        }
        self.copies.push((version.path, version.commit));
        Ok(())
    }

    /// A finding of the scanner with the name in the project and the commit that wrote it.
    fn line(&self, place: &Location) -> String {
        let found = place.file.split_once('/').and_then(|(number, _)| {
            let number: usize = number.parse().ok()?;
            self.copies.get(number)
        });
        let (path, commit) = found.map_or((place.file.as_str(), ""), |(path, commit)| {
            (path.as_str(), short(commit))
        });
        let line = place
            .line
            .map_or_else(String::new, |line| format!(":{line}"));
        let rule = place.rule.as_deref().unwrap_or_default();
        format!("{}{line} {rule} in commit {commit}", plain::one_line(path))
    }
}
