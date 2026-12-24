use crate::cli;
use crate::git::{self, shell_word};
use crate::record::decimal;
use crate::regression::{self, BaseRowFacts, Choice, Facts, TestFacts};
use crate::regression_run::{self, History};
use crate::work::CheckError;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const MAX: usize = 79;
/// The most commits that a branch may hold when it is pushed.
const LIMIT: usize = 100;
/// Closes a joined message whose last subject Git would read as a trailer.
const JOINED: &[u8] = b"(commits joined by hard-eng fold)";

struct Member {
    id: String,
    tree: String,
    author: Vec<u8>,
    committer: Vec<u8>,
    message: Vec<u8>,
    is_signed: bool,
    files: BTreeSet<String>,
}

/// The branch and its commits since the merge base, oldest first.
struct Range {
    root: PathBuf,
    branch: String,
    start: String,
    head: String,
    members: Vec<Member>,
}

/// A regression row whose proof runs on the tree of one commit of the range, or of the merge base.
struct Row {
    name: String,
    facts: Facts,
    /// The folder where the paths of the row start.
    project: PathBuf,
    /// The number of commits before the first fix.
    before: usize,
    replay: Option<Replay>,
}

#[derive(PartialEq)]
struct Replay {
    tree: String,
    replay_file: String,
    head_file: String,
}

/// Each boundary that stays, as the number of commits before it, with its cause.
type Kept = BTreeMap<usize, Vec<String>>;

struct Told {
    lines: Vec<String>,
    split: Option<String>,
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let is_preview = words.contains(&"--preview");
    let mut words = words.to_vec();
    if let Some(at) = words.iter().position(|word| *word == "--preview") {
        words.remove(at);
    }
    let Some((root, base, max)) = parse(&words) else {
        eprintln!("usage: hard-eng {}", cli::usage_of("fold"));
        return ExitCode::from(2);
    };
    match fold(&root, &base, max, is_preview) {
        Ok(told) => {
            for line in &told.lines {
                println!("{line}");
            }
            let Some(split) = told.split else {
                return ExitCode::SUCCESS;
            };
            eprintln!("{split}");
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("hard-eng fold: {error} Nothing changed.");
            ExitCode::FAILURE
        }
    }
}

fn parse(words: &[&str]) -> Option<(PathBuf, String, usize)> {
    let (mut root, mut base, mut max) = (None, None, None);
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let value = *rest.next()?;
        let slot = match *flag {
            "--root" => &mut root,
            "--base" => &mut base,
            "--max" => &mut max,
            _ => return None,
        };
        if slot.replace(value).is_some() {
            return None;
        }
    }
    let max = match max {
        Some(text) => usize::try_from(decimal(text)?).ok()?,
        None => MAX,
    };
    Some((PathBuf::from(root.unwrap_or(".")), base?.to_owned(), max))
}

fn fold(root: &Path, base: &str, max: usize, is_preview: bool) -> Result<Told, CheckError> {
    if max == 0 {
        return refused(
            "--max is 0, and a branch keeps at least 1 commit. Next step: give --max 1 or more.",
        );
    }
    let range = Range::read(&root.canonicalize().map_err(crate::work::io)?, base)?;
    let count = range.members.len();
    if count <= max && is_preview {
        return Ok(previewed(count, count, max, Vec::new()));
    }
    if count <= max {
        let lines = vec![format!(
            "hard-eng fold: {count} commits since the merge base, at most {max} asked: nothing changed."
        )];
        let split = range.split(
            &range
                .members
                .iter()
                .map(|m| m.id.clone())
                .collect::<Vec<_>>(),
        );
        return Ok(Told { lines, split });
    }
    let rows = range.rows()?;
    let (kept, ends, ids) = range.plan(&rows, max)?;
    if is_preview {
        return Ok(previewed(count, ids.len(), max, range.causes(&kept)));
    }
    range.finish(&ends, &ids, &kept, max)
}

/// What a fold would leave. The commits that were written for it have no name, and none is told.
fn previewed(count: usize, left: usize, max: usize, causes: Vec<String>) -> Told {
    let verb = if left == count { "stay" } else { "become" };
    let mut lines = vec![format!(
        "hard-eng fold: preview: {count} commits since the merge base would {verb} {left}."
    )];
    if left > max {
        lines.push(format!(
            "{left} is the lowest count found that keeps the rules; {max} was asked."
        ));
    }
    if left > LIMIT {
        lines.push(format!(
            "That is more than {LIMIT}, so the branch would have to be split."
        ));
    }
    lines.extend(causes);
    lines.push("Nothing moved.".into());
    Told { lines, split: None }
}

fn refused<T>(why: &str) -> Result<T, CheckError> {
    Err(CheckError(why.to_owned()))
}

fn said(root: &Path, args: &[&str], input: &[u8]) -> Result<Vec<u8>, CheckError> {
    let output = git::fed(root, args, input)?;
    if !output.status.success() {
        return refused(&format!(
            "git {} failed: {}. Next step: repair what Git names, then run the same command again.",
            args.first().copied().unwrap_or_default(),
            output.stderr.escape_ascii()
        ));
    }
    Ok(output.stdout)
}

fn words(root: &Path, args: &[&str]) -> Result<String, CheckError> {
    let out = said(root, args, b"")?;
    Ok(git::strict_text(&out, "an answer of Git")?.to_owned())
}

fn short(id: &str) -> &str {
    id.get(..12).unwrap_or(id)
}

/// The branch that HEAD names, after each refusal that needs no commit of the range.
fn own_branch(root: &Path) -> Result<String, CheckError> {
    if let Some(work) = git::in_progress(root)? {
        return refused(&format!(
            "{work} is in progress. Next step: end it or abort it with Git, then run the same command again."
        ));
    }
    let Some(branch) = git::branch(root)? else {
        return refused(
            "HEAD is detached. Next step: `git switch <branch>`, then run the same command again.",
        );
    };
    let remotes = words(
        root,
        &[
            "for-each-ref",
            "--format=%(refname) %(symref)",
            "refs/remotes/",
        ],
    )?;
    let defaults: Vec<&str> = remotes
        .lines()
        .filter_map(|line| {
            let (name, target) = line.split_once(' ')?;
            target.strip_prefix(name.strip_suffix("HEAD")?)
        })
        .collect();
    let is_unnamed = defaults.is_empty()
        && !words(root, &["remote"])?.is_empty()
        && ["main", "master"].contains(&branch.as_str());
    if is_unnamed || defaults.contains(&branch.as_str()) {
        return refused(&format!(
            "{branch} is the default branch of the remote, and its commits are not rewritten. Next step: fold a work branch."
        ));
    }
    Ok(branch)
}

/// A commit that another remote branch holds is not rewritten, and the own upstream may hold none
/// that the branch never had.
fn refuse_shared(root: &Path, branch: &str, first: &str) -> Result<(), CheckError> {
    let own = format!("refs/heads/{branch}");
    let format = "--format=%(upstream)%09%(upstream:remoteref)";
    let told = words(root, &["for-each-ref", format, &own])?;
    let (upstream, theirs) = told.trim().split_once('\t').unwrap_or_default();
    let contains = format!("--contains={first}");
    let holders = words(
        root,
        &[
            "for-each-ref",
            &contains,
            "--format=%(refname) %(symref)",
            "refs/remotes/",
        ],
    )?;
    let other = holders
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find(|(name, target)| target.is_empty() && !(*name == upstream && theirs == own));
    let Some((holder, _)) = other else {
        return refuse_behind(root, branch, upstream, theirs == own);
    };
    let name = holder.trim_start_matches("refs/remotes/");
    let step = match theirs.strip_prefix("refs/heads/") {
        Some(theirs) if holder == upstream => {
            format!("run `git branch -m {}`", shell_word(Path::new(theirs)))
        }
        _ => format!(
            "give it the name of this branch there and run `git branch --set-upstream-to={}`",
            shell_word(Path::new(name))
        ),
    };
    refused(&format!(
        "{name} holds the commit {} of this branch, and a shared commit is not rewritten. Next step: give --base {name}; or, when {name} is the pushed copy of this branch, {step}.",
        short(first)
    ))
}

/// A forced push after the fold would drop what only the upstream holds.
fn refuse_behind(
    root: &Path,
    branch: &str,
    upstream: &str,
    is_own: bool,
) -> Result<(), CheckError> {
    if !is_own
        || !git::fed(root, &["rev-parse", "--verify", "-q", upstream], "")?
            .status
            .success()
    {
        return Ok(());
    }
    let tips = git::branch_tips(root, branch)?;
    let mut args = vec!["rev-list", "--max-count=1", upstream, "--not", "HEAD"];
    args.extend(tips.iter().map(String::as_str));
    if words(root, &args)?.is_empty() {
        return Ok(());
    }
    let name = upstream.trim_start_matches("refs/remotes/");
    refused(&format!(
        "{name} holds commits that this branch never had, and a forced push after a fold would drop them. Next step: `git pull --rebase`, then run the same command again."
    ))
}

impl Range {
    fn read(root: &Path, base: &str) -> Result<Range, CheckError> {
        let branch = own_branch(root)?;
        let head = git::resolve(root, "HEAD")?;
        let Ok(based) = git::resolve(root, base) else {
            return refused(&format!(
                "{base} names no commit. Next step: give --base a branch or a commit, such as origin/main."
            ));
        };
        let Ok(start) = git::merge_base(root, &based, &head) else {
            return refused(&format!(
                "{base} and HEAD have no single merge base. Next step: give --base a commit that shares one with HEAD; a clone with a part of the history needs `git fetch --unshallow`."
            ));
        };
        let history = git::history(root, &start, &head)?;
        if let Some((id, _)) = history.iter().find(|(_, parents)| parents.len() != 1) {
            return refused(&format!(
                "{} is a merge commit, and fold joins only a line of commits. Next step: give --base that commit, to fold the commits after it.",
                short(id)
            ));
        }
        if let Some((first, _)) = history.first() {
            refuse_shared(root, &branch, first)?;
        }
        let ids: Vec<&str> = history.iter().map(|(id, _)| id.as_str()).collect();
        let mut members = read_commits(root, &ids)?;
        let mut parent = start.as_str();
        for member in &mut members {
            member.files = git::paths_between(root, parent, &member.id)?
                .into_iter()
                .collect();
            parent = &member.id;
        }
        Ok(Range {
            root: root.to_owned(),
            branch,
            start,
            head,
            members,
        })
    }

    /// The id that stands after `count` commits of the range.
    fn after(&self, count: usize) -> &str {
        count
            .checked_sub(1)
            .and_then(|at| self.members.get(at))
            .map_or(&self.start, |member| &member.id)
    }

    /// Where the branch left the default branch of origin, when that is before the given base.
    fn rows_from(&self) -> Result<String, CheckError> {
        let Some(name) = git::origin_default(&self.root)? else {
            return Ok(self.start.clone());
        };
        let tip = git::resolve(&self.root, &format!("refs/remotes/origin/{name}"))?;
        let left = git::merge_base(&self.root, &tip, &self.head).ok();
        let is_before = |left: &String| {
            git::merge_base(&self.root, left, &self.start).is_ok_and(|shared| shared == *left)
        };
        Ok(left.filter(is_before).unwrap_or_else(|| self.start.clone()))
    }

    fn rows(&self) -> Result<Vec<Row>, CheckError> {
        let mut found = Vec::new();
        let from = self.rows_from()?;
        let top = git::repository(&self.root)?;
        for file in regression_run::changed(&top, &from, &self.head)? {
            if !file.ends_with(".json") {
                continue;
            }
            let now = rows_of(&top, &self.head, &file)?;
            let old = rows_of(&top, &from, &file).unwrap_or_default();
            for (id, test, fixes) in now {
                let base_row = old.iter().find(|row| row.0 == id);
                let base_row = base_row.map(|(_, test, fixes)| BaseRowFacts {
                    test: test.clone(),
                    fixes: fixes.clone(),
                });
                found.push((file.clone(), id, test, fixes, base_row));
            }
        }
        let names: BTreeSet<&str> = found.iter().map(|row| row.2.name.as_str()).collect();
        let mut projects = BTreeMap::new();
        let mut rows = Vec::new();
        for (file, id, test, fixes, base_row) in &found {
            let name = format!("row {id} of {file}");
            let path = git::name_of(file).unwrap_or_default();
            let mut facts = None;
            let mut absent = format!("the test file {}", test.file);
            for folder in Path::new(&path).ancestors().skip(1) {
                let project = top.join(folder);
                if !project.is_dir() {
                    continue;
                }
                let (history, held) = match projects.entry(project.clone()) {
                    Entry::Occupied(known) => known.into_mut(),
                    Entry::Vacant(new) => {
                        let history = History::read(&project, &from, &self.head, &names)?;
                        let held = git::files_at(&project, &from, ".")?;
                        new.insert((history, regression_run::plain(held)))
                    }
                };
                let (base, commits) = history.of(&project, &test.name)?;
                let holds = base.holders.contains(&test.file)
                    || commits.iter().any(|one| one.holders.contains(&test.file));
                if !holds {
                    continue;
                }
                let lost = fixes.iter().find(|fix| {
                    !held.contains(*fix) && !commits.iter().any(|one| one.changes.contains(*fix))
                });
                if let Some(fix) = lost {
                    absent = format!("the fix {fix}");
                    continue;
                }
                let one = Facts {
                    id: id.clone(),
                    test: test.clone(),
                    fixes: fixes.clone(),
                    base_row: base_row.clone(),
                    base,
                    commits,
                };
                facts = Some((project, one));
                break;
            }
            let Some((project, facts)) = facts else {
                return refused(&format!(
                    "{name} is not placed: {absent} is not found from any folder above {file}, so the commits that the row needs are not known. Next step: write `file` and `fixes` of the row from the project folder, and commit."
                ));
            };
            let (before, replay) = match self.replayed(&facts)? {
                Some((before, replay)) => (before, Some(replay)),
                None => match first_fix(&facts) {
                    Some(at) => {
                        let last = at.checked_sub(1).and_then(|at| facts.commits.get(at));
                        (last.map_or(0, |one| self.through(&one.id)), None)
                    }
                    None => continue,
                },
            };
            rows.push(Row {
                name,
                facts,
                project,
                before,
                replay,
            });
        }
        Ok(rows)
    }

    /// The commit that the proof of the row runs on, as the number of commits before it.
    fn replayed(&self, facts: &Facts) -> Result<Option<(usize, Replay)>, CheckError> {
        let line = regression::lines(std::slice::from_ref(facts)).pop();
        let Some(Choice::Replay {
            commit,
            replay_file,
            head_file,
            ..
        }) = line.map(|line| line.choice)
        else {
            return Ok(None);
        };
        let tree = git::tree_of(&self.root, &commit)?;
        let replay = Replay {
            tree,
            replay_file,
            head_file,
        };
        Ok(Some((self.through(&commit), replay)))
    }

    /// The number of commits of the range up to `id`; 0 for a commit before the range.
    fn through(&self, id: &str) -> usize {
        let at = self.members.iter().position(|one| one.id == id);
        at.map_or(0, |at| at + 1)
    }

    /// The rows whose proof would run on another tree after the join into `ids`.
    fn moved<'a>(&self, rows: &'a [Row], ids: &[String]) -> Result<Vec<&'a Row>, CheckError> {
        let from = self.rows_from()?;
        let proved: Vec<&Row> = rows.iter().filter(|row| row.replay.is_some()).collect();
        let Some(head) = ids.last().filter(|_| !proved.is_empty()) else {
            return Ok(Vec::new());
        };
        let names = proved
            .iter()
            .map(|row| row.facts.test.name.as_str())
            .collect();
        let mut histories = BTreeMap::new();
        let mut moved = Vec::new();
        for row in proved {
            let history = match histories.entry(&row.project) {
                Entry::Occupied(known) => known.into_mut(),
                Entry::Vacant(new) => new.insert(History::read(&row.project, &from, head, &names)?),
            };
            let (base, commits) = history.of(&row.project, &row.facts.test.name)?;
            let facts = Facts {
                base,
                commits,
                ..row.facts.clone()
            };
            let now = self.replayed(&facts)?.map(|(_, replay)| replay);
            if now != row.replay {
                moved.push(row);
            }
        }
        Ok(moved)
    }

    /// The boundaries that stay, and the join that keeps each proof on its tree. A boundary that
    /// was added for a proof and that no proof needs is taken back.
    fn plan(
        &self,
        rows: &[Row],
        max: usize,
    ) -> Result<(Kept, Vec<usize>, Vec<String>), CheckError> {
        let mut kept = self.kept(rows);
        let mut added = Vec::new();
        loop {
            let ends = self.ends(&kept, max);
            let ids = self.build(&ends)?;
            let moved = self.moved(rows, &ids)?;
            let Some(row) = moved.first() else {
                break;
            };
            let count = self.members.len();
            let next = self
                .changing(row)
                .into_iter()
                .chain(row.before + 1..count)
                .chain(1..count)
                .find(|at| !kept.contains_key(at));
            let Some(next) = next else {
                return refused(&format!(
                    "the proof of {} would run on another tree after any join. Next step: run `hard-eng plan --moment verify` for it, and repair what it prints.",
                    row.name
                ));
            };
            kept.entry(next).or_default().push(row.name.clone());
            added.push(next);
        }
        for at in added {
            let Some(names) = kept.remove(&at) else {
                continue;
            };
            let ids = self.build(&self.ends(&kept, max))?;
            if !self.moved(rows, &ids)?.is_empty() {
                kept.insert(at, names);
            }
        }
        let ends = self.ends(&kept, max);
        let ids = self.build(&ends)?;
        Ok((kept, ends, ids))
    }

    /// The boundaries at the two sides of each commit that changes the test or a fix of the row.
    fn changing(&self, row: &Row) -> Vec<usize> {
        let mut holders = &row.facts.base.holders;
        let mut places = BTreeSet::new();
        for one in &row.facts.commits {
            let is_changing = one.holders != *holders
                || !one.changes.is_disjoint(&row.facts.fixes)
                || !one.changes.is_disjoint(holders);
            holders = &one.holders;
            let end = self.through(&one.id);
            if is_changing && end > 0 {
                places.extend([end - 1, end]);
            }
        }
        let inside = 1..self.members.len();
        places
            .into_iter()
            .filter(|at| inside.contains(at))
            .collect()
    }

    fn kept(&self, rows: &[Row]) -> Kept {
        let mut kept = Kept::new();
        for row in rows.iter().filter(|row| row.before > 0) {
            kept.entry(row.before).or_default().push(row.name.clone());
        }
        for (at, pair) in self.members.windows(2).enumerate() {
            if let [one, next] = pair
                && person(&one.author) != person(&next.author)
            {
                kept.entry(at + 1).or_default();
            }
        }
        kept
    }

    /// For each commit of the result, the number of commits of the range up to its end.
    fn ends(&self, kept: &Kept, max: usize) -> Vec<usize> {
        let mut groups: Vec<(usize, BTreeSet<&str>)> = self
            .members
            .iter()
            .enumerate()
            .map(|(at, one)| (at + 1, one.files.iter().map(String::as_str).collect()))
            .collect();
        while groups.len() > max {
            let mut best: Option<(usize, usize, usize, usize)> = None;
            let mut from = 0;
            for (at, pair) in groups.windows(2).enumerate() {
                let [(end, files), (next_end, next)] = pair else {
                    continue;
                };
                let size = next_end - from;
                from = *end;
                if kept.contains_key(end) {
                    continue;
                }
                let shared = files.intersection(next).count();
                let all = files.union(next).count().max(1);
                let is_better = best.is_none_or(|(_, most, of, commits)| {
                    let (left, right) = (shared * of, most * all);
                    left > right || (left == right && size < commits)
                });
                if is_better {
                    best = Some((at, shared, all, size));
                }
            }
            let Some((at, ..)) = best else {
                break;
            };
            let (end, files) = groups.remove(at + 1);
            if let Some(group) = groups.get_mut(at) {
                group.0 = end;
                group.1.extend(files);
            }
        }
        groups.into_iter().map(|(end, _)| end).collect()
    }

    /// Writes the commits that no name points to yet, and gives the id of each.
    fn build(&self, ends: &[usize]) -> Result<Vec<String>, CheckError> {
        let mut ids: Vec<String> = Vec::new();
        let mut from = 0;
        for &end in ends {
            let group = self.members.get(from..end).unwrap_or_default();
            let parent = ids.last().unwrap_or(&self.start);
            let Some(last) = group.last() else { continue };
            let id = if group.len() == 1 && parent == self.after(from) {
                last.id.clone()
            } else {
                let message = match group {
                    [one] => one.message.clone(),
                    _ => self.message(group)?,
                };
                let mut object =
                    format!("tree {}\nparent {parent}\nauthor ", last.tree).into_bytes();
                object.extend_from_slice(&last.author);
                object.extend_from_slice(b"\ncommitter ");
                object.extend_from_slice(&last.committer);
                object.extend_from_slice(b"\n\n");
                object.extend(message);
                let args = ["hash-object", "-t", "commit", "-w", "--stdin"];
                let id = said(&self.root, &args, &object)?;
                git::strict_text(&id, "a commit id")?.trim().to_owned()
            };
            ids.push(id);
            from = end;
        }
        Ok(ids)
    }

    /// Every subject and body in order, then each trailer one time.
    fn message(&self, group: &[Member]) -> Result<Vec<u8>, CheckError> {
        let mut parts: Vec<Vec<u8>> = Vec::new();
        let mut trailers: Vec<Vec<u8>> = Vec::new();
        let mut ends_in_subject = false;
        for member in group {
            let text = unix_lines(&member.message);
            let text = trimmed(&text);
            // The closing line says that the part before it is a subject.
            let (body, own) = match text.strip_suffix(JOINED) {
                Some(body) => (trimmed(body).to_vec(), Vec::new()),
                None => self.trailers(text)?,
            };
            if !body.is_empty() {
                ends_in_subject =
                    text.ends_with(JOINED) || !body.windows(2).any(|pair| pair == b"\n\n");
                parts.push(body);
            }
            for one in own {
                if !trailers.contains(&one) {
                    trailers.push(one);
                }
            }
        }
        let is_bare = trailers.is_empty();
        if !is_bare {
            parts.push(trailers.join(&b'\n'));
        }
        let mut message = parts.join(&b"\n\n"[..]);
        message.push(b'\n');
        if is_bare && ends_in_subject && !self.read_trailers(&message)?.is_empty() {
            message.push(b'\n');
            message.extend_from_slice(JOINED);
            message.push(b'\n');
        }
        Ok(message)
    }

    /// The trailers that Git reads in a message, with no setting of the repository.
    fn read_trailers(&self, message: &[u8]) -> Result<Vec<u8>, CheckError> {
        let args = [
            "-c",
            "trailer.separators=:",
            "-c",
            "core.commentChar=#",
            "interpret-trailers",
            "--parse",
            "--no-divider",
        ];
        said(&self.root, &args, message)
    }

    /// The message without its trailers, and the trailers. Only a last part that Git reads as trailers in whole is taken off; comment lines after it stay with the body.
    fn trailers(&self, text: &[u8]) -> Result<(Vec<u8>, Vec<Vec<u8>>), CheckError> {
        let whole = || Ok((text.to_vec(), Vec::new()));
        let core = without_comments(text);
        let Some(split) = core.windows(2).rposition(|pair| pair == b"\n\n") else {
            return whole();
        };
        let (body, last) = core.split_at(split);
        let mut entries: Vec<Vec<u8>> = Vec::new();
        for line in trimmed_start(last).split(|byte| *byte == b'\n') {
            match entries.last_mut() {
                Some(entry) if line.starts_with(b" ") || line.starts_with(b"\t") => {
                    entry.push(b'\n');
                    entry.extend_from_slice(line);
                }
                _ => entries.push(line.to_vec()),
            }
        }
        let read = self.read_trailers(&[core, b"\n"].concat())?;
        let count = trimmed(&read).split(|byte| *byte == b'\n').count();
        if read.is_empty() || count != entries.len() {
            return whole();
        }
        let mut kept = trimmed(body).to_vec();
        let comments = trimmed_start(text.get(core.len()..).unwrap_or_default());
        if !comments.is_empty() {
            kept.extend_from_slice(b"\n\n");
            kept.extend_from_slice(comments);
        }
        Ok((kept, entries))
    }

    /// The step for a branch that keeps more commits than may be pushed.
    fn split(&self, ids: &[String]) -> Option<String> {
        let id = ids.get(LIMIT - 1).filter(|_| ids.len() > LIMIT)?;
        let part = shell_word(Path::new(&format!("{}-first", self.branch)));
        Some(format!(
            "hard-eng fold: {} commits stay, more than {LIMIT}. Next step: run `git -C {} branch {part} {id}`, land {part} in a pull request of its own, then fold again.",
            ids.len(),
            shell_word(&self.root)
        ))
    }

    fn finish(
        &self,
        ends: &[usize],
        ids: &[String],
        kept: &Kept,
        max: usize,
    ) -> Result<Told, CheckError> {
        let count = self.members.len();
        let mut lines = Vec::new();
        if ids.len() > max {
            lines.push(format!(
                "hard-eng fold: {} is the lowest count found that keeps the rules; {max} was asked.",
                ids.len()
            ));
            lines.extend(self.causes(kept));
        }
        if ids.len() == count {
            lines.push(format!(
                "hard-eng fold: {count} commits, none joined: nothing changed."
            ));
        } else {
            let head = ids.last().map_or("", String::as_str);
            self.prove(ends, ids)?;
            let name = format!("refs/heads/{}", self.branch);
            let why = format!("hard-eng fold: {count} commits into {}", ids.len());
            let args = [
                "update-ref",
                "--create-reflog",
                "-m",
                &why,
                &name,
                head,
                &self.head,
            ];
            said(&self.root, &args, b"")?;
            lines.extend(self.left_behind(ids)?);
            let unsigned = self
                .members
                .iter()
                .filter(|one| one.is_signed && !ids.contains(&one.id))
                .count();
            if unsigned > 0 {
                lines.push(format!(
                    "{unsigned} signed commits lost their signature, because fold signs nothing; the old head keeps them."
                ));
            }
            lines.push(format!(
                "hard-eng fold: folded {count} commits into {}; the tree is the same.",
                ids.len()
            ));
            lines.push(format!(
                "The old head is {}. To go back: `git -C {} update-ref {} {} {head}`",
                self.head,
                shell_word(&self.root),
                shell_word(Path::new(&name)),
                self.head
            ));
            lines.push("A stored regression proof does not hold for the new commits: run `hard-eng plan --moment verify` again for each criteria file.".into());
        }
        Ok(Told {
            lines,
            split: self.split(ids),
        })
    }

    /// What still names a commit that the branch no longer holds.
    fn left_behind(&self, ids: &[String]) -> Result<Vec<String>, CheckError> {
        let old: BTreeSet<&str> = self
            .members
            .iter()
            .map(|one| one.id.as_str())
            .filter(|id| !ids.iter().any(|new| new == id))
            .collect();
        let format = "--format=%(objectname) %(*objectname) %(refname)";
        let refs = words(
            &self.root,
            &["for-each-ref", format, "refs/tags", "refs/heads"],
        )?;
        let own = format!("refs/heads/{}", self.branch);
        let names: Vec<String> = refs
            .lines()
            .filter_map(|line| {
                let mut parts = line.split(' ');
                let (id, peeled, name) = (parts.next()?, parts.next()?, parts.next()?);
                let is_old = old.contains(id) || old.contains(peeled);
                let tag = name
                    .strip_prefix("refs/tags/")
                    .map(|tag| format!("tag {tag}"));
                let branch = || {
                    name.strip_prefix("refs/heads/")
                        .map(|one| format!("branch {one}"))
                };
                tag.or_else(branch).filter(|_| is_old && name != own)
            })
            .collect();
        let mut lines = Vec::new();
        if !names.is_empty() {
            lines.push(format!(
                "{} stay on the old commits; move each one that shall follow.",
                names.join(" and ")
            ));
        }
        let noted = words(&self.root, &["notes", "list"])?;
        let notes = noted
            .lines()
            .filter_map(|line| line.split_once(' '))
            .filter(|(_, id)| old.contains(id))
            .count();
        if notes > 0 {
            lines.push(format!(
                "{notes} notes of joined commits are on the old commits only; `git notes copy <old> <new>` takes one over."
            ));
        }
        Ok(lines)
    }

    /// The new head has the old tree, and each boundary that stays has the tree of its old commit.
    fn prove(&self, ends: &[usize], ids: &[String]) -> Result<(), CheckError> {
        let old = ends.iter().map(|end| self.after(*end));
        for (old, new) in old.zip(ids).chain(ids.last().map(|new| (&*self.head, new))) {
            if git::tree_of(&self.root, old)? != git::tree_of(&self.root, new)? {
                return refused(&format!(
                    "the new commit {new} has another tree than {old}. Next step: report this as a fault of hard-eng."
                ));
            }
        }
        Ok(())
    }

    /// One line for each row that holds commits apart, and one for the changes of author.
    fn causes(&self, kept: &Kept) -> Vec<String> {
        let mut lines = Vec::new();
        let mut authors = Vec::new();
        for (&before, rows) in kept {
            let Some(member) = self.members.get(before) else {
                continue;
            };
            let subject = member.message.split(|byte| *byte == b'\n').next();
            let subject = text(subject.unwrap_or_default());
            let place = format!("before commit {} ({subject})", short(&member.id));
            if rows.is_empty() {
                authors.push(place);
                continue;
            }
            lines.extend(
                rows.iter()
                    .map(|row| format!("Held apart by {row}, {place}.")),
            );
        }
        if let Some(first) = authors.first() {
            lines.push(format!(
                "Held apart by {} changes of author name or email, the first {first}.",
                authors.len()
            ));
        }
        lines
    }
}

/// The number of commits before the first fix after the test came in, when no run can name the commit.
fn first_fix(facts: &Facts) -> Option<usize> {
    let is_landed = facts.base_row.as_ref().is_some_and(|old| {
        old.test == facts.test
            && old.fixes == facts.fixes
            && facts.base.holders.contains(&facts.test.file)
    });
    if is_landed {
        return None;
    }
    let came = if facts.base.holders.is_empty() {
        facts
            .commits
            .iter()
            .position(|one| !one.holders.is_empty())?
            + 1
    } else {
        0
    };
    let fixes = |one: &regression::CommitFacts| !one.changes.is_disjoint(&facts.fixes);
    facts
        .commits
        .iter()
        .skip(came)
        .position(fixes)
        .map(|at| came + at)
}

type Written = (String, TestFacts, BTreeSet<String>);

/// The regression rows of a criteria file at one commit. A JSON file of another kind has none.
fn rows_of(root: &Path, rev: &str, file: &str) -> Result<Vec<Written>, CheckError> {
    let name = git::name_of(file).unwrap_or_default();
    let Some(bytes) = git::file_at(root, rev, &name)? else {
        return Ok(Vec::new());
    };
    let is_named = file.rsplit('/').next() == Some("criteria.json");
    let value: serde_json::Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(_) if !is_named => return Ok(Vec::new()),
        Err(error) => {
            return refused(&format!(
                "{file} is not JSON ({error}), so the commits that its rows need are not known. Next step: repair the file and commit."
            ));
        }
    };
    let rows = value["criteria"].as_array().map_or(&[][..], Vec::as_slice);
    let regressions = rows
        .iter()
        .filter(|row| row["proof"]["kind"] == "regression");
    regressions
        .map(|row| {
            let text = |value: &serde_json::Value| value.as_str().map(str::to_owned);
            let proof = &row["proof"];
            let fixes: Option<BTreeSet<String>> = proof["fixes"]
                .as_array()
                .and_then(|fixes| fixes.iter().map(text).collect());
            match (text(&row["id"]), text(&proof["file"]), text(&proof["test"]), fixes) {
                (Some(id), Some(file), Some(name), Some(fixes)) => {
                    Ok((id, TestFacts { file, name }, fixes))
                }
                _ => refused(&format!(
                    "a regression row of {file} has no id, file, test or fixes, so the commits that it needs are not known. Next step: repair the row and commit."
                )),
            }
        })
        .collect()
}

fn text(bytes: &[u8]) -> String {
    git::shown(Path::new(OsStr::from_bytes(bytes)))
}

/// The name and the email of an author line.
fn person(line: &[u8]) -> &[u8] {
    let end = line.iter().rposition(|byte| *byte == b'>');
    end.map_or(line, |end| line.split_at(end).0)
}

fn trimmed(text: &[u8]) -> &[u8] {
    let end = text.iter().rposition(|byte| !byte.is_ascii_whitespace());
    text.split_at(end.map_or(0, |end| end + 1)).0
}

fn trimmed_start(text: &[u8]) -> &[u8] {
    let start = text.iter().position(|byte| *byte != b'\n');
    text.split_at(start.unwrap_or(text.len())).1
}

fn unix_lines(text: &[u8]) -> Vec<u8> {
    let lines = text.split(|byte| *byte == b'\n');
    let lines: Vec<&[u8]> = lines
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
        .collect();
    lines.join(&b'\n')
}

/// The message up to the comment and blank lines that end it.
fn without_comments(text: &[u8]) -> &[u8] {
    let mut core = trimmed(text);
    while let Some(at) = core.iter().rposition(|byte| *byte == b'\n') {
        let (before, last) = core.split_at(at);
        if !last.starts_with(b"\n#") {
            break;
        }
        core = trimmed(before);
    }
    core
}

/// Each commit as Git stores it, from one start of Git.
fn read_commits(root: &Path, ids: &[&str]) -> Result<Vec<Member>, CheckError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let asked = ids.join("\n") + "\n";
    let told = said(root, &["cat-file", "--batch"], asked.as_bytes())?;
    let mut rest = told.as_slice();
    ids.iter()
        .map(|id| {
            let object = next_object(&mut rest, id).ok_or_else(|| {
                CheckError(format!(
                    "Git gave no commit {id}. Next step: run `git fsck`, then the same command again."
                ))
            })?;
            read_commit(id, object)
        })
        .collect()
}

fn next_object<'a>(rest: &mut &'a [u8], id: &str) -> Option<&'a [u8]> {
    let end = rest.iter().position(|byte| *byte == b'\n')?;
    let (head, body) = rest.split_at_checked(end)?;
    let size = std::str::from_utf8(head)
        .ok()?
        .strip_prefix(id)?
        .strip_prefix(" commit ")?
        .parse()
        .ok()?;
    let (object, after) = body.strip_prefix(b"\n")?.split_at_checked(size)?;
    *rest = after.strip_prefix(b"\n")?;
    Some(object)
}

/// A header that a new commit cannot keep refuses the commit, so nothing of it gets lost.
fn read_commit(id: &str, object: &[u8]) -> Result<Member, CheckError> {
    let split = object.windows(2).position(|pair| pair == b"\n\n");
    let (header, message) = match split {
        Some(at) => object.split_at(at),
        None => (trimmed(object), &[][..]),
    };
    let (mut tree, mut author, mut committer) = (String::new(), Vec::new(), Vec::new());
    let mut is_signed = false;
    for line in header.split(|byte| *byte == b'\n') {
        let at = line.iter().position(|byte| *byte == b' ').unwrap_or(0);
        let (key, value) = line.split_at(at);
        let value = value.get(1..).unwrap_or_default();
        match key {
            b"tree" => git::strict_text(value, "a tree id")?.clone_into(&mut tree),
            b"parent" => {}
            b"" if is_signed => {}
            b"author" => value.clone_into(&mut author),
            b"committer" => value.clone_into(&mut committer),
            key if key.starts_with(b"gpgsig") => is_signed = true,
            _ => {
                return refused(&format!(
                    "{} has a header {:?} that a joined commit cannot keep. Next step: give --base that commit, to fold the commits after it.",
                    short(id),
                    text(line)
                ));
            }
        }
    }
    Ok(Member {
        id: id.to_owned(),
        tree,
        author,
        committer,
        message: message.get(2..).unwrap_or_default().to_vec(),
        is_signed,
        files: BTreeSet::new(),
    })
}
