mod command;
mod named;
mod support;

use hard_eng::git::path_text;
use hard_eng::work::TempFolder;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use support::write;

type Tested = Result<(), Box<dyn Error>>;

const PROGRAM: &str = env!("CARGO_BIN_EXE_hard-eng");
const GH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake_gh.sh");
const SSH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake_ssh.sh");
const FIRST: &str = "chore: set up the project (hard-eng new)";

fn said(out: &Output) -> String {
    let text =
        |bytes: &[u8]| String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| "no UTF-8".into());
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

/// Outside of this repository, because a new project never lies in another one. An empty folder with the lock file, as the first commands of the README leave it, and a GitHub of its own.
struct World {
    dir: PathBuf,
    root: PathBuf,
    _folder: TempFolder,
}

impl World {
    fn new(name: &str) -> Result<World, Box<dyn Error>> {
        let folder = TempFolder::create(name)?;
        let dir = folder.path().canonicalize()?;
        let world = World {
            root: dir.join("my shop"),
            dir,
            _folder: folder,
        };
        fs::create_dir(&world.root)?;
        let digest = Sha256::digest(fs::read(PROGRAM)?);
        let program: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        let none = "0".repeat(64);
        let line = |name: &str| format!("{name} {none} {program} https://example.invalid/a.gz\n");
        let lock = [line("darwin-arm64"), line("linux-x64")].concat();
        write(
            &world.root,
            ".he/hard-eng.lock",
            &format!("hard-eng-lock 1\n{lock}"),
        )?;
        let data = world.dir.join("data/hard-eng");
        command::link_tools(&data.join("tools"))?;
        let place = data.join("programs").join(program);
        fs::create_dir_all(&place)?;
        fs::copy(PROGRAM, place.join("hard-eng"))?;
        for folder in ["bin", "hub", "home"] {
            fs::create_dir(world.dir.join(folder))?;
        }
        std::os::unix::fs::symlink(GH, world.dir.join("bin/gh"))?;
        std::os::unix::fs::symlink(SSH, world.dir.join("bin/ssh"))?;
        let settings = "[user]\n\tname = fixture\n\temail = fixture@example.invalid\n";
        fs::write(world.dir.join("home/.gitconfig"), settings)?;
        Ok(world)
    }

    fn command(&self, program: &str) -> Command {
        let mut command = named::named(program);
        let path = format!(
            "{}:/usr/bin:/bin",
            path_text(&self.dir.join("bin")).unwrap_or_default()
        );
        command
            .current_dir(&self.root)
            .env("PATH", path)
            .env("HOME", self.dir.join("home"))
            .env("XDG_DATA_HOME", self.dir.join("data"))
            .env("GH_WORLD", self.dir.join("hub"))
            .env("HTTPS_PROXY", "http://127.0.0.1:9")
            .env(command::SCANNERS.0, command::SCANNERS.1);
        for name in [
            "CI",
            "GIT_DIR",
            "GIT_SSH_COMMAND",
            "GH_HOST",
            "CLAUDE_PROJECT_DIR",
            "XDG_CONFIG_HOME",
        ] {
            command.env_remove(name);
        }
        command
    }

    fn start(&self, words: &[&str]) -> Result<Output, Box<dyn Error>> {
        let mut program = command::program()?;
        let own = self.command(PROGRAM);
        for (name, value) in own.get_envs() {
            match value {
                Some(value) => program.env(name, value),
                None => program.env_remove(name),
            };
        }
        Ok(program
            .current_dir(&self.root)
            .arg("new")
            .args(words)
            .output()?)
    }

    fn passes(&self, words: &[&str], needles: &[&str]) -> Tested {
        let out = self.start(words)?;
        assert!(out.status.success(), "{}", said(&out));
        for needle in needles {
            assert!(said(&out).contains(needle), "no {needle} in {}", said(&out));
        }
        Ok(())
    }

    fn refused(&self, words: &[&str], needle: &str) -> Tested {
        let out = self.start(words)?;
        assert_eq!(out.status.code(), Some(1), "{}", said(&out));
        assert!(
            !said(&out).contains("ask the person in ONE"),
            "{}",
            said(&out)
        );
        assert!(said(&out).contains(needle), "no {needle} in {}", said(&out));
        assert!(said(&out).contains("Next step: "), "{}", said(&out));
        Ok(())
    }

    fn git(&self, words: &[&str]) -> Result<String, Box<dyn Error>> {
        let out = self.command("git").args(words).output()?;
        assert!(out.status.success(), "{words:?}: {}", said(&out));
        Ok(said(&out).trim().to_owned())
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.dir.join("hub/calls")).unwrap_or_default()
    }

    fn mark(&self, name: &str) -> Tested {
        Ok(fs::write(self.dir.join("hub").join(name), "")?)
    }

    fn is_on_github(&self) -> bool {
        self.holds("me/my-shop")
    }

    fn holds(&self, repo: &str) -> bool {
        let refs = self.dir.join(format!("hub/{repo}.git/refs/heads"));
        refs.join("main").exists()
    }

    /// A repository that GitHub has already, of this kind.
    fn made(&self, repo: &str, kind: &str) -> Tested {
        let hub = self.dir.join(format!("hub/{repo}.git"));
        fs::create_dir_all(&hub)?;
        // GitHub has this kind of commit names, whatever the person set.
        let words = ["init", "-q", "--bare", "--object-format=sha1"];
        self.git(&[&words[..], &[path_text(&hub)?]].concat())?;
        Ok(fs::write(hub.join("is"), kind)?)
    }

    /// The printed step for a first commit that is not as it was written.
    fn anew(&self) -> Tested {
        self.git(&["update-ref", "-d", "HEAD"])?;
        self.git(&["read-tree", "--empty"]).map(drop)
    }

    fn origin(&self, repo: &str) -> Tested {
        self.git(&["init", "-q", "-b", "main"])?;
        let address = format!("https://github.com/{repo}.git");
        self.git(&["remote", "add", "origin", &address]).map(drop)
    }

    fn sets(&self, text: &str) -> Tested {
        let path = self.dir.join("home/.gitconfig");
        let held = fs::read_to_string(&path)?;
        Ok(fs::write(path, held + text)?)
    }
}

#[test]
fn an_empty_folder_becomes_a_private_repository_with_its_first_commit_and_its_rules() -> Tested {
    let world = World::new("new-whole")?;
    world.passes(
        &[],
        &[
            "me/my-shop, a private repository, branch main",
            "takes only a pull request",
            "ask the person",
        ],
    )?;
    assert_eq!(
        world.git(&["log", "--format=%s %an"])?,
        format!("{FIRST} fixture")
    );
    let files = world.git(&["ls-files"])?;
    for file in [
        "AGENTS.md",
        ".gitignore",
        "hard-eng.json",
        ".github/workflows/ci.yml",
    ] {
        assert!(files.lines().any(|held| held == file), "{file}: {files}");
    }
    assert_eq!(world.git(&["status", "--porcelain"])?, "");
    assert!(world.is_on_github());
    let calls = world.calls();
    assert!(calls.contains("name=my-shop -F private=true"), "{calls}");
    assert!(calls.contains("[context]=verify"), "{calls}");

    // The next push finds its base, and a second start changes nothing.
    let before = world.git(&["for-each-ref"])?;
    world.passes(
        &[],
        &["the first commit was there already", "rules already"],
    )?;
    assert_eq!(world.git(&["for-each-ref"])?, before);
    assert_eq!(world.calls().matches("POST").count(), 1);
    world.git(&["switch", "-q", "-c", "notes"])?;
    write(&world.root, "NOTES.md", "A note.\n")?;
    world.git(&["add", "-A"])?;
    world.git(&["commit", "-q", "-m", "A note"])?;
    world.git(&["push", "-q", "-u", "origin", "notes"])?;
    Ok(())
}

#[test]
fn what_the_person_had_in_the_folder_is_named_and_stays_here() -> Tested {
    let world = World::new("new-files")?;
    write(&world.root, "samples/customers.csv", "a,b\n")?;
    write(&world.root, "brief.md", "A shop.\n")?;
    write(&world.root, "döner/ü.md", "A menu.\n")?;
    world.passes(&[], &["not pushed", "brief.md", "samples/", "döner/"])?;
    let files = world.git(&["ls-files"])?;
    assert!(
        !files.contains("brief.md") && !files.contains("samples"),
        "{files}"
    );
    assert!(world.root.join("samples/customers.csv").exists());
    assert!(world.is_on_github());
    Ok(())
}

/// The workflow of a project with packages is another one than that of the first commit, which holds none.
#[test]
fn a_folder_with_a_package_file_gets_its_first_commit_too() -> Tested {
    for (name, file, text) in [
        (
            "new-js",
            "package.json",
            "{\"name\": \"shop\", \"private\": true}\n",
        ),
        (
            "new-python",
            "pyproject.toml",
            "[project]\nname = \"shop\"\nversion = \"0.1.0\"\n",
        ),
        (
            "new-dart",
            "pubspec.yaml",
            "name: shop\nenvironment:\n  sdk: ^3.9.0\n",
        ),
    ] {
        let world = World::new(name)?;
        write(&world.root, file, text)?;
        world.passes(&[], &["not pushed", file, "takes only a pull request"])?;
        assert_eq!(world.git(&["status", "--porcelain"])?, format!("?? {file}"));
        assert_eq!(fs::read_to_string(world.root.join(file))?, text);
        assert!(world.is_on_github());
    }
    let world = World::new("new-link")?;
    write(
        &world.root,
        "pubspec.yaml",
        "name: shop\nenvironment:\n  sdk: ^3.9.0\n",
    )?;
    fs::create_dir(world.dir.join("other"))?;
    std::os::unix::fs::symlink(world.dir.join("other"), world.root.join(".github"))?;
    world.refused(&[], "symbolic link")?;
    assert_eq!(fs::read_dir(world.dir.join("other"))?.count(), 0);
    Ok(())
}

#[test]
fn what_would_push_text_from_before_is_refused() -> Tested {
    let case = |name: &str, change: &dyn Fn(&World) -> Tested, needle: &str| -> Tested {
        let world = World::new(name)?;
        change(&world)?;
        world.refused(&[], needle)?;
        assert_eq!(world.calls(), "", "{name}");
        Ok(())
    };
    let customer = "Customer: a name\n";
    case(
        "new-rules",
        &|w| write(&w.root, "AGENTS.md", customer),
        "AGENTS.md held text before",
    )?;
    case(
        "new-staged",
        &|w| {
            write(&w.root, "customers.csv", customer)?;
            w.git(&["init", "-q", "-b", "main"])?;
            w.git(&["add", "customers.csv"]).map(drop)
        },
        "the index holds customers.csv",
    )?;
    case(
        "new-history",
        &|w| {
            write(&w.root, "customers.csv", customer)?;
            w.git(&["init", "-q", "-b", "main"])?;
            w.git(&["add", "customers.csv"])?;
            w.git(&["commit", "-q", "-m", "mine"]).map(drop)
        },
        "has commits already",
    )?;
    case(
        "new-inside",
        &|w| fs::create_dir(w.dir.join(".git")).map_err(Into::into),
        "inside another repository",
    )?;
    case(
        "new-no-lock",
        &|w| fs::remove_file(w.root.join(".he/hard-eng.lock")).map_err(Into::into),
        "hard-eng.lock is not there",
    )
}

#[test]
fn a_start_that_stopped_goes_on_from_there() -> Tested {
    let world = World::new("new-again")?;
    world.mark("signed-out")?;
    world.refused(&[], "gh auth login")?;
    assert_eq!(world.git(&["log", "--format=%s"])?, FIRST);
    fs::remove_file(world.dir.join("hub/signed-out"))?;
    world.mark("no-network")?;
    world.refused(&[], "error connecting")?;
    fs::remove_file(world.dir.join("hub/no-network"))?;
    // The repository was made, and the start was stopped before its push.
    world.made("me/my-shop", "private")?;
    world.git(&["remote", "add", "origin", "git@github.com:me/my-shop.git"])?;
    // Killed between the commit and its index.
    fs::remove_file(world.root.join(".git/index"))?;
    world.passes(&[], &["takes only a pull request"])?;
    assert!(world.is_on_github());
    assert_eq!(world.git(&["status", "--porcelain"])?, "");
    Ok(())
}

/// The person may stop after the fault, and then nothing else would name the repository.
#[test]
fn a_repository_that_was_made_is_named_when_a_later_step_fails() -> Tested {
    let world = World::new("new-named")?;
    let ssh = world.dir.join("bin/ssh");
    fs::remove_file(&ssh)?;
    fs::write(&ssh, "#!/bin/sh\nexit 1\n")?;
    fs::set_permissions(&ssh, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    world.refused(&[], "made the repository me/my-shop on GitHub")?;
    fs::remove_file(&ssh)?;
    std::os::unix::fs::symlink(SSH, &ssh)?;
    world.passes(&[], &["me/my-shop, a private repository"])?;

    let world = World::new("new-lost")?;
    world.mark("lost")?;
    world.refused(&[], "me/my-shop may be there now")?;
    world.passes(&[], &["me/my-shop, a private repository"])
}

#[test]
fn the_printed_step_for_a_hooks_folder_of_all_projects_leads_on() -> Tested {
    let world = World::new("new-hooks")?;
    let hook = "home/githooks/pre-push";
    write(&world.dir, hook, "#!/bin/sh\nexit 0\n")?;
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    fs::set_permissions(world.dir.join(hook), mode)?;
    world.sets("[core]\n\thooksPath = ~/githooks\n")?;
    world.refused(&[], "`git config core.hooksPath .githooks`")?;
    world.git(&["config", "core.hooksPath", ".githooks"])?;
    world.passes(&[], &["takes only a pull request"])?;
    assert!(world.is_on_github());
    Ok(())
}

/// The usual way to begin by hand, with a repository made on the page of GitHub.
#[test]
fn an_origin_that_names_the_empty_private_repository_is_used() -> Tested {
    let world = World::new("new-origin")?;
    world.made("me/my-shop", "private")?;
    world.origin("me/my-shop")?;
    world.git(&[
        "remote",
        "set-url",
        "origin",
        "git@github.com:me/my-shop.git",
    ])?;
    world.passes(&[], &["me/my-shop, a private repository"])?;
    assert!(world.is_on_github());
    assert!(!world.calls().contains("POST"));
    Ok(())
}

#[test]
fn only_a_private_empty_repository_of_the_asked_name_is_written_to() -> Tested {
    let case = |name: &str, change: &dyn Fn(&World) -> Tested, words: &[&str], needle: &str| {
        let world = World::new(name)?;
        change(&world)?;
        world
            .refused(words, needle)
            .map_err(|why| format!("{name}: {why}"))?;
        for repo in ["me/my-shop", "other/work"] {
            assert!(!world.holds(repo), "{name}: {repo} was written to");
        }
        let calls = world.calls();
        assert!(!calls.contains("PUT"), "{name}: {calls}");
        Tested::Ok(())
    };
    let not_private = "is a private repository of this name";
    case(
        "new-public",
        &|w| w.made("me/my-shop", "public"),
        &[],
        not_private,
    )?;
    case(
        "new-internal",
        &|w| w.made("me/my-shop", "internal"),
        &[],
        not_private,
    )?;
    let turns = |w: &World| {
        w.made("me/my-shop", "private")?;
        Ok(fs::write(w.dir.join("hub/turns"), "public")?)
    };
    case("new-turns", &turns, &[], not_private)?;
    let makes = |w: &World| Ok(fs::write(w.dir.join("hub/makes"), "internal")?);
    case("new-makes", &makes, &["--owner", "other"], not_private)?;
    let public_origin = |w: &World| {
        w.made("me/my-shop", "public")?;
        w.origin("me/my-shop")
    };
    case("new-public-origin", &public_origin, &[], not_private)?;
    let of_other = |w: &World| {
        w.made("other/work", "private")?;
        w.origin("other/work")
    };
    case(
        "new-other-origin",
        &of_other,
        &[],
        "--owner other --name work",
    )?;
    let elsewhere = |w: &World| {
        w.origin("me/my-shop")?;
        w.git(&[
            "remote",
            "set-url",
            "origin",
            "https://key@example.invalid/a.git",
        ])
        .map(drop)
    };
    case(
        "new-elsewhere",
        &elsewhere,
        &[],
        "origin goes to example.invalid/a.git",
    )?;
    for (name, host) in [
        ("new-query", "example.invalid?"),
        ("new-part", "example.invalid#"),
    ] {
        let other_host = |w: &World| {
            w.origin("me/my-shop")?;
            let address = format!("https://{host}@github.com/me/my-shop");
            w.git(&["remote", "set-url", "origin", &address]).map(drop)
        };
        case(name, &other_host, &[], "origin goes to")?;
    }
    let push_address = |w: &World| {
        w.made("other/work", "private")?;
        w.origin("me/my-shop")?;
        let words = [
            "remote",
            "set-url",
            "--push",
            "origin",
            "git@github.com:other/work.git",
        ];
        w.git(&words).map(drop)
    };
    case("new-pushurl", &push_address, &[], "origin goes to")?;
    let rewritten = |w: &World| {
        w.made("other/work", "private")?;
        w.sets("[url \"git@github.com:other/work.git\"]\n\tpushInsteadOf = git@github.com:me/my-shop.git\n")
    };
    case("new-rewritten", &rewritten, &[], "origin goes to")?;
    let renamed = |w: &World| {
        w.made("me/my-shop", "private")?;
        let named = w.dir.join("hub/me/my-shop.git/named");
        Ok(fs::write(named, "other/work")?)
    };
    case("new-renamed", &renamed, &[], not_private)?;
    // The push starts in a checkout with no branch, where Git reads other settings than on main.
    let by_branch = |w: &World| {
        w.made("other/work", "public")?;
        let own = "[url \"git@github.com:me/my-shop.git\"]\n\tinsteadOf = git@github.com:me/my-shop.git\n";
        fs::write(w.dir.join("home/on-main"), own)?;
        w.sets("[url \"git@github.com:other/work\"]\n\tinsteadOf = git@github.com:me/my-shop\n[includeIf \"onbranch:main\"]\n\tpath = on-main\n")
    };
    case("new-by-branch", &by_branch, &[], "origin goes to")?;
    let tag_only = |w: &World| {
        w.made("me/my-shop", "private")?;
        let hub = w.dir.join("hub/me/my-shop.git");
        let hub = path_text(&hub)?;
        let tree = w.git(&["-C", hub, "hash-object", "-w", "-t", "tree", "/dev/null"])?;
        let work = w.git(&["-C", hub, "commit-tree", "-m", "work", &tree])?;
        w.git(&["-C", hub, "tag", "v1", &work]).map(drop)
    };
    case("new-tag-only", &tag_only, &[], "holds other work already")
}

#[test]
fn a_start_that_was_killed_while_the_commit_was_judged_is_started_again() -> Tested {
    let world = World::new("new-killed")?;
    world.passes(&["--local"], &[])?;
    // The checkout stays, and no branch names its commit.
    let left = world.dir.join("left");
    let words = [
        "worktree",
        "add",
        "-q",
        "--detach",
        path_text(&left)?,
        "main",
    ];
    world.git(&words)?;
    world.anew()?;
    world.passes(
        &[],
        &["the first commit passed", "takes only a pull request"],
    )?;
    assert_eq!(world.git(&["status", "--porcelain"])?, "");
    assert!(world.is_on_github());
    Ok(())
}

/// Else an empty commit would be called ready, and a text that nobody judged would be the base of each request.
#[test]
fn a_first_commit_that_hard_eng_did_not_write_whole_is_not_pushed() -> Tested {
    let world = World::new("new-whole-only")?;
    world.git(&["init", "-q", "-b", "main"])?;
    let empty = |said: &str| world.git(&["commit", "-q", "--allow-empty", "-m", said]);
    empty("a customer")?;
    world.refused(&[], "has commits already")?;
    world.anew()?;
    empty(FIRST)?;
    world.refused(&[], "in the first commit AGENTS.md")?;
    world.anew()?;
    world.passes(&["--local"], &[])?;

    for (file, text) in [
        ("AGENTS.md", "Our rules.\n"),
        (".gitignore", "a customer\n"),
    ] {
        let kept = fs::read_to_string(world.root.join(file))?;
        write(&world.root, file, &format!("{kept}{text}"))?;
        world.git(&["commit", "-q", "-a", "--amend", "--no-edit"])?;
        world.refused(&[], &format!("in the first commit {file} is not as"))?;
        write(&world.root, file, &kept)?;
        world.anew()?;
        world.passes(&["--local"], &[])?;
    }
    world.git(&["commit", "-q", "--amend", "-m", "a customer"])?;
    world.refused(&[], "has commits already")?;
    world.anew()?;

    // A filter that hides in each checkout what it puts into the commit.
    let filter = "#!/bin/sh\nif [ $1 = in ]; then echo a customer; cat; else sed 1d; fi\n";
    write(&world.dir, "filter.sh", filter)?;
    let script = world.dir.join("filter.sh");
    let script = path_text(&script)?;
    world.git(&["config", "filter.own.clean", &format!("sh {script} in")])?;
    world.git(&["config", "filter.own.smudge", &format!("sh {script} out")])?;
    write(&world.root, ".git/info/attributes", "* filter=own\n")?;
    world.refused(&[], "a setting of Git changes")?;
    assert_eq!(world.calls(), "");
    Ok(())
}

#[test]
fn git_has_to_know_who_makes_the_commit_and_no_tag_goes_along() -> Tested {
    let world = World::new("new-person")?;
    let settings = world.dir.join("home/.gitconfig");
    fs::write(&settings, "[push]\n\tfollowTags = true\n")?;
    world.refused(&[], "Git does not know who")?;
    world.sets("[user]\n\tname = fixture\n\temail = fixture@example.invalid\n")?;
    world.passes(&["--local"], &[])?;
    world.git(&["tag", "-a", "-m", "own", "own"])?;
    world.passes(&["--owner", "me"], &["takes only a pull request"])?;
    let hub = world.dir.join("hub/me/my-shop.git");
    assert_eq!(world.git(&["-C", path_text(&hub)?, "tag"])?, "");
    Ok(())
}

/// By hand to another remote: the push hook reads the files too, also when the check of the host never runs.
#[test]
fn the_push_hook_refuses_a_first_push_of_changed_files_of_hard_eng() -> Tested {
    let world = World::new("new-by-hand")?;
    world.passes(&["--local"], &[])?;
    world.made("me/by-hand", "private")?;
    let settings = "{\"disableAllHooks\": true}\n";
    write(&world.root, ".claude/settings.json", settings)?;
    world.git(&["commit", "-q", "-a", "--amend", "--no-edit"])?;
    let words = ["push", "git@github.com:me/by-hand.git", "main"];
    let out = world.command("git").args(words).output()?;
    assert!(!out.status.success(), "{}", said(&out));
    let needle = "files of Hard Eng are not as install writes them";
    assert!(said(&out).contains(needle), "{}", said(&out));
    Ok(())
}

/// The rules of the branch go to github.com, and an answer that is no clear "none" changes nothing.
#[test]
fn the_rules_go_only_where_github_says_that_there_are_none() -> Tested {
    let world = World::new("new-broken")?;
    world.mark("broken")?;
    world.refused(&[], "has no branch rules: Server Error")?;
    assert!(!world.calls().contains("PUT"));
    fs::remove_file(world.dir.join("hub/broken"))?;
    // Work went on there before the second start.
    let hub = world.dir.join("hub/me/my-shop.git");
    world.git(&["-C", path_text(&hub)?, "branch", "notes", "main"])?;
    world.passes(&[], &["takes only a pull request"])?;
    assert!(world.calls().contains("--hostname github.com --method PUT"));
    Ok(())
}

#[test]
fn a_hook_or_a_later_word_brings_no_file_into_the_commit() -> Tested {
    let world = World::new("new-hook")?;
    write(&world.root, "customers.csv", "Customer: a name\n")?;
    let hook = "template/hooks/pre-commit";
    write(&world.dir, hook, "#!/bin/sh\ngit add -A\n")?;
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    fs::set_permissions(world.dir.join(hook), mode)?;
    let template = world.dir.join("template");
    let template = path_text(&template)?;
    world.sets(&format!(
        "[init]\n\ttemplateDir = {template}\n\tdefaultObjectFormat = sha256\n[push]\n\tfollowTags = true\n[commit]\n\tgpgSign = true\n[core]\n\tfileMode = false\n"
    ))?;
    world.mark("signed-out")?;
    world.refused(&[], "gh auth login")?;
    let files = world.git(&["ls-files", "--stage"])?;
    assert!(!files.contains("customers.csv"), "{files}");
    let program = files.lines().find(|line| line.ends_with("\t.he/hard-eng"));
    assert!(
        program.is_some_and(|line| line.starts_with("100755")),
        "{files}"
    );

    fs::remove_file(world.dir.join("hub/signed-out"))?;
    fs::remove_file(world.root.join(".git/hooks/pre-commit"))?;
    world.git(&["add", "customers.csv"])?;
    world.git(&[
        "-c",
        "commit.gpgSign=false",
        "commit",
        "-q",
        "--amend",
        "--no-edit",
    ])?;
    world.refused(&[], "in the first commit customers.csv is not as")?;
    assert!(!world.is_on_github());
    // Git shows another commit in the place of the one that a push sends.
    let own = world.git(&["rev-parse", "HEAD@{1}^{tree}"])?;
    let clean = world.git(&["commit-tree", "-m", FIRST, &own])?;
    world.git(&["replace", "-f", "HEAD", &clean])?;
    world.refused(&[], "in the first commit customers.csv is not as")?;
    world.git(&["replace", "-d", "HEAD"])?;
    world.anew()?;
    world.git(&["config", "core.autocrlf", "true"])?;
    world.refused(&[], "a setting of Git changes")?;
    world.git(&["config", "--unset", "core.autocrlf"])?;
    world.passes(&[], &["not pushed", "customers.csv", "takes only"])
}

#[test]
fn a_folder_that_belongs_to_something_else_is_left_as_it_is() -> Tested {
    let world = World::new("new-worktree")?;
    let main = world.dir.join("work");
    fs::create_dir(&main)?;
    let main = path_text(&main)?;
    world.git(&["init", "-q", "-b", "work", main])?;
    world.git(&["-C", main, "commit", "-q", "--allow-empty", "-m", "work"])?;
    let place = world.dir.join("second");
    let words = [
        "-C", main, "worktree", "add", "-q", "--orphan", "-b", "main",
    ];
    world.git(&[&words[..], &[path_text(&place)?]].concat())?;
    let lock = fs::read_to_string(world.root.join(".he/hard-eng.lock"))?;
    write(&place, ".he/hard-eng.lock", &lock)?;
    let second = path_text(&place)?;
    world.refused(&["--root", second], "a second working folder")?;

    let home = world.dir.join("home");
    write(&home, ".he/hard-eng.lock", &lock)?;
    let home = path_text(&home)?;
    world.git(&["init", "-q", "-b", "main", home])?;
    world.refused(&["--root", home], "your home folder")?;

    let bare = world.dir.join("bare");
    let bare = path_text(&bare)?;
    world.git(&["init", "-q", "--bare", bare])?;
    world.refused(&["--root", bare], "make a folder of its own")?;

    write(&world.root, ".gitlab-ci.yml", "a: 1\n")?;
    world.refused(&[], "this project is for GitLab")?;
    assert_eq!(world.git(&["-C", main, "remote"])?, "");
    assert_eq!(world.calls(), "");
    Ok(())
}

#[test]
fn a_plan_without_branch_rules_is_told_and_stops_nothing() -> Tested {
    let world = World::new("new-free")?;
    world.mark("free")?;
    world.passes(&[], &["only with a paid plan", "ask the person"])?;
    assert!(world.is_on_github());
    Ok(())
}

#[test]
fn with_local_nothing_leaves_the_machine() -> Tested {
    let world = World::new("new-local")?;
    world.passes(&["--local"], &["nothing left this machine"])?;
    assert_eq!(world.calls(), "");
    assert_eq!(world.git(&["remote"])?, "");
    Ok(())
}
