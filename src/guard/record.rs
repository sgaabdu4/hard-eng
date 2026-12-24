use super::shell::{Call, Reading, Word};
use super::{Refusal, program, unwrap};
use crate::approval;
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang;

const WRITERS: [&str; 16] = [
    "chmod", "cp", "dd", "install", "ln", "mkdir", "mv", "rm", "rmdir", "rsync", "sed", "shred",
    "tee", "touch", "truncate", "unlink",
];
const LANGUAGES: [&str; 7] = ["bun", "deno", "node", "perl", "php", "python", "ruby"];
const CLIENTS: [&str; 2] = ["claude", "codex"];

/// Refuses to make an answer of the person: by the hook, by a client that gets the words, or by a file.
pub(super) fn judge(source: &str, reading: &Reading, made: &Call) -> Option<Refusal> {
    let mut call = made.clone();
    unwrap(&mut call, &mut Vec::new());
    let first = call.words.first().map_or("", |first| program(&first.text));
    let words = call.words.get(1..).unwrap_or_default();
    let mut texts = words.iter().chain(&call.input);
    let is_forged = match first {
        "hard-eng" => words.first().is_some_and(|word| word.text == "hook"),
        _ if CLIENTS.contains(&first) => texts.any(|word| approval::reads_as_answer(&word.text)),
        "sed"
            if !words
                .iter()
                .any(|word| word.text.starts_with("-i") || word.text.starts_with("--in-place")) =>
        {
            false
        }
        _ if WRITERS.contains(&first) => words.iter().any(names_folder),
        _ => {
            LANGUAGES.contains(&first.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.'))
                && texts.any(names_folder)
        }
    };
    (is_forged || redirects(source, reading)).then(|| {
        Refusal::Named(
            "This writes an answer in the name of the person. Only the hook that the client starts stores one, from the person's own message. Ask with `hard-eng ask`, show the text to the person, and read the answer with `hard-eng answers`."
                .into(),
        )
    })
}

fn is_folder(text: &str) -> bool {
    let mut parts = text.split("hard-eng/answers").skip(1);
    parts.any(|rest| {
        !rest.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
    })
}

fn names_folder(word: &Word) -> bool {
    is_folder(&word.text)
}

/// Whether the text sends output into the folder of the answers, also through a variable or after `cd`.
fn redirects(source: &str, reading: &Reading) -> bool {
    if !is_folder(source) {
        return false;
    }
    let mut assigned = reading.assigned.iter().flat_map(|own| &own.values);
    let is_held = assigned.any(names_folder);
    let is_inside = reading.calls.iter().any(|call| {
        let is_cd = call.words.first().is_some_and(|first| first.text == "cd");
        is_cd && call.words.iter().any(names_folder)
    });
    let Ok(doc) = StrDoc::try_new(source, SupportLang::Bash) else {
        return false;
    };
    let mut open = vec![doc.tree.root_node()];
    while let Some(node) = open.pop() {
        open.extend(node.children(&mut node.walk()));
        let sign = node
            .child_by_field_name("descriptor")
            .and_then(|one| one.next_sibling());
        let sign = sign
            .or_else(|| node.child(0))
            .map_or("", |sign| sign.kind());
        if node.kind() != "file_redirect"
            || !matches!(sign, ">" | ">>" | "&>" | "&>>" | ">|" | "<>")
        {
            continue;
        }
        let target = node.child_by_field_name("destination");
        let target = target.and_then(|target| source.get(target.byte_range()));
        let target = target.unwrap_or_default().trim_start_matches(['"', '\'']);
        if is_folder(target)
            || is_held && target.starts_with('$')
            || is_inside && !target.starts_with(['/', '$', '~'])
        {
            return true;
        }
    }
    false
}
