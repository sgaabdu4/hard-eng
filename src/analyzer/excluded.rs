//! What the `exclude` lists of the settings keep from the analyzer.

use super::packages::{List, layers, list, there, yaml};
use super::{CONFIG, OPTIONS};
use crate::git;
use fancy_regex::Regex;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use yaml_serde::Value;

/// The `exclude` lists of one settings file and of all that it includes, for paths from its folder.
#[derive(Default)]
struct Patterns(Vec<Regex>);

pub(crate) struct Excluded<'a> {
    root: &'a Path,
    /// By the folder of the settings file, from the project.
    known: RefCell<BTreeMap<String, Option<std::rc::Rc<Patterns>>>>,
}

/// The way in which Dart reads a pattern. One that it cannot read leaves nothing out.
fn regex(pattern: &str) -> Option<Regex> {
    let mut text = String::from("^");
    let mut rest = pattern.trim_end_matches('/').chars().peekable();
    let mut depth = 0_usize;
    let mut is_after_slash = false;
    while let Some(one) = rest.next() {
        // Several slashes side by side are one for Dart.
        if one == '/' && is_after_slash {
            continue;
        }
        is_after_slash = one == '/';
        match one {
            '*' if rest.next_if_eq(&'*').is_some() => {
                let is_folders = rest.next_if_eq(&'/').is_some();
                is_after_slash = is_folders;
                text.push_str(if is_folders { "(?:.*/)?" } else { ".*" });
            }
            '*' => text.push_str("[^/]*"),
            '?' => text.push_str("[^/]"),
            '{' => {
                depth += 1;
                text.push_str("(?:");
            }
            ',' if depth > 0 => text.push('|'),
            '}' if depth > 0 => {
                depth -= 1;
                text.push(')');
            }
            '[' => {
                text.push('[');
                if rest.next_if(|next| matches!(next, '!' | '^')).is_some() {
                    text.push('^');
                }
                loop {
                    match rest.next()? {
                        ']' => break,
                        '-' => text.push('-'),
                        other => {
                            text.push_str(&fancy_regex::escape(other.encode_utf8(&mut [0; 4])))
                        }
                    }
                }
                text.push(']');
            }
            '\\' => text.push_str(&fancy_regex::escape(rest.next()?.encode_utf8(&mut [0; 4]))),
            other => text.push_str(&fancy_regex::escape(other.encode_utf8(&mut [0; 4]))),
        }
    }
    text.push('$');
    Regex::new(&text).ok()
}

impl Patterns {
    fn read(root: &Path, path: &Path) -> Self {
        let dir = path.parent().unwrap_or(root);
        let mut list_of = None;
        let mut found = Vec::new();
        let mut seen = BTreeSet::new();
        let mut pending = vec![path.to_owned()];
        while let Some(path) = pending.pop() {
            let Some(settings) = yaml(&path).ok().filter(|_| seen.insert(path.clone())) else {
                continue;
            };
            for layer in layers(&settings) {
                for part in layer.get("analyzer").map(layers).unwrap_or_default() {
                    let all = list(part.get("exclude")).iter().filter_map(Value::as_str);
                    found.extend(all.filter_map(|pattern| match Path::new(pattern) {
                        whole if whole.is_absolute() => {
                            regex(whole.strip_prefix(dir).ok()?.to_str()?)
                        }
                        _ => regex(pattern),
                    }));
                }
                for uri in list(layer.get("include")).iter().filter_map(Value::as_str) {
                    let target = if uri.starts_with("package:") {
                        let own = list_of.get_or_insert_with(|| packages_of(dir));
                        own.as_ref().and_then(|own| own.resolve(&path, uri))
                    } else {
                        Some(path.with_file_name(uri))
                    };
                    pending.extend(target);
                }
            }
        }
        Self(found)
    }

    /// True when a pattern names the path or a folder above it. A pattern that names the start itself has no effect there.
    fn leaves_out(&self, start: Option<&str>, path: &str) -> bool {
        let above = |path: &str| -> Vec<String> {
            let all = Path::new(path).ancestors().filter_map(Path::to_str);
            all.filter(|part| !part.is_empty())
                .map(str::to_owned)
                .collect()
        };
        let names = |pattern: &Regex, path: &str| {
            above(path)
                .iter()
                .any(|part| pattern.is_match(part).unwrap_or(false))
        };
        self.0.iter().any(|pattern| {
            names(pattern, path) && !start.is_some_and(|start| names(pattern, start))
        })
    }
}

/// The package list for the settings in `dir`: the nearest one above, for the package that holds it.
pub(super) fn packages_of(dir: &Path) -> Option<List> {
    let top = git::repository(dir).ok()?;
    let above = || dir.ancestors().take_while(|dir| dir.starts_with(&top));
    let app = above().find(|dir| there(&dir.join("pubspec.yaml")))?;
    above().find(|dir| there(&dir.join(CONFIG)))?;
    List::read(app, &top).ok()
}

/// The path from `dir`, or none when it lies elsewhere.
fn inside<'a>(dir: &str, path: &'a str) -> Option<&'a str> {
    if dir.is_empty() {
        return Some(path);
    }
    let rest = path.strip_prefix(dir)?;
    if rest.is_empty() {
        Some(rest)
    } else {
        rest.strip_prefix('/')
    }
}

fn folders(path: &str) -> impl Iterator<Item = &str> {
    Path::new(path).ancestors().filter_map(Path::to_str)
}

impl<'a> Excluded<'a> {
    pub(crate) fn new(root: &'a Path) -> Self {
        Self {
            root,
            known: RefCell::default(),
        }
    }

    fn at(&self, dir: &str) -> Option<std::rc::Rc<Patterns>> {
        if let Some(known) = self.known.borrow().get(dir) {
            return known.clone();
        }
        let path: PathBuf = self.root.join(dir).join(OPTIONS);
        let found = there(&path).then(|| std::rc::Rc::new(Patterns::read(self.root, &path)));
        self.known
            .borrow_mut()
            .insert(dir.to_owned(), found.clone());
        found
    }

    fn nearest<'b>(&self, folder: &'b str) -> Option<&'b str> {
        folders(folder).find(|dir| self.at(dir).is_some())
    }

    fn by(&self, dir: &str, start: &str, path: &str) -> bool {
        let Some((patterns, path)) = self.at(dir).zip(inside(dir, path)) else {
            return false;
        };
        patterns.leaves_out(inside(dir, start), path)
    }

    /// True when the analyzer finds nothing of the package in `folder` from the start above it.
    pub(crate) fn hides_package(&self, start: &str, folder: &str) -> bool {
        let probe = format!("{folder}/_");
        let above = folders(folder).skip(1);
        let mut between: BTreeSet<&str> = above
            .take_while(|dir| inside(start, dir).is_some())
            .collect();
        between.extend(self.nearest(start));
        between.iter().any(|dir| self.by(dir, start, &probe))
    }

    /// True when the settings that count for the file leave it out, also from the start nearest to it.
    pub(crate) fn hides_file(&self, start: &str, file: &str) -> bool {
        let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
        let own = self.nearest(folder);
        // Dart takes the exclude list of the workspace root too.
        let is_shared = |dir: &&str| there(&self.root.join(dir).join(CONFIG));
        let holder = folders(start).find(is_shared);
        let holder = holder.and_then(|holder| self.nearest(holder));
        own.into_iter()
            .chain(holder)
            .any(|dir| self.by(dir, start, file))
    }
}

#[test]
fn a_pattern_means_the_same_as_for_dart() {
    for (pattern, path, want) in [
        ("packages/**", "packages/b/lib/a.dart", true),
        ("packages", "packages/b/lib/a.dart", true),
        ("packages/b/", "packages/b/lib/a.dart", true),
        ("./packages/**", "packages/b/lib/a.dart", false),
        ("packages/{b,c}/**", "packages/c/lib/a.dart", true),
        ("packages/{b,c}/**", "packages/d/lib/a.dart", false),
        ("**/z.dart", "z.dart", true),
        ("**/z.dart", "lib/z.dart", true),
        ("*.dart", "lib/z.dart", false),
        ("z.dart", "lib/z.dart", false),
        ("l[a-i]b/*", "lib/z.dart", true),
        ("l[!a]b/z.dart", "lib/z.dart", true),
        ("lib/?.dart", "lib/z.dart", true),
        ("lib/Z.dart", "lib/z.dart", false),
        ("l*", "lib/z.dart", true),
        ("lib/**.dart", "lib/src/z.dart", true),
        ("lib/z+dart", "lib/zzdart", false),
        ("lib/[z", "lib/z.dart", false),
        ("lib//z.dart", "lib/z.dart", true),
        ("lib///src//z.dart", "lib/src/z.dart", true),
        ("lib/**//z.dart", "lib/z.dart", true),
        ("lib//", "lib/z.dart", true),
        ("lib{/,//}z.dart", "lib/z.dart", true),
        ("lib/{a,//z.dart}", "lib/z.dart", false),
        ("lib/./z.dart", "lib/z.dart", false),
    ] {
        let patterns = Patterns(regex(pattern).into_iter().collect());
        assert_eq!(patterns.leaves_out(None, path), want, "{pattern} {path}");
    }
}
