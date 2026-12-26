use super::options::{Argument, Form, is_off, scan};
use super::shell::{self, CLOCK, Call, Loop, RUN_TIME, Reading, Rounds, Word, is_clock};
use super::values;
use super::{Refusal, SHELLS, fed, program, shell_texts, unwrap};
use std::collections::{HashMap, HashSet};

/// The seconds from which one `sleep` is long, and those that a loop may wait.
const LONG: f64 = 30.0;
const LONG_LOOP: f64 = 60.0;
/// The rounds of a list, and the seconds of a wait, that the text does not give.
pub(super) const UNKNOWN_ROUNDS: f64 = 30.0;
pub(super) const UNKNOWN_SECONDS: f64 = 5.0;

/// Refuses a wait that holds the turn of the agent.
pub(super) fn refusal(command: &str) -> Option<Refusal> {
    let mut left = values::MOST;
    let mut texts = vec![(command.to_owned(), 1.0, f64::INFINITY)];
    let mut read = HashMap::new();
    let mut seen = HashSet::new();
    while let Some((text, times, most)) = texts.pop() {
        let Ok(reading) = shell::read(&text) else {
            continue;
        };
        for call in &reading.calls {
            if is_apart(&reading, call.at, 0) {
                continue;
            }
            let (each, around) = each_round(&reading, call);
            let times = |slept: f64| {
                let around = around.iter().map(|one| rounds(&reading, one, slept));
                around.fold(times, |times, rounds| times * rounds)
            };
            let (mut count, mut total) = (0.0, 0.0);
            let piped = reading.piped(call.at);
            for (listed, call) in each {
                let mut longest = None;
                for mut made in values::calls(&reading, &call, &mut left) {
                    let mut inner = Vec::new();
                    unwrap(&mut made, &mut inner);
                    let limit = made.limit.as_ref();
                    let limit = limit.and_then(|limit| seconds(&reading, limit, call.at));
                    // `timeout 0` sets no end.
                    let limit = limit.filter(|limit| *limit > 0.0);
                    if limit.is_some_and(|most| most < LONG) {
                        continue;
                    }
                    if let Some(what) = watch(&made) {
                        return Some(long(&format!("`{what}`"), "30 seconds or more", ""));
                    }
                    // What `timeout` ends holds the turn no longer than that, in each round around it.
                    let most = limit.map_or(most, |limit| most.min(times(limit) * limit));
                    made.piped.clone_from(&piped);
                    inner.extend(started(&made));
                    let program = fed::text(&made);
                    let waits = program.map_or(&[][..], |(language, text)| {
                        let waits = read.entry((language, text));
                        waits.or_insert_with_key(|(language, text)| fed::waits(*language, text))
                    });
                    let mut waits = waits.iter();
                    if let Some(refusal) = waits.find_map(|wait| {
                        let rounds = wait.rounds * listed * times(wait.seconds);
                        long_program(rounds, rounds * wait.seconds, most)
                    }) {
                        return Some(refusal);
                    }
                    let times = times(UNKNOWN_SECONDS);
                    let inner = inner.into_iter();
                    let inner = inner.filter(|text| {
                        seen.insert((text.clone(), times.to_bits(), most.to_bits()))
                    });
                    texts.extend(inner.map(|text| (text, times, most)));
                    if let Some(slept) = slept(&reading, &made) {
                        let slept = slept.unwrap_or(UNKNOWN_SECONDS);
                        longest = Some(slept.max(longest.unwrap_or(0.0)));
                    }
                }
                if let Some(longest) = longest {
                    let rounds = listed * times(longest);
                    count += rounds;
                    total += rounds * longest;
                }
            }
            if count == 1.0 && total >= LONG {
                return Some(long("This `sleep`", "30 seconds or more", ""));
            }
            if count != 1.0 && total > LONG_LOOP && most > LONG_LOOP {
                let end = ", or give it an end: `timeout 25 bash -c '<command>'`";
                return Some(long("This loop with `sleep`", "more than 60 seconds", end));
            }
        }
    }
    None
}

/// A command of the host's tool that ends only when the run does.
fn watch(call: &Call) -> Option<&'static str> {
    const WATCHES: [(&str, &[&str], &[&str]); 4] = [
        ("gh pr checks --watch", &["pr", "checks"], &["--watch"]),
        ("gh run watch", &["run", "watch"], &[]),
        (
            "glab ci status --live",
            &["ci", "status"],
            &["--live", "-l"],
        ),
        (
            "glab pipeline status --live",
            &["pipeline", "status"],
            &["--live", "-l"],
        ),
    ];
    let (first, words) = call.words.split_first()?;
    let name = program(&first.text);
    let form = Form {
        values: "Rbi",
        long: &["repo", "interval", "branch"],
        ..Form::default()
    };
    let (arguments, _) = scan(words, form, false);
    let operands: Vec<&str> = arguments
        .iter()
        .filter_map(|argument| match argument {
            Argument::Operand(word) => Some(&*word.text),
            _ => None,
        })
        .collect();
    let has = |asked: &[&str]| {
        arguments.iter().any(|argument| match argument {
            Argument::Flag(name) => asked.contains(&&**name),
            Argument::Value(name, value) => asked.contains(&&**name) && !is_off(&value.text),
            _ => false,
        })
    };
    let (what, _, _) = WATCHES.iter().find(|(what, acts, flags)| {
        what.split(' ').next() == Some(name)
            && operands.starts_with(acts)
            && (flags.is_empty() || has(flags))
    })?;
    (!has(&["--help", "-h"])).then_some(*what)
}

fn long_program(rounds: f64, total: f64, most: f64) -> Option<Refusal> {
    let what = "A wait in this program";
    if rounds == 1.0 && total >= LONG {
        return Some(long(what, "30 seconds or more", ""));
    }
    (rounds != 1.0 && total > LONG_LOOP && most > LONG_LOOP).then(|| {
        long(
            what,
            "more than 60 seconds",
            ", or give it an end: `timeout 25 <command>`",
        )
    })
}

fn long(what: &str, time: &str, end: &str) -> Refusal {
    Refusal::Named(format!(
        "{what} can hold your turn for {time}. Run it in the background (`run_in_background: true` in Claude Code, else `(<command>) > <log file> 2>&1 &`){end}."
    ))
}

/// A `sleep` once for each word of a list that it takes its time from, and the other loops around it.
fn each_round<'r>(reading: &'r Reading, call: &Call) -> (Vec<(f64, Call)>, Vec<&'r Loop>) {
    let mut each = vec![(1.0, call.clone())];
    let mut around: Vec<&Loop> = reading.loops.iter().collect();
    around.retain(|one| one.range.contains(&call.at));
    if call.words.iter().any(|word| program(&word.text) == "sleep") {
        around.retain(|one| {
            let Rounds::Listed(name, words) = &one.rounds else {
                return true;
            };
            let is_used = call.words.iter().any(|word| word.holds(name));
            if !is_used || each.len() * words.len() > values::MOST {
                return true;
            }
            let with = |word: &Word| {
                let rounds = listed(reading, one, word);
                let fill = move |(times, call): &(f64, Call)| {
                    let mut call = call.clone();
                    for part in &mut call.words {
                        *part = part.filled(name, &word.text);
                    }
                    (times * rounds, call)
                };
                each.iter().map(fill).collect::<Vec<_>>()
            };
            each = words.iter().flat_map(with).collect();
            false
        });
    }
    (each, around)
}

/// The text that a shell or `eval` runs.
pub(super) fn started(call: &Call) -> Vec<String> {
    let Some((first, words)) = call.words.split_first() else {
        return Vec::new();
    };
    match program(&first.text) {
        "eval" => {
            let words: Vec<&str> = words.iter().map(|word| &*word.text).collect();
            vec![words.join(" ")]
        }
        name if SHELLS.contains(&name) => shell_texts(words, call),
        _ => Vec::new(),
    }
}

/// The seconds of a `sleep`, none inside when the text does not give them.
fn slept(reading: &Reading, call: &Call) -> Option<Option<f64>> {
    let (first, words) = call.words.split_first()?;
    let given = words.iter().map(|word| seconds(reading, word, call.at));
    (program(&first.text) == "sleep").then(|| given.sum())
}

fn seconds(reading: &Reading, word: &Word, at: usize) -> Option<f64> {
    let units = [('s', 1.0), ('m', 60.0), ('h', 3600.0), ('d', 86400.0)];
    let mut units = units.into_iter();
    let unit = units.find_map(|(sign, unit)| Some((word.text.strip_suffix(sign)?, unit)));
    let (text, unit) = unit.unwrap_or((&word.text, 1.0));
    let given = text.parse::<f64>().ok();
    let given = given.or_else(|| number(reading, &word.source, at));
    given.map(|number| number * unit)
}

/// A number that stands in the text, or that the text gives a variable before a place.
fn number(reading: &Reading, source: &str, at: usize) -> Option<f64> {
    let plain = |source: &str| {
        let source = source.trim_matches('"');
        let usual = source.split_once(":-");
        let usual = usual.map_or(source, |(_, usual)| usual.trim_end_matches('}'));
        usual.parse::<f64>().ok()
    };
    let name = source.trim_matches(['"', '$', '{', '}']);
    let name = name.split(":-").next().unwrap_or_default();
    let mut given = reading.assigned.iter().rev();
    let given = given.find_map(|set| {
        let value = set
            .values
            .first()
            .filter(|_| set.name == name && set.at < at)?;
        let ahead = || is_clock(&value.source).then(|| step(reading, &value.source, set.at));
        plain(&value.source).or_else(ahead)
    });
    given.or_else(|| plain(source))
}

/// What `$((n + <number>))` adds or takes away.
fn step(reading: &Reading, source: &str, at: usize) -> f64 {
    let last = source.rsplit(['+', '-']).next().unwrap_or_default();
    let last = last.trim_matches([' ', '=', ')', ']', '"', '`']);
    let step = number(reading, last, at).filter(|step| *step > 0.0);
    step.unwrap_or(1.0)
}

fn rounds(reading: &Reading, one: &Loop, slept: f64) -> f64 {
    match &one.rounds {
        Rounds::Open => tries(reading, one, slept).unwrap_or(f64::INFINITY),
        Rounds::Listed(_, words) => words.iter().map(|word| listed(reading, one, word)).sum(),
    }
}

/// The rounds until a variable that the loop counts, or the clock, comes to the number that it is compared with.
fn tries(reading: &Reading, one: &Loop, slept: f64) -> Option<f64> {
    let is_here = |at: usize| {
        let mut loops = reading.loops.iter();
        let inner = loops.rfind(|inner| inner.range.contains(&at));
        inner.is_some_and(|inner| inner.range == one.range)
    };
    let by = |name: &str| {
        if name == CLOCK {
            return Some(slept);
        }
        let mut sets = reading.assigned.iter();
        let set = sets.find_map(|set| {
            let mut values = set.values.iter().map(|value| &*value.source);
            let counts = |source: &&str| {
                ["$((", "$[", "expr "]
                    .iter()
                    .any(|sign| source.contains(sign))
            };
            let is_set = set.name == name && one.range.contains(&set.at);
            values.find(counts).filter(|_| is_set)
        });
        let set = set.map(|source| step(reading, source, one.range.end));
        set.or_else(|| reading.unfollowed.contains(name).then_some(1.0))
    };
    let compared = reading.compared.iter().filter(|last| is_here(last.at));
    let mut compared = compared
        .filter_map(|last| Some((last, by(&last.name)?)))
        .peekable();
    compared.peek()?;
    let known = compared.filter_map(|(last, by)| {
        let to = number(reading, &last.to, last.at)?;
        let from = number(reading, &last.name, last.at);
        let from = from.or_else(|| (last.name == CLOCK).then_some(0.0))?;
        let is_inside = match &*last.sign {
            "<=" | "-le" => to > from,
            ">=" | "-ge" => to < from,
            _ => false,
        };
        let count = ((to - from).abs() + f64::from(u8::from(is_inside))) / by;
        Some(count.ceil()).filter(|count| *count > 0.0)
    });
    Some(known.reduce(f64::max).unwrap_or(UNKNOWN_ROUNDS))
}

/// The words that one word of a list stands for.
fn listed(reading: &Reading, one: &Loop, word: &Word) -> f64 {
    if !word.text.contains(RUN_TIME) {
        return 1.0;
    }
    let name = word.source.trim_matches(['"', '$', '{', '}']);
    let name = name.trim_end_matches("[@]");
    let mut given = reading.assigned.iter().rev();
    let given = given.find(|set| set.name == name && set.at < one.range.start);
    let given = given.and_then(|set| set.values.first());
    if let Some(list) = given.filter(|list| !list.source.contains(['$', '`', '*', '{'])) {
        return list.source.split_whitespace().map(|_| 1.0).sum();
    }
    let braces = word.source.strip_prefix('{');
    let braces = braces.and_then(|rest| rest.strip_suffix('}'));
    let parts: Vec<String> = if let Some(inside) = braces {
        inside.split("..").map(str::to_owned).collect()
    } else {
        let inner = shell::read(&word.source).unwrap_or_default();
        let is_sequence = |call: &Call| call.words.first().is_some_and(|first| first.text == "seq");
        let call = inner.calls.into_iter().find(is_sequence);
        let words = call.into_iter().flat_map(|call| call.words).skip(1);
        words.map(|word| word.source).collect()
    };
    let parts = parts
        .iter()
        .map(|part| number(reading, part, one.range.start));
    let parts: Option<Vec<f64>> = parts.collect();
    let count = |from: f64, by: f64, to: f64| ((to - from) / by).abs().floor() + 1.0;
    match (parts.as_deref(), braces) {
        (Some([to]), None) => count(1.0, 1.0, *to),
        (Some([from, to]), _) => count(*from, 1.0, *to),
        (Some([from, by, to]), None) | (Some([from, to, by]), Some(_)) => count(*from, *by, *to),
        _ => UNKNOWN_ROUNDS,
    }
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
