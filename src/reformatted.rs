//! A line that only the format changed is no added line, so a reformat of old code owes nothing.

use crate::check;
use crate::git::{self, Added, AddedLine};
use crate::rules;
use crate::tsc;
use crate::work::{self, CheckError, TempFolder, Tool, io};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub(crate) type Texts = BTreeMap<String, Vec<u8>>;

/// Formats copies until the tool changes nothing more, because its second pass can give another text.
/// Also gives what the tool said about a failure.
pub(crate) fn formatted(bun: &Tool, texts: &Texts) -> Result<(Texts, Vec<String>), CheckError> {
    const PASSES: usize = 4;
    let (mut tidy, mut heard) = pass(bun, texts)?;
    let mut moving: Texts = changed(texts, &tidy);
    for _ in 1..PASSES {
        if moving.is_empty() {
            return Ok((tidy, heard));
        }
        let (next, _) = pass(bun, &moving)?;
        moving = changed(&moving, &next);
        tidy.extend(next);
    }
    heard.extend(moving.keys().map(|file| {
        format!("{file}: the format tool gives another text at each run, so no text of it passes check. Write the part that moves in another way")
    }));
    Ok((tidy, heard))
}

fn changed(old: &Texts, new: &Texts) -> Texts {
    let is_other = |(file, text): &(&String, &Vec<u8>)| old.get(*file) != Some(*text);
    let moved = new.iter().filter(is_other);
    moved
        .map(|(file, text)| (file.clone(), text.clone()))
        .collect()
}

fn pass(bun: &Tool, texts: &Texts) -> Result<(Texts, Vec<String>), CheckError> {
    const AT_ONCE: usize = 1000;
    let mut heard = Vec::new();
    if texts.is_empty() {
        return Ok((Texts::new(), heard));
    }
    let copies = TempFolder::create("hard-eng-format")?;
    for (file, text) in texts {
        let copy = copies.path().join(file);
        if let Some(folder) = copy.parent() {
            fs::create_dir_all(folder).map_err(io)?;
        }
        fs::write(copy, text).map_err(io)?;
    }
    let files: Vec<String> = texts.keys().cloned().collect();
    for part in files.chunks(AT_ONCE) {
        let mut command = work::tool_command(&bun.path()?, copies.path());
        command.args(check::format_args("--write", part));
        let output = crate::booking::output(&mut command, std::process::Stdio::null())
            .map_err(work::bun_error)?;
        if !output.status.success() {
            let said = check::escaped_output(&[output.stdout, output.stderr].concat());
            heard.extend(said.lines().map(str::to_owned));
            heard.push("The format tool cannot read each file, see above.".into());
        }
    }
    let new = files.iter().map(|file| {
        let text = fs::read(copies.path().join(file)).map_err(io)?;
        Ok((file.clone(), text))
    });
    Ok((new.collect::<Result<_, CheckError>>()?, heard))
}

/// A changed script file: its base, its base as the format tool writes it, and its head.
pub(crate) struct Sides {
    base: String,
    pub(crate) tidy: String,
    head: String,
}

impl Sides {
    /// The head is closer to the formatted base than to the base, so it holds the format.
    fn is_reformat(&self) -> bool {
        let added = |base: &str| git::inserted_lines(base, &self.head).len();
        added(&self.tidy) < added(&self.base)
    }

    /// Byte for byte, so rewritten line ends count and an unreadable base never matches.
    pub(crate) fn is_format_only(&self) -> bool {
        self.head == self.tidy && self.head != self.base
    }

    /// For each line text, the diff with the formatted base decides when it has not more lines.
    fn real(&self, added: &[&AddedLine]) -> Vec<AddedLine> {
        let head = self.head.replace("\r\n", "\n");
        let head: Vec<&str> = head.split('\n').collect();
        let mut tidy: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
        for number in git::inserted_lines(&self.tidy, &self.head) {
            let at = usize::try_from(number).unwrap_or(usize::MAX);
            if let Some(text) = head.get(at.saturating_sub(1)) {
                tidy.entry(text).or_default().push(number);
            }
        }
        let mut raw: BTreeMap<&str, Vec<&AddedLine>> = BTreeMap::new();
        for line in added {
            raw.entry(&line.text).or_default().push(line);
        }
        let mut real = Vec::new();
        for (text, lines) in raw {
            let path = lines.first().map_or("", |line| line.path.as_str());
            let numbers = tidy.remove(text).unwrap_or_default();
            if numbers.len() > lines.len() {
                real.extend(lines.into_iter().cloned());
                continue;
            }
            real.extend(numbers.into_iter().map(|line| AddedLine {
                path: path.to_owned(),
                line,
                text: text.to_owned(),
            }));
        }
        real.sort_by_key(|line| line.line);
        real
    }
}

/// The added lines of a run without those that only the format changed, and the files that had one.
pub(crate) struct Narrowed {
    pub(crate) added: Added,
    pub(crate) files: BTreeMap<String, Rc<Sides>>,
}

pub(crate) struct Reformatted<'a> {
    root: PathBuf,
    base: String,
    bun: &'a Tool,
    /// `None` stands for a file that the format tool cannot speak for.
    known: RefCell<BTreeMap<String, Option<Rc<Sides>>>>,
}

impl<'a> Reformatted<'a> {
    pub(crate) fn new(root: &Path, base: &str, bun: &'a Tool) -> Self {
        Reformatted {
            root: root.to_owned(),
            base: base.to_owned(),
            bun,
            known: RefCell::default(),
        }
    }

    /// The format tool starts one time for all unseen files, and not at all for none.
    pub(crate) fn sides(
        &self,
        wanted: &BTreeSet<&str>,
    ) -> Result<BTreeMap<String, Rc<Sides>>, CheckError> {
        let new: BTreeSet<&str> = {
            let known = self.known.borrow();
            let is_new = |file: &&str| tsc::is_source(file) && !known.contains_key(*file);
            wanted.iter().copied().filter(is_new).collect()
        };
        if !new.is_empty() {
            let found = self.read(&new)?;
            let mut known = self.known.borrow_mut();
            for file in new {
                known.insert(file.to_owned(), None);
            }
            known.extend(found.into_iter().map(|(file, one)| (file, Some(one))));
        }
        let known = self.known.borrow();
        let held = wanted
            .iter()
            .filter_map(|file| Some(((*file).to_owned(), known.get(*file)?.clone()?)));
        Ok(held.collect())
    }

    fn read(&self, wanted: &BTreeSet<&str>) -> Result<BTreeMap<String, Rc<Sides>>, CheckError> {
        let mut bases = Texts::new();
        let mut heads = BTreeMap::new();
        for (file, base) in git::modified_texts(&self.root, &self.base, wanted)? {
            let head = git::read_project_file(&self.root, &file);
            let Some(head) = head.and_then(|bytes| String::from_utf8(bytes).ok()) else {
                continue;
            };
            // A line end of its own gives the file other line numbers than Git counts.
            if !rules::has_own_line_ends(&base) && !rules::has_own_line_ends(&head) {
                heads.insert(file.clone(), head);
                bases.insert(file, base.into_bytes());
            }
        }
        // A file that the tool cannot read keeps its bytes, so each of its lines stays added.
        let (mut tidy, _) = formatted(self.bun, &bases)?;
        let mut found = BTreeMap::new();
        for (file, base) in bases {
            let texts = (
                String::from_utf8(base).ok(),
                tidy.remove(&file).map(String::from_utf8),
                heads.remove(&file),
            );
            if let (Some(base), Some(Ok(tidy)), Some(head)) = texts {
                let sides = Sides { base, tidy, head };
                found.insert(file, Rc::new(sides));
            }
        }
        Ok(found)
    }

    /// The formatted base text of each file that the change brought into the format.
    pub(crate) fn tidied(
        &self,
        wanted: &BTreeSet<&str>,
    ) -> Result<BTreeMap<String, String>, CheckError> {
        let mut files = self.sides(wanted)?;
        files.retain(|_, sides| sides.is_reformat());
        let one = |(file, sides): (String, Rc<Sides>)| (file, sides.tidy.clone());
        Ok(files.into_iter().map(one).collect())
    }

    /// `None` when no file of `wanted` holds the format of the tool.
    pub(crate) fn narrowed(
        &self,
        added: &Added,
        wanted: &BTreeSet<&str>,
    ) -> Result<Option<Narrowed>, CheckError> {
        let mut files = self.sides(wanted)?;
        files.retain(|_, sides| sides.is_reformat());
        if files.is_empty() {
            return Ok(None);
        }
        let mut lines = Vec::new();
        let mut reformatted: BTreeMap<&str, Vec<&AddedLine>> = BTreeMap::new();
        for line in &added.lines {
            if files.contains_key(&line.path) {
                reformatted.entry(&line.path).or_default().push(line);
            } else {
                lines.push(line.clone());
            }
        }
        for (file, added) in reformatted {
            if let Some(sides) = files.get(file) {
                lines.extend(sides.real(&added));
            }
        }
        let added = Added {
            lines,
            unknown: added.unknown.clone(),
        };
        Ok(Some(Narrowed { added, files }))
    }
}

#[test]
fn more_lines_against_the_formatted_base_than_git_adds_keep_each_added_line() {
    let sides = Sides {
        base: "a\n".into(),
        tidy: "b\n".into(),
        head: "x\nx\n".into(),
    };
    let line = |line| AddedLine {
        path: "a.ts".into(),
        line,
        text: "x".into(),
    };
    let lines = |added: &[&AddedLine]| -> Vec<u32> {
        sides.real(added).iter().map(|one| one.line).collect()
    };
    assert_eq!(lines(&[&line(2)]), [2]);
    assert_eq!(lines(&[&line(1), &line(2)]), [1, 2]);
}
