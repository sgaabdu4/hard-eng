//! A request into a branch of a stack, as `gh pr create --base <branch below>`.

use super::shell::Word;
use crate::git::{self, MergeBaseError};
use std::path::Path;

/// Whether `commit` holds `older`.
fn holds(root: &Path, commit: &str, older: &str) -> Result<bool, git::GitError> {
    match git::merge_base(root, older, commit) {
        Ok(one) => Ok(one == older),
        Err(MergeBaseError::Git(error)) => Err(error),
        Err(_) => Ok(false),
    }
}

/// Why a request into a branch that is neither the default branch nor the branch for work, as one in a stack, waits:
/// the branch lacks the newest commit of that base, or the setting that each push reads does not name it yet.
pub(super) fn off_its_stack(root: &Path, base: &str, head: Option<&Word>) -> Option<String> {
    const WORK: &str = "develop";
    let default = git::origin_default(root).ok()??;
    let named = crate::project::Project::base_branch(root).ok().flatten();
    if base == default || base == WORK || Some(base) == named.as_deref() || base.is_empty() {
        return None;
    }
    let branch = match head {
        Some(word) => word.is_known().then(|| word.text.clone())?,
        None => git::branch(root).ok()??,
    };
    if branch == default || branch == WORK || Some(&branch) == named.as_ref() {
        return None;
    }
    let of = |name: &str| git::resolve(root, name).ok();
    let tip = of(&format!("refs/remotes/origin/{base}"))?;
    let commit = of(&format!("refs/heads/{branch}"))?;
    let landed = of(&format!("refs/remotes/origin/{default}"))?;
    let work = of(&format!(
        "refs/remotes/origin/{}",
        named.as_deref().unwrap_or(WORK)
    ));
    // Only a branch built on work of the base that the default branch lacks stands on it in a stack. A promotion, or a
    // fix for a release branch cut from the default branch or the branch for work, shares only landed commits with its base.
    let shared = git::merge_base(root, &commit, &tip).ok()?;
    let landed_in = |tip: &str| holds(root, tip, &shared).unwrap_or(true);
    if landed_in(&landed) || work.as_deref().is_some_and(landed_in) {
        return None;
    }
    let quoted = |text: &str| git::shell_word(Path::new(text));
    if !holds(root, &commit, &tip).ok()? {
        return Some(format!(
            "This request goes into `{base}`, and `{branch}` lacks commits of origin/{base}, so the request would be judged on an old base. Next step: run `git fetch origin` and `git rebase {}` on `{branch}`, push, then run the command again.",
            quoted(&format!("origin/{base}"))
        ));
    }
    let setting = format!("branch.{branch}.gh-merge-base");
    (git::setting(root, &setting).ok()?.as_deref() != Some(base)).then(|| {
        format!(
            "This request stands on `{base}` in a stack. Next step: run `git config {} {}`, so that each push of `{branch}` checks that it holds the newest `{base}`, then run the command again.",
            quoted(&setting),
            quoted(base)
        )
    })
}
