use crate::cli;
use crate::criteria::{self, Moment, NamedTest, Proof, Reading, Row, RowResult, Verdict};
use crate::forms;
use crate::git::{self, TreeHasher};
use crate::graph;
use crate::languages;
use crate::named_commits::{self, Named};
use crate::origin;
use crate::outside;
use crate::own_rules;
use crate::plan_text;
use crate::prepared::Copied;
use crate::project::Project;
use crate::regression::{self, BaseRowFacts, Choice, Facts, State, TestFacts};
use crate::regression_run::{self, Answer, Ask, History, Unfixed, plain};
use crate::service;
use crate::test_calls::is_test_file;
use crate::test_calls::{self, Calls};
use crate::work::{CheckError, MANIFEST, Summary, Tool, has_modules_folder};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub struct Config {
    pub root: PathBuf,
    /// The folder of the person, with the files that Git ignores. `root` can be a new checkout.
    pub disk: PathBuf,
    pub base: String,
    /// From the root, in the plain path form.
    pub file: String,
    pub moment: Moment,
    /// The runs of service rows are kept on the machine of the person, so a run of the host leaves these rows out.
    pub leaves_service: bool,
}

pub fn run(
    config: &Config,
    bun: impl FnOnce() -> Result<Tool, String>,
) -> Result<Summary, CheckError> {
    Ok(run_and_name_copies(config, bun)?.0)
}

/// Also gives the ignored files that the runs of the proved rows had as a copy.
pub(crate) fn run_and_name_copies(
    config: &Config,
    bun: impl FnOnce() -> Result<Tool, String>,
) -> Result<(Summary, Copied), CheckError> {
    let root = config.root.canonicalize().map_err(crate::work::io)?;
    let disk = config.disk.canonicalize().map_err(crate::work::io)?;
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
    let named_rules = rules_named(&text);
    let rules = if named_rules.is_empty() {
        BTreeSet::new()
    } else {
        // Before the work a rule can wait for the first file that it reads.
        own_rules::read_of(
            named_rules,
            (config.moment == Moment::Verify).then_some(&head),
        )?
    };
    let mut trees = Trees {
        base: plain(git::files_at(&root, &base, ".")?),
        head,
        rules,
    };
    let mut landings = vec![trees.landing(&root, &base, &config.file)?];
    for commit in landed_elsewhere(&root, &base, &git::resolve(&root, "HEAD")?)? {
        landings.push(trees.landing(&root, &commit, &config.file)?);
    }
    let asked = git::resolve(&root, &config.base)?;
    let named = named_commits::read(
        &root,
        &asked,
        &git::resolve(&root, "HEAD")?,
        &config.file,
        &text,
    );
    for landing in &landings {
        trees.add_gone(landing.rows.values().flat_map(|row| &row.fixes));
        // A landed pin was judged with the base of its own request, which held the file of its test.
        let pins = landing.rows.values().filter(|row| row.fixes.is_empty());
        trees.base.extend(pins.map(|row| row.test.file.clone()));
    }
    let verifying = Verifying {
        root: &root,
        disk: &disk,
        base: &base,
        file: &config.file,
        text: &text,
        trees: &trees,
        landings: &landings,
        named: &named,
        leaves_service: config.leaves_service,
        unnamed: unnamed_branch(&root, &base),
    };
    match config.moment {
        Moment::Plan => Ok((verifying.plan()?, Copied::default())),
        Moment::Verify => verifying.run(bun),
    }
}

/// A plan with more rows is told to give away what can stand alone. A large request took 17 hours and
/// 23 review rounds, a small one of the same project 1.4 hours (#1916).
const MOST_ROWS: usize = 8;

/// The compile of the rules takes most of the time of a run, and only a row of the kind rule asks for them.
fn rules_named(text: &str) -> BTreeSet<String> {
    let rows = rows_of(text);
    let rules = rows.iter().filter_map(|row| row["proof"]["rule"].as_str());
    rules.map(str::to_owned).collect()
}

/// The newest commits of the default branch and of the base branch of the project that `head` holds and the
/// base lacks. What they hold has passed its own request, so a release or a join does not prove it again.
/// The project file of the base names the branch, so a change cannot name one for itself.
pub(crate) fn landed_elsewhere(
    root: &Path,
    base: &str,
    head: &str,
) -> Result<Vec<String>, CheckError> {
    let project = git::file_at(root, base, "hard-eng.json")?
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| crate::project::named_base(&text));
    let mut found = Vec::new();
    for branch in git::origin_default(root)?
        .into_iter()
        .chain(origin::default_branch())
        .chain(project)
    {
        let Ok(tip) = git::resolve(root, &format!("refs/remotes/origin/{branch}")) else {
            continue;
        };
        let Ok(shared) = git::merge_base(root, &tip, head) else {
            continue;
        };
        let is_in_base = git::merge_base(root, &shared, base).is_ok_and(|one| one == shared);
        if !is_in_base && !found.contains(&shared) {
            found.push(shared);
        }
    }
    Ok(found)
}

fn head_text(root: &Path, file: &str) -> Result<String, CheckError> {
    text_of(root, file).map_err(|fault| {
        CheckError(match fault {
            NoText::NoFile => format!(
                "{file} is not a regular file of the project. Next step: give --file the path of the criteria file from the project root."
            ),
            NoText::NotUtf8 => plan_text::not_utf8(file),
        })
    })
}

enum NoText {
    NoFile,
    NotUtf8,
}

fn text_of(root: &Path, file: &str) -> Result<String, NoText> {
    let bytes = git::name_of(file)
        .and_then(|name| git::read_project_file(root, &name))
        .ok_or(NoText::NoFile)?;
    String::from_utf8(bytes).map_err(|_| NoText::NotUtf8)
}

/// The rows of one criteria file that have landed: at the base, or at a commit of a branch that takes requests.
struct Landing {
    commit: String,
    rows: BTreeMap<String, BaseRowFacts>,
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

    /// The regression and pin rows of the criteria file at `commit`, a pin with no fix. A file that a row names
    /// need not be there.
    fn landing(&self, root: &Path, commit: &str, file: &str) -> Result<Landing, CheckError> {
        let landing = |rows| Landing {
            commit: commit.to_owned(),
            rows,
        };
        let name = git::name_of(file).unwrap_or_default();
        let bytes = git::file_at(root, commit, &name)?;
        let Some(text) = bytes.and_then(|bytes| String::from_utf8(bytes).ok()) else {
            return Ok(landing(BTreeMap::new()));
        };
        let held = plain(git::files_at(root, commit, ".")?);
        let mut trees = Trees {
            base: held.clone(),
            head: held,
            rules: self.rules.clone(),
        };
        trees.add_gone(fixes_named(&text).iter());
        let reading = criteria::judge(&text, Moment::Verify, &trees.facts());
        let rows = reading.rows().iter().filter_map(|row| match row {
            RowResult::Ready(row) => {
                let (test, fixes) = match row.proof() {
                    Proof::Regression { test, fixes, .. } => (test, fixes.as_slice()),
                    Proof::Pin(test) => (test, &[][..]),
                    _ => return None,
                };
                let facts = BaseRowFacts {
                    test: test_facts(test),
                    fixes: fixes.iter().cloned().collect(),
                };
                Some((row.id().to_owned(), facts))
            }
            _ => None,
        });
        Ok(landing(rows.collect()))
    }

    fn facts(&self) -> criteria::Facts {
        let Trees { base, head, rules } = self;
        criteria::Facts::new(base.clone(), head.clone(), rules.clone())
    }
}

pub(crate) fn rows_of(text: &str) -> Vec<serde_json::Value> {
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(mut file) => match file["criteria"].take() {
            serde_json::Value::Array(rows) => rows,
            _ => Vec::new(),
        },
        Err(_) => Vec::new(),
    }
}

fn fixes_named(text: &str) -> Vec<String> {
    rows_of(text)
        .iter()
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

struct Verifying<'a> {
    root: &'a Path,
    disk: &'a Path,
    base: &'a str,
    file: &'a str,
    text: &'a str,
    trees: &'a Trees,
    /// The base is the first.
    landings: &'a [Landing],
    named: &'a Named,
    leaves_service: bool,
    /// The branch for requests that the project names now, and at the base not yet.
    unnamed: Option<String>,
}

/// Only the project file of the base says which branch takes requests, so a change cannot name one for itself.
fn unnamed_branch(root: &Path, base: &str) -> Option<String> {
    let of_base = Project::base_branch_at(root, base);
    let of_head = Project::base_branch_at(root, "HEAD");
    of_head.filter(|_| of_base.is_none())
}

struct Judged {
    faults: Vec<String>,
    settled: Vec<String>,
    asks: Vec<Asked>,
}

/// What a landed row and its test at the head have in common with the landing.
pub(crate) enum Kept {
    Same,
    OtherText,
    OtherTitle,
}

impl Verifying<'_> {
    fn own_commits(&self) -> impl Iterator<Item = String> {
        let own = self.named.own.iter();
        own.map(|name| plan_text::own_commit(name))
    }

    /// A release asks again for what landed on a branch that its base does not name.
    fn for_release(&self, fault: String) -> String {
        match &self.unnamed {
            Some(branch) => plan_text::for_release(&fault, branch),
            None => fault,
        }
    }

    fn faults(&self, reading: &Reading) -> Vec<String> {
        let lost = self
            .named
            .lost
            .iter()
            .map(|name| plan_text::lost_commit(name));
        let of_form = criteria_faults(reading).into_iter().map(|fault| {
            if fault.contains(plan_text::NOT_PINNED) {
                self.for_release(fault)
            } else {
                fault
            }
        });
        of_form.chain(lost).collect()
    }

    fn plan(&self) -> Result<Summary, CheckError> {
        let reading = criteria::judge(self.text, Moment::Plan, &self.trees.facts());
        let mut lines = self.faults(&reading);
        let mut is_blocked = reading.verdict() == Verdict::Blocked || !self.named.lost.is_empty();
        let rows = rows_of(self.text);
        let mut waiting = 0;
        for (at, row) in reading.rows().iter().enumerate() {
            let name = row_name(at, row);
            let mut waits = Vec::new();
            let mut faults = Vec::new();
            match row {
                RowResult::Ready(ready) => {
                    waits.extend(service::waiting(&self.trees.head, ready.proof()));
                    if let Some(test) = test_of(ready.proof()) {
                        if let Some(fault) = language_fault(
                            matches!(ready.proof(), Proof::Regression { .. }),
                            &test.file,
                        ) {
                            faults.push(fault);
                        } else {
                            waits.extend(self.test_fault(test));
                            faults.extend(self.pin_fault(ready)?);
                            faults.extend(self.hopeless(ready, test)?);
                        }
                    }
                }
                RowResult::Waiting(missing) | RowResult::Faulty { missing, .. } => {
                    waits.extend(missing.iter().map(plan_text::missing));
                    let proof = &rows.get(at).unwrap_or(&serde_json::Value::Null)["proof"];
                    let is_regression = proof["kind"] == "regression";
                    let tests = missing.iter().filter(|one| one.field.name == "proof.file");
                    faults.extend(tests.filter_map(|one| language_fault(is_regression, &one.path)));
                    if is_regression {
                        let fixes = proof["fixes"].as_array().into_iter().flatten();
                        let fixes: Vec<String> = fixes
                            .filter_map(|one| one.as_str().map(str::to_owned))
                            .collect();
                        faults.extend(test_fixes(&fixes));
                    }
                }
            }
            waiting += usize::from(!waits.is_empty() && faults.is_empty());
            is_blocked |= !faults.is_empty();
            lines.extend(faults.iter().map(|fault| format!("{name}: {fault}")));
            lines.extend(waits.iter().map(|wait| format!("{name}: waiting: {wait}")));
        }
        lines.extend(self.own_commits());
        if !is_blocked && self.trees.head.contains(MANIFEST) {
            lines.push(plan_text::limits());
        }
        let rows = reading.rows().len();
        if rows > MOST_ROWS {
            lines.push(plan_text::large(rows));
        }
        let services = service::rows(&reading, self.text);
        lines.extend(outside::lines(self.root, self.base, self.file, &services));
        lines.push(if is_blocked {
            "hard-eng plan: the criteria file has faults. Fix the lines above, then run the same command again.".into()
        } else {
            format!(
                "hard-eng plan: the criteria file is in form ({rows} rows, {waiting} wait for files or tests that the work adds). No test ran."
            )
        });
        Ok(Summary {
            passed: !is_blocked,
            lines,
        })
    }

    fn run(
        &self,
        bun: impl FnOnce() -> Result<Tool, String>,
    ) -> Result<(Summary, Copied), CheckError> {
        let head = git::resolve(self.root, "HEAD")?;
        let tree = git::tree_of(self.root, &head)?;
        if TreeHasher::new(self.root).hash()? != tree {
            return Err(CheckError(
                "the working tree is not the tree of HEAD, and the proof is about commits. Next step: commit or remove every change, then run the same command again.".into(),
            ));
        }
        let reading = criteria::judge(self.text, Moment::Verify, &self.trees.facts());
        let Judged {
            mut faults,
            settled,
            mut asks,
        } = self.judge(&reading, &head)?;
        let mut lines = self.faults(&reading);
        lines.append(&mut faults);
        let is_faulty = !lines.is_empty();
        let mut copied = Copied::default();
        // The rows with no fault of their own run too, so that all is told at one time.
        asks.retain(|one| !lines.iter().any(|line| line.contains(one.name.as_str())));
        let proved = match self.prove(&head, bun, &asks, (&mut lines, &mut copied)) {
            Err(CheckError(why)) if is_faulty => {
                let names: Vec<&str> = asks.iter().map(|one| one.name.as_str()).collect();
                let runs = if names.len() == 1 { "run" } else { "runs" };
                lines.push(format!("owed: the {runs} of {}: {why}", names.join(", ")));
                0
            }
            proved => proved?,
        };
        if is_faulty {
            lines.push("hard-eng plan: not verified. Fix the lines above, commit, then run the same command again.".into());
            let told = Summary {
                passed: false,
                lines,
            };
            return Ok((told, copied));
        }
        lines.extend(settled);
        let passed = proved == asks.len();
        let not_run = self.not_run(&reading);
        let but = if not_run.is_empty() {
            ""
        } else {
            ", but not the rows that are told as not run or not seen"
        };
        lines.extend(not_run);
        lines.extend(self.own_commits());
        lines.push(if passed {
            format!(
                "hard-eng plan: verified {} rows of {} at the commit {head}. A row of another kind than regression and service names a test or a rule that is there; hard-eng verify and hard-eng check run them{but}.",
                reading.rows().len(),
                self.file
            )
        } else {
            "hard-eng plan: not verified. Fix the lines above, commit, then run the same command again.".into()
        });
        Ok((Summary { passed, lines }, copied))
    }

    /// The rows whose test Playwright runs, which no command here starts, and the ones whose test a run can leave out.
    /// A run reported the test of each regression row.
    fn not_run(&self, reading: &Reading) -> Vec<String> {
        let rows: Vec<(usize, &RowResult, &NamedTest)> = reading
            .rows()
            .iter()
            .enumerate()
            .filter_map(|(at, result)| match result {
                RowResult::Ready(row) if !matches!(row.proof(), Proof::Regression { .. }) => {
                    Some((at, result, test_of(row.proof())?))
                }
                _ => None,
            })
            .collect();
        let files = &self.trees.head;
        let read = |file: &str| text_of(self.root, file).ok();
        let played = if !rows.is_empty() && graph::names_playwright(files, read) {
            graph::played(files, rows.iter().map(|(_, _, test)| &test.file), read)
        } else {
            BTreeSet::new()
        };
        rows.iter()
            .filter_map(|(at, row, test)| {
                let line = if test_calls::is_unread(&test.file) {
                    plan_text::not_read(&test.file)
                } else if test_calls::needs_a_device(&test.file) {
                    plan_text::needs_a_device(&test.file)
                } else if self.is_of_deno(test) && !languages::is_of_deno(self.root, &test.file) {
                    plan_text::no_deno_settings(&test.file)
                } else if played.contains(&test.file) {
                    plan_text::not_run(&test.file)
                } else if text_of(self.root, &test.file).is_ok_and(|source| {
                    test_calls::can_be_left_out(&test.file, &source, &test.name)
                }) {
                    plan_text::can_be_left_out(&test.file)
                } else {
                    return None;
                };
                Some(format!("{}: {line}", row_name(*at, row)))
            })
            .collect()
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
            let Some(test) = test_of(row.proof()) else {
                continue;
            };
            let is_regression = matches!(row.proof(), Proof::Regression { .. });
            if let Some(fault) = language_fault(is_regression, &test.file) {
                judged.faults.push(format!("{name}: {fault}"));
                continue;
            }
            if is_regression && self.is_of_deno(test) {
                let fault = plan_text::deno_regression(&test.file);
                judged.faults.push(format!("{name}: {fault}"));
                continue;
            }
            if let Proof::Regression { fixes, .. } = row.proof() {
                match self.kept(row.id(), test, fixes)? {
                    Some(kept) => {
                        let line = plan_text::settled(&kept);
                        judged.settled.push(format!("{name}: {line}"));
                    }
                    None => regressions.push((name.clone(), row.id(), test, fixes)),
                }
            }
            let faults = [self.test_fault(test), self.pin_fault(row)?];
            judged.faults.extend(
                faults
                    .iter()
                    .flatten()
                    .map(|fault| format!("{name}: {fault}")),
            );
        }
        if !self.leaves_service {
            let landed: Vec<String> = self.landings.iter().map(|one| one.commit.clone()).collect();
            let folders = (self.root, self.disk);
            let (faults, proved) =
                service::lines(folders, &landed, self.base, self.file, self.text, reading)?;
            judged.faults.extend(faults);
            judged.settled.extend(proved);
        }
        if regressions.is_empty() {
            return Ok(judged);
        }
        let names = regressions
            .iter()
            .map(|(_, _, test, _)| test.name.as_str())
            .collect();
        let history = History::read(self.root, self.base, head, &names)?;
        let mut facts = Vec::new();
        for (_, id, test, fixes) in &regressions {
            let (base, commits) = history.of(self.root, &test.name)?;
            facts.push(Facts {
                id: (*id).to_owned(),
                test: test_facts(test),
                fixes: fixes.iter().cloned().collect(),
                base_row: self.base_row(id).cloned(),
                base,
                commits,
            });
        }
        let changed = regression_run::changed(self.root, self.base, head)?;
        for ((name, id, test, fixes), facts) in regressions.iter().zip(&facts) {
            let (choice, from_head) = self.choose(test, head, facts)?;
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
                    if [&replay_file, &head_file]
                        .iter()
                        .any(|file| test_calls::needs_a_device(file))
                    {
                        faults.push(plan_text::device_regression(&head_file));
                    }
                    judged
                        .faults
                        .extend(faults.iter().map(|fault| format!("{name}: {fault}")));
                    let ask = Ask {
                        commit,
                        name: title,
                        replay_file,
                        head_file,
                        unfixed: from_head.then(|| Unfixed {
                            commit: facts.base.id.clone(),
                            files: facts.fixes.clone(),
                        }),
                    };
                    let early = regression::before_early_fix(facts).filter(|_| !from_head);
                    let early = early.map(|commit| Ask {
                        commit: commit.to_owned(),
                        name: test.name.clone(),
                        replay_file: test.file.clone(),
                        head_file: test.file.clone(),
                        unfixed: Some(Unfixed {
                            commit: facts.base.id.clone(),
                            files: facts.fixes.clone(),
                        }),
                    });
                    judged.asks.push(Asked {
                        name: name.clone(),
                        ask,
                        early,
                    });
                }
                Choice::Settled => {
                    let is_same = match self.base_row(id) {
                        Some(old) => regression_run::has_same_text(
                            self.root,
                            &facts.test,
                            head,
                            (self.base, &old.test.file),
                        )?,
                        None => false,
                    };
                    let line =
                        plan_text::settled(&if is_same { Kept::Same } else { Kept::OtherText });
                    judged.settled.push(format!("{name}: {line}"));
                }
                Choice::Faulty(faults) => {
                    if let Some(fault) = self.other_test(facts)? {
                        judged.faults.push(format!("{name}: {fault}"));
                        continue;
                    }
                    let landed = self.base_row(id).is_some();
                    let told = faults
                        .iter()
                        .filter(|fault| **fault != regression::Fault::TestNotInHead)
                        .filter(|fault| {
                            faults.len() == 1 || **fault != regression::Fault::NoFixAfterStart
                        })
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

    /// Where the test must fail, and whether it stands there with its text of the head.
    fn choose(
        &self,
        test: &NamedTest,
        head: &str,
        facts: &Facts,
    ) -> Result<(Choice, bool), CheckError> {
        let choice = regression::choose(facts);
        let has_run = matches!(choice, Choice::Replay { .. });
        let commit = if has_run || self.other_test(facts)?.is_none() {
            regression_run::start_with_test_of_head(self.root, head, facts, &choice)?
        } else {
            None
        };
        let Some(commit) = commit else {
            return Ok((choice, false));
        };
        let replay = Choice::Replay {
            commit,
            name: test.name.clone(),
            replay_file: test.file.clone(),
            head_file: test.file.clone(),
        };
        Ok((replay, true))
    }

    fn base_row(&self, id: &str) -> Option<&BaseRowFacts> {
        let row = self.landings.first()?.rows.get(id)?;
        (!row.fixes.is_empty()).then_some(row)
    }

    /// The fault of a landed row with the same fixes and another test.
    fn other_test(&self, row: &Facts) -> Result<Option<&'static str>, CheckError> {
        let landed = self.landings.iter().filter_map(|one| {
            let old = one.rows.get(&row.id)?;
            (old.fixes == row.fixes && old.test != row.test).then_some((&one.commit, &old.test))
        });
        let mut first = None;
        for (commit, old) in landed {
            if self.stands(commit, old, &row.test)? {
                return Ok(Some(plan_text::OLD_TEST_STANDS));
            }
            first.get_or_insert(old);
        }
        Ok(first
            .filter(|old| old.name != row.test.name)
            .map(|_| plan_text::OTHER_TEST))
    }

    /// `None`: no landing holds this row with this test. A test is the same one when only its title or its file is new.
    fn kept(
        &self,
        id: &str,
        test: &NamedTest,
        fixes: &[String],
    ) -> Result<Option<Kept>, CheckError> {
        let fixes: BTreeSet<String> = fixes.iter().cloned().collect();
        let head = test_facts(test);
        let now = text_of(self.root, &test.file)
            .ok()
            .and_then(|source| test_calls::untitled(&test.file, &source, &test.name));
        for Landing { commit, rows } in self.landings {
            let Some(old) = rows.get(id).filter(|old| old.fixes == fixes) else {
                continue;
            };
            let then = self.untitled_at(commit, &old.test)?;
            let is_same = now.is_some() && then == now;
            if old.test != head && self.stands(commit, &old.test, &head)? {
                continue;
            }
            if old.test == head {
                if self.holds(commit, &old.test)? {
                    return Ok(Some(if is_same || now.is_none() {
                        Kept::Same
                    } else {
                        Kept::OtherText
                    }));
                }
            } else if is_same {
                return Ok(Some(if old.test.name == test.name {
                    Kept::Same
                } else {
                    Kept::OtherTitle
                }));
            } else if now.is_some() && !self.holds(commit, &old.test)? {
                let title = test_calls::own_title(&old.test.name);
                let file = git::name_of(&old.test.file).unwrap_or_default();
                for change in git::commits_with(self.root, commit, title, &file)? {
                    if let Some(last) = self.untitled_at(&format!("{change}^"), &old.test)? {
                        if Some(last) == now {
                            return Ok(Some(Kept::OtherTitle));
                        }
                        break;
                    }
                }
            }
        }
        Ok(None)
    }

    /// Whether the working tree, which is the head here, still has the test `old` of `commit` at its place, beside
    /// the test that the row names `now`.
    fn stands(&self, commit: &str, old: &TestFacts, now: &TestFacts) -> Result<bool, CheckError> {
        let Ok(source) = text_of(self.root, &old.file) else {
            return Ok(false);
        };
        let path = self
            .source_at(commit, &old.file)?
            .and_then(|source| test_calls::path_of(&old.file, &source, &old.name));
        let own = (now.file == old.file).then_some(now.name.as_str());
        let old_name = (old.name.as_str(), path.as_deref());
        Ok(test_calls::still_has(&old.file, &source, old_name, own))
    }

    fn source_at(&self, commit: &str, file: &str) -> Result<Option<String>, CheckError> {
        let name = git::name_of(file).unwrap_or_default();
        if has_modules_folder(&name) {
            return Ok(None);
        }
        let bytes = git::file_at(self.root, commit, &name)?;
        Ok(bytes.and_then(|bytes| String::from_utf8(bytes).ok()))
    }

    fn untitled_at(&self, commit: &str, test: &TestFacts) -> Result<Option<String>, CheckError> {
        let source = self.source_at(commit, &test.file)?;
        Ok(source.and_then(|source| test_calls::untitled(&test.file, &source, &test.name)))
    }

    fn holds(&self, commit: &str, test: &TestFacts) -> Result<bool, CheckError> {
        let source = self.source_at(commit, &test.file)?;
        Ok(source.is_some_and(|source| {
            if test_calls::is_unread(&test.file) {
                return test_calls::has_name(&source, &test.name);
            }
            test_calls::named(&test.file, &source, &test.name)
                .is_ok_and(|calls| calls != Calls::None)
        }))
    }

    /// Why no work can prove this regression row. A row that a landing holds needs no proof.
    fn hopeless(&self, row: &Row, test: &NamedTest) -> Result<Vec<String>, CheckError> {
        let Proof::Regression { fixes, .. } = row.proof() else {
            return Ok(Vec::new());
        };
        if self.kept(row.id(), test, fixes)?.is_some() || self.base_row(row.id()).is_some() {
            return Ok(Vec::new());
        }
        let mut faults = test_fixes(fixes);
        if self.holds(self.base, &test_facts(test))? {
            faults.push(plan_text::HELD_TEST.into());
        }
        let read = |file: &str| text_of(self.root, file).ok();
        if graph::names_playwright(&self.trees.head, read)
            && !graph::played(&self.trees.head, [&test.file].into_iter(), read).is_empty()
        {
            faults.push(plan_text::played_regression(&test.file));
        }
        if test_calls::needs_a_device(&test.file) {
            faults.push(plan_text::device_regression(&test.file));
        }
        if self.is_of_deno(test) {
            faults.push(plan_text::deno_regression(&test.file));
        }
        Ok(faults)
    }

    fn is_of_deno(&self, test: &NamedTest) -> bool {
        text_of(self.root, &test.file)
            .is_ok_and(|source| test_calls::is_of_deno(&test.file, &source, &test.name))
    }

    /// The form checks that the base holds the file. The test must be there too.
    fn pin_fault(&self, row: &Row) -> Result<Option<String>, CheckError> {
        let Proof::Pin(test) = row.proof() else {
            return Ok(None);
        };
        if self.holds(self.base, &test_facts(test))? || self.kept(row.id(), test, &[])?.is_some() {
            return Ok(None);
        }
        Ok(Some(self.for_release(plan_text::not_pinned(&test.file))))
    }

    fn test_fault(&self, test: &NamedTest) -> Option<String> {
        let source = match text_of(self.root, &test.file) {
            Ok(source) => source,
            Err(NoText::NotUtf8) => return Some(plan_text::not_utf8(&test.file)),
            Err(NoText::NoFile) => return Some(plan_text::not_regular(&test.file)),
        };
        if test_calls::is_unread(&test.file) {
            let is_there = test_calls::has_name(&source, &test.name);
            return (!is_there).then(|| plan_text::no_name(&test.file));
        }
        match test_calls::named(&test.file, &source, &test.name) {
            Ok(calls) => plan_text::test_fault(calls, &test.file),
            Err(test_calls::NotParsed) => Some(format!(
                "{} does not parse, so its tests are not known. Next step: fix the file.",
                test.file
            )),
        }
    }

    /// The number of rows that a run proved.
    fn prove(
        &self,
        head: &str,
        bun: impl FnOnce() -> Result<Tool, String>,
        asks: &[Asked],
        (lines, copied): (&mut Vec<String>, &mut Copied),
    ) -> Result<usize, CheckError> {
        if asks.is_empty() {
            return Ok(0);
        }
        let wanted: Vec<Ask> = asks.iter().map(|one| one.ask.clone()).collect();
        let bun = if wanted.iter().any(Ask::needs_bun) {
            Some(bun().map_err(CheckError)?)
        } else {
            None
        };
        // The packages of the project stand on the disk, and a checkout of the head has none.
        let answers = regression_run::run(self.disk, head, bun.as_ref(), &wanted)?;
        let mut told: Vec<(&str, &Ask, Answer)> = Vec::new();
        let mut again = Vec::new();
        for (one, answer) in asks.iter().zip(answers) {
            match &one.early {
                Some(early) if answer.passes_before() => again.push((one, early)),
                _ => told.push((&one.name, &one.ask, answer)),
            }
        }
        if !again.is_empty() {
            let wanted: Vec<Ask> = again.iter().map(|(_, early)| (*early).clone()).collect();
            let answers = regression_run::run(self.disk, head, bun.as_ref(), &wanted)?;
            let answers = again.into_iter().zip(answers);
            told.extend(answers.map(|((one, early), answer)| (&*one.name, early, answer)));
        }
        let mut proved = 0;
        for (name, ask, answer) in told {
            if answer.state == State::Proved {
                proved += 1;
                lines.push(format!(
                    "{name}: proved; the test of {} {} passes on the head{}{}",
                    ask.head_file,
                    plan_text::failed_at(ask),
                    plan_text::copies(&answer.copies),
                    plan_text::builds(&answer.built)
                ));
                if !answer.copies.is_empty() {
                    copied.files.extend(answer.copies);
                    copied.commits.extend([ask.commit.clone(), head.to_owned()]);
                }
                continue;
            }
            lines.extend(
                plan_text::run_lines(&answer.state, ask, &answer.copies)
                    .into_iter()
                    .chain(answer.causes)
                    .map(|line| format!("{name}: {line}")),
            );
        }
        Ok(proved)
    }
}

/// A regression row to run.
struct Asked {
    name: String,
    ask: Ask,
    /// What to run when the test passes before a later change of the files of its fix.
    early: Option<Ask>,
}

fn test_of(proof: &Proof) -> Option<&NamedTest> {
    match proof {
        Proof::Test(test) | Proof::Journey(test) | Proof::Pin(test) => Some(test),
        Proof::Regression { test, .. } => Some(test),
        Proof::Rule { .. } | Proof::Service { .. } => None,
    }
}

/// Why a row cannot name a test of this file at all.
fn language_fault(is_regression: bool, file: &str) -> Option<String> {
    if is_test_file(file) {
        None
    } else if !test_calls::is_unread(file) {
        Some(plan_text::language_fault(file))
    } else {
        is_regression.then(|| plan_text::unread_regression(file))
    }
}

fn test_fixes(fixes: &[String]) -> Vec<String> {
    let tests = fixes.iter().filter(|file| is_test_file(file));
    let mut faults: Vec<String> = tests.map(|file| plan_text::test_as_fix(file)).collect();
    if !fixes.is_empty() && fixes.iter().all(|file| is_test_data(file)) {
        faults.push(plan_text::NO_PRODUCT_FIX.into());
    }
    faults
}

/// What a test compares with or stands on. `bun test`, Jest and the widget tests of Flutter give these folders their names.
fn is_test_data(file: &str) -> bool {
    let folders = ["__snapshots__", "__mocks__", "__fixtures__", "goldens"];
    file.ends_with(".snap") || file.split('/').any(|part| folders.contains(&part))
}

fn test_facts(test: &NamedTest) -> TestFacts {
    TestFacts {
        file: test.file.clone(),
        name: test.name.clone(),
    }
}

pub(crate) fn parse(words: &[&str]) -> Result<Config, String> {
    let names = ["--root", "--base", "--file", "--moment"];
    let [root, base, file, moment] = cli::flag_values(words, "plan", names, |_| false)?;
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
    let root = PathBuf::from(root.unwrap_or("."));
    Ok(Config {
        disk: root.clone(),
        root,
        base: base.ok_or("--base is required")?.to_owned(),
        file: file.to_owned(),
        moment,
        leaves_service: false,
    })
}

pub(crate) fn wrong_words(command: &str, problem: &str) -> ExitCode {
    eprintln!(
        "hard-eng: {problem}\nusage: hard-eng {}",
        cli::usage_of(command)
    );
    ExitCode::from(2)
}

pub(crate) fn tell(told: &Result<Summary, CheckError>, stopped: &str) -> ExitCode {
    match told {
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
            eprintln!("{stopped}");
            ExitCode::FAILURE
        }
    }
}
