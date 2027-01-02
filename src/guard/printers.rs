use super::live::is_values_file;
use super::options::{Argument, Form, scan};
use super::shell::{RUN_TIME, Word};

/// A program that writes the text of the files it names to the output, and the form of its options.
struct Printer {
    name: &'static str,
    /// The letters whose value is the next word or the rest of the group.
    values: &'static str,
    /// The letters whose value is only the rest of the group.
    attached: &'static str,
    /// Its first operand is a pattern or a script, unless an option gives it.
    pattern_first: bool,
    /// The long options that always take a value.
    long: &'static [&'static str],
    /// The long options that take no value and change what it writes.
    flags: &'static [&'static str],
    /// The options that give its pattern or script, so that the first operand is a file.
    script: &'static [&'static str],
}

const fn printer_of(
    name: &'static str,
    values: &'static str,
    long: &'static [&'static str],
) -> Printer {
    Printer {
        name,
        values,
        attached: "",
        pattern_first: false,
        long,
        flags: &[],
        script: &[],
    }
}

const PRINTERS: [Printer; 17] = [
    printer_of("cat", "", &[]),
    printer_of("tac", "s", &["separator"]),
    printer_of(
        "nl",
        "bdfhilnsvw",
        &[
            "body-numbering",
            "section-delimiter",
            "footer-numbering",
            "header-numbering",
            "line-increment",
            "join-blank-lines",
            "number-format",
            "number-separator",
            "starting-line-number",
            "number-width",
        ],
    ),
    printer_of("head", "nc", &["lines", "bytes"]),
    printer_of(
        "tail",
        "ncs",
        &[
            "lines",
            "bytes",
            "sleep-interval",
            "pid",
            "max-unchanged-stats",
        ],
    ),
    Printer {
        pattern_first: true,
        flags: &[
            "count",
            "files-with-matches",
            "files-without-match",
            "quiet",
            "silent",
            "binary",
        ],
        script: &["-e", "-f", "--regexp", "--file"],
        ..printer_of(
            "grep",
            "ABCefmdD",
            &[
                "regexp",
                "file",
                "include",
                "exclude",
                "exclude-dir",
                "exclude-from",
                "max-count",
                "context",
                "after-context",
                "before-context",
                "label",
                "binary-files",
                "devices",
                "directories",
            ],
        )
    },
    Printer {
        attached: "i",
        pattern_first: true,
        flags: &["in-place", "debug"],
        script: &["-e", "-f", "--expression", "--file"],
        ..printer_of("sed", "efl", &["expression", "file", "line-length"])
    },
    Printer {
        // gawk's -d, -D, -o, -p and -L take a value only when it is attached.
        attached: "dDopL",
        pattern_first: true,
        script: &["-e", "-f", "-E", "--file", "--source", "--exec"],
        ..printer_of(
            "awk",
            "FfveiE",
            &[
                "field-separator",
                "assign",
                "file",
                "source",
                "include",
                "exec",
            ],
        )
    },
    Printer {
        flags: &["brief"],
        ..printer_of(
            "diff",
            "UCxXSLFID",
            &[
                "from-file",
                "to-file",
                "label",
                "ignore-matching-lines",
                "starting-file",
                "exclude",
                "exclude-from",
                "horizon-lines",
                "ifdef",
            ],
        )
    },
    Printer {
        flags: &["check"],
        ..printer_of(
            "sort",
            "ktoST",
            &[
                "output",
                "key",
                "field-separator",
                "temporary-directory",
                "buffer-size",
                "parallel",
                "batch-size",
                "files0-from",
                "compress-program",
                "random-source",
            ],
        )
    },
    printer_of("uniq", "fsw", &["skip-fields", "skip-chars", "check-chars"]),
    printer_of(
        "cut",
        "bcdf",
        &[
            "delimiter",
            "fields",
            "bytes",
            "characters",
            "output-delimiter",
        ],
    ),
    printer_of("xxd", "cglsnoR", &[]),
    Printer {
        attached: "w",
        ..printer_of(
            "od",
            "AjNtS",
            &["address-radix", "skip-bytes", "read-bytes", "format"],
        )
    },
    printer_of("base64", "w", &["wrap"]),
    printer_of(
        "strings",
        "ntTe",
        &["bytes", "radix", "target", "encoding", "output-separator"],
    ),
    Printer {
        pattern_first: true,
        script: &["-f", "--from-file"],
        ..printer_of("jq", "L", &["indent", "library-path"])
    },
];
/// jq's options that take a name and a value; the value of the last two is a file that it reads.
const JQ_PAIRS: [&str; 4] = ["--arg", "--argjson", "--slurpfile", "--rawfile"];

/// The printer of a program; egrep, fgrep, gawk and mawk take the options of grep and awk.
fn printer(name: &str) -> Option<&'static Printer> {
    let name = family(name);
    PRINTERS.iter().find(|printer| printer.name == name)
}

/// A program that writes the text of the files it names.
pub(super) fn is_printer(name: &str) -> bool {
    printer(name).is_some()
}

/// The form of a printer's options.
fn form(printer: &'static Printer) -> Form {
    Form {
        values: printer.values,
        attached: printer.attached,
        long: printer.long,
        ..Form::default()
    }
}

/// The name under which grep, awk and their kin share their options.
fn family(name: &str) -> &str {
    match name {
        "egrep" | "fgrep" => "grep",
        "gawk" | "mawk" => "awk",
        _ => name,
    }
}

/// An output path as the shell opens it: `//dev/stdout` and `/dev/./stdout` are `/dev/stdout`.
pub(super) fn spelled(target: &str) -> String {
    // A path from the folder or from home that goes up into dev or proc, as ../../dev/stdout
    // or ~/../../dev/tty, is taken as reaching the top first: a folder with its own dev in it
    // is not expected.
    let mut kept: Vec<&str> = Vec::new();
    let mut is_up = false;
    for part in target
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
    {
        if part == ".." {
            is_up = true;
            kept.pop();
        } else {
            kept.push(part);
        }
    }
    let is_system = kept
        .first()
        .is_some_and(|first| ["dev", "proc"].contains(first));
    let target = if !target.starts_with('/') && is_up && is_system {
        format!("/{}", kept.join("/"))
    } else {
        target.to_owned()
    };
    let plain = super::plain(std::path::Path::new(&target));
    match plain.to_str() {
        Some(plain) if target.starts_with('/') => plain.to_owned(),
        _ => target,
    }
}

/// xxd reads each word as one whole option, by its letter or its long name with one dash:
/// `-ps` is `-p` and `-cols` is `-c`.
fn xxd_word(word: &Word) -> Word {
    let long = [
        ("-ps", "-p"),
        ("-postscript", "-p"),
        ("-plain", "-p"),
        ("-bits", "-b"),
        ("-cols", "-c"),
        ("-groupsize", "-g"),
        ("-len", "-l"),
        ("-seek", "-s"),
        ("-name", "-n"),
        ("-include", "-i"),
        ("-revert", "-r"),
        ("-autoskip", "-a"),
        ("-capitalize", "-C"),
        ("-EBCDIC", "-E"),
        ("-version", "-v"),
    ];
    // xxd takes `--x` as `-x`.
    let text = word
        .text
        .strip_prefix('-')
        .filter(|rest| rest.starts_with('-'))
        .unwrap_or(&word.text);
    let own = long
        .iter()
        .find(|(name, _)| *name == text)
        .map(|(_, letter)| (*letter).to_owned());
    // Any other word with a dash and more than one letter is one option too, never a group.
    // After a letter that takes a value, the rest of the word is that value (-Ralways), unless
    // it goes on as the long name (-cols, -offset), whose value is the next word.
    let tails = [
        ('c', "ols"),
        ('g', "roup"),
        ('o', "ffset"),
        ('s', "kip"),
        ('s', "eek"),
        ('l', "en"),
        ('n', "ame"),
    ];
    let own = own.or_else(|| {
        let letters = text.strip_prefix('-')?;
        let first = letters.chars().next()?;
        let rest = letters.get(first.len_utf8()..).unwrap_or_default();
        if "cglsnoR".contains(first) {
            let is_long = tails
                .iter()
                .any(|(letter, tail)| *letter == first && rest.starts_with(tail));
            return Some(if is_long {
                format!("-{first}")
            } else {
                text.to_owned()
            });
        }
        let is_group = letters.len() > 1 && letters.chars().all(|c| c.is_ascii_alphabetic());
        is_group.then(|| format!("-{first}"))
    });
    own.map_or_else(
        || word.clone(),
        |own| Word {
            text: own,
            ..word.clone()
        },
    )
}

/// A long option as GNU programs take it, by any start that names only one.
fn whole(name: &str, word: &Word) -> Word {
    let Some(given) = word
        .text
        .strip_prefix("--")
        .filter(|given| !given.is_empty())
    else {
        return word.clone();
    };
    let (own, value) = given
        .split_once('=')
        .map_or((given, None), |(own, value)| (own, Some(value)));
    let Some(printer) = printer(name) else {
        return word.clone();
    };
    let known: Vec<&str> = printer.long.iter().chain(printer.flags).copied().collect();
    let mut starting = known.iter().filter(|one| one.starts_with(own));
    match (known.contains(&own), starting.next(), starting.next()) {
        (false, Some(full), None) => {
            let text = value.map_or(format!("--{full}"), |value| format!("--{full}={value}"));
            Word {
                text,
                ..word.clone()
            }
        }
        _ => word.clone(),
    }
}

/// An old count of head or tail, as `-5`, `-5c` or `-3l`.
fn is_count(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('-') else {
        return false;
    };
    let letters = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    letters.len() < rest.len() && letters.chars().all(|c| c.is_ascii_alphabetic())
}

/// The files of production values that a printer names itself and writes out, unless its form
/// writes no value.
pub(super) fn read_files(name: &str, words: &[Word], inputs: &[Word]) -> Read {
    let Some(printer) = printer(name) else {
        return Read::default();
    };
    let pattern_first = printer.pattern_first;
    // jq's pairs are taken out first, and the files they read kept.
    let mut read = Vec::new();
    let mut own = Vec::new();
    let mut all = words.iter();
    let mut is_args = false;
    let mut is_end = false;
    while let Some(word) = all.next() {
        is_end |= word.text == "--";
        // After these the operands are values, not files; options are still read. jq's -f is a
        // flag: its first operand is the file of the program.
        if name == "jq" && ["--args", "--jsonargs"].contains(&&*word.text) {
            is_args = true;
            continue;
        }
        // The program is still the first operand, also after --args; an option's value, as the
        // 2 of `--indent 2`, is none.
        if is_args && !word.text.starts_with('-') {
            let scanned = scan(&own, form(printer), false).0;
            if scanned
                .iter()
                .any(|one| matches!(one, Argument::Operand(_)))
            {
                continue;
            }
        }
        if name == "jq" && JQ_PAIRS.contains(&&*word.text) {
            let (_, value) = (all.next(), all.next());
            read.extend(value.filter(|_| word.text.ends_with("file")).cloned());
        } else if name == "xxd" {
            own.push(xxd_word(word));
        } else if ["head", "tail"].contains(&name) && own.is_empty() && is_count(&word.text) {
            // The old form `-5c` is a count and a unit, with no value after it.
            own.push(Word::plain(
                word.text
                    .trim_end_matches(|c: char| c.is_ascii_alphabetic()),
            ));
        } else if is_end || name == "jq" {
            own.push(word.clone());
        } else {
            own.push(whole(name, word));
        }
    }
    let (arguments, _) = scan(&own, form(printer), false);
    let gives_script = |option: &str| printer.script.contains(&option);
    let has_pattern = arguments.iter().any(|one| {
        matches!(one, Argument::Value(option, _) | Argument::Flag(option) if gives_script(option))
    });
    // An error quotes the file of sort's --files0-from and of jq's and awk's program, whatever
    // the form, on the error output.
    let first_operand = arguments.iter().find_map(|one| match one {
        Argument::Operand(word) => Some(word),
        _ => None,
    });
    let quoted = arguments
        .iter()
        .filter_map(|one| match one {
            Argument::Value(option, word) if option == "--files0-from" => Some(word),
            // awk quotes the line of its program file that it cannot read.
            Argument::Value(option, word)
                if family(name) == "awk"
                    && ["-f", "--file", "-E", "--exec", "-i", "--include"].contains(&&**option) =>
            {
                Some(word)
            }
            _ => None,
        })
        .chain(first_operand.filter(|_| name == "jq" && has_pattern))
        .filter(|word| is_values(&word.text))
        .map(|word| word.text.clone())
        .collect();
    if is_quiet(family(name), &arguments) {
        return Read {
            quoted,
            ..Read::default()
        };
    }
    // diff compares the files that --from-file and --to-file give too.
    let given = ["--from-file", "--to-file"];
    let compared = arguments.iter().filter_map(|one| match one {
        Argument::Value(option, word) if given.contains(&&**option) => Some(word),
        _ => None,
    });
    let operands: Vec<&Word> = arguments
        .iter()
        .filter_map(|one| match one {
            Argument::Operand(word) => Some(word),
            _ => None,
        })
        .collect();
    // jq's -f is a flag, and the file of the program it names is its first operand, which only
    // an error quotes.
    let skip = usize::from(pattern_first && (!has_pattern || name == "jq"));
    let mut operands = operands.get(skip..).unwrap_or_default().to_vec();
    // uniq and xxd write into their second operand.
    if ["uniq", "xxd"].contains(&name) && operands.len() > 1 {
        let output = operands.split_off(1);
        if output
            .iter()
            .any(|word| word.text != "-" && output_of(&word.text).is_none())
        {
            return Read {
                quoted,
                ..Read::default()
            };
        }
    }
    // A file given through `<` is read only when the printer reads its input: it names no file,
    // or names `-`. jq reads it with -n too, through `input`.
    let compared: Vec<&Word> = compared.collect();
    // awk takes an operand such as `OFS=,` as a setting, not a file.
    let is_setting = |word: &&&Word| {
        family(name) == "awk"
            && word.text.split_once('=').is_some_and(|(key, _)| {
                key.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                    && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            })
    };
    let all_named = || {
        operands
            .iter()
            .filter(move |word| !is_setting(word))
            .chain(&compared)
    };
    // `-`, /dev/stdin and the like name the input.
    let is_stdin = |word: &Word| word.text == "-" || output_of(&word.text) == Some(0);
    let reads_input = all_named().next().is_none() || all_named().any(|word| is_stdin(word));
    let inputs = inputs.iter().filter(|_| reads_input);
    let named = operands
        .into_iter()
        .chain(compared)
        .chain(&read)
        .chain(inputs);
    let files = named.filter(|word| is_values(&word.text));
    let files: Vec<String> = files.map(|word| word.text.clone()).collect();
    // sort -c writes nothing but the first line out of order, on the error output.
    let is_check = name == "sort"
        && arguments.iter().any(|one| {
            matches!(one, Argument::Flag(option) | Argument::Value(option, _) if ["-c", "--check"].contains(&&**option))
        });
    if is_check {
        let mut quoted = quoted;
        quoted.extend(files);
        return Read {
            quoted,
            ..Read::default()
        };
    }
    Read {
        printed: files,
        quoted,
    }
}

/// The files of production values a printer writes out, and those an error of it quotes.
#[derive(Default)]
pub(super) struct Read {
    pub(super) printed: Vec<String>,
    pub(super) quoted: Vec<String>,
}

/// A file of production values by its own name, such as `.env.production`, named whole with no
/// glob or part known only when it runs.
pub(super) fn is_values(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    !path.contains(['*', '?', '[', RUN_TIME]) && is_values_file(name)
}

/// The forms that write only counts, names, a file or whether files differ, and no value.
fn is_quiet(name: &str, arguments: &[Argument]) -> bool {
    // The last of an option counts.
    let option = |names: &[&str]| {
        arguments.iter().rev().find_map(|one| match one {
            Argument::Flag(option) if names.contains(&&**option) => Some(None),
            Argument::Value(option, value) if names.contains(&&**option) => {
                Some(Some(&*value.text))
            }
            _ => None,
        })
    };
    let has = |names: &[&str]| option(names).is_some();
    let is_kept = || {
        let mut given = arguments.iter().filter_map(|one| match one {
            Argument::Value(option, value) if ["-o", "--output"].contains(&&**option) => {
                Some(&*value.text)
            }
            _ => None,
        });
        given
            .next_back()
            .is_some_and(|target| output_of(target).is_none())
    };
    match name {
        "grep" => has(&[
            "-c",
            "-l",
            "-L",
            "-q",
            "--count",
            "--files-with-matches",
            "--files-without-match",
            "--quiet",
            "--silent",
        ]),
        // An edit in place prints nothing, unless its script writes to the log itself.
        "sed" => has(&["-i", "--in-place"]) && !has(&["--debug"]) && !is_told(arguments),
        "sort" => {
            has(&["-C"])
                || option(&["--check"]).flatten().is_some_and(|how| {
                    // sort takes any start of a word: `--check=q`, `--check=s`.
                    !how.is_empty() && ["quiet", "silent"].iter().any(|one| one.starts_with(how))
                })
                || is_kept()
        }
        "diff" => has(&["-q", "--brief"]),
        _ => false,
    }
}

/// Stands for the terminal among the numbers of outputs.
pub(super) const TERMINAL: u32 = u32::MAX - 1;

/// The output that a path names by its number: TERMINAL for `/dev/tty` and `u32::MAX` for a
/// closed one (`/dev/fd/-`); none for a file, also one known only when it runs.
pub(super) fn output_of(target: &str) -> Option<u32> {
    let target = &*spelled(target);
    match target {
        "/dev/stdin" => Some(0),
        "/dev/stdout" => Some(1),
        "/dev/stderr" => Some(2),
        "/dev/tty" => Some(TERMINAL),
        _ => {
            let number = ["/dev/fd/", "/proc/self/fd/", "/proc/thread-self/fd/"]
                .iter()
                .find_map(|folder| target.strip_prefix(folder))?;
            match number {
                "-" => Some(u32::MAX),
                _ => number.parse().ok(),
            }
        }
    }
}

/// An awk script with the text of each string left out.
fn unquoted(text: &str) -> String {
    let mut code = String::with_capacity(text.len());
    let (mut is_string, mut is_escaped) = (false, false);
    for c in text.chars() {
        if is_string {
            is_string = is_escaped || c != '"';
            is_escaped = !is_escaped && c == '\\';
        } else {
            is_string = c == '"';
        }
        if !is_string || c == '"' {
            code.push(c);
        }
    }
    code
}

/// The outputs a script names as whole paths, also spelled with `//` or `/./`; in a sed script
/// only those its `w` writes, not a pattern such as
/// `s|LOG=/dev/stdout|LOG=/var/log/app|`.
fn named_outputs(text: &str, is_sed: bool) -> Vec<u32> {
    let mut text = text.to_owned();
    while text.contains("//") || text.contains("/./") {
        text = text.replace("//", "/").replace("/./", "/");
    }
    let is_path = |c: char| c.is_alphanumeric() || "/_.-".contains(c);
    let starts = text
        .match_indices("/dev/")
        .chain(text.match_indices("/proc/"));
    // The whole path around it counts, as /tmp/../dev/stderr is /dev/stderr and /tmp/dev/tty
    // another file; so does the path from a sed `w` right before it, as in `w/dev/stdout` or
    // `/URL/w/dev/stderr`.
    starts
        .filter_map(|(at, _)| {
            let before = text.get(..at).unwrap_or_default();
            let run = before
                .rsplit(|c: char| !is_path(c))
                .next()
                .unwrap_or_default();
            let rest = text.get(at..).unwrap_or_default();
            let end = rest.find(|c: char| !is_path(c)).unwrap_or(rest.len());
            let path = rest.get(..end).unwrap_or_default();
            let whole = format!("{run}{path}");
            let token = before.get(..before.len() - run.len()).unwrap_or_default();
            // The path may start right after a sed `w` in the run, as in `w/tmp/../dev/stderr`
            // or `/URL/w/dev/stderr`.
            let after_w = run.match_indices(['w', 'W']).find_map(|(at, _)| {
                let rest = run.get(at + 1..).unwrap_or_default();
                (rest.is_empty() || rest.starts_with('/'))
                    .then(|| output_of(&format!("{rest}{path}")))
                    .flatten()
            });
            let is_after_w = token.trim_end().ends_with(['w', 'W']);
            if is_sed && !is_after_w {
                return after_w;
            }
            output_of(&whole).or(after_w).or_else(|| {
                (!is_sed && !run.contains('/'))
                    .then(|| output_of(path))
                    .flatten()
            })
        })
        .collect()
}

/// The outputs a call writes to by itself, whatever its own output does: those a sed or awk
/// script names (its own output aside), sort's -o, or the second operand of uniq or xxd.
pub(super) fn tells_log(name: &str, words: &[Word]) -> Vec<u32> {
    let family = family(name);
    let Some(printer) = printer(family) else {
        return Vec::new();
    };
    let words: Vec<Word> = words
        .iter()
        .map(|word| match family {
            "xxd" => xxd_word(word),
            _ => whole(family, word),
        })
        .collect();
    let arguments = scan(&words, form(printer), false).0;
    match family {
        "sed" | "awk" => {
            // sed -i writes its own output into the file, so `w /dev/stdout` is told.
            let is_in_place = is_in_place(name, &words);
            // Only the script names outputs: the files it reads, as /dev/stdin, do not.
            let files = ["-f", "--file", "-E", "--exec", "-i", "--include"];
            let is_script = |option: &str| {
                printer.script.contains(&option) && !files.contains(&option)
                    || family == "awk" && ["-v", "--assign"].contains(&option)
            };
            let has_script = arguments.iter().any(|one| match one {
                Argument::Value(option, _) | Argument::Flag(option) => {
                    printer.script.contains(&&**option)
                }
                _ => false,
            });
            let first = arguments.iter().find_map(|one| match one {
                Argument::Operand(word) if !has_script => Some(&*word.text),
                _ => None,
            });
            let values = arguments.iter().filter_map(|one| match one {
                Argument::Value(option, word) if is_script(option) => Some(&*word.text),
                _ => None,
            });
            let words = values.chain(first);
            // An awk script that pipes to a command (`print | "cat 1>&2"`) or starts one may
            // write anywhere.
            let starts = |text: &str| {
                // A `|` after print or printf in the same statement, as `print | "cat 1>&2"`,
                // not one in a pattern such as /(A|B)/.
                // A `|` in a string, as `print $1 "|" $2`, pipes nothing.
                let code = unquoted(text);
                let is_pipe = code.match_indices("print").any(|(at, _)| {
                    let rest = code.get(at..).unwrap_or_default();
                    let statement = rest.split([';', '}', '\n']).next().unwrap_or_default();
                    statement.replace("||", "").contains('|')
                });
                let is_system = text.match_indices("system").any(|(at, word)| {
                    let after = text.get(at + word.len()..).unwrap_or_default();
                    after.trim_start().starts_with('(')
                });
                family == "awk" && (is_pipe || is_system)
            };
            // A script from a file is not read: it may write anywhere.
            let is_from_file = arguments.iter().any(|one| match one {
                Argument::Value(option, _) => {
                    files.contains(&&**option)
                        && (family == "awk" || ["-f", "--file"].contains(&&**option))
                }
                _ => false,
            });
            words
                .flat_map(|text| {
                    let mut found = named_outputs(text, family == "sed");
                    found.extend(starts(text).then_some(TERMINAL));
                    found
                })
                .chain(is_from_file.then_some(TERMINAL))
                .filter(|number| *number != 1 || is_in_place)
                // awk reads /dev/stdin with getline.
                .filter(|number| *number != 0 || family != "awk")
                .collect()
        }
        "sort" => arguments
            .iter()
            .rev()
            .find_map(|one| match one {
                Argument::Value(option, word) if ["-o", "--output"].contains(&&**option) => {
                    Some(output_of(&word.text))
                }
                _ => None,
            })
            .flatten()
            .into_iter()
            .collect(),
        "uniq" | "xxd" => arguments
            .iter()
            .filter_map(|one| match one {
                Argument::Operand(word) => Some(word),
                _ => None,
            })
            .nth(1)
            .and_then(|word| output_of(&word.text))
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

/// Whether sed edits its files in place, so its own output goes into them.
pub(super) fn is_in_place(name: &str, words: &[Word]) -> bool {
    let Some(printer) = printer(family(name)).filter(|_| family(name) == "sed") else {
        return false;
    };
    let words: Vec<Word> = words.iter().map(|word| whole("sed", word)).collect();
    let arguments = scan(&words, form(printer), false).0;
    // --debug prints each line as well.
    let has = |names: &[&str]| {
        arguments.iter().any(|one| {
            matches!(one, Argument::Flag(option) | Argument::Value(option, _) if names.contains(&&**option))
        })
    };
    !has(&["--debug"]) && has(&["-i", "--in-place"])
}

/// Words of a script that name an output, as sed's `w /dev/stdout`, or a script from a file.
fn is_told(arguments: &[Argument]) -> bool {
    arguments.iter().any(|one| match one {
        // A script from a file is not read.
        Argument::Value(option, _) if ["-f", "--file"].contains(&&**option) => true,
        Argument::Value(_, word) | Argument::Operand(word) => {
            !named_outputs(&word.text, true).is_empty()
        }
        _ => false,
    })
}
