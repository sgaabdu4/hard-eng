//! Class names that Tailwind 4 knows nothing of, so that they draw nothing: a colour that the project does not define,
//! and the opacity names of Tailwind 3.

use crate::design_parts::{self as parts, nodes};
use crate::git;
use crate::work::CheckError;
use std::collections::BTreeSet;
use std::path::Path;
use tree_sitter::Node;

const STYLES: [&str; 5] = ["*.css", "*.scss", "*.sass", "*.less", "*.pcss"];
const SETTINGS: [&str; 2] = ["tailwind.config.*", "*/tailwind.config.*"];
/// The start of a class that takes a colour. A longer one stands before the one that it begins with.
const LOOKS: [&str; 21] = [
    "bg",
    "text-shadow",
    "text",
    "border-x",
    "border-y",
    "border-t",
    "border-r",
    "border-b",
    "border-l",
    "border-s",
    "border-e",
    "border",
    "ring-offset",
    "ring",
    "fill",
    "stroke",
    "outline",
    "divide",
    "accent",
    "caret",
    "decoration",
];
/// Tailwind 3 had `bg-opacity-50`. Tailwind 4 writes `bg-black/50`.
const FADED: [&str; 6] = ["bg", "text", "border", "ring", "divide", "placeholder"];
/// The colours that Tailwind brings with it. `ui-typed-values` stops these.
const PALETTE: [&str; 26] = [
    "slate", "gray", "zinc", "neutral", "stone", "mauve", "olive", "mist", "taupe", "red",
    "orange", "amber", "yellow", "lime", "green", "emerald", "teal", "cyan", "sky", "blue",
    "indigo", "violet", "purple", "fuchsia", "pink", "rose",
];
/// Styles and plugins that define no colour. One that ends with `/` stands for all below it.
const PLAIN: [&str; 7] = [
    "tailwindcss",
    "tailwindcss/",
    "tailwindcss-animate",
    "tw-animate-css",
    "@tailwindcss/",
    "@fontsource/",
    "@fontsource-variable/",
];
const FONTS: &str = "https://fonts.googleapis.com/";
/// Functions that take class names.
const JOINERS: [&str; 9] = [
    "cn",
    "clsx",
    "cx",
    "cva",
    "tv",
    "tw",
    "twMerge",
    "twJoin",
    "classNames",
];
/// Classes of one word that stand beside others.
const SINGLE: [&str; 22] = [
    "absolute",
    "block",
    "border",
    "fixed",
    "flex",
    "grid",
    "group",
    "hidden",
    "inline",
    "isolate",
    "italic",
    "outline",
    "peer",
    "relative",
    "ring",
    "rounded",
    "shadow",
    "static",
    "sticky",
    "transition",
    "truncate",
    "underline",
];
/// The ends of the classes that Tailwind has without a colour: `base` of `text-base`.
const PLAIN_ENDS: [&str; 51] = [
    "black",
    "white",
    "auto",
    "balance",
    "base",
    "bottom",
    "center",
    "clip",
    "clone",
    "collapse",
    "contain",
    "cover",
    "current",
    "dashed",
    "dotted",
    "double",
    "ellipsis",
    "end",
    "fixed",
    "from-font",
    "hidden",
    "inherit",
    "initial",
    "inset",
    "justify",
    "left",
    "lg",
    "local",
    "md",
    "no-repeat",
    "none",
    "nowrap",
    "pretty",
    "radial",
    "repeat",
    "right",
    "scroll",
    "separate",
    "slice",
    "sm",
    "solid",
    "start",
    "top",
    "transparent",
    "wavy",
    "wrap",
    "x",
    "xl",
    "xs",
    "y",
    "conic",
];
/// The starts of longer ones: `linear-` of `bg-linear-to-r`.
const PLAIN_STARTS: [&str; 18] = [
    "be-",
    "blend-",
    "bottom-",
    "bs-",
    "clip-",
    "conic-",
    "gradient-",
    "left-",
    "linear-",
    "offset-",
    "origin-",
    "radial-",
    "repeat-",
    "right-",
    "spacing-",
    "top-",
    "x-",
    "y-",
];

/// What the style files of a project that uses Tailwind 4 define.
pub(crate) struct Names {
    colours: BTreeSet<String>,
    /// The first words of the colours: `brand` of `brand-500`.
    families: BTreeSet<String>,
    /// The ends of all variables: `ui-base` of `--text-ui-base`.
    others: BTreeSet<String>,
    /// The classes and the utilities that the style files write out.
    classes: BTreeSet<String>,
    /// The starts of utilities with an open end: `scrim-` of `@utility scrim-*`.
    open: Vec<String>,
    /// The ends that a nested rule adds to a class.
    ends: BTreeSet<String>,
}

fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_')
}

fn name_at(text: &str) -> &str {
    let end = text.find(|c| !is_name(c)).unwrap_or(text.len());
    text.get(..end).unwrap_or_default()
}

/// The text without its comments. `/*` in quotes, as in `"../src/*.tsx"`, starts none.
fn code_of(text: &str) -> String {
    let mut code = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['/', '"', '\'']) {
        code.push_str(rest.get(..at).unwrap_or_default());
        let from = rest.get(at..).unwrap_or_default();
        let length = if from.starts_with("/*") {
            code.push(' ');
            rest = from
                .get(2..)
                .and_then(|from| from.split_once("*/"))
                .map_or("", |(_, after)| after);
            continue;
        } else if from.starts_with('/') {
            1
        } else {
            // A quote without an end in its line is a plain sign.
            let mark = from.chars().next().unwrap_or('"');
            let line = from.lines().next().unwrap_or_default();
            line.get(1..)
                .and_then(|line| line.find(mark))
                .map_or(1, |end| end + 2)
        };
        code.push_str(from.get(..length).unwrap_or_default());
        rest = from.get(length..).unwrap_or_default();
    }
    code.push_str(rest);
    code
}

/// Whether what a style file names defines no colour that is not read: a known package, or one of the read files.
fn is_plain(from: &str) -> bool {
    from.starts_with(FONTS)
        || PLAIN
            .iter()
            .any(|name| from == *name || name.ends_with('/') && from.starts_with(name))
}

/// The path that `from` names, seen from `file`.
fn beside(file: &str, from: &str) -> String {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in from.split('/') {
        match part {
            "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// What stands in quotes behind each of these words.
fn quoted<'t>(code: &'t str, word: &str) -> Vec<&'t str> {
    let after = code.split(word).skip(1);
    after
        .filter_map(|rest| {
            let rest = rest.trim_start();
            let rest = rest.strip_prefix("url(").unwrap_or(rest);
            let mark = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            rest.get(1..)?.split(mark).next()
        })
        .collect()
}

impl Names {
    /// `None`: the project does not use Tailwind 4, or colours can come from a file that is not read.
    pub(crate) fn of(root: &Path) -> Result<Option<Names>, CheckError> {
        let read = |file: &String| std::fs::read_to_string(root.join(file)).unwrap_or_default();
        // Each file has the empty word, so Git is asked once.
        let places = [STYLES.as_slice(), &SETTINGS].concat();
        let files = git::files_now_holding(root, &[""], &places)?;
        if files.iter().any(|file| file.contains("tailwind.config.")) {
            return Ok(None);
        }
        let mut is_used = false;
        let mut names = Names {
            colours: BTreeSet::new(),
            families: BTreeSet::new(),
            others: BTreeSet::new(),
            classes: BTreeSet::new(),
            open: Vec::new(),
            ends: BTreeSet::new(),
        };
        for file in &files {
            let code = code_of(&read(file));
            let from = quoted(&code, "@import");
            is_used |= from
                .iter()
                .any(|from| *from == "tailwindcss" || from.starts_with("tailwindcss/"));
            let is_known = from.iter().all(|from| {
                is_plain(from) || from.starts_with('.') && files.contains(&beside(file, from))
            }) && quoted(&code, "@plugin").iter().all(|from| is_plain(from));
            if code.contains("@config") || !is_known {
                return Ok(None);
            }
            names.add(&code);
        }
        Ok((is_used && !names.colours.is_empty()).then_some(names))
    }

    fn add(&mut self, code: &str) {
        for rest in code.split("--").skip(1) {
            let name = name_at(rest);
            let after = rest.get(name.len()..).unwrap_or_default();
            if !after.trim_start().starts_with(':') {
                continue;
            }
            if let Some(colour) = name.strip_prefix("color-") {
                let family = colour.split('-').next().unwrap_or(colour);
                self.families.insert(family.to_owned());
                self.colours.insert(colour.to_owned());
            } else {
                let ends = name.match_indices('-');
                self.others
                    .extend(ends.filter_map(|(at, _)| name.get(at + 1..).map(str::to_owned)));
            }
        }
        // `.bg-brand\/50` is a class with a share of its own.
        for rest in code.replace("\\/", "/").split('.').skip(1) {
            let end = rest.find(|c| !is_name(c) && c != '/');
            let class = rest.get(..end.unwrap_or(rest.len()));
            self.classes.extend(class.map(str::to_owned));
        }
        // `&-wave` in `.bg-brand` makes `.bg-brand-wave`.
        for rest in code.split("&-").skip(1) {
            self.ends.insert(format!("-{}", name_at(rest)));
        }
        for rest in code.split("@utility").skip(1) {
            let name = name_at(rest.trim_start());
            if rest
                .trim_start()
                .get(name.len()..)
                .is_some_and(|rest| rest.starts_with('*'))
            {
                self.open.push(name.to_owned());
            } else {
                self.classes.insert(name.to_owned());
            }
        }
    }

    /// Whether the class looks like a colour of the project and is none.
    fn lacks(&self, class: &str) -> bool {
        let Some(colour) = colour_of(class) else {
            return false;
        };
        let family = colour.split('-').next().unwrap_or(colour);
        self.families.contains(family)
            && !self.colours.contains(colour)
            && !self.others.contains(colour)
            && !self.classes.contains(class)
            && !self
                .open
                .iter()
                .any(|start| class.starts_with(start.as_str()))
            && !self.ends.iter().any(|end| class.ends_with(end.as_str()))
            && !is_of_tailwind(colour)
    }
}

/// `brand-500` of `bg-brand-500/20`.
fn colour_of(class: &str) -> Option<&str> {
    let class = class.split('/').next()?;
    let colour = LOOKS
        .iter()
        .find_map(|look| class.strip_prefix(look)?.strip_prefix('-'))?;
    let is_word = colour.starts_with(|c: char| c.is_ascii_lowercase())
        && !colour.ends_with('-')
        && colour.chars().all(is_name);
    is_word.then_some(colour)
}

fn is_of_tailwind(colour: &str) -> bool {
    let is_shade = colour.split_once('-').is_some_and(|(family, shade)| {
        PALETTE.contains(&family) && shade.chars().all(|c| c.is_ascii_digit())
    });
    is_shade
        || PLAIN_ENDS.contains(&colour)
        || PLAIN_STARTS.iter().any(|start| colour.starts_with(start))
}

/// `bg-opacity-50`.
fn is_faded(class: &str) -> bool {
    class.split_once("-opacity-").is_some_and(|(look, share)| {
        FADED.contains(&look) && !share.is_empty() && share.chars().all(|c| c.is_ascii_digit())
    })
}

/// The class without the conditions before it: `bg-card` of `md:[&>li:first-child]:bg-card!`. `None`: a piece of one.
fn bare(word: &str) -> Option<&str> {
    let (mut depth, mut from) = (0_i32, 0);
    for (at, c) in word.char_indices() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth -= 1,
            ':' if depth == 0 => from = at + 1,
            _ => {}
        }
        if depth < 0 {
            return None;
        }
    }
    let class = word.get(from..).filter(|_| depth == 0)?;
    Some(class.trim_matches('!'))
}

/// How sure it is that a text of the script holds class names.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Class,
    /// It is one when it is a list of classes by its look.
    Perhaps,
    /// So too, or when a text beside it holds a class.
    Beside,
    Other,
}

/// `className`, `BADGE_CLASSES`, `rowClass`.
fn is_for_classes(name: &str) -> bool {
    let name = name.trim_matches(['"', '\'']).to_ascii_lowercase();
    name.contains("classname") || name.ends_with("class") || name.ends_with("classes")
}

/// `id`, `testId`, `variant`: what stands there is the name of a thing, and no class.
fn is_for_a_name(key: &str) -> bool {
    let key = key.trim_matches(['"', '\'']);
    // The last word, so that `solid` and `invalid` are no `id`.
    let end = key.rfind(|c: char| !c.is_ascii_lowercase());
    let word = end.map_or(key, |at| key.get(at..).unwrap_or_default());
    let word = word.trim_start_matches(['-', '_']).to_ascii_lowercase();
    let names = [
        "id", "key", "kind", "name", "slug", "type", "value", "variant",
    ];
    names.contains(&word.as_str())
}

fn place_of(source: &str, fragment: Node<'_>) -> Place {
    let Some(holder) = fragment.parent() else {
        return Place::Other;
    };
    let named = |node: Node<'_>, field: &str| {
        node.child_by_field_name(field)
            .map_or("", |name| parts::text(source, name))
    };
    // `cn` of `cn("flex")` and of `styles.cn("flex")`.
    let called = |arguments: Node<'_>| {
        let call = arguments
            .parent()
            .map_or("", |call| named(call, "function"));
        call.rsplit('.').next().unwrap_or(call)
    };
    let mut below = holder;
    let mut is_value = true;
    for (step, node) in std::iter::successors(holder.parent(), Node::parent).enumerate() {
        let from = std::mem::replace(&mut below, node);
        match node.kind() {
            "import_statement" | "export_statement" | "literal_type" | "switch_case"
                if step == 0 =>
            {
                return Place::Other;
            }
            "binary_expression"
                if step == 0 && matches!(named(node, "operator"), "==" | "===" | "!=" | "!==") =>
            {
                return Place::Other;
            }
            // `cn({ "bg-card": isOn })`. Elsewhere a key is the name of a look, as in `{ "outline-button": "border" }`.
            "pair" if step == 0 && node.child_by_field_name("key") == Some(holder) => {
                let group = node.parent().and_then(|object| object.parent());
                let call = group
                    .filter(|group| group.kind() == "arguments")
                    .map_or("", called);
                let is_class = JOINERS.contains(&call) && !matches!(call, "cva" | "tv");
                return if is_class { Place::Class } else { Place::Other };
            }
            "object" => is_value = false,
            "pair" => match named(node, "key") {
                "defaultVariants" | "compoundVariants" => return Place::Other,
                key if is_for_classes(key) => return Place::Class,
                key if is_value && is_for_a_name(key) => return Place::Other,
                _ => {}
            },
            // `LOOKS["outline-button"]`
            "subscript_expression" if node.child_by_field_name("index") == Some(from) => {
                return Place::Other;
            }
            // `["outline-button"].includes(look)`
            "member_expression" if matches!(named(node, "property"), "includes" | "indexOf") => {
                return Place::Other;
            }
            "jsx_attribute" => {
                let name = node
                    .named_child(0)
                    .map_or("", |name| parts::text(source, name));
                return if is_for_classes(name) {
                    Place::Class
                } else {
                    Place::Other
                };
            }
            "arguments" => {
                return if JOINERS.contains(&called(node)) {
                    Place::Class
                } else {
                    Place::Perhaps
                };
            }
            "variable_declarator" if is_for_classes(named(node, "name")) => return Place::Class,
            "assignment_expression" | "object_assignment_pattern" | "assignment_pattern"
                if is_for_classes(named(node, "left")) =>
            {
                return Place::Class;
            }
            "statement_block" => break,
            _ => {}
        }
    }
    Place::Beside
}

/// Whether a text is a list of classes by its look: two or more words, and each is written like one.
fn is_list(text: &str) -> bool {
    let is_class = |word: &str| {
        let class = bare(word).unwrap_or(word);
        SINGLE.contains(&class)
            || class.contains('-')
                && class.starts_with(|c: char| c.is_ascii_lowercase() || c == '-')
    };
    text.split_whitespace().count() > 1 && text.split_whitespace().all(is_class)
}

/// Whether a text beside this one, in the same object or list, holds a colour class that the project has.
fn has_class_beside(source: &str, fragment: Node<'_>, names: &Names) -> bool {
    let holder = fragment.parent();
    let outer = holder.and_then(|holder| holder.parent());
    let group = match outer.map(|outer| outer.kind()) {
        Some("pair") => outer.and_then(|pair| pair.parent()),
        Some("array") => outer,
        _ => None,
    };
    let Some(group) = group else {
        return false;
    };
    let mut cursor = group.walk();
    group.named_children(&mut cursor).any(|one| {
        let value = one.child_by_field_name("value").unwrap_or(one);
        let mut words = parts::text(source, value)
            .trim_matches(['"', '\'', '`'])
            .split_whitespace();
        value.kind().contains("string")
            && words.any(|word| {
                let colour = bare(word).and_then(colour_of);
                colour.is_some_and(|colour| names.colours.contains(colour))
            })
    })
}

/// The words of a text with their rows. A word that touches a `${…}` is only a piece of one.
fn words<'s>(source: &'s str, fragment: Node<'_>) -> Vec<(usize, &'s str)> {
    let text = parts::text(source, fragment);
    let is_open = |beside: Option<Node<'_>>| {
        beside.is_some_and(|beside| beside.kind() == "template_substitution")
    };
    let (starts_open, ends_open) = (
        is_open(fragment.prev_sibling()),
        is_open(fragment.next_sibling()),
    );
    let mut found = Vec::new();
    let mut at = 0;
    for piece in text.split_inclusive(char::is_whitespace) {
        let word = piece.trim_end();
        let end = at + word.len();
        let is_piece = (at == 0 && starts_open) || (end == text.len() && ends_open);
        if !word.is_empty() && !is_piece {
            let above = text.get(..at).unwrap_or_default().matches('\n').count();
            found.push((fragment.start_position().row + above, word));
        }
        at += piece.len();
    }
    found
}

/// The lines, counted from 1, with a class that draws nothing. The style files are read when a class can be one.
pub(crate) fn lines<'n>(
    path: &str,
    source: &str,
    names: impl Fn() -> Result<Option<&'n Names>, CheckError>,
) -> Result<BTreeSet<u32>, CheckError> {
    let mut found = BTreeSet::new();
    let Some(tree) = parts::script(path).and_then(|grammar| parts::parse(source, &grammar)) else {
        return Ok(found);
    };
    for fragment in nodes(tree.root_node()) {
        if fragment.kind() != "string_fragment" {
            continue;
        }
        for (row, word) in words(source, fragment) {
            let Some(class) = bare(word) else { continue };
            if !is_faded(class) && colour_of(class).is_none() {
                continue;
            }
            let place = place_of(source, fragment);
            let is_list = place == Place::Class || is_list(parts::text(source, fragment));
            if place == Place::Other || place == Place::Perhaps && !is_list {
                break;
            }
            let Some(names) = names()? else {
                return Ok(found);
            };
            if !is_list && !has_class_beside(source, fragment, names) {
                break;
            }
            // A mail can write its own styles beside its text.
            let is_own = || source.contains(&format!(".{class}"));
            if (is_faded(class) && !names.classes.contains(class) || names.lacks(class))
                && !is_own()
            {
                found.insert(u32::try_from(row + 1).unwrap_or(u32::MAX));
            }
        }
    }
    Ok(found)
}
