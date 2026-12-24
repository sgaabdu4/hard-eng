//! The paths that a command names: the root of the repository, the folder of a script and the rest.
use fancy_regex::Regex;
use std::borrow::Cow;

/// Stands in a command for the root of the repository.
const ROOT: &str = "/__hard_eng_root__";
/// Each way to name the root, the folder of the caller, the home folder or a value of the workflow.
const FORMS: [(&str, &str); 5] = [
    (
        r"\$\{\{\s*github\.workspace\s*\}\}|\$\{?(GITHUB_WORKSPACE|CI_PROJECT_DIR)\b\}?|\$\(\s*git\s+rev-parse\s+--show-toplevel\s*\)",
        ROOT,
    ),
    (r"\$\{?PWD\b\}?|\$\(\s*pwd\s*\)", "."),
    // Each names the folder of an installed tool, outside the repository.
    (
        r"\$\{?(HOME|NVM_DIR|ASDF_DIR|SDKMAN_DIR|CARGO_HOME|PNPM_HOME|BUN_INSTALL|JAVA_HOME|ANDROID_HOME|ANDROID_SDK_ROOT|FLUTTER_ROOT)\b\}?",
        "~",
    ),
    (r"\$\{\{[^}]*\}\}", "$$GHA_EXPRESSION"),
    (r"\$\((MAKE)\)", "make"),
];
/// `dirname "$0"` and the like.
const OWN_FOLDER: &str = r#"\$\(\s*dirname\s+(--\s+)?"?\$\{?(0|BASH_SOURCE(\[0\])?)\}?"?\s*\)|\$\{(0|BASH_SOURCE(\[0\])?)%/\*\}"#;
const SHELL_ENDS: [&str; 3] = [".bash", ".sh", ".zsh"];
pub(super) const SCRIPT_ENDS: [&str; 8] =
    [".cjs", ".cts", ".js", ".mjs", ".mts", ".ts", ".tsx", ".jsx"];
pub(super) const PYTHON_END: &str = ".py";

fn replaced<'t>(text: Cow<'t, str>, pattern: &str, with: &str) -> Cow<'t, str> {
    let Ok(pattern) = Regex::new(pattern) else {
        return text;
    };
    match pattern.replace_all(&text, with) {
        Cow::Owned(new) => Cow::Owned(new),
        Cow::Borrowed(_) => text,
    }
}

pub(super) fn expanded(text: &str) -> Cow<'_, str> {
    FORMS
        .iter()
        .fold(Cow::Borrowed(text), |text, (pattern, with)| {
            replaced(text, pattern, with)
        })
}

/// The text of a script with its own folder written as a folder of the repository.
pub(super) fn with_own_folder<'t>(text: &'t str, path: &str) -> Cow<'t, str> {
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let folder = format!("{ROOT}/{folder}");
    replaced(Cow::Borrowed(text), OWN_FOLDER, &folder)
}

/// True for a path outside the repository, which no command of it can mean.
pub(super) fn is_outside(path: &str) -> bool {
    path.starts_with('~') || path.starts_with('/') && !path.starts_with(ROOT)
}

pub(super) fn is_script(path: &str) -> bool {
    let mut ends = SHELL_ENDS.iter().chain(&SCRIPT_ENDS).chain([&PYTHON_END]);
    ends.any(|end| path.ends_with(end))
}

pub(super) fn is_built_at_run_time(word: &str) -> bool {
    word.contains(['$', '\u{e000}'])
}

/// A folder from the repository root; none when the path leaves it or is built at run time.
pub(super) fn join(folder: &str, to: &str) -> Option<String> {
    let rooted = to
        .strip_prefix(ROOT)
        .filter(|rest| rest.is_empty() || rest.starts_with('/'));
    let (folder, to) = rooted.map_or((folder, to), |rest| ("", rest.trim_start_matches('/')));
    if to.starts_with(['/', '~']) || is_built_at_run_time(to) {
        return None;
    }
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in to.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}
