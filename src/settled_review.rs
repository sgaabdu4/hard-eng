use crate::approval::{self, Answer};
use crate::decision::Reason;
use crate::design;
use crate::design_library::RULES_FILE;
use crate::evals_run;
use crate::git::{self, Edit, shell_word, shown};
use crate::hook::handed;
use crate::jobs;
use crate::look;
use crate::model_calls;
use crate::plan_owed;
use crate::review_run::{Stored, is_documents_since, stored};
use crate::service::{Owed, Step};
use crate::small_change::{parts, small};
use crate::stored_proof::{self, Fault};
use crate::taken_proofs;
use crate::version_only::{self, Answer as Moves};
use crate::whole::some;
use crate::work::CheckError;
use std::path::{Path, PathBuf};

/// The act of a yes that stands in for a review. Its scope is the tree of the head commit.
const WITHOUT_REVIEW: &str = "merge-without-review";
/// The same for the evals of the AI features that the change touches.
const WITHOUT_EVAL: &str = "merge-without-eval";

/// What the review and the proofs of one head say, in sentences for the person.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settled {
    pub unsettled: Vec<Reason>,
    pub is_read: bool,
    pub review: String,
    /// The criteria files that this machine verified.
    pub proof_here: usize,
    /// The ones with no stored run here, for which the host job stands in.
    pub proof_host: usize,
    /// The rows whose test no command of hard-eng runs, each as "row N (id) of file".
    pub not_run: Vec<String>,
    /// The sentences that follow the proofs in the answer of `decide`.
    pub proof_notes: Vec<String>,
    /// Empty when the change touches no feature with an eval.
    pub eval: String,
    pub is_eval_waived: bool,
}

impl Settled {
    /// The proof part of the line that `decide` allows with.
    pub(crate) fn proof_line(&self) -> String {
        let mut told = vec![self.proof_told(true)];
        told.extend_from_slice(&self.proof_notes);
        told.join(" ")
    }

    /// What `decide` and `merge` tell of the proofs. `with_here`: also how many files this machine verified,
    /// which a merge leaves to the decision. Empty when there is nothing to tell.
    pub(crate) fn proof_told(&self, with_here: bool) -> String {
        let files = |count: usize, one: &str, many: &str| match count {
            1 => format!("1 criteria file of this change {one}"),
            _ => format!("{count} criteria files of this change {many}"),
        };
        let mut told = Vec::new();
        // With a row that nobody ran, no file is called verified.
        if with_here && self.proof_here > 0 && self.not_run.is_empty() {
            told.push(files(self.proof_here, "is verified.", "are verified."));
        }
        if self.proof_host > 0 {
            let by_host = format!("judged by the host job {}.", jobs::VERIFY_HOST);
            let (one, many) = (format!("was {by_host}"), format!("were {by_host}"));
            told.push(files(self.proof_host, &one, &many));
        }
        if !self.not_run.is_empty() {
            let no = if told.is_empty() { "no" } else { "No" };
            let rows = self.not_run.join(", ");
            told.push(format!("{no} command of hard-eng ran the test of {rows}."));
        }
        if told.is_empty() {
            if !with_here {
                return String::new();
            }
            told.push("this change has no criteria file.".into());
        }
        format!("Proof: {}", told.join(" "))
    }
}

pub(crate) fn settle(
    root: &Path,
    base: &str,
    head: &str,
    branch: Option<&str>,
    host_proofs: Option<&[String]>,
) -> Result<Settled, CheckError> {
    let root = &root.canonicalize().map_err(crate::work::io)?;
    let place = Place { root, base, head };
    let mut settled = Settled::default();
    // With no single merge base, the review command names the repair.
    let Ok(start) = git::merge_base(root, base, head) else {
        let next = place.review(None)?;
        settled.unsettled.push(Reason::ReviewMissing { next });
        return Ok(settled);
    };
    let edits = git::edits_between(root, &start, head)?;
    let found = stored(root, &start, head).map_err(CheckError)?;
    settled.is_read = found == Stored::Clean;
    match place.standing(&start, &found, &edits)? {
        Some(review) => settled.review = format!("Review: {review}."),
        None => settled.unsettled.extend(place.refusal(found)?),
    }
    if let Some(what) = design::unsettled(root, &start, head, branch)? {
        settled.unsettled.push(place.design(what)?);
    }
    let mut judged = stored_proof::judge(root, base, &start, head, &mut settled.not_run)?;
    // A decision that allows needs the green host job, and that job judges each criteria file of the head.
    let is_verify = |job: &String| jobs::host_job(job) == Some(jobs::VERIFY_HOST);
    if host_proofs.is_some_and(|expected| expected.iter().any(is_verify)) {
        for (_, fault) in &mut judged {
            if matches!(fault, Some(Fault::NotRun)) {
                *fault = None;
                settled.proof_host += 1;
            }
        }
    }
    let is_verified =
        |(_, fault): &&(String, Option<Fault>)| !matches!(fault, Some(Fault::TestGone(_)));
    settled.proof_here = judged.iter().filter(is_verified).count() - settled.proof_host;
    let evals = place.evals(&start, &edits)?;
    if let Some(why) = plan_owed::missing(root, (&start, head), edits)? {
        let next = plan_owed::NEXT.into();
        settled.unsettled.push(Reason::PlanMissing { why, next });
    }
    for line in taken_proofs::lines(root, &start, head)? {
        settled.proof_notes.push(format!("{line}."));
    }
    let handed = handed::told(root, &start, head).map_err(CheckError)?;
    settled.proof_notes.extend(handed);
    for (file, fault) in judged {
        let Some(fault) = fault else { continue };
        let words = stored_proof::words(base, &file);
        settled.unsettled.push(match fault {
            Fault::NotRun => {
                let next = format!("{}.", place.at_head(None, &words)?);
                Reason::ProofMissing { file, next }
            }
            Fault::Fails(why) => {
                let why = why.split(". Next step: ").next().unwrap_or_default();
                let next = place.at_head(None, &words)?;
                let why = format!("{why}. Next step: {next}, and repair what it prints.");
                Reason::ProofFailed { file, why }
            }
            Fault::Service(Owed { what, step }) => {
                let step = match step {
                    Step::Run(words) => format!("{}.", place.at_head(None, &words)?),
                    Step::Say(step) => step,
                };
                let why = format!("{what}. Next step: {step}");
                Reason::ProofFailed { file, why }
            }
            Fault::TestGone(row) => {
                let next = place.at_head(None, &words)?;
                let why = format!("{row}. Next step: {next}, and repair what it prints, or remove the criteria file when its work has landed.");
                Reason::ProofFailed { file, why }
            }
        });
    }
    let Evals {
        told,
        faults,
        is_waived,
    } = evals;
    settled.unsettled.extend(faults);
    settled.is_eval_waived = is_waived;
    if !told.is_empty() {
        settled.eval = format!(" Eval: {}.", told.join("; "));
    }
    Ok(settled)
}

/// What a merge of the pushed commit would still lack beside its jobs, plan and criteria files. `edits` start
/// at `start`. `bases` are the commits that a pull request can be compared with: a review for any of them is enough.
pub(crate) fn owed_at_push(
    root: &Path,
    bases: &[String],
    (start, head, branch): (&str, &str, &str),
    edits: &[Edit],
) -> Result<Vec<String>, CheckError> {
    let Some((base, others)) = bases.split_first() else {
        return Ok(Vec::new());
    };
    let place = Place { root, base, head };
    let mut open = Vec::new();
    let found = stored(root, start, head).map_err(CheckError)?;
    if place.standing(start, &found, edits)?.is_none()
        && !is_read_for_one(root, others, head, start)?
    {
        open.extend(place.refusal(found)?);
    }
    if edits.iter().any(|edit| edit.path.ends_with(RULES_FILE))
        && let Some(what) = design::unsettled(root, start, head, Some(branch))?
    {
        open.push(place.design(what)?);
    }
    open.extend(place.evals(start, edits)?.faults);
    open.extend(look::owed_at_push(root, start, head)?);
    Ok(open
        .iter()
        .map(|reason| format!("not settled yet: {}", reason.sentence()))
        .collect())
}

fn is_read_for_one(
    root: &Path,
    bases: &[String],
    head: &str,
    judged: &str,
) -> Result<bool, CheckError> {
    for base in bases {
        let Ok(start) = git::merge_base(root, base, head) else {
            continue;
        };
        if start == judged {
            continue;
        }
        let found = stored(root, &start, head).map_err(CheckError)?;
        let edits = git::edits_between(root, &start, head)?;
        if (Place { root, base, head })
            .standing(&start, &found, &edits)?
            .is_some()
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the change needs a review and no round of any branch has read it.
pub(crate) fn is_unread(
    root: &Path,
    base: &str,
    start: &str,
    head: &str,
) -> Result<bool, CheckError> {
    let found = stored(root, start, head).map_err(CheckError)?;
    let place = Place { root, base, head };
    if found != Stored::Missing {
        return Ok(false);
    }
    let edits = git::edits_between(root, start, head)?;
    Ok(place.standing(start, &found, &edits)?.is_none())
}

struct Place<'a> {
    root: &'a Path,
    base: &'a str,
    head: &'a str,
}

/// What the evals of the AI features that the change touches say.
struct Evals {
    told: Vec<String>,
    faults: Vec<Reason>,
    is_waived: bool,
}

impl Place<'_> {
    fn evals(&self, start: &str, edits: &[Edit]) -> Result<Evals, CheckError> {
        let judged = evals_run::judge(self.root, (start, self.head), edits)?;
        let mut evals = Evals {
            told: judged.lines,
            faults: Vec::new(),
            is_waived: false,
        };
        if judged.faults.is_empty() {
            return Ok(evals);
        }
        match self.waived(WITHOUT_EVAL)? {
            Some(words) => {
                evals.is_waived = true;
                let named = judged.faults.iter().map(|fault| fault.word.text().into());
                evals.told = named.chain([words]).collect();
            }
            None => evals.faults = judged.faults.into_iter().map(Reason::Eval).collect(),
        }
        Ok(evals)
    }

    fn design(&self, what: String) -> Result<Reason, CheckError> {
        let next = self.at_head(None, &format!("hard-eng check --base {}", self.base))?;
        let next = format!("{next}, and ask the person with the record that it prints.");
        Ok(Reason::DesignUnapproved { what, next })
    }

    /// Why the head may land as far as its review goes.
    fn standing(
        &self,
        start: &str,
        found: &Stored,
        edits: &[Edit],
    ) -> Result<Option<String>, CheckError> {
        match found {
            Stored::Clean => {
                return Ok(Some(
                    "the stored review of this tree has no open must-fix point".into(),
                ));
            }
            Stored::Landed(name) => {
                return Ok(Some(format!(
                    "not needed, because each commit of this change is on {name} or is Git's own merge"
                )));
            }
            Stored::Open { .. } => return Ok(None),
            Stored::Outdated { points, .. } if *points > 0 => return Ok(None),
            Stored::Outdated {
                read, start: from, ..
            } if from == start
                && is_documents_since(self.root, read, self.head)
                    .map_err(|error| CheckError(error.0))? =>
            {
                return Ok(Some(format!(
                    "the stored review of {read} has no open must-fix point, and the lines since then are a change of documents only"
                )));
            }
            _ => {}
        }
        let parts = parts(self.root, self.head, edits)?;
        let may_be_small = !matches!(found, Stored::Unreadable(_));
        // Another word in a prompt can change each answer, and no test or eval sees it.
        let is_seen = || model_calls::is_unmeasured(self.root, start, self.head).map(|is| !is);
        if may_be_small
            && let Some(why) = small(edits, &parts)
            // Only a reader can judge the proof of a new part.
            && design::new_parts(self.root, start, self.head)?.is_empty()
            && is_seen()?
        {
            return Ok(Some(format!("not needed for {why}")));
        }
        if may_be_small && let Some(why) = self.only_versions(start, edits.to_vec())? {
            return Ok(Some(format!("not needed for {why}")));
        }
        Ok(self
            .waived(WITHOUT_REVIEW)?
            .map(|words| format!("none; {words}")))
    }

    /// The yes of the person to an act for the tree of the head.
    fn waived(&self, act: &str) -> Result<Option<String>, CheckError> {
        let tree = git::tree_of(self.root, self.head)?;
        let answer = approval::find(self.root, act, &tree).map_err(CheckError)?;
        Ok(match answer {
            Answer::Yes(given) => Some(format!(
                "the person said {:?} to {act} for this tree (question {})",
                given.words, given.id
            )),
            _ => None,
        })
    }

    /// Each package that a lock brings is new code of other people. So this holds only where the
    /// job `packages` judges each of them.
    fn only_versions(&self, start: &str, edits: Vec<Edit>) -> Result<Option<String>, CheckError> {
        let is_judged = version_only::is_judged_by_packages(self.root, &edits, self.head)?;
        if !is_judged {
            return Ok(None);
        }
        let Moves::Yes(moves) = version_only::between(self.root, edits, start, self.head)? else {
            return Ok(None);
        };
        let count = version_only::brought(&moves);
        Ok(Some(format!(
            "a change of versions only ({}; faults and age are judged by the job {})",
            some(count, "package"),
            jobs::PACKAGES
        )))
    }

    fn refusal(&self, found: Stored) -> Result<Option<Reason>, CheckError> {
        Ok(Some(match found {
            Stored::Clean | Stored::Landed(_) => return Ok(None),
            Stored::Missing => Reason::ReviewMissing {
                next: self.review(None)?,
            },
            Stored::Outdated { branch, read, .. } => Reason::ReviewOutdated {
                next: self.review(Some(&branch))?,
                read,
            },
            Stored::Open { branch, points } => Reason::ReviewOpen {
                next: self.review(Some(&branch))?,
                points,
            },
            Stored::Unreadable(files) => {
                let words: Vec<String> = files.iter().map(|file| shell_word(file)).collect();
                let names: Vec<String> = files.iter().map(|file| shown(file)).collect();
                Reason::ReviewUnreadable {
                    // One that the system does not give can be whole.
                    next: match files.iter().find_map(|file| std::fs::read(file).err()) {
                        Some(error) => format!(
                            "{error}: make the file readable, and then the same command again."
                        ),
                        None => format!(
                            "run `rm {}`, and then the same command again.",
                            words.join(" ")
                        ),
                    },
                    file: names.join(", "),
                }
            }
        }))
    }

    fn review(&self, branch: Option<&str>) -> Result<String, CheckError> {
        let words = format!("hard-eng review --base {}", self.base);
        let step = self.at_head(branch, &words)?;
        Ok(format!("{step}, and do what it prints."))
    }

    /// The step that starts a command in a working tree on a branch at the head, the given branch before others.
    fn at_head(&self, wanted: Option<&str>, words: &str) -> Result<String, CheckError> {
        let Place { root, head, .. } = self;
        let run = |root: &Path| format!("`{words} --root {}`", shell_word(root));
        let here = git::branches_checked_out(root, head)?;
        let stands = |branch: &str| {
            git::resolve(root, &format!("refs/heads/{branch}")).is_ok_and(|tip| tip == *head)
        };
        let wanted = wanted.filter(|branch| stands(branch));
        let is_wanted = |(_, branch): &&(_, String)| wanted.is_none_or(|name| name == branch);
        if let Some((folder, _)) = here.iter().find(is_wanted) {
            let folder = folder.join(git::prefix(root)?);
            return Ok(format!(
                "run {}",
                run(&folder.components().collect::<PathBuf>())
            ));
        }
        let mut own = format!("review-{head}");
        let mut count = 1;
        while !stands(&own) && git::resolve(root, &format!("refs/heads/{own}")).is_ok() {
            count += 1;
            own = format!("review-{head}-{count}");
        }
        let switch = match wanted.or(stands(&own).then_some(&*own)) {
            Some(branch) => shell_word(Path::new(branch)),
            None => format!("-c {own} {head}"),
        };
        // A working tree whose folder is gone still holds its branch.
        let prune = if git::has_lost_worktree(root)? {
            format!("`git -C {} worktree prune`, then ", shell_word(root))
        } else {
            String::new()
        };
        Ok(format!(
            "run {prune}`git -C {} switch {switch}`, and then {}",
            shell_word(root),
            run(root)
        ))
    }
}
