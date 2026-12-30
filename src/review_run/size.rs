use super::clash;
use super::joined::{Reached, reached, state};
use super::part::{Read, read_on_start};
use super::stored::{self, open_points};
use super::{Args, Change, Life, Record, Refusal, Round, line, refuse, root_flag};
use crate::find_first;
use crate::git::{self, GitError, ObjectGit, shell_word};
use crate::install::pin::LOCK;
use crate::review::blocking_files;
use crate::rules;
use crate::small_change::is_code;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The most new lines of code for one review. A larger change is read in parts.
///
/// Of 103 first reviews of this program, 4 of 34 with at most 150 new lines had a must-fix point, and 41 of 69
/// larger ones. The guide of Google calls 100 lines a usual size and 1000 lines too many.
const MOST_NEW: usize = 400;
/// A part names this many folders at most.
const NAMED: usize = 4;

/// What stands between the name of a branch and the number of its part.
pub(super) const PART: &str = "-part-";

/// The new lines of code of each changed file.
type Sizes = BTreeMap<String, usize>;

fn total(sizes: &Sizes) -> usize {
    sizes.values().sum()
}

/// A line that the change removes in another place only moved, and so did one with other white space.
fn plain(line: &str) -> String {
    line.split_whitespace().collect()
}

/// The words of a text with no sign between them. A format tool changes only the rest.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

/// How often a change removes each line.
fn removed(objects: &ObjectGit, from: &str, to: &str) -> Result<BTreeMap<String, usize>, GitError> {
    let mut gone: BTreeMap<String, usize> = BTreeMap::new();
    let patch = objects.patch(from, to)?;
    let mut is_content = false;
    for row in patch.split(|byte| *byte == b'\n') {
        is_content = !row.starts_with(b"diff --git ") && (is_content || row.starts_with(b"@@ "));
        let row = row.strip_prefix(b"-").filter(|_| is_content);
        // Only a line of text can stand again in a file of code.
        if let Some(row) = row.and_then(|row| std::str::from_utf8(row).ok()) {
            *gone.entry(plain(row)).or_default() += 1;
        }
    }
    Ok(gone)
}

/// A line counts as moved when this change or `moved_in` removes it in another place.
fn sizes(
    top: &Path,
    objects: &ObjectGit,
    from: &str,
    to: &str,
    moved_in: Option<&(String, String)>,
) -> Result<Sizes, GitError> {
    let mut sizes: Sizes = objects
        .paths_between(from, to)?
        .into_iter()
        .map(|path| (path, 0))
        .collect();
    let mut texts = git::texts_between(top, from, to, is_code)?;
    texts.retain(|file| !rules::is_generated(&file.path, &file.text));
    texts.retain(|file| !words(file.before()).eq(words(&file.text)));
    if texts.is_empty() {
        return Ok(sizes);
    }
    let mut gone = removed(objects, from, to)?;
    if let Some((from, to)) = moved_in {
        // One removal can show in both, so the larger count holds, not the sum.
        for (row, count) in removed(objects, from, to)? {
            let most = gone.entry(row).or_default();
            *most = (*most).max(count);
        }
    }
    for file in &texts {
        let added = file.added();
        let mut count = 0;
        for (number, row) in (1..).zip(file.text.lines()) {
            let row = plain(row);
            if row.is_empty() || !added.contains(&number) {
                continue;
            }
            match gone.get_mut(&row).filter(|left| **left > 0) {
                Some(left) => *left -= 1,
                None => count += 1,
            }
        }
        sizes.insert(file.path.clone(), count);
    }
    Ok(sizes)
}

/// One review of a change that is too large for one: the commits that it reads, and its size.
struct Part {
    from: String,
    to: String,
    sizes: Sizes,
}

/// Refuses a change with more new code than one review reads well, with the parts to read in its place. One file is
/// never cut. After a first round only the lines since then count.
pub(super) fn refuse_large(
    change: &Change,
    objects: &ObjectGit,
    life: Option<&Life>,
    args: &Args,
) -> Result<(), Refusal> {
    let Change {
        top, start, head, ..
    } = change;
    let is_large = |sizes: &Sizes| {
        total(sizes) > MOST_NEW && sizes.values().filter(|size| **size > 0).count() > 1
    };
    let moved_in = whole_change(change)?;
    let whole = sizes(top, objects, start, head, moved_in.as_ref())?;
    if !is_large(&whole) {
        return Ok(());
    }
    // The parts lean on each other, so the checks can pass only for the whole.
    if whole_of(change).is_none() {
        match find_first::unchecked(&change.root, start, head) {
            Ok(None) => {}
            Ok(Some(why)) => return Err(Refusal(why)),
            Err(error) => return Err(Refusal(error.0)),
        }
    }
    let mut from = start.clone();
    if let Some(round) = life.and_then(|life| life.rounds.last())
        && let Read::At { from: at, moved } = read_on_start(change, objects, round)?
    {
        if !is_large(&sizes(top, objects, &at, head, moved_in.as_ref())?) {
            return Ok(());
        }
        from = match moved {
            None => at,
            // The read change on its new place is a tree, and a part starts at a commit.
            Some(_) => git::unnamed_commit(top, &at, Some(start))?,
        };
    }
    let records = match stored::records(top)? {
        Ok(records) => records,
        Err(damaged) => return Err(stored::damaged(&damaged)),
    };
    let read = reached(top, &records, start, head)?;
    let unread = read.unread();
    let mut open = open_in_head(change, &records)?;
    for record in records.iter().filter(|other| other.branch != change.branch) {
        let is_open = |life: &&Life| read.open.iter().any(|open| std::ptr::eq(*open, *life));
        if let Some(life) = record.lives.iter().rfind(is_open) {
            open.insert(record.branch.as_str(), life);
        }
    }
    let mut parts = parts(change, objects, &from, &read)?;
    let count = parts.len();
    parts.retain(|part| part.sizes.keys().any(|path| unread.contains(path)));
    let lines = |parts: &[Part]| -> usize { parts.iter().map(|part| total(&part.sizes)).sum() };
    let mut waits = false;
    let mut rest = Vec::new();
    if !read.nearest().is_empty() {
        // Clean parts can hold more than this cut shows, and then the rest is what no join of them holds.
        rest = rest_of(change, objects, &read)?;
        if lines(&rest) >= lines(&parts) {
            rest.clear();
        } else if open.is_empty() {
            rest = not_read(top, rest, &records, &mut open)?;
        } else {
            // The repair of an open point changes what is left.
            let left = not_read(top, std::mem::take(&mut rest), &records, &mut open.clone())?;
            waits = !left.is_empty();
            parts.clear();
        }
    }
    if !waits && rest.is_empty() {
        parts = not_read(top, parts, &records, &mut open)?;
        if parts.is_empty() && open.is_empty() {
            rest = rest_of(change, objects, &read)?;
            rest = not_read(top, rest, &records, &mut open)?;
        }
    }
    if !rest.is_empty() {
        parts = rest;
    }
    if parts.is_empty() && open.is_empty() {
        // Each part was read, so only a round of the branch itself can end what is open.
        return Ok(());
    }
    refuse_another_version(change, &parts)?;
    let mut out = format!(
        "this change has {} new lines of code, and one review reads at most {MOST_NEW}, because a reviewer misses more in a larger one. Tests, generated files and lines that only moved do not count",
        total(&whole)
    );
    if from != *start || parts.len() < count || !read.nearest().is_empty() {
        out.push_str(". What is read already is left out below");
    }
    let mut steps = String::new();
    if !parts.is_empty() {
        steps.push_str("give each part to a separate reviewer session of its own, all at the same time. The commands of a part make a folder for it and print its brief. Their reviews count together for the whole branch, so it can land as one.\n");
    }
    let trees = git::worktrees(top)?;
    for (branch, life) in &open {
        let Some(round) = life.rounds.last() else {
            continue;
        };
        let name = git::escaped(branch.as_bytes());
        let mut told = format!(
            "The review of the branch {name} has an open must-fix point. Finish it there first."
        );
        if git::resolve(top, &format!("refs/heads/{branch}")).is_err() {
            let word = shell_word(Path::new(branch));
            told.push_str(&format!(
                " The branch is gone: make it again with `git branch {word} {}`.",
                round.head
            ));
        }
        told.push_str(&format!(
            " A repair that {} has already goes there with `git cherry-pick <commit>`. Its command:",
            git::escaped(change.branch.as_bytes())
        ));
        line(&mut steps, &told);
        let flag = folder_steps(change, &mut steps, &trees, branch, None)?;
        let command = format!("hard-eng review --base {}{flag}", round.start);
        line(&mut steps, &format!("  `{command}`"));
        decline_step(change, &mut steps, life, &command)?;
    }
    if waits {
        line(&mut steps, "What is left to read is listed after that.");
    }
    let mut number = 0;
    for part in &parts {
        let (name, tip) = loop {
            number += 1;
            let name = format!("{}{PART}{number}", change.branch);
            let tip = git::resolve(top, &format!("refs/heads/{name}")).ok();
            // A branch of an earlier call is this part. Another commit there is another part, and a branch that is
            // gone keeps its name while its point is open.
            if tip.as_ref().is_none_or(|tip| *tip == part.to) && !open.contains_key(&*name) {
                break (name, tip);
            }
        };
        let files = part.sizes.len();
        line(
            &mut steps,
            &format!(
                "Part {number}, {} new lines of code in {files} {}: {}",
                total(&part.sizes),
                if files == 1 { "file" } else { "files" },
                folders(&part.sizes)
            ),
        );
        let new_at = tip.is_none().then_some(part.to.as_str());
        let flag = folder_steps(change, &mut steps, &trees, &name, new_at)?;
        line(
            &mut steps,
            &format!("  `hard-eng review --base {}{flag}`", part.from),
        );
    }
    steps.push_str(&format!(
        "Repair a point of a part with a new commit on the branch of that part, take it into {} with `git cherry-pick <commit>`, run `{} check --base {}{}` there, and let the same reviewer read it. When all parts are clean, run `{}` again.",
        git::escaped(change.branch.as_bytes()),
        super::program(args),
        shell_word(Path::new(&args.base)),
        super::root_flag(args),
        super::again(args, &args.base)
    ));
    refuse(out, &steps)
}

/// What no join of the clean parts holds.
fn rest_of(change: &Change, objects: &ObjectGit, read: &Reached) -> Result<Vec<Part>, Refusal> {
    let Change {
        top, start, head, ..
    } = change;
    let words = read.words();
    let tree = objects.tree_with(start, read.nearest().iter())?;
    let from = part_commit(top, &tree, start, words, 0)?;
    let mut rest = by_files(objects, top, &from, head, words)?;
    rest.retain(|part| !part.sizes.is_empty());
    Ok(rest)
}

/// The parts that still need a reader. One with an open point goes to the others in `open`.
fn not_read<'a>(
    top: &Path,
    parts: Vec<Part>,
    records: &'a [Record],
    open: &mut BTreeMap<&'a str, &'a Life>,
) -> Result<Vec<Part>, Refusal> {
    let mut left = Vec::new();
    for part in parts {
        match reader_of(records, &part) {
            // Its own review would answer that it is read already, so a list with it would never end.
            None if stored::stored(top, &part.from, &part.to)
                .map_err(Refusal)?
                .is_settled() => {}
            None => left.push(part),
            Some((_, life)) if open_points(life).map_err(Refusal)? == 0 => {}
            Some((branch, life)) => match life.rounds.last() {
                Some(round) if git::resolve(top, &round.head).is_ok() => {
                    open.insert(branch, life);
                }
                _ => left.push(part),
            },
        }
    }
    Ok(left)
}

/// The commands of a part run the version of Hard Eng that its own lock names.
fn refuse_another_version(change: &Change, parts: &[Part]) -> Result<(), Refusal> {
    let lock = format!("{}{LOCK}", git::prefix(&change.root)?);
    let lock = git::plain_path(lock.as_bytes());
    for part in parts {
        // A part with no lock is from before the first install.
        if git::paths_between(&change.top, &part.to, &change.head)?.contains(&lock)
            && git::file_at(&change.root, &part.to, LOCK)?.is_some()
        {
            return refuse(
                "this branch moves Hard Eng to another version and is too large for one review",
                "land the move of the version alone first, on a branch of its own where `hard-eng version-only --base <commit>` answers yes, then join the base into this branch and run this again.",
            );
        }
    }
    Ok(())
}

/// The whole change of a part, where its review looks for removed lines: one can have moved from another part.
fn whole_change(change: &Change) -> Result<Option<(String, String)>, GitError> {
    let Some(whole) = whole_of(change) else {
        return Ok(None);
    };
    let from = git::landed_start(&change.top, &change.start, &change.asked)?;
    let to = git::resolve(&change.top, &format!("refs/heads/{whole}"))?;
    Ok(Some((from, to)))
}

/// The branch that this one is a part of: it has the name before the number. This change has a commit of it, or one
/// that was made for a part when the branch was cut by files. The commands of a part name its start as a commit. A branch
/// that somebody built on another one is usually asked for with the name of its base, and only then told apart.
pub(super) fn whole_of(change: &Change) -> Option<&str> {
    let (whole, number) = change.branch.rsplit_once(PART)?;
    number.parse::<usize>().ok()?;
    let tip = git::resolve(&change.top, &format!("refs/heads/{whole}")).ok()?;
    let Change {
        top,
        start,
        head,
        asked,
        ..
    } = change;
    if asked.len() < 40 || !asked.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let new_in = |tip: &str| git::commits_outside(top, start, &[tip]).ok();
    let is_part =
        !new_in(head)?.is_disjoint(&new_in(&tip)?) || git::has_unnamed(top, start, head).ok()?;
    is_part.then_some(whole)
}

/// Prints the command for a folder of this branch when none holds it, and gives the root flag for it.
fn folder_steps(
    change: &Change,
    steps: &mut String,
    trees: &[git::Worktree],
    name: &str,
    new_at: Option<&str>,
) -> Result<String, GitError> {
    let top = &change.top;
    let is_of = |tree: &&git::Worktree| tree.branch.as_deref() == Some(name);
    // A folder with no `.git` is not the working tree any more.
    let held = trees
        .iter()
        .find(|tree| is_of(tree) && tree.folder.join(".git").exists());
    let into = if let Some(tree) = held {
        tree.folder.clone()
    } else {
        let mut folder = top.file_name().unwrap_or_default().to_owned();
        folder.push(format!("-{}", name.replace('/', "-")));
        let mut into = top.with_file_name(&folder);
        while into.symlink_metadata().is_ok() {
            folder.push("-again");
            into = top.with_file_name(&folder);
        }
        // Git takes back a folder that it still lists only with this flag, or two of them when it is locked.
        let listed = trees
            .iter()
            .filter(|tree| tree.folder == into || is_of(tree));
        let force = match listed.map(|tree| tree.is_locked).max() {
            Some(true) => " -f -f",
            Some(false) => " -f",
            None => "",
        };
        let (top, word) = (shell_word(top), shell_word(&into));
        let name = shell_word(Path::new(name));
        let end = match new_at {
            Some(head) => format!("-b {name} {word} {head}"),
            None => format!("{word} {name}"),
        };
        line(
            steps,
            &format!("  `git -C {top} worktree add -q{force} {end}`"),
        );
        into
    };
    Ok(root_flag(&Args {
        root: Some(git::path_text(&into.join(place_of(change)?))?.to_owned()),
        base: String::new(),
        act: super::Act::Show,
    }))
}

/// A fault can leave the branch with its file, and only the person can tell, so the point stays.
fn decline_step(
    change: &Change,
    steps: &mut String,
    life: &Life,
    command: &str,
) -> Result<(), GitError> {
    let points = life.blocking();
    // A point names a file in the plain path form.
    let now: BTreeSet<String> = git::objects_at(&change.top, &change.head)?
        .into_keys()
        .map(|path| git::plain_path(path.as_bytes()))
        .collect();
    if blocking_files(&points)
        .iter()
        .any(|file| now.contains(*file))
    {
        return Ok(());
    }
    line(
        steps,
        "No file that its open points name is at HEAD. Only when the fault left the branch with the file, decline each point. A point whose text moved to another file is repaired there first, as above.",
    );
    for point in &points {
        let number = point.number;
        line(
            steps,
            &format!("  `{command} --decline {number} --reason <text>`"),
        );
    }
    Ok(())
}

/// The other branches with an open must-fix point in a commit that HEAD holds, also when the parts are cut in another
/// way since then. Each one blocks the whole.
fn open_in_head<'a>(
    change: &Change,
    records: &'a [Record],
) -> Result<BTreeMap<&'a str, &'a Life>, Refusal> {
    let own = git::commits_outside(&change.top, &change.start, &[&change.head])?;
    let mut open = BTreeMap::new();
    for record in records.iter().filter(|other| other.branch != change.branch) {
        for life in &record.lives {
            if let Some(round) = life.rounds.last()
                && own.contains(&round.head)
                && open_points(life).map_err(Refusal)? > 0
            {
                open.insert(record.branch.as_str(), life);
            }
        }
    }
    Ok(open)
}

/// The branch and the rounds that read this part, also when its repair came after that.
fn reader_of<'a>(records: &'a [Record], part: &Part) -> Option<(&'a str, &'a Life)> {
    let lives = records.iter().flat_map(|record| {
        record
            .lives
            .iter()
            .map(|life| (record.branch.as_str(), life))
    });
    let is_of = |round: &Round| round.start == part.from && round.head == part.to;
    let mut found: Vec<_> = lives
        .filter(|(_, life)| life.rounds.iter().any(is_of))
        .collect();
    let open = found
        .iter()
        .position(|(_, life)| open_points(life).map_or(true, |points| points > 0));
    match open {
        Some(place) => Some(found.swap_remove(place)),
        None => found.pop(),
    }
}

/// The folder of the project below the top of the repository.
fn place_of(change: &Change) -> Result<String, GitError> {
    Ok(git::prefix(&change.root)?.trim_end_matches('/').to_owned())
}

/// The folders with the most new lines, or with the most files when no line of the part counts.
fn folders(sizes: &Sizes) -> String {
    let mut found: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (path, size) in sizes {
        let folder = path
            .rsplit_once('/')
            .map_or("the top folder", |(folder, _)| folder);
        let (lines, files) = found.entry(folder).or_default();
        *lines += size;
        *files += 1;
    }
    let mut found: Vec<_> = found.into_iter().collect();
    found.sort_by_key(|(folder, size)| (std::cmp::Reverse(*size), *folder));
    let more = found.len().saturating_sub(NAMED);
    let mut names: Vec<String> = found
        .into_iter()
        .take(NAMED)
        .map(|(folder, _)| folder.to_owned())
        .collect();
    if more > 0 {
        names.push(format!("{more} more"));
    }
    names.join(", ")
}

/// Whole commits in their order, as many in a part as fit. A commit that is too large alone, and a history with a
/// join in it, is cut by files.
fn parts(
    change: &Change,
    objects: &ObjectGit,
    from: &str,
    read: &Reached,
) -> Result<Vec<Part>, Refusal> {
    let Change { top, head, .. } = change;
    let mut commits = git::commits(top, Some(from), head)?;
    let mut start = from.to_owned();
    for (place, (commit, _)) in commits.iter().enumerate().rev() {
        if read.holds(objects, &change.start, commit)? {
            start.clone_from(commit);
            commits.drain(..=place);
            break;
        }
    }
    let mut last = &start;
    let is_line = commits.iter().all(|(commit, parents)| {
        let follows = matches!(&parents[..], [parent] if parent == last);
        last = commit;
        follows
    });
    if !is_line {
        return by_files(objects, top, &start, head, None);
    }
    let mut parts: Vec<Part> = Vec::new();
    let mut open: Option<Part> = None;
    for (commit, _) in &commits {
        let mut own = sizes(top, objects, &start, commit, None)?;
        if total(&own) > MOST_NEW
            && let Some(full) = open.take()
        {
            start.clone_from(&full.to);
            parts.push(full);
            own = sizes(top, objects, &start, commit, None)?;
        }
        if total(&own) > MOST_NEW {
            parts.extend(by_files(objects, top, &start, commit, None)?);
            start.clone_from(commit);
        } else {
            open = Some(Part {
                from: start.clone(),
                to: commit.clone(),
                sizes: own,
            });
        }
    }
    parts.extend(open);
    Ok(parts)
}

/// The name of a file with no ending and no word of a test, so a test goes with its code.
fn stem(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or_default();
    let name = name.split('.').next().unwrap_or_default().to_lowercase();
    let name = name.strip_prefix("test_").unwrap_or(&name);
    let name = name.strip_suffix("_test").unwrap_or(name);
    name.to_owned()
}

/// The commit that a part starts at. With `words` it says which clean rounds made it.
fn part_commit(
    top: &Path,
    tree: &str,
    parent: &str,
    words: Option<&[Life]>,
    part: usize,
) -> Result<String, GitError> {
    match words {
        Some(lives) => {
            git::unnamed_commit_with(top, tree, Some(parent), &clash::words(lives, part))
        }
        None => git::unnamed_commit(top, tree, Some(parent)),
    }
}

/// Parts of whole files, each a commit of its own on the one before. The last one has the files of `to`.
fn by_files(
    objects: &ObjectGit,
    top: &Path,
    from: &str,
    to: &str,
    words: Option<&[Life]>,
) -> Result<Vec<Part>, Refusal> {
    let all = sizes(top, objects, from, to, None)?;
    let mut groups: Vec<Sizes> = Vec::new();
    let mut open = Sizes::new();
    for (path, size) in all.iter().filter(|(_, size)| **size > 0) {
        if !open.is_empty() && total(&open) + size > MOST_NEW {
            groups.push(std::mem::take(&mut open));
        }
        open.insert(path.clone(), *size);
    }
    groups.push(open);
    // Each part runs the version that its lock names, so the first one brings it.
    let is_lock = |path: &str| {
        path.strip_suffix(LOCK)
            .is_some_and(|top| top.is_empty() || top.ends_with('/'))
    };
    for (path, size) in all.iter().filter(|(_, size)| **size == 0) {
        let place = groups.iter().position(|group| {
            is_lock(path)
                || group
                    .iter()
                    .any(|(code, size)| *size > 0 && stem(code) == stem(path))
        });
        let place = place.unwrap_or(groups.len() - 1);
        if let Some(group) = groups.get_mut(place) {
            group.insert(path.clone(), *size);
        }
    }
    let mut parts = Vec::new();
    let mut before = from.to_owned();
    let files = state(objects, from, to)?;
    let mut taken = BTreeSet::new();
    let count = groups.len();
    for (place, sizes) in groups.into_iter().enumerate() {
        taken.extend(sizes.keys().cloned());
        let tree = if place + 1 == count {
            objects.tree_of(to)?
        } else {
            let files = files.iter().filter(|(path, _)| taken.contains(*path));
            objects.tree_with(from, files)?
        };
        let commit = part_commit(top, &tree, &before, words, place + 1)?;
        parts.push(Part {
            from: std::mem::replace(&mut before, commit.clone()),
            to: commit,
            sizes,
        });
    }
    Ok(parts)
}
