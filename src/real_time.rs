//! How long the checks of a commit really worked, against the goal and against the project's other commits.

use crate::decision::Reason;
use crate::host::{Job, Run};
use std::cell::Cell;
use std::cmp::Reverse;

/// The goal: all checks of a request are through in this many minutes.
pub const GOAL: u64 = 20;
/// With fewer other commits than this, the project has no usual time yet.
const ENOUGH: usize = 3;
/// How many runs of other commits are read for the usual time.
const COMPARED: usize = 8;

/// The jobs of a run in one of its attempts.
pub(crate) type Jobs<'a, E> = dyn Fn(&Run, u32) -> Result<Vec<Job>, E> + 'a;

/// What is told when a job that ran has no time.
type Unread = Cell<Option<String>>;

/// What the time of the checks says about a merge.
#[derive(Debug, PartialEq, Eq)]
pub enum Pace {
    Fine,
    /// Long, and the project has too few commits to say if that is new, or the host did not tell the time.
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

/// If the host's own times leave room for more than that many minutes. A second attempt hides the time of the first.
/// Without a time of the run its jobs tell it.
fn can_be_over(run: &Run, limit: u64) -> bool {
    run.run_attempt > 1 || span(run).is_none_or(|span| span > limit * 60)
}

/// The seconds from the start of a run to its end, with each wait in it.
fn span(run: &Run) -> Option<u64> {
    let at = |time: &Option<String>| time.as_deref().and_then(seconds);
    at(&run.updated_at)?.checked_sub(at(&run.run_started_at)?)
}

/// A job that ran, with the seconds in which it was ready, began and ended.
struct Worked {
    name: String,
    ready: u64,
    start: u64,
    end: u64,
}

impl Worked {
    /// `Err` holds the name of a job that ran and whose time the host does not give.
    fn of(job: Job) -> Result<Option<Worked>, String> {
        if matches!(job.conclusion.as_deref(), None | Some("skipped")) {
            return Ok(None);
        }
        let at = |time: &Option<String>| time.as_deref().and_then(seconds);
        let (Some(start), Some(end)) = (at(&job.started_at), at(&job.completed_at)) else {
            return Err(job.name);
        };
        let ready = at(&job.created_at);
        Ok((start <= end).then(|| Worked {
            name: job.name,
            ready: ready.unwrap_or(start),
            start,
            end,
        }))
    }

    fn took(&self) -> u64 {
        self.end - self.start
    }
}

/// The jobs of a run that ran. Of a job that was run again the newest time counts, from the place that it had at first.
fn worked<E>(run: &Run, jobs: &Jobs<'_, E>, unread: &Unread) -> Result<Vec<Worked>, E> {
    let mut all: Vec<Worked> = Vec::new();
    let mut without: Vec<String> = Vec::new();
    for attempt in 1..=run.run_attempt {
        let mut found: Vec<Worked> = Vec::new();
        for job in jobs(run, attempt)? {
            match Worked::of(job) {
                Ok(job) => found.extend(job),
                Err(name) => without.push(name),
            }
        }
        without.retain(|name| !found.iter().any(|job| job.name == *name));
        // A job that a later attempt only takes over is listed again, as made after its own start.
        found.retain(|job| job.ready <= job.start);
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
    if let Some(name) = without.first() {
        unread.set(Some(format!(
            " The time of the checks was not compared: the host gives no time for the job {} of run {}.",
            name.escape_default(),
            run.id
        )));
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

/// The runs of other commits that can tell the usual time: of the same workflow the longest ones, because a short one needed none of the long work.
fn others<'a>(own: &Run, recent: &'a [Run]) -> Vec<&'a Run> {
    let is_other = |run: &&Run| {
        is_whole(run)
            && run.head_sha != own.head_sha
            && (run.head_branch.is_none() || run.head_branch != own.head_branch)
    };
    let mut all: Vec<&Run> = recent.iter().filter(is_other).collect();
    // A workflow file with a new name has no runs of its own yet.
    if all.iter().any(|run| run.path == own.path) {
        all.retain(|run| run.path == own.path);
    }
    // A run without a time can be a long one, and its jobs tell it.
    all.sort_by_key(|run| Reverse(span(run).unwrap_or(u64::MAX)));
    all.truncate(COMPARED);
    all
}

/// The longest row of jobs of a commit. A newer run that did the same long job takes its place.
fn slowest<'a, E>(
    runs: &'a [Run],
    limit: u64,
    jobs: &Jobs<'_, E>,
    unread: &Unread,
) -> Result<Option<(&'a Run, Row)>, E> {
    let whole = || runs.iter().filter(|run| is_whole(run));
    let mut most: Option<(&Run, Row)> = None;
    for run in whole().filter(|run| can_be_over(run, limit)) {
        let row = row(&mut worked(run, jobs, unread)?);
        if most.as_ref().is_none_or(|(_, most)| row.took > most.took) {
            most = Some((run, row));
        }
    }
    let Some((own, own_row)) = most.filter(|(_, row)| row.took > limit * 60) else {
        return Ok(None);
    };
    // It is over the limit already, and a job without a time makes it only longer.
    unread.take();
    let longest = own_row.longest.as_ref().map(|(name, _)| name.clone());
    let mut newer: Vec<&Run> = whole()
        .filter(|run| run.path == own.path && run.id > own.id)
        .collect();
    newer.sort_by_key(|run| Reverse(run.id));
    for run in newer {
        let mut worked = worked(run, jobs, unread)?;
        if worked.iter().any(|job| Some(&job.name) == longest.as_ref()) {
            let row = row(&mut worked);
            return Ok((row.took > limit * 60).then_some((run, row)));
        }
        // It can hold a newer time of the long job.
        if let Some(told) = unread.take() {
            unread.set(Some(told));
            return Ok(None);
        }
    }
    Ok(Some((own, own_row)))
}

/// Compares the longest row of jobs of this commit with the goal and with the other commits.
pub(crate) fn judge<E>(
    runs: &[Run],
    allowed: Option<u64>,
    recent: impl FnOnce() -> Result<Vec<Run>, E>,
    jobs: &Jobs<'_, E>,
) -> Result<Pace, E> {
    let limit = allowed.unwrap_or(GOAL).max(GOAL);
    let unread = Unread::default();
    let Some((run, row)) = slowest(runs, limit, jobs, &unread)? else {
        return Ok(unread.take().map_or(Pace::Fine, Pace::Told));
    };
    unread.take();
    let Some((longest, longest_took)) = row.longest else {
        return Ok(Pace::Fine);
    };
    let recent = recent()?;
    // The time of each, and if the same long job ran.
    let mut times: Vec<(bool, u64)> = Vec::new();
    for other in others(run, &recent) {
        let mut worked = worked(other, jobs, &unread)?;
        let has_it = worked.iter().any(|job| job.name == longest);
        times.push((has_it, self::row(&mut worked).took));
    }
    // When none has it, the job is new or rare. A new one stands in a changed workflow, which a person merges.
    times.retain(|(has_it, _)| *has_it);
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
    times.sort_unstable_by_key(|(_, took)| Reverse(*took));
    // So many commits took at least this long, so it is no accident.
    let Some((_, usual)) = times.get(ENOUGH - 1).copied() else {
        return Ok(Pace::Told(format!(
            " The checks worked for {took} minutes: {work}. The goal is {limit}. Too few of the other commits that were read ran the longest job, {}, so nothing shows if that is usual.",
            longest.escape_default()
        )));
    };
    // A busy day is no fault of the change.
    if row.took <= usual + usual / 2 {
        return Ok(Pace::Fine);
    }
    // The usual time could be longer than it seems.
    if let Some(told) = unread.take() {
        return Ok(Pace::Told(told));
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
