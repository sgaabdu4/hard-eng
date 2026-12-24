//! What is not the same on one screen of both apps, so that a person knows where to look first.
use std::collections::BTreeMap;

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

fn above(way: &str) -> &str {
    way.rsplit_once(" > ").map_or("", |(above, _)| above)
}

/// The elements that came, went or changed size, then those that moved, then those that only look different. Of a chain of elements with one cause, only the outer or the inner end is named.
pub(crate) fn moved(base: &Shapes, head: &Shapes) -> Vec<String> {
    // A capture with no list of its elements names nothing.
    if base.is_empty() || head.is_empty() {
        return Vec::new();
    }
    let (mut sized, mut moved, mut looks) = (Vec::new(), Vec::new(), Vec::new());
    let mut lines = Vec::new();
    for (from, to, word) in [(base, head, "is new"), (head, base, "is gone")] {
        let only = to.keys().filter(|way| !from.contains_key(*way));
        let outer = only.filter(|way| from.contains_key(above(way)));
        lines.extend(outer.map(|way| format!("{way} {word}")));
    }
    for (way, new) in head {
        let old = base.get(way).filter(|old| *old != new);
        let Some((old, new)) = old.and_then(|old| Some((shape(old)?, shape(new)?))) else {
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
    let inner = |all: Vec<(&String, String)>| -> Vec<String> {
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
    use super::{Shapes, moved};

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
        assert!(moved(&Shapes::new(), &shapes(&base)).is_empty());
        let many: Vec<String> = (1..9)
            .map(|at| format!("body > p:nth-child({at})"))
            .collect();
        let many: Vec<(&str, &str)> = many.iter().map(|way| (way.as_str(), "0,0,1,1 a")).collect();
        let told = moved(&shapes(&base[..1]), &shapes(&[&base[..1], &many].concat()));
        assert_eq!(told.len(), 6);
        assert_eq!(told[5], "and 3 more");
    }
}
