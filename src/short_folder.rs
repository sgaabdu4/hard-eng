//! A temporary folder with a short name. A browser puts a socket there, and the path of a socket has at most 103 letters:
//! the folder of a Mac takes 48 of them and Chrome 45.
use crate::work;
use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, symlink};
use std::path::{Path, PathBuf};
use std::time::Duration;

const START: &str = "he-";
const LETTERS: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
const LENGTH: usize = 5;
/// The link in the folder of a run that names its short folder.
const LINK: &str = "short";

/// It is removed on drop. When its run is killed, the next start finds it through the folder of that run.
pub(crate) struct ShortFolder {
    path: PathBuf,
}

impl ShortFolder {
    pub(crate) fn create(run: &Path) -> io::Result<ShortFolder> {
        let parent = run.parent().unwrap_or(run);
        for _ in 0..100 {
            let name = name(work::unique());
            let path = parent.join(&name);
            match DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => {
                    let made = ShortFolder { path };
                    symlink(name, run.join(LINK))?;
                    return Ok(made);
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::other("no short name for a folder is free"))
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ShortFolder {
    fn drop(&mut self) {
        // A browser that is just ending can still write a file.
        for _ in 0..3 {
            if fs::remove_dir_all(&self.path).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

fn name(id: u128) -> String {
    let mut rest = id.wrapping_mul(0x9E37_79B9_7F4A_7C15_F39C_C060_5CED_C835) >> 64;
    let mut name = START.to_owned();
    for _ in 0..LENGTH {
        let letter = LETTERS.iter().cycle().nth((rest % 32) as usize);
        name.extend(letter.map(|one| char::from(*one)));
        rest /= 32;
    }
    name
}

fn is_name(found: &str) -> bool {
    found
        .strip_prefix(START)
        .is_some_and(|rest| rest.len() == LENGTH && rest.bytes().all(|one| LETTERS.contains(&one)))
}

/// Removes the short folder of a killed run. A link to any other place is not followed.
pub(crate) fn remove_of(run: &Path) {
    if let Ok(name) = fs::read_link(run.join(LINK))
        && name.to_str().is_some_and(is_name)
        && let Some(parent) = run.parent()
        && let target = parent.join(name)
        && let Ok(found) = fs::symlink_metadata(&target)
        && found.is_dir()
        && found.uid() == nix::unistd::geteuid().as_raw()
    {
        let _ = fs::remove_dir_all(target);
    }
}

#[test]
fn a_killed_run_gives_up_its_short_folder_and_no_other_one() -> io::Result<()> {
    let parent = crate::git::temp_dir().join(format!("short-{}", work::unique()));
    let run = parent.join("run");
    let other = parent.join("he-notes2");
    let below = parent.join("deep/he-aaaaa");
    for folder in [&run, &other, &below] {
        fs::create_dir_all(folder)?;
    }
    let killed = std::mem::ManuallyDrop::new(ShortFolder::create(&run)?);
    fs::write(killed.path().join("file"), "")?;
    assert_eq!(
        fs::canonicalize(killed.path())?,
        fs::canonicalize(&parent)?.join(killed.path().file_name().unwrap_or_default())
    );
    remove_of(&run);
    let mut there = vec![killed.path().exists()];
    for target in [&other, &below] {
        fs::remove_file(run.join(LINK))?;
        symlink(target, run.join(LINK))?;
        remove_of(&run);
        there.push(target.exists());
    }
    fs::remove_file(run.join(LINK))?;
    let ended = ShortFolder::create(&run)?;
    let path = ended.path().to_owned();
    there.push(path.exists());
    drop(ended);
    there.push(path.exists());
    fs::remove_dir_all(&parent)?;
    assert_eq!(there, [false, true, true, true, false]);
    Ok(())
}

#[test]
fn names_differ_and_each_is_known_again() {
    let names: std::collections::BTreeSet<String> =
        (0..1000).map(|_| name(work::unique())).collect();
    assert!(names.len() > 990, "{}", names.len());
    assert!(names.iter().all(|name| is_name(name) && name.len() == 8));
}
