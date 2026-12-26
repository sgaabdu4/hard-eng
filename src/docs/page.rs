//! One Markdown page: its links, its code and the names that a link can use after the sign `#`.

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

pub(super) struct Code {
    pub(super) line: u32,
    pub(super) text: String,
    /// Where it stands in the page, when it is in a sentence and not in a block.
    pub(super) span: Option<Range<usize>>,
}

#[derive(Default)]
pub(super) struct Page {
    /// The line and the target as written, one time for each place that a repair changes.
    pub(super) links: BTreeSet<(u32, String)>,
    pub(super) code: Vec<Code>,
    anchors: BTreeSet<String>,
    /// The anchors with one sign `-` for each run of them.
    loose: BTreeSet<String>,
    /// The last number of each heading name, one map for each way to read the words.
    numbers: [BTreeMap<String, u32>; 2],
    /// Headings with signs that hosts drop or keep in different ways, by their letters and digits only.
    rough: BTreeSet<String>,
    html: String,
    /// The letters and digits of the HTML, when it can hold a heading.
    html_letters: String,
}

fn letters(text: &str) -> String {
    let kept = text.chars().filter(|sign| sign.is_alphanumeric());
    kept.flat_map(char::to_lowercase).collect()
}

/// One sign `-` for each run of them, as some hosts write it.
fn joined(slug: &str) -> String {
    let parts: Vec<&str> = slug.split('-').filter(|part| !part.is_empty()).collect();
    parts.join("-")
}

fn slug(words: &str) -> String {
    let kept = |sign: &char| sign.is_alphanumeric() || matches!(sign, '_' | '-' | ' ');
    let small = words.to_lowercase();
    let slug: String = small.chars().filter(kept).collect();
    slug.replace(' ', "-")
}

/// The number that a footnote sign shows, in the order of the first use of each.
fn number(label: &str, notes: &mut Vec<String>) -> usize {
    let known = notes.iter().position(|note| note == label);
    known.unwrap_or_else(|| {
        notes.push(label.to_owned());
        notes.len() - 1
    }) + 1
}

/// The words of one heading, as GitHub reads them and with the words of pictures and no footnote number.
#[derive(Default)]
struct Heading {
    github: String,
    plain: String,
    pictures: usize,
}

impl Heading {
    fn take(&mut self, event: &Event<'_>, notes: &mut Vec<String>) {
        match event {
            Event::Text(part) | Event::Code(part) => {
                self.plain.push_str(part);
                if self.pictures == 0 {
                    self.github.push_str(part);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                self.plain.push(' ');
                self.github.push(' ');
            }
            Event::FootnoteReference(label) => {
                self.github.push_str(&number(label, notes).to_string());
            }
            Event::Start(Tag::Image { .. }) => self.pictures += 1,
            Event::End(TagEnd::Image) => self.pictures = self.pictures.saturating_sub(1),
            _ => {}
        }
    }
}

impl Page {
    pub(super) fn of(text: &str) -> Page {
        let options = Options::ENABLE_TABLES
            | Options::ENABLE_FOOTNOTES
            | Options::ENABLE_STRIKETHROUGH
            | Options::ENABLE_TASKLISTS
            | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
            | Options::ENABLE_GFM;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let ends: Vec<usize> = text.match_indices('\n').map(|(at, _)| at).collect();
        let line = |at: usize| {
            let above = ends.partition_point(|end| *end < at);
            u32::try_from(above + 1).unwrap_or(u32::MAX)
        };
        let mut page = Page::default();
        let mut heading: Option<Heading> = None;
        let mut notes: Vec<String> = Vec::new();
        let mut is_block = false;
        let mut events = Parser::new_ext(text, options).into_offset_iter();
        while let Some((event, range)) = events.next() {
            if let Some(heading) = &mut heading {
                heading.take(&event, &mut notes);
            } else if let Event::FootnoteReference(label) = &event {
                number(label, &mut notes);
            }
            match event {
                Event::Start(
                    Tag::Link {
                        link_type,
                        dest_url,
                        id,
                        ..
                    }
                    | Tag::Image {
                        link_type,
                        dest_url,
                        id,
                        ..
                    },
                ) => {
                    let at = match link_type {
                        LinkType::Autolink | LinkType::Email => continue,
                        LinkType::Inline => range.start,
                        _ => events
                            .reference_definitions()
                            .get(&id)
                            .map_or(range.start, |definition| definition.span.start),
                    };
                    page.links.insert((line(at), dest_url.into_string()));
                }
                Event::Start(Tag::Heading { .. }) => heading = Some(Heading::default()),
                Event::End(TagEnd::Heading(_)) => page.add(heading.take().unwrap_or_default()),
                Event::Start(Tag::CodeBlock(_)) => is_block = true,
                Event::End(TagEnd::CodeBlock) => is_block = false,
                Event::Code(text) => page.code.push(Code {
                    line: line(range.start),
                    text: text.into_string(),
                    span: Some(range),
                }),
                Event::Text(text) if is_block => {
                    let lines = (line(range.start)..).zip(text.lines());
                    page.code.extend(lines.map(|(line, text)| Code {
                        line,
                        text: text.to_owned(),
                        span: None,
                    }));
                }
                Event::Html(text) | Event::InlineHtml(text) => {
                    page.html.push_str(&text.to_lowercase());
                }
                _ => {}
            }
        }
        if page.html.contains("<h") {
            page.html_letters = letters(&page.html);
        }
        page
    }

    fn anchor(&mut self, name: String) {
        self.loose.insert(joined(&name));
        self.anchors.insert(name);
    }

    /// The name of the words, and a number after it from the second time on.
    fn numbered(&mut self, way: usize, words: &str) {
        let slug = slug(words);
        let Some(numbers) = self.numbers.get_mut(way) else {
            return;
        };
        let mut name = slug.clone();
        while numbers.contains_key(&name) {
            let count = numbers.entry(slug.clone()).or_default();
            *count += 1;
            name = format!("{slug}-{count}");
        }
        numbers.insert(name.clone(), 0);
        if !words.is_ascii() {
            self.rough.insert(letters(&name));
        }
        self.anchor(name);
    }

    /// GitHub keeps the outer spaces and leaves out the words of a picture. Other hosts do not, so both names count.
    fn add(&mut self, heading: Heading) {
        let plain = heading.plain.trim();
        self.numbered(0, &heading.github);
        self.numbered(1, plain);
        // A documentation site reads `{#name}` at the end as the name of the heading.
        let braces = plain
            .strip_suffix('}')
            .and_then(|rest| rest.rsplit_once('{'));
        if let Some((words, inside)) = braces {
            self.anchor(slug(words.trim()));
            let ids = inside
                .split_whitespace()
                .filter_map(|it| it.strip_prefix('#'));
            for id in ids {
                self.anchor(id.to_lowercase());
            }
        }
    }

    pub(super) fn has(&self, fragment: &str) -> bool {
        let wanted = fragment.to_lowercase();
        let wanted = wanted.strip_prefix("user-content-").unwrap_or(&wanted);
        let is_line = |rest: &str| rest.starts_with(|sign: char| sign.is_ascii_digit());
        let is_made_by_host = matches!(wanted, "" | "top")
            || wanted.starts_with(":~:")
            || wanted.strip_prefix('l').is_some_and(is_line);
        let is_quoted = ['"', '\'']
            .iter()
            .any(|quote| self.html.contains(&format!("{quote}{wanted}{quote}")));
        let rough = letters(wanted);
        is_made_by_host
            || self.anchors.contains(wanted)
            || self.loose.contains(wanted)
            || self.rough.contains(&rough)
            || is_quoted
            || !self.html_letters.is_empty() && self.html_letters.contains(&rough)
    }
}
