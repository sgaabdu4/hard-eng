use super::disk::Scope;
use super::{BTreeSet, Disk, Path, PathBuf, Unnamed, fs, regular_files, settings};
use crate::work::{TempFolder, tool_command};
use std::os::unix::fs::{PermissionsExt, symlink};

type Fine = Result<(), Box<dyn std::error::Error>>;
const NAMES: [&str; 6] = [
    "package.json",
    "tsconfig.json",
    "jsconfig.json",
    "bunfig.toml",
    ".env",
    ".env.local",
];

fn body(name: &str) -> &'static str {
    match name {
        "bunfig.toml" => "# settings\n",
        ".env" | ".env.local" => "TAG=1\n",
        _ => "{}\n",
    }
}

struct Project {
    _folder: TempFolder,
    top: PathBuf,
    root: PathBuf,
}

impl Project {
    fn create(name: &str, kind: &str, text: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let folder = TempFolder::create("key-link")?;
        let top = folder.path().canonicalize()?.join("repository");
        let (root, store) = (top.join("app"), top.join("store"));
        fs::create_dir_all(&root)?;
        fs::create_dir_all(store.join("folder"))?;
        assert!(
            tool_command(Path::new("git"), &top)
                .args(["init", "-q"])
                .status()?
                .success()
        );
        fs::write(store.join(name), text)?;
        fs::write(folder.path().join("outside"), text)?;
        fs::write(top.join(".git/inside"), text)?;
        if kind == "link to a special file" {
            std::os::unix::net::UnixListener::bind(store.join("socket"))?;
        }
        let start = root.join("start");
        if kind == "folder link" {
            symlink("../store", start)?;
        } else {
            fs::create_dir(&start)?;
            let target = match kind {
                "file link" => name,
                "link to a folder" => "folder",
                "link to a special file" => "socket",
                "link to nothing" => "absent",
                "link into .git" => "../.git/inside",
                "link out of the repository" => "../../outside",
                _ => return Err(format!("unknown kind {kind}").into()),
            };
            symlink(Path::new("../../store").join(target), start.join(name))?;
        }
        Ok(Self {
            _folder: folder,
            top,
            root,
        })
    }

    fn read(&self) -> Result<(), Unnamed> {
        let closure = BTreeSet::from(["start".to_owned()]);
        settings(&self.root, ["start"].into_iter(), &closure)?;
        let disk = Disk::tree(
            &Scope {
                root: &self.top,
                prefix: Path::new("app"),
                checkouts: None,
                unread: &|_| false,
            },
            None,
        )?;
        disk.fault().cloned().map_or(Ok(()), Err)
    }

    fn digest(&self) -> Result<String, String> {
        Disk::directory(&self.top, None, &|_| false, |_, _| Ok(())).map_err(|error| error.0)
    }
}

#[test]
fn a_linked_setting_is_read_only_when_it_ends_in_a_repository_file() -> Fine {
    for name in NAMES {
        for (kind, reads) in [
            ("file link", true),
            ("folder link", true),
            ("link to nothing", false),
            ("link out of the repository", false),
            ("link into .git", false),
            ("link to a folder", false),
            ("link to a special file", false),
        ] {
            let case = format!("{name} {kind}");
            let project = Project::create(name, kind, body(name))?;
            let path = format!("start/{name}");
            let found = project.read();
            if !reads {
                let cause = found.err().ok_or_else(|| format!("{case}: accepted"))?;
                let start = match (name, kind) {
                    ("tsconfig.json" | "jsconfig.json", "link to a special file") => {
                        "store/socket is not a regular file".to_owned()
                    }
                    (
                        "tsconfig.json" | "jsconfig.json",
                        "link to nothing" | "link out of the repository" | "link into .git",
                    ) => format!("R2: the link app/{path} points"),
                    _ => path,
                };
                assert!(cause.0.starts_with(&start), "{case}: {}", cause.0);
                continue;
            }
            let target = project.top.join("store").join(name);
            fs::set_permissions(&target, fs::Permissions::from_mode(0o640))?;
            let read = || {
                project
                    .read()
                    .map_err(|error| format!("{case}: {}", error.0))
            };
            read()?;
            let digest = project.digest()?;
            let edited = format!("{}\n", body(name));
            fs::write(&target, &edited)?;
            read()?;
            let edit = project.digest()?;
            assert_ne!(edit, digest, "{case}");
            fs::set_permissions(&target, fs::Permissions::from_mode(0o600))?;
            read()?;
            assert_ne!(project.digest()?, edit, "{case}: the mode");

            let digest = project.digest()?;
            let copy = project.top.join("copy");
            fs::create_dir(&copy)?;
            fs::copy(&target, copy.join(name))?;
            let with_copy = project.digest()?;
            assert_ne!(with_copy, digest, "{case}");
            let (link, to) = if kind == "folder link" {
                (project.root.join("start"), PathBuf::from("../copy"))
            } else {
                (project.root.join(&path), Path::new("../../copy").join(name))
            };
            fs::remove_file(&link)?;
            symlink(to, link)?;
            read()?;
            assert_ne!(project.digest()?, with_copy, "{case}: the link text");
        }
    }
    Ok(())
}

#[test]
fn a_linked_compiler_setting_with_extends_is_refused() -> Fine {
    for name in ["tsconfig.json", "jsconfig.json"] {
        for value in [r#""./base.json""#, "[]", "null"] {
            let text = format!(r#"{{"extends":{value}}}"#);
            let project = Project::create(name, "file link", &text)?;
            for dir in ["app/start", "store"] {
                fs::write(project.top.join(dir).join("base.json"), "{}")?;
            }
            let cause = project
                .read()
                .err()
                .ok_or_else(|| format!("{name} {value}: accepted"))?;
            assert_eq!(
                cause.0,
                format!("start/{name} is a link, or lies behind a link, and has an extends value")
            );
        }
    }
    Ok(())
}

#[test]
fn a_linked_file_that_holds_no_setting_is_refused() -> Fine {
    let project = Project::create("value.ts", "file link", "export {};\n")?;
    let wanted = BTreeSet::from(["start/value.ts".to_owned()]);
    let cause = regular_files(&project.root, &wanted)
        .err()
        .ok_or("accepted")?;
    assert_eq!(
        cause.0,
        "start/value.ts is a link, or lies behind a link, or is not a regular file"
    );
    Ok(())
}

#[test]
fn a_linked_bun_setting_still_has_its_preload_checked() -> Fine {
    let text = "[test]\npreload = [\"../outside.ts\"]\n";
    for kind in ["file link", "folder link"] {
        let project = Project::create("bunfig.toml", kind, text)?;
        let cause = project.read().err().ok_or("accepted")?;
        assert!(
            cause.0.contains("the preload \"../outside.ts\""),
            "{}",
            cause.0
        );
    }
    Ok(())
}

#[test]
fn a_lock_of_a_listed_folder_that_does_not_match_names_the_next_step() -> Fine {
    let cause = crate::graph::Cause::SeparateLock {
        folder: "web".into(),
    };
    let told = super::graph_fault(Some(&cause)).0;
    assert!(told.ends_with("so run bun install in web"), "{told}");
    Ok(())
}
