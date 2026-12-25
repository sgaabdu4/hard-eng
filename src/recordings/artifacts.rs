//! What the artifacts of one GitLab job keep, and what is wrong with how they are kept.

use super::Ci;
use super::gitlab::lines;
use super::need::{Gap, Uploads, silent};
use super::suites::Suite;
use super::upload;
use yaml_serde::Value;

const WEEK: u64 = 7 * 24 * 60 * 60;

struct Artifacts<'a>(Option<&'a Value>);

impl Artifacts<'_> {
    fn paths(&self, key: &str) -> Vec<String> {
        let mut found = Vec::new();
        if let Some(value) = self.0.and_then(|artifacts| artifacts.get(key)) {
            lines(value, &mut found);
        }
        found
    }

    /// The files of `reports` are kept also when the job fails.
    fn reports(&self) -> Vec<String> {
        let mut found = Vec::new();
        let reports = self.0.and_then(|artifacts| artifacts.get("reports"));
        for (_, value) in reports.and_then(Value::as_mapping).into_iter().flatten() {
            lines(value.get("path").unwrap_or(value), &mut found);
        }
        found
    }
}

impl Artifacts<'_> {
    /// GitLab does not search below an excluded path, so only `**` empties a folder.
    fn excludes(&self, path: &str) -> bool {
        let is_file = path
            .rsplit('/')
            .next()
            .is_some_and(|name| name.contains('.'));
        self.paths("exclude").into_iter().any(|left_out| {
            let folder = left_out
                .strip_suffix("/**/*")
                .or_else(|| left_out.strip_suffix("/**"));
            let pattern = match folder {
                Some(folder) => folder,
                None if is_file || left_out == "**" || left_out == "**/*" => &left_out,
                None => return false,
            };
            upload::holds(&[pattern.to_owned()], path) == Some(true)
        })
    }
}

impl Uploads for Artifacts<'_> {
    fn keeps(&self, path: Option<&str>) -> Option<bool> {
        let Some(path) = path else {
            return Some(self.0.is_some());
        };
        if upload::holds(&self.reports(), path) == Some(true) {
            return Some(true);
        }
        if self.excludes(path) {
            return Some(false);
        }
        let untracked = self.0.and_then(|artifacts| artifacts.get("untracked"));
        if untracked.and_then(Value::as_bool) == Some(true) {
            return Some(true);
        }
        upload::holds(&self.paths("paths"), path)
    }

    fn drops(&self, file: &str) -> Option<String> {
        // The files of `reports` are kept whatever `exclude` says.
        if upload::holds(&self.reports(), file) == Some(true) {
            return None;
        }
        let mut patterns = self.paths("exclude").into_iter();
        patterns.find(|pattern| upload::matches(pattern, file) == Some(true))
    }
}

/// Seconds of a duration as GitLab writes it.
fn seconds(text: &str) -> Option<u64> {
    let text = text.to_ascii_lowercase();
    if text.trim() == "never" {
        return Some(u64::MAX);
    }
    if let Ok(plain) = text.trim().parse() {
        return Some(plain);
    }
    let mut rest = text.as_str();
    let mut total: u64 = 0;
    loop {
        rest = rest.trim_start_matches([' ', ',']);
        rest = rest.strip_prefix("and ").unwrap_or(rest);
        if rest.is_empty() {
            return (total > 0).then_some(total);
        }
        let digits = rest.find(|c: char| !c.is_ascii_digit())?;
        let (number, after) = rest.split_at_checked(digits)?;
        let after = after.trim_start();
        let end = after.find(|c: char| !c.is_ascii_alphabetic());
        let (unit, after) = after.split_at_checked(end.unwrap_or(after.len()))?;
        let size = match unit {
            "s" | "sec" | "secs" | "second" | "seconds" => 1,
            "m" | "min" | "mins" | "minute" | "minutes" => 60,
            "h" | "hr" | "hrs" | "hour" | "hours" => 3_600,
            "d" | "day" | "days" => 86_400,
            "w" | "wk" | "wks" | "week" | "weeks" => 604_800,
            "mo" | "mos" | "month" | "months" => 2_629_746,
            "y" | "yr" | "yrs" | "year" | "years" => 31_556_952,
            _ => return None,
        };
        total = total.saturating_add(number.parse::<u64>().ok()?.saturating_mul(size));
        rest = after;
    }
}

/// What is wrong with how the artifacts are kept, besides their paths.
fn faults(artifacts: &Value, needs_when: bool) -> Vec<String> {
    let text = |key: &str| {
        let value = artifacts.get(key)?;
        match value {
            Value::Number(number) => Some(number.to_string()),
            _ => value.as_str().map(str::to_owned),
        }
    };
    let mut found = Vec::new();
    let when = text("when").unwrap_or_else(|| "on_success".into());
    if needs_when && !matches!(when.as_str(), "on_failure" | "always") {
        found.push(format!("artifacts.when is {when}"));
    }
    match text("expire_in") {
        None => found.push("artifacts.expire_in is missing".into()),
        Some(time) if seconds(&time).is_none_or(|length| length > WEEK) => {
            found.push(format!("artifacts.expire_in is {time}, more than 7 days"));
        }
        Some(_) => {}
    }
    let is_private = artifacts.get("public").and_then(Value::as_bool) == Some(false);
    match text("access").as_deref() {
        Some("developer" | "maintainer" | "none") => {}
        Some(other) => found.push(format!("artifacts.access is {other}")),
        None if is_private => {}
        None => found.push("artifacts.access is missing".into()),
    }
    found
}

pub(super) fn judged(
    ci: &mut Ci,
    file: &str,
    name: &str,
    secret: Option<&str>,
    artifacts: Option<&Value>,
    suites: &[Suite],
) -> Option<String> {
    let kept = Artifacts(artifacts);
    let mut gap = Gap::default();
    let mut all = Gap::default();
    let mut needs_when = false;
    let mut needs_keeping = false;
    for suite in suites {
        if let Some(why) = secret
            && matches!(suite, Suite::Playwright { .. })
        {
            ci.notes.insert(format!(
                "{file} job {name} {why}, so its browser output can hold a secret and its recording is not judged"
            ));
            continue;
        }
        if matches!(suite, Suite::Playwright { .. }) {
            for pattern in kept.paths("exclude") {
                if upload::matches(&pattern, "").is_none() {
                    ci.notes.insert(format!(
                        "{file} job {name}: artifacts.exclude {pattern} holds a variable or is no glob, so it is not judged"
                    ));
                }
            }
        }
        needs_keeping = true;
        all.add(suite, &Artifacts(None));
        if !gap.add(suite, &kept) {
            ci.notes.insert(format!(
                "{file} job {name}: only a run can tell whether artifacts.paths keeps the recording, so it is not judged"
            ));
        }
        needs_when |= match suite {
            Suite::Playwright { .. } => true,
            Suite::Flutter { kept: files, .. } => !files
                .iter()
                .any(|file| upload::holds(&kept.reports(), file) == Some(true)),
        };
    }
    if !needs_keeping {
        return None;
    }
    let mut wrong = match artifacts {
        Some(artifacts) => faults(artifacts, needs_when),
        None if all.is_silent && !all.has_browser_output() && all.reports.is_empty() => Vec::new(),
        None => vec!["artifacts is missing".into()],
    };
    if artifacts.is_some() {
        let missing = gap.folders.iter().chain(&gap.reports);
        wrong.extend(missing.map(|path| format!("artifacts.paths does not hold {path}")));
        wrong.extend(gap.dropped.iter().map(|(pattern, folder)| {
            format!("artifacts.exclude {pattern} drops the traces in {folder}, remove that pattern")
        }));
    }
    let silent = gap.is_silent.then(|| silent(name));
    let kept_wrong = (!wrong.is_empty()).then(|| {
        let paths = all.folders.iter().chain(&all.reports);
        let mut paths: Vec<&str> = paths.map(String::as_str).collect();
        if paths.is_empty() {
            paths.push("test-results");
        }
        format!(
            "job {name} loses the recording of a failed test: {}. Set artifacts: {{when: on_failure, paths: [{}], expire_in: 1 week, access: developer}}",
            wrong.join(", "),
            paths.join(", ")
        )
    });
    let said: Vec<String> = kept_wrong.into_iter().chain(silent).collect();
    (!said.is_empty()).then(|| said.join("; "))
}
