use crate::criteria::Moment;
use crate::git::{self, DetachedCheckout, TreeHasher, shell_word};
use crate::plan_run;
use crate::regression_run;
use crate::store::Store;
use crate::tools::{data_dir_from_env, sha256_hex};
use crate::work::{CheckError, Summary, TempFolder, Tool};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const NO_RUN: &str = "a regression row needs a run";

pub(crate) enum Fault {
    /// A run that proves a row is not stored.
    NotRun,
    Fails(String),
}

/// The record that every row of one criteria file holds, for the files of one commit and the commit that it is
/// compared with. The history between them is in the lines: a branch that is squashed keeps its proof.
#[derive(PartialEq)]
struct Proof {
    place: PathBuf,
    key: Value,
}

impl Proof {
    fn of(root: &Path, base: &str, head: &str, file: &str) -> Result<Proof, CheckError> {
        let (base, head) = (git::resolve(root, base)?, git::resolve(root, head)?);
        let key = serde_json::json!({
            "format": 3,
            "program": env!("PROGRAM_BUILD"),
            "project": git::prefix(root)?,
            "file": file,
            "base": base,
            "tree": git::tree_of(root, &head)?,
        });
        let data = data_dir_from_env().map_err(|error| CheckError(error.to_string()))?;
        let common = git::common_dir(root)?;
        let place = data
            .join("proofs")
            .join(sha256_hex(common.as_os_str().as_encoded_bytes()))
            .join(format!("{}.json", sha256_hex(key.to_string().as_bytes())));
        Ok(Proof { place, key })
    }

    /// The lines of the run that proved it.
    fn stored(&self) -> Option<Vec<String>> {
        let mut record: Value = serde_json::from_slice(&fs::read(&self.place).ok()?).ok()?;
        if record["key"] != self.key {
            return None;
        }
        serde_json::from_value(record["lines"].take()).ok()
    }

    fn keep(&self, lines: &[String]) -> std::io::Result<()> {
        let record = serde_json::json!({ "key": self.key, "lines": lines });
        Store::save_stats(&self.place, record.to_string().as_bytes())
    }
}

/// The files of the project are the ones of HEAD, so what is stored for HEAD speaks of them.
fn is_at_head(root: &Path) -> bool {
    let tree = git::tree_of(root, "HEAD");
    git::refuse_hidden(root).is_ok()
        && tree.is_ok_and(|tree| TreeHasher::new(root).hash().is_ok_and(|now| now == tree))
}

/// `hard-eng plan`, which keeps the result of `--moment verify` for the next run and for the merge decision.
pub(crate) fn command(words: &[&str], bun: impl FnOnce() -> Result<Tool, String>) -> ExitCode {
    let config = match plan_run::parse(words) {
        Ok(config) => config,
        Err(problem) => return plan_run::wrong_words(&problem),
    };
    if config.moment == Moment::Plan {
        return plan_run::tell(&plan_run::run(&config, bun));
    }
    let proof = || Proof::of(&config.root, &config.base, "HEAD", &config.file).ok();
    let before = proof();
    if let Some(mut lines) = before.as_ref().and_then(Proof::stored)
        && is_at_head(&config.root)
    {
        lines.push("This is the stored result; no test ran.".into());
        return plan_run::tell(&Ok(Summary {
            passed: true,
            lines,
        }));
    }
    let told = plan_run::run(&config, bun);
    if let Some(proof) = proof() {
        match &told {
            Ok(summary) if summary.passed => {
                if before.as_ref() == Some(&proof)
                    && let Err(error) = proof.keep(&summary.lines)
                {
                    eprintln!(
                        "hard-eng plan: the result is not stored, so hard-eng decide does not see it: {error}. Next step: make the data folder writable, then run the same command again."
                    );
                }
            }
            _ => {
                fs::remove_file(&proof.place).ok();
            }
        }
    }
    plan_run::tell(&told)
}

fn is_criteria(file: &str, body: &[u8]) -> bool {
    let has = |value: Value| value["criteria"].is_array() && !value["schema_version"].is_null();
    file.rsplit('/').next() == Some("criteria.json") || serde_json::from_slice(body).is_ok_and(has)
}

/// Each criteria file that the change from `start` to `head` adds or edits, with the reason why it is not proved.
/// No test starts here.
pub(crate) fn judge(
    root: &Path,
    base: &str,
    start: &str,
    head: &str,
) -> Result<Vec<(String, Option<Fault>)>, CheckError> {
    let mut judged = Vec::new();
    let mut folder = None;
    let mut checkout = None;
    for file in regression_run::changed(root, start, head)? {
        if !file.ends_with(".json") {
            continue;
        }
        let name = git::name_of(&file).unwrap_or_default();
        let body = git::file_at(root, head, &name)?;
        if !body.is_some_and(|body| is_criteria(&file, &body)) {
            continue;
        }
        if Proof::of(root, base, head, &file)?.stored().is_some() {
            judged.push((file, None));
            continue;
        }
        let checkout = match &mut checkout {
            Some(checkout) => checkout,
            none => {
                let made = folder.insert(TempFolder::create("hard-eng-proof")?);
                none.insert(DetachedCheckout::new(
                    root,
                    &made.path().join("tree"),
                    head,
                )?)
            }
        };
        let config = plan_run::Config {
            root: checkout.path().join(git::prefix(root)?),
            base: base.to_owned(),
            file: file.clone(),
            moment: Moment::Verify,
        };
        let fault = match plan_run::run(&config, || Err(NO_RUN.into())) {
            Ok(summary) if summary.passed => None,
            Ok(summary) => Some(Fault::Fails(
                summary.lines.into_iter().next().unwrap_or_default(),
            )),
            Err(CheckError(why)) if why == NO_RUN => Some(Fault::NotRun),
            Err(CheckError(why)) => Some(Fault::Fails(why)),
        };
        judged.push((file, fault));
    }
    Ok(judged)
}

/// The words of `hard-eng plan` for one file, without the root.
pub(crate) fn words(base: &str, file: &str) -> String {
    let file = shell_word(Path::new(file));
    format!("hard-eng plan --base {base} --file {file} --moment verify")
}
