use super::options::{self, Argument, Form};
use super::shell::Part;
use super::shell::{Call, RUN_TIME, Reading, Word};
use super::{Refusal, fed, program, unwrap};
use crate::approval;
use crate::patch;
use std::ops::Range;

pub(crate) const FORGED: &str = "This writes an answer in the name of the person, or can do so. Only the hook that the client starts stores one, from the person's own message. Ask with `hard-eng ask`, show the text to the person, and read the answer with `hard-eng answers`. The files of the answers can be read with `cat`, `ls`, `grep`, `jq` or `find`.";

const UNREAD_PATCH: &str = "The guard cannot read this patch, and from this folder it can reach the answers of the person. Next step: apply it in the folder of the project, or write the patch into the command as a here-document, with its `---` and `+++` lines and the end word in quotes.";

/// How many variables stand behind one another.
const DEPTH: usize = 4;

/// The options of `patch` that take a value.
const PATCH: Form = Form {
    values: "dipoBzrVFDYgx",
    attached: "",
    long: &[
        "directory",
        "input",
        "strip",
        "output",
        "prefix",
        "suffix",
        "reject-file",
        "version-control",
        "fuzz",
        "ifdef",
        "basename-prefix",
        "get",
    ],
    short_forms: true,
};

/// The options of `git apply` that take a value.
const GIT_APPLY: Form = Form {
    values: "pC",
    attached: "",
    long: &[
        "directory",
        "exclude",
        "include",
        "whitespace",
        "build-fake-ancestor",
    ],
    short_forms: true,
};

/// Options of `patch` and `git apply` that take no value.
const PLAIN_FLAGS: [&str; 34] = [
    "3way",
    "allow-empty",
    "allow-overlap",
    "apply",
    "backup",
    "batch",
    "binary",
    "cached",
    "check",
    "context",
    "dry-run",
    "force",
    "forward",
    "ignore-space-change",
    "ignore-whitespace",
    "index",
    "inaccurate-eof",
    "intent-to-add",
    "normal",
    "numstat",
    "quiet",
    "recount",
    "reject",
    "remove-empty-files",
    "reverse",
    "silent",
    "stat",
    "summary",
    "unidiff-zero",
    "unified",
    "unsafe-paths",
    "verbose",
    "posix",
    "no-add",
];

/// Programs that write nothing, and shells, whose text is judged as a command of its own.
const READERS: [&str; 76] = [
    "",
    ".",
    ":",
    "[",
    "[[",
    "b2sum",
    "basename",
    "bash",
    "bat",
    "break",
    "cat",
    "cd",
    "cksum",
    "cmp",
    "column",
    "comm",
    "command",
    "continue",
    "cut",
    "dash",
    "date",
    "declare",
    "df",
    "diff",
    "dirname",
    "dirs",
    "du",
    "echo",
    "egrep",
    "exit",
    "export",
    "expr",
    "false",
    "fgrep",
    "file",
    "grep",
    "head",
    "hexdump",
    "jq",
    "less",
    "local",
    "ls",
    "md5sum",
    "more",
    "nl",
    "od",
    "paste",
    "popd",
    "printf",
    "pushd",
    "pwd",
    "read",
    "readlink",
    "readonly",
    "realpath",
    "return",
    "rg",
    "set",
    "sh",
    "sha256sum",
    "shasum",
    "shift",
    "sleep",
    "stat",
    "strings",
    "tac",
    "tail",
    "test",
    "tr",
    "tree",
    "true",
    "type",
    "unset",
    "wait",
    "wc",
    "zsh",
];
/// Programs that write only where their words say.
const WRITERS: [&str; 13] = [
    "chmod", "chown", "dd", "mkdir", "mv", "rm", "rmdir", "shred", "tee", "touch", "trash",
    "truncate", "unlink",
];
/// Programs that take away or move a whole folder.
const TAKERS: [&str; 6] = ["chmod", "chown", "mv", "rm", "shred", "trash"];
/// Programs whose last word is where they write.
const COPIERS: [&str; 4] = ["cp", "install", "ln", "rsync"];
/// Shells, whose text is judged as a command of its own.
const SHELLS: [&str; 4] = ["bash", "dash", "sh", "zsh"];
const READS_OF_GIT: [&str; 7] = ["blame", "diff", "grep", "log", "ls-files", "show", "status"];

/// What code that writes holds.
const WRITES: [&str; 40] = [
    "write",
    "Write",
    "'w'",
    "'wb'",
    "'wt'",
    "\"w\"",
    "\"wb\"",
    "\"wt\"",
    "'a'",
    "\"a\"",
    "'x'",
    "\"x\"",
    "+'",
    "+\"",
    "\">",
    "'>",
    "dump(",
    "link(",
    "unlink",
    "remove",
    "rmtree",
    "rmdir",
    "rmSync",
    "rm(",
    "rename",
    "os.replace(",
    "copy",
    "cpSync",
    "cp(",
    "move(",
    "truncate",
    "touch",
    "chmod",
    "mkdir",
    "delete",
    "system",
    "exec",
    "spawn",
    "subprocess",
    "put_contents",
];
/// Calls in code that hold such a word and write no file.
const NO_WRITES: [&str; 4] = ["stdout.write", "stderr.write", ".copy()", "deepcopy"];

/// Where a path stands beside the folder of the answers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Stands {
    Inside,
    /// The data folder of the program, or a pattern in it that can mean the answers.
    Beside,
    Above,
    Apart,
}

/// The data folder, and where `cd` leads.
pub(super) struct Store {
    data: String,
    moves: Vec<(usize, Range<usize>, String)>,
    /// The folder where the command starts.
    start: String,
    /// Variables that hold a path in the store, as in `for file in <store>/*`.
    names: Vec<String>,
}

impl Store {
    pub(super) fn of(reading: &Reading, start: &str, data: String) -> Store {
        let mut store = Store {
            data,
            moves: Vec::new(),
            start: start.to_owned(),
            names: Vec::new(),
        };
        // A second turn finds a variable that is set from another one.
        for _ in 0..2 {
            let own = reading.assigned.iter().filter(|one| {
                let mut values = one.values.iter();
                values.any(|value| {
                    matches!(store.word(value, one.at), Stands::Inside | Stands::Beside)
                })
            });
            store.names = own.map(|one| one.name.clone()).collect();
        }
        for call in &reading.calls {
            let first = call.words.first().map_or("", |first| program(&first.text));
            if !["cd", "pushd", "popd", "builtin", "command"].contains(&first) {
                continue;
            }
            let mut own = call.words.iter().map(|word| &*word.text);
            if !own.any(|word| ["cd", "pushd", "popd"].contains(&word)) {
                continue;
            }
            let to = call.words.iter().skip(1).rfind(|word| word.text != "--");
            let to = match to {
                Some(word) if ["-", "$OLDPWD", "popd"].contains(&word.source.trim_matches('"')) => {
                    store.last_folder(call.at)
                }
                Some(word) if word.is_known() || store.mentions(&word.text) => {
                    store.path(&word.text, call.at)
                }
                Some(word) if store.mentions(&word.source) || store.is_named_in(&word.source) => {
                    format!("{}/answers", store.data)
                }
                Some(word) => store.path(&store.given(reading, word, call.at, DEPTH), call.at),
                None if first == "cd" => store.path("~", call.at),
                None => store.last_folder(call.at),
            };
            let to = store.entered(to, call.at);
            let shells = reading.subshells.iter().chain(&reading.background);
            let own = shells.filter(|range| range.contains(&call.at));
            let own = own.min_by_key(|range| range.len()).cloned();
            store
                .moves
                .push((call.at, own.unwrap_or(0..usize::MAX), to));
        }
        store
    }

    /// The folder before the last move, for `cd -` and `popd`.
    fn last_folder(&self, at: usize) -> String {
        let last = self
            .moves
            .iter()
            .rfind(|(from, shell, _)| *from < at && shell.contains(&at));
        last.map_or(&*self.start, |(from, ..)| self.here(*from))
            .to_owned()
    }

    /// The folder after a move. One that only the run knows can be the same as before, so the command stays judged
    /// where it stood.
    fn entered(&self, to: String, at: usize) -> String {
        if to.contains(RUN_TIME) && !self.can_lie_below(&to) {
            self.here(at).to_owned()
        } else {
            to
        }
    }

    /// The same store, seen by a command that starts in this folder.
    fn starting(&self, start: String) -> Store {
        Store {
            data: self.data.clone(),
            moves: Vec::new(),
            start,
            names: self.names.clone(),
        }
    }

    /// The folder where this command starts, also behind `env -C`.
    pub(super) fn folder_of(&self, reading: &Reading, made: &Call) -> String {
        let of_env = unwrap(&mut made.clone(), &mut Vec::new());
        let to = of_env.iter().rev().find_map(|option| match option {
            Argument::Value(name, to) if ["-C", "--chdir"].contains(&&**name) => Some(to),
            _ => None,
        });
        match to {
            Some(to) => self.entered(
                self.path(&self.given(reading, to, made.at, DEPTH), made.at),
                made.at,
            ),
            None => self.here(made.at).to_owned(),
        }
    }

    pub(super) fn here(&self, at: usize) -> &str {
        let mut moves = self.moves.iter();
        let last = moves.rfind(|(from, shell, _)| *from < at && shell.contains(&at));
        last.map_or(&*self.start, |(.., to)| to)
    }

    /// The path that a word means, with no `.`, `..` or empty part.
    fn path(&self, text: &str, at: usize) -> String {
        let home = self.data.strip_suffix("/.local/share/hard-eng");
        let text = match (text.strip_prefix('~'), home) {
            (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
                format!("{home}{rest}")
            }
            _ => text.to_owned(),
        };
        let is_whole = text.starts_with(['/', '~', RUN_TIME]);
        let before = if is_whole { "" } else { self.here(at) };
        let mut parts: Vec<&str> = Vec::new();
        for part in before.split('/').chain(text.split('/')) {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                part => parts.push(part),
            }
        }
        let start = if text.starts_with('/') || before.starts_with('/') {
            "/"
        } else {
            ""
        };
        format!("{start}{}", parts.join("/"))
    }

    fn stands(&self, path: &str) -> Stands {
        let of_home = || {
            path.split_once(".local/share/hard-eng")
                .map(|(_, rest)| rest)
        };
        let of_variable = || {
            let rest = path.strip_prefix(RUN_TIME)?.trim_start_matches('/');
            rest.strip_prefix("hard-eng")
        };
        let own = Some(&*self.data).filter(|data| !data.is_empty());
        let own = own.and_then(|data| path.strip_prefix(data));
        let Some(rest) = own.or_else(of_home).or_else(of_variable) else {
            // A pattern such as `share/*` can mean each folder that starts like it.
            let (own, is_pattern) = match path.split_once(['*', '?', '[']) {
                Some((own, after)) => (own, !after.contains('/')),
                None => (path, false),
            };
            let is_above = path.starts_with('/')
                && self
                    .data
                    .strip_prefix(own)
                    .is_some_and(|rest| own == "/" || rest.starts_with('/') || is_pattern);
            // The home folder is not always known here.
            let is_share = own.trim_end_matches('/').ends_with("/.local/share");
            let is_above = is_above || is_share;
            return if is_above {
                Stands::Above
            } else {
                Stands::Apart
            };
        };
        let name = match rest.strip_prefix('/') {
            None if rest.is_empty() => return Stands::Beside,
            None => return Stands::Apart,
            Some(rest) => rest.split(['/', ':', ',']).next().unwrap_or_default(),
        };
        match name.split_once(['*', '?', '[']) {
            _ if name == "answers" => Stands::Inside,
            Some((start, _)) if "answers".starts_with(start) => Stands::Beside,
            _ => Stands::Apart,
        }
    }

    /// The text of a word with the values that the command gave its variables before.
    fn given(&self, reading: &Reading, word: &Word, at: usize, depth: usize) -> String {
        if word.is_known() || depth == 0 {
            return word.text.clone();
        }
        let source = word.source.trim_matches('"');
        if let Some((_, rest)) = source
            .strip_prefix("${XDG_DATA_HOME:-")
            .and_then(|own| own.split_once('}'))
        {
            return format!("{}{rest}", self.shared());
        }
        let mut text = String::new();
        for part in &word.parts {
            let name = match part {
                Part::Text(own) => {
                    text.push_str(own);
                    continue;
                }
                Part::Variable { name, .. } => name,
            };
            let mut before = reading.assigned.iter().filter(|one| one.at < at);
            let last = before.rfind(|one| one.name == *name);
            match last.and_then(|one| Some((one.at, one.values.last()?))) {
                Some((at, value)) => text.push_str(&self.given(reading, value, at, depth - 1)),
                None if name == "HOME" => text.push('~'),
                None if name == "XDG_DATA_HOME" => text.push_str(self.shared()),
                None => text.push(RUN_TIME),
            }
        }
        if !text.is_empty() {
            return text;
        }
        let mut text = source.to_owned();
        for (name, value) in [("XDG_DATA_HOME", self.shared()), ("HOME", "~")] {
            text = text.replace(&format!("${{{name}}}"), value);
            text = text.replace(&format!("${name}"), value);
        }
        if text.contains(['$', '`']) {
            word.text.clone()
        } else {
            text
        }
    }

    /// The folder in which each program has its data folder.
    fn shared(&self) -> &str {
        self.data
            .strip_suffix("/hard-eng")
            .unwrap_or("~/.local/share")
    }

    /// Whether the answers can lie in this folder or below it. A pattern counts as each name that starts
    /// like it, and big and small letters are the same, as on a Mac.
    fn can_lie_below(&self, folder: &str) -> bool {
        let store = if folder.starts_with('~') {
            // The home folder is not always known here.
            "~/.local/share/hard-eng/answers".to_owned()
        } else if folder.starts_with('/') && !self.data.is_empty() {
            format!("{}/answers", self.data).to_lowercase()
        } else {
            return self.stands(folder) != Stands::Apart;
        };
        let small = folder.to_lowercase();
        let own = small.split('/').filter(|part| !part.is_empty());
        let mut parts = own.zip(store.split('/').filter(|part| !part.is_empty()));
        parts.all(|(own, part)| match own.split_once(['*', '?', '[', '{']) {
            Some((start, _)) => part.starts_with(start),
            None => own == part,
        }) || self.stands(folder) != Stands::Apart
    }

    /// Where the path in a word stands. A word can hold it behind an option, such as `--output=`.
    fn word(&self, word: &Word, at: usize) -> Stands {
        let text = &*word.text;
        if !word.is_known() && self.is_named_in(&word.source) {
            return Stands::Inside;
        }
        if text.is_empty() || text.contains(['\n', ' ', '(', '#', '"', '\'']) && !self.is_own(text)
        {
            return Stands::Apart;
        }
        let behind = text
            .find(['/', '~'])
            .filter(|_| text.starts_with('-') || text.contains(['=', ':']));
        let value = behind.and_then(|from| text.get(from..));
        if text.starts_with('-') && value.is_none() {
            return Stands::Apart;
        }
        self.stands(&self.path(value.unwrap_or(text), at))
    }

    /// Whether a variable or a command in a word gives a path of the store, as in `$(find <store>)`.
    fn is_named_in(&self, source: &str) -> bool {
        let is_run = source.contains("$(") || source.contains('`') || !source.contains([' ', '\n']);
        is_run && self.mentions(source)
            || self.names.iter().any(|name| {
                source.contains(&format!("${{{name}")) || {
                    let named = format!("${name}");
                    let mut after = source.split(&named).skip(1);
                    after.any(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
                }
            })
    }

    /// Whether a text such as code holds the folder of the answers.
    fn mentions(&self, text: &str) -> bool {
        names_store(text)
            || !self.data.is_empty() && text.contains(&format!("{}/answers", self.data))
    }

    fn is_own(&self, text: &str) -> bool {
        !self.data.is_empty() && text.starts_with(&*self.data)
    }
}

/// Whether a text holds the folder of the answers as it is named on each machine.
fn names_store(text: &str) -> bool {
    let of_data = [
        ".local/share/hard-eng/answers",
        "XDG_DATA_HOME}/hard-eng/answers",
        "XDG_DATA_HOME/hard-eng/answers",
    ];
    of_data.iter().any(|folder| {
        let mut parts = text.split(folder).skip(1);
        parts.any(|rest| {
            !rest.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
    })
}

/// Refuses to make an answer of the person: by the hook, by a client that gets the words, by a file,
/// or by a store of the agent's own.
pub(super) fn judge(store: &Store, reading: &Reading, made: &Call) -> Option<Refusal> {
    let mut call = made.clone();
    unwrap(&mut call, &mut Vec::new());
    let first = call.words.first().map_or("", |first| program(&first.text));
    let words = call.words.get(1..).unwrap_or_default();
    let at = made.at;
    let near;
    let store = if call.words.len() < made.words.len() {
        near = store.starting(store.folder_of(reading, made));
        &near
    } else {
        store
    };
    let is_inside = store.stands(store.here(at)) == Stands::Inside;
    let is_around = is_inside || store.stands(store.here(at)) == Stands::Beside;
    let within = |word: &Word| store.word(word, at) == Stands::Inside;
    let around = |word: &Word| matches!(store.word(word, at), Stands::Inside | Stands::Beside);
    let has = |options: &[&str]| words.iter().any(|word| options.contains(&&*word.text));
    let is_reader = |name: &str| READERS.contains(&program(name));
    let is_forged = match first {
        "hard-eng" => {
            let acts = ["merge", "batch", "decide", "delivered"];
            let one = words.first().map_or("", |word| &*word.text);
            one == "hook" || acts.contains(&one) && has_own_store(reading, made)
        }
        "claude" => answers(&call, &["--resume", "-r", "--continue", "-c"]),
        "codex" => answers(&call, &["resume"]),
        _ if is_reader(first) => false,
        "sed" if !words.iter().any(|word| is_in_place(&word.text)) => words
            .iter()
            .any(|word| word.text.contains("w ") && store.mentions(&word.text)),
        _ if is_fed_with_answers(store, reading, made, first) => true,
        "sed" => sed_files(words).any(within),
        "awk" | "gawk" | "mawk" => {
            has(&["inplace"]) && words.iter().any(within)
                || words
                    .iter()
                    .any(|word| word.text.contains('>') && store.mentions(&word.text))
        }
        "sort" => {
            let own = words
                .iter()
                .zip(words.iter().skip(1).map(Some).chain([None]));
            let mut own = own.filter_map(|(word, next)| match &*word.text {
                "-o" | "--output" => next,
                text if text.starts_with("-o") || text.starts_with("--output") => Some(word),
                _ => None,
            });
            own.any(within)
        }
        "find" => {
            let acts = ["-delete", "-fprint", "-fprint0", "-fprintf", "-fls"];
            let starts = ["-exec", "-execdir", "-ok", "-okdir"];
            let mut pairs = words.iter().zip(words.iter().skip(1));
            let writes = has(&acts)
                || pairs.any(|(one, next)| {
                    starts.contains(&&*one.text) && {
                        let name = program(&next.text);
                        SHELLS.contains(&name) || !is_reader(name)
                    }
                });
            writes && (is_inside || words.iter().any(around))
        }
        "tar" | "bsdtar" => tar(words, is_inside, &around),
        "rsync" if has(&["--remove-source-files"]) => words.iter().any(around),
        "ln" => words
            .iter()
            .any(|word| store.word(word, at) != Stands::Apart),
        "yq" => {
            let is_changed = words
                .iter()
                .any(|word| word.text.starts_with("--inplace") || is_in_place(&word.text));
            is_changed
                && (words.iter().any(around) || is_fed_with_answers(store, reading, made, first))
        }
        "xxd" => {
            let is_operand =
                |word: &&Word| !word.text.starts_with('-') && word.text.parse::<u64>().is_err();
            let writes = has(&["-r", "-revert"]) || words.iter().filter(is_operand).count() > 1;
            writes && words.last().is_some_and(within)
        }
        "fd" | "fdfind" => {
            let starts = ["-x", "-X", "--exec", "--exec-batch"];
            let mut pairs = words.iter().zip(words.iter().skip(1));
            let writes = words
                .iter()
                .any(|word| word.text.starts_with("--exec") && word.text.contains('='))
                || pairs.any(|(one, next)| {
                    let name = program(&next.text);
                    starts.contains(&&*one.text) && (SHELLS.contains(&name) || !is_reader(name))
                });
            writes && (is_inside || words.iter().any(around))
        }
        "uniq" => words.len() > 1 && words.last().is_some_and(within),
        "gh" | "glab" => {
            let targets = ["-D", "--dir", "-O", "--output"];
            let mut pairs = words.iter().zip(words.iter().skip(1));
            pairs.any(|(one, next)| targets.contains(&&*one.text) && within(next))
        }
        _ if COPIERS.contains(&first) => {
            let is_target = |word: &Word| {
                word.text.starts_with("--target")
                    || word.text.len() > 2 && word.text.starts_with("-t")
            };
            let mut pairs = words.iter().zip(words.iter().skip(1));
            words
                .iter()
                .rfind(|word| !word.text.starts_with('-'))
                .is_some_and(around)
                || words.iter().any(|word| is_target(word) && around(word))
                || pairs.any(|(one, next)| {
                    ["-t", "--target-directory"].contains(&&*one.text) && around(next)
                })
        }
        _ if WRITERS.contains(&first) => {
            let last = if first == "mv" {
                words.len().saturating_sub(1)
            } else {
                words.len()
            };
            words
                .iter()
                .enumerate()
                .any(|(place, word)| match store.word(word, at) {
                    Stands::Inside => true,
                    Stands::Beside => TAKERS.contains(&first),
                    Stands::Above => TAKERS[2..].contains(&first) && place < last,
                    Stands::Apart => false,
                })
        }
        "sqlite3" if has(&["-readonly"]) => false,
        "git" => {
            let mut before = "";
            let act = words.iter().find(|word| {
                let is_value = ["-C", "-c"].contains(&before);
                before = &word.text;
                !is_value && !word.text.starts_with('-')
            });
            let is_read = act.is_some_and(|act| READS_OF_GIT.contains(&&*act.text));
            if act.is_some_and(|act| act.text == "apply") {
                if words
                    .first()
                    .is_some_and(|word| ["--help", "-h"].contains(&&*word.text))
                {
                    return None;
                }
                let mut near = store.starting(store.here(at).to_owned());
                let before: Vec<&Word> = words
                    .iter()
                    .take_while(|word| word.text != "apply")
                    .collect();
                for (one, to) in before.iter().zip(before.iter().skip(1)) {
                    if one.text == "-C" {
                        let to = near.path(&store.given(reading, to, at, DEPTH), at);
                        near = near.starting(near.entered(to, at));
                    }
                }
                let own = words.iter().skip(before.len() + 1);
                let own: Vec<Word> = own.cloned().collect();
                match patched(&near, reading, made, first, &own) {
                    Patched::Free => return None,
                    Patched::Unread if !is_around => return unread_patch(),
                    Patched::Unread | Patched::Named => {
                        return Some(Refusal::Named(FORGED.to_owned()));
                    }
                    Patched::Apart => {}
                }
            }
            let is_output = |word: &Word| word.text.starts_with("--output") && within(word);
            let mut pairs = words.iter().zip(words.iter().skip(1));
            words.iter().any(is_output)
                || pairs.any(|(one, next)| one.text == "--output" && within(next))
                || !is_read && (is_around || words.iter().any(around))
        }
        "python" | "python3" | "node" | "bun" | "deno" | "ruby" | "perl" | "php" => {
            code(store, made, words, is_inside, &within)
        }
        "apply_patch" | "applypatch" | "patch" | "gpatch" => {
            match patched(store, reading, made, first, words) {
                Patched::Free => false,
                Patched::Unread if !is_around => return unread_patch(),
                Patched::Unread | Patched::Named => true,
                Patched::Apart => {
                    is_inside || ["patch", "gpatch"].contains(&first) && words.iter().any(around)
                }
            }
        }
        "unzip" | "curl" | "wget" => is_inside || words.iter().any(around),
        _ => is_inside || words.iter().any(within),
    };
    is_forged.then(|| Refusal::Named(FORGED.to_owned()))
}

fn unread_patch() -> Option<Refusal> {
    Some(Refusal::Named(UNREAD_PATCH.to_owned()))
}

/// What a patch can do to the answers.
enum Patched {
    /// The command changes no file.
    Free,
    /// It reaches none of them.
    Apart,
    /// It names a file of the answers.
    Named,
    /// It cannot be read here, and can name each file below the folder where it is applied.
    Unread,
}

/// Whether a patch can change a file of the answers.
fn patched(store: &Store, reading: &Reading, made: &Call, first: &str, words: &[Word]) -> Patched {
    // Each other option can be the value of the one before it, or be taken back by a later one.
    if let [word] = words
        && ["--version", "--help", "-h"].contains(&&*word.text)
    {
        return Patched::Free;
    }
    let at = made.at;
    let form = match first {
        "patch" | "gpatch" => PATCH,
        "git" => GIT_APPLY,
        _ => Form::default(),
    };
    let (options, _) = options::scan(words, form, false);
    let is_named = |name: &str, short: &str, long: &str| {
        name == short || name.len() > 3 && long.starts_with(name)
    };
    // Another make of the program can read a name that is not whole as one that takes the next word.
    let is_whole = options.iter().all(|option| match option {
        Argument::Flag(name) => match name.strip_prefix("--") {
            Some(name) => PLAIN_FLAGS.contains(&name),
            None => true,
        },
        Argument::Value(name, _) => match name.strip_prefix("--") {
            Some(name) => form.long.contains(&name),
            None => true,
        },
        Argument::Operand(word) => word.is_known(),
        Argument::Unreadable => false,
    });
    let here = store.starting(store.here(at).to_owned());
    let mut near = here.starting(here.start.clone());
    let mut is_sure = is_whole;
    let (mut is_file, mut operands) = (false, 0);
    for option in &options {
        match option {
            Argument::Value(name, to) if is_named(name, "-d", "--directory") => {
                let to = near.path(&near.given(reading, to, at, DEPTH), at);
                is_sure &= !to.contains(RUN_TIME);
                near = near.starting(to);
            }
            Argument::Value(name, from) if is_named(name, "-i", "--input") => {
                is_file |= from.text != "-";
            }
            Argument::Operand(from) => operands += usize::from(from.text != "-"),
            Argument::Flag(_) | Argument::Value(..) | Argument::Unreadable => {}
        }
    }
    // Each folder where the patch can be applied. One that is not sure takes no other away.
    let mut places = vec![near];
    if !is_sure {
        let words = words
            .iter()
            .map(|word| here.given(reading, word, at, DEPTH));
        let named = words.map(|text| here.starting(here.path(&text, at)));
        places.extend(named);
        places.push(here);
    }
    let is_apply = first == "apply_patch" || first == "applypatch";
    // `patch old new.diff` and `git apply new.diff` read a file.
    is_file |= first == "git" && operands > 0 || !is_apply && operands > 1;
    let is_below = places.iter().any(|place| place.can_lie_below(&place.start));
    let is_store = |stands: Stands| matches!(stands, Stands::Inside | Stands::Beside);
    let is_told = words.iter().any(|word| is_store(store.word(word, at)))
        || places
            .iter()
            .any(|place| is_store(place.stands(&place.start)));
    let own = words.iter().filter(|_| is_apply);
    let mut texts = own.chain(&made.input).chain(made.piped.iter().flatten());
    let is_poured = made.piped.iter().next().is_none()
        && reading.pipes.iter().any(|(_, part)| part.contains(&at));
    let is_open = is_file
        || is_poured
        || !made.files.is_empty()
        || texts.clone().any(|word| !word.is_known())
        // Git writes a name in quotes when it holds other letters, as numbers.
        || texts.clone().any(|word| has_quoted_name(&word.text))
        || !texts.clone().any(|word| {
            patch::files(&word.text).next().is_some() || headers(&word.text).next().is_some()
        });
    let is_answer = |file: &str| {
        let mut places = places.iter();
        places.any(|place| place.stands(&place.path(file, at)) == Stands::Inside)
    };
    let is_forged = texts.any(|word| {
        patch::files(&word.text).any(is_answer)
            || is_below && headers(&word.text).any(|file| file.to_lowercase().contains("answers/"))
    });
    let mut own = places.iter();
    let is_in_store = own.any(|place| place.stands(&place.start) == Stands::Inside);
    if is_forged || is_in_store || is_open && is_told {
        Patched::Named
    } else if is_open && is_below {
        Patched::Unread
    } else {
        Patched::Apart
    }
}

/// The files that the head lines of a plain patch name.
fn headers(patch: &str) -> impl Iterator<Item = &str> {
    let heads = [
        "--- ",
        "+++ ",
        "rename to ",
        "copy to ",
        "Index: ",
        "diff --git ",
    ];
    let named = move |line| heads.iter().find_map(|head| str::strip_prefix(line, *head));
    head_lines(patch).filter_map(named)
}

/// Whether a head line of the patch holds a name in quotes. A line that the patch takes out can look like one.
fn has_quoted_name(patch: &str) -> bool {
    head_lines(patch).any(|line| {
        let is_head = ["diff --git ", "+++ ", "--- "];
        line.contains('"') && is_head.iter().any(|head| line.starts_with(head))
    })
}

/// The lines of a patch outside of its changes. A change says itself how many lines it has.
fn head_lines(patch: &str) -> impl Iterator<Item = &str> {
    let (mut old, mut new) = (0_usize, 0_usize);
    patch.lines().filter(move |line| {
        let (is_old, is_new) = match line.chars().next() {
            None | Some(' ') => (true, true),
            Some('-') => (true, false),
            Some('+') => (false, true),
            Some('\\') => (false, false),
            Some(_) => {
                (old, new) = announced(line).unwrap_or_default();
                return true;
            }
        };
        let is_body = is_old && old > 0 || is_new && new > 0;
        if is_body {
            old = old.saturating_sub(usize::from(is_old));
            new = new.saturating_sub(usize::from(is_new));
        } else {
            (old, new) = (0, 0);
        }
        !is_body
    })
}

/// How many old and new lines `@@ -1,2 +1,3 @@` announces.
fn announced(line: &str) -> Option<(usize, usize)> {
    let (old, rest) = line.strip_prefix("@@ -")?.split_once(" +")?;
    let (new, _) = rest.split_once(" @@")?;
    let count = |text: &str| match text.split_once(',') {
        Some((_, count)) => count.parse().ok(),
        None => Some(1),
    };
    Some((count(old)?, count(new)?))
}

/// Whether the command gives `hard-eng` a data folder of its own.
fn has_own_store(reading: &Reading, made: &Call) -> bool {
    let words = made.words.iter().chain(&made.assignments);
    let mut words = words.chain(&reading.kept);
    words.any(|word| word.text.starts_with("XDG_DATA_HOME=") || word.text.starts_with("HOME="))
}

/// Whether `xargs`, or a loop with `read`, gets the names of files of the answers, as after `find`.
fn is_fed_with_answers(store: &Store, reading: &Reading, made: &Call, first: &str) -> bool {
    let mut own = made.words.iter().take(8);
    let is_open = own.any(|word| program(&word.text) == "xargs")
        || [&WRITERS[..], &COPIERS[..], &["sed", "yq"]]
            .iter()
            .any(|names| names.contains(&first))
            && made.words.iter().any(|word| !word.is_known());
    if !is_open {
        return false;
    }
    let mut parts = reading
        .pipes
        .iter()
        .filter(|(_, part)| part.contains(&made.at));
    parts.any(|(before, _)| {
        let mut calls = reading
            .calls
            .iter()
            .filter(|call| before.contains(&call.at));
        calls.any(|call| {
            let is_named =
                |word: &Word| matches!(store.word(word, call.at), Stands::Inside | Stands::Beside);
            ["fd", "find", "ls", "echo", "printf", "grep", "rg"]
                .contains(&call.words.first().map_or("", |first| program(&first.text)))
                && call.words.iter().any(is_named)
        })
    })
}

fn tar(words: &[Word], is_inside: bool, around: &dyn Fn(&Word) -> bool) -> bool {
    let has = |options: &[&str]| words.iter().any(|word| options.contains(&&*word.text));
    let is_group = |word: &&Word| !word.text.starts_with("--");
    let has_letter = |letter: char| {
        let first = words.first().filter(is_group);
        let options = words.iter().filter(is_group);
        let mut groups = options
            .filter(|word| word.text.starts_with('-'))
            .chain(first);
        groups.any(|word| word.text.contains(letter))
    };
    let mut pairs = words.iter().zip(words.iter().skip(1));
    let is_moved = pairs.any(|(one, _)| ["-C", "--directory"].contains(&&*one.text))
        || words
            .iter()
            .any(|word| word.text.starts_with("--directory="));
    if has(&["-x", "--extract", "--get"]) || has_letter('x') {
        return is_inside && !is_moved || words.iter().any(around);
    }
    let archive = words
        .iter()
        .zip(words.iter().skip(1))
        .find(|(one, _)| *one.text == *"--file" || is_group(one) && one.text.ends_with('f'));
    has(&["--remove-files"]) && words.iter().any(around)
        || (has(&["--create"]) || has_letter('c'))
            && archive.is_some_and(|(_, archive)| around(archive))
}

/// Whether code, or a script that nobody can see here, writes an answer.
fn code(
    store: &Store,
    made: &Call,
    words: &[Word],
    is_inside: bool,
    within: &dyn Fn(&Word) -> bool,
) -> bool {
    let writes = |text: &str| {
        let own = NO_WRITES
            .iter()
            .fold(text.to_owned(), |text, one| text.replace(one, ""));
        WRITES.iter().any(|one| own.contains(one))
    };
    let is_named = words.iter().any(within);
    if words.iter().any(|word| is_in_place(&word.text)) {
        return is_inside || is_named;
    }
    let seen = fed::text(made).map(|(_, text)| text);
    let mut others = words
        .iter()
        .filter(|word| store.mentions(&word.text) && !within(word));
    if others.any(|word| writes(&word.text)) {
        return true;
    }
    match seen {
        Some(text) => (is_inside || is_named || store.mentions(&text)) && writes(&text),
        None => (is_inside || is_named) && !words.iter().any(|word| word.text == "json.tool"),
    }
}

/// Whether a client gets an answer as its message. The value of a long option, such as `--max-turns 1`, is no message.
fn answers(call: &Call, resumes: &[&str]) -> bool {
    let mut words = call.words.iter().map(|word| &*word.text);
    let goes_on = words.any(|word| resumes.contains(&word));
    let pairs = call.words.iter().zip(call.words.iter().skip(1));
    let is_value = |option: &str| {
        option.starts_with("--") && !["--", "--print", "--continue", "--last"].contains(&option)
    };
    let messages = pairs.filter(|(before, _)| !is_value(&before.text));
    messages
        .map(|(_, word)| word)
        .chain(&call.input)
        .any(|word| approval::reads_as_answer(&word.text, goes_on))
}

/// Whether an option of `sed` changes the file, also in a group such as `-Ei`.
fn is_in_place(option: &str) -> bool {
    let group = option.strip_prefix('-').and_then(|own| own.split_once('i'));
    option.starts_with("--in-place")
        || group.is_some_and(|(before, _)| before.chars().all(|c| "nErsuzpwl0".contains(c)))
}

/// The words of `sed` without its script, which can hold any text.
fn sed_files(words: &[Word]) -> impl Iterator<Item = &Word> {
    let is_script = |word: &Word| ["-e", "-f", "--expression", "--file"].contains(&&*word.text);
    let is_named = words
        .iter()
        .any(|word| is_script(word) || word.text.starts_with("--expression="));
    let mut before = None;
    let files = words.iter().filter(move |word| {
        let is_value = before.replace(*word).is_some_and(is_script);
        !is_value && !word.text.is_empty() && !word.text.starts_with('-')
    });
    files.skip(usize::from(!is_named))
}
