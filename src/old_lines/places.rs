//! Where a line of the present file stood on the base commit.
use crate::git;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::rc::Rc;

/// Both texts of a file. A line that stands one time on each side is an anchor: it is known which
/// line it was, as long as it is not in a block that is known to be another one. The lines that
/// follow it on both sides, up or down, are known by their distance.
pub(crate) struct Places {
    base: Vec<String>,
    head: Vec<String>,
    added: BTreeSet<u32>,
    anchors: BTreeMap<usize, usize>,
    /// The lines of now that stand one time on each side, in another block than before.
    apart: BTreeSet<usize>,
    known: BTreeMap<usize, Known>,
    taken: BTreeSet<usize>,
    /// The answer for all lines of one text between the same two anchors. A file can have thousands
    /// of such lines, and each answer reads all of them.
    alike: RefCell<BTreeMap<Alike, Rc<[u32]>>>,
}

/// The text, and where the lines between the two anchors start and end, now and on the base commit.
type Alike = (String, [usize; 4]);

fn only_ones(lines: &[String]) -> BTreeMap<&str, usize> {
    let mut found: BTreeMap<&str, Option<usize>> = BTreeMap::new();
    for (index, line) in lines.iter().enumerate() {
        let place = found.entry(line).or_insert(Some(index));
        if *place != Some(index) {
            *place = None;
        }
    }
    let ones = found.into_iter();
    ones.filter_map(|(line, place)| Some((line, place?)))
        .collect()
}

/// For each line the nearest one above it with a smaller indent, which begins its block.
fn starts(lines: &[String]) -> Vec<Option<usize>> {
    let mut open: Vec<(usize, usize)> = Vec::new();
    let one = |(index, line): (usize, &String)| {
        let indent = line.len() - line.trim_start().len();
        if indent == line.len() {
            return open.last().map(|(_, index)| *index);
        }
        while open.last().is_some_and(|(other, _)| *other >= indent) {
            open.pop();
        }
        let start = open.last().map(|(_, index)| *index);
        open.push((indent, index));
        start
    };
    lines.iter().enumerate().map(one).collect()
}

/// The anchors in another block than before. A block is known by the nearest line above it that
/// begins it or a block around it, and that is an anchor too.
fn moved(base: &[String], head: &[String], anchors: &BTreeMap<usize, usize>) -> BTreeSet<usize> {
    let (was, now) = (starts(base), starts(head));
    let kept: BTreeSet<usize> = anchors.values().copied().collect();
    let block = |all: &[Option<usize>], line: usize, is_known: &dyn Fn(&usize) -> bool| {
        let above = |line: &usize| all.get(*line).copied().flatten();
        std::iter::successors(above(&line), above).find(is_known)
    };
    let is_other = |(head, base): (&usize, &usize)| {
        let now = block(&now, *head, &|line| anchors.contains_key(line));
        let was = block(&was, *base, &|line| kept.contains(line));
        now.and_then(|line| anchors.get(&line).copied()) != was
    };
    let all = anchors.iter().filter(|(h, b)| is_other((h, b)));
    all.map(|(head, _)| *head).collect()
}

/// The lines of the base commit that a line of now reaches from its anchors.
#[derive(Default)]
struct Known {
    lines: BTreeSet<usize>,
    /// If no other line of now is as near to one of them.
    has_own: bool,
}

/// A line of now, one of the base commit and their distance to the anchor that joins them.
type Claim = (usize, usize, usize);

impl Places {
    pub(crate) fn new(base: &str, head: &str) -> Places {
        let added = git::inserted_lines(base, head);
        let (base, head) = (git::text_lines(base), git::text_lines(head));
        let was = only_ones(&base);
        let mut anchors: BTreeMap<usize, usize> = only_ones(&head)
            .into_iter()
            .filter_map(|(line, index)| Some((index, *was.get(line)?)))
            .collect();
        let apart = moved(&base, &head, &anchors);
        anchors.retain(|head, _| !apart.contains(head));
        let mut places = Places {
            base,
            head,
            added,
            anchors,
            apart,
            known: BTreeMap::new(),
            taken: BTreeSet::new(),
            alike: RefCell::default(),
        };
        places.settle();
        places
    }

    fn is_same(&self, head: usize, base: usize) -> bool {
        let line = self.head.get(head);
        line.is_some() && line == self.base.get(base)
    }

    /// If it is not known yet which line of the base commit this one was.
    fn is_open(&self, head: usize) -> bool {
        !self.anchors.contains_key(&head) && !self.apart.contains(&head)
    }

    /// The lines that follow each anchor, and the start and the end of the file, on both sides.
    fn claims(&self) -> Vec<Claim> {
        let mut all = Vec::new();
        let starts = std::iter::once((0, 0)).chain(self.anchors.iter().map(|(h, b)| (*h, *b)));
        for (head, base) in starts {
            let run = (0..).map(|by| (head + by, base + by, by));
            all.extend(run.take_while(|(head, base, by)| {
                self.is_same(*head, *base) && (*by == 0 || self.is_open(*head))
            }));
        }
        let ends = std::iter::once((self.head.len(), self.base.len()))
            .chain(self.anchors.iter().map(|(h, b)| (*h, *b)));
        for (head, base) in ends {
            let run =
                (1..).map_while(|by| Some((head.checked_sub(by)?, base.checked_sub(by)?, by)));
            all.extend(
                run.take_while(|(head, base, _)| self.is_same(*head, *base) && self.is_open(*head)),
            );
        }
        all
    }

    /// Gives each line of the base commit to the line of now that is nearest to its anchor.
    fn settle(&mut self) {
        let mut nearest: BTreeMap<usize, (usize, BTreeSet<usize>)> = BTreeMap::new();
        for (head, base, by) in self.claims() {
            let (held, heads) = nearest.entry(base).or_insert((by, BTreeSet::new()));
            if by < *held {
                *held = by;
                heads.clear();
            }
            if by == *held {
                heads.insert(head);
            }
        }
        for (base, (_, heads)) in nearest {
            self.taken.insert(base);
            for head in &heads {
                let known = self.known.entry(*head).or_default();
                known.lines.insert(base);
                known.has_own |= heads.len() == 1;
            }
        }
    }

    /// The lines of the base commit that this line can be, or none for a line that the change
    /// added. More than one means that nobody can tell, such as in a row of equal blocks of which
    /// one went. Lines with the same answer share it.
    pub(crate) fn of(&self, line: u32) -> Rc<[u32]> {
        let index = usize::try_from(line).unwrap_or(usize::MAX).wrapping_sub(1);
        let number = |index: usize| u32::try_from(index + 1).unwrap_or(u32::MAX);
        if let Some(known) = self.known.get(&index) {
            let all = known.lines.iter().filter(|_| known.has_own);
            return all.copied().map(number).collect();
        }
        if self.added.contains(&line) || self.apart.contains(&index) {
            return Rc::default();
        }
        let (now, before) = self.around(index);
        let Some(text) = self.head.get(index) else {
            return Rc::default();
        };
        let key = (text.clone(), [now.start, now.end, before.start, before.end]);
        let mut alike = self.alike.borrow_mut();
        let answer = alike
            .entry(key)
            .or_insert_with(|| self.between(text, now, before).into());
        Rc::clone(answer)
    }

    fn between(&self, text: &String, now: Range<usize>, before: Range<usize>) -> Vec<u32> {
        let number = |index: usize| u32::try_from(index + 1).unwrap_or(u32::MAX);
        let is_free =
            |place: &usize| !self.taken.contains(place) && self.base.get(*place) == Some(text);
        let can_be: Vec<usize> = before.filter(is_free).collect();
        let is_open =
            |place: &usize| !self.known.contains_key(place) && self.head.get(*place) == Some(text);
        if now.filter(is_open).count() > can_be.len() {
            return Vec::new();
        }
        can_be.into_iter().map(number).collect()
    }

    /// The lines between the two nearest anchors, now and on the base commit.
    fn around(&self, index: usize) -> (Range<usize>, Range<usize>) {
        let all = (0..self.head.len(), 0..self.base.len());
        let above = self.anchors.range(..index).next_back();
        let below = self.anchors.range(index..).next();
        let (head_from, from) = above.map_or((0, 0), |(head, base)| (*head, *base));
        let (head_to, to) = below.map_or((all.0.end, all.1.end), |(head, base)| (*head, *base));
        if from <= to {
            (head_from..head_to, from..to)
        } else {
            all
        }
    }
}
