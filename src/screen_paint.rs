//! How long a page stays white before its first content, at the speed of a phone, in a browser with no script of ours.
use crate::screen_run::{App, NO_PACKETS, NOWHERE, OWN, SITES_APART, is_given_up, screen_text};
use crate::work::{TempFolder, tool_command};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// A page that shows nothing for longer than this looks broken to a person.
pub(crate) const LIMIT: u32 = 1000;
/// Less than this more than at the base is the noise of the machine, also above the limit.
const MARGIN: u32 = 250;
/// The page waits this long for its first content, at most.
const WAIT_TIME: u32 = 5000;
const WAIT: Duration = Duration::from_millis(WAIT_TIME as u64);
const ANSWER_TIME: Duration = Duration::from_secs(20);
const POLL_TIME: Duration = Duration::from_millis(50);
const PAINT_POLL: Duration = Duration::from_millis(10);
pub(crate) const PHONE: u32 = 390;
const HEIGHT: u32 = 844;
/// The time of `BENCH` on a 4-processor cloud machine such as a GitHub runner, where pages are not slowed. A faster
/// machine is slowed to it, so a page white for 1 s there is white for 1 s here too.
const TARGET: f64 = 13.0;
const BENCH: &str = "(() => { const start = performance.now(); let sum = 0; for (let at = 0; at < 1e7; at += 1) sum += at % 7; return sum > 0 ? performance.now() - start : 0; })()";
const BENCH_RUNS: usize = 5;
const FIRST: &str = "performance.getEntriesByName(\"first-contentful-paint\")[0]?.startTime ?? -1";
/// Each page is loaded this often in each app, base and head in turns; the faster time counts.
const TAKES: usize = 2;

/// One page to measure in one app.
pub(crate) struct Asked<'a> {
    pub app: App,
    pub route: &'a str,
    pub address: String,
}

/// The milliseconds to the first content of each page; a page with none in time counts as `WAIT`, and one that did
/// not load has no entry.
pub(crate) type Times = BTreeMap<(App, String), u32>;

/// What one load of a page showed.
enum Load {
    First(u32),
    Blank,
    /// The browser did not get the page, or the server answered with an error, so the page is not there.
    Missing,
}

/// The browser over its pipe: it reads orders from the file 3 and writes answers to the file 4.
struct Chrome {
    child: Child,
    input: ChildStdin,
    told: mpsc::Receiver<Value>,
    last: u64,
    /// The status of each answer for a document since the last navigation, with the frame that asked.
    answers: Vec<(String, u64)>,
    session: Option<String>,
    /// How much slower each page runs.
    rate: f64,
    _folder: TempFolder,
}

impl Chrome {
    fn start(program: &Path, open: &str) -> Result<Self, String> {
        let folder = TempFolder::create("paint").map_err(|error| error.0)?;
        let mut command = tool_command(Path::new("sh"), folder.path());
        let mut words = vec![
            "--headless".to_owned(),
            "--remote-debugging-pipe".to_owned(),
            "--no-first-run".to_owned(),
            "--no-default-browser-check".to_owned(),
            "--disable-background-networking".to_owned(),
            "--disable-component-update".to_owned(),
            "--disable-dev-shm-usage".to_owned(),
            "--mute-audio".to_owned(),
            format!("--proxy-server={NOWHERE}"),
            format!(
                "--proxy-bypass-list={}",
                format!("{OWN}{open}").trim_end_matches(',')
            ),
            SITES_APART.to_owned(),
            NO_PACKETS.to_owned(),
        ];
        // As root the browser starts only without its sandbox, as with the tool of the other passes.
        if nix::unistd::geteuid().is_root() {
            words.push("--no-sandbox".to_owned());
        }
        words.push("about:blank".to_owned());
        let mut data = std::ffi::OsString::from("--user-data-dir=");
        data.push(folder.path().join("data"));
        command
            .args([
                "-c",
                "exec \"$0\" \"$@\" 3<&0 4>&1 </dev/null >/dev/null 2>/dev/null",
            ])
            .arg(program)
            .arg(data)
            .args(&words)
            .env("HOME", folder.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = command.spawn().map_err(|error| error.to_string())?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("the browser has no pipe".into());
        };
        let (send, told) = mpsc::channel();
        std::thread::spawn(move || {
            for message in BufReader::new(output).split(0).map_while(Result::ok) {
                let Ok(message) = serde_json::from_slice(&message) else {
                    return;
                };
                if send.send(message).is_err() {
                    return;
                }
            }
        });
        let chrome = Self {
            child,
            input,
            told,
            last: 0,
            answers: Vec::new(),
            session: None,
            rate: 1.0,
            _folder: folder,
        };
        Ok(chrome)
    }

    /// A page of its own for one load, so no paint of an earlier load is read as the paint of this one, also where only
    /// the hash of the address differs.
    fn open(&mut self) -> Result<String, String> {
        self.session = None;
        let made = self.ask("Target.createTarget", &json!({"url": "about:blank"}))?;
        let target = made["targetId"].as_str().ok_or("the browser has no page")?;
        let target = target.to_owned();
        let attached = self.ask(
            "Target.attachToTarget",
            &json!({"targetId": target, "flatten": true}),
        )?;
        let session = attached["sessionId"]
            .as_str()
            .ok_or("the page took no order")?;
        self.session = Some(session.to_owned());
        let size =
            json!({"width": PHONE, "height": HEIGHT, "deviceScaleFactor": 1, "mobile": true});
        self.ask("Emulation.setDeviceMetricsOverride", &size)?;
        self.ask("Network.enable", &json!({}))?;
        self.ask("Network.setCacheDisabled", &json!({"cacheDisabled": true}))?;
        self.ask("Network.setBypassServiceWorker", &json!({"bypass": true}))?;
        self.ask("Page.enable", &json!({}))?;
        self.ask("Performance.enable", &json!({}))?;
        self.ask(
            "Emulation.setCPUThrottlingRate",
            &json!({"rate": self.rate}),
        )?;
        Ok(target)
    }

    /// Also ends what the page still waits for.
    fn close(&mut self, target: &str) {
        self.session = None;
        let _ = self.ask("Target.closeTarget", &json!({"targetId": target}));
    }

    fn ask(&mut self, method: &str, given: &Value) -> Result<Value, String> {
        self.ask_within(method, given, ANSWER_TIME)?
            .ok_or_else(|| format!("the browser did not answer {method}"))
    }

    /// The answer, or none when it did not come in `wait`. An error only when the browser cannot go on.
    fn ask_within(
        &mut self,
        method: &str,
        given: &Value,
        wait: Duration,
    ) -> Result<Option<Value>, String> {
        self.last += 1;
        let id = self.last;
        let mut message = json!({"id": id, "method": method, "params": given});
        if let Some(session) = &self.session {
            message["sessionId"] = session.clone().into();
        }
        let mut bytes = message.to_string().into_bytes();
        bytes.push(0);
        self.input
            .write_all(&bytes)
            .and_then(|()| self.input.flush())
            .map_err(|_| "the browser stopped".to_owned())?;
        let until = Instant::now() + wait;
        loop {
            if is_given_up() {
                return Err("stopped".into());
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            match self.told.recv_timeout(left.min(POLL_TIME)) {
                Ok(answer) if answer["id"] == id => {
                    return if answer["error"].is_null() {
                        Ok(Some(answer["result"].clone()))
                    } else {
                        Err(format!("the browser refused {method}"))
                    };
                }
                Ok(told) => self.note(&told),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("the browser stopped".into());
                }
            }
        }
    }

    /// Keeps the status of a document, which the browser tells apart from any paint, also for an empty error page.
    fn note(&mut self, told: &Value) {
        let given = &told["params"];
        if told["method"] != "Network.responseReceived" || given["type"] != "Document" {
            return;
        }
        if let (Some(frame), Some(status)) = (
            given["frameId"].as_str(),
            given["response"]["status"].as_u64(),
        ) {
            self.answers.push((frame.to_owned(), status));
        }
    }

    fn evaluate(&mut self, script: &str) -> Result<Value, String> {
        let answer = self.ask(
            "Runtime.evaluate",
            &json!({"expression": script, "returnByValue": true}),
        )?;
        Ok(answer["result"]["value"].clone())
    }

    /// Finds how much slower each page must run for the speed of `TARGET`.
    fn slow_down(&mut self) -> Result<(), String> {
        let target = self.open()?;
        self.rate = rate(self.bench()?.unwrap_or_default());
        self.close(&target);
        Ok(())
    }

    /// The median time of `BENCH` in the page now, or none when the page is too busy to answer.
    fn bench(&mut self) -> Result<Option<f64>, String> {
        let mut times = Vec::new();
        let asked = json!({"expression": BENCH, "returnByValue": true});
        for _ in 0..BENCH_RUNS {
            let Some(answer) = self.ask_within("Runtime.evaluate", &asked, WAIT)? else {
                return Ok(None);
            };
            times.push(answer["result"]["value"].as_f64().unwrap_or_default());
        }
        times.sort_unstable_by(f64::total_cmp);
        Ok(Some(times[BENCH_RUNS / 2]))
    }

    /// The milliseconds that the thread of the page has worked until now.
    fn busy(&mut self) -> Result<f64, String> {
        let answer = self.ask_within("Performance.getMetrics", &json!({}), WAIT)?;
        let metrics = answer
            .as_ref()
            .and_then(|answer| answer["metrics"].as_array());
        let work = metrics
            .into_iter()
            .flatten()
            .find(|metric| metric["name"] == "TaskDuration");
        Ok(work
            .and_then(|metric| metric["value"].as_f64())
            .map_or(0.0, |seconds| seconds * 1000.0))
    }

    /// The time at the speed of `TARGET` of a first content that came now. The machine may be slower than at the
    /// start, or than `TARGET`, so it is measured again.
    fn at_phone_speed(&mut self, time: f64) -> Result<u32, String> {
        let busy = self.busy()?;
        let bench = self.bench()?.unwrap_or(TARGET);
        Ok(phone_time(time, busy, bench))
    }

    /// Whether the latest answer for the document of this frame was an error.
    fn is_error(&self, frame: &str) -> bool {
        let last = self.answers.iter().rev().find(|(one, _)| one == frame);
        last.is_some_and(|(_, status)| *status >= 400)
    }

    /// The milliseconds from the start of the load to the first content.
    fn first(&mut self, address: &str) -> Result<Load, String> {
        let target = self.open()?;
        let load = self.load(address);
        self.close(&target);
        load
    }

    /// The time of one take. A load that did not come is tried again, so a page has no time only when every one of its
    /// loads failed.
    fn time(&mut self, address: &str) -> Result<Option<u32>, String> {
        for _ in 0..=TAKES {
            match self.first(address)? {
                Load::First(time) => return Ok(Some(time.min(WAIT_TIME))),
                Load::Blank => return Ok(Some(WAIT_TIME)),
                Load::Missing => {}
            }
        }
        Ok(None)
    }

    fn load(&mut self, address: &str) -> Result<Load, String> {
        self.answers.clear();
        // A page that has not answered in the wait shows nothing, and the next pages still have their loads.
        let asked = json!({"url": address});
        let Some(gone) = self.ask_within("Page.navigate", &asked, WAIT)? else {
            return Ok(Load::Blank);
        };
        if gone["errorText"]
            .as_str()
            .is_some_and(|text| !text.is_empty())
        {
            return Ok(Load::Missing);
        }
        let frame = gone["frameId"].as_str().unwrap_or_default();
        let until = Instant::now() + WAIT;
        while Instant::now() < until {
            let time = self.evaluate(FIRST).ok().and_then(|time| time.as_f64());
            if self.is_error(frame) {
                return Ok(Load::Missing);
            }
            if let Some(time) = time.filter(|time| *time >= 0.0) {
                return Ok(Load::First(self.at_phone_speed(time)?));
            }
            std::thread::sleep(PAINT_POLL);
        }
        Ok(Load::Blank)
    }
}

impl Drop for Chrome {
    fn drop(&mut self) {
        self.session = None;
        let _ = self.ask("Browser.close", &json!({}));
        let until = Instant::now() + Duration::from_secs(2);
        while matches!(self.child.try_wait(), Ok(None)) && Instant::now() < until {
            std::thread::sleep(POLL_TIME);
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// How much slower the page must run, in steps of a half, so that the benchmark takes `TARGET`.
fn rate(bench: f64) -> f64 {
    if !bench.is_finite() || bench <= 0.0 {
        return 1.0;
    }
    ((TARGET / bench) * 2.0).round().max(2.0) / 2.0
}

/// The time without the share of the page's own work that only a machine slower than `TARGET` adds. A wait, such as
/// for a server or a timer, stays as it is.
fn phone_time(time: f64, busy: f64, bench: f64) -> u32 {
    let slow = if bench > TARGET {
        1.0 - TARGET / bench
    } else {
        0.0
    };
    (time - busy.min(time) * slow).round() as u32
}

/// Loads the head of each page, and only where it is over the limit the base too, both again in turns; the faster
/// time counts.
pub(crate) fn measure(program: &Path, open: &str, pages: &[Asked<'_>]) -> Result<Times, String> {
    let mut chrome = Chrome::start(program, open)?;
    chrome.slow_down()?;
    let mut times = Times::new();
    for take in 0..=TAKES {
        let time = |app, route: &str| times.get(&(app, route.to_owned())).copied();
        let again: Vec<&Asked<'_>> = pages
            .iter()
            .filter(|page| match take {
                0 => page.app == App::Head,
                _ => is_again(
                    take,
                    time(App::Base, page.route),
                    time(App::Head, page.route),
                ),
            })
            .collect();
        for page in again {
            let key = (page.app, page.route.to_owned());
            // A load that did not come has no time; the loads that came keep theirs.
            let Some(time) = chrome.time(&page.address)? else {
                continue;
            };
            let kept = times.entry(key).or_insert(time);
            *kept = (*kept).min(time);
        }
    }
    Ok(times)
}

/// A time in hundredths of a second, given in milliseconds.
fn seconds(hundredths: u32) -> String {
    format!("{:.2} s", f64::from(hundredths) / 100.0)
}

/// Whether a page is loaded again in a later take: a head over the limit, and in the last take not where the base
/// showed nothing either, since one load of the base may have been slow by chance.
fn is_again(take: usize, base: Option<u32>, head: Option<u32>) -> bool {
    head.is_some_and(|head| head > LIMIT) && (take < TAKES || base != Some(WAIT_TIME))
}

/// Whether the head stays white over the limit and, where the base has the page, by more than the noise above it.
pub(crate) fn is_new(base: Option<u32>, head: u32) -> bool {
    head > LIMIT && base.is_none_or(|base| head >= base + MARGIN.max(base / 4))
}

/// The new fault of a page that stays white too long, at the head against the base, which has no such page at `None`.
pub(crate) fn judge(route: &str, base: Option<u32>, head: u32) -> Option<String> {
    if !is_new(base, head) {
        return None;
    }
    let screen = screen_text(route, None, PHONE);
    let at_base = match base {
        // Rounded down, and the head up, so a time over the limit never reads as the limit.
        Some(time) => format!("the base takes {}", seconds(time / 10)),
        None => "the base has no such page or did not load".to_owned(),
    };
    Some(match head {
        WAIT_TIME.. => format!(
            "{screen}: the page stays white for more than 5 s at the processor speed of a phone, so a person sees no content; {at_base}"
        ),
        _ => format!(
            "{screen}: the page stays white for {} before its first content at the processor speed of a phone, over the limit of 1 s; {at_base}. Show content first and load the rest after",
            seconds(head.div_ceil(10))
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::{is_again, judge, phone_time, rate};

    #[test]
    fn the_work_of_a_page_on_a_busy_machine_counts_at_the_speed_of_a_phone() {
        assert_eq!(phone_time(1300.0, 1200.0, 26.0), 700);
        assert_eq!(phone_time(1300.0, 1200.0, 13.0), 1300);
        assert_eq!(phone_time(1300.0, 1200.0, 6.5), 1300);
        assert_eq!(phone_time(1700.0, 0.0, 26.0), 1700);
        assert_eq!(phone_time(1700.0, 9000.0, 26.0), 850);
    }

    #[test]
    fn a_time_over_the_limit_never_reads_as_the_limit() {
        let line = judge("/", Some(49), 1001);
        assert!(
            line.is_some_and(|line| line.contains("for 1.01 s") && line.contains("takes 0.04 s"))
        );
    }

    #[test]
    fn a_faster_machine_is_slowed_to_the_same_speed() {
        assert!((rate(13.0) - 1.0).abs() < f64::EPSILON);
        assert!((rate(3.25) - 4.0).abs() < f64::EPSILON);
        assert!((rate(5.5) - 2.5).abs() < f64::EPSILON);
        assert!((rate(26.0) - 1.0).abs() < f64::EPSILON);
        assert!((rate(f64::NAN) - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_base_slow_at_one_load_is_loaded_again() {
        assert!(is_again(1, None, Some(1600)));
        assert!(is_again(2, Some(1300), Some(1600)));
        assert!(is_again(2, None, Some(5000)));
        assert!(!is_again(2, Some(5000), Some(5000)));
        assert!(!is_again(1, Some(300), Some(900)));
        assert!(!is_again(2, Some(300), None));
    }

    #[test]
    fn only_a_page_that_turned_slow_is_new() {
        assert!(judge("/", Some(300), 1400).is_some());
        assert!(judge("/", None, 1400).is_some());
        assert!(judge("/", Some(300), 5000).is_some());
        assert!(judge("/", Some(300), 900).is_none());
        assert!(judge("/", Some(950), 1100).is_none());
        assert!(judge("/", Some(1500), 1600).is_none());
        assert!(judge("/", Some(1500), 5000).is_some());
        assert!(judge("/", Some(4900), 5000).is_none());
        assert!(judge("/", Some(5000), 1400).is_none());
        assert!(judge("/", Some(5000), 5000).is_none());
        assert!(judge("/", None, 5000).is_some_and(|line| line.contains("more than 5 s")));
        assert!(judge("/", Some(1000), 1400).is_some());
    }
}
