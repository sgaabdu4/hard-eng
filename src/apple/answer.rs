//! What `verify` on the hosted machine makes of the job on the Mac.

use crate::jobs;
use crate::report::Outcome;
use crate::work::{CheckError, Job, io};
use std::fs;
use std::path::Path;

/// The result of the job on the Mac, as the workflow gives it to `verify`.
pub(crate) const VARIABLE: &str = "HARD_ENG_APPLE";
const EVIDENCE: &str = "apple.txt";

fn outcome(result: Option<&str>) -> Outcome {
    let Some(result) = result else {
        return Outcome::Invalid(format!(
            "this run has no result of a job on a Mac. Next step: run `hard-eng install`, which writes {} again, and commit it",
            jobs::WORKFLOW
        ));
    };
    if result == "success" {
        return Outcome::Pass;
    }
    Outcome::Invalid(format!(
        "the iPhone and Mac code has no pass: the job `apple` of this run ended in {:?}. Next step: read the log of that job, or of `apple-plan` when it did not start",
        result.escape_default().to_string()
    ))
}

/// The job that carries the answer of the Mac, or none on a machine of a person, where no Mac was asked.
pub(crate) fn job(dir: &Path) -> Result<Option<Job>, CheckError> {
    let result = std::env::var(VARIABLE).ok();
    let is_hosted = std::env::var_os("GITHUB_ACTIONS").is_some_and(|value| value == "true");
    if result.is_none() && !is_hosted {
        return Ok(None);
    }
    let evidence = dir.join(EVIDENCE);
    let text = result.as_deref().unwrap_or("no result");
    fs::write(&evidence, format!("job apple: {text}\n")).map_err(io)?;
    Ok(Some(Job {
        name: jobs::APPLE,
        outcome: outcome(result.as_deref()),
        skipped: false,
        evidence,
        inputs: String::new(),
    }))
}

#[cfg(test)]
mod tests {
    use super::outcome;
    use crate::report::Outcome;

    #[test]
    fn only_a_success_of_the_mac_passes() {
        assert_eq!(outcome(Some("success")), Outcome::Pass);
        for result in [
            None,
            Some("skipped"),
            Some("failure"),
            Some("cancelled"),
            Some(""),
        ] {
            assert!(matches!(outcome(result), Outcome::Invalid(_)), "{result:?}");
        }
    }
}
