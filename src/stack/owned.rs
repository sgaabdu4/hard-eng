//! Which running Supabase containers are this checkout's when the CLI sets no folder label.
use crate::tools::{self, sha256_hex};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(super) const FOLDER_LABEL: &str = "com.supabase.cli.workdir";
/// The first Supabase CLI that labels a container with the folder that started it.
const LABELS_FROM: &str = "2.110";

pub(super) struct Container<'a> {
    folder: &'a str,
    id: &'a str,
    state: &'a str,
    name: &'a str,
}

pub(super) fn format() -> String {
    format!("{{{{.Label \"{FOLDER_LABEL}\"}}}}\t{{{{.ID}}}}\t{{{{.State}}}}\t{{{{.Names}}}}")
}

pub(super) fn listed(text: &str) -> Vec<Container<'_>> {
    text.lines()
        .map(|line| {
            let mut fields = line.split('\t');
            let mut next = || fields.next().unwrap_or_default();
            Container {
                folder: next(),
                id: next(),
                state: next(),
                name: next(),
            }
        })
        .collect()
}

/// The containers that this command saw when it started the stack of one folder.
pub(super) struct Note(PathBuf);

impl Note {
    pub(super) fn of(folder: &Path) -> Result<Note, String> {
        let data = tools::data_dir_from_env().map_err(|error| error.to_string())?;
        let digest = sha256_hex(folder.as_os_str().as_encoded_bytes());
        let digest: String = digest.chars().take(16).collect();
        Ok(Note(data.join("stack").join(format!("supabase-{digest}"))))
    }

    fn failed(error: std::io::Error) -> String {
        format!("the note of the started containers: {error}")
    }

    pub(super) fn write(&self, containers: &[Container<'_>]) -> Result<(), String> {
        let ids: Vec<&str> = containers.iter().map(|one| one.id).collect();
        if let Some(folder) = self.0.parent() {
            crate::private::closed_folder(folder).map_err(Note::failed)?;
        }
        fs::write(&self.0, ids.join("\n")).map_err(Note::failed)
    }

    pub(super) fn remove(&self) -> Result<(), String> {
        match fs::remove_file(&self.0) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(Note::failed(error)),
            _ => Ok(()),
        }
    }

    /// True while one container of the start is still there; no other checkout can have it.
    fn holds(&self, containers: &[Container<'_>]) -> Result<bool, String> {
        let text = match fs::read_to_string(&self.0) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(Note::failed(error)),
        };
        let ids: Vec<&str> = text.lines().filter(|id| !id.is_empty()).collect();
        Ok(containers.iter().any(|one| ids.contains(&one.id)))
    }
}

/// Refuses each container of another folder, and gives how many of the others run.
pub(super) fn running(
    containers: &[Container<'_>],
    own: &Path,
    project: &str,
    note: &Note,
) -> Result<usize, String> {
    let is_noted = note.holds(containers)?;
    for one in containers {
        if !one.folder.is_empty() {
            let held = Path::new(one.folder).canonicalize();
            if held.is_ok_and(|held| held == own || held == own.join("supabase")) {
                continue;
            }
            return Err(format!(
                "the Supabase stack of project_id {project} has containers of another folder, {}, and two checkouts with one project_id share it. Next step: stop it there or remove its containers, or give this checkout its own project_id and ports in supabase/config.toml.",
                one.folder
            ));
        }
        if !is_noted {
            let name = if one.name.is_empty() {
                "with no name"
            } else {
                one.name
            };
            return Err(format!(
                "the container {name} of the Supabase project_id {project} has no folder label, so it can be of another checkout. Next step: stop that stack by hand with `supabase stop`, or pin a Supabase CLI from {LABELS_FROM} on, which labels its containers."
            ));
        }
    }
    let ran = |one: &&Container<'_>| !matches!(one.state, "created" | "exited" | "dead");
    Ok(containers.iter().filter(ran).count())
}
