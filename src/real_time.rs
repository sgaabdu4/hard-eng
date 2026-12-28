//! How long the checks of a commit really worked, against the goal and against the project's other commits.

use crate::decision::Reason;
use crate::host::{Job, Run};
use std::collections::{BTreeMap, BTreeSet};

/// The goal: all checks of a request are through in this many minutes.
pub const GOAL: u64 = 20;
/// With fewer other commits than this, the project has no usual time yet.
const ENOUGH: usize = 3;
/// How many other commits tell the usual time.
const COMPARED: usize = 8;

/// The jobs of a run in one of its attempts.
pub(crate) type Jobs<'a, E> = dyn Fn(&Run, u32) -> Result<Vec<Job>, E> + 'a;

/// What the time of the checks says about a merge.
#[derive(Debug, PartialEq, Eq)]
pub enum Pace {
    Fine,
    /// Long, and the project has too few commits to say if that is new.
    Told(String),
    Slow(Reason),
}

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

/// If a run of a request tested its commit. A skipped or a cancelled one did not.
fn is_whole(run: &Run) -> bool {
    let ended = run.conclusion.as_deref();
    run.status == "completed"
        && run.event == "pull_request"
        && !matches!(ended, None | Some("skipped" | "cancelled"))
}

/// The newest run of each workflow. An older one of the same commit is a repeat, such as after a request was opened again.
fn newest<'a>(runs: impl Iterator<Item = &'a Run>) -> Vec<&'a Run> {
    let mut found: BTreeMap<&str, &Run> = BTreeMap::new();
    for run in runs.filter(|run| is_whole(run)) {
        let kept = found.entry(&run.path).or_insert(run);
        if kept.id < run.id {
            *kept = run;
        }
    }
    found.into_values().collect()
}

/// If the host's own times leave room for more than that many minutes. A second attempt hides the time of the first.
fn can_be_over(run: &Run, limit: u64) -> bool {
    let at = |time: &Option<String>| time.as_deref().and_then(seconds);
    let span = at(&run.run_started_at).zip(at(&run.updated_at));
    span.is_some_and(|(start, end)| run.run_attempt > 1 || end.saturating_sub(start) > limit * 60)
}

/// A job that ran, with the seconds in which it was ready, began and ended.
struct Worked {
    name: String,
    ready: u64,
    start: u64,
    end: u64,
}

impl Worked {
    fn of(job: Job) -> Option<Worked> {
        if matches!(job.conclusion.as_deref(), None | Some("skipped")) {
            return None;
        }
        let start = seconds(job.started_at.as_deref()?)?;
        let end = seconds(job.completed_at.as_deref()?)?;
        let ready = job.created_at.as_deref().and_then(seconds);
        (start <= end).then(|| Worked {
            name: job.name,
            ready: ready.unwrap_or(start),
            start,
            end,
        })
    }

    fn took(&self) -> u64 {
        self.end - self.start
    }
}

/// The jobs of a run that ran. Of a job that was run again the newest time counts, from the place that it had at first.
fn worked<E>(run: &Run, jobs: &Jobs<'_, E>) -> Result<Vec<Worked>, E> {
    let mut all: Vec<Worked> = Vec::new();
    for attempt in 1..=run.run_attempt {
        let found = jobs(run, attempt)?.into_iter().filter_map(Worked::of);
        // A job that a later attempt only takes over is listed again, as made after its own start.
        let found: Vec<Worked> = found.filter(|job| job.ready <= job.start).collect();
        let earlier = std::mem::take(&mut all);
        let is_new = |old: &Worked| !found.iter().any(|job| job.name == old.name);
        let (kept, again): (Vec<_>, Vec<_>) = earlier.into_iter().partition(is_new);
        all = kept;
        all.extend(found.into_iter().map(|job| Worked {
            ready:
                (again.iter().find(|old| old.name == job.name)).map_or(job.ready, |old| old.ready),
            ..job
        }));
    }
    Ok(all)
}

/// The jobs that ran one after the other for the longest time, in seconds, without the time in which one waited for a machine, a person or another run.
struct Row {
    took: u64,
    names: Vec<String>,
    longest: Option<(String, u64)>,
}

fn row(worked: &mut [Worked]) -> Row {
    worked.sort_unstable_by_key(|job| (job.end, job.ready));
    // The host makes a job in the second in which the last one that it needs ends.
    let mut sums: Vec<(u64, Option<usize>)> = Vec::new();
    for (at, job) in worked.iter().enumerate() {
        let earlier = worked.get(..at).unwrap_or_default();
        let before = earlier.iter().rposition(|other| other.end <= job.ready);
        let sum = before
            .and_then(|at| sums.get(at))
            .map_or(0, |(sum, _)| *sum);
        sums.push((sum + job.took(), before));
    }
    let mut all = Row {
        took: 0,
        names: Vec::new(),
        longest: None,
    };
    let mut at = (0..sums.len()).max_by_key(|at| sums.get(*at).map(|(sum, _)| *sum));
    all.took = at.and_then(|at| sums.get(at)).map_or(0, |(sum, _)| *sum);
    while let Some((job, (_, before))) = at.and_then(|at| worked.get(at).zip(sums.get(at))) {
        all.names.push(job.name.clone());
        if all
            .longest
            .as_ref()
            .is_none_or(|(_, took)| *took < job.took())
        {
            all.longest = Some((job.name.clone(), job.took()));
        }
        at = *before;
    }
    all
}

/// What another commit took, and the jobs that ran for it.
struct Other {
    took: u64,
    ran: BTreeSet<String>,
}

fn others<E>(own: &Run, recent: &[Run], jobs: &Jobs<'_, E>) -> Result<Vec<Other>, E> {
    let is_other = |run: &&Run| {
        run.head_sha != own.head_sha
            && (run.head_branch.is_none() || run.head_branch != own.head_branch)
    };
    let mut commits: BTreeMap<&str, Vec<&Run>> = BTreeMap::new();
    let mut order = Vec::new();
    for run in recent.iter().filter(is_other) {
        let known = commits.entry(&run.head_sha).or_insert_with(|| {
            order.push(run.head_sha.as_str());
            Vec::new()
        });
        known.push(run);
    }
    let mut found = Vec::new();
    for commit in order.into_iter().take(COMPARED) {
        let mut one = Other {
            took: 0,
            ran: BTreeSet::new(),
        };
        for run in newest(commits.remove(commit).unwrap_or_default().into_iter()) {
            let mut worked = worked(run, jobs)?;
            one.took = one.took.max(row(&mut worked).took);
            one.ran.extend(worked.into_iter().map(|job| job.name));
        }
        found.push(one);
    }
    Ok(found)
}

/// Compares the longest row of jobs of this commit with the goal and with the other commits.
pub(crate) fn judge<E>(
    runs: &[Run],
    allowed: Option<u64>,
    recent: impl FnOnce() -> Result<Vec<Run>, E>,
    jobs: &Jobs<'_, E>,
) -> Result<Pace, E> {
    let limit = allowed.unwrap_or(GOAL).max(GOAL);
    let mut most: Option<(&Run, Row)> = None;
    for run in newest(runs.iter()) {
        if !can_be_over(run, limit) {
            continue;
        }
        let row = row(&mut worked(run, jobs)?);
        if most.as_ref().is_none_or(|(_, most)| row.took > most.took) {
            most = Some((run, row));
        }
    }
    let Some((run, row)) = most.filter(|(_, row)| row.took > limit * 60) else {
        return Ok(Pace::Fine);
    };
    let Some((longest, longest_took)) = row.longest else {
        return Ok(Pace::Fine);
    };
    let mut others = others(run, &recent()?, jobs)?;
    // A commit that needed none of the long work says nothing about this one. A job that never ran before is new.
    let is_known = others.iter().any(|other| other.ran.contains(&longest));
    if is_known {
        others.retain(|other| other.ran.contains(&longest));
    }
    let took = row.took / 60;
    let names: Vec<String> = row
        .names
        .iter()
        .rev()
        .map(|name| name.escape_default().to_string())
        .collect();
    let work = format!(
        "{} of {} (run {})",
        names.join(", then "),
        run.path.escape_default(),
        run.id
    );
    if others.len() < ENOUGH {
        return Ok(Pace::Told(format!(
            " The checks worked for {took} minutes: {work}. The goal is {limit}. Too few other commits show if that is usual."
        )));
    }
    let mut times: Vec<u64> = others.iter().map(|other| other.took).collect();
    times.sort_unstable();
    let usual = times.get(times.len() * 3 / 4).copied().unwrap_or(0);
    // A busy day is no fault of the change.
    if row.took <= usual + usual / 2 {
        return Ok(Pace::Fine);
    }
    Ok(Pace::Slow(Reason::TooSlow(format!(
        "the checks of the head commit worked for {took} minutes one after the other; the goal is {limit}, and {} are usual here. They were {work}. The longest is {} with {}",
        usual / 60,
        longest.escape_default(),
        longest_took / 60
    ))))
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
