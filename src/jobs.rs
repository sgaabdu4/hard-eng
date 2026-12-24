use crate::covered;
use crate::git::Change;
use crate::own_rules;
use crate::verify;
use crate::work::{self, CheckError, Loaded};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    pub workflow: String,
    pub job: String,
}

pub const WORKFLOW: &str = ".github/workflows/ci.yml";
pub const ANALYZE: &str = "dart-analyze";
pub const FORMAT: &str = "js-format";
pub const LINT: &str = "js-lint";
pub const SWITCH_OFFS: &str = "switch-offs-added";
pub const OWN_RULES: &str = "own-rules";
pub const TYPES: &str = "js-types";
pub const TEST: &str = "js-test";
pub const COVERED: &str = "changed-lines-covered";

pub const CHECK_HOST: &str = "check";
pub const VERIFY_HOST: &str = "verify";

pub fn host_job(job: &str) -> Option<&'static str> {
    match job {
        FORMAT | LINT | SWITCH_OFFS | OWN_RULES | TYPES | ANALYZE => Some(CHECK_HOST),
        TEST | COVERED => Some(VERIFY_HOST),
        _ => None,
    }
}

pub fn expected(loaded: &Loaded) -> Result<Vec<Expected>, CheckError> {
    if loaded.changes.is_empty() {
        return Ok(Vec::new());
    }
    let has_lintable = !work::lintable(&loaded.root, &loaded.changes).is_empty();
    let has_tests = verify::scope(loaded)?.runs();
    let has_changed_source = covered::has_changed_source(loaded)?;
    Ok(planned(
        has_lintable,
        has_tests,
        has_changed_source,
        &loaded.changes,
    ))
}

// The engine reads every file that the lint job reads. A rules job for another file comes from its key, see owed.rs.
pub(crate) fn selected(
    has_lintable: bool,
    has_tests: bool,
    has_changed_source: bool,
) -> Vec<Expected> {
    listed(has_lintable, has_lintable, has_tests, has_changed_source)
}

pub(crate) fn planned(
    has_lintable: bool,
    has_tests: bool,
    has_changed_source: bool,
    changes: &[Change],
) -> Vec<Expected> {
    let ruled = own_rules::reads(changes);
    listed(has_lintable, ruled, has_tests, has_changed_source)
}

fn listed(
    has_lintable: bool,
    has_ruled: bool,
    has_tests: bool,
    has_changed_source: bool,
) -> Vec<Expected> {
    let wanted = [
        (FORMAT, has_lintable),
        (LINT, has_lintable),
        (SWITCH_OFFS, true),
        (OWN_RULES, has_ruled),
        (TYPES, true),
        (TEST, has_tests),
        (COVERED, has_changed_source),
    ];
    wanted
        .into_iter()
        .filter(|(_, needed)| *needed)
        .map(|(job, _)| Expected {
            workflow: WORKFLOW.to_owned(),
            job: job.to_owned(),
        })
        .collect()
}

pub(crate) fn at(root: &std::path::Path, base: &str) -> Result<Vec<Expected>, CheckError> {
    if crate::analyzer::app(root) {
        let base = crate::git::resolve(root, base)?;
        crate::git::refuse_hidden(root)?;
        if crate::git::changes(root, &base)?.is_empty() {
            return Ok(Vec::new());
        }
        return Ok(vec![Expected {
            workflow: WORKFLOW.to_owned(),
            job: ANALYZE.to_owned(),
        }]);
    }
    expected(&work::load(root, base)?)
}

pub fn needs(job: &str) -> Option<&'static str> {
    (job == COVERED).then_some(TEST)
}
