//! Codex skips a hook that the person has not trusted, and says so to nobody. The first `check` or `verify` of a session does.

use crate::hook;
use crate::install;
use crate::work::Summary;
use std::path::Path;

const OFF: &str = "Codex started no hook of Hard Eng in this session, so no hook judges its commands and no turn end is checked. Next step: ask the person to start Codex in this project and to trust its hooks with /hooks.";

pub(crate) fn told(root: &Path, mut summary: Summary) -> Summary {
    let session = std::env::var("CODEX_SESSION_ID").unwrap_or_default();
    let is_off = !session.is_empty()
        && root.join(install::CODEX_HOOKS).is_file()
        && matches!(hook::project_of(root), Ok(Some(_)))
        && !hook::has_begun(&session)
        && hook::first_unhooked(&session);
    if is_off {
        let before_end = summary.lines.len().saturating_sub(1);
        summary.lines.insert(before_end, OFF.to_owned());
    }
    summary
}
