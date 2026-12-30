use super::{Life, Record};
use crate::git::{self, GitError, ObjectGit, Side, Sides};
use crate::review::{Point, blocking_files};
use std::collections::BTreeSet;
use std::path::Path;

/// A line with fewer letters and digits, such as `return null;`, can stand in any text.
const OWN_WORDS: usize = 11;
/// So many lines together stand in no other text, however short they are.
const OWN_LINES: usize = 4;

type Line = Vec<u8>;

/// A changed file, with the lines that only one side has. A line without a word does not count.
struct Text {
    file: Sides,
    gone: BTreeSet<Line>,
    /// When the file has the same lines in another order or number, each two that follow each other only now.
    new: BTreeSet<Line>,
    order: BTreeSet<Line>,
    after: BTreeSet<Line>,
    bytes: Vec<u8>,
}

/// The rounds with an open must-fix point in a text that the change still has.
pub(super) fn rounds<'a>(
    root: &Path,
    objects: &ObjectGit,
    records: &'a [Record],
    start: &str,
    head: &str,
) -> Result<Vec<&'a Life>, GitError> {
    let mut change: Option<Vec<Text>> = None;
    let mut found = Vec::new();
    for record in records {
        for (at, life) in record.lives.iter().enumerate() {
            let open = life.blocking();
            let Some(round) = life.rounds.last().filter(|_| !open.is_empty()) else {
                continue;
            };
            // Git can have lost the commits of an old round.
            let Ok(files) = objects.sides_between(&round.start, &round.head) else {
                continue;
            };
            let change = match &mut change {
                Some(change) => change,
                None => change.insert(texts_of(root, objects.sides_between(start, head)?)?),
            };
            let later = record.lives.iter().skip(at + 1);
            let later = later.filter(|life| life.blocking().is_empty());
            let mut clean = Vec::new();
            for round in later.filter_map(|life| life.rounds.last()) {
                if let Ok(files) = objects.sides_between(&round.start, &round.head) {
                    clean.push(texts_of(root, files)?);
                }
            }
            for point in &open {
                if has_point(root, change, &files, &clean, point)? {
                    found.push(life);
                    break;
                }
            }
        }
    }
    Ok(found)
}

fn has_point(
    root: &Path,
    change: &[Text],
    files: &[Sides],
    clean: &[Vec<Text>],
    point: &Point,
) -> Result<bool, GitError> {
    let named = blocking_files(std::slice::from_ref(point));
    let is_named = |file: &&Sides| named.contains(git::plain_path(file.path.as_bytes()).as_str());
    let mut of_point: Vec<Sides> = files.iter().filter(is_named).cloned().collect();
    // Such a point can be in each file of the round.
    if of_point.is_empty() {
        of_point = files.to_vec();
    }
    let texts = texts_of(root, of_point)?;
    // The branch was begun again, and its last clean round showed all that is left.
    if clean
        .iter()
        .any(|read| texts.iter().all(|text| is_shown(change, text, read)))
    {
        return Ok(false);
    }
    let is_same =
        |text: &Text| same_file(change, text).is_some_and(|own| own.file.after == text.file.after);
    if texts.iter().any(is_same) {
        return Ok(true);
    }
    let lines: Vec<Line> = texts
        .iter()
        .flat_map(|text| named_lines(text, point))
        .collect();
    let left: Vec<&Line> = lines.iter().filter(|line| is_new(change, line)).collect();
    if !lines.is_empty() && left.is_empty() {
        return Ok(false);
    }
    Ok(left.into_iter().any(is_own) || texts.iter().any(|text| has_text(change, text)))
}

/// The change still has half of what the round brought, in whatever file, or still lacks half of what it took out.
fn has_text(change: &[Text], text: &Text) -> bool {
    let is_most = |lines: &BTreeSet<Line>, is_there: &dyn Fn(&Line) -> bool| {
        let left: Vec<&Line> = lines.iter().filter(|line| is_there(line)).collect();
        left.len() * 2 >= lines.len() && (left.len() >= OWN_LINES || left.into_iter().any(is_own))
    };
    is_most(&text.new, &|line| is_new(change, line))
        || same_file(change, text).is_some_and(|own| {
            is_most(&text.gone, &|line| own.gone.contains(line))
                || [
                    (&text.new, &(&own.new | &own.order)),
                    (&text.gone, &own.gone),
                ]
                .iter()
                .any(|(lines, now)| !lines.is_empty() && lines.is_subset(now))
        })
}

/// This clean round showed each line of the text that is left in the change, or its own file has that line no more.
fn is_shown(change: &[Text], text: &Text, read: &[Text]) -> bool {
    let (own, later) = (same_file(change, text), same_file(read, text));
    if text.new.is_empty() && text.gone.is_empty() {
        return own
            .zip(later)
            .is_some_and(|(own, later)| own.file.after == later.file.after);
    }
    let is_over = |line: &Line, is_there: bool| {
        later.is_some_and(|later| later.after.contains(line) != is_there)
    };
    let mut new = text.new.iter().filter(|line| is_new(change, line));
    let is_gone = |line: &&Line| own.is_some_and(|own| own.gone.contains(*line));
    let mut gone = text.gone.iter().filter(is_gone);
    new.all(|line| is_new(read, line) || is_over(line, true))
        && gone.all(|line| read.iter().any(|read| read.gone.contains(line)) || is_over(line, false))
}

fn same_file<'t>(texts: &'t [Text], text: &Text) -> Option<&'t Text> {
    texts.iter().find(|own| own.file.path == text.file.path)
}

fn is_new(change: &[Text], line: &Line) -> bool {
    change
        .iter()
        .any(|text| text.new.contains(line) || text.order.contains(line))
}

fn is_own(line: &Line) -> bool {
    line.iter().filter(|byte| is_word(byte)).count() >= OWN_WORDS
}

/// The lines of the round in this file that the point names.
fn named_lines(text: &Text, point: &Point) -> Vec<Line> {
    let path = git::plain_path(text.file.path.as_bytes());
    let finding = &point.finding;
    let places = std::iter::once(finding.place()).chain(finding.other_places());
    let numbers = places
        .filter(|place| place.file() == path)
        .filter_map(|place| usize::try_from(place.line()?.get()).ok()?.checked_sub(1));
    let rows: Vec<&[u8]> = text.bytes.split(|byte| *byte == b'\n').collect();
    let named = numbers.filter_map(|at| line(rows.get(at)?));
    named.filter(|line| text.new.contains(line)).collect()
}

fn texts_of(root: &Path, files: Vec<Sides>) -> Result<Vec<Text>, GitError> {
    let sides = files.iter().flat_map(|file| [&file.before, &file.after]);
    let sides: Vec<Option<&str>> = sides.map(Side::file).collect();
    let ids: Vec<&str> = sides.iter().flatten().copied().collect();
    let mut found = git::blobs(root, &ids)?.into_iter();
    let bytes = sides.iter().map(|side| side.and_then(|_| found.next()));
    let bytes: Vec<Vec<u8>> = bytes.map(Option::unwrap_or_default).collect();
    let (pairs, _) = bytes.as_chunks::<2>();
    let pairs = pairs.to_vec();
    let of_file = |(file, [before, after]): (Sides, [Vec<u8>; 2])| {
        let lines = |bytes: &[u8]| -> Vec<Line> {
            bytes
                .split(|byte| *byte == b'\n')
                .filter_map(line)
                .collect()
        };
        let two = |lines: &[Line]| -> BTreeSet<Line> {
            lines.windows(2).map(|two| two.join(&b'\n')).collect()
        };
        let (old, now) = (lines(&before), lines(&after));
        let now_two = two(&now);
        let order = &now_two - &two(&old);
        let (old, now): (BTreeSet<Line>, BTreeSet<Line>) =
            (old.into_iter().collect(), now.into_iter().collect());
        let (gone, new) = (&old - &now, &now - &old);
        let is_order = gone.is_empty() && new.is_empty();
        Text {
            file,
            gone,
            new: if is_order { order.clone() } else { new },
            order,
            after: &now | &now_two,
            bytes: after,
        }
    };
    Ok(files.into_iter().zip(pairs).map(of_file).collect())
}

/// The line without the space around it, when it has a word.
fn line(row: &[u8]) -> Option<Line> {
    row.iter().any(is_word).then(|| row.trim_ascii().to_owned())
}

fn is_word(byte: &u8) -> bool {
    byte.is_ascii_alphanumeric() || !byte.is_ascii()
}
