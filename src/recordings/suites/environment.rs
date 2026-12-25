//! The commands that write out the environment of a job, where its stored values are.

use super::{Walk, base};

impl Walk<'_> {
    pub(super) fn shows(&mut self, words: &[String]) {
        let Some((first, rest)) = words.split_first() else {
            return;
        };
        let command = base(first);
        let is_flag = |word: &String| word.starts_with('-');
        let is_all = match command {
            "printenv" => {
                let names = rest.iter().filter(|word| !is_flag(word));
                self.printed.extend(names.cloned());
                rest.iter().all(is_flag)
            }
            // `started` gives these only in a form that lists the variables.
            "env" | "export" | "declare" | "typeset" => true,
            "set" => rest.is_empty(),
            _ => false,
        };
        let of_process = words
            .iter()
            .find(|word| word.starts_with("/proc/") && word.ends_with("/environ"));
        let found = is_all.then_some(command);
        if let Some(found) = found.or(of_process.map(String::as_str)) {
            self.dump.get_or_insert_with(|| found.to_owned());
        }
    }
}
