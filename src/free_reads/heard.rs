//! The script without what the recorder of a test run hears, and without what takes only the names of files.

use super::{is_part, quoted, uses};

/// The script without the calls that take only the names of files, which an edit inside of a file leaves alone.
pub(in crate::js_reach) fn without_lists(text: &str) -> String {
    const GLOBS: [&str; 2] = ["new Bun.Glob(", "new Glob("];
    const LISTS: [&str; 2] = ["readdirSync(", "readdir("];
    const LIST: &str = "list(";
    let mut kept = String::with_capacity(text.len());
    let mut left = text;
    while let Some(sign) = left.chars().next() {
        let is_start = !kept.ends_with(is_part);
        let scan = GLOBS.iter().find_map(|start| {
            let (_, after) = quoted(left.strip_prefix(start)?)?;
            let scan = after.strip_prefix(").")?;
            scan.strip_prefix("scanSync(")
                .or_else(|| scan.strip_prefix("scan("))
        });
        let list = || LISTS.iter().find_map(|start| left.strip_prefix(start));
        if let Some(after) = scan.or_else(list).filter(|_| is_start) {
            kept.push_str(LIST);
            left = after_place(after).unwrap_or(after);
            continue;
        }
        kept.push(sign);
        left = left.get(sign.len_utf8()..).unwrap_or_default();
    }
    kept
}

/// The script without its ways to a file that the recorder of a test run hears, or `None` when it has other ones too.
pub(in crate::js_reach) fn without_heard(text: &str) -> Option<String> {
    const CALLS: [&str; 7] = [
        "node:test",
        "node:fs",
        "node:fs/promises",
        "node:child_process",
        "fs",
        "fs/promises",
        "child_process",
    ];
    const PLACES: [&str; 6] = [
        "__dirname",
        "__filename",
        "dirname",
        "pathToFileURL",
        "INIT_CWD",
        "PWD",
    ];
    const HERE: [&str; 12] = [
        "Bun.Glob",
        "Bun.file",
        "Bun.spawn",
        "Bun.spawnSync",
        "Bun.write",
        "import.meta.dirname",
        "import.meta.dir",
        "import.meta.filename",
        "import.meta.path",
        "import.meta.url",
        "process.argv",
        "process.cwd()",
    ];
    // An import with attributes can take a script as a text, but none as JSON.
    let has_attributes = ["with", "assert"].iter().any(|word| {
        uses(text, word).any(|(_, after)| {
            let given = after.trim_start_matches([' ', ':']).strip_prefix('{');
            let given = given.map(|given| given.split('}').next().unwrap_or_default());
            given.is_some_and(|given| given.replace(' ', "") != "type:\"json\"")
        })
    });
    // The runner of `node:test` can start the tests of other files.
    let has_runner = text.match_indices("node:test").any(|(at, _)| {
        let before = text.get(..at).unwrap_or_default();
        let taken = before.rsplit("import").next().unwrap_or_default().trim();
        !taken.starts_with('{') || uses(taken, "run").next().is_some()
    });
    if has_attributes || has_runner || uses(text, "ReadStream").next().is_some() {
        return None;
    }
    let mut left = text.replace("file://", "place:");
    for name in CALLS {
        for quote in ["\"", "'"] {
            left = left.replace(&format!("{quote}{name}{quote}"), "\"node:path\"");
        }
    }
    for name in HERE.iter().chain(&PLACES) {
        left = without_word(&left, name);
    }
    Some(left)
}

fn without_word(text: &str, word: &str) -> String {
    let mut left = String::with_capacity(text.len());
    let mut at = 0;
    for (before, after) in uses(text, word) {
        left.push_str(text.get(at..before.len()).unwrap_or_default());
        left.push_str("place");
        at = text.len() - after.len();
    }
    left.push_str(text.get(at..).unwrap_or_default());
    left
}

/// What stands behind the first value of a call, when this only puts a path together.
fn after_place(text: &str) -> Option<&str> {
    const MAKES: [&str; 2] = ["join", "resolve"];
    let mut depth = 0_usize;
    let end = text.find(|sign| {
        match sign {
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' if depth > 0 => depth -= 1,
            ')' | ',' if depth == 0 => return true,
            _ => {}
        }
        false
    })?;
    let (value, after) = text.split_at_checked(end)?;
    let mut calls = value.match_indices('(');
    let is_path = calls.all(|(at, _)| {
        let before = value.get(..at).unwrap_or_default();
        MAKES.iter().any(|name| before.ends_with(name))
    });
    let is_plain = !value.contains(['\n', ';', '=']) && uses(value, "Bun").next().is_none();
    (is_path && is_plain).then_some(after)
}

/// Whether the script makes each upload from bytes or a text that it holds, and none from a path.
pub(super) fn uploads_bytes(text: &str) -> bool {
    const HELD: [&str; 2] = [".fromBuffer(", ".fromPlainText("];
    uses(text, "InputFile").all(|(before, after)| {
        let is_import = before.trim_end().ends_with("import {") && after.starts_with(" } from ");
        is_import || HELD.iter().any(|call| after.starts_with(call))
    })
}

#[cfg(test)]
mod tests {
    use super::super::Reads;
    use super::{without_heard, without_lists};
    use std::collections::BTreeSet;

    const FS: &str = "import { readFileSync, readdirSync } from \"node:fs\";\n";

    fn can_read(text: &str) -> bool {
        Reads::of("docs/one.test.ts", text, &BTreeSet::new()).holds("docs/content/a.md")
    }

    #[test]
    fn a_list_of_names_reads_no_file() {
        let is_free = |text: &str| !can_read(&without_lists(text));
        assert!(is_free(
            "[...new Bun.Glob(\"*.md\").scanSync(`${import.meta.dir}/../docs`)]"
        ));
        assert!(is_free(&format!("{FS}readdirSync(\"docs\").length")));
        let loads = "await Promise.all([...new Bun.Glob(\"*.tsx\").scanSync(`${import.meta.dir}/../src`)].filter((file) => file !== \"main.tsx\").map((file) => import(`../src/${file}`)));";
        assert!(is_free(loads));
        assert!(!is_free(&format!(
            "{FS}readdirSync(readFileSync(place, \"utf8\"))"
        )));
        assert!(!is_free(&format!(
            "{FS}readdirSync(\"docs\").map((name) => readFileSync(name))"
        )));
        assert!(!is_free(
            "new Bun.Glob(\"*.md\").scanSync(\"docs\").map((name) => Bun.file(name))"
        ));
    }

    #[test]
    fn a_way_to_a_file_that_the_recorder_hears_needs_no_guess() {
        let is_free = |text: &str| without_heard(text).is_some_and(|text| !can_read(&text));
        assert!(is_free(&format!(
            "{FS}readFileSync(join(import.meta.dir, name))"
        )));
        assert!(is_free(
            "import { spawnSync } from \"node:child_process\"; spawnSync(name)"
        ));
        assert!(is_free(
            "const at = dirname(fileURLToPath(import.meta.url)) + process.cwd();"
        ));
        assert!(is_free("Bun.file(name).text()"));
        assert!(is_free("new Bun.Glob(pattern).scanSync(folder)"));
        assert!(is_free(
            "import all from \"./a.json\" with { type: \"json\" };"
        ));
        assert!(is_free(
            "import { test } from \"node:test\"; main(process.argv[2]);"
        ));
        assert!(!is_free("import { run, test } from \"node:test\";"));
        assert!(!is_free("import * as all from \"node:test\";"));
        assert!(!is_free("process.getBuiltinModule(name)"));
        assert!(!is_free("const { file } = Bun;"));
        assert!(!is_free("import { file } from \"bun\";"));
        assert!(!is_free(
            "import text from \"./a.ts\" with { type: \"text\" };"
        ));
        assert!(!is_free("import { Worker } from \"node:worker_threads\";"));
        assert!(!is_free("import { check } from \"unknown-package\";"));
    }

    #[test]
    fn an_upload_reads_a_file_only_when_it_is_made_from_a_path() {
        const TAKE: &str = "import { InputFile } from \"node-appwrite/file\";\n";
        assert!(!can_read(&format!(
            "{TAKE}InputFile.fromBuffer(bytes, name)"
        )));
        assert!(can_read(&format!("{TAKE}InputFile.fromPath(place, name)")));
        assert!(can_read(&format!("{TAKE}export const make = InputFile;")));
        let renamed =
            "import { InputFile as File } from \"node-appwrite/file\"; File.fromPath(a, b)";
        assert!(can_read(renamed));
    }
}
