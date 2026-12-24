use crate::criteria::Moment;
use crate::git::{self, DetachedCheckout, shell_word};
use crate::plan_run;
use crate::regression_run;
use crate::store::Store;
use crate::tools::{data_dir_from_env, sha256_hex};
use crate::work::{CheckError, TempFolder, Tool};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const NO_RUN: &str = "a regression row needs a run";

pub(crate) enum Fault {
    /// A run that proves a row is not stored.
    NotRun,
    Fails(String),
}

/// The place and the text of the record that all rows of one criteria file hold for one commit and one base.
#[derive(PartialEq)]
struct Proof {
    place: PathBuf,
    text: String,
}

impl Proof {
    fn of(root: &Path, base: &str, head: &str, file: &str) -> Result<Proof, CheckError> {
        let text = serde_json::json!({
            "format": 2,
            "project": git::prefix(root)?,
            "file": file.strip_prefix("./").unwrap_or(file),
            "base": git::resolve(root, base)?,
            "head": git::resolve(root, head)?,
        })
        .to_string();
        let data = data_dir_from_env().map_err(|error| CheckError(error.to_string()))?;
        let common = git::common_dir(root)?;
        let place = data
            .join("proofs")
            .join(sha256_hex(common.as_os_str().as_encoded_bytes()))
            .join(format!("{}.json", sha256_hex(text.as_bytes())));
        Ok(Proof { place, text })
    }

    fn is_stored(&self) -> bool {
        fs::read(&self.place).is_ok_and(|bytes| bytes == self.text.as_bytes())
    }
}

/// `hard-eng plan`, which keeps the result of `--moment verify` for the merge decision.
pub(crate) fn command(words: &[&str], bun: impl FnOnce() -> Result<Tool, String>) -> ExitCode {
    let value = |flag: &str| {
        let mut pairs = words.as_chunks::<2>().0.iter();
        pairs.find_map(|[name, value]| (*name == flag).then_some(*value))
    };
    let proof = || {
        let root = Path::new(value("--root").unwrap_or("."));
        Proof::of(root, value("--base")?, "HEAD", value("--file")?).ok()
    };
    let before = proof();
    let code = plan_run::command(words, bun);
    let Some(proof) = proof().filter(|_| value("--moment") == Some("verify")) else {
        return code;
    };
    if code == ExitCode::FAILURE {
        fs::remove_file(&proof.place).ok();
    } else if code == ExitCode::SUCCESS && before.as_ref() == Some(&proof) {
        let kept = Store::save_stats(&proof.place, proof.text.as_bytes());
        if let Err(error) = kept {
            eprintln!(
                "hard-eng plan: the result is not stored, so hard-eng decide does not see it: {error}. Next step: make the data folder writable, then run the same command again."
            );
        }
    }
    code
}

fn is_criteria(file: &str, body: &[u8]) -> bool {
    let has = |value: serde_json::Value| {
        value["criteria"].is_array() && !value["schema_version"].is_null()
    };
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
        if Proof::of(root, base, head, &file)?.is_stored() {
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
