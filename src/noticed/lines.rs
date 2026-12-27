//! Which old lines of a changed block stand there in a new form.

/// The old lines that stand in the block in a new form, each with the number of that new line. Both go up.
pub fn pairs(old: &[&str], new: &[&str]) -> Vec<(usize, usize)> {
    // For the first lines of each side: the most words that pairs of them share, and these pairs.
    let mut row = vec![(0, Vec::new()); new.len() + 1];
    for (one, line) in old.iter().enumerate() {
        let mut next = vec![(0, Vec::new())];
        for (other, form) in new.iter().enumerate() {
            let empty = (0, Vec::new());
            let above = row.get(other + 1).unwrap_or(&empty);
            let before = next.last().unwrap_or(&empty);
            let mut best = if before.0 > above.0 { before } else { above }.clone();
            if let Some(shared) = shared(line, form) {
                let (count, pairs) = row.get(other).unwrap_or(&empty);
                if count + shared > best.0 {
                    best = (count + shared, [pairs.as_slice(), &[(one, other)]].concat());
                }
            }
            next.push(best);
        }
        row = next;
    }
    row.pop().map(|(_, pairs)| pairs).unwrap_or_default()
}

/// How many words an old line shares with a new one, when these are most of its own and more than a third of the new ones:
/// a line often gets longer, and one word alone in a long line says nothing. A condition keeps no form of itself when it
/// changes, and a call keeps one only with its name and its first value: a test of the new check would hide the old one.
fn shared(old: &str, new: &str) -> Option<usize> {
    if condition(old).is_some_and(|text| condition(new) != Some(text)) {
        return None;
    }
    let (own, mut left) = (words(old), words(new));
    if !call(old).iter().all(|word| left.contains(word)) {
        return None;
    }
    let (most, all) = (own.len(), left.len());
    let mut count = 0;
    for word in own {
        if let Some(at) = left.iter().position(|held| *held == word) {
            left.swap_remove(at);
            count += 1;
        }
    }
    (count * 2 > most && count * 3 > all).then_some(count)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

fn words(line: &str) -> Vec<String> {
    let words = line.split(|c| !is_word(c)).filter(|word| !word.is_empty());
    let words: Vec<String> = words.map(str::to_owned).collect();
    if words.is_empty() {
        // A line of signs is its own word.
        return vec![line.split_whitespace().collect()];
    }
    words
}

/// What a line decides by, without blanks: up to the end of an `if (...)`, up to the `?` of a choice, or the whole line.
fn condition(line: &str) -> Option<String> {
    let has_word = |text: &str| {
        let mut words = text.split(|c| !is_word(c));
        words.any(|word| matches!(word, "if" | "while" | "switch" | "case" | "when"))
    };
    let has_sign = |text: &str| {
        let signs = ["&&", "||", "==", "!=", " < ", " > ", " <= ", " >= ", " ? "];
        signs.iter().any(|sign| text.contains(sign))
    };
    if !has_word(line) && !has_sign(line) {
        return None;
    }
    let end = if has_word(line) {
        closed(line)
    } else {
        line.find(" ? ").map(|at| at + 3)
    };
    let (head, rest) = end
        .and_then(|at| line.split_at_checked(at))
        .unwrap_or((line, ""));
    let decides = if has_word(rest) || has_sign(rest) {
        line
    } else {
        head
    };
    Some(decides.split_whitespace().collect())
}

/// The end of the first pair of round brackets.
fn closed(line: &str) -> Option<usize> {
    let mut depth = 0_usize;
    for (at, c) in line.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 1 => return Some(at + 1),
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

/// The words of a call that starts the line, up to its first value.
fn call(line: &str) -> Vec<String> {
    let mut text = line.trim();
    for word in ["await ", "void "] {
        text = text.strip_prefix(word).unwrap_or(text);
    }
    let Some((name, values)) = text.split_once('(') else {
        return Vec::new();
    };
    if name.is_empty() || !name.chars().all(|c| is_word(c) || ".?!<>".contains(c)) {
        return Vec::new();
    }
    let first = values.split([',', ')']).next().unwrap_or_default();
    let both = format!("{name} {first}");
    both.split(|c| !is_word(c))
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether new lines only add to a condition that stands around them.
pub fn is_part_of_a_condition(new: &[&str]) -> bool {
    let starts = |line: &&str| line.trim().starts_with("&&") || line.trim().starts_with("||");
    let ends = |line: &&str| line.trim().ends_with("&&") || line.trim().ends_with("||");
    new.first().is_some_and(starts) || new.last().is_some_and(ends)
}
