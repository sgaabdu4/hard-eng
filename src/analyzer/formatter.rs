//! The settings of the formatter that Dart drops when it cannot resolve an `include`.

use super::OPTIONS;
use super::excluded::packages_of;
use super::packages::{layers, list, there, yaml};
use crate::git;
use std::collections::BTreeSet;
use std::path::Path;
use yaml_serde::Value;

fn is_for_the_formatter(settings: &Value) -> bool {
    layers(settings).into_iter().any(|layer| {
        let analyzer = layer.get("analyzer").map(layers).unwrap_or_default();
        layer.get("formatter").is_some()
            || analyzer
                .iter()
                .any(|part| part.get("enable-experiment").is_some())
    })
}

/// The includes behind the settings of `file` that no package list resolves. Fails when one of the files read says how to format.
pub(crate) fn lost_settings(file: &Path) -> Result<BTreeSet<String>, String> {
    let mut lost = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let above = file.ancestors().skip(1).map(|dir| dir.join(OPTIONS));
    let mut pending: Vec<_> = above
        .into_iter()
        .find(|path| there(path))
        .into_iter()
        .collect();
    while let Some(path) = pending.pop() {
        if !seen.insert(path.clone()) {
            continue;
        }
        let settings = yaml(&path).map_err(|why| why.0)?;
        if is_for_the_formatter(&settings) {
            return Err(format!(
                "{} has settings for the formatter",
                git::shown(&path)
            ));
        }
        for layer in layers(&settings) {
            for uri in list(layer.get("include")) {
                let uri = uri.as_str().ok_or("an include is no text")?;
                let is_package = uri.starts_with("package:");
                let own = path.parent().filter(|_| is_package).and_then(packages_of);
                match own.and_then(|own| own.resolve(&path, uri)) {
                    Some(target) => pending.push(target),
                    None if is_package => {
                        lost.insert(uri.to_owned());
                    }
                    None => pending.push(path.with_file_name(uri)),
                }
            }
        }
    }
    Ok(lost)
}
