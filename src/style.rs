//! Text colours and font families in the added lines, judged by the colours and fonts that the project's DESIGN.md names.

mod colour;
mod part;
mod reader;

use crate::report::Location;
use reader::{Kind, Reader};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

pub(crate) const DESIGN: &str = "DESIGN.md";
pub(crate) const FAINT: &str = "ui-faint-text";
pub(crate) const FONT: &str = "ui-font-family";
pub(crate) const OUTSIDE: &str = "ui-colour-outside-design";
pub(crate) const RULES: [&str; 3] = [FAINT, FONT, OUTSIDE];
pub(crate) use colour::{base_design, holds_only as holds_only_colours, stale};
pub(crate) const MALFORMED: &str =
    "not judged, its first block is not readable YAML, so no text colour or font was judged";
pub(crate) const NO_FILE: &str =
    "not judged, no regular file, so no text colour or font was judged";
pub(crate) const NO_FONT: &str =
    "not judged for fonts, a font in it is a reference to another value";
pub(crate) const NO_COLOUR: &str =
    "not judged for faint text, a colour in it is neither hex nor rgb()";

pub(crate) const CROWDED: &str = "a page with more than 512 open tags, or one in a string with more than 64 KiB, so its style is not judged";

/// Endings of a name that a font package or a build tool gives to a font of the design.
const DERIVED: [&str; 2] = ["fallback", "variable"];
/// Parts of the names of fonts that hold signs and no text.
const ICONS: [&str; 7] = [
    "awesome", "emoji", "icomoon", "icon", "lucide", "phosphor", "symbol",
];
const GENERIC: [&str; 19] = [
    "serif",
    "sansserif",
    "monospace",
    "cursive",
    "fantasy",
    "systemui",
    "uiserif",
    "uisansserif",
    "uimonospace",
    "uirounded",
    "math",
    "fangsong",
    "blinkmacsystemfont",
    "revertlayer",
    "initial",
    "inherit",
    "unset",
    "revert",
    "",
];

/// The YAML reader needs a time that grows with the square of the open brackets.
const LONGEST: usize = 64 * 1024;
const DEEPEST: usize = 100;

type Rgb = [u8; 3];

#[derive(Default)]
pub(crate) struct Design {
    families: BTreeSet<String>,
    unread_font: bool,
    /// Each value of a colour, `None` for one that lets the ground through.
    colours: BTreeMap<String, Vec<Option<Rgb>>>,
    unread_colour: bool,
    /// Each colour under the name that the file gives it, solid or not.
    named: Vec<(String, Rgb)>,
    /// Each colour that is a reference, with the colour that it names.
    references: Vec<(String, String)>,
}

fn key(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .filter(|sign| sign.is_alphanumeric())
        .collect()
}

/// The line that opens and closes the block, which a YAML comment can follow.
fn is_fence(line: &str) -> bool {
    line.strip_prefix("---").is_some_and(|rest| {
        rest.is_empty()
            || (rest.starts_with(char::is_whitespace) && rest.trim_start().starts_with('#'))
    })
}

/// The three parts of a solid colour, `Ok(None)` for one that lets the ground through, and `Err` for text that is no such colour.
fn rgb(code: &str) -> Result<Option<Rgb>, ()> {
    parts(code).map(|(colour, is_solid)| is_solid.then_some(colour))
}

/// The three parts of a hex or `rgb()` colour, and whether it is solid.
fn parts(code: &str) -> Result<(Rgb, bool), ()> {
    let code = code.trim().to_lowercase();
    if let Some(hex) = code.strip_prefix('#') {
        let signs: String = match hex.len() {
            3 | 4 => hex.chars().flat_map(|sign| [sign, sign]).collect(),
            _ => hex.to_owned(),
        };
        if !matches!(signs.len(), 6 | 8) || !signs.bytes().all(|sign| sign.is_ascii_hexdigit()) {
            return Err(());
        }
        let number = u32::from_str_radix(signs.get(..6).ok_or(())?, 16).map_err(|_| ())?;
        let [_, red, green, blue] = number.to_be_bytes();
        let is_solid = signs.len() == 6 || signs.ends_with("ff");
        return Ok(([red, green, blue], is_solid));
    }
    let inner = code
        .strip_prefix("rgba(")
        .or_else(|| code.strip_prefix("rgb("))
        .and_then(|rest| rest.strip_suffix(')'))
        .ok_or(())?;
    let number = |part: &str, percent: f64| -> Result<f64, ()> {
        let value: f64 = part.trim_end_matches('%').parse().map_err(|_| ())?;
        Ok(if part.ends_with('%') {
            value * percent
        } else {
            value
        })
    };
    let parts: Vec<&str> = inner
        .split([',', ' ', '/'])
        .filter(|part| !part.is_empty())
        .collect();
    let (colour, alpha) = match parts.as_slice() {
        [red, green, blue] => ([*red, *green, *blue], None),
        [red, green, blue, alpha] => ([*red, *green, *blue], Some(*alpha)),
        _ => return Err(()),
    };
    let mut bytes = [0_u8; 3];
    for (byte, part) in bytes.iter_mut().zip(colour) {
        let value = number(part, 2.55)?.round();
        *byte = (0..=u8::MAX)
            .find(|whole| (f64::from(*whole) - value).abs() < 0.5)
            .ok_or(())?;
    }
    let is_solid = match alpha {
        Some(part) => number(part, 0.01)? >= 1.0,
        None => true,
    };
    Ok((bytes, is_solid))
}

impl Design {
    /// The colours and fonts of the YAML block that opens the file, or `None` when the block cannot be read.
    pub(crate) fn of(text: &str) -> Option<Design> {
        let mut lines = text
            .trim_start_matches(|sign: char| sign == '\u{feff}' || sign.is_whitespace())
            .lines()
            .map(str::trim_end);
        if !lines.next().is_some_and(is_fence) {
            return Some(Design::default());
        }
        let mut block = String::new();
        loop {
            match lines.next()? {
                line if is_fence(line) => break,
                line => block.extend([line, "\n"]),
            }
        }
        if block.len() > LONGEST || depth(&block) > DEEPEST {
            return None;
        }
        let node: Value = yaml_serde::from_str(&block).ok()?;
        let mut design = Design::default();
        design.add(&node);
        design.resolve();
        Some(design)
    }

    fn add(&mut self, node: &Value) {
        match node {
            Value::Object(map) => {
                for (name, value) in map {
                    match (name.as_str(), value) {
                        ("fontFamily", fonts) => self.fonts(fonts),
                        ("colors", Value::Object(colours)) => {
                            for (token, code) in colours {
                                self.colour(token, code);
                            }
                        }
                        _ => self.add(value),
                    }
                }
            }
            Value::Array(values) => values.iter().for_each(|value| self.add(value)),
            _ => {}
        }
    }

    fn fonts(&mut self, node: &Value) {
        match node {
            Value::String(list) => {
                self.unread_font |= is_open(list) || list.contains('{');
                self.families.extend(list.split(',').filter_map(own_name));
            }
            Value::Array(fonts) => fonts.iter().for_each(|font| self.fonts(font)),
            Value::Object(fonts) => fonts.values().for_each(|font| self.fonts(font)),
            _ => {}
        }
    }

    fn colour(&mut self, token: &str, code: &Value) {
        let text = match code {
            Value::String(text) if text.trim().is_empty() => return,
            Value::String(text) => text.trim(),
            _ => {
                self.unread_colour = true;
                return;
            }
        };
        let named = text
            .strip_prefix("{colors.")
            .and_then(|rest| rest.strip_suffix('}'))
            .filter(|name| !name.contains('.'));
        if let Some(name) = named {
            self.references.push((key(token), key(name)));
            return;
        }
        match parts(text) {
            Ok((value, is_solid)) => {
                let values = self.colours.entry(key(token)).or_default();
                values.push(is_solid.then_some(value));
                self.named.push((token.to_owned(), value));
            }
            Err(()) => self.unread_colour = true,
        }
    }

    /// Gives each reference the values of the colour that it names. One that names no known colour leaves the colours unread.
    fn resolve(&mut self) {
        loop {
            let waiting: BTreeSet<&String> =
                self.references.iter().map(|(token, _)| token).collect();
            let is_ready: Vec<bool> = self
                .references
                .iter()
                .map(|(_, to)| self.colours.contains_key(to) && !waiting.contains(to))
                .collect();
            if !is_ready.contains(&true) {
                break;
            }
            for ((token, to), is_ready) in std::mem::take(&mut self.references)
                .into_iter()
                .zip(is_ready)
            {
                if !is_ready {
                    self.references.push((token, to));
                    continue;
                }
                let named = self.colours.get(&to).cloned().unwrap_or_default();
                let values = self.colours.entry(token).or_default();
                values.extend(named);
                values.sort_unstable();
                values.dedup();
            }
        }
        self.unread_colour |= !self.references.is_empty();
    }

    /// Whether the design gives a solid colour of this name, and never this one.
    pub(crate) fn differs(&self, name: &str, code: &str) -> bool {
        let named = self.colours.get(&key(name));
        let Ok(Some(colour)) = rgb(code) else {
            return false;
        };
        named.is_some_and(|values| {
            !values.is_empty()
                && values
                    .iter()
                    .all(|value| value.is_some_and(|value| value != colour))
        })
    }

    pub(crate) fn has_unread_font(&self) -> bool {
        self.unread_font
    }

    pub(crate) fn has_unread_colour(&self) -> bool {
        self.unread_colour
    }

    /// The best contrast that a value of the text can have on another colour of the design.
    fn best(&self, token: &str, alpha: f64) -> Option<f64> {
        let inks: Option<Vec<Rgb>> = self.colours.get(token)?.iter().copied().collect();
        let others = self.colours.iter().filter(|(name, _)| *name != token);
        let grounds: Vec<Rgb> = others
            .flat_map(|(_, values)| values)
            .flatten()
            .copied()
            .collect();
        inks?
            .iter()
            .flat_map(|ink| grounds.iter().map(|ground| contrast(*ink, *ground, alpha)))
            .reduce(f64::max)
    }

    /// Whether no other colour of the design gives the text the contrast that it needs.
    fn is_faint(&self, token: &str, alpha: f64, need: f64) -> bool {
        let is_size = token == "base";
        !self.unread_colour
            && !is_size
            && self
                .best(&key(token), alpha)
                .is_some_and(|best| best < need)
    }

    fn is_foreign(&self, family: &str) -> bool {
        let lower = family.to_lowercase();
        let is_icon = ICONS.iter().any(|word| lower.contains(word));
        !self.unread_font
            && !self.families.is_empty()
            && !is_open(family)
            && !is_icon
            && own_name(family).is_some_and(|name| !self.families.contains(&name))
    }
}

/// How many brackets are open at one time.
fn depth(block: &str) -> usize {
    let (mut open, mut deepest) = (0_usize, 0);
    for sign in block.chars() {
        match sign {
            '[' | '{' => open += 1,
            ']' | '}' => open = open.saturating_sub(1),
            _ => {}
        }
        deepest = deepest.max(open);
    }
    deepest
}

/// Whether another place sets the font: a variable, a call or a gap that code fills.
fn is_open(family: &str) -> bool {
    family.contains(['(', '$', '@', '%']) || family.contains("--")
}

/// The name of one font without the ending of a build tool, or `None` for a generic font or a keyword of one browser.
fn own_name(family: &str) -> Option<String> {
    let name = key(family);
    let is_own = !family.trim().starts_with('-') && !GENERIC.contains(&name.as_str());
    let plain = DERIVED.iter().find_map(|ending| name.strip_suffix(ending));
    is_own.then(|| plain.unwrap_or(&name).to_owned())
}

fn contrast(ink: Rgb, ground: Rgb, alpha: f64) -> f64 {
    let light = |parts: [f64; 3]| {
        let [red, green, blue] = parts.map(|part| {
            if part <= 0.03928 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    };
    let [ink, ground] = [ink, ground].map(|colour| colour.map(|part| f64::from(part) / 255.0));
    let mut mixed = ground;
    for (part, ink) in mixed.iter_mut().zip(ink) {
        *part = ink * alpha + *part * (1.0 - alpha);
    }
    let (text, paper) = (light(mixed), light(ground));
    (text.max(paper) + 0.05) / (text.min(paper) + 0.05)
}

pub(crate) fn reads(path: &str) -> bool {
    Kind::of(path).is_some() || holds_only_colours(path)
}

/// Whether DESIGN.md names colours that the colour rule can compare with.
/// Each changed icon or manifest asks, so each project is read for it once in a run.
pub(crate) fn names_colours(root: &Path) -> bool {
    static SEEN: Mutex<BTreeMap<PathBuf, bool>> = Mutex::new(BTreeMap::new());
    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    *seen.entry(root.to_path_buf()).or_insert_with(|| {
        let design = crate::git::project_text(root, DESIGN).and_then(|text| Design::of(&text));
        design.is_some_and(|design| !design.named.is_empty() && !design.unread_colour)
    })
}

/// The findings of a file, and the line of its first page that is not read.
pub(crate) fn findings(path: &str, text: &str, design: &Design) -> (Vec<Location>, Option<u32>) {
    let outside = colour::outside(path, text, design);
    let Some(kind) = Kind::of(path) else {
        return (outside, None);
    };
    let mut reader = Reader::new(design);
    reader.read(kind, text);
    let found = reader.found.into_iter();
    let places = found.map(|(line, rule)| Location {
        file: path.to_owned(),
        line: Some(line),
        rule: Some(rule.to_owned()),
        message: None,
    });
    (places.chain(outside).collect(), reader.crowded)
}
