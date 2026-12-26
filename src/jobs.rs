use crate::covered;
use crate::db_calls;
use crate::dead_code;
use crate::design;
use crate::languages;
use crate::own_rules;
use crate::react_doctor;
use crate::screen_job;
use crate::supply;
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
pub const DESIGN: &str = "design";
pub const SECRETS: &str = "secrets";
pub const PACKAGES: &str = "packages";
pub const PY_FORMAT: &str = "py-format";
pub const PY_LINT: &str = "py-lint";
pub const PY_TYPES: &str = "py-types";
pub const PY_WHOLE: &str = "py-whole";
pub const DENO_TYPES: &str = "deno-types";
pub const DENO_TEST: &str = "deno-test";
pub const DENO_COVERED: &str = "deno-lines-covered";
pub const PY_TEST: &str = "py-test";
pub const PY_COVERED: &str = "py-covered";
pub const WORKFLOWS: &str = "workflows";
pub const SHELL: &str = "shell";
pub const STYLES: &str = "styles";
pub const RISKY_CODE: &str = "risky-code";
pub const DEAD_CODE: &str = "dead-code";
pub const REACT: &str = "react";
pub const DART_DEAD_CODE: &str = "dart-dead-code";
pub const DART_LINT: &str = "dart-lint";
pub const TEST: &str = "js-test";
pub const COVERED: &str = "changed-lines-covered";
pub const TEST_RULES: &str = "test-rules";
pub const DART_FORMAT: &str = "dart-format";
pub const DART_TEST: &str = "dart-test";
pub const DART_COVERED: &str = "dart-lines-covered";
pub const SCREENS: &str = "screens";
pub const DATABASE_CALLS: &str = "database-calls";
/// The answer of the job on a Mac.
pub const APPLE: &str = "apple";

pub const ALL: [&str; 35] = [
    FORMAT,
    LINT,
    SWITCH_OFFS,
    OWN_RULES,
    DESIGN,
    TYPES,
    SECRETS,
    PACKAGES,
    PY_FORMAT,
    PY_LINT,
    PY_TYPES,
    PY_WHOLE,
    PY_TEST,
    PY_COVERED,
    DENO_TYPES,
    DENO_TEST,
    DENO_COVERED,
    WORKFLOWS,
    SHELL,
    STYLES,
    RISKY_CODE,
    DEAD_CODE,
    REACT,
    ANALYZE,
    TEST,
    COVERED,
    TEST_RULES,
    DART_FORMAT,
    DART_DEAD_CODE,
    DART_LINT,
    DART_TEST,
    DART_COVERED,
    SCREENS,
    DATABASE_CALLS,
    APPLE,
];

pub const CHECK_HOST: &str = "check";
pub const VERIFY_HOST: &str = "verify";
pub const STAGE_HOST: &str = "stage";

pub fn host_job(job: &str) -> Option<&'static str> {
    match job {
        FORMAT | LINT | SWITCH_OFFS | OWN_RULES | TYPES | SECRETS | PACKAGES | DEAD_CODE
        | REACT | ANALYZE | DESIGN | PY_FORMAT | PY_LINT | PY_TYPES | PY_WHOLE | DENO_TYPES
        | WORKFLOWS | SHELL | STYLES | RISKY_CODE | DART_FORMAT | DART_DEAD_CODE | DART_LINT => {
            Some(CHECK_HOST)
        }
        TEST | COVERED | TEST_RULES | DART_TEST | DART_COVERED | PY_TEST | PY_COVERED
        | DENO_TEST | DENO_COVERED | SCREENS | DATABASE_CALLS | APPLE => Some(VERIFY_HOST),
        _ => None,
    }
}

pub(crate) const DART: [&str; 4] = [ANALYZE, DART_FORMAT, DART_TEST, DART_COVERED];

/// The record of such a job says nothing about another run in CI: its key needs the SDK and the packages of the machine.
pub(crate) fn is_dart(job: &str) -> bool {
    needs_sdk(job) || matches!(job, DART_DEAD_CODE | DART_LINT)
}

pub(crate) fn needs_sdk(job: &str) -> bool {
    DART.contains(&job)
}

pub fn expected(loaded: &Loaded) -> Result<Vec<Expected>, CheckError> {
    if loaded.is_unchanged() {
        return Ok(screens_job(screen_job::is_due_alone(loaded)?)
            .into_iter()
            .collect());
    }
    let has_lintable = !work::lintable(&loaded.root, &loaded.changes).is_empty();
    let has_tests = verify::scope(loaded)?.runs();
    let has_changed_source = covered::has_changed_source(loaded)?;
    let dart = &loaded.dart;
    let has_dart_source =
        dart.has_source(&dart.source(&loaded.root, &loaded.base, &loaded.changes)?);
    let mut expected = planned(
        has_lintable,
        has_tests,
        has_changed_source,
        has_dart_source,
        loaded,
    );
    let screens = design::config(&loaded.root, &loaded.base, &loaded.changes)?;
    expected.extend(design::expected(screens.as_ref()));
    expected.extend(screens_job(screen_job::is_due(loaded)?));
    Ok(expected)
}

/// `check` leaves this job to `verify`, because its look at the pages would slow each check.
pub(crate) fn screens_job(is_due: bool) -> Option<Expected> {
    is_due.then(|| Expected {
        workflow: WORKFLOW.to_owned(),
        job: SCREENS.to_owned(),
    })
}

pub(crate) fn planned(
    has_lintable: bool,
    has_tests: bool,
    has_changed_source: bool,
    has_dart_source: bool,
    loaded: &Loaded,
) -> Vec<Expected> {
    let (changes, dart) = (&loaded.changes, &loaded.dart);
    let others = languages::wanted(&loaded.root, changes);
    let tested = languages::wanted_tests(loaded);
    let wanted = [
        (FORMAT, has_lintable),
        (LINT, has_lintable),
        (SWITCH_OFFS, true),
        (OWN_RULES, own_rules::reads(&loaded.root, changes)),
        (TYPES, loaded.has_types()),
        (SECRETS, supply::has_new_text(changes, &loaded.passed)),
        (PACKAGES, supply::has_package_file(changes)),
        (PY_FORMAT, others.contains(&PY_FORMAT)),
        (PY_LINT, others.contains(&PY_LINT)),
        (PY_TYPES, others.contains(&PY_TYPES)),
        (PY_WHOLE, others.contains(&PY_WHOLE)),
        (DENO_TYPES, others.contains(&DENO_TYPES)),
        (WORKFLOWS, others.contains(&WORKFLOWS)),
        (SHELL, others.contains(&SHELL)),
        (STYLES, others.contains(&STYLES)),
        (RISKY_CODE, others.contains(&RISKY_CODE)),
        (DEAD_CODE, loaded.has_package && dead_code::reads(changes)),
        (REACT, react_doctor::reads(changes, &loaded.react)),
        (TEST, has_tests),
        (COVERED, has_changed_source),
        (TEST_RULES, has_tests),
        (ANALYZE, !dart.roots.is_empty()),
        (DART_FORMAT, !dart.format.is_empty()),
        (
            DART_DEAD_CODE,
            dead_code::reads_dart(changes, &dart.packages),
        ),
        (DART_LINT, crate::dart_lints::reads(changes, &dart.lints)),
        (DART_TEST, dart.has_tests()),
        (DART_COVERED, has_dart_source),
        (PY_TEST, tested.contains(&PY_TEST)),
        (PY_COVERED, tested.contains(&PY_COVERED)),
        (DENO_TEST, tested.contains(&DENO_TEST)),
        (DENO_COVERED, tested.contains(&DENO_COVERED)),
        (DATABASE_CALLS, db_calls::is_due(loaded)),
        (APPLE, tested.contains(&APPLE)),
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
    expected(&work::load(root, base)?)
}

pub fn needs(job: &str) -> Option<&'static str> {
    match job {
        COVERED | TEST_RULES => Some(TEST),
        DART_COVERED => Some(DART_TEST),
        PY_COVERED => Some(PY_TEST),
        DENO_COVERED => Some(DENO_TEST),
        _ => None,
    }
}
