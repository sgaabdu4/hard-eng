//! What generated files that were lent to an old commit can have brought into its findings.
use crate::dart_replay::{self, Packages};

use crate::git::{self, TreeHasher};
use crate::stack::find::split;
use crate::version_only::joined;
use crate::work::CheckError;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// What a request can have changed for the findings of an old commit that was judged with the generated files of now.
#[derive(Default)]
pub(crate) struct Lent {
    /// The files that changed since the commit, and the made ones.
    changed: BTreeSet<String>,
    /// The Dart files that a generator made from a changed file, as `lib/a.g.dart` from `lib/a.dart` or a list from the files
    /// that it imports.
    pub(crate) made: BTreeSet<String>,
    /// Each file that reaches a made one by its imports, because it can meet what that declares.
    users: BTreeSet<String>,
}

impl Lent {
    /// Whether the finding can come from the made files. A user of one can only miss what it declares.
    pub(crate) fn can_bring(&self, file: &str, rule: &str) -> bool {
        self.changed.contains(file) || self.users.contains(file) && is_of_a_declaration(rule)
    }
}

/// What Dart says about a use of something that another file declares in another way or not at all.
fn is_of_a_declaration(rule: &str) -> bool {
    const PARTS: [&str; 16] = [
        "argument_type",
        "arguments",
        "assignable",
        "assignment_to_final",
        "inherits_abstract",
        "invalid_assignment",
        "invalid_override",
        "missing_required",
        "non_class",
        "non_exhaustive",
        "non_type",
        "not_a_type",
        "of_invalid_type",
        "undefined",
        "unchecked_use_of_nullable",
        "uri_",
    ];
    let code = rule.rsplit(' ').next().unwrap_or(rule);
    PARTS.iter().any(|part| code.contains(part))
}

/// What the generated files of now can have brought into a judgement of the commit. Nothing when none was made from a
/// changed file.
pub(crate) fn since(
    root: &Path,
    commit: &str,
    generated: &BTreeSet<String>,
) -> Result<Lent, CheckError> {
    let place = git::prefix(root)?;
    let now = TreeHasher::new(root).hash()?;
    let changed = git::changed_between(root, commit, &now, &place)?;
    let mut changed: BTreeSet<String> = changed
        .iter()
        .filter_map(|file| Some(file.strip_prefix(&place)?.to_owned()))
        .collect();
    let packages = dart_replay::packages(root)?;
    let is_made_new = |file: &&String| {
        let (folder, name) = split(file);
        let stem = name.strip_suffix(".dart").unwrap_or_default();
        let mut stems = stem.match_indices('.').filter_map(|(at, _)| stem.get(..at));
        stems.any(|stem| changed.contains(&joined(folder, &format!("{stem}.dart"))))
            || uses(root, &packages, file)
                .iter()
                .any(|used| changed.contains(used))
    };
    let made: BTreeSet<String> = generated.iter().filter(is_made_new).cloned().collect();
    if made.is_empty() {
        return Ok(Lent::default());
    }
    changed.extend(made.iter().cloned());
    Ok(Lent {
        users: users(root, &packages, &made)?,
        changed,
        made,
    })
}

fn uses(root: &Path, packages: &Packages, file: &str) -> BTreeSet<String> {
    let text = fs::read(root.join(file)).unwrap_or_default();
    dart_replay::named_by(packages, file, &text, &["import ", "export ", "part "])
}

/// These files and each Dart file that reaches one of them by its imports, because it can meet what they declare.
fn users(
    root: &Path,
    packages: &Packages,
    of: &BTreeSet<String>,
) -> Result<BTreeSet<String>, CheckError> {
    let files = git::tree_files(root, ".")?.into_iter();
    let files = files.filter(|file| file.ends_with(".dart"));
    let mut users: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in files {
        for used in uses(root, packages, &file) {
            users.entry(used).or_default().push(file.clone());
        }
    }
    let mut found = of.clone();
    let mut open: Vec<String> = of.iter().cloned().collect();
    while let Some(file) = open.pop() {
        for user in users.get(&file).into_iter().flatten() {
            if found.insert(user.clone()) {
                open.push(user.clone());
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::is_of_a_declaration;

    #[test]
    fn a_rule_of_style_cannot_come_from_a_generated_file() {
        for code in [
            "undefined_method",
            "argument_type_not_assignable",
            "new_with_undefined_constructor",
        ] {
            assert!(
                is_of_a_declaration(&format!("dart-analyze {code}")),
                "{code}"
            );
        }
        for code in [
            "prefer_const_constructors",
            "avoid_redundant_argument_values",
            "parameter_assignments",
        ] {
            assert!(
                !is_of_a_declaration(&format!("dart-analyze {code}")),
                "{code}"
            );
        }
    }
}
