mod here;
mod landed;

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
use crate::regression::{self, BaseRowFacts, Choice, Facts, State, TestFacts};
use crate::regression_run::{self, Answer, Ask, History, Unfixed, plain};
use crate::service;
use crate::test_calls;
use crate::test_calls::is_test_file;
use crate::work::{CheckError, MANIFEST, Summary, Tool};
pub(crate) use here::Here;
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
        trees
            .base
            .extend(landing.rows.values().map(|row| row.test.file.clone()));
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
        runs_tests: true,
        here: None,
    };
    match config.moment {
        Moment::Plan => Ok((verifying.plan()?, Copied::default())),
        Moment::Verify => verifying.run(bun),
    }
}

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
    let project = git::file_at(root, base, "hard-eng.json")?;
    landed_on(root, project, base, head)
}

/// `project`: the project file at `base`.
fn landed_on(
    root: &Path,
    project: Option<Vec<u8>>,
    base: &str,
    head: &str,
) -> Result<Vec<String>, CheckError> {
    let project = project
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
        let is_in_base =
            shared == base || git::merge_base(root, &shared, base).is_ok_and(|one| one == shared);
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

impl Landing {
    fn fixes(&self) -> impl Iterator<Item = &String> {
        self.rows.values().flat_map(|row| &row.fixes)
    }

    fn tests(&self) -> impl Iterator<Item = String> {
        self.rows.values().map(|row| row.test.file.clone())
    }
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
        let name = git::name_of(file).unwrap_or_default();
        let bytes = git::file_at(root, commit, &name)?;
        let held = match &bytes {
            Some(bytes) if std::str::from_utf8(bytes).is_ok() => {
                plain(git::files_at(root, commit, ".")?)
            }
            _ => BTreeSet::new(),
        };
        Ok(self.landing_of(commit, bytes, held))
    }

    /// `bytes`: the criteria file at `commit`, if it is there. `held`: the files of `commit`.
    fn landing_of(&self, commit: &str, bytes: Option<Vec<u8>>, held: BTreeSet<String>) -> Landing {
        let landing = |rows| Landing {
            commit: commit.to_owned(),
            rows,
        };
        let Some(text) = bytes.and_then(|bytes| String::from_utf8(bytes).ok()) else {
            return landing(BTreeMap::new());
        };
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
        landing(rows.collect())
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

/// Whether a row is more than a repair or what stays. Only then can the way that something works be another one.
fn brings_new(text: &str) -> bool {
    let rows = rows_of(text);
    let mut kinds = rows.iter().map(|row| &row["proof"]["kind"]);
    kinds.any(|kind| kind != "regression" && kind != "pin")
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
    /// Off, the rows that need a run are not proved and no test starts.
    runs_tests: bool,
    /// The local verify, which has proved that the files are the ones of HEAD.
    here: Option<&'a Here<'a>>,
}

struct Judged {
    faults: Vec<String>,
    settled: Vec<String>,
    asks: Vec<Asked>,
    /// Settled rows whose test changed since the base, which no run backs.
    unbacked: usize,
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

    fn faults(&self, reading: &Reading) -> Vec<String> {
        let lost = self
            .named
            .lost
            .iter()
            .map(|name| plan_text::lost_commit(name));
        criteria_faults(reading).into_iter().chain(lost).collect()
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
                            faults.extend(told_fixes(ready));
                        }
                    }
                }
                RowResult::Waiting(missing) | RowResult::Faulty { missing, .. } => {
                    waits.extend(missing.iter().map(plan_text::missing));
                    let proof = &rows.get(at).unwrap_or(&serde_json::Value::Null)["proof"];
                    let is_regression = proof["kind"] == "regression";
                    let tests = missing.iter().filter(|one| one.field.name == "proof.file");
                    faults.extend(tests.filter_map(|one| language_fault(is_regression, &one.path)));
                    let fixes = proof["fixes"].as_array().into_iter().flatten();
                    let fixes: Vec<String> = fixes
                        .filter_map(|one| one.as_str().map(str::to_owned))
                        .collect();
                    faults.extend(test_fixes(&fixes));
                }
            }
            waiting += usize::from(!waits.is_empty() && faults.is_empty());
            is_blocked |= !faults.is_empty();
            lines.extend(faults.iter().map(|fault| format!("{name}: {fault}")));
            lines.extend(waits.iter().map(|wait| format!("{name}: waiting: {wait}")));
        }
        lines.extend(self.own_commits());
        let has_no_flow = reading
            .header()
            .is_some_and(|header| header.flow().is_none());
        if has_no_flow && !self.trees.base.contains(self.file) && brings_new(self.text) {
            lines.push(plan_text::NO_FLOW.into());
            is_blocked = true;
        }
        let flow = reading.header().and_then(criteria::Header::flow);
        if let Some(flow) = flow.filter(|_| !self.trees.base.contains(self.file)) {
            let faults = crate::request::flow_faults(self.root, flow);
            is_blocked |= !faults.is_empty();
            lines.extend(faults);
        }
        if !is_blocked && self.trees.head.contains(MANIFEST) {
            lines.push(plan_text::limits());
        }
        let services = service::rows(&reading, self.text);
        lines.extend(outside::lines(self.root, self.base, self.file, &services));
        lines.push(if is_blocked {
            "hard-eng plan: the criteria file has faults. Fix the lines above, then run the same command again.".into()
        } else {
            format!(
                "hard-eng plan: the criteria file is in form ({} rows, {waiting} wait for files or tests that the work adds). No test ran.",
                reading.rows().len()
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
        let head = match self.here {
            Some(here) => here.head_commit().to_owned(),
            None => self.clean_head()?,
        };
        let reading = criteria::judge(self.text, Moment::Verify, &self.trees.facts());
        let Judged {
            mut faults,
            settled,
            mut asks,
            unbacked,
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
        lines.extend(shared_tests(&reading));
        lines.push(if passed {
            let rows = reading.rows();
            let is_proved = |result: &&RowResult| {
                matches!(result, RowResult::Ready(row)
                    if matches!(row.proof(), Proof::Regression { .. } | Proof::Service { .. }))
            };
            let proved = rows.iter().filter(is_proved).count() - unbacked;
            format!(
                "hard-eng plan: pass for {} rows of {} at the commit {head}: {proved} backed by a run, now or before, and {} only name a test or a rule that is there, which hard-eng verify and hard-eng check run{but}.",
                rows.len(),
                self.file,
                rows.len() - proved
            )
        } else {
            "hard-eng plan: not verified. Fix the lines above, commit, then run the same command again.".into()
        });
        Ok((Summary { passed, lines }, copied))
    }

    /// HEAD, whose tree the files are.
    fn clean_head(&self) -> Result<String, CheckError> {
        let head = git::resolve(self.root, "HEAD")?;
        let tree = git::tree_of(self.root, &head)?;
        if TreeHasher::new(self.root).hash()? != tree {
            return Err(CheckError(
                "the working tree is not the tree of HEAD, and the proof is about commits. Next step: commit or remove every change, then run the same command again.".into(),
            ));
        }
        Ok(head)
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
                } else if self.is_unrun_deno(test) {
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
            unbacked: 0,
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
            if is_regression && self.is_unrun_deno(test) {
                let fault = plan_text::deno_regression(&test.file);
                judged.faults.push(format!("{name}: {fault}"));
                continue;
            }
            if let Proof::Regression { fixes, .. } = row.proof() {
                match self.kept(row.id(), test, fixes)? {
                    Some(kept) => {
                        judged.unbacked += usize::from(matches!(kept, Kept::OtherText));
                        let line = plan_text::settled(&kept);
                        judged.settled.push(format!("{name}: {line}"));
                    }
                    None => regressions.push((name.clone(), row.id(), test, fixes)),
                }
            }
            let faults = [self.test_fault(test), self.pin_fault(row)?];
            let faults = faults.into_iter().flatten().chain(told_fixes(row));
            judged
                .faults
                .extend(faults.map(|fault| format!("{name}: {fault}")));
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
        let changed = match self.here {
            Some(here) => here.changed().clone(),
            None => regression_run::changed(self.root, self.base, head)?,
        };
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
                        is_known_old: false,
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
                        is_known_old: false,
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
                    judged.unbacked += usize::from(!is_same);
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
        if self.is_unrun_deno(test) {
            faults.push(plan_text::deno_regression(&test.file));
        }
        Ok(faults)
    }

    fn is_of_deno(&self, test: &NamedTest) -> bool {
        text_of(self.root, &test.file)
            .is_ok_and(|source| test_calls::is_of_deno(&test.file, &source, &test.name))
    }

    /// A test of Deno with no settings above it, which no command here starts.
    fn is_unrun_deno(&self, test: &NamedTest) -> bool {
        self.is_of_deno(test) && !languages::is_of_deno(self.root, &test.file)
    }

    /// The form checks that the base holds the file. The test must be there too.
    fn pin_fault(&self, row: &Row) -> Result<Option<String>, CheckError> {
        let Proof::Pin(test) = row.proof() else {
            return Ok(None);
        };
        if self.holds(self.base, &test_facts(test))? || self.kept(row.id(), test, &[])?.is_some() {
            return Ok(None);
        }
        Ok(Some(plan_text::not_pinned(&test.file)))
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
        if !self.runs_tests {
            return Err(CheckError("no test runs here".into()));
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
                    "{name}: proved; the test of {} {} passes on the head{}{}{}",
                    ask.head_file,
                    plan_text::failed_at(ask),
                    plan_text::copies(&answer.copies),
                    plan_text::made_again(&answer.made_again),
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

/// One line for each test that several rows name, as each row claims another behaviour.
fn shared_tests(reading: &Reading) -> Vec<String> {
    let mut by_test: BTreeMap<(&str, &str), Vec<&str>> = BTreeMap::new();
    for result in reading.rows() {
        if let RowResult::Ready(row) = result
            && let Some(test) = test_of(row.proof())
        {
            let key = (test.file.as_str(), test.name.as_str());
            by_test.entry(key).or_default().push(row.id());
        }
    }
    let shared = by_test.into_iter().filter(|(_, ids)| ids.len() > 1);
    shared
        .map(|((file, name), ids)| {
            format!(
                "{file} {name:?} stands for {} rows ({}): check that it shows each",
                ids.len(),
                ids.join(", ")
            )
        })
        .collect()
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

/// The fixes that a row of another kind than regression tells are judged as those of a regression row.
fn told_fixes(row: &Row) -> Vec<String> {
    if matches!(row.proof(), Proof::Regression { .. }) {
        return Vec::new();
    }
    test_fixes(row.fixes())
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
