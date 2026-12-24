use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;
use std::process::Command;

const LOADER: &str = "error while loading shared libraries: ";

/// Why the browser itself does not start. It holds names of libraries and nothing of a page.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoBrowser {
    Libraries(BTreeSet<String>),
    Sandbox,
    Program,
    Other,
}

impl NoBrowser {
    /// `answer` is the text of the browser tool, with the first words of the browser in it.
    pub(crate) fn read(answer: &str) -> Self {
        let error = serde_json::from_str::<serde_json::Value>(answer)
            .ok()
            .and_then(|answer| Some(answer.get("error")?.as_str()?.to_owned()))
            .unwrap_or_default();
        if let Some((before, after)) = error.split_once(LOADER) {
            let first = after.split(':').next().unwrap_or_default().trim();
            let program = before.lines().last().unwrap_or_default().trim();
            let program = program.strip_suffix(':').unwrap_or(program);
            let mut missing = missing_libraries(Path::new(program));
            missing.extend(is_library(first).then(|| first.to_owned()));
            return if missing.is_empty() {
                Self::Other
            } else {
                Self::Libraries(missing)
            };
        }
        if error.contains("No usable sandbox") || error.contains("Running as root without") {
            Self::Sandbox
        } else if error.starts_with("engine_not_installed") {
            Self::Program
        } else {
            Self::Other
        }
    }
}

fn is_library(name: &str) -> bool {
    !name.is_empty()
        && name.contains(".so")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}

/// The loader names one missing library at a time, and `ldd` names all.
fn missing_libraries(program: &Path) -> BTreeSet<String> {
    if !program.is_absolute() || !program.is_file() {
        return BTreeSet::new();
    }
    let told = Command::new("ldd").arg(program).output();
    let told = told
        .ok()
        .and_then(|told| String::from_utf8(told.stdout).ok());
    told.unwrap_or_default()
        .lines()
        .filter_map(|line| line.trim().strip_suffix("=> not found"))
        .map(|name| name.trim().to_owned())
        .filter(|name| is_library(name))
        .collect()
}

impl fmt::Display for NoBrowser {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Libraries(names) => {
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                write!(
                    out,
                    "the browser did not start, because this machine lacks {}; install the packages that hold them, on Debian or Ubuntu with the command agent-browser install --with-deps",
                    names.join(", ")
                )
            }
            Self::Sandbox => out.write_str(
                "the browser did not start, because this machine gives it no sandbox; run as a user that is not root, and where AppArmor limits user namespaces load a profile that allows userns for the program of the browser: write it below /etc/apparmor.d/ and load it with apparmor_parser -r, which the package apparmor holds",
            ),
            Self::Program => out.write_str(
                "the browser did not start, because there is none; give its program file with --browser <file>",
            ),
            Self::Other => out.write_str(
                "the browser did not start; give its program file with --browser <file>",
            ),
        }
    }
}
