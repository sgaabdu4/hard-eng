//! The page in time: its data requests are held, the loading view is read, they are released or failed, and the view is
//! read again. A state is also read step by step.
use crate::screen_drag::drag;
use crate::screen_layout::Rule;
use crate::screen_page::{Found, LAST_TRY_SCRIPT, Unread, data, names_script};
use crate::screen_state::Step;
use serde::Deserialize;
use std::collections::BTreeMap;

pub(crate) const HOLD_SCRIPT: &str = include_str!("screen_hold.js");
const FLOW_SCRIPT: &str = include_str!("screen_flow.js");
/// The loading views of one page that are judged, one after the other.
const VIEWS: u32 = 3;
/// A measure of time blocks only when this many takes in a row show it.
const TAKES: u32 = 5;
/// A tap that waits longer for the next frame is slow, and so is a frame that one task holds longer, in milliseconds.
const SLOW: u32 = 200;
const FLOW: &str = "window.hardEngFlow";

/// The browser with one page. The requests for data of a page are held from its start.
pub(crate) trait Driven {
    type Stop: From<Unread>;
    fn open_held(&self) -> Result<(), Self::Stop>;
    fn call(&self, words: &[&str], input: &str) -> Result<String, Self::Stop>;
    fn take_step(&self, step: &Step) -> Result<(), Self::Stop>;
    /// The loaded page is still the one that was measured.
    fn check_page(&self) -> Result<(), Self::Stop>;
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Moment {
    found: Vec<Found>,
    signs: BTreeMap<String, u32>,
    view: String,
    waiting: u32,
    failures: u32,
    #[serde(default)]
    tap: u32,
    #[serde(default)]
    frame: u32,
    /// The script of the longest frame of the step.
    #[serde(default)]
    script: String,
}

#[derive(Deserialize)]
struct Told {
    result: String,
}

fn eval<D: Driven>(page: &D, script: &str) -> Result<String, D::Stop> {
    let answer = page.call(&["eval", "--stdin"], script)?;
    Ok(data::<Told>(&answer)?.result)
}

/// Reads one moment of the open page.
fn read<D: Driven>(page: &D, moment: &str, target: Option<&str>) -> Result<Moment, D::Stop> {
    let asked = serde_json::json!({"moment": moment, "target": target}).to_string();
    let told = eval(page, &FLOW_SCRIPT.replace("ASKED", &asked))?;
    Ok(serde_json::from_str(&told).map_err(|_| Unread::AnswerForm)?)
}

/// Names the elements of the open page, then reads one moment of it.
fn ask<D: Driven>(page: &D, moment: &str, target: Option<&str>) -> Result<Moment, D::Stop> {
    eval(page, &names_script())?;
    read(page, moment, target)
}

fn wait<D: Driven>(page: &D, until: &str) -> Result<(), D::Stop> {
    let answer = page.call(&["wait", "--fn", until], "")?;
    data::<serde_json::Value>(&answer)?;
    Ok(())
}

fn settle<D: Driven>(page: &D, action: &str) -> Result<(), D::Stop> {
    eval(page, &format!("String({FLOW}.{action}())"))?;
    wait(page, &format!("{FLOW}.isQuiet()"))
}

/// Opens the page and waits for its first request for data. A page that asks for none is waited for 1.5 seconds.
fn start<D: Driven>(page: &D) -> Result<(), D::Stop> {
    page.open_held()?;
    wait(
        page,
        &format!("{FLOW}.isQuiet() && ({FLOW}.waiting() > 0 || performance.now() > 1500)"),
    )
}

/// What the page does between its start and its data, for each request that follows the one before.
pub(crate) fn loading<D: Driven>(page: &D) -> Result<Vec<Found>, D::Stop> {
    start(page)?;
    let mut held = ask(page, "held", None)?;
    if held.waiting == 0 {
        page.check_page()?;
        return Ok(Vec::new());
    }
    let (signs, first_view) = (held.signs.clone(), held.view.clone());
    let mut found = Vec::new();
    let mut views = 0;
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
        if views == VIEWS {
            found.push(Found::screen(Rule::ChainLeft, VIEWS));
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
fn fails_in_silence<D: Driven>(page: &D) -> Result<bool, D::Stop> {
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

/// Takes the steps one by one, with the data of each step held until its first view is read.
fn take<D: Driven>(page: &D, steps: &[Step]) -> Result<Take, D::Stop> {
    start(page)?;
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
pub(crate) fn stepped<D: Driven>(page: &D, steps: &[Step]) -> Result<Vec<Found>, D::Stop> {
    let first = take(page, steps)?;
    let mut slow = slow_steps(&first.times);
    let mut found = first.found;
    let mut takes = 1;
    // A busy machine can show a fault in one take, so only one that a second take shows too counts.
    while takes < TAKES
        && (slow.iter().any(|one| one.0 || one.1) || takes == 1 && !found.is_empty())
    {
        let again = take(page, steps)?;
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
    for ((step, (is_slow_tap, is_long_frame)), script) in
        steps.iter().zip(&slow).zip(&first.scripts)
    {
        for (is_shown, rule) in [
            (is_slow_tap, Rule::SlowTap),
            (is_long_frame, Rule::LongFrame),
        ] {
            if *is_shown && matches!(step, Step::Click(_)) {
                let found_here = Found::screen(rule, 1);
                found.push(match rule {
                    Rule::LongFrame => found_here.with_script(script),
                    _ => found_here,
                });
            }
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
pub(crate) fn reduced<D: Driven>(page: &D) -> Result<Vec<Found>, D::Stop> {
    let media = |words: &[&str]| -> Result<(), D::Stop> {
        data::<serde_json::Value>(&page.call(words, "")?)?;
        Ok(())
    };
    media(&["set", "media", "light", "reduced-motion"])?;
    let moment = read(page, "reduced", None)?;
    media(&["set", "media", "light"])?;
    Ok(moment.found)
}
