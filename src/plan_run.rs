use crate::cli;
use crate::criteria::{self, Moment, NamedTest, Proof, Reading, RowResult, Verdict};
use crate::forms;
use crate::git::{self, TreeHasher};
use crate::plan_text;
use crate::regression::{self, BaseRowFacts, Choice, Facts, State, TestFacts};
use crate::regression_run::{self, Ask, History, plain};
use crate::rules::Engine;
use crate::test_calls::{self, Calls};
use crate::verify::is_test_file;
use crate::work::{CheckError, Summary, Tool};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub struct Config {
    pub root: PathBuf,
    pub base: String,
    /// From the root, in the plain path form.
    pub file: String,
    pub moment: Moment,
}

pub fn run(
    config: &Config,
    bun: impl FnOnce() -> Result<Tool, String>,
) -> Result<Summary, CheckError> {
    let root = config.root.canonicalize().map_err(crate::work::io)?;
    let base = git::compared(&root, &config.base)?.from;
    git::refuse_hidden(&root)?;
    let text = head_text(&root, &config.file)?;
    let head = plain(git::tree_files(&root, ".")?);
    if !head.contains(&config.file) {
        return Err(CheckError(format!(
            "Git ignores {}, so no commit can hold it. Next step: take it out of the ignore file, or use another place.",
            config.file
        )));
    }
    let mut trees = Trees {
        base: plain(git::files_at(&root, &base, ".")?),
        head,
        rules: Engine::embedded().map_err(CheckError)?.ids(),
    };
    let old = trees.base_rows(&root, &base, &config.file)?;
    trees.add_gone(old.values().flat_map(|row| &row.fixes));
    match config.moment {
        Moment::Plan => {
            let reading = criteria::judge(&text, Moment::Plan, &trees.facts()?);
            Ok(planned(&reading))
        }
        Moment::Verify => Verifying {
            root: &root,
            base: &base,
            file: &config.file,
            text: &text,
            trees: &trees,
            old: &old,
        }
        .run(bun),
    }
}

fn head_text(root: &Path, file: &str) -> Result<String, CheckError> {
    let bytes = git::name_of(file)
        .and_then(|name| git::read_project_file(root, &name))
        .ok_or_else(|| {
            CheckError(format!(
                "{file} is not a regular file of the project. Next step: give --file the path of the criteria file from the project root."
            ))
        })?;
    String::from_utf8(bytes).map_err(|_| {
        CheckError(format!(
            "{file} is not UTF-8 text. Next step: save it as UTF-8."
        ))
    })
}

struct Trees {
    base: BTreeSet<String>,
    head: BTreeSet<String>,
    rules: BTreeSet<String>,
}

impl Trees {
    /// A landed row stays whole when a later change takes a file of its fix away.
    fn add_gone<'a>(&mut self, paths: impl Iterator<Item = &'a String>) {
        for path in paths {
            let is_file_and_folder = self.base.union(&self.head).any(|held| {
                held.starts_with(&format!("{path}/")) || path.starts_with(&format!("{held}/"))
            });
            if !is_file_and_folder {
                self.base.insert(path.clone());
            }
        }
    }

    /// The regression rows of the criteria file at the base. A file that a row names need not be there.
    fn base_rows(
        &self,
        root: &Path,
        base: &str,
        file: &str,
    ) -> Result<BTreeMap<String, BaseRowFacts>, CheckError> {
        if !self.base.contains(file) {
            return Ok(BTreeMap::new());
        }
        let name = git::name_of(file).unwrap_or_default();
        let Ok(text) = String::from_utf8(git::blob_at(root, base, &name)?) else {
            return Ok(BTreeMap::new());
        };
        let mut trees = Trees {
            base: self.base.clone(),
            head: self.base.clone(),
            rules: self.rules.clone(),
        };
        trees.add_gone(fixes_named(&text).iter());
        let reading = criteria::judge(&text, Moment::Verify, &trees.facts()?);
        let rows = reading.rows().iter().filter_map(|row| match row {
            RowResult::Ready(row) => match row.proof() {
                Proof::Regression { test, fixes, .. } => Some((
                    row.id().to_owned(),
                    BaseRowFacts {
                        test: test_facts(test),
                        fixes: fixes.iter().cloned().collect(),
                    },
                )),
                _ => None,
            },
            _ => None,
        });
        Ok(rows.collect())
    }

    fn facts(&self) -> Result<criteria::Facts, CheckError> {
        let Trees { base, head, rules } = self;
        criteria::Facts::new(base.clone(), head.clone(), rules.clone()).map_err(|bad| {
            CheckError(format!(
                "{} file names of the project cannot be judged. Next step: report this as a fault of hard-eng.",
                bad.len()
            ))
        })
    }
}

fn fixes_named(text: &str) -> Vec<String> {
    let Ok(file) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let rows = file["criteria"].as_array().map_or(&[][..], Vec::as_slice);
    rows.iter()
        .filter_map(|row| row["proof"]["fixes"].as_array())
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .filter(|path| forms::is_path(path))
        .map(str::to_owned)
        .collect()
}

fn row_name(row: usize, result: &RowResult) -> String {
    match result {
        RowResult::Ready(ready) => format!("row {} ({})", row + 1, ready.id()),
        _ => format!("row {}", row + 1),
    }
}

fn criteria_faults(reading: &Reading) -> Vec<String> {
    let of_file = reading.faults().iter().map(plan_text::criteria_fault);
    let of_rows = reading.rows().iter().enumerate().flat_map(|(at, row)| {
        let faults = match row {
            RowResult::Faulty { faults, .. } => faults.as_slice(),
            _ => &[],
        };
        let name = row_name(at, row);
        faults
            .iter()
            .map(move |fault| format!("{name}: {}", plan_text::criteria_fault(fault)))
    });
    of_file.chain(of_rows).collect()
}

fn planned(reading: &Reading) -> Summary {
    let mut lines = criteria_faults(reading);
    let mut waiting = 0;
    for (at, row) in reading.rows().iter().enumerate() {
        let (RowResult::Waiting(missing) | RowResult::Faulty { missing, .. }) = row else {
            continue;
        };
        waiting += usize::from(matches!(row, RowResult::Waiting(_)));
        let name = row_name(at, row);
        lines.extend(
            missing
                .iter()
                .map(|one| format!("{name}: waiting: {}", plan_text::missing(one))),
        );
    }
    let rows = reading.rows().len();
    let passed = reading.verdict() != Verdict::Blocked;
    lines.push(if passed {
        format!(
            "hard-eng plan: the criteria file is in form ({rows} rows, {waiting} wait for files that the work adds). No test ran."
        )
    } else {
        "hard-eng plan: the criteria file has faults. Fix the lines above, then run the same command again.".into()
    });
    Summary { passed, lines }
}

struct Verifying<'a> {
    root: &'a Path,
    base: &'a str,
    file: &'a str,
    text: &'a str,
    trees: &'a Trees,
    old: &'a BTreeMap<String, BaseRowFacts>,
}

struct Judged {
    faults: Vec<String>,
    settled: Vec<String>,
    asks: Vec<(String, Ask)>,
}

impl Verifying<'_> {
    fn run(&self, bun: impl FnOnce() -> Result<Tool, String>) -> Result<Summary, CheckError> {
        let head = git::resolve(self.root, "HEAD")?;
        let tree = git::tree_of(self.root, &head)?;
        if TreeHasher::new(self.root).hash()? != tree {
            return Err(CheckError(
                "the working tree is not the tree of HEAD, and the proof is about commits. Next step: commit or remove every change, then run the same command again.".into(),
            ));
        }
        let reading = criteria::judge(self.text, Moment::Verify, &self.trees.facts()?);
        let Judged {
            mut faults,
            settled,
            asks,
        } = self.judge(&reading, &head)?;
        let mut lines = criteria_faults(&reading);
        lines.append(&mut faults);
        if !lines.is_empty() {
            if !asks.is_empty() {
                lines.push(format!("owed: the runs of {} regression tests", asks.len()));
            }
            lines.push("hard-eng plan: not verified. Fix the lines above, commit, then run the same command again.".into());
            return Ok(Summary {
                passed: false,
                lines,
            });
        }
        let proved = self.prove(&head, bun, &asks, &mut lines)?;
        lines.extend(settled);
        let passed = proved == asks.len();
        lines.push(if passed {
            format!(
                "hard-eng plan: verified {} rows of {} at the commit {head}. A row of another kind than regression names a test or a rule that is there; hard-eng verify and hard-eng check run them.",
                reading.rows().len(),
                self.file
            )
        } else {
            "hard-eng plan: not verified. Fix the lines above, commit, then run the same command again.".into()
        });
        Ok(Summary { passed, lines })
    }

    fn judge(&self, reading: &Reading, head: &str) -> Result<Judged, CheckError> {
        let mut judged = Judged {
            faults: Vec::new(),
            settled: Vec::new(),
            asks: Vec::new(),
        };
        let mut regressions = Vec::new();
        for (at, result) in reading.rows().iter().enumerate() {
            let RowResult::Ready(row) = result else {
                continue;
            };
            let name = row_name(at, result);
            let test = match row.proof() {
                Proof::Test(test) | Proof::Journey(test) | Proof::Pin(test) => test,
                Proof::Regression { test, fixes, .. } => {
                    regressions.push((name.clone(), row.id(), test, fixes));
                    test
                }
                Proof::Rule { .. } => continue,
            };
            let fault = self.test_fault(test)?;
            judged
                .faults
                .extend(fault.map(|fault| format!("{name}: {fault}")));
        }
        if regressions.is_empty() {
            return Ok(judged);
        }
        let names = regressions
            .iter()
            .map(|(_, _, test, _)| test.name.as_str())
            .collect();
        let history = History::read(self.root, self.base, head, &names)?;
        let facts: Vec<Facts> = regressions
            .iter()
            .map(|(_, id, test, fixes)| {
                let (base, commits) = history.of(&test.name);
                Facts {
                    id: (*id).to_owned(),
                    test: test_facts(test),
                    fixes: fixes.iter().cloned().collect(),
                    base_row: self.old.get(*id).cloned(),
                    base,
                    commits,
                }
            })
            .collect();
        let changed = regression_run::changed(self.root, self.base, head)?;
        let choices = facts.iter().zip(regression::lines(&facts));
        for ((name, id, test, fixes), (facts, line)) in regressions.iter().zip(choices) {
            let choice = if is_landed(facts) {
                Choice::Settled
            } else {
                line.choice
            };
            match choice {
                Choice::Replay {
                    commit,
                    name: title,
                    replay_file,
                    head_file,
                } => {
                    let mut faults = test_fixes(fixes);
                    if !fixes.iter().any(|file| changed.contains(file)) {
                        faults.push(plan_text::OWN_FAULT.into());
                    }
                    if !self.has_same_text(test, head, (&commit, &replay_file))? {
                        faults.push(plan_text::changed_test(&head_file, &commit));
                    }
                    judged
                        .faults
                        .extend(faults.iter().map(|fault| format!("{name}: {fault}")));
                    let ask = Ask {
                        commit,
                        name: title,
                        replay_file,
                        head_file,
                    };
                    judged.asks.push((name.clone(), ask));
                }
                Choice::Settled => {
                    let same_text = match self.old.get(*id) {
                        Some(old) => self.has_same_text(test, head, (self.base, &old.test.file))?,
                        None => false,
                    };
                    let line = plan_text::settled(same_text);
                    judged.settled.push(format!("{name}: {line}"));
                }
                Choice::Faulty(faults) => {
                    let landed = self.old.contains_key(*id);
                    let told = faults
                        .iter()
                        .filter(|fault| **fault != regression::Fault::TestNotInHead)
                        .map(|fault| plan_text::regression_fault(fault, landed))
                        .chain(test_fixes(fixes));
                    judged
                        .faults
                        .extend(told.map(|fault| format!("{name}: {fault}")));
                }
            }
        }
        Ok(judged)
    }

    fn test_fault(&self, test: &NamedTest) -> Result<Option<String>, CheckError> {
        if !is_test_file(&test.file) {
            return Ok(Some(plan_text::language_fault(&test.file)));
        }
        let source = head_text(self.root, &test.file)?;
        Ok(match test_calls::named(&test.file, &source, &test.name) {
            Ok(calls) => plan_text::test_fault(calls, &test.file),
            Err(test_calls::NotParsed) => Some(format!(
                "{} does not parse, so its tests are not known. Next step: fix the file.",
                test.file
            )),
        })
    }

    /// `then` is a commit and the file of the test there. A head test that is not one plain call has a fault of its own.
    fn has_same_text(
        &self,
        test: &NamedTest,
        head: &str,
        then: (&str, &str),
    ) -> Result<bool, CheckError> {
        let source = |(commit, file): (&str, &str)| -> Result<String, CheckError> {
            let name = git::name_of(file).unwrap_or_default();
            Ok(String::from_utf8(git::blob_at(self.root, commit, &name)?).unwrap_or_default())
        };
        let now = source((head, &test.file))?;
        let Ok(Calls::One(now)) = test_calls::named(&test.file, &now, &test.name) else {
            return Ok(true);
        };
        let old = source(then)?;
        Ok(test_calls::named(then.1, &old, &test.name) == Ok(Calls::One(now)))
    }

    /// The number of rows that a run proved.
    fn prove(
        &self,
        head: &str,
        bun: impl FnOnce() -> Result<Tool, String>,
        asks: &[(String, Ask)],
        lines: &mut Vec<String>,
    ) -> Result<usize, CheckError> {
        if asks.is_empty() {
            return Ok(0);
        }
        let wanted: Vec<Ask> = asks.iter().map(|(_, ask)| ask.clone()).collect();
        let answers = regression_run::run(self.root, head, &bun().map_err(CheckError)?, &wanted)?;
        let mut proved = 0;
        for ((name, ask), answer) in asks.iter().zip(answers) {
            if answer.state == State::Proved {
                proved += 1;
                lines.push(format!(
                    "{name}: proved; the test of {} fails on the old code (commit {}) and passes on the head",
                    ask.head_file, ask.commit
                ));
                continue;
            }
            lines.extend(
                plan_text::run_lines(&answer.state, &ask.commit)
                    .into_iter()
                    .chain(answer.causes)
                    .map(|line| format!("{name}: {line}")),
            );
        }
        Ok(proved)
    }
}

/// The same row and its test are at both ends, so what the commits between them did is no matter.
fn is_landed(row: &Facts) -> bool {
    let head = row.commits.last().map_or(&row.base.holders, |c| &c.holders);
    row.base_row
        .as_ref()
        .is_some_and(|old| old.test == row.test && old.fixes == row.fixes)
        && row.base.holders.contains(&row.test.file)
        && head.contains(&row.test.file)
}

fn test_fixes(fixes: &[String]) -> Vec<String> {
    let tests = fixes.iter().filter(|file| is_test_file(file));
    tests.map(|file| plan_text::test_as_fix(file)).collect()
}

fn test_facts(test: &NamedTest) -> TestFacts {
    TestFacts {
        file: test.file.clone(),
        name: test.name.clone(),
    }
}

fn parse(words: &[&str]) -> Result<Config, String> {
    let (mut root, mut base, mut file, mut moment) = (None, None, None, None);
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let value = *rest.next().ok_or_else(|| format!("{flag} has no value"))?;
        let slot = match *flag {
            "--root" => &mut root,
            "--base" => &mut base,
            "--file" => &mut file,
            "--moment" => &mut moment,
            other => return Err(format!("{other} is not a flag of plan")),
        };
        if slot.replace(value).is_some() {
            return Err(format!("{flag} is given twice"));
        }
    }
    let file = file.ok_or("--file is required")?;
    let file = file.strip_prefix("./").unwrap_or(file);
    if !forms::is_path(file) {
        return Err("--file must be the path of the criteria file from the project root, with no . or .. part and each special byte as %XX".into());
    }
    let moment = match moment.ok_or("--moment is required: plan or verify")? {
        "plan" => Moment::Plan,
        "verify" => Moment::Verify,
        other => {
            return Err(format!(
                "--moment is {other:?}, and only plan or verify is known"
            ));
        }
    };
    Ok(Config {
        root: PathBuf::from(root.unwrap_or(".")),
        base: base.ok_or("--base is required")?.to_owned(),
        file: file.to_owned(),
        moment,
    })
}

pub fn command(words: &[&str], bun: impl FnOnce() -> Result<Tool, String>) -> ExitCode {
    let config = match parse(words) {
        Ok(config) => config,
        Err(problem) => {
            eprintln!(
                "hard-eng: {problem}\nusage: hard-eng {}",
                cli::usage_of("plan")
            );
            return ExitCode::from(2);
        }
    };
    match run(&config, bun) {
        Ok(summary) if summary.passed => {
            for line in &summary.lines {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Ok(summary) => {
            for line in &summary.lines {
                eprintln!("{line}");
            }
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("hard-eng: {error}");
            eprintln!("hard-eng plan: stopped, so nothing is verified.");
            ExitCode::FAILURE
        }
    }
}
