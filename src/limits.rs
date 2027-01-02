use std::fmt;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// What one job may use, with all its starts of a tool together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Processor time of the tools.
    pub work: Duration,
    /// Time in which the tools use less than `STILL` of processor time.
    pub silence: Duration,
    pub whole: Duration,
}

pub const LIMITS: Limits = Limits {
    work: Duration::from_secs(3600),
    silence: Duration::from_secs(300),
    whole: Duration::from_secs(7200),
};

const STILL: Duration = Duration::from_secs(1);
/// The time, in seconds since 1970, by which the CI job must end. The template sets it a little before the host's own limit.
pub const UNTIL: &str = "HARD_ENG_UNTIL";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Work,
    Silence,
    Whole,
    /// The end of the CI job draws near: a red with a message comes before the host cancels with none.
    Job,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reached {
    pub job: String,
    pub limit: Limit,
    pub limits: Limits,
    pub used: Option<Duration>,
    pub passed: Duration,
}

impl std::error::Error for Reached {}

impl fmt::Display for Reached {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (job, passed) = (&self.job, self.passed.as_secs());
        let used = self.used.map_or_else(
            || "a processor time that this system does not tell".to_owned(),
            |used| format!("{} s of processor time", used.as_secs()),
        );
        let (why, step) = match self.limit {
            Limit::Work => (
                format!(
                    "the limit of {} s of processor time. Other programs on the machine do not count",
                    self.limits.work.as_secs()
                ),
                "look for an endless loop, or make the work of the job smaller",
            ),
            Limit::Silence => (
                format!(
                    "the limit against a tool that hangs: less than {} s of processor time in {} s",
                    STILL.as_secs(),
                    self.limits.silence.as_secs()
                ),
                "look for a test or a tool that waits for something that never comes",
            ),
            Limit::Whole => (
                format!(
                    "the limit of {} s for the whole job, which only stops a job that never ends",
                    self.limits.whole.as_secs()
                ),
                "look for a test or a tool that never ends; on a very busy machine, run it again when the machine is free",
            ),
            Limit::Job => (
                "the time limit of this CI job, before the host would cancel it with no word"
                    .to_owned(),
                "make this part faster or split it, for example with fake clocks in place of real waits; never raise the limit to pass",
            ),
        };
        write!(
            out,
            "{job} was stopped by {why}. It used {used} in {passed} s. Next step: {step}"
        )
    }
}

/// Counts what one job uses, over each start of a tool in it.
pub(crate) struct Meter {
    pub(crate) job: String,
    limits: Limits,
    begun: Instant,
    /// When the CI job must end, counted from `begun`.
    until: Option<Duration>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// Processor time of the starts that have ended.
    ended: Duration,
    current: Duration,
    last: Duration,
    /// When the tools last did real work, and the reading then.
    moved: (Duration, Duration),
    /// The part of the job that counts now, and when it began.
    part: Option<(String, Duration)>,
}

impl Meter {
    pub(crate) fn new(job: &str, limits: Limits) -> Self {
        Self {
            job: job.to_owned(),
            limits,
            begun: Instant::now(),
            until: until(std::env::var(UNTIL).ok().as_deref(), SystemTime::now()),
            state: Mutex::default(),
        }
    }

    /// Leaves out the limits on what the tools do.
    pub(crate) fn only_the_clock(&mut self) {
        self.limits.work = Duration::MAX;
        self.limits.silence = Duration::MAX;
    }

    /// A new start: its processor time counts from zero, and the time before it was no silence of a tool.
    pub(crate) fn start(&self) {
        self.start_at(self.begun.elapsed());
    }

    fn start_at(&self, passed: Duration) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let current = std::mem::take(&mut state.current);
        state.ended += current;
        state.last = Duration::ZERO;
        state.moved = (passed, Duration::ZERO);
    }

    /// A job with one start for each part, such as a package, has its limits for each of them. So its bound grows with the project.
    pub(crate) fn begin_part(&self, part: &str) {
        self.begin_part_at(self.begun.elapsed(), part);
    }

    fn begin_part_at(&self, passed: Duration, part: &str) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        *state = State {
            moved: (passed, Duration::ZERO),
            part: Some((part.to_owned(), passed)),
            ..State::default()
        };
    }

    /// The tool shows life in another way than by processor time.
    pub(crate) fn stir(&self) {
        self.stir_at(self.begun.elapsed());
    }

    fn stir_at(&self, passed: Duration) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.moved = (passed, state.last);
    }

    pub(crate) fn reached(&self, used: Option<Duration>) -> Option<Reached> {
        self.reached_at(self.begun.elapsed(), used)
    }

    fn reached_at(&self, at: Duration, used: Option<Duration>) -> Option<Reached> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let now = used.unwrap_or_default();
        state.current = state.current.max(now);
        let total = state.ended + state.current;
        // A lower reading means that a process ended and took its time with it.
        if now < state.last || now.saturating_sub(state.moved.1) >= STILL {
            state.moved = (at, now);
        }
        state.last = now;
        let (job, passed) = match &state.part {
            Some((part, from)) => (format!("{} of {part}", self.job), at.saturating_sub(*from)),
            None => (self.job.clone(), at),
        };
        let limit = if self.until.is_some_and(|until| at >= until) {
            Limit::Job
        } else if total >= self.limits.work {
            Limit::Work
        } else if passed >= self.limits.whole {
            Limit::Whole
        } else if used.is_some() && at.saturating_sub(state.moved.0) >= self.limits.silence {
            Limit::Silence
        } else {
            return None;
        };
        Some(Reached {
            job,
            limit,
            limits: self.limits,
            used: used.map(|_| total),
            passed,
        })
    }
}

/// The time left from `now` to the end that the CI job names. A value that is not a whole number of seconds, or one
/// too large for the clock, is no end.
fn until(given: Option<&str>, now: SystemTime) -> Option<Duration> {
    let end = UNIX_EPOCH.checked_add(Duration::from_secs(given?.trim().parse().ok()?))?;
    Some(end.duration_since(now).unwrap_or_default())
}

pub(crate) fn limits() -> Limits {
    #[cfg(debug_assertions)]
    if let Some(given) = std::env::var("HARD_ENG_TEST_LIMITS").ok().and_then(read) {
        return given;
    }
    LIMITS
}

#[cfg(debug_assertions)]
fn read(text: String) -> Option<Limits> {
    let mut seconds = text.split(',').map(|part| part.parse().ok());
    let mut next = || seconds.next().flatten().map(Duration::from_secs);
    Some(Limits {
        work: next()?,
        silence: next()?,
        whole: next()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: fn(u64) -> Duration = Duration::from_secs;

    fn meter() -> Meter {
        let limits = Limits {
            work: S(100),
            silence: S(30),
            whole: S(1000),
        };
        Meter::new("js-test", limits)
    }

    fn limit(meter: &Meter, passed: u64, used: Option<u64>) -> Option<Limit> {
        meter
            .reached_at(S(passed), used.map(S))
            .map(|reached| reached.limit)
    }

    #[test]
    fn a_busy_machine_ends_no_job_that_still_works() {
        let job = meter();
        job.start_at(S(0));
        for step in 1..=40 {
            assert_eq!(limit(&job, step * 20, Some(step)), None, "step {step}");
        }
    }

    #[test]
    fn the_work_of_all_starts_of_a_job_counts_against_one_limit() {
        let job = meter();
        job.start_at(S(0));
        assert_eq!(limit(&job, 10, Some(60)), None);
        job.start_at(S(11));
        assert_eq!(limit(&job, 12, Some(39)), None);
        assert_eq!(limit(&job, 13, Some(40)), Some(Limit::Work));
    }

    #[test]
    fn a_tool_that_hangs_is_stopped_and_the_time_before_a_start_is_no_silence() {
        let job = meter();
        job.start_at(S(0));
        assert_eq!(limit(&job, 5, Some(5)), None);
        assert_eq!(limit(&job, 34, Some(5)), None);
        job.start_at(S(34));
        assert_eq!(limit(&job, 63, Some(0)), None);
        assert_eq!(limit(&job, 64, Some(0)), Some(Limit::Silence));
    }

    #[test]
    fn work_after_a_process_took_its_time_with_it_is_no_silence() {
        let job = meter();
        job.start_at(S(0));
        assert_eq!(limit(&job, 10, Some(50)), None);
        for step in 0..8 {
            assert_eq!(limit(&job, 12 + step * 10, Some(step * 4)), None, "{step}");
        }
        assert_eq!(limit(&job, 112, Some(28)), Some(Limit::Silence));
    }

    #[test]
    fn a_tool_that_only_starts_short_processes_is_no_silence() {
        let job = meter();
        job.start_at(S(0));
        for step in 1..=10 {
            job.stir_at(S(step * 20));
            assert_eq!(limit(&job, step * 20 + 19, Some(0)), None, "{step}");
        }
        assert_eq!(limit(&job, 230, Some(0)), Some(Limit::Silence));
    }

    #[test]
    fn each_part_of_a_job_has_the_limits_and_the_message_names_it() {
        let job = meter();
        job.start_at(S(0));
        assert_eq!(limit(&job, 990, Some(90)), None);
        job.begin_part_at(S(991), "packages/web");
        job.start_at(S(991));
        assert_eq!(limit(&job, 1500, Some(90)), None);
        let told = job
            .reached_at(S(1501), Some(S(100)))
            .map(|reached| reached.to_string())
            .unwrap_or_default();
        for text in [
            "js-test of packages/web was stopped by the limit of 100 s of processor time",
            "It used 100 s of processor time in 510 s",
        ] {
            assert!(told.contains(text), "{told}");
        }
        job.begin_part_at(S(1600), "packages/api");
        assert_eq!(limit(&job, 1601, Some(1)), None);
    }

    #[test]
    fn a_ci_job_near_its_end_is_stopped_red_with_a_message_before_the_host_cancels_it() {
        let mut job = meter();
        job.until = until(Some("1100"), UNIX_EPOCH + S(1000));
        job.begin_part_at(S(0), "packages/web");
        job.start_at(S(0));
        assert_eq!(limit(&job, 99, Some(1)), None);
        let reached = job.reached_at(S(100), Some(S(2)));
        assert_eq!(
            reached.as_ref().map(|reached| reached.limit),
            Some(Limit::Job)
        );
        let told = reached
            .map(|reached| reached.to_string())
            .unwrap_or_default();
        for text in [
            "js-test of packages/web was stopped by the time limit of this CI job",
            "Next step: make this part faster or split it",
        ] {
            assert!(told.contains(text), "{told}");
        }
        assert_eq!(until(Some("900"), UNIX_EPOCH + S(1000)), Some(S(0)));
        for unread in [None, Some(""), Some("soon"), Some("-5")] {
            assert_eq!(until(unread, UNIX_EPOCH + S(1000)), None, "{unread:?}");
        }
    }

    #[test]
    fn a_system_that_tells_no_processor_time_has_only_the_whole_limit() {
        let job = meter();
        job.start_at(S(0));
        assert_eq!(limit(&job, 999, None), None);
        assert_eq!(limit(&job, 1000, None), Some(Limit::Whole));
    }

    #[test]
    fn the_message_names_the_job_the_limit_and_what_was_used() {
        let job = meter();
        job.start_at(S(0));
        let told = job
            .reached_at(S(31), Some(S(0)))
            .map(|reached| reached.to_string())
            .unwrap_or_default();
        for text in [
            "js-test was stopped by the limit against a tool that hangs",
            "It used 0 s of processor time in 31 s",
            "Next step: look for a test",
        ] {
            assert!(told.contains(text), "{told}");
        }
    }
}
