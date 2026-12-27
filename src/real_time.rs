//! How long the checks of a commit really ran, against the goal and against the project's other commits.

use crate::decision::Reason;
use crate::host::Run;
use std::collections::BTreeMap;

/// The goal: all checks of a request are through in this many minutes.
pub const GOAL: u64 = 20;
/// With fewer other commits than this, the project has no usual time yet.
const ENOUGH: usize = 3;

/// The seconds since 1970 of a time as the host writes it, `2026-12-27T19:25:00Z`.
fn seconds(text: &str) -> Option<u64> {
    let (day, time) = text.strip_suffix('Z')?.split_once('T')?;
    let numbers = |text: &str, by: char| -> Option<[u64; 3]> {
        let all: Option<Vec<u64>> = text.split(by).map(|part| part.parse().ok()).collect();
        all?.try_into().ok()
    };
    let [year, month, day] = numbers(day, '-')?;
    let [hour, minute, second] = numbers(time, ':')?;
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // A year that starts in March has its leap day at the end.
    let (year, month) = match month {
        1 | 2 => (year - 1, month + 9),
        _ => (year, month - 3),
    };
    let days = year * 365 + year / 4 - year / 100 + year / 400 + (month * 153 + 2) / 5 + day;
    let since_1970 = days.checked_sub(719_469)?;
    Some(since_1970 * 86_400 + hour * 3_600 + minute * 60 + second)
}

/// The start and the end of a finished run of a request.
fn span(run: &Run) -> Option<(u64, u64)> {
    if run.status != "completed" || run.event != "pull_request" {
        return None;
    }
    let start = seconds(run.run_started_at.as_deref()?)?;
    let end = seconds(run.updated_at.as_deref()?)?;
    (start <= end).then_some((start, end))
}

/// The newest run of each workflow. An older one of the same commit is a repeat, such as after a request was opened again.
fn newest<'a>(runs: impl Iterator<Item = &'a Run>) -> Vec<&'a Run> {
    let mut found: BTreeMap<&str, &Run> = BTreeMap::new();
    for run in runs.filter(|run| span(run).is_some()) {
        let kept = found.entry(&run.path).or_insert(run);
        if kept.id < run.id {
            *kept = run;
        }
    }
    found.into_values().collect()
}

/// The minutes in which at least one of the runs was on its way.
fn minutes(runs: &[&Run]) -> u64 {
    let mut spans: Vec<(u64, u64)> = runs.iter().filter_map(|run| span(run)).collect();
    spans.sort_unstable();
    let mut seen = 0;
    let mut sum = 0;
    for (start, end) in spans {
        sum += end.saturating_sub(start.max(seen));
        seen = seen.max(end);
    }
    sum / 60
}

/// The middle time of the commits of other branches where the same longest workflow was green too.
fn usual(own: &Run, recent: &[Run]) -> Option<u64> {
    let is_other = |run: &Run| {
        run.head_sha != own.head_sha
            && (run.head_branch.is_none() || run.head_branch != own.head_branch)
    };
    let mut commits: BTreeMap<&str, Vec<&Run>> = BTreeMap::new();
    for run in recent.iter().filter(|run| is_other(run)) {
        commits.entry(&run.head_sha).or_default().push(run);
    }
    let mut times: Vec<u64> = commits
        .into_values()
        .map(|runs| newest(runs.into_iter()))
        .filter(|runs| runs.iter().any(|run| run.path == own.path))
        .map(|runs| minutes(&runs))
        .collect();
    times.sort_unstable();
    (times.len() >= ENOUGH).then(|| times[times.len() / 2])
}

/// A refusal when the checks of this commit ran longer than the goal and much longer than usual.
pub(crate) fn too_slow<E>(
    runs: &[Run],
    allowed: Option<u64>,
    recent: impl FnOnce() -> Result<Vec<Run>, E>,
) -> Result<Option<Reason>, E> {
    let own = newest(runs.iter());
    let took = minutes(&own);
    if took <= allowed.unwrap_or(GOAL).max(GOAL) {
        return Ok(None);
    }
    let Some(longest) = own.iter().max_by_key(|run| minutes(&[run])) else {
        return Ok(None);
    };
    let usual = usual(longest, &recent()?);
    // A busy day is no fault of the change.
    if usual.is_some_and(|usual| took <= usual + usual / 2) {
        return Ok(None);
    }
    Ok(Some(Reason::TooSlow {
        took,
        usual,
        longest: format!("{} (run {})", longest.path.escape_default(), longest.id),
        longest_took: minutes(&[longest]),
    }))
}

#[cfg(test)]
mod tests {
    use super::seconds;

    #[test]
    fn a_time_of_the_host_is_read_to_the_second() {
        for (text, wanted) in [
            ("1970-01-01T00:00:00Z", Some(0)),
            ("2024-02-29T00:00:00Z", Some(1_709_164_800)),
            ("2026-12-27T19:25:01Z", Some(1_798_399_501)),
            ("2026-13-27T19:25:01Z", None),
            ("2026-12-27 19:25", None),
            ("", None),
        ] {
            assert_eq!(seconds(text), wanted, "{text}");
        }
    }
}
