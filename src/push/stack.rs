//! A branch in a stack: the setting that `gh pr create` reads names the branch below it.

use super::{AGAIN, Branch, Default, Push, Update, Work, is_proto};
use crate::git::{self, shell_word};
use crate::stack_base;
use crate::work::CheckError;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// Whether the settings of the clone may name the base of a request. Git reads them only then, so a push of no stack
/// starts no more Git than before; a file that takes in others counts as one that may. A clone that turns on
/// `extensions.worktreeConfig` has one more file for each working tree.
fn may_name_a_base(root: &Path) -> bool {
    let lower = |file: &Path| fs::read(file).map(|text| text.to_ascii_lowercase());
    let holds = |text: &[u8], word: &[u8]| text.windows(word.len()).any(|part| part == word);
    let names = |text: &[u8]| holds(text, b"gh-merge-base") || holds(text, b"[include");
    let Ok(Ok(shared)) = git::common_dir(root).map(|common| lower(&common.join("config"))) else {
        return true;
    };
    if names(&shared) {
        return true;
    }
    if !holds(&shared, b"worktreeconfig") {
        return false;
    }
    match git::own_dir(root).map(|own| lower(&own.join("config.worktree"))) {
        Ok(Ok(text)) => names(&text),
        Ok(Err(error)) => error.kind() != ErrorKind::NotFound,
        Err(_) => true,
    }
}

/// Whether `commit` holds `older`.
fn holds(root: &Path, commit: &str, older: &str) -> Result<bool, CheckError> {
    stack_base::holds(root, commit, older).map_err(CheckError)
}

/// The local branch below, when it holds commits that origin's lacks, as the last fetch has it. Only such a one is
/// brought by a push: a local branch that is only behind is not.
fn own_ahead(root: &Path, below: &str) -> Option<String> {
    let own = git::resolve(root, &format!("refs/heads/{below}")).ok()?;
    match git::resolve(root, &format!("refs/remotes/origin/{below}")) {
        Ok(tip) if holds(root, &tip, &own).unwrap_or(false) => None,
        _ => Some(own),
    }
}

/// Why a push of the checked-out branch would be refused for the branch below it in a stack, asked before a check runs.
/// A clone with no such setting starts no Git for it. Anything that cannot be read is left to the run and the push.
pub(crate) fn refused_here(root: &Path) -> Option<String> {
    let full = root.canonicalize().ok()?;
    if !may_name_a_base(&full) {
        return None;
    }
    let notes = git::request_bases(&full).ok()?;
    let local = git::branch(&full).ok()??;
    let (_, below) = notes.iter().find(|(name, _)| *name == local)?;
    let below = below.clone();
    if is_proto(&local) {
        return None;
    }
    let commit = git::resolve(&full, "HEAD").ok()?;
    // The same push can bring the branch below of this clone too, as after a rebase of the whole stack.
    let own = own_ahead(&full, &below);
    let own = own.filter(|own| holds(&full, &commit, own).is_ok_and(|held| held));
    let default = git::origin_default(&full).ok()?;
    let work = match &default {
        Some(default) => Work::of(&full, default).ok()?,
        None => None,
    };
    let push = Push {
        root,
        top: git::repository(&full).ok()?,
        default: Default::of(&full, "origin", false).ok()?,
        work,
        pushed: own.map(|own| (below, own)).into_iter().collect(),
        full,
        remote: "origin",
        request_bases: notes.into(),
    };
    let named = format!("refs/heads/{local}");
    let update = Update {
        local: &named,
        commit: &commit,
        remote: &named,
        remote_commit: &commit,
    };
    let branch = Branch {
        update: &update,
        name: &local,
    };
    push.behind_its_stack(&branch, &commit).ok()?
}

impl Push<'_> {
    /// Why a branch that stands on another one in a stack is not pushed: the setting that `gh pr create` reads names that
    /// branch as the base of its request, and this branch lacks its newest commit, as this push or the last fetch has it.
    pub(super) fn behind_its_stack(
        &self,
        branch: &Branch<'_>,
        commit: &str,
    ) -> Result<Option<String>, CheckError> {
        // The branch below is one of `origin`, as are the default branch and the branch for work.
        if self.remote != "origin" {
            return Ok(None);
        }
        if !may_name_a_base(&self.full) {
            return Ok(None);
        }
        let notes = match self.request_bases.get() {
            Some(notes) => notes.clone(),
            None => {
                let notes = git::request_bases(&self.full)?;
                self.request_bases.get_or_init(|| notes).clone()
            }
        };
        if notes.is_empty() {
            return Ok(None);
        }
        let local = match branch.update.local.strip_prefix("refs/heads/") {
            Some(name) => Some(name.to_owned()),
            None if branch.update.local == "HEAD" => git::branch(&self.full)?,
            // A commit pushed by its id is of no branch here, so no setting is its own.
            None => None,
        };
        let Some((local, below)) = local.and_then(|local| {
            let (_, below) = notes.into_iter().find(|(name, _)| *name == local)?;
            Some((local, below))
        }) else {
            return Ok(None);
        };
        let default = match &self.work {
            Some(work) => Some(work.default.clone()),
            None => git::remote_default(&self.full, self.remote)?,
        };
        let is_landing = |name: &str| {
            Some(name) == default.as_deref()
                || self.work.as_ref().is_some_and(|work| work.named == name)
        };
        if below == branch.name || is_landing(&below) || is_landing(branch.name) || is_proto(&below)
        {
            return Ok(None);
        }
        // With no known base branch the push is refused for that, with its own step.
        let landed = match (&self.work, &self.default) {
            (Some(Work { tip: Some(tip), .. }), _) | (_, Default::Tip(tip)) => tip.as_str(),
            _ => return Ok(None),
        };
        let word = |text: &str| shell_word(Path::new(text));
        let setting = format!("branch.{local}.gh-merge-base");
        let shown = format!("origin/{below}");
        let said = format!(
            "this branch stands on {below} in a stack (`git config {}` names it as the base of the request)",
            word(&setting)
        );
        // The same push may bring the branch below too, as `gh stack push` does after a rebase of the whole stack.
        let tip = match self.pushed.get(&below) {
            Some(tip) => tip.clone(),
            None => match git::resolve(&self.full, &format!("refs/remotes/{shown}")) {
                Ok(tip) => tip,
                Err(_) => {
                    // A branch of this clone that was never pushed cannot be fetched, so the step is a push.
                    let own = git::resolve(&self.full, &format!("refs/heads/{below}")).ok();
                    let own = own.filter(|own| {
                        !stack_base::has_landed(&self.full, own, landed).unwrap_or(false)
                    });
                    let step = match own {
                        Some(own) => {
                            let both =
                                format!("`git push origin {} {}`", word(&below), word(&local));
                            let first = match holds(&self.full, commit, &own)? {
                                true => format!("push {below} first, or both in one push: {both}"),
                                false => {
                                    format!("run `git rebase {}`, then {both}", word(&below))
                                }
                            };
                            format!("{first}. If origin has {below} already, run")
                        }
                        None => "run".into(),
                    };
                    return Ok(Some(format!(
                        "{said}, and {shown} is not known here. Next step: {step} `git fetch origin {}`. When {below} has landed and is gone, run `git rebase --onto origin/<the branch it went into> <the last commit of {below}>` and `git config --unset {}`, {AGAIN}",
                        word(&below),
                        word(&setting)
                    )));
                }
            },
        };
        if holds(&self.full, commit, &tip)? {
            return Ok(None);
        }
        let own = own_ahead(&self.full, &below);
        if let Some(own) = own.filter(|own| *own != tip)
            && holds(&self.full, commit, &own)?
        {
            return Ok(Some(format!(
                "{said}, and the {below} of this clone has commits that {shown} lacks. Next step: push {below} first, or both in one push: `git push origin {} {}`.",
                word(&below),
                word(&local)
            )));
        }
        // The branch below landed by a squash when the base branch holds all of its changes; this branch then stands on
        // the base branch, and the setting is old. One rebased onto a newer base branch has not landed.
        // A merge that cannot be made here, as in a clone without all objects, counts as no landing: the rebase step stays.
        if stack_base::has_landed(&self.full, &tip, landed).unwrap_or(false) {
            let of_work = self.work.as_ref().filter(|work| work.tip.is_some());
            let base = of_work.map(|work| work.named.as_str());
            let base = base.or(default.as_deref()).unwrap_or_default();
            // A branch that was not rebased after the squash still holds commits of the branch below.
            let steps =
                stack_base::landed_steps(&self.full, commit, &tip, base, landed, Some(&setting))
                    .map_err(CheckError)?;
            return Ok(Some(format!(
                "{said}, and the base branch holds every change of {shown}, as after {below} landed. Next step: {}, {AGAIN}",
                steps.unwrap_or_default()
            )));
        }
        // Where this push or this clone has the branch below further on, origin's is the old one: to stand on it
        // changes nothing.
        let is_here = self.pushed.contains_key(&below)
            || match own_ahead(&self.full, &below) {
                Some(own) => holds(&self.full, &own, &tip)?,
                None => false,
            };
        let (newest, step, then) = match is_here {
            true => (
                format!("the {below} of this clone"),
                format!("run `git rebase {}`", word(&below)),
                format!(
                    "then push both in one push: `git push origin {} {}`.",
                    word(&below),
                    word(&local)
                ),
            ),
            false => (
                shown.clone(),
                format!("run `git fetch origin` and `git rebase {}`", word(&shown)),
                AGAIN.into(),
            ),
        };
        Ok(Some(format!(
            "{said}, and {newest} has commits that this branch lacks, so its request would be judged and merged on an old {below}. Next step: {step} (in a stack of `gh stack`: `gh stack rebase`), check again, {then}"
        )))
    }
}
