//! A request into a branch of a stack, as `gh pr create --base <branch below>`.

use super::shell::Word;
use crate::git;
use crate::stack_base::{has_landed, holds, landed_steps, stands_on};
use std::path::Path;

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
    let landed_tip = of(&format!("refs/remotes/origin/{default}"))?;
    let work = of(&format!(
        "refs/remotes/origin/{}",
        named.as_deref().unwrap_or(WORK)
    ));
    let setting = format!("branch.{branch}.gh-merge-base");
    let is_named = git::setting(root, &setting).ok()?.as_deref() == Some(base);
    // Only a branch built on work of the base that the default branch lacks stands on it in a stack, unless the setting
    // says so. A promotion, or a fix for a release branch cut from the default branch or the branch for work, shares only
    // landed commits with its base.
    let landed: Vec<&str> = [Some(landed_tip.as_str()), work.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    if !is_named && !stands_on(root, &commit, &tip, &landed).ok()? {
        return None;
    }
    let quoted = |text: &str| git::shell_word(Path::new(text));
    let is_behind = !holds(root, &commit, &tip).ok()?;
    let name = format!("git config {} {}", quoted(&setting), quoted(base));
    // The branch below can have landed by a squash: the step is then that of the push, not a rebase onto it. Asked only
    // where the request would be refused.
    let (target, at) = match (named.as_deref(), work.as_deref()) {
        (Some(named), Some(work)) => (named, work),
        _ => (default.as_str(), landed_tip.as_str()),
    };
    if is_behind && has_landed(root, &tip, at).unwrap_or(false) {
        let setting = is_named.then_some(setting.as_str());
        let steps = landed_steps(root, &commit, &tip, target, at, setting).ok()?;
        let first = steps.map_or(String::new(), |steps| format!("{steps}, then "));
        return Some(format!(
            "This request goes into `{base}`, and the base branch holds every change of origin/{base}, as after {base} landed. Next step: {first}open the request into `{target}`."
        ));
    }
    // Both faults go into one refusal, so the command is not refused again after the first step.
    if is_behind {
        let unnamed = (!is_named).then(|| {
            format!(" run `{name}`, so that each push of `{branch}` checks that it holds the newest `{base}`,")
        });
        return Some(format!(
            "This request goes into `{base}`, and `{branch}` lacks commits of origin/{base}, so the request would be judged on an old base. Next step: run `git fetch origin` and `git rebase {}` on `{branch}`,{} push, then run the command again.",
            quoted(&format!("origin/{base}")),
            unnamed.unwrap_or_default()
        ));
    }
    (!is_named).then(|| {
        format!(
            "This request stands on `{base}` in a stack. Next step: run `{name}`, so that each push of `{branch}` checks that it holds the newest `{base}`, then run the command again."
        )
    })
}
