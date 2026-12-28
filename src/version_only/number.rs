use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u64),
    Text(String),
}

/// `x.y.z` with an optional pre-release. The order is that of the version, not of its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    core: [u64; 3],
    /// The numbers behind the third one, as in a Python lock file.
    more: Vec<u64>,
    pre: Vec<Part>,
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let is_release = |version: &Version| version.pre.is_empty();
        let by_core = self.core.cmp(&other.core);
        by_core
            .then_with(|| self.more.cmp(&other.more))
            .then(is_release(self).cmp(&is_release(other)))
            .then_with(|| self.pre.cmp(&other.pre))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn number(text: &str) -> Option<u64> {
    let is_plain = text.bytes().all(|byte| byte.is_ascii_digit());
    let has_zero = text.len() > 1 && text.starts_with('0');
    (is_plain && !has_zero).then(|| text.parse().ok()).flatten()
}

fn is_word(text: &str) -> bool {
    let is_sign = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    !text.is_empty() && text.bytes().all(is_sign)
}

fn pre_release(text: &str) -> Option<Vec<Part>> {
    let part = |part: &str| {
        if !is_word(part) {
            return None;
        }
        if part.bytes().all(|byte| byte.is_ascii_digit()) {
            return number(part).map(Part::Number);
        }
        Some(Part::Text(part.to_owned()))
    };
    text.split('.').map(part).collect()
}

impl Version {
    pub fn is_release(&self) -> bool {
        self.pre.is_empty()
    }

    /// The part that stays while a version moves inside the sign `^`, by the rule of Dart.
    pub(crate) fn stays_in_caret(&self) -> [u64; 2] {
        let [major, minor, _] = self.core;
        [major, if major == 0 { minor } else { 0 }]
    }

    pub fn read(text: &str) -> Option<Self> {
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) => (core, pre_release(pre)?),
            None => (text, Vec::new()),
        };
        let core: Vec<u64> = core.split('.').map(number).collect::<Option<_>>()?;
        Some(Version {
            core: core.try_into().ok()?,
            more: Vec::new(),
            pre,
        })
    }
}

/// A version of a lock file. A build number after `+` has no order, and a version of one or two
/// numbers has zeros behind them. One of Python can have more than three.
pub(super) fn locked(text: &str) -> Option<Version> {
    let (version, build) = text.split_once('+').unwrap_or((text, "0"));
    if !build.split('.').all(is_word) {
        return None;
    }
    Version::read(version).or_else(|| {
        let mut core = version.split('.').map(number).collect::<Option<Vec<_>>>()?;
        core.resize(core.len().max(3), 0);
        let mut more = core.split_off(3);
        while more.last() == Some(&0) {
            more.pop();
        }
        Some(Version {
            core: core.try_into().ok()?,
            more,
            pre: Vec::new(),
        })
    })
}

/// Refuses each version of a lock that is not higher.
pub(super) fn climbs(old: &str, new: &str) -> Result<(), String> {
    let read = |text: &str| {
        locked(text)
            .ok_or_else(|| format!("has the version {text}, which the program cannot order"))
    };
    if read(new)? <= read(old)? {
        return Err(format!("does not move to a higher version, {old} to {new}"));
    }
    Ok(())
}

/// The sign in front of a version, and the version.
pub(crate) fn split<'a>(text: &'a str, signs: &[&'a str]) -> (&'a str, &'a str) {
    let found = signs.iter().find_map(|sign| {
        let rest = text.strip_prefix(sign)?;
        Some((*sign, rest))
    });
    found.unwrap_or(("", text))
}

/// Refuses each change of a version value but a higher version with the same sign.
pub(super) fn rises(old: &str, new: &str, signs: &[&str]) -> Result<(), String> {
    let (old_sign, old_text) = split(old, signs);
    let (new_sign, new_text) = split(new, signs);
    let read = |value: &str, text: &str| {
        Version::read(text).ok_or_else(|| {
            format!("changes the value {value}, which is no plain version of three numbers")
        })
    };
    let (from, to) = (read(old, old_text)?, read(new, new_text)?);
    if old_sign != new_sign {
        return Err(format!("changes the sign of the version, {old} to {new}"));
    }
    if from.pre.is_empty() && !to.pre.is_empty() {
        return Err(format!("moves to a pre-release, {old} to {new}"));
    }
    if to <= from {
        return Err(format!("does not move to a higher version, {old} to {new}"));
    }
    Ok(())
}

/// A release of Python, which can have more or fewer numbers than three.
fn release(text: &str) -> Option<Version> {
    let is_plain = text.split('.').all(|part| number(part).is_some());
    is_plain.then(|| locked(text)).flatten()
}

/// If the text is a version that `rises_in_python` can order.
pub(super) fn is_of_python(text: &str) -> bool {
    Version::read(text).is_some() || release(text).is_some()
}

/// As `rises` for the versions of one Python requirement. Beside the one that moves, each other
/// bound stays, and the new version is below the upper one.
pub(super) fn rises_in_python(old: &str, new: &str, signs: &[&str]) -> Result<(), String> {
    let (was, is): (Vec<&str>, Vec<&str>) = (old.split(',').collect(), new.split(',').collect());
    let mut moved = was.iter().zip(&is).filter(|(was, is)| was != is);
    let (Some((from, to)), None, true) = (moved.next(), moved.next(), was.len() == is.len()) else {
        return Err(format!("changes more than one version, {old} to {new}"));
    };
    let ((sign, low), (new_sign, high)) = (split(from, signs), split(to, signs));
    let (Some(before), Some(after)) = (release(low), release(high)) else {
        // A pre-release has its order with three numbers only.
        return if was.len() == 1 {
            rises(old, new, signs)
        } else {
            Err(format!(
                "changes the range {old}, which the program cannot order"
            ))
        };
    };
    if sign != new_sign {
        return Err(format!("changes the sign of the version, {old} to {new}"));
    }
    // `~=2.0` allows 2.9, and `~=2.0.0` does not.
    if sign == "~=" && low.split('.').count() != high.split('.').count() {
        return Err(format!("changes how many numbers {old} has, to {new}"));
    }
    if after <= before {
        return Err(format!("does not move to a higher version, {old} to {new}"));
    }
    for bound in is.iter().filter(|bound| *bound != to) {
        let (sign, edge) = split(bound, &["<=", "<", "!="]);
        let edge = release(edge)
            .ok_or_else(|| format!("has the bound {bound}, which the program cannot order"))?;
        let is_inside = match sign {
            "<" => after < edge,
            "<=" => after <= edge,
            "!=" => after != edge,
            _ => false,
        };
        if !is_inside {
            return Err(format!("moves out of the bound {bound}, {old} to {new}"));
        }
    }
    Ok(())
}

pub(crate) const SIGNS: [&str; 3] = ["^", "~", ">="];

#[derive(PartialEq)]
enum Bound {
    From(Version),
    After(Version),
    Below(Version),
    UpTo(Version),
}

impl Bound {
    fn holds(&self, version: &Version) -> bool {
        match self {
            Bound::From(edge) => version >= edge,
            Bound::After(edge) => version > edge,
            Bound::Below(edge) => version < edge,
            Bound::UpTo(edge) => version <= edge,
        }
    }

    fn edge(&self) -> &Version {
        let (Bound::From(edge) | Bound::After(edge) | Bound::Below(edge) | Bound::UpTo(edge)) =
            self;
        edge
    }
}

fn plain(core: [u64; 3]) -> Version {
    Version {
        core,
        more: Vec::new(),
        pre: Vec::new(),
    }
}

/// The lowest pre-release, so that no pre-release of the first version outside is inside.
fn lowest(core: [u64; 3]) -> Version {
    Version {
        core,
        more: Vec::new(),
        pre: vec![Part::Number(0)],
    }
}

/// A version of a range, where the last parts can be missing or a star.
struct Partial {
    known: Vec<u64>,
    pre: Vec<Part>,
}

impl Partial {
    fn read(text: &str) -> Option<Self> {
        let text = text.strip_prefix('v').unwrap_or(text);
        if let Some(full) = Version::read(text) {
            return Some(Partial {
                known: full.core.to_vec(),
                pre: full.pre,
            });
        }
        let is_open = |part: &&str| matches!(*part, "x" | "X" | "*");
        let parts: Vec<&str> = text.split('.').collect();
        let count = parts.iter().take_while(|part| !is_open(part)).count();
        if parts.len() > 3 || parts.iter().skip(count).any(|part| !is_open(part)) {
            return None;
        }
        let known: Vec<u64> = parts
            .into_iter()
            .take(count)
            .map(number)
            .collect::<Option<_>>()?;
        (known.len() < 3).then_some(Partial {
            known,
            pre: Vec::new(),
        })
    }

    fn at(&self, place: usize) -> u64 {
        self.known.get(place).copied().unwrap_or(0)
    }

    fn low(&self) -> Version {
        Version {
            core: [self.at(0), self.at(1), self.at(2)],
            more: Vec::new(),
            pre: self.pre.clone(),
        }
    }

    /// The first version above all that share the first `count` parts.
    fn next(&self, count: usize) -> Option<Version> {
        let core = match count {
            1 => [self.at(0).checked_add(1)?, 0, 0],
            2 => [self.at(0), self.at(1).checked_add(1)?, 0],
            _ => [self.at(0), self.at(1), self.at(2).checked_add(1)?],
        };
        Some(lowest(core))
    }

    fn is_full(&self) -> bool {
        self.known.len() == 3
    }
}

fn bounds(sign: &str, part: &Partial) -> Option<Vec<Bound>> {
    let known = part.known.len();
    if known == 0 {
        return matches!(sign, "" | "=" | "^" | "~" | "~>" | ">=" | "<=").then(Vec::new);
    }
    let low = part.low();
    Some(match sign {
        "" | "=" if part.is_full() => vec![Bound::From(low.clone()), Bound::UpTo(low)],
        "" | "=" => vec![Bound::From(low), Bound::Below(part.next(known)?)],
        "^" => {
            let first = part.known.iter().position(|number| *number > 0);
            let count = first.map_or(known, |place| place + 1);
            vec![Bound::From(low), Bound::Below(part.next(count)?)]
        }
        "~" | "~>" => vec![Bound::From(low), Bound::Below(part.next(known.min(2))?)],
        ">=" => vec![Bound::From(low)],
        "<" if part.is_full() => vec![Bound::Below(low)],
        "<" => vec![Bound::Below(lowest(low.core))],
        ">" if part.is_full() => vec![Bound::After(low)],
        ">" => vec![Bound::From(plain(part.next(known)?.core))],
        "<=" if part.is_full() => vec![Bound::UpTo(low)],
        "<=" => vec![Bound::Below(part.next(known)?)],
        _ => return None,
    })
}

fn one_range(text: &str) -> Option<Vec<Bound>> {
    if let Some((from, to)) = text.split_once(" - ") {
        let mut found = bounds(">=", &Partial::read(from.trim())?)?;
        found.extend(bounds("<=", &Partial::read(to.trim())?)?);
        return Some(found);
    }
    let mut found = Vec::new();
    let mut waiting = "";
    for word in text.split_whitespace() {
        let (sign, rest) = split(word, &["~>", ">=", "<=", "^", "~", ">", "<", "="]);
        if !waiting.is_empty() && !sign.is_empty() {
            return None;
        }
        let sign = if waiting.is_empty() { sign } else { waiting };
        waiting = "";
        if rest.is_empty() {
            waiting = sign;
        } else {
            found.extend(bounds(sign, &Partial::read(rest)?)?);
        }
    }
    waiting.is_empty().then_some(found)
}

/// If two texts of one range without `||` hold the same versions by their bounds.
pub(super) fn same_range(one: &str, other: &str) -> bool {
    one_range(one).is_some_and(|one| one_range(other) == Some(one))
}

/// Whether it is sure that no version is in both ranges.
pub(super) fn are_apart(one: &str, other: &str) -> bool {
    let sets = |range: &str| -> Option<Vec<Vec<Bound>>> {
        let sets = range.split("||").map(one_range);
        sets.collect()
    };
    let (Some(one), Some(other)) = (sets(one), sets(other)) else {
        return false;
    };
    let ends_before = |high: &Bound, low: &Bound| match (high, low) {
        (Bound::UpTo(high), Bound::From(low)) => high < low,
        (Bound::UpTo(high) | Bound::Below(high), Bound::After(low))
        | (Bound::Below(high), Bound::From(low)) => high <= low,
        _ => false,
    };
    let is_below = |one: &[Bound], other: &[Bound]| {
        let ends = |high| other.iter().any(|low| ends_before(high, low));
        one.iter().any(ends)
    };
    one.iter().all(|one| {
        let is_apart = |other: &Vec<Bound>| is_below(one, other) || is_below(other, one);
        other.iter().all(is_apart)
    })
}

/// If the version is in the range of npm, or none for a range that is not understood. A
/// pre-release is inside only when the range names one of the same three numbers.
pub fn fits(range: &str, version: &Version) -> Option<bool> {
    let sets: Vec<Vec<Bound>> = range.split("||").map(one_range).collect::<Option<_>>()?;
    Some(sets.iter().any(|set| {
        let is_named = version.pre.is_empty()
            || set.iter().any(|bound| {
                let edge = bound.edge();
                !edge.pre.is_empty() && edge.core == version.core
            });
        is_named && set.iter().all(|bound| bound.holds(version))
    }))
}
