//! The add-ons as skills of the user, so that each project on the machine finds them, kept in step with this program.
use crate::tools::{data_dir_from_env, sha256_hex};
use std::fs;
use std::path::{Path, PathBuf};

/// The folders of skills of the user, for Claude Code and for the other agents.
const SKILLS: [&str; 2] = [".claude/skills", ".agents/skills"];

macro_rules! files {
    ($folder:literal: $($path:literal),* $(,)?) => {
        &[$(($path, include_bytes!(concat!("../addons/", $folder, "/", $path)) as &[u8])),*]
    };
}

/// One add-on: the name of its skill, its folder under `addons/`, and its files.
struct AddOn {
    name: &'static str,
    folder: &'static str,
    files: &'static [(&'static str, &'static [u8])],
}

const ADD_ONS: [AddOn; 3] = [
    AddOn {
        name: "trello-coordinator",
        folder: "board",
        files: BOARD,
    },
    AddOn {
        name: "he-security-review",
        folder: "he-security-review",
        files: files!("he-security-review": "SKILL.md"),
    },
    AddOn {
        name: "he-diagrams",
        folder: "he-diagrams",
        files: files!("he-diagrams": "SKILL.md"),
    },
];

const BOARD: &[(&str, &[u8])] = files!("board":
    "SKILL.md",
    "references/commands.md",
    "references/due-dates.md",
    "references/hosts.md",
    "references/lists.md",
    "references/mockups.md",
    "references/posts.md",
    "references/release.md",
    "references/run.md",
    "references/state.md",
    "references/workers.md",
    "scripts/trello.py",
    "scripts/trello_board/__init__.py",
    "scripts/trello_board/api.py",
    "scripts/trello_board/board.py",
    "scripts/trello_board/commands.py",
    "scripts/trello_board/config.py",
    "scripts/trello_board/dates.py",
    "scripts/trello_board/health.py",
    "scripts/trello_board/phones.py",
    "scripts/trello_board/report.py",
    "scripts/trello_board/secrets.py",
    "scripts/trello_board/shapes.py",
    "scripts/trello_board/state.py",
);

/// The home folder whose skills are linked. A build for tests with a data folder of its own gets a home of its own,
/// so that no test links into the real home.
fn home(data: &Path) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    #[cfg(debug_assertions)]
    if *data != home.join(".local/share/hard-eng") {
        return Some(data.join("home"));
    }
    let _ = data;
    home.is_absolute().then_some(home)
}

/// Writes each add-on of this build once and links each skill folder of the user to it. A folder or link of the user's own
/// stays as it is, and the line says so.
pub(crate) fn link() -> Vec<String> {
    let Some(data) = data_dir_from_env().ok().filter(|data| data.is_absolute()) else {
        return Vec::new();
    };
    let Some(home) = home(&data) else {
        return Vec::new();
    };
    ADD_ONS
        .iter()
        .filter_map(|add_on| link_in(add_on, &data.join("addons"), &home).err())
        .collect()
}

/// The line when the project keeps its own copy of an add-on that is not the one of this version: an agent that reads the
/// project's skills first would run old code.
pub(crate) fn copy_line(root: &Path) -> Option<String> {
    let mut found = Vec::new();
    for add_on in &ADD_ONS {
        for skills in SKILLS {
            let place = root.join(skills).join(add_on.name);
            let is_folder = fs::symlink_metadata(&place).is_ok_and(|meta| meta.is_dir());
            let same = add_on
                .files
                .iter()
                .all(|(path, bytes)| fs::read(place.join(path)).is_ok_and(|text| text == *bytes));
            if is_folder && !same {
                found.push(format!("{skills}/{}", add_on.name));
            }
        }
    }
    (!found.is_empty()).then(|| {
        format!(
            " This project keeps its own copy of an add-on that is not the one of this version: {}. Next step: remove that folder, and a link to it in `.claude/skills`, from the project on the base branch, so that the add-on that `hard-eng setup` links for the user runs; `.agents/trello-coordinator.md` stays.",
            found.join(", ")
        )
    })
}

fn link_in(add_on: &AddOn, addons: &Path, home: &Path) -> Result<(), String> {
    let AddOn {
        name,
        folder,
        files,
    } = add_on;
    let mut all = Vec::new();
    for (path, bytes) in *files {
        all.extend_from_slice(path.as_bytes());
        all.extend_from_slice(bytes);
    }
    let digest = sha256_hex(&all);
    let made = addons.join(format!("{folder}-{}", digest.get(..12).unwrap_or(&digest)));
    let failed = |error: std::io::Error| format!("the add-on {name} was not linked: {error}");
    if !made.join("SKILL.md").is_file() {
        let draft = addons.join(format!(".draft-{}", std::process::id()));
        let _ = fs::remove_dir_all(&draft);
        for (path, bytes) in *files {
            let file = draft.join(path);
            fs::create_dir_all(file.parent().unwrap_or(&draft)).map_err(failed)?;
            fs::write(&file, bytes).map_err(failed)?;
        }
        // Another setup at the same time may have made it first.
        if fs::rename(&draft, &made).is_err() {
            let _ = fs::remove_dir_all(&draft);
            if !made.join("SKILL.md").is_file() {
                return Err(format!(
                    "the add-on {name} was not linked: {} cannot be written",
                    crate::git::shown(&made)
                ));
            }
        }
    }
    let mut own = Vec::new();
    for skills in SKILLS {
        let place = home.join(skills).join(name);
        match fs::read_link(&place) {
            Ok(target) if target == made => continue,
            Ok(target) if target.starts_with(addons) => fs::remove_file(&place).map_err(failed)?,
            Err(_) if fs::symlink_metadata(&place).is_err() => {
                fs::create_dir_all(home.join(skills)).map_err(failed)?;
            }
            _ => {
                own.push(crate::git::shown(&place));
                continue;
            }
        }
        std::os::unix::fs::symlink(&made, &place).map_err(failed)?;
    }
    if own.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} is a skill of your own, so the add-on {name} of this version is not linked there. Next step: to use the add-on that comes with Hard Eng, remove it and run setup again.",
        own.join(" and ")
    ))
}

#[cfg(test)]
mod tests {
    use super::{ADD_ONS, SKILLS, link_in};
    use std::fs;
    use std::path::Path;

    #[test]
    fn a_copy_of_an_add_on_in_the_project_is_named_unless_it_is_this_version() {
        let root = crate::git::temp_dir().join(format!("addon-copy-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        assert_eq!(super::copy_line(&root), None);
        let board = &ADD_ONS[0];
        let copy = root.join(SKILLS[1]).join(board.name);
        fs::create_dir_all(&copy).ok();
        for (path, bytes) in board.files {
            let file = copy.join(path);
            fs::create_dir_all(file.parent().unwrap_or(&copy)).ok();
            fs::write(file, bytes).ok();
        }
        assert_eq!(
            super::copy_line(&root),
            None,
            "the same files are no old copy"
        );
        fs::write(copy.join("scripts/trello.py"), "old").ok();
        assert!(
            super::copy_line(&root).is_some(),
            "old scripts beside the same text"
        );
        fs::write(copy.join("SKILL.md"), "old").ok();
        let told = super::copy_line(&root).unwrap_or_default();
        assert!(told.contains(".agents/skills/trello-coordinator"), "{told}");
        let linked = root.join(SKILLS[0]).join(board.name);
        fs::create_dir_all(root.join(SKILLS[0])).ok();
        std::os::unix::fs::symlink("../../.agents/skills/trello-coordinator", &linked).ok();
        let told = super::copy_line(&root).unwrap_or_default();
        assert!(
            !told.contains(".claude/skills/trello-coordinator"),
            "a link is named by its folder: {told}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn each_file_of_each_add_on_is_in_the_program() {
        let folders: Vec<&str> = ADD_ONS.iter().map(|add_on| add_on.folder).collect();
        let mut on_disk: Vec<String> =
            fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("addons"))
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|entry| entry.file_name().into_string().ok())
                .collect();
        on_disk.sort();
        let mut named = folders.clone();
        named.sort_unstable();
        assert_eq!(on_disk, named, "each folder of addons/ is linked");
        for add_on in &ADD_ONS {
            each_file_is_in_the_program(add_on.folder, add_on.files);
        }
    }

    fn each_file_is_in_the_program(folder: &str, files: &[(&str, &[u8])]) {
        let top = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("addons")
            .join(folder);
        let mut found = Vec::new();
        let mut folders = vec![top.clone()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
                let path = entry.path();
                let name = path
                    .strip_prefix(&top)
                    .ok()
                    .and_then(Path::to_str)
                    .unwrap_or_default()
                    .to_owned();
                if path.is_dir() {
                    if name != "tests" && !name.ends_with("__pycache__") {
                        folders.push(path);
                    }
                } else if name != "README.md" && name != ".gitignore" {
                    found.push(name);
                }
            }
        }
        found.sort();
        let named: Vec<String> = files.iter().map(|(path, _)| (*path).to_owned()).collect();
        assert_eq!(found, named, "{folder}");
    }

    #[test]
    fn the_skill_is_linked_once_kept_in_step_and_a_folder_of_the_user_stays() {
        let top = crate::git::temp_dir().join(format!("board-skill-{}", std::process::id()));
        let _ = fs::remove_dir_all(&top);
        let (addons, home) = (top.join("addons"), top.join("home"));
        for add_on in &ADD_ONS {
            assert_eq!(link_in(add_on, &addons, &home), Ok(()));
            for skills in SKILLS {
                let skill = home.join(skills).join(add_on.name).join("SKILL.md");
                assert_eq!(fs::read(&skill).ok().as_deref(), Some(add_on.files[0].1));
            }
        }
        let board = &ADD_ONS[0];
        let place = home.join(SKILLS[0]).join(board.name);
        let first = fs::read_link(&place).ok();
        let old = addons.join("board-older");
        fs::create_dir_all(&old).ok();
        fs::remove_file(&place).ok();
        std::os::unix::fs::symlink(&old, &place).ok();
        assert_eq!(link_in(board, &addons, &home), Ok(()));
        assert_eq!(
            fs::read_link(&place).ok(),
            first,
            "an older add-on of the program is replaced"
        );
        let own = home.join(SKILLS[1]).join(board.name);
        fs::remove_file(&own).ok();
        fs::create_dir_all(&own).ok();
        let told = link_in(board, &addons, &home).err().unwrap_or_default();
        assert!(told.contains("a skill of your own"), "{told}");
        assert!(own.is_dir() && fs::read_link(&own).is_err());
        let _ = fs::remove_dir_all(&top);
    }
}
