use crate::covered;
use crate::languages;
use crate::own_rules;
use crate::supply;
use crate::verify;
use crate::work::{self, CheckError, Loaded};
use std::path::Path;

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
pub const SECRETS: &str = "secrets";
pub const PACKAGES: &str = "packages";
pub const PY_FORMAT: &str = "py-format";
pub const PY_LINT: &str = "py-lint";
pub const PY_TYPES: &str = "py-types";
pub const WORKFLOWS: &str = "workflows";
pub const SHELL: &str = "shell";
pub const TEST: &str = "js-test";
pub const COVERED: &str = "changed-lines-covered";

pub const CHECK_HOST: &str = "check";
pub const VERIFY_HOST: &str = "verify";
pub const STAGE_HOST: &str = "stage";

pub fn host_job(job: &str) -> Option<&'static str> {
    match job {
        FORMAT | LINT | SWITCH_OFFS | OWN_RULES | TYPES | SECRETS | PACKAGES | ANALYZE
        | PY_FORMAT | PY_LINT | PY_TYPES | WORKFLOWS | SHELL => Some(CHECK_HOST),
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
        loaded.has_types(),
        loaded,
    ))
}

pub(crate) fn planned(
    has_lintable: bool,
    has_tests: bool,
    has_changed_source: bool,
    has_types: bool,
    loaded: &Loaded,
) -> Vec<Expected> {
    let changes = &loaded.changes;
    let others = languages::wanted(&loaded.root, changes);
    let wanted = [
        (FORMAT, has_lintable),
        (LINT, has_lintable),
        (SWITCH_OFFS, true),
        (OWN_RULES, own_rules::reads(&loaded.root, changes)),
        (TYPES, has_types),
        (SECRETS, supply::has_new_text(changes)),
        (PACKAGES, supply::has_package_file(changes)),
        (PY_FORMAT, others.contains(&PY_FORMAT)),
        (PY_LINT, others.contains(&PY_LINT)),
        (PY_TYPES, others.contains(&PY_TYPES)),
        (WORKFLOWS, others.contains(&WORKFLOWS)),
        (SHELL, others.contains(&SHELL)),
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
        let base = crate::git::compared(root, base)?.from;
        crate::git::refuse_hidden(root)?;
        if crate::git::changes(root, &base)?.is_empty() {
            return Ok(Vec::new());
        }
        work::refuse_replaced_package(root, &base)?;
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
