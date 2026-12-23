use crate::cli;
use crate::criteria::{self, Moment, NamedTest, Proof, Reading, RowResult, Verdict};
use crate::forms;
use crate::git::{self, TreeHasher};
use crate::key;
use crate::plan_text;
use crate::regression::{self, BaseRowFacts, Choice, Facts, State, TestFacts};
use crate::regression_run::{self, Ask, History, plain};
use crate::rules::Engine;
use crate::test_calls;
use crate::verify::is_test_file;
use crate::work::{CheckError, INSTALL_STEPS, Summary, Tool};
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
    let base = git::resolve(&root, &config.base)?;
    git::refuse_hidden(&root)?;
    let text = head_text(&root, &config.file)?;
    let rules = Engine::embedded().map_err(CheckError)?.ids();
    let trees = Trees {
        base: plain(git::files_at(&root, &base, ".")?),
        head: plain(git::tree_files(&root, ".")?),
        rules,
    };
    match config.moment {
        Moment::Plan => {
            let reading = criteria::judge(&text, Moment::Plan, &trees.facts(true)?);
            Ok(planned(&reading))
        }
        Moment::Verify => Verifying {
            root: &root,
            base: &base,
            file: &config.file,
            text: &text,
            trees: &trees,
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
    fn facts(&self, with_head: bool) -> Result<criteria::Facts, CheckError> {
        let head = if with_head { &self.head } else { &self.base };
        criteria::Facts::new(self.base.clone(), head.clone(), self.rules.clone()).map_err(|bad| {
            CheckError(format!(
                "{} file names of the project cannot be judged. Next step: report this as a fault of hard-eng.",
                bad.len()
            ))
        })
    }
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
}

struct Judged {
    faults: Vec<String>,
    settled: Vec<String>,
    asks: Vec<(String, Ask)>,
}

impl Verifying<'_> {
    fn run(&self, bun: impl FnOnce() -> Result<Tool, String>) -> Result<Summary, CheckError> {
        let head = git::resolve(self.root, "HEAD")?;
        let hasher = TreeHasher::new(self.root);
        let tree = git::tree_of(self.root, &head)?;
        if hasher.hash()? != tree {
            return Err(CheckError(
                "the working tree is not the tree of HEAD, and the proof is about commits. Next step: commit or remove every change, then run the same command again.".into(),
            ));
        }
        let reading = criteria::judge(self.text, Moment::Verify, &self.trees.facts(true)?);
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
        if !asks.is_empty() && (hasher.hash()? != tree || git::resolve(self.root, "HEAD")? != head)
        {
            return Err(CheckError(
                "a file or HEAD changed during the run, so no result is given. Next step: finish the edit, commit, then run the same command again.".into(),
            ));
        }
        lines.extend(settled);
        let passed = proved == asks.len();
        lines.push(if passed {
            format!(
                "hard-eng plan: verified {} rows of {}. A row of another kind than regression names a test or a rule that is there; hard-eng verify and hard-eng check run them.",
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
        let old = self.base_rows()?;
        let facts: Vec<Facts> = regressions
            .iter()
            .map(|(_, id, test, fixes)| {
                let (base, commits) = history.of(&test.name);
                Facts {
                    id: (*id).to_owned(),
                    test: test_facts(test),
                    fixes: fixes.iter().cloned().collect(),
                    base_row: old.get(*id).cloned(),
                    base,
                    commits,
                }
            })
            .collect();
        for ((name, _, _, _), line) in regressions.iter().zip(regression::lines(&facts)) {
            match line.choice {
                Choice::Replay {
                    commit,
                    name: test,
                    replay_file,
                    head_file,
                } => judged.asks.push((
                    name.clone(),
                    Ask {
                        commit,
                        name: test,
                        replay_file,
                        head_file,
                    },
                )),
                Choice::Settled => judged.settled.push(format!(
                    "{name}: settled; the base holds the same test and the same row"
                )),
                Choice::Faulty(faults) => judged.faults.extend(
                    faults
                        .iter()
                        .filter(|fault| **fault != regression::Fault::TestNotInHead)
                        .map(|fault| format!("{name}: {}", plan_text::regression_fault(fault))),
                ),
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

    fn base_rows(&self) -> Result<BTreeMap<String, BaseRowFacts>, CheckError> {
        if !self.trees.base.contains(self.file) {
            return Ok(BTreeMap::new());
        }
        let name = git::name_of(self.file).unwrap_or_default();
        let Ok(text) = String::from_utf8(git::blob_at(self.root, self.base, &name)?) else {
            return Ok(BTreeMap::new());
        };
        let reading = criteria::judge(&text, Moment::Verify, &self.trees.facts(false)?);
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
        if git::is_project_file(self.root, "package.json")
            && !key::installed(self.root, &git::repository(self.root)?)
        {
            return Err(CheckError(format!(
                "no packages are installed in {}. Next step: {INSTALL_STEPS}.",
                git::shown(self.root)
            )));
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
