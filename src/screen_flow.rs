//! The page in time: its data requests are held, the loading view is read, they are released or failed, and the view is
//! read again. A state is also read step by step.
use crate::screen_drag::drag;
use crate::screen_layout::Rule;
use crate::screen_page::{Found, LAST_TRY_SCRIPT, Unread, as_value, data, names_script, said};
use crate::screen_run::{Flow, Why};
use crate::screen_state::Step;
use serde::Deserialize;
use std::collections::BTreeMap;

pub(crate) const HOLD_SCRIPT: &str = include_str!("screen_hold.js");
pub(crate) const SWITCH_SCRIPT: &str = include_str!("screen_switch.js");
const FLOW_SCRIPT: &str = include_str!("screen_flow.js");
/// The loading views of one page that are judged, one after the other.
const VIEWS: u32 = 3;
/// A measure of time blocks only when this many takes in a row show it.
const TAKES: u32 = 5;
/// A tap that waits longer for the next frame is slow, and so is a frame that one task holds longer, in milliseconds.
const SLOW: u32 = 200;
const FLOW: &str = "window.hardEngFlow";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Moment {
    found: Vec<Found>,
    signs: BTreeMap<String, u32>,
    view: String,
    waiting: u32,
    /// The waiting requests that read what the page has not asked for before.
    #[serde(default)]
    reads: u32,
    failures: u32,
    #[serde(default)]
    tap: u32,
    #[serde(default)]
    frame: u32,
    /// The script of the longest frame of the step.
    #[serde(default)]
    script: String,
}

fn eval(page: &Flow<'_>, script: &str) -> Result<String, Why> {
    let answer = page.call(&["eval", "--stdin"], script)?;
    Ok(said(&answer)?)
}

/// Reads one moment of the open page.
fn read(page: &Flow<'_>, moment: &str, target: Option<&str>) -> Result<Moment, Why> {
    let asked = serde_json::json!({"moment": moment, "target": target}).to_string();
    let script = FLOW_SCRIPT
        .replace("SWITCH_RULES", &as_value(SWITCH_SCRIPT))
        .replace("ASKED", &asked);
    let told = eval(page, &script)?;
    Ok(serde_json::from_str(&told).map_err(|_| Unread::AnswerForm)?)
}

/// Names the elements of the open page, then reads one moment of it.
fn ask(page: &Flow<'_>, moment: &str, target: Option<&str>) -> Result<Moment, Why> {
    eval(page, &names_script())?;
    read(page, moment, target)
}

fn wait(page: &Flow<'_>, until: &str) -> Result<(), Why> {
    let answer = page.call(&["wait", "--fn", until], "")?;
    data::<serde_json::Value>(&answer)?;
    Ok(())
}

fn settle(page: &Flow<'_>, action: &str) -> Result<(), Why> {
    eval(page, &format!("String({FLOW}.{action}())"))?;
    wait(page, &format!("{FLOW}.isQuiet()"))
}

/// Opens the page and waits for its first request for data. A page that asks for none is waited for 1.5 seconds.
fn start(page: &Flow<'_>) -> Result<(), Why> {
    page.open_held()?;
    wait(
        page,
        &format!("{FLOW}.isQuiet() && ({FLOW}.waiting() > 0 || performance.now() > 1500)"),
    )
}

/// What the page does between its start and its data, for each request that follows the one before.
pub(crate) fn loading(page: &Flow<'_>) -> Result<Vec<Found>, Why> {
    start(page)?;
    let mut held = ask(page, "held", None)?;
    if held.waiting == 0 {
        page.check_page()?;
        return Ok(Vec::new());
    }
    let (signs, first_view) = (held.signs.clone(), held.view.clone());
    let mut found = Vec::new();
    let mut views = 0;
    let mut is_all_reads = held.reads > 0;
    let last = loop {
        settle(page, "release")?;
        let mut after = ask(page, "after", None)?;
        // A view that the data does not change is no loading view, so it may show nothing.
        if after.view != held.view {
            found.append(&mut held.found);
        }
        if after.failures == 0 {
            found.append(&mut after.found);
        } else {
            found.push(Found::screen(Rule::AfterFailure, after.failures));
        }
        views += 1;
        if after.waiting == 0 {
            break after;
        }
        is_all_reads &= after.reads > 0;
        if views == VIEWS {
            // Without a loading sign nobody waits for the data.
            let is_waited_for = !after.signs.is_empty();
            let rule = if is_all_reads && is_waited_for && after.failures == 0 {
                Rule::DataInLine
            } else {
                Rule::ChainLeft
            };
            found.push(Found::screen(rule, VIEWS));
            break after;
        }
        held = ask(page, "held", None)?;
    };
    if last.waiting == 0 && last.failures == 0 {
        page.check_page()?;
    }
    // A sign that stays when the data is there, such as a dot that beats, says nothing about loading.
    let is_gone = |(sign, many): (&String, &u32)| last.signs.get(sign).unwrap_or(&0) < many;
    if signs.iter().any(is_gone) && last.view != first_view && fails_in_silence(page)? {
        found.push(Found::screen(Rule::FailureHidden, 1));
    }
    Ok(found)
}

/// True when the page shows the same loading view after its requests failed.
fn fails_in_silence(page: &Flow<'_>) -> Result<bool, Why> {
    start(page)?;
    let held = ask(page, "failed", None)?;
    if held.waiting == 0 {
        page.check_page()?;
        return Ok(false);
    }
    settle(page, "fail")?;
    // A page can ask again some seconds later, before it tells of the failure.
    eval(page, LAST_TRY_SCRIPT)?;
    let failed = read(page, "failed", None)?;
    Ok(!failed.signs.is_empty() && failed.view == held.view)
}

#[derive(Default)]
struct Take {
    found: Vec<Found>,
    /// The longest wait of a tap and the longest held frame of each step, in milliseconds.
    times: Vec<(u32, u32)>,
    /// The script of the longest frame of each step, or nothing.
    scripts: Vec<String>,
}

/// Takes the steps one by one, with the data of each step held until its first view is read. A page that asks for no data, as its capture shows, has no first request to wait for.
fn take(page: &Flow<'_>, steps: &[Step], asks_data: bool) -> Result<Take, Why> {
    if asks_data {
        start(page)?;
    } else {
        page.open_held()?;
    }
    settle(page, "open")?;
    page.check_page()?;
    let mut take = Take::default();
    for step in steps {
        // A wait for an element cannot end while the data that brings it is held.
        if matches!(step, Step::See(_)) {
            page.take_step(step)?;
            take.times.push((0, 0));
            take.scripts.push(String::new());
            continue;
        }
        eval(page, &format!("String({FLOW}.hold())"))?;
        let target = match step {
            Step::Click(element) => Some(element.as_str()),
            _ => None,
        };
        ask(page, "before", target)?;
        if let Step::Drag(from, to) = step {
            let jump = drag(|words, input| page.call(words, input), from, to)?;
            if jump > 0 {
                take.found.push(Found::screen(Rule::DragJump, jump));
            }
        } else {
            page.take_step(step)?;
        }
        data::<serde_json::Value>(&page.call(&["wait", "100"], "")?)?;
        read(page, "during", None)?;
        settle(page, "open")?;
        read(page, "timed", None)?;
        let done = ask(page, "done", None)?;
        take.found.extend(done.found);
        take.scripts.push(done.script);
        take.times.push(match target {
            Some(_) => (done.tap, done.frame),
            None => (0, 0),
        });
    }
    Ok(take)
}

fn slow_steps(times: &[(u32, u32)]) -> Vec<(bool, bool)> {
    let is_slow = |&(tap, frame): &(u32, u32)| (tap > SLOW, tap <= SLOW && frame > SLOW);
    times.iter().map(is_slow).collect()
}

/// What each step of a state does to the page.
pub(crate) fn stepped(page: &Flow<'_>, steps: &[Step], asks_data: bool) -> Result<Vec<Found>, Why> {
    let first = take(page, steps, asks_data)?;
    let mut slow = slow_steps(&first.times);
    let mut found = first.found;
    let mut takes = 1;
    // A busy machine can show a fault in one take, so only one that a second take shows too counts.
    while takes < TAKES
        && (slow.iter().any(|one| one.0 || one.1) || takes == 1 && !found.is_empty())
    {
        let again = take(page, steps, asks_data)?;
        for (one, other) in slow.iter_mut().zip(slow_steps(&again.times)) {
            *one = (one.0 && other.0, one.1 && other.1);
        }
        if takes == 1 {
            let count = found.len();
            found.retain(|one| again.found.iter().any(|other| one.is_same(other)));
            if found.len() < count {
                println!(
                    "told: a step showed a fault in one take and not in the next, so it does not block"
                );
            }
        }
        takes += 1;
    }
    for (&(is_slow_tap, is_long_frame), script) in slow.iter().zip(&first.scripts) {
        if is_slow_tap {
            found.push(Found::screen(Rule::SlowTap, 1));
        }
        if is_long_frame {
            found.push(Found::screen(Rule::LongFrame, 1).with_script(script));
        }
    }
    let first_slow = slow_steps(&first.times);
    let is_once =
        |(first, last): (&(bool, bool), &(bool, bool))| first.0 && !last.0 || first.1 && !last.1;
    if first_slow.iter().zip(&slow).any(is_once) {
        println!(
            "told: a step was slow in one take and not in each of {TAKES}, so it does not block"
        );
    }
    Ok(found)
}

/// What still moves on the open page when the person asks for less motion.
pub(crate) fn reduced(page: &Flow<'_>) -> Result<Vec<Found>, Why> {
    let media = |words: &[&str]| -> Result<(), Why> {
        data::<serde_json::Value>(&page.call(words, "")?)?;
        Ok(())
    };
    media(&["set", "media", "light", "reduced-motion"])?;
    let moment = read(page, "reduced", None)?;
    media(&["set", "media", "light"])?;
    Ok(moment.found)
}
