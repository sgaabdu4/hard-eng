//! The question of `hard-eng check`: does this request clear enough of the old findings?

use super::{
    Asked, FILE, NONE_LEFT, Start, asked_kind_owes, before_last, here, is_ground_known, known,
    lowered, moved_and_not_known, not_of_base, set_aside, started, tell,
};
use crate::check::Options;
use crate::debt::{Cohort, Fault};
use crate::git::{self, TreeHasher, shell_word};
use crate::install::pin::LOCK;
use crate::jobs;
use crate::origin;
use crate::pin;
use crate::whole;
use crate::work::{CheckError, Loaded, Summary, io};
use std::path::{Path, PathBuf};

/// The list of known faults grows with the days, and no request can help that.
pub(super) fn grows(rule: &str) -> bool {
    rule.split(' ').next() == Some(jobs::PACKAGES)
}

/// `check` stops each finding of the change by itself, so a rule with no first count says nothing
/// about this request.
pub(super) fn is_left_to_check(rule: &str, fault: Fault) -> bool {
    match fault {
        Fault::NoCohort { .. } => true,
        Fault::AboveFirst { .. } => grows(rule),
        _ => false,
    }
}

/// The findings that the question needs.
#[derive(Default)]
struct Needs {
    of_base: bool,
    /// The request brings the first counts.
    is_first: bool,
    of_present: bool,
    held: Option<Held>,
}

/// The first counts that the request starts from, and what was already found out about it.
struct Held {
    cohorts: Vec<Cohort>,
    /// The base commit has them in this folder.
    is_here: bool,
    /// If the change owes, when that was asked.
    owes: Option<bool>,
}

/// If a check has a question for this file, from what it has read already. So a project with no old
/// findings and the same program starts no Git for it.
pub(crate) fn is_asked(loaded: &Loaded) -> bool {
    let is_first = |path: &str| path.rsplit('/').next() == Some(FILE);
    let is_ours = |path: &str| path == LOCK || is_first(path);
    loaded.asked_base != loaded.base
        || loaded.root.join(FILE).symlink_metadata().is_ok()
        || loaded.changes.iter().any(|one| is_ours(&one.path))
        || loaded.base_files.iter().any(|path| is_first(path))
        // The project can have moved here from another folder.
        || loaded.base_files.is_empty()
}

/// What Git alone answers.
struct Early {
    root: PathBuf,
    from: String,
    tip: String,
    /// Why the new version of the program is refused.
    refusal: Option<String>,
    /// If this project or this request counts old findings.
    has_counts: bool,
}

impl Early {
    fn read(root: &Path, base: &str) -> Result<Early, CheckError> {
        let root = root.canonicalize().map_err(io)?;
        let git::Compared {
            asked: tip, from, ..
        } = git::compared(&root, base)?;
        let has_counts = || {
            if root.join(FILE).symlink_metadata().is_ok() {
                return Ok(true);
            }
            let top = git::repository(&root)?;
            let is_first = |path: &String| path.rsplit('/').next() == Some(FILE);
            let has_first =
                |rev: &str| git::files_at(&top, rev, ".").map(|all| all.iter().any(is_first));
            Ok::<_, CheckError>(has_first(&from)? || tip != from && has_first(&tip)?)
        };
        let (refusal, has_counts) = (pin::refused(&root, &from), has_counts()?);
        Ok(Early {
            root,
            from,
            tip,
            refusal,
            has_counts,
        })
    }
}

/// None when nothing in this project or in this request counts old findings.
fn needs(root: &Path, asked: &Asked, early: &Early) -> Result<Option<Needs>, CheckError> {
    if !early.has_counts {
        return Ok(None);
    }
    let Early {
        from: base, tip, ..
    } = early;
    let has_present = root.join(FILE).symlink_metadata().is_ok();
    let tree = TreeHasher::new(root).hash()?;
    let of_base = Needs {
        of_base: true,
        ..Needs::default()
    };
    Ok(match started(root, base, tip, &tree)? {
        Start::None if !has_present => None,
        Start::None => Some(Needs {
            is_first: true,
            of_present: true,
            ..of_base
        }),
        Start::Later if !asked_kind_owes(root, asked, base, &tree)? => None,
        Start::Later => Some(Needs::default()),
        Start::Here(cohorts) => Some(of_held(root, asked, (base, &tree), cohorts, true)?),
        Start::Moved(_, cohorts) => Some(of_held(root, asked, (base, &tree), cohorts, false)?),
    })
}

fn of_held(
    root: &Path,
    asked: &Asked,
    (base, tree): (&str, &str),
    cohorts: Vec<Cohort>,
    is_here: bool,
) -> Result<Needs, CheckError> {
    let mut held = Held {
        cohorts,
        is_here,
        owes: None,
    };
    let (of_base, of_present) = match pin::is_moved(root, base) {
        Ok(true) => (true, true),
        Err(_) => (false, false),
        Ok(false) if is_lowered(root, &held.cohorts)? => (false, true),
        Ok(false) => {
            let owes = asked_kind_owes(root, asked, base, tree)?;
            held.owes = Some(owes);
            (false, owes)
        }
    };
    Ok(Needs {
        of_base,
        of_present,
        held: Some(held),
        ..Needs::default()
    })
}

/// A lower first count holds only for what the present files have.
fn is_lowered(root: &Path, cohorts: &[Cohort]) -> Result<bool, CheckError> {
    let present = here(root)?;
    let has_aside = |present: &Vec<_>| !set_aside(cohorts, present).1.is_empty();
    Ok(present.as_ref().is_some_and(has_aside)
        || lowered(cohorts.to_vec(), present.as_deref()) != cohorts)
}

/// If `check` of this change runs `hard-eng whole` for the old findings, which reads the list of
/// known faults too.
pub(crate) fn runs_whole(root: &Path, base: &str) -> Result<bool, CheckError> {
    let early = Early::read(root, base)?;
    if early.refusal.is_some()
        || !early.has_counts
        || !origin::is_request(|name| std::env::var(name).ok())
    {
        return Ok(false);
    }
    let needs = needs(&early.root, &Asked::of_check(root, base), &early)?;
    Ok(needs.is_some_and(|needs| needs.of_base || needs.of_present))
}

/// Adds the answer to a check that has passed. Only the check of the host runs a missing
/// `hard-eng whole` by itself. On another machine the run is told, so no push waits for it.
pub(crate) fn checked(
    options: &Options,
    summary: Summary,
    whole: impl Fn(&Path) -> Options,
) -> Result<Summary, CheckError> {
    if !summary.passed || options.tools.is_turn_end {
        return Ok(summary);
    }
    let early = Early::read(&options.root, &options.base)?;
    if let Some(why) = &early.refusal {
        let by = "the new version of the program";
        return Ok(refused(by, vec![why.clone()]));
    }
    // Two good requests side by side count as one, and a merge cannot be repaired any more.
    if early.has_counts && !origin::is_request(|name| std::env::var(name).ok()) {
        let line = "old findings: only a request that is not merged yet is asked to clear some";
        return Ok(with(summary, vec![line.into()]));
    }
    let mut asked = Asked::of_check(&options.root, &options.base);
    let Some(needs) = needs(&early.root, &asked, &early)? else {
        return Ok(summary);
    };
    let Early { root, from, .. } = early;
    let is_host = origin::in_ci(&origin::current()?, std::env::var_os("CI"));
    let base = git::tree_of(&root, &from)?;
    let present = TreeHasher::new(&root).hash()?;
    let wanted = [
        (needs.of_base, base, true),
        (needs.of_present, present.clone(), false),
    ];
    let has_answer = |tree: &str, of_base: bool| {
        if of_base && needs.is_first {
            is_ground_known(&root, tree)
        } else {
            known(&root, tree).map(|set| set.is_some())
        }
    };
    let mut unjudged = Vec::new();
    for (is_needed, tree, of_base) in wanted {
        if !is_needed || has_answer(&tree, of_base)? || git::files_at(&root, &tree, ".")?.is_empty()
        {
            continue;
        }
        if !is_host {
            let said = from_files(&root, (&from, &present), &needs, of_base, &asked)?;
            if !said.refused.is_empty() {
                return Ok(refused(OLD, said.refused));
            }
            let mut lines = vec![not_known(&asked)];
            lines.extend(said.told);
            return Ok(with(summary, lines));
        }
        let is_moved = of_base && !needs.is_first;
        let stopped = if of_base {
            match pin::of_commit(&root, &from, |root| Ok(whole(&root))) {
                Err(CheckError(why)) if is_moved => Some(vec![why]),
                ran => ran?.err(),
            }
        } else {
            let run = whole::run(&whole(&root))?;
            let is_stop = |line: &String| line.starts_with("stopped: ");
            known(&root, &tree)?
                .is_none()
                .then(|| run.lines.into_iter().filter(is_stop).collect())
        };
        if let Some(mut lines) = stopped
            && !has_answer(&tree, of_base)?
        {
            if is_moved {
                asked.is_base_unjudged = true;
                lines.push(NO_BASE.into());
                unjudged = lines;
                continue;
            }
            lines.push("it is not known what this request must clear of the old findings, because the run over the whole project is not complete".into());
            return Ok(refused(OLD, lines));
        }
    }
    let said = tell(&root, &asked)?;
    if !said.is_free {
        unjudged.extend(said.lines);
        return Ok(refused(OLD, unjudged));
    }
    let told = said.lines.into_iter().filter(|line| {
        ["This request ", "A request of the kind ", NONE_LEFT]
            .iter()
            .any(|start| line.starts_with(start))
    });
    Ok(with(
        summary,
        unjudged
            .into_iter()
            .chain(told)
            .map(|line| {
                format!(
                    "old findings: {}",
                    line.trim_start_matches("old findings: ")
                )
            })
            .collect(),
    ))
}

/// What the committed files alone show of the answer of the host.
#[derive(Default)]
struct FromFiles {
    refused: Vec<String>,
    told: Option<String>,
}

/// Refuses only what the host refuses whatever it finds: a changed file that does not count, and a moved
/// program with the file of the base commit. An unchanged file can be right, because no finding can be
/// left, so it is only told. `of_base`: the findings of the base commit are needed and not stored. It
/// starts no Git that the check has not started, except to ask if a change with a lowered first count owes:
/// only a lowered file that keeps all it has asks Git.
fn from_files(
    root: &Path,
    (from, tree): (&str, &str),
    needs: &Needs,
    of_base: bool,
    asked: &Asked,
) -> Result<FromFiles, CheckError> {
    let mut said = FromFiles::default();
    let Some(held) = &needs.held else {
        return Ok(said);
    };
    let Some(present) = here(root)? else {
        return Ok(said);
    };
    // Only a moved program needs the findings of the base commit here.
    if needs.of_base {
        if of_base && held.is_here && present == held.cohorts {
            let step = pin::step(&asked.base, &git::root_flag(&asked.root));
            said.refused = moved_and_not_known(&step);
        }
        return Ok(said);
    }
    // A file with no entry can go when no finding is left, which only a run shows.
    if present.is_empty() {
        return Ok(said);
    }
    let (kept, _) = set_aside(&held.cohorts, &present);
    said.refused = kept
        .iter()
        .filter_map(|now| {
            let of_base = held.cohorts.iter().find(|one| one.rule == now.rule);
            let first = of_base.map_or(0, |one| one.first);
            let rule = crate::plain::one_line(&now.rule);
            (now.first > first).then(|| {
                format!(
                    "{rule}: the first count is {}, and that of the base commit is {first}",
                    now.first
                )
            })
        })
        .collect();
    let lowered = lowered(held.cohorts.clone(), Some(&present));
    let is_counted = before_last(&lowered, &kept, false).is_some();
    if !said.refused.is_empty() || !is_counted && kept != lowered {
        said.refused.push(not_of_base(&asked.count_step()));
    } else if !is_counted {
        let owes = match held.owes {
            Some(owes) => owes,
            None => asked_kind_owes(root, asked, from, tree)?,
        };
        said.told = owes.then(|| {
            format!(
                "old findings: this request owes, and {FILE} does not count it. Unless none is left, the check of the host refuses that. Next step: {}",
                asked.count_step()
            )
        });
    }
    Ok(said)
}

fn not_known(asked: &Asked) -> String {
    format!(
        "old findings: it is not known here what this request must clear, and the check of the host counts it. To see it now: hard-eng whole{0}, then hard-eng old --base {1}{0}",
        git::root_flag(&asked.root),
        shell_word(Path::new(&asked.base))
    )
}

/// The last line of a check tells its jobs, and it stays the last one.
fn with(mut summary: Summary, lines: Vec<String>) -> Summary {
    let last = summary.lines.len().saturating_sub(1);
    summary.lines.splice(last..last, lines);
    summary
}

const OLD: &str = "the old findings";
const NO_BASE: &str = "this version cannot judge the base commit, so no first count rises, and a finding above what they still allow must go in this request";

fn refused(by: &str, mut lines: Vec<String>) -> Summary {
    lines.insert(
        0,
        format!("hard-eng check: refused by {by}. Each job of the check passed"),
    );
    Summary {
        passed: false,
        lines,
    }
}
