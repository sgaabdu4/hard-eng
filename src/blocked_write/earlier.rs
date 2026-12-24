use super::shelf::{self, Kept};
use super::{Args, Inputs, Present, cause_job, refuse, root_flag};
use crate::blocked::{Cause, Facts};
use crate::git::{self, shell_word};
use crate::stage_run::Owners;
use std::path::Path;

/// A stop that is stored, and the word that named its base.
pub(super) struct Earlier {
    pub facts: Facts,
    word: Option<String>,
}

/// A base over which a pass ends the stop.
pub(super) struct Base {
    pub word: String,
    pub commit: String,
}

impl Earlier {
    pub(super) fn of(kept: &Kept, place: &str) -> Option<Earlier> {
        Some(Earlier {
            facts: shelf::facts(kept.stops.get(place)?)?,
            word: kept.words.get(place).cloned(),
        })
    }

    pub(super) fn joins(&self, now: &Present) -> bool {
        let is_base = self.facts.base == now.base || self.word.as_ref() == Some(&now.word);
        self.facts.tree == now.tree && is_base
    }

    /// The word of the joined stops. A name can follow its branch, and a commit id cannot.
    pub(super) fn word_with(self, now: &Present) -> String {
        let is_id = |word: &str| now.base.starts_with(word);
        self.word
            .filter(|word| is_id(&now.word) && !is_id(word))
            .unwrap_or_else(|| now.word.clone())
    }

    /// The commit that the word names now, and then the base commit of the record.
    pub(super) fn bases(&self, root: &Path) -> Vec<Base> {
        let mut found: Vec<Base> = Vec::new();
        for word in self.word.iter().chain([&self.facts.base]) {
            let Ok(git::Compared { asked, .. }) = git::compared(root, word) else {
                continue;
            };
            if found.iter().all(|base| base.commit != asked) {
                found.push(Base {
                    word: word.clone(),
                    commit: asked,
                });
            }
        }
        found
    }

    /// The causes that are not over. A cause is over when its job passed over one of the bases, or
    /// when the first of them gives the files no such job. With no base left, that of now counts.
    pub(super) fn open(
        &self,
        bases: &[Base],
        args: &Args<'_>,
        owners: Owners<'_>,
        now: &Present,
        passed: &Inputs,
    ) -> Vec<Cause> {
        let mut open = self.facts.causes.clone();
        let mut judge = |at: &Present, passed: &Inputs, is_first: bool| {
            open.retain(|cause| {
                let job = cause_job(cause);
                !passed.contains_key(job) && (!is_first || at.has_job(job))
            });
            open.is_empty()
        };
        if bases.is_empty() {
            judge(now, passed, true);
        }
        for (place, base) in bases.iter().enumerate() {
            let is_over = if base.commit == now.base {
                judge(now, passed, place == 0)
            } else if let Ok(at) = Present::read(args, &base.commit)
                && at.tree == now.tree
            {
                let passed = at.passed(&at.keys(owners, &[&at.tree]), &at.tree, &at.base);
                judge(&at, &passed, place == 0)
            } else {
                // What cannot be judged ends nothing.
                false
            };
            if is_over {
                break;
            }
        }
        open
    }

    pub(super) fn is_gone<T>(&self, args: &Args<'_>) -> Result<T, String> {
        let root = args.root.map(Path::new);
        let base = &self.facts.base;
        if git::resolve(root.unwrap_or(Path::new(".")), base).is_ok() {
            return Err(Present::read(args, base).err().unwrap_or_default());
        }
        let word = self.word.as_ref().filter(|word| *word != base);
        let word = word.map_or_else(String::new, |word| {
            let word = shell_word(Path::new(word));
            format!(", and {word} names no commit that this branch shares")
        });
        refuse(
            format!("the base commit {base} of the stored stop is gone{word}"),
            &format!(
                "run `hard-eng blocked --base <commit>{}` with a commit of the base branch.",
                root_flag(root)
            ),
        )
    }
}
