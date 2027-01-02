use super::printers::{
    TERMINAL, is_in_place, is_printer, is_values, output_of, read_files, tells_log,
};
use super::shell::{Call, Reading};
use super::{program, starts_elsewhere, unwrap};
use std::collections::HashMap;

/// The files of production values whose text this call writes straight to the log: a known
/// printer names them, and its output goes into no pipe, word or file.
pub(super) fn printed(reading: &Reading, call: &Call) -> Vec<String> {
    // Most calls name no printer at all.
    if !call
        .words
        .iter()
        .any(|word| is_printer(program(&word.text)))
    {
        return Vec::new();
    }
    // `env -C folder` starts the printer in a folder the guard does not follow.
    if starts_elsewhere(call) {
        return Vec::new();
    }
    let mut own = call.clone();
    unwrap(&mut own, &mut Vec::new());
    let Some((first, rest)) = own.words.split_first() else {
        return Vec::new();
    };
    let name = program(&first.text);
    let read = read_files(name, rest, &call.files);
    if read.printed.is_empty() && read.quoted.is_empty() || is_hidden(reading, call) {
        return Vec::new();
    }
    let shown = outputs(reading, call);
    let is_on = |number: u32| shown.get(&number).copied().unwrap_or(false);
    let told = tells_log(name, rest);
    let is_out = told.iter().any(|number| reaches(&shown, *number));
    // sort's -o and the second operand of uniq or xxd take the place of its own output; sed -i
    // writes it into the file.
    let is_own_out =
        told.is_empty() || !["sort", "uniq", "xxd"].contains(&name) && !is_in_place(name, rest);
    let mut files = Vec::new();
    if is_own_out && is_on(1) || is_out {
        files.extend(read.printed);
    }
    // An error that quotes a file goes to the error output.
    if is_on(2) {
        files.extend(read.quoted);
    }
    files
}

/// The files of production values that a printer in text the guard cannot read may print, as
/// in `true <<EOF; cat .env.production`: it is judged as printing them.
pub(super) fn unread(reading: &Reading) -> Vec<String> {
    let words = &reading.unread;
    if !words.iter().any(|word| is_printer(program(word))) {
        return Vec::new();
    }
    words
        .iter()
        .filter(|word| is_values(word))
        .cloned()
        .collect()
}

/// Whether an output number reaches the log: the terminal does, a closed one does not, and a
/// number no redirect here opened may come from a script or an eval before, so it does.
fn reaches(shown: &HashMap<u32, bool>, number: u32) -> bool {
    match number {
        TERMINAL => true,
        u32::MAX => false,
        number => shown.get(&number).copied().unwrap_or(true),
    }
}

/// A place in one of these ranges.
fn is_at(ranges: &[std::ops::Range<usize>], at: usize) -> bool {
    ranges.iter().any(|one| one.contains(&at))
}

/// A call that the shell runs itself, not in a `$( )` or `<( )` of its own.
fn is_own_shell(reading: &Reading, at: usize) -> bool {
    // A command whose name is a substitution, as `$(printf exec)`, starts where it starts.
    let is_in =
        |ranges: &[std::ops::Range<usize>]| ranges.iter().any(|one| one.start < at && at < one.end);
    !is_in(&reading.substituted) && !is_in(&reading.fed)
}

/// The call stands in a pipe or a substitution, which are not judged.
fn is_hidden(reading: &Reading, call: &Call) -> bool {
    let is_piped = is_at(&reading.piped, call.at);
    is_piped || !is_own_shell(reading, call.at)
}

/// Whether each output of the call reaches the log, after its own redirects, each from left to
/// right as the shell does them. A redirect around it, of a group, a loop or a function, does
/// not count: a command, trap or script in it may move an output first.
fn outputs(reading: &Reading, call: &Call) -> HashMap<u32, bool> {
    let all = reading.writes.iter().chain(&reading.joined);
    let mut applied: Vec<&Call> = all
        .filter(|write| {
            write
                .of
                .as_ref()
                .is_some_and(|of| of.contains(&call.at) && of.start >= call.at)
        })
        .collect();
    applied.sort_by_key(|write| {
        let of = write.of.clone().unwrap_or_default();
        (std::cmp::Reverse(of.end - of.start), write.at)
    });
    // Whether each output reaches the log.
    let mut shown: HashMap<u32, bool> = HashMap::from([(1, true), (2, true)]);
    for write in applied {
        let target = write.words.get(1).map_or("", |word| &*word.text);
        let is_shown = output_of(target).is_some_and(|from| reaches(&shown, from));
        shown.insert(write.descriptor, is_shown);
    }
    shown
}
