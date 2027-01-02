//! Rule `ui-colour-outside-design`: a colour typed by hand where no variable can be read, and a copy of a colour that DESIGN.md has changed.

use super::reader::Reader;
use super::{DESIGN, Design, OUTSIDE, Rgb, parts};
use crate::git::{self, Change, GitError};
use crate::report::Location;
use crate::work::CheckError;
use std::path::Path;

/// A file that no other rule reads.
pub(crate) fn holds_only(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name == "manifest.json" || name.ends_with(".svg") || name.ends_with(".webmanifest")
}

fn is_read(path: &str) -> bool {
    holds_only(path)
        || [".css", ".scss", ".html"]
            .iter()
            .any(|end| path.ends_with(end))
}

/// Each typed colour of the file that DESIGN.md does not name.
pub(super) fn outside(path: &str, text: &str, design: &Design) -> Vec<Location> {
    if design.named.is_empty() || design.unread_colour || !is_read(path) {
        return Vec::new();
    }
    let values = if path.ends_with("manifest.json") || path.ends_with(".webmanifest") {
        manifest_colours(text)
    } else {
        Reader::new(design).values_of(path, text)
    };
    if path.ends_with(".svg") && is_art(&values) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (line, value) in values {
        for (written, colour) in typed(&value) {
            if is_plain(colour) || design.named.iter().any(|(_, one)| *one == colour) {
                continue;
            }
            let far = |one: &Rgb| -> u32 {
                let parts = one.iter().zip(colour);
                parts.map(|(a, b)| u32::from(a.abs_diff(b)).pow(2)).sum()
            };
            let Some((name, near)) = design.named.iter().min_by_key(|(_, one)| far(one)) else {
                continue;
            };
            found.push(Location {
                file: path.to_owned(),
                line: Some(line),
                rule: Some(OUTSIDE.to_owned()),
                message: Some(format!(
                    "{written} is no colour of DESIGN.md; the nearest is {name} {}",
                    hex(*near)
                )),
            });
        }
    }
    found
}

/// A drawing of three colours or more, black and white not counted, is art and no icon of the brand.
fn is_art(values: &[(u32, String)]) -> bool {
    let mut colours: Vec<Rgb> = values
        .iter()
        .flat_map(|(_, value)| typed(value))
        .map(|(_, one)| one)
        .filter(|one| !is_plain(*one))
        .collect();
    colours.sort_unstable();
    colours.dedup();
    colours.len() > 2
}

/// The texts of the two colour keys of a manifest, with their lines. Outside its texts JSON holds no quote.
fn manifest_colours(text: &str) -> Vec<(u32, String)> {
    let mut found = Vec::new();
    let (mut rest, mut line, mut is_colour) = (text, 1, false);
    while let Some(at) = rest.find('"') {
        let (Some(before), Some(from)) = (rest.get(..at), rest.get(at..)) else {
            break;
        };
        line += before
            .bytes()
            .fold(0, |sum, byte| sum + u32::from(byte == b'\n'));
        let mut texts = serde_json::Deserializer::from_str(from).into_iter::<String>();
        let Some(Ok(value)) = texts.next() else {
            break;
        };
        rest = from.get(texts.byte_offset()..).unwrap_or_default();
        let is_key = matches!(value.as_str(), "theme_color" | "background_color");
        if is_colour {
            found.push((line, value));
        }
        // The next text is the value only when a colon and its quote follow.
        let after = rest.trim_start().strip_prefix(':');
        is_colour = is_key && after.is_some_and(|after| after.trim_start().starts_with('"'));
    }
    found
}

fn hex([red, green, blue]: Rgb) -> String {
    format!("#{red:02x}{green:02x}{blue:02x}")
}

/// Pure black or white. Also as a shadow or a veil they belong to every design.
fn is_plain(colour: Rgb) -> bool {
    colour == [0; 3] || colour == [u8::MAX; 3]
}

/// Each hex, `rgb()` and `hsl()` colour of a text, as written. An address holds none.
fn typed(value: &str) -> Vec<(&str, Rgb)> {
    let mut found = Vec::new();
    let is_word = |sign: char| sign.is_alphanumeric() || "-_&#".contains(sign);
    let mut rest = value.trim();
    let mut before = ' ';
    while let Some(sign) = rest.chars().next() {
        let lower = rest.to_ascii_lowercase();
        let mut length = sign.len_utf8();
        if sign == '#' && !is_word(before) {
            let digits = lower.bytes().skip(1).take_while(u8::is_ascii_hexdigit);
            let end = 1 + digits.count();
            let after = rest.get(end..).and_then(|after| after.chars().next());
            if !after.is_some_and(is_word)
                && let Some(code) = rest.get(..end)
                && let Ok((colour, _)) = parts(code)
            {
                found.push((code, colour));
                length = end;
            }
        } else if !is_word(before)
            && ["rgb(", "rgba(", "hsl(", "hsla(", "url("]
                .iter()
                .any(|call| lower.starts_with(call))
            && let Some(code) = lower.find(')').and_then(|at| rest.get(..=at))
        {
            let colour = if lower.starts_with("hsl") {
                of_hsl(&code.to_ascii_lowercase())
            } else {
                parts(code).ok().map(|(colour, _)| colour)
            };
            found.extend(colour.map(|colour| (code, colour)));
            length = code.len();
        }
        before = sign;
        rest = rest.get(length..).unwrap_or_default();
    }
    found
}

/// Expressions for Git, without regard to case, of which one finds each line that can write the colour.
fn written(colour: Rgb) -> Vec<String> {
    let [red, ..] = colour;
    let mut found = vec![hex(colour)];
    if colour.iter().all(|part| part % 17 == 0) {
        let [red, green, blue] = colour.map(|part| part % 16);
        found.push(format!("#{red:x}{green:x}{blue:x}"));
    }
    // The red channel, also rounded up; a sign, a percentage or an exponent can be any number.
    let below = red
        .checked_sub(1)
        .map(|below| format!("|0*{below}\\.[5-9]"));
    found.push(format!(
        "rgba?\\([[:space:]]*([+.-]|[0-9.]+[%e]|0*{red}([^0-9]|$){})",
        below.unwrap_or_default()
    ));
    // A hue that is not written as 0 to 359 can be any hue.
    found.push(format!(
        "hsla?\\([[:space:]]*([+.-]|0[0-9]|[0-9.]+[et]|(3[6-9]|[4-9][0-9])[0-9]|[0-9]{{4}}|({})([^0-9]|$))",
        hues(colour)
    ));
    found
}

/// Each whole part of a hue that can round to the colour, as choices of an expression.
fn hues(colour: Rgb) -> String {
    let [red, green, blue] = colour.map(i32::from);
    let most = red.max(green).max(blue);
    let spread = most - red.min(green).min(blue);
    // A grey has every hue.
    if spread <= 1 {
        return "[0-9]+".to_owned();
    }
    // The hue times the spread. One step of rounding moves it by less than 60 / (spread - 1).
    let hue = match most {
        _ if most == red => 60 * (green - blue),
        _ if most == green => 60 * (blue - red) + 120 * spread,
        _ => 60 * (red - green) + 240 * spread,
    };
    let over = spread * (spread - 1);
    let from = (hue * (spread - 1) - 60 * spread).div_euclid(over);
    let to = (hue * (spread - 1) + 60 * spread).div_euclid(over);
    let whole: Vec<String> = (from..=to)
        .map(|one| one.rem_euclid(360).to_string())
        .collect();
    whole.join("|")
}

fn of_hsl(code: &str) -> Option<Rgb> {
    let inner = code.split_once('(')?.1.strip_suffix(')')?;
    let mut numbers = inner
        .split([',', ' ', '/'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (part, turn) = match part.strip_suffix("turn") {
                Some(part) => (part, 360.0),
                None => (part.trim_end_matches("deg").trim_end_matches('%'), 1.0),
            };
            part.parse::<f64>().ok().map(|number| number * turn)
        });
    let hue = numbers.next()??.rem_euclid(360.0);
    let saturation = numbers.next()?? / 100.0;
    let light = numbers.next()?? / 100.0;
    let reach = saturation * light.min(1.0 - light);
    let part = |turn: f64| {
        let at = (turn + hue / 30.0) % 12.0;
        let value = light - reach * (at - 3.0).min(9.0 - at).clamp(-1.0, 1.0);
        let value = (value * 255.0).round();
        (0..=u8::MAX).find(|whole| f64::from(*whole) >= value)
    };
    Some([part(0.0)?, part(8.0)?, part(4.0)?])
}

/// DESIGN.md of the base, read for a change that edits it. The inner `None`: the base has none.
/// A new copy that names no colour has changed none, and the job `design` reads the old one itself.
pub(crate) fn base_design(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<Option<Option<Vec<u8>>>, GitError> {
    let is_edited = changes.iter().any(|change| change.path == DESIGN);
    let names_colour = || {
        let now = git::project_text(root, DESIGN).and_then(|text| Design::of(&text));
        now.is_some_and(|now| !now.named.is_empty())
    };
    (is_edited && names_colour())
        .then(|| git::file_at(root, base, DESIGN))
        .transpose()
}

/// The lines that still hold a value of a colour that this change took out of DESIGN.md.
pub(crate) fn stale(
    root: &Path,
    before: Option<&[u8]>,
) -> Result<Vec<(String, u32, String)>, CheckError> {
    let Some(before) = before else {
        return Ok(Vec::new());
    };
    let of = |bytes: &[u8]| Design::of(std::str::from_utf8(bytes).ok()?);
    let now = git::project_text(root, DESIGN).and_then(|text| Design::of(&text));
    let (Some(now), Some(before)) = (now, of(before)) else {
        return Ok(Vec::new());
    };
    let mut gone = before.named;
    gone.retain(|(name, old)| {
        let is_edited = now.named.iter().any(|(new, _)| new == name);
        is_edited && !is_plain(*old) && !now.named.iter().any(|(_, one)| one == old)
    });
    if gone.is_empty() || now.unread_colour {
        return Ok(Vec::new());
    }
    // A first look by text, which finds each file that can write one of the values.
    let words: Vec<String> = gone.iter().flat_map(|(_, old)| written(*old)).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let mut found = Vec::new();
    for path in git::paths_matching(root, &words)? {
        // A text for people may tell of the old colour.
        let is_prose = path.ends_with(".md") || path.ends_with(".mdx");
        if path == DESIGN || is_prose || crate::foreign::is_foreign(root, &path) {
            continue;
        }
        let Some(text) = git::project_text(root, &path) else {
            continue;
        };
        if path.ends_with(".svg") && is_art(&Reader::new(&now).values_of(&path, &text)) {
            continue;
        }
        for (line, at) in text.lines().zip(1..) {
            for (_, colour) in typed(line) {
                if let Some((name, old)) = gone.iter().find(|(_, old)| *old == colour) {
                    let said = format!("still holds the old colour {} of {name}", hex(*old));
                    found.push((path.clone(), at, said));
                }
            }
        }
    }
    Ok(found)
}
