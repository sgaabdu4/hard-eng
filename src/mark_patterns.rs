//! Which patterns of the project's `.gitattributes` files give a mark, and whether such a pattern is narrow.
//! A pattern is narrow when a folder or a part of a file name, besides the ending, is left without its
//! wildcards and classes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

struct Line {
    pattern: String,
    glob: globset::GlobMatcher,
    words: Vec<String>,
}

pub(crate) struct Patterns {
    /// The project folder, and its folders up to the top of the repository.
    folders: Vec<PathBuf>,
    read: BTreeMap<PathBuf, Vec<Line>>,
    /// The macros of the top file that set each mark.
    macros: Vec<(String, String)>,
}

impl Patterns {
    /// `depth` counts the folders from the project folder up to the top of its repository.
    pub(crate) fn of(root: &Path, depth: usize, marks: &[&str]) -> Patterns {
        let place = root.canonicalize().unwrap_or_else(|_| root.to_owned());
        let folders: Vec<PathBuf> = place
            .ancestors()
            .take(depth + 1)
            .map(Path::to_owned)
            .collect();
        let top = folders.last().map(|top| text(top)).unwrap_or_default();
        let mut macros = Vec::new();
        for line in top.lines() {
            let Some(line) = line.trim_start().strip_prefix("[attr]") else {
                continue;
            };
            let mut words = line.split_whitespace();
            let name = words.next().unwrap_or_default();
            let words: Vec<_> = words.map(str::to_owned).collect();
            for mark in marks {
                if sets(&words, mark, &macros) {
                    macros.push((name.to_owned(), (*mark).to_owned()));
                }
            }
        }
        Patterns {
            folders,
            read: BTreeMap::new(),
            macros,
        }
    }

    /// False when lines of the project give `file` the mark, and each such line has a broad pattern. A mark that
    /// no line of the project gives is not judged here.
    pub(crate) fn allow(&mut self, file: &str, mark: &str) -> bool {
        let Some(project) = self.folders.first().cloned() else {
            return true;
        };
        let mut is_broad = false;
        // The folders of the file, down from the project folder, then those above it.
        let below = Path::new(file).ancestors().skip(1).map(|folder| {
            let rest = Path::new(file).strip_prefix(folder).unwrap_or(folder);
            let is_inner = !folder.as_os_str().is_empty();
            (project.join(folder), named(rest), String::new(), is_inner)
        });
        let above = self.folders.iter().skip(1).map(|folder| {
            let down = named(project.strip_prefix(folder).unwrap_or(folder));
            let path = format!("{down}/{file}");
            (folder.clone(), path, format!("{down}/"), false)
        });
        let places: Vec<_> = below.chain(above).collect();
        let ending = Path::new(file)
            .extension()
            .and_then(|ending| ending.to_str())
            .map_or_else(String::new, |ending| format!(".{ending}"));
        for (folder, path, down, is_inner) in places {
            let lines = self
                .read
                .entry(folder)
                .or_insert_with_key(|folder| lines(&text(folder)));
            let name = crate::work::base_name(&path);
            for line in lines.iter() {
                let asked = if line.pattern.contains('/') {
                    &path
                } else {
                    name
                };
                if !sets(&line.words, mark, &self.macros) || !line.glob.is_match(asked) {
                    continue;
                }
                // The folders that lead to the project folder name nothing within it.
                let own = line.pattern.trim_start_matches('/');
                let own = own.strip_prefix(&down).unwrap_or(own);
                // A folder's own file names that folder.
                if is_inner || is_narrow(own, &ending) {
                    return true;
                }
                is_broad = true;
            }
        }
        !is_broad
    }
}

/// The lines of the folder's `.gitattributes`. A line that is not UTF-8 names no file that is judged.
fn text(folder: &Path) -> String {
    let data = std::fs::read(folder.join(".gitattributes")).unwrap_or_default();
    let lines = data.split(|byte| *byte == b'\n');
    let lines: Vec<&str> = lines
        .filter_map(|line| std::str::from_utf8(line).ok())
        .collect();
    lines.join("\n")
}

fn named(path: &Path) -> String {
    path.to_str().unwrap_or_default().to_owned()
}

fn sets(words: &[String], mark: &str, macros: &[(String, String)]) -> bool {
    words.iter().any(|word| {
        let name = word.strip_suffix("=true").unwrap_or(word);
        name == mark || macros.iter().any(|(own, set)| own == name && set == mark)
    })
}

fn lines(text: &str) -> Vec<Line> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim_start();
            if line.starts_with('#') || line.starts_with("[attr]") {
                return None;
            }
            let (pattern, rest) = match line.strip_prefix('"') {
                Some(quoted) => quoted.split_once('"')?,
                None => line.split_once(char::is_whitespace)?,
            };
            // Each class becomes one sign, so the match takes at least what Git takes.
            let pattern = without_classes(pattern);
            let glob = pattern.trim_start_matches('/').replace('{', "[{]");
            let glob = globset::GlobBuilder::new(&glob)
                .literal_separator(true)
                .build()
                .ok()?
                .compile_matcher();
            let words = rest.split_whitespace().map(str::to_owned).collect();
            Some(Line {
                pattern,
                glob,
                words,
            })
        })
        .collect()
}

fn without_classes(pattern: &str) -> String {
    let mut plain = String::new();
    let mut signs = pattern.chars().peekable();
    while let Some(sign) = signs.next() {
        if sign != '[' {
            plain.push(sign);
            continue;
        }
        signs.next_if(|sign| matches!(sign, '!' | '^'));
        signs.next_if_eq(&']');
        while let Some(sign) = signs.next() {
            match sign {
                ']' => break,
                // A named class, as `[:lower:]`, ends with its own bracket.
                '[' if signs.next_if_eq(&':').is_some() => {
                    signs.find(|sign| *sign == ']');
                }
                _ => {}
            }
        }
        plain.push('?');
    }
    plain
}

/// `pattern` has no classes, and `ending` is the file's ending with its dot.
fn is_narrow(pattern: &str, ending: &str) -> bool {
    let has_text = |part: &str| part.chars().any(char::is_alphanumeric);
    let (folders, name) = pattern.rsplit_once('/').unwrap_or(("", pattern));
    if has_text(folders) {
        return true;
    }
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => has_text(stem),
        _ => name
            .split(['*', '?'])
            .any(|part| has_text(part) && !ending.contains(part)),
    }
}
