//! A drag as a person does it: press, hold, lift, move and let go. The page may not move under it.
use crate::screen_page::{Unread, data};
use serde::Deserialize;

const SCRIPT: &str = include_str!("screen_drag.js");
/// Long enough for a part that waits for a long press.
const HOLD: &str = "350";
/// Past the few pixels that a part ignores, so that the drag has started.
const LIFT: f64 = 14.0;

#[derive(Deserialize)]
struct Told {
    result: String,
}

/// Drags the element `from` to the element `to`. The answer is how far the page or a list jumped, in pixels.
pub(crate) fn drag<E: From<Unread>>(
    call: impl Fn(&[&str], &str) -> Result<String, E>,
    from: &str,
    to: &str,
) -> Result<u32, E> {
    let ask = |asked: serde_json::Value| -> Result<String, E> {
        let script = SCRIPT.replace("ASKED", &asked.to_string());
        Ok(data::<Told>(&call(&["eval", "--stdin"], &script)?)?.result)
    };
    let act = |words: &[&str]| -> Result<(), E> {
        data::<serde_json::Value>(&call(words, "")?)?;
        Ok(())
    };
    let go = |[x, y]: [f64; 2], steps: &str| {
        let (x, y) = (format!("{x:.1}"), format!("{y:.1}"));
        act(&[
            "mouse",
            "move",
            &x,
            &y,
            "--steps",
            steps,
            "--duration",
            "300",
        ])
    };
    let points = ask(serde_json::json!(["start", from, to]))?;
    let points: Option<[[f64; 2]; 2]> =
        serde_json::from_str(&points).map_err(|_| Unread::AnswerForm)?;
    let [start, end] = points.ok_or(Unread::ToolFailed)?;
    let (x, y) = (end[0] - start[0], end[1] - start[1]);
    let part = LIFT / x.hypot(y).max(LIFT);
    let lifted = [start[0] + x * part, start[1] + y * part];
    let mut most = 0;
    let mut look = |at: [f64; 2]| -> Result<(), E> {
        act(&["wait", "150"])?;
        let told = ask(serde_json::json!(["held", at[0], at[1]]))?;
        most = most.max(told.parse::<u32>().map_err(|_| Unread::AnswerForm)?);
        Ok(())
    };
    go(start, "1")?;
    act(&["mouse", "down"])?;
    act(&["wait", HOLD])?;
    go(lifted, "4")?;
    look(lifted)?;
    go(end, "12")?;
    look(end)?;
    act(&["mouse", "up"])?;
    Ok(most)
}
