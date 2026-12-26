//! Packages that the settings of Deno name. Fallow looks for them in `package.json` alone.

use super::{Mark, Marked};
use crate::languages::deno;
use std::path::Path;

const UNLISTED: &str = "fallow/unlisted-dependency";

pub(super) fn drop_listed_by_deno(root: &Path, places: &mut Marked) {
    places.retain(|(file, _, rule), told| {
        if rule != UNLISTED {
            return true;
        }
        let is_listed = |words: &str| {
            let package = words.split('\'').nth(1);
            package.is_some_and(|package| deno::lists(root, file, package))
        };
        told.words.retain(|words| !is_listed(words));
        told.marks
            .retain(|mark| !matches!(mark, Mark::Said(words) if is_listed(words)));
        !told.words.is_empty()
    });
}
