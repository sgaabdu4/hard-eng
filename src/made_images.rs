use crate::git::{self, GitError};
use std::path::Path;

const LISTED: usize = 10;
const QUESTION: &str = "Images of this change say that an AI model made them. Does the product show one as a real photo of a person, a place, an event or a product? That is a defect. An icon, a logo or an illustration is fine:";

/// The address of an origin record that says a model made the whole image.
const MADE: &str = "/trainedAlgorithmicMedia";
/// The address for a real image with a part from a model.
const IN_PART: &str = "/compositeWithTrainedAlgorithmicMedia";
const NAMES: [&str; 9] = [
    "Made with Google AI",
    "Midjourney",
    "NovelAI",
    "Stable Diffusion",
    "ComfyUI",
    "InvokeAI",
    "DALL-E",
    "DALL·E",
    "Adobe Firefly",
];
/// The settings that a generator writes beside the image, each a group that must be there in full.
const SETTINGS: [&[&str]; 3] = [
    &["parameters\0", "Steps: "],
    &["Steps: ", "Sampler: "],
    &["prompt\0", "\"class_type\""],
];

/// The question of the brief with the new and changed images that name a generator, or an empty text without one.
pub(crate) fn question(top: &Path, from: &str, to: &str) -> Result<String, GitError> {
    let mut made = git::blobs_between(top, from, to, is_image)?;
    made.retain(|(_, bytes)| is_made(bytes));
    if made.is_empty() {
        return Ok(String::new());
    }
    let shown = made.iter().take(LISTED);
    let shown: String = shown.map(|(path, _)| format!("  {path}\n")).collect();
    let rest = match made.len().saturating_sub(LISTED) {
        0 => String::new(),
        more => format!("  and {more} more\n"),
    };
    Ok(format!("{QUESTION}\n{shown}{rest}\n"))
}

fn is_image(path: &str) -> bool {
    let end = path.rsplit_once('.').map_or("", |(_, end)| end);
    ["png", "jpg", "jpeg", "webp"]
        .iter()
        .any(|kind| end.eq_ignore_ascii_case(kind))
}

fn is_made(bytes: &[u8]) -> bool {
    let notes = png(bytes).or_else(|| jpeg(bytes)).or_else(|| webp(bytes));
    let notes = notes.unwrap_or_default();
    let signed = notes.iter().any(|note| holds(&note.body, MADE));
    let in_part = notes.iter().any(|note| holds(&note.body, IN_PART));
    // An origin record also names the program of a small repair, so its names say nothing.
    let named = notes.iter().filter(|note| !note.is_record).any(|note| {
        NAMES.iter().any(|name| holds(&note.body, name))
            || SETTINGS
                .iter()
                .any(|group| group.iter().all(|word| holds(&note.body, word)))
    });
    !in_part && (signed || named)
}

struct Note {
    is_record: bool,
    body: Vec<u8>,
}

impl Note {
    fn new(is_record: bool, body: &[u8]) -> Note {
        Note {
            is_record,
            body: body.to_vec(),
        }
    }
}

/// Also finds the word in a text of two bytes for each letter.
fn holds(body: &[u8], word: &str) -> bool {
    let wide: Vec<u8> = word.bytes().flat_map(|byte| [0, byte]).collect();
    let has = |word: &[u8]| body.windows(word.len()).any(|part| part == word);
    has(word.as_bytes()) || word.is_ascii() && has(wide.get(1..).unwrap_or_default())
}

fn length(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .fold(0, |sum, byte| (sum << 8) | usize::from(*byte))
}

fn png(bytes: &[u8]) -> Option<Vec<Note>> {
    let mut rest = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n")?;
    let mut notes = Vec::new();
    while let Some((size, after)) = rest.split_at_checked(4)
        && let Some((kind, after)) = after.split_at_checked(4)
        && let Some((body, after)) = after.split_at_checked(length(size))
    {
        if matches!(kind, b"caBX" | b"tEXt" | b"iTXt" | b"eXIf") {
            notes.push(Note::new(kind == b"caBX", body));
        }
        rest = after.get(4..).unwrap_or_default();
    }
    Some(notes)
}

/// The parts before the pixels.
fn jpeg(bytes: &[u8]) -> Option<Vec<Note>> {
    let mut rest = bytes.strip_prefix(&[0xff, 0xd8])?;
    let mut notes = Vec::new();
    while let [0xff, mark, high, low, after @ ..] = rest
        && *mark != 0xda
        && let Some((body, after)) = length(&[*high, *low])
            .checked_sub(2)
            .and_then(|size| after.split_at_checked(size))
    {
        if matches!(mark, 0xe1 | 0xeb | 0xed | 0xfe) {
            notes.push(Note::new(*mark == 0xeb, body));
        }
        rest = after;
    }
    Some(notes)
}

fn webp(bytes: &[u8]) -> Option<Vec<Note>> {
    let mut rest = bytes
        .strip_prefix(b"RIFF")?
        .get(4..)?
        .strip_prefix(b"WEBP")?;
    let mut notes = Vec::new();
    while let Some((kind, after)) = rest.split_at_checked(4)
        && let Some((size, after)) = after.split_at_checked(4)
        && let size = length(&size.iter().rev().copied().collect::<Vec<_>>())
        && let Some((body, after)) = after.split_at_checked(size)
    {
        if matches!(kind, b"C2PA" | b"EXIF" | b"XMP ") {
            notes.push(Note::new(kind == b"C2PA", body));
        }
        rest = after.get(size % 2..).unwrap_or_default();
    }
    Some(notes)
}
