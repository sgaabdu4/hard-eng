//! What the stored results of `check` and `verify` say about one tree, read without a run.

use crate::jobs::{self, Expected};
use crate::owed::{self, Line, State, Why};
use crate::record::Record;
use crate::work::{self, CheckError};
use crate::{git, tools};
use std::collections::BTreeMap;
use std::path::Path;

pub(crate) struct OfTree {
    /// A line for each job that the change owes, or none when it owes no job.
    pub lines: Vec<Line>,
    /// Another folder of the repository holds results of these files.
    pub are_elsewhere: bool,
}

impl OfTree {
    /// The files of `root` are those of `tree`. `named` is the folder that a told command names.
    pub fn read(
        root: &Path,
        tree: &str,
        base: &str,
        named: Option<&Path>,
    ) -> Result<Self, CheckError> {
        let data = tools::data_dir_from_env().map_err(|error| CheckError(error.to_string()))?;
        let own = work::own_records(&data, root);
        let dir = own.join(tree);
        let mut expected = jobs::expected(&work::load(root, base)?)?;
        // A Mac of the workflow answers this one after the push.
        expected.retain(|item| item.job != jobs::APPLE);
        let records = records(root, &expected, &dir, base);
        // The files are what the record names by its tree, so the key inside it is not compared.
        let keys: BTreeMap<String, Option<String>> = expected
            .iter()
            .map(|item| {
                let record = records.get(&item.job).and_then(|found| found.as_ref().ok());
                let key = record.map_or_else(String::new, |record| record.inputs.clone());
                (item.job.clone(), Some(key))
            })
            .collect();
        let mut lines = owed::ledger(&expected, &records, &keys, tree, base, named, None);
        for line in &mut lines {
            if matches!(line.state, State::Passed | State::Failed)
                && !work::is_of_this_build(&dir, &line.job)
                && let Some(command) = owed::command(&line.job, base, named, None)
            {
                let why = Why::NotCounted;
                line.state = State::Owed { why, command };
            }
        }
        Ok(Self {
            lines,
            are_elsewhere: work::has_records_elsewhere(&data, &own, tree),
        })
    }
}

/// The records of the tree. A record that names another commit of the same base counts for it.
fn records(
    root: &Path,
    expected: &[Expected],
    dir: &Path,
    base: &str,
) -> BTreeMap<String, Result<Record, String>> {
    let mut found = BTreeMap::new();
    let mut is_same: BTreeMap<String, bool> = BTreeMap::new();
    for item in expected {
        let Some(mut record) = work::read_record(dir, &item.job) else {
            continue;
        };
        if let Ok(record) = &mut record
            && *is_same
                .entry(record.subject.base.clone())
                .or_insert_with_key(|asked| {
                    git::compared(root, asked).is_ok_and(|named| named.from == base)
                })
        {
            base.clone_into(&mut record.subject.base);
        }
        found.insert(item.job.clone(), record);
    }
    found
}
