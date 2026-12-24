use super::actions::{is_commit, moved};
use super::moves::{Before, Step, Why};
use super::tree::{From, Tree};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// For each step nothing, or why it cannot be made.
pub(super) fn run(root: &Path, steps: &[Step<'_>]) -> Result<Vec<Option<Why>>, String> {
    let mut to = BTreeMap::new();
    let mut done = Vec::new();
    let mut files = BTreeSet::new();
    for step in steps {
        let why = match step.commit.filter(|commit| is_commit(commit)) {
            None => Some(vec![format!("the commit of {} is not known", step.to)]),
            Some(commit) => {
                to.insert(step.name, (step.to.as_str(), commit));
                files.extend(step.held.iter().map(|one| one.file.clone()));
                None
            }
        };
        done.push(why);
    }
    let before = Before::read(root, files.clone())?;
    let write = || -> Result<(), String> {
        for file in &files {
            let text = moved(before.text(file), &to)
                .ok_or_else(|| format!("the pins of {file} cannot be read"))?;
            before.write(file, &text)?;
        }
        let here = Tree::present(root)?.read().held;
        for step in steps.iter().filter(|step| to.contains_key(step.name)) {
            for old in &step.held {
                let is_moved = here.iter().any(|one| {
                    (&one.name, &one.file, one.line, &one.version)
                        == (&old.name, &old.file, old.line, &step.to)
                        && matches!(&one.from, From::Host { commit } if step.commit == Some(commit))
                });
                if !is_moved {
                    return Err(format!("{} was not written", old.place()));
                }
            }
        }
        Ok(())
    };
    if let Err(why) = write() {
        before.restore()?;
        return Err(why);
    }
    Ok(done)
}
