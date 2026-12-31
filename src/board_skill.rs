//! The board add-on as a skill of the user, so that each project on the machine finds it, kept in step with this program.
use crate::tools::{data_dir_from_env, sha256_hex};
use std::fs;
use std::path::{Path, PathBuf};

const NAME: &str = "trello-coordinator";
/// The folders of skills of the user, for Claude Code and for the other agents.
const SKILLS: [&str; 2] = [".claude/skills", ".agents/skills"];

macro_rules! files {
    ($($path:literal),* $(,)?) => {
        [$(($path, include_bytes!(concat!("../addons/board/", $path)) as &[u8])),*]
    };
}

const FILES: [(&str, &[u8]); 24] = files!(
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

/// The home folder whose skills are linked. A test of the program gets one of its own.
fn home(data: &Path) -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if std::env::var_os("HARD_ENG_TEST_GUARD").is_some() {
        return Some(data.join("home"));
    }
    let _ = data;
    let home = PathBuf::from(std::env::var_os("HOME")?);
    home.is_absolute().then_some(home)
}

/// Writes the add-on of this build once and links each skill folder of the user to it. A folder or link of the user's own
/// stays as it is, and the line says so.
pub(crate) fn link() -> Option<String> {
    let data = data_dir_from_env().ok().filter(|data| data.is_absolute())?;
    let home = home(&data)?;
    link_in(&data.join("addons"), &home).err()
}

fn link_in(addons: &Path, home: &Path) -> Result<(), String> {
    let mut all = Vec::new();
    for (path, bytes) in FILES {
        all.extend_from_slice(path.as_bytes());
        all.extend_from_slice(bytes);
    }
    let digest = sha256_hex(&all);
    let made = addons.join(format!("board-{}", digest.get(..12).unwrap_or(&digest)));
    let failed = |error: std::io::Error| format!("the board add-on was not linked: {error}");
    if !made.join("SKILL.md").is_file() {
        let draft = addons.join(format!(".draft-{}", std::process::id()));
        let _ = fs::remove_dir_all(&draft);
        for (path, bytes) in FILES {
            let file = draft.join(path);
            fs::create_dir_all(file.parent().unwrap_or(&draft)).map_err(failed)?;
            fs::write(&file, bytes).map_err(failed)?;
        }
        // Another setup at the same time may have made it first.
        if fs::rename(&draft, &made).is_err() {
            let _ = fs::remove_dir_all(&draft);
            if !made.join("SKILL.md").is_file() {
                return Err(format!(
                    "the board add-on was not linked: {} cannot be written",
                    crate::git::shown(&made)
                ));
            }
        }
    }
    let mut own = Vec::new();
    for skills in SKILLS {
        let place = home.join(skills).join(NAME);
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
        "{} is a skill of your own, so the board add-on of this version is not linked there. Next step: to use the add-on that comes with Hard Eng, remove it and run setup again.",
        own.join(" and ")
    ))
}

#[cfg(test)]
mod tests {
    use super::{FILES, NAME, SKILLS, link_in};
    use std::fs;
    use std::path::Path;

    #[test]
    fn each_file_of_the_add_on_is_in_the_program() {
        let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("addons/board");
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
        let named: Vec<String> = FILES.iter().map(|(path, _)| (*path).to_owned()).collect();
        assert_eq!(found, named);
    }

    #[test]
    fn the_skill_is_linked_once_kept_in_step_and_a_folder_of_the_user_stays() {
        let top = crate::git::temp_dir().join(format!("board-skill-{}", std::process::id()));
        let _ = fs::remove_dir_all(&top);
        let (addons, home) = (top.join("addons"), top.join("home"));
        assert_eq!(link_in(&addons, &home), Ok(()));
        for skills in SKILLS {
            let skill = home.join(skills).join(NAME).join("SKILL.md");
            assert_eq!(fs::read(&skill).ok().as_deref(), Some(FILES[0].1));
        }
        let place = home.join(SKILLS[0]).join(NAME);
        let first = fs::read_link(&place).ok();
        let old = addons.join("board-older");
        fs::create_dir_all(&old).ok();
        fs::remove_file(&place).ok();
        std::os::unix::fs::symlink(&old, &place).ok();
        assert_eq!(link_in(&addons, &home), Ok(()));
        assert_eq!(
            fs::read_link(&place).ok(),
            first,
            "an older add-on of the program is replaced"
        );
        let own = home.join(SKILLS[1]).join(NAME);
        fs::remove_file(&own).ok();
        fs::create_dir_all(&own).ok();
        let told = link_in(&addons, &home).err().unwrap_or_default();
        assert!(told.contains("a skill of your own"), "{told}");
        assert!(own.is_dir() && fs::read_link(&own).is_err());
        let _ = fs::remove_dir_all(&top);
    }
}
