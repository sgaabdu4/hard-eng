use crate::git::Edit;
use crate::verify::is_test_file;
use std::collections::BTreeSet;

const MOST_FILES: usize = 3;
const MOST_LINES: usize = 20;
const PROTECTED_FOLDERS: &str = ".agents .claude .codex .cursor .gemini .githooks .github .gitlab .hooks .husky \
    environments migrations";
const PROTECTED_NAMES: &str = ".gitattributes .gitignore .gitlab-ci.yml .gitmodules .mcp.json agents.md \
    agents.override.md analysis_options.yaml appwrite.config.json appwrite.json bun.lock \
    bun.lockb bunfig.toml cargo.lock cargo.toml claude.local.md claude.md deno.json \
    deno.jsonc deno.lock design.md gemini.md go.mod go.sum hard-eng.gates.json hard-eng.json \
    jsconfig.json package-lock.json package.json pnpm-lock.yaml pnpm-workspace.yaml \
    poetry.lock pubspec.lock pubspec.yaml pyproject.toml schema.prisma skill.md \
    tsconfig.json uv.lock yarn.lock";
const TEST_FOLDERS: &str = "__snapshots__ __tests__ e2e integration_test spec test tests";

fn holds(list: &str, name: &str) -> bool {
    list.split(' ').any(|one| one == name)
}

fn is_protected(path: &str) -> bool {
    let path = path.to_lowercase();
    let mut parts: Vec<&str> = path.split('/').collect();
    let name = parts.pop().unwrap_or_default();
    holds(PROTECTED_NAMES, name)
        || name.starts_with(".env")
        || name.starts_with("tsconfig.")
        || name.starts_with("requirements") && name.ends_with(".txt")
        || name.ends_with(".sql")
        || path.ends_with("supabase/config.toml")
        || parts.iter().any(|folder| holds(PROTECTED_FOLDERS, folder))
}

fn is_test(path: &str) -> bool {
    let lower = path.to_lowercase();
    let mut parts: Vec<&str> = lower.split('/').collect();
    let name = parts.pop().unwrap_or_default();
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    is_test_file(&lower)
        || stem.ends_with("_test")
        || stem.starts_with("test_")
        || name.ends_with(".snap")
        || parts.iter().any(|folder| holds(TEST_FOLDERS, folder))
}

/// A site can be built from the Markdown inside a package.
fn is_document(edit: &Edit, packages: &BTreeSet<String>) -> bool {
    let is_inside = |folder: &String| {
        edit.path
            .strip_prefix(folder.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
    };
    edit.is_plain
        && edit.path.to_lowercase().ends_with(".md")
        && !is_protected(&edit.path)
        && !packages.iter().any(is_inside)
}

/// Why a change needs no review, or none for a change that needs one. `packages` are the folders below the top that hold a package.
pub fn small(edits: &[Edit], packages: &BTreeSet<String>) -> Option<String> {
    if edits.is_empty() {
        return Some("no changed file".into());
    }
    if edits.iter().all(|edit| is_document(edit, packages)) {
        return Some("a change of documents only".into());
    }
    let mut lines = 0;
    for edit in edits {
        let (added, removed) = edit.lines?;
        let is_smaller_test = removed > 0 && is_test(&edit.path);
        if !edit.is_edit || !edit.is_plain || is_protected(&edit.path) || is_smaller_test {
            return None;
        }
        lines += added + removed;
    }
    let is_small = edits.len() <= MOST_FILES && lines <= MOST_LINES;
    is_small.then(|| format!("a small change ({} files, {lines} lines)", edits.len()))
}
