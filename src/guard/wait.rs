use super::shell::{self, Call, Loop, RUN_TIME, Reading, Rounds, Word};
use super::values;
use super::{Refusal, SHELLS, program, shell_text, unwrap};

/// The seconds from which one `sleep` is long, and those that a loop may wait.
const LONG: f64 = 30.0;
const LONG_LOOP: f64 = 60.0;
/// The rounds of a list, and the seconds of a wait, that the text does not give.
const UNKNOWN_ROUNDS: f64 = 30.0;
const UNKNOWN_SECONDS: f64 = 5.0;

/// Refuses a wait that holds the turn of the agent.
pub(super) fn refusal(command: &str) -> Option<Refusal> {
    let mut left = values::MOST;
    let mut texts = vec![(command.to_owned(), 1.0)];
    while let Some((text, times)) = texts.pop() {
        let Ok(reading) = shell::read(&text) else {
            continue;
        };
        for call in &reading.calls {
            if is_apart(&reading, call.at, 0) {
                continue;
            }
            let around = reading.loops.iter();
            let around: Vec<&Loop> = around.filter(|one| one.range.contains(&call.at)).collect();
            let times = around
                .iter()
                .fold(times, |times, one| times * rounds(&reading, one));
            for mut made in values::calls(&reading, call, &mut left) {
                let mut inner = Vec::new();
                unwrap(&mut made, &mut inner);
                if made
                    .limit
                    .as_ref()
                    .and_then(seconds)
                    .is_some_and(|most| most < LONG)
                {
                    continue;
                }
                inner.extend(started(&made));
                texts.extend(inner.into_iter().map(|text| (text, times)));
                let Some(slept) = slept(&made) else {
                    continue;
                };
                if times == 1.0 && slept.is_some_and(|slept| slept >= LONG) {
                    return Some(long("This `sleep`", "30 seconds or more"));
                }
                if times != 1.0 && slept.unwrap_or(UNKNOWN_SECONDS) * times > LONG_LOOP {
                    return Some(long("This loop with `sleep`", "more than 60 seconds"));
                }
            }
        }
    }
    None
}

fn long(what: &str, time: &str) -> Refusal {
    Refusal::Named(format!(
        "{what} can hold your turn for {time}. Run it in the background (`run_in_background: true` in Claude Code, else `<command> &`), or give it an end: `timeout 25 bash -c '<command>'`."
    ))
}

/// The text that a shell or `eval` runs.
fn started(call: &Call) -> Option<String> {
    let (first, words) = call.words.split_first()?;
    match program(&first.text) {
        "eval" => {
            let words: Vec<&str> = words.iter().map(|word| &*word.text).collect();
            Some(words.join(" "))
        }
        name if SHELLS.contains(&name) => shell_text(words, &call.input),
        _ => None,
    }
}

/// The seconds of a `sleep`, none inside when the text does not give them.
fn slept(call: &Call) -> Option<Option<f64>> {
    let (first, words) = call.words.split_first()?;
    let total = || words.iter().map(seconds).sum();
    (program(&first.text) == "sleep").then(total)
}

fn seconds(word: &Word) -> Option<f64> {
    let units = [('s', 1.0), ('m', 60.0), ('h', 3600.0), ('d', 86400.0)];
    let mut units = units.into_iter();
    let unit = units.find_map(|(sign, unit)| Some((word.text.strip_suffix(sign)?, unit)));
    let (number, unit) = unit.unwrap_or((&word.text, 1.0));
    number.parse::<f64>().ok().map(|number| number * unit)
}

fn rounds(reading: &Reading, one: &Loop) -> f64 {
    match &one.rounds {
        Rounds::Open => tries(reading, one).unwrap_or(f64::INFINITY),
        Rounds::Counted(count) => count.unwrap_or(UNKNOWN_ROUNDS),
        Rounds::Listed(words) => words.iter().map(listed).sum(),
    }
}

/// The number that a variable which the loop counts up is compared with in it.
fn tries(reading: &Reading, one: &Loop) -> Option<f64> {
    let counts = |name: &str| {
        let mut assigned = reading.assigned.iter();
        reading.unfollowed.contains(name)
            || assigned.any(|set| {
                set.name == name
                    && one.range.contains(&set.at)
                    && set.values.iter().any(|value| value.source.contains("$(("))
            })
    };
    let mut compared = reading.compared.iter();
    let last = compared.find(|last| one.range.contains(&last.at) && counts(&last.name))?;
    let name = last.to.source.trim_matches(['"', '$', '{', '}']);
    let given = reading.sources(name, last.at);
    let number = |word: &Word| word.text.parse::<f64>().ok();
    let most = number(&last.to).or_else(|| given.into_iter().find_map(number));
    Some(most.unwrap_or(UNKNOWN_ROUNDS))
}

/// The words that one word of a list stands for.
fn listed(word: &Word) -> f64 {
    if !word.text.contains(RUN_TIME) {
        return 1.0;
    }
    let between = |from: &str, to: &str| {
        let (from, to) = (from.parse::<f64>().ok()?, to.parse::<f64>().ok()?);
        Some((to - from).abs() + 1.0)
    };
    let braces = word
        .source
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'));
    let count = if let Some((from, to)) = braces.and_then(|inside| inside.split_once("..")) {
        between(from, to)
    } else {
        let reading = shell::read(&word.source).unwrap_or_default();
        let sequence = reading
            .calls
            .iter()
            .find(|call| call.words.first().is_some_and(|first| first.text == "seq"));
        sequence.and_then(|call| match call.words.get(1..).unwrap_or_default() {
            [to] => between("1", &to.text),
            [from, to] => between(&from.text, &to.text),
            _ => None,
        })
    };
    count.unwrap_or(UNKNOWN_ROUNDS)
}

/// True where the shell does not wait: in the background, or in a function that nothing here waits for.
fn is_apart(reading: &Reading, at: usize, depth: usize) -> bool {
    if reading.background.iter().any(|range| range.contains(&at)) {
        return true;
    }
    let Some((range, name)) = reading.function(at).filter(|_| depth < 5) else {
        return false;
    };
    let mut calls = reading.calls.iter().filter(|call| {
        !range.contains(&call.at) && call.words.first().is_some_and(|first| first.text == *name)
    });
    calls.all(|call| is_apart(reading, call.at, depth + 1))
}
