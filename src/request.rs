use crate::criteria::{self, Facts, Flow, Moment};
use crate::git;
use crate::named_commits;
use crate::plain::{one_line, sentences};
use crate::private_text;
use fancy_regex::Regex;
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::LazyLock;

const USAGE: &str = "usage: hard-eng request write --base <branch> [--root <dir>] | request check --base <branch> --file <body> [--root <dir>]";

const VISIBLE: usize = 6000;
const LINE: usize = 600;
const BULLETS: usize = 5;
const WORDS: usize = 20;
const SENTENCES: usize = 4;
const FILL: &str = "FILL IN:";

const CLOSING: &str = r"(?i)\b(?:close[sd]?|fix(?:es|ed)?|resolve[sd]?)\b\s*:?\s*(?:https?://\S+?/(?:issues|pull|merge_requests)/\d+|(?:[\w.-]+/[\w.-]+)?#\d+|GH-\d+)";
/// GitLab closes with these words too.
const GITLAB_CLOSING: &str = r"(?i)\b(?:clos(?:e[sd]?|ing)|fix(?:es|ed|ing)?|resolv(?:e[sd]?|ing)|implement(?:s|ed|ing)?)\b(?:\s+issues?\b)?\s*:?\s*(?:https?://\S+?/(?:issues|merge_requests)/\d+|(?:[\w.-]+/[\w./-]+)?#\d+)";
const ISSUE_ADDRESS: &str = r"^https?://\S+?/(?:issues|pull|merge_requests)/\d+";
const HOME: &str =
    r"(?<![\w.~-])/(?:home|Users)/[\w.-]+/|file:///(?:home|Users)/|(?i:\b[A-Z]:\\Users\\)";
/// What a reader needs to go back, and to know what nobody looked at. A line can start as a list item or a heading.
const OWED: [(&str, &str); 2] = [
    ("Undo", "how to take the change back"),
    (
        "Not checked",
        "what no check and no person looked at, or `nothing`",
    ),
];
const UNFILLED: &str = r"^\s*(?:(?:[-*+]|\d+\.)\s+)?(?:[A-Z][\w ]{0,20}:\s*)?FILL IN:";
/// A line that GitHub shows on its own and that starts a new statement.
const OWN_LINE: &str =
    r"^\s*(?:[A-Z][A-Za-z ]{0,30}:(?:\s|$)|(?:Closes|Fixes|Resolves|Refs|See) #)";
/// A line that only names one issue behind a closing word, `Refs` or `See`.
const ISSUE_LINE: &str =
    r"(?i)^\s*(?:close[sd]?|fix(?:es|ed)?|resolve[sd]?|refs?|see)\s*:?\s*(?:#|GH-)[0-9]{1,9}\s*$";
const NAMED_ISSUE: &str = r"(?<![\w/#&.-])(?:#|GH-)([0-9]{1,9})\b";
/// A closing word that is not denied, with a number of this repository.
const CLOSED_ISSUE: &str = r"(?i)(?<!\bnot )(?<!\bnever )(?<!n't )(?<!\bnot yet )\b(?:close[sd]?|fix(?:es|ed)?|resolve[sd]?)\b\s*:?\s*(?:#|GH-)[0-9]{1,9}\b";
/// A number behind `Refs`, which is an issue also when it has the length of a colour.
const REFERRED_ISSUE: &str = r"(?i)\brefs?\b\s*:?\s*(?:#|GH-)[0-9]{1,9}\b";
/// The text of a box of a flowchart, in quotes or without.
const BOX: &str = r#"(?:[\[({>]|\blabel:[ \t]*)"\K[^"]+(?=")|(?:(?<!@)[\[({]|(?<![-=])>)\K[^\[\](){}|"]+(?=[\])}])"#;
/// The text on an arrow, between bars or in the middle of its line.
const ARROW: &str = r"[-=>][ \t]*\|\K[^|\n]+(?=\|)|(?<![-=.])(?:--|==|-\.)[ \t]+\K[^\n]+?(?=[ \t]+(?:-->|==>|\.->|--|==|-\.-))";
/// The start of a line that has no text to break: GitHub gives settings, notes and the title of a group all the width they need.
const NO_BOX: &str = r"^\s*(?:%%|(?:subgraph|click|style|linkStyle|class|classDef)\b)";
/// What a page shows as no letter, or as one.
const NO_LETTER: &str = r"</?[a-z]+[^>]*>|#\w+;";
const FLOWCHART: &str = r"(?m)^\s*(?:flowchart|graph)\b";
const PLAIN_LABELS: &str = r#"(?m)^\s*(?:%%\{.*)?["']?htmlLabels["']?\s*:\s*false"#;
/// GitHub breaks a longer line only when the browser measures its width to the last fraction, so
/// at some sizes of the page it cuts the line off.
const LINE_LETTERS: usize = 13;
const ARROW_LETTERS: usize = 21;
/// Short forms whose dot ends no sentence.
const SHORT_FORMS: [&str; 24] = [
    "e.g.", "i.e.", "vs.", "cf.", "Dr.", "Mr.", "Mrs.", "Ms.", "Prof.", "St.", "U.S.", "U.K.",
    "approx.", "incl.", "Fig.", "Jan.", "Feb.", "Aug.", "Sep.", "Sept.", "Oct.", "Nov.", "Dec.",
    "Apr.",
];
/// Short forms that can also end a sentence: before a capital letter they do.
const LAST_FORMS: [&str; 3] = ["etc.", "a.m.", "p.m."];

static PATTERNS: LazyLock<BTreeMap<&'static str, Regex>> = LazyLock::new(|| {
    [
        CLOSING,
        GITLAB_CLOSING,
        ISSUE_ADDRESS,
        HOME,
        UNFILLED,
        OWN_LINE,
        ISSUE_LINE,
        NAMED_ISSUE,
        CLOSED_ISSUE,
        REFERRED_ISSUE,
        BOX,
        ARROW,
        NO_BOX,
        NO_LETTER,
        FLOWCHART,
        PLAIN_LABELS,
    ]
    .into_iter()
    .filter_map(|pattern| Some((pattern, Regex::new(pattern).ok()?)))
    .collect()
});

/// Where each match starts, with its text. The patterns are constants, and a test uses each one.
fn found<'t>(pattern: &'static str, text: &'t str) -> Vec<(usize, &'t str)> {
    let all = PATTERNS.get(pattern).map(|regex| regex.find_iter(text));
    let matches = all.into_iter().flatten().filter_map(Result::ok);
    matches.map(|one| (one.start(), one.as_str())).collect()
}

fn is(pattern: &'static str, text: &str) -> bool {
    !found(pattern, text).is_empty()
}

/// `line` counts from 1.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fault {
    pub line: usize,
    pub text: String,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "line {}: {}", self.line, self.text)
    }
}

/// Text with the line of each of its parts.
#[derive(Default)]
struct Lined {
    text: String,
    starts: Vec<(usize, usize)>,
}

impl Lined {
    fn push(&mut self, text: &str, line: usize) {
        for (at, part) in text.split_inclusive('\n').enumerate() {
            self.starts.push((self.text.len(), line + at));
            self.text.push_str(part);
        }
    }

    fn line(&self, at: usize) -> usize {
        let before = self.starts.partition_point(|(start, _)| *start <= at);
        let found = self.starts.get(before.saturating_sub(1));
        found.map_or(1, |(_, line)| *line)
    }
}

/// The first two blocks that a reader sees.
#[derive(Default)]
struct Opening {
    blocks: usize,
    heading: String,
    is_heading: bool,
    is_list: bool,
    bullets: usize,
    line: usize,
}

#[derive(Default)]
struct Scan {
    opening: Opening,
    paragraphs: Vec<Lined>,
    /// What can close an issue: all text but code.
    said: Lined,
    /// The text and the inline code outside of links.
    named: Lined,
    visible: usize,
    pictures: Vec<(usize, String)>,
    /// The open `<details>` and comments.
    details: usize,
    in_comment: bool,
    in_code: bool,
    /// The text of each Mermaid block, with the line where it starts.
    drawings: Vec<Lined>,
    in_drawing: bool,
    links: usize,
    /// The quotes, lists, tables and headings around the place.
    around: usize,
    depth: usize,
    paragraph: Option<Lined>,
}

impl Scan {
    fn read(body: &str) -> Scan {
        let mut scan = Scan::default();
        let starts: Vec<usize> = body.match_indices('\n').map(|(at, _)| at).collect();
        let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_GFM;
        for (event, range) in Parser::new_ext(body, options).into_offset_iter() {
            let line = starts.partition_point(|end| *end < range.start) + 1;
            scan.event(event, line);
        }
        scan
    }

    fn event(&mut self, event: Event<'_>, line: usize) {
        match event {
            Event::Start(tag) => {
                self.block(&tag, line);
                self.depth += 1;
                self.start(tag, line);
            }
            Event::End(tag) => {
                self.depth = self.depth.saturating_sub(1);
                self.end(tag, line);
            }
            Event::Text(text) => self.text(&text, line),
            Event::Code(code) => {
                self.shown(&code);
                self.said.push("\0", line);
                self.name(&code, line);
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                // A tag inside a line hides no word from its number, but a link in it counts.
                let is_tag = !html.starts_with("<!--") && !html.contains("href");
                if !(is_tag && self.is_one_tag(&html)) {
                    self.said.push(&html, line);
                }
                let is_comment = self.in_comment || html.trim_start().starts_with("<!--");
                let shown = self.html(&html);
                // HTML before the heading is a block of its own, and a comment is none.
                if self.opening.blocks == 0 && !is_comment && !html.trim().is_empty() {
                    self.opening.blocks = 1;
                    self.opening.line = line;
                }
                if !shown.trim().is_empty() {
                    self.visible += shown.chars().count();
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                self.shown(" ");
                self.said.push("\n", line);
                self.named.push("\n", line);
                if let Some(paragraph) = &mut self.paragraph {
                    paragraph.push("\n", line);
                }
            }
            Event::Rule if self.depth == 0 => self.opening.blocks += 1,
            _ => {}
        }
    }

    /// Whether this is one tag and not a block of HTML with text in it.
    fn is_one_tag(&self, html: &str) -> bool {
        html.starts_with('<') && html.ends_with('>') && html.matches('<').count() == 1
    }

    /// Notes a block at the top, for the opening of the body.
    fn block(&mut self, tag: &Tag<'_>, line: usize) {
        let opening = &mut self.opening;
        if self.depth == 1 && matches!(tag, Tag::Item) && opening.blocks == 2 && opening.is_list {
            opening.bullets += 1;
        }
        if self.depth != 0 || matches!(tag, Tag::HtmlBlock) {
            return;
        }
        opening.blocks += 1;
        match (opening.blocks, tag) {
            (1, Tag::Heading { level, .. }) => {
                opening.is_heading = *level == HeadingLevel::H2;
                opening.line = line;
            }
            (1, _) => opening.line = line,
            (2, Tag::List(None)) => opening.is_list = true,
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>, line: usize) {
        match tag {
            Tag::Paragraph if self.around == 0 && self.details == 0 => {
                self.paragraph = Some(Lined::default());
            }
            Tag::CodeBlock(kind) => {
                self.in_code = true;
                self.in_drawing =
                    matches!(&kind, CodeBlockKind::Fenced(word) if word.trim() == "mermaid");
                if self.in_drawing {
                    self.drawings.push(Lined::default());
                }
            }
            Tag::Item => self.named.push("\n", line),
            Tag::Heading { .. } | Tag::BlockQuote(_) | Tag::List(_) | Tag::Table(_) => {
                self.around += 1;
            }
            Tag::Link { dest_url, .. } => {
                if is(ISSUE_ADDRESS, &dest_url) {
                    self.said.push(&format!("{dest_url} "), line);
                }
                self.links += 1;
            }
            Tag::Image { dest_url, .. } => {
                self.pictures.push((line, dest_url.into_string()));
                self.links += 1;
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd, line: usize) {
        match tag {
            TagEnd::Paragraph => self.paragraphs.extend(self.paragraph.take()),
            TagEnd::CodeBlock => self.in_code = false,
            TagEnd::Heading(_) | TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Table => {
                self.around = self.around.saturating_sub(1);
            }
            TagEnd::Link | TagEnd::Image => self.links = self.links.saturating_sub(1),
            // The words of two cells are two statements.
            TagEnd::TableCell => {}
            _ => return,
        }
        if !matches!(tag, TagEnd::Link | TagEnd::Image) {
            self.said.push("\0", line);
            self.named.push("\n", line);
        }
    }

    fn name(&mut self, text: &str, line: usize) {
        if self.links == 0 {
            self.named.push(text, line);
        }
    }

    fn shown(&mut self, text: &str) {
        if self.details == 0 {
            self.visible += text.chars().count();
        }
    }

    fn text(&mut self, text: &str, line: usize) {
        // A drawing shows as a picture, not as its text.
        if !self.in_drawing {
            self.shown(text);
        }
        if self.in_code {
            if let Some(drawing) = self.drawings.last_mut().filter(|_| self.in_drawing) {
                drawing.push(text, line);
            }
            return;
        }
        if self.opening.blocks == 1 && self.depth > 0 {
            self.opening.heading.push_str(text);
        }
        self.said.push(text, line);
        self.name(text, line);
        if self.links == 0
            && let Some(paragraph) = &mut self.paragraph
        {
            paragraph.push(text, line);
        }
    }

    /// The text of a piece of HTML that a reader sees without opening anything.
    fn html(&mut self, html: &str) -> String {
        let mut shown = String::new();
        let mut rest = html;
        while !rest.is_empty() {
            if self.in_comment {
                let Some((_, after)) = rest.split_once("-->") else {
                    break;
                };
                self.in_comment = false;
                rest = after;
                continue;
            }
            let at = rest.find('<').unwrap_or(rest.len());
            let (before, after) = (
                rest.get(..at).unwrap_or_default(),
                rest.get(at..).unwrap_or_default(),
            );
            if self.details == 0 {
                shown.push_str(before);
            }
            if let Some(comment) = after.strip_prefix("<!--") {
                self.in_comment = true;
                rest = comment;
                continue;
            }
            let tag = after.split_inclusive('>').next().unwrap_or_default();
            let name = tag.to_ascii_lowercase();
            if name.starts_with("<details") {
                self.details += 1;
            } else if name.starts_with("</details") {
                self.details = self.details.saturating_sub(1);
            }
            rest = after.get(tag.len()..).unwrap_or_default();
        }
        shown
    }
}

/// The sentences and paragraphs of a Markdown text that are longer than the limits. Code, quotes,
/// tables, lists, headings, links, `<details>` and Mermaid are not measured.
fn measured(paragraphs: &[Lined]) -> Vec<Fault> {
    let mut faults = Vec::new();
    for paragraph in paragraphs {
        let mut parts = vec![(0, String::new())];
        let mut at = 0;
        for line in paragraph.text.split_inclusive('\n') {
            if is(ISSUE_LINE, line) {
                at += line.len();
                parts.push((at, String::new()));
                continue;
            }
            if is(OWN_LINE, line) {
                parts.push((at, String::new()));
            }
            if let Some((_, part)) = parts.last_mut() {
                part.push_str(&line.replace('\n', " "));
            }
            at += line.len();
        }
        let mut count = 0;
        for (mut at, part) in parts {
            for sentence in whole(&part) {
                let words: Vec<&str> = sentence
                    .split_whitespace()
                    .filter(|word| word.chars().any(char::is_alphanumeric))
                    .collect();
                let start = at + sentence.len() - sentence.trim_start().len();
                at += sentence.len();
                count += usize::from(!words.is_empty());
                if words.len() > WORDS {
                    let first: Vec<&str> = words.iter().take(6).copied().collect();
                    faults.push(Fault {
                        line: paragraph.line(start),
                        text: format!(
                            "a sentence has {} words, and {WORDS} words is the most: \"{}…\". Next step: make two sentences or a list of it.",
                            words.len(),
                            first.join(" ")
                        ),
                    });
                }
            }
        }
        if count > SENTENCES {
            faults.push(Fault {
                line: paragraph.line(0),
                text: format!(
                    "a paragraph has {count} sentences, and {SENTENCES} sentences is the most. Next step: split it, or make a list of it."
                ),
            });
        }
    }
    faults
}

/// The sentences of a text; the dot of a short form ends none.
fn whole(text: &str) -> Vec<&str> {
    let mut found: Vec<&str> = Vec::new();
    let mut from = 0;
    let mut at = 0;
    let mut parts = sentences(text, &['.', '?', '!'], ")]\"'\u{201d}\u{2019}")
        .into_iter()
        .peekable();
    while let Some(part) = parts.next() {
        at += part.len();
        let last = part.split_whitespace().next_back().unwrap_or_default();
        let last = last.trim_start_matches(['(', '[', '"', '\'', '\u{201c}', '\u{2018}']);
        let goes_on = parts.peek().is_some_and(|next| {
            let is_capital = next.trim_start().starts_with(char::is_uppercase);
            SHORT_FORMS.contains(&last) || LAST_FORMS.contains(&last) && !is_capital
        });
        if !goes_on {
            found.extend(text.get(from..at));
            from = at;
        }
    }
    found
}

/// The words with their lines. One with a slash is an address, a path or a commit of another repository, and is left out.
fn plain_words(text: &Lined) -> Vec<(usize, &str)> {
    let mut at = 0;
    let mut words = Vec::new();
    for word in text.text.split_inclusive(char::is_whitespace) {
        if !word.contains('/') && !word.trim().is_empty() {
            words.push((text.line(at), word.trim()));
        }
        at += word.len();
    }
    words
}

/// The first label of a flowchart that GitHub does not break into lines at each size of the page.
fn cut_label(drawing: &str) -> Option<(usize, &str, usize)> {
    if !is(FLOWCHART, drawing) || is(PLAIN_LABELS, drawing) {
        return None;
    }
    let boxes = found(BOX, drawing).into_iter();
    let arrows = found(ARROW, drawing).into_iter();
    let texts = boxes
        .map(|one| (one, LINE_LETTERS))
        .chain(arrows.map(|one| (one, ARROW_LETTERS)));
    let cut = texts.filter_map(|((at, text), most)| {
        let before = drawing.get(..at)?;
        let is_setting = before.rfind("%%{") > before.rfind("}%%");
        let has_text = !is_setting && !is(NO_BOX, before.rsplit('\n').next()?);
        let is_long = has_text && longest_line(text) > most;
        is_long.then(|| (at, text.trim(), most))
    });
    cut.min_by_key(|(at, ..)| *at)
}

fn longest_line(text: &str) -> usize {
    let lines = text.split("<br").map(|line| {
        let line = line.trim_start_matches([' ', '\t', '/', '\\', '>', '"', '\n']);
        let line = line.trim_end_matches([' ', '\t', '/', '\\', '"', '\n']);
        let more = found(NO_LETTER, line).into_iter();
        let more: usize = more.map(|(_, one)| one.chars().count()).sum();
        line.chars().count().saturating_sub(more)
    });
    lines.max().unwrap_or(0)
}

/// Each fault of the body of a pull request. `not_default` says why a closing word cannot work.
pub(crate) fn faults(
    body: &str,
    root: &Path,
    not_default: Option<&str>,
    is_gitlab: bool,
) -> Vec<Fault> {
    let body = body.strip_prefix('\u{feff}').unwrap_or(body);
    let scan = Scan::read(body);
    let mut faults = measured(&scan.paragraphs);
    let mut fault = |line, text: String| faults.push(Fault { line, text });
    let opening = &scan.opening;
    if !(opening.is_heading
        && opening.heading.trim() == "Summary"
        && (1..=BULLETS).contains(&opening.bullets))
    {
        fault(
            opening.line.max(1),
            "the first block is not `## Summary` with 1 to 5 bullets. Next step: start with `## Summary` and up to 5 bullets on what changes for the user.".into(),
        );
    }
    for (name, what) in OWED {
        let is_line = |line: &str| {
            let line = line.trim_start_matches([' ', '#', '*', '-', '+', '_']);
            let head = line.get(..name.len());
            let rest = line.get(name.len()..).unwrap_or_default();
            let rest = rest.trim_matches(['*', '_', ' ']);
            // A heading has no colon.
            head.is_some_and(|head| head.eq_ignore_ascii_case(name))
                && (rest.is_empty() || rest.starts_with(':'))
        };
        if !body.lines().any(is_line) {
            fault(
                1,
                format!("no line starts with `{name}:`. Next step: add it and say {what}."),
            );
        }
    }
    if scan.visible > VISIBLE {
        fault(
            1,
            format!(
                "the body has {} visible characters, and {VISIBLE} visible characters is the most. Next step: cut it, or put the detail in `<details>`.",
                scan.visible
            ),
        );
    }
    for (at, line) in body.lines().enumerate() {
        let length = line.chars().count();
        if length > LINE {
            fault(
                at + 1,
                format!(
                    "this line has {length} characters, and {LINE} is the most. Next step: break it."
                ),
            );
        }
        if is(HOME, line) {
            fault(
                at + 1,
                "this is a path of a home folder, which names a person or a machine. Next step: write the path from the project root, or a web route with its host, such as `example.com/home/settings/profile`.".into(),
            );
        }
        if is(UNFILLED, line) {
            fault(
                at + 1,
                format!(
                    "the `{FILL}` line is not filled in. Next step: write the text in its place."
                ),
            );
        }
    }
    if let Some(why) = not_default {
        let closing = if is_gitlab { GITLAB_CLOSING } else { CLOSING };
        for (at, said) in found(closing, &scan.said.text) {
            fault(
                scan.said.line(at),
                format!(
                    "`{}` closes an issue only from a request into the default branch, and {why}. Next step: write `Refs #N`.",
                    one_line(said)
                ),
            );
        }
    }
    let words = plain_words(&scan.named);
    let text: Vec<&str> = words.iter().map(|(_, word)| *word).collect();
    for name in named_commits::unheld(root, &text.join(" ")) {
        let place = words.iter().find(|(_, word)| word.contains(&name));
        fault(
            place.map_or(1, |(line, _)| *line),
            format!(
                "the text names the commit {name}, which no branch or tag of this clone holds, as after a rebase, a squash or an amend, so a reader does not find it. Next step: name the commit that holds the change now, or say in words what it did."
            ),
        );
    }
    for (line, word) in &words {
        if private_text::names_a_session(word) {
            fault(
                *line,
                "this is the ID of an agent session, which leads nowhere for a reader. Next step: leave it out.".into(),
            );
        }
    }
    for drawing in scan.drawings.iter().filter(|_| !is_gitlab) {
        if let Some((at, label, most)) = cut_label(&drawing.text) {
            fault(
                drawing.line(at),
                format!(
                    "GitHub can cut off the label \"{}\" of this flowchart. Next step: break it with <br/> into lines of at most {most} letters.",
                    one_line(label)
                ),
            );
        }
    }
    for (line, address) in &scan.pictures {
        let is_local = !address.contains("://") && !address.starts_with("data:");
        let file = address.split(['?', '#']).next().unwrap_or_default();
        let decoded = git::name_of(file);
        let is_file = |name: &str| root.join(name).is_file();
        if is_local && !is_file(file) && !decoded.as_deref().is_some_and(is_file) {
            fault(
                *line,
                format!(
                    "the picture {} is not a file of this folder. Next step: add the file, or give its address.",
                    one_line(address)
                ),
            );
        }
    }
    faults.sort();
    faults.dedup();
    faults
}

/// The first criteria file that the branch adds over `base` up to `head` and that draws how the program works: the body
/// carries that drawing. A plan is owed for each change that adds or takes away a file, and it draws the way or says
/// why the way stays. A branch with no base or no shared commit owes none; a file that cannot be read is an error.
pub(crate) fn drawing_owed(root: &Path, base: &str, head: &str) -> Result<Option<String>, String> {
    let name = branch_name(base);
    let start = git::resolve(root, &format!("refs/remotes/origin/{name}"))
        .or_else(|_| git::resolve(root, base));
    let (Ok(start), Ok(head)) = (start, git::resolve(root, head)) else {
        return Ok(None);
    };
    let Ok(from) = git::merge_base(root, &start, &head) else {
        return Ok(None);
    };
    let changed =
        crate::regression_run::changed(root, &from, &head).map_err(|error| error.to_string())?;
    // One batch reads all files, so the reason names each plan among them.
    let unread = |error: git::GitError| {
        let files = changed.iter().filter(|file| file.ends_with(".json"));
        let plans: Vec<&str> = files
            .clone()
            .filter(|file| file.ends_with("criteria.json"))
            .map(String::as_str)
            .collect();
        let shown = if plans.is_empty() {
            files.map(String::as_str).collect()
        } else {
            plans
        };
        format!("the plan `{}`: {}", shown.join("`, `"), error.0)
    };
    let plans = plans_at(root, &head, &changed).map_err(unread)?;
    let names: Vec<String> = plans.iter().map(|(_, name, _)| name.clone()).collect();
    let before = git::texts_at(root, &from, &names).map_err(unread)?;
    Ok(plans.into_iter().find_map(|(file, name, body)| {
        let is_old = before.iter().any(|(old, _)| *old == name);
        let text = String::from_utf8(body).ok().filter(|_| !is_old)?;
        let reading = criteria::judge(&text, Moment::Plan, &Facts::default());
        let flow = reading.header().and_then(|one| one.flow().cloned());
        matches!(flow, Some(Flow::Drawn { .. })).then_some(file)
    }))
}

/// The criteria files among the `changed` files that `rev` holds, each with its name and its bytes. One batch reads all.
fn plans_at(
    root: &Path,
    rev: &str,
    changed: &BTreeSet<String>,
) -> Result<Vec<(String, String, Vec<u8>)>, git::GitError> {
    let named: Vec<(&String, String)> = changed
        .iter()
        .filter(|file| file.ends_with(".json"))
        .filter_map(|file| Some((file, git::name_of(file)?)))
        .collect();
    let names: Vec<String> = named.iter().map(|(_, name)| name.clone()).collect();
    let mut texts: BTreeMap<String, Vec<u8>> =
        git::texts_at(root, rev, &names)?.into_iter().collect();
    Ok(named
        .into_iter()
        .filter_map(|(file, name)| {
            let body = texts.remove(&name)?;
            crate::stored_proof::is_criteria(file, &body).then(|| (file.clone(), name, body))
        })
        .collect())
}

/// The fault of a body that leaves out the drawing of the plan `file`.
pub(crate) fn undrawn(body: &str, file: &str) -> Option<Fault> {
    Scan::read(body).drawings.is_empty().then(|| Fault {
        line: 1,
        text: format!(
            "the plan `{file}` draws how the program works, and the body draws nothing. Next step: put its drawings in `mermaid` blocks under `How it works:`, as `hard-eng request write` prints them."
        ),
    })
}

/// Why a closing word cannot work in a request into `base`; none when `base` is the default branch.
pub(crate) fn not_default(root: &Path, base: Option<&str>) -> Option<String> {
    let Some(base) = base else {
        return Some(
            "this command does not name the base (add `--base` with the base the request already has)"
                .into(),
        );
    };
    let default = match git::origin_default(root) {
        Ok(Some(default)) => default,
        Ok(None) => return Some(
            "the default branch of `origin` is not known (run `git remote set-head origin --auto`)"
                .into(),
        ),
        Err(why) => return Some(format!("git does not name the default branch: {}", why.0)),
    };
    let named = branch_name(base);
    (named != default).then(|| format!("the base is `{named}` and not `{default}`"))
}

fn branch_name(base: &str) -> &str {
    let base = base.strip_prefix("refs/heads/").unwrap_or(base);
    let base = base.strip_prefix("refs/remotes/").unwrap_or(base);
    base.strip_prefix("origin/").unwrap_or(base)
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    if let ["closes", rest @ ..] = words {
        return crate::closes::command(rest);
    }
    let Some((action, mut flags)) = words.split_first().map(|(action, rest)| {
        let pairs = rest.as_chunks::<2>();
        let mut flags = BTreeMap::new();
        let is_whole = pairs.1.is_empty()
            && pairs
                .0
                .iter()
                .all(|[flag, value]| flags.insert(*flag, *value).is_none());
        (*action, if is_whole { flags } else { BTreeMap::new() })
    }) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let root = PathBuf::from(flags.remove("--root").unwrap_or("."));
    let base = flags.remove("--base");
    let file = flags.remove("--file");
    let done = match (action, base, file) {
        _ if !flags.is_empty() => None,
        ("write", Some(base), None) => Some(write(&root, base)),
        ("check", Some(base), Some(file)) => Some(check(&root, base, file)),
        _ => None,
    };
    match done {
        Some(Ok(true)) => ExitCode::SUCCESS,
        Some(Ok(false)) => ExitCode::FAILURE,
        Some(Err(why)) => {
            eprintln!("hard-eng: {why}");
            ExitCode::FAILURE
        }
        None => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn check(root: &Path, base: &str, file: &str) -> Result<bool, String> {
    let body = std::fs::read_to_string(file).map_err(|error| {
        format!("{file}: {error}. Next step: give the file of the body as --file.")
    })?;
    let mut faults = faults(&body, root, not_default(root, Some(base)).as_deref(), false);
    let owed = drawing_owed(root, base, "HEAD")?;
    faults.extend(owed.and_then(|file| undrawn(&body, &file)));
    for fault in &faults {
        eprintln!("{fault}");
    }
    if faults.is_empty() {
        println!("hard-eng request check: the body passes");
    } else {
        eprintln!("hard-eng request check: {} faults", faults.len());
    }
    Ok(faults.is_empty())
}

fn write(root: &Path, base: &str) -> Result<bool, String> {
    let told = |error: git::GitError| error.0;
    let name = branch_name(base);
    let start = git::resolve(root, &format!("refs/remotes/origin/{name}"))
        .or_else(|_| git::resolve(root, base))
        .map_err(told)?;
    let from = git::compared(root, &start).map_err(told)?.from;
    let [outcomes, undos, assumed, flows] = criteria_texts(root, &from)?;
    let mut body = String::from("## Summary\n\n");
    if outcomes.is_empty() {
        body.push_str(&format!("- {FILL} what changes for the user\n"));
    }
    for outcome in outcomes.iter().take(BULLETS) {
        body.push_str(&bullet(outcome));
    }
    if outcomes.len() > BULLETS {
        eprintln!(
            "hard-eng request write: {} criteria files, and the summary holds the first {BULLETS}. Next step: merge the bullets that belong together.",
            outcomes.len()
        );
    }
    if !assumed.is_empty() {
        body.push_str("\nDecided here, because nobody had stated it:\n\n");
        assumed.iter().for_each(|rule| body.push_str(&bullet(rule)));
    }
    if !flows.is_empty() {
        body.push_str("\nHow it works:\n");
        flows.iter().for_each(|flow| body.push_str(flow));
    }
    body.push_str("\nUndo:");
    if undos.is_empty() {
        body.push_str(" revert the merge commit.\n");
    } else {
        body.push_str("\n\n");
        undos.iter().for_each(|undo| body.push_str(&bullet(undo)));
    }
    let parts = crate::design::new_parts(root, &from, "HEAD").map_err(|why| why.0)?;
    if !parts.is_empty() {
        body.push_str("\nNew in the design library:\n\n");
        parts
            .iter()
            .for_each(|(name, _)| body.push_str(&bullet(name)));
    }
    body.push_str(&format!("\nNot checked: {FILL} what no check covers\n"));
    let word = if not_default(root, Some(base)).is_none() {
        "Closes"
    } else {
        "Refs"
    };
    let all = git::messages(root, &from, true).map_err(told)?;
    let own = git::messages(root, &from, false).map_err(told)?;
    let closed = numbers(CLOSED_ISSUE, &all);
    let mut named = numbers(NAMED_ISSUE, &own);
    // A bare number of 6 or 8 digits is a colour.
    named.retain(|number| ![6, 8].contains(&number.to_string().len()));
    named.extend(numbers(REFERRED_ISSUE, &all));
    named.extend(&closed);
    if !named.is_empty() {
        body.push('\n');
    }
    for number in named {
        let word = if closed.contains(&number) {
            word
        } else {
            // `request closes` turns each `Refs` into `Closes`.
            "See"
        };
        body.push_str(&format!("{word} #{number}\n"));
    }
    // The pictures are a help: a fault of theirs stops no body.
    let (screens, uploads) = crate::request_pictures::part(root, &from).unwrap_or_else(|why| {
        eprintln!("hard-eng request write: the part Screens is left out: {why}");
        Default::default()
    });
    body.push_str(&screens);
    if let Err(error) = crate::start::as_it_is(&body) {
        return Err(format!("the body cannot be printed: {error}"));
    }
    let not_default = not_default(root, Some(base));
    let mut told = faults(&body, root, not_default.as_deref(), false);
    let owed = drawing_owed(root, base, "HEAD")?;
    told.extend(owed.and_then(|file| undrawn(&body, &file)));
    for fault in told {
        if !fault.text.contains(FILL) {
            eprintln!("hard-eng request write: {fault}");
        }
    }
    if !uploads.is_empty() {
        eprintln!(
            "hard-eng request write: the pictures of the part Screens are on this machine. Next step: open the request with gh 2.99 or newer and these options too:{uploads}"
        );
    }
    Ok(true)
}

/// The issue number that stands last in each match.
fn numbers(pattern: &'static str, text: &str) -> BTreeSet<u32> {
    let numbers = found(pattern, text).into_iter().filter_map(|(_, one)| {
        let start = one.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        one.get(start..)?.parse().ok()
    });
    numbers.collect()
}

/// One bullet, on lines that are short enough.
fn bullet(text: &str) -> String {
    let mut lines = String::from("-");
    let mut length = 0;
    for word in one_line(text).split_whitespace() {
        if length + word.len() > LINE / 2 && length > 0 {
            lines.push_str("\n ");
            length = 0;
        }
        lines.push(' ');
        lines.push_str(word);
        length += word.len() + 1;
    }
    lines.push('\n');
    lines
}

/// Stands in the scope of a plan before what the agent decided with nobody's word.
const ASSUMED: &str = "Assumed:";

/// The outcome, the undo and the assumed rules of each criteria file that the branch adds or edits.
fn criteria_texts(root: &Path, from: &str) -> Result<[Vec<String>; 4], String> {
    let told = |error: git::GitError| error.0;
    let facts = Facts::default();
    let [mut outcomes, mut undos, mut assumed, mut flows]: [Vec<String>; 4] = Default::default();
    let head = git::resolve(root, "HEAD").map_err(told)?;
    let changed =
        crate::regression_run::changed(root, from, &head).map_err(|error| error.to_string())?;
    for (file, _, body) in plans_at(root, &head, &changed).map_err(told)? {
        let text = std::str::from_utf8(&body).map_err(|_| format!("{file}: it is not UTF-8"))?;
        let reading = criteria::judge(text, Moment::Plan, &facts);
        let Some(header) = reading.header() else {
            let why = reading.faults().first();
            let why = why
                .map(crate::plan_text::criteria_fault)
                .unwrap_or_default();
            return Err(format!("{file}: {why}"));
        };
        outcomes.push(header.outcome().to_owned());
        flows.extend(header.flow().map(flow_text));
        let rules = header.scope().split(ASSUMED).skip(1).map(str::trim);
        assumed.extend(rules.filter(|rule| !rule.is_empty()).map(str::to_owned));
        if !undos.iter().any(|undo| undo == header.undo()) {
            undos.push(header.undo().to_owned());
        }
    }
    Ok([outcomes, undos, assumed, flows])
}

/// What the body check would refuse in the part How it works, told when the plan is judged.
pub(crate) fn flow_faults(root: &Path, flow: &Flow) -> Vec<String> {
    let body = format!(
        "## Summary\n\n- A change.\n\nHow it works:\n{}\nUndo: revert the merge commit.\n\nNot checked: nothing.\n",
        flow_text(flow)
    );
    let faults = faults(&body, root, None, false).into_iter();
    faults
        .map(|fault| format!("flow: {}", fault.text))
        .collect()
}

/// How it works, in the body: the way before and the new way, or why it stays.
fn flow_text(flow: &Flow) -> String {
    let drawing =
        |name: &str, text: &str| format!("\n{name}:\n\n```mermaid\n{}\n```\n", text.trim());
    match flow {
        Flow::Same(said) => format!("\n{said}\n"),
        Flow::Drawn { before, after } => {
            let before = before.as_deref().map(|text| drawing("Before", text));
            before.unwrap_or_default() + &drawing("After", after)
        }
    }
}
