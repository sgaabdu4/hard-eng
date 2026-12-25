use super::shell::{self, Call, Reading};
use super::{SHELLS, program, shell_text, unwrap};

pub(crate) struct Started {
    pub(crate) words: Vec<String>,
    /// The files that get its output, by a redirect or by `tee`.
    pub(crate) outputs: Vec<String>,
}

/// Each program that a shell text starts, in the order of the text, without the programs that only start it.
pub(crate) fn started(text: &str) -> Vec<Started> {
    let mut found = Vec::new();
    read(text, &[], 0, &mut found);
    found
}

fn read(text: &str, outer: &[String], depth: usize, found: &mut Vec<Started>) {
    let Ok(reading) = shell::read(text) else {
        return;
    };
    for call in &reading.calls {
        let mut outputs = outputs(&reading, call);
        outputs.extend_from_slice(outer);
        let mut call = call.clone();
        let mut inner = Vec::new();
        let names_env = call.words.iter().any(|word| program(&word.text) == "env");
        unwrap(&mut call, &mut inner);
        let Some((first, rest)) = call.words.split_first() else {
            // An `env` with no program to start writes the environment out.
            if names_env && inner.is_empty() {
                let words = vec!["env".to_owned()];
                found.push(Started { words, outputs });
            }
            continue;
        };
        if SHELLS.contains(&program(&first.text)) {
            inner.extend(shell_text(rest, &call.input));
        }
        if depth < 4 {
            for text in inner {
                read(&text, &outputs, depth + 1, found);
            }
        }
        let words = call.words.iter().map(|word| word.text.clone()).collect();
        found.push(Started { words, outputs });
    }
    for listing in &reading.listings {
        let words = listing.iter().map(|word| word.text.clone()).collect();
        let outputs = outer.to_vec();
        found.push(Started { words, outputs });
    }
}

fn outputs(reading: &Reading, call: &Call) -> Vec<String> {
    let later: Vec<_> = reading
        .pipes
        .iter()
        .filter(|(before, _)| before.contains(&call.at))
        .map(|(_, part)| part)
        .collect();
    let reaches = |at: usize| at == call.at || later.iter().any(|part| part.contains(&at));
    // A redirect stands after the command that it belongs to.
    let owner = |at: usize| {
        let before = reading.calls.iter().filter(|other| other.at <= at);
        before.map(|other| other.at).max()
    };
    let mut files: Vec<String> = reading
        .writes
        .iter()
        .filter(|write| owner(write.at).is_some_and(reaches))
        .filter_map(|write| write.words.get(1))
        .map(|word| word.text.clone())
        .collect();
    let piped = reading.calls.iter().filter(|other| {
        let first = other.words.first();
        first.is_some_and(|word| program(&word.text) == "tee") && reaches(other.at)
    });
    for tee in piped {
        let named = tee.words.iter().skip(1).map(|word| &word.text);
        files.extend(named.filter(|word| !word.starts_with('-')).cloned());
    }
    files.retain(|file| !file.starts_with("/dev/") && !file.bytes().all(|b| b.is_ascii_digit()));
    files
}
