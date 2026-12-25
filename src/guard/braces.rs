use super::shell::Word;

/// One part of a word, as the grammar gives it.
pub(super) enum Sign {
    Open,
    Close,
    Comma,
    Piece(Word),
}

/// How many lists one word may hold, and how many words those of one text may make.
const MOST_LISTS: usize = 50;
pub(super) const MOST_WORDS: usize = 1000;

/// The words that the shell makes of a word with lists in braces; `None` for more than are read.
pub(super) fn words(signs: &[Sign], most: usize) -> Option<Vec<Word>> {
    let opens = signs.iter().filter(|sign| matches!(sign, Sign::Open));
    if opens.count() > MOST_LISTS {
        return None;
    }
    let mut made = spread(signs, most)?;
    // The shell drops an empty word that no quotes keep.
    made.retain(|word| !word.source.is_empty());
    Some(made)
}

fn spread(signs: &[Sign], most: usize) -> Option<Vec<Word>> {
    let mut made = vec![Word::default()];
    let mut at = 0;
    while let Some(sign) = signs.get(at) {
        at += 1;
        let choices = match sign {
            Sign::Piece(word) => vec![word.clone()],
            Sign::Comma => vec![Word::plain(",")],
            Sign::Close => vec![Word::plain("}")],
            Sign::Open => match list(signs.get(at..).unwrap_or_default()) {
                Some((parts, length)) => {
                    at += length;
                    let parts: Option<Vec<_>> =
                        parts.into_iter().map(|part| spread(part, most)).collect();
                    parts?.concat()
                }
                None => vec![Word::plain("{")],
            },
        };
        if made.len() * choices.len() > most {
            return None;
        }
        made = made
            .iter()
            .flat_map(|start| choices.iter().map(|choice| start.followed_by(choice)))
            .collect();
    }
    Some(made)
}

/// The parts of the list that starts here, and its length up to and with its end.
fn list(signs: &[Sign]) -> Option<(Vec<&[Sign]>, usize)> {
    let mut parts = Vec::new();
    let mut depth = 0_usize;
    let mut from = 0;
    for (at, sign) in signs.iter().enumerate() {
        match sign {
            Sign::Open => depth += 1,
            Sign::Close if depth > 0 => depth -= 1,
            Sign::Close => {
                parts.push(signs.get(from..at)?);
                return (parts.len() > 1).then_some((parts, at + 1));
            }
            Sign::Comma if depth == 0 => {
                parts.push(signs.get(from..at)?);
                from = at + 1;
            }
            Sign::Comma | Sign::Piece(_) => {}
        }
    }
    None
}
