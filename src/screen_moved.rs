//! What is not the same on one screen of both apps, so that a person knows where to look first.
use std::collections::{BTreeMap, BTreeSet};

/// Each element that is shown, by its way: its box as `left,top,width,height`, a space, and the digest of its look.
pub(crate) type Shapes = BTreeMap<String, String>;

const SHOWN: usize = 5;

struct Shape<'a> {
    place: [i64; 2],
    size: [i64; 2],
    look: &'a str,
}

fn shape(text: &str) -> Option<Shape<'_>> {
    let (numbers, look) = text.split_once(' ')?;
    let mut numbers = numbers.split(',').map(str::parse);
    let mut next = || numbers.next()?.ok();
    Some(Shape {
        place: [next()?, next()?],
        size: [next()?, next()?],
        look,
    })
}

/// All that is not the same on this screen, for a comparison with another screen: each element of `changed_ways` with its box and its look in both apps.
pub(crate) fn changes_text(base: &Shapes, head: &Shapes) -> String {
    let (now, old) = changed_ways(base, head);
    let of = |shapes: &Shapes, ways: Vec<String>| -> Vec<String> {
        let line = |way: String| format!("{way} {}", shapes.get(&way).map_or("", String::as_str));
        ways.into_iter().map(line).collect()
    };
    format!("{:?}{:?}", of(head, now), of(base, old))
}

fn above(way: &str) -> &str {
    way.rsplit_once(" > ").map_or("", |(above, _)| above)
}

/// The tag of an element: the last step of its way without its number.
fn tag(way: &str) -> &str {
    let last = way.rsplit_once(" > ").map_or(way, |(_, last)| last);
    last.split_once(':').map_or(last, |(tag, _)| tag)
}

fn number(way: &str) -> usize {
    let digits = way
        .rsplit_once('(')
        .and_then(|(_, end)| end.strip_suffix(')'));
    digits.and_then(|digits| digits.parse().ok()).unwrap_or(0)
}

/// The elements of one app below the nearest listed element that holds them, in the order of the page.
fn children(shapes: &Shapes) -> BTreeMap<&str, Vec<&str>> {
    let mut all: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for way in shapes.keys() {
        let mut holder = above(way);
        while !holder.is_empty() && !shapes.contains_key(holder) {
            holder = above(holder);
        }
        all.entry(holder).or_default().push(way);
    }
    for ways in all.values_mut() {
        ways.sort_by_key(|way| (above(way), number(way)));
    }
    all
}

/// Most pairs of children that are compared with each other to find those that stayed.
const MOST_PAIRS: usize = 1_000_000;

struct Pairs<'a> {
    same: Vec<(&'a str, &'a str)>,
    gone: Vec<&'a str>,
    new: Vec<&'a str>,
}

impl<'a> Pairs<'a> {
    /// The children of one element at the base and at the head. Those with one tag and one look stay in their order; between them, those with one tag belong together.
    fn add(&mut self, old: &[&'a str], new: &[&'a str], is_equal: &impl Fn(&str, &str) -> bool) {
        let start = old.iter().zip(new).take_while(|(a, b)| is_equal(a, b));
        let start = start.count();
        let (first_old, old) = old.split_at(start);
        let (first_new, new) = new.split_at(start);
        self.same
            .extend(first_old.iter().copied().zip(first_new.iter().copied()));
        let ends = old.iter().rev().zip(new.iter().rev());
        let end = ends.take_while(|(a, b)| is_equal(a, b)).count();
        let (old, last_old) = old.split_at(old.len() - end);
        let (new, last_new) = new.split_at(new.len() - end);
        self.same
            .extend(last_old.iter().copied().zip(last_new.iter().copied()));
        if old.is_empty() || new.is_empty() || old.len() * new.len() > MOST_PAIRS {
            self.by_tag(old, new);
            return;
        }
        // The length of the longest common row from each pair of places on.
        let wide = new.len() + 1;
        let mut long = vec![0_u32; (old.len() + 1) * wide];
        for (a, one) in old.iter().enumerate().rev() {
            for (b, other) in new.iter().enumerate().rev() {
                long[a * wide + b] = if is_equal(one, other) {
                    long[(a + 1) * wide + b + 1] + 1
                } else {
                    long[(a + 1) * wide + b].max(long[a * wide + b + 1])
                };
            }
        }
        // Where nothing was put in or taken out, the place decides between equal elements.
        let by_place = || old.iter().zip(new);
        let equal = by_place().filter(|(a, b)| is_equal(a, b)).count();
        let has_places = old.len() == new.len() && by_place().all(|(a, b)| tag(a) == tag(b));
        if has_places && u32::try_from(equal) == Ok(long[0]) {
            self.same.extend(by_place().map(|(a, b)| (*a, *b)));
            return;
        }
        let (mut a, mut b, mut from) = (0, 0, (0, 0));
        while a < old.len() && b < new.len() {
            if is_equal(old[a], new[b]) {
                self.by_tag(&old[from.0..a], &new[from.1..b]);
                self.same.push((old[a], new[b]));
                (a, b) = (a + 1, b + 1);
                from = (a, b);
            } else if long[(a + 1) * wide + b] >= long[a * wide + b + 1] {
                a += 1;
            } else {
                b += 1;
            }
        }
        self.by_tag(&old[from.0..], &new[from.1..]);
    }

    fn by_tag(&mut self, old: &[&'a str], new: &[&'a str]) {
        let mut left: Vec<&'a str> = new.to_vec();
        for one in old {
            match left.iter().position(|other| tag(one) == tag(other)) {
                Some(at) => {
                    self.same.push((one, left.remove(at)));
                }
                None => self.gone.push(one),
            }
        }
        self.new.extend(left);
    }
}

fn pairs<'a>(base: &'a Shapes, head: &'a Shapes) -> Pairs<'a> {
    let (old, new) = (children(base), children(head));
    let mut pairs = Pairs {
        same: Vec::new(),
        gone: Vec::new(),
        new: Vec::new(),
    };
    let is_equal = |a: &str, b: &str| {
        let look = |shapes: &'a Shapes, way: &str| Some(shapes.get(way)?.split_once(' ')?.1);
        tag(a) == tag(b) && look(base, a) == look(head, b)
    };
    let of =
        |all: &BTreeMap<&str, Vec<&'a str>>, way: &str| all.get(way).cloned().unwrap_or_default();
    pairs.add(&of(&old, ""), &of(&new, ""), &is_equal);
    let mut at = 0;
    while let Some(&(from, to)) = pairs.same.get(at) {
        pairs.add(&of(&old, from), &of(&new, to), &is_equal);
        at += 1;
    }
    pairs
}

/// The elements of the head that are new, have another size or look different, and for the base those that stood there, both from the top of the page. An element around another one of these is left out.
pub(crate) fn changed_ways(base: &Shapes, head: &Shapes) -> (Vec<String>, Vec<String>) {
    let looks = |shapes: &Shapes, way: &str| {
        shape(shapes.get(way)?).map(|one| (one.size, one.look.to_owned()))
    };
    let pairs = pairs(base, head);
    let (mut now, mut old): (BTreeSet<&str>, BTreeSet<&str>) = (BTreeSet::new(), BTreeSet::new());
    for (from, way) in &pairs.same {
        if looks(base, from) != looks(head, way) {
            old.insert(from);
            now.insert(way);
        }
    }
    let below = |shapes: &mut dyn Iterator<Item = &'_ String>, holder: &str| -> Vec<String> {
        let start = format!("{holder} > ");
        let is_in = |way: &&String| *way == holder || way.starts_with(&start);
        shapes.filter(is_in).cloned().collect()
    };
    let new: Vec<String> = pairs
        .new
        .iter()
        .flat_map(|way| below(&mut head.keys(), way))
        .collect();
    now.extend(new.iter().map(String::as_str));
    old.extend(&pairs.gone);
    for way in &pairs.new {
        let before =
            |(_, other): &&(&str, &str)| above(other) == above(way) && number(other) < number(way);
        let nearest = pairs.same.iter().filter(before);
        old.extend(
            nearest
                .max_by_key(|(_, other)| number(other))
                .map(|(from, _)| *from),
        );
    }
    (in_order(head, &now), in_order(base, &old))
}

/// The inner ones of these elements, from the top of the page.
fn in_order(shapes: &Shapes, ways: &BTreeSet<&str>) -> Vec<String> {
    let mut outer = BTreeSet::new();
    for way in ways {
        let mut holder = above(way);
        while !holder.is_empty() && outer.insert(holder) {
            holder = above(holder);
        }
    }
    let inner = ways.iter().filter(|way| !outer.contains(*way));
    let mut placed: Vec<([i64; 2], &str)> = inner
        .filter_map(|way| Some((shape(shapes.get(*way)?)?.place, *way)))
        .collect();
    placed.sort_by_key(|([left, top], way)| (*top, *left, *way));
    placed.into_iter().map(|(_, way)| way.to_owned()).collect()
}

/// The elements that came, went or changed size, then those that moved, then those that only look different. Of a chain of elements with one cause, only the outer or the inner end is named.
pub(crate) fn moved(base: &Shapes, head: &Shapes) -> Vec<String> {
    // A capture with no list of its elements names nothing.
    if base.is_empty() || head.is_empty() {
        return Vec::new();
    }
    let (mut sized, mut moved, mut looks) = (Vec::new(), Vec::new(), Vec::new());
    let mut pairs = pairs(base, head);
    pairs.same.sort_by_key(|(_, way)| *way);
    let mut lines: Vec<String> = pairs
        .new
        .iter()
        .map(|way| format!("{way} is new"))
        .collect();
    lines.extend(pairs.gone.iter().map(|way| format!("{way} is gone")));
    for (from, way) in pairs.same {
        let both = base
            .get(from)
            .zip(head.get(way))
            .filter(|(old, new)| old != new);
        let Some((old, new)) = both.and_then(|(old, new)| Some((shape(old)?, shape(new)?))) else {
            continue;
        };
        if old.size != new.size {
            let [[w, h], [old_w, old_h]] = [new.size, old.size];
            sized.push((
                way,
                format!("{way} is {w} x {h} px, before {old_w} x {old_h}"),
            ));
        } else if old.place != new.place {
            let by = [new.place[0] - old.place[0], new.place[1] - old.place[1]];
            moved.push((way, by));
        } else if old.look != new.look {
            looks.push((way, format!("{way} has another look")));
        }
    }
    let inner = |all: Vec<(&str, String)>| -> Vec<String> {
        let is_inner = |way: &str| {
            let start = format!("{way} > ");
            !all.iter().any(|(other, _)| other.starts_with(&start))
        };
        let kept = all.iter().filter(|(way, _)| is_inner(way));
        kept.map(|(_, line)| line.clone()).collect()
    };
    lines.extend(inner(sized));
    let with_parent = |way: &str, by: &[i64; 2]| {
        let above = above(way);
        moved
            .iter()
            .any(|(other, same)| *other == above && same == by)
    };
    let outer = moved.iter().filter(|(way, by)| !with_parent(way, by));
    lines.extend(outer.map(|(way, [x, y])| format!("{way} moved by {x},{y} px")));
    lines.extend(inner(looks));
    let more = lines.len().saturating_sub(SHOWN);
    lines.truncate(SHOWN);
    if more > 0 {
        lines.push(format!("and {more} more"));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::{Shapes, changed_ways, moved};

    fn shapes(rows: &[(&str, &str)]) -> Shapes {
        let own = |(way, shape): &(&str, &str)| ((*way).to_owned(), (*shape).to_owned());
        rows.iter().map(own).collect()
    }

    #[test]
    fn each_kind_of_change_is_named_one_time_at_its_cause() {
        let base = [
            ("body", "0,0,390,100 a"),
            ("body > p:nth-child(1)", "0,0,100,20 a"),
            ("body > p:nth-child(2)", "0,20,100,20 a"),
            ("body > p:nth-child(2) > b:nth-child(1)", "0,20,50,20 a"),
            ("body > p:nth-child(3)", "0,40,100,20 a"),
        ];
        let mut head = base;
        assert!(moved(&shapes(&base), &shapes(&head)).is_empty());
        head[0].1 = "0,0,390,120 b";
        head[1].1 = "0,0,300,40 b";
        head[2].1 = "0,40,100,20 a";
        head[3].1 = "0,40,50,20 a";
        head[4].1 = "0,40,100,20 c";
        assert_eq!(
            moved(&shapes(&base), &shapes(&head)),
            [
                "body > p:nth-child(1) is 300 x 40 px, before 100 x 20",
                "body > p:nth-child(2) moved by 0,20 px",
                "body > p:nth-child(3) has another look",
            ]
        );
        assert_eq!(
            moved(&shapes(&base[..2]), &shapes(&base)),
            [
                "body > p:nth-child(2) is new",
                "body > p:nth-child(3) is new"
            ]
        );
        assert_eq!(moved(&shapes(&base), &shapes(&base[..2])).len(), 2);
        // One element put in front is the only new one; the others moved.
        let front = [
            ("body", "0,0,390,100 a"),
            ("body > div:nth-child(1)", "0,0,100,30 d"),
            ("body > p:nth-child(2)", "0,30,100,20 a"),
            ("body > p:nth-child(3)", "0,50,100,20 b"),
        ];
        let before = [
            ("body", "0,0,390,100 a"),
            ("body > p:nth-child(1)", "0,0,100,20 a"),
            ("body > p:nth-child(2)", "0,20,100,20 b"),
        ];
        let put = [
            "body > div:nth-child(1) is new",
            "body > p:nth-child(2) moved by 0,30 px",
            "body > p:nth-child(3) moved by 0,30 px",
        ];
        assert_eq!(moved(&shapes(&before), &shapes(&front)), put);
        let item = [
            before[0],
            ("body > p:nth-child(1)", "0,0,100,20 n"),
            front[2],
            front[3],
        ];
        assert_eq!(
            moved(&shapes(&before), &shapes(&item))[0],
            "body > p:nth-child(1) is new"
        );
        assert_eq!(
            moved(&shapes(&item), &shapes(&before))[0],
            "body > p:nth-child(1) is gone"
        );
        assert!(moved(&Shapes::new(), &shapes(&base)).is_empty());
        let many: Vec<String> = (1..9)
            .map(|at| format!("body > p:nth-child({at})"))
            .collect();
        let many: Vec<(&str, &str)> = many.iter().map(|way| (way.as_str(), "0,0,1,1 a")).collect();
        let told = moved(&shapes(&base[..1]), &shapes(&[&base[..1], &many].concat()));
        assert_eq!(told.len(), 6);
        assert_eq!(told[5], "and 3 more");
    }

    #[test]
    fn the_changed_elements_of_both_apps_stand_in_the_order_of_the_page() {
        let base = [
            ("body", "0,0,390,100 a"),
            ("body > p:nth-child(1)", "0,0,100,20 a"),
            ("body > p:nth-child(2)", "0,20,100,20 b"),
            ("body > p:nth-child(3)", "0,40,100,20 c"),
        ];
        let head = [
            ("body", "0,0,390,190 a"),
            ("body > p:nth-child(1)", "0,0,100,20 a"),
            ("body > div:nth-child(2)", "0,20,100,90 d"),
            ("body > div:nth-child(2) > b:nth-child(1)", "0,60,50,20 a"),
            ("body > div:nth-child(2) > b:nth-child(2)", "0,30,50,20 a"),
            ("body > p:nth-child(3)", "0,110,100,20 b"),
            ("body > p:nth-child(4)", "0,130,100,40 c"),
        ];
        let (now, old) = changed_ways(&shapes(&base), &shapes(&head));
        assert_eq!(
            now,
            [
                "body > div:nth-child(2) > b:nth-child(2)",
                "body > div:nth-child(2) > b:nth-child(1)",
                "body > p:nth-child(4)",
            ]
        );
        assert_eq!(old, ["body > p:nth-child(1)", "body > p:nth-child(3)"]);
        let (all, none) = changed_ways(&Shapes::new(), &shapes(&base));
        assert_eq!((all.len(), none.len()), (3, 0));
    }
}
