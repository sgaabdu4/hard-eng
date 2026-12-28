#![cfg(target_os = "linux")]
mod command;
mod scratch;
mod tidy_world;

#[path = "tidy/merged.rs"]
mod merged;
#[path = "tidy/rest.rs"]
mod rest;
#[path = "tidy/safe.rs"]
mod safe;

use std::error::Error;
use std::fs::{self, File};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tidy_world::{Tested, World, set_age};

#[test]
fn work_that_the_base_holds_in_any_merge_shape_goes_and_other_work_stays() -> Tested {
    let world = World::new("tidy-shapes")?;
    let squashed = world.work("squashed", "a.txt")?;
    let merged = world.work("merged", "b.txt")?;
    let rebased = world.work("rebased", "c.txt")?;
    let unmerged = world.work("unmerged", "d.txt")?;
    let further = world.work("further", "e.txt")?;
    let reverted = world.work("reverted", "f.txt")?;
    let reverted_merge = world.work("reverted-merge", "g.txt")?;
    world.squash("squashed")?;
    world.merge("merged")?;
    world.commit(&world.host, "other.txt", "other\n")?;
    world.push_host()?;
    world.rebase("rebased")?;
    world.squash("further")?;
    world.commit(&further, "e.txt", "e\nmore\n")?;
    let squash = world.squash("reverted")?;
    world.revert(&squash)?;
    let merge = world.merge("reverted-merge")?;
    world.revert_merge(&merge)?;
    world.fetch()?;

    let out = world.tidy()?;
    out.gone(&squashed)?;
    out.gone(&merged)?;
    out.gone(&rebased)?;
    out.kept(&unmerged, "is not in origin/main")?;
    out.kept(&further, "is not in origin/main")?;
    out.kept(&reverted, "is not in origin/main")?;
    // The commits of a merge commit stay in the history of the base, so nothing is lost.
    out.gone(&reverted_merge)?;
    for branch in ["squashed", "merged", "rebased", "reverted-merge"] {
        assert!(!world.has_branch(branch)?, "{branch}\n{}", out.all);
    }
    for branch in ["unmerged", "further", "reverted"] {
        assert!(world.has_branch(branch)?, "{branch}");
    }
    assert!(world.main.join(".git").is_dir(), "the main checkout stays");
    assert!(!out.all.contains(&World::shown(&world.main)), "{}", out.all);
    assert_eq!(out.code, Some(0), "{}", out.all);
    Ok(())
}

#[test]
fn of_two_related_branches_only_the_merged_one_goes() -> Tested {
    let world = World::new("tidy-related")?;
    let first = world.work("first", "a.txt")?;
    let second = world.path("second");
    world.git(
        &world.main,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "second",
            World::text(&second)?,
            "first",
        ],
    )?;
    world.commit(&second, "b.txt", "b\n")?;
    world.squash("first")?;
    world.fetch()?;
    let out = world.tidy()?;
    out.gone(&first)?;
    out.kept(&second, "is not in origin/main")?;
    Ok(())
}

#[test]
fn a_worktree_with_no_commit_of_its_own_goes_only_after_a_day_of_rest() -> Tested {
    let world = World::new("tidy-fresh")?;
    let fresh = world.add("fresh")?;
    let old = world.add("old")?;
    let detached = world.path("detached");
    let detached_old = world.path("detached-old");
    for path in [&detached, &detached_old] {
        world.git(
            &world.main,
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                World::text(path)?,
                "origin/main",
            ],
        )?;
    }
    world.commit(&world.host, "other.txt", "other\n")?;
    world.push_host()?;
    world.fetch()?;
    set_age(&world, &old, 2)?;
    set_age(&world, &detached_old, 2)?;
    let out = world.tidy()?;
    out.kept(&fresh, "24 hours")?;
    out.kept(&detached, "24 hours")?;
    out.gone(&old)?;
    out.gone(&detached_old)?;
    assert!(!world.has_branch("old")?);
    Ok(())
}

#[test]
fn a_detached_head_with_its_own_commit_in_the_base_goes() -> Tested {
    let world = World::new("tidy-detached-work")?;
    let merged = world.work("merged", "a.txt")?;
    let open = world.work("open", "b.txt")?;
    world.squash("merged")?;
    world.fetch()?;
    for tree in [&merged, &open] {
        world.git(tree, &["checkout", "-q", "--detach"])?;
    }
    let out = world.tidy()?;
    out.gone(&merged)?;
    out.kept(&open, "is not in origin/main")?;
    Ok(())
}

#[test]
fn a_change_a_new_file_a_hidden_change_and_a_lock_each_keep_a_worktree() -> Tested {
    let world = World::new("tidy-unsaved")?;
    let changed = world.merged("changed")?;
    let staged = world.merged("staged")?;
    let new = world.merged("new-file")?;
    let hidden = world.merged("hidden")?;
    let locked = world.merged("locked")?;
    let bisect = world.merged("bisect")?;
    let merging = world.merged("merging")?;
    let clean = world.merged("clean")?;
    world.fetch()?;
    fs::write(changed.join("README.md"), "changed\n")?;
    fs::write(staged.join("README.md"), "staged\n")?;
    world.git(&staged, &["add", "README.md"])?;
    fs::write(new.join("note.txt"), "new\n")?;
    world.git(
        &hidden,
        &["update-index", "--assume-unchanged", "README.md"],
    )?;
    fs::write(hidden.join("README.md"), "hidden\n")?;
    world.git(
        &world.main,
        &[
            "worktree",
            "lock",
            "--reason",
            "mine",
            World::text(&locked)?,
        ],
    )?;
    world.git(&bisect, &["bisect", "start"])?;
    world.git(
        &merging,
        &["merge", "-q", "--no-ff", "--no-commit", "origin/main"],
    )?;
    let out = world.tidy()?;
    out.kept(&changed, "README.md")?;
    out.kept(&staged, "not committed")?;
    out.kept(&new, "note.txt")?;
    out.kept(&hidden, "hidden")?;
    out.kept(&locked, "locked: mine")?;
    out.kept(&bisect, "a bisect")?;
    out.kept(&merging, "a merge")?;
    out.gone(&clean)?;
    Ok(())
}

#[test]
fn a_stash_keeps_the_worktree_of_its_branch_and_no_other() -> Tested {
    let world = World::new("tidy-stash")?;
    let stashed = world.merged("stashed")?;
    let other = world.merged("other")?;
    let detached = world.merged("detached")?;
    world.fetch()?;
    world.git(&detached, &["checkout", "-q", "--detach"])?;
    for tree in [&stashed, &detached] {
        fs::write(tree.join("README.md"), "stashed\n")?;
        world.git(tree, &["stash", "push", "-q", "-m", "later"])?;
    }
    let out = world.tidy()?;
    out.kept(&stashed, "stash")?;
    out.kept(&detached, "stash")?;
    out.gone(&other)?;
    Ok(())
}

#[test]
fn an_ignored_file_goes_only_when_a_tool_makes_it_again_or_the_main_checkout_has_it() -> Tested {
    let world = World::new("tidy-ignored")?;
    for (name, text) in [
        (".env.local", "KEY=main\n"),
        ("local/seed.sql", "seed\n"),
        (".env.test", "A=1\n"),
    ] {
        world.write(&world.main, name, text)?;
    }
    let own_env = world.merged("own-env")?;
    let same_env = world.merged("same-env")?;
    let link_in = world.merged("link-in")?;
    let link_out = world.merged("link-out")?;
    for name in ["Cargo.toml", "package.json", "packages/x/package.json"] {
        world.write(&world.host, name, "{}\n")?;
    }
    world.commit(&world.host, "tool-files.txt", "tools\n")?;
    world.push_host()?;
    world.fetch()?;
    let tools = world.merged("tools")?;
    let log = world.merged("log")?;
    let folder = world.merged("folder")?;
    let same_folder = world.merged("same-folder")?;
    world.fetch()?;
    world.write(&own_env, ".env.local", "KEY=mine\n")?;
    world.write(&same_env, ".env.local", "KEY=main\n")?;
    symlink(world.main.join(".env.test"), link_in.join(".env.test"))?;
    let outside = world.top.join("outside.env");
    fs::write(&outside, "outside\n")?;
    symlink(&outside, link_out.join(".env.test"))?;
    for name in [
        "node_modules/a/index.js",
        "node_modules/a/.env",
        "packages/x/build/out.o",
        "target/debug/app",
        ".dart_tool/package_config.json",
        "__pycache__/a.pyc",
        "app.tsbuildinfo",
        "coverage/lcov.info",
    ] {
        world.write(&tools, name, "made\n")?;
    }
    world.write(&log, "run.log", "proof\n")?;
    world.write(&folder, "local/seed.sql", "seed\n")?;
    world.write(&folder, "local/answers.txt", "only here\n")?;
    world.write(&same_folder, "local/seed.sql", "seed\n")?;
    let out = world.tidy()?;
    out.kept(&own_env, ".env.local")?;
    out.gone(&same_env)?;
    out.gone(&link_in)?;
    out.kept(&link_out, ".env.test")?;
    out.gone(&tools)?;
    out.kept(&log, "run.log")?;
    out.kept(&folder, "local/answers.txt")?;
    out.gone(&same_folder)?;
    assert_eq!(fs::read_to_string(&outside)?, "outside\n");
    assert_eq!(fs::read_to_string(world.main.join(".env.test"))?, "A=1\n");
    Ok(())
}

#[test]
fn a_folder_with_tracked_files_is_no_tool_folder_by_its_name() -> Tested {
    let world = World::new("tidy-tracked")?;
    for name in ["scripts/build/run.sh", "target/.gitkeep"] {
        world.write(&world.host, name, "kept in Git\n")?;
        world.git(&world.host, &["add", "-f", name])?;
    }
    world.commit(&world.host, "Cargo.toml", "[workspace]\n")?;
    world.push_host()?;
    world.fetch()?;
    let own_env = world.merged("own-env")?;
    let deeper = world.merged("deeper")?;
    let outputs = world.merged("outputs")?;
    world.fetch()?;
    world.write(&own_env, "scripts/build/.env.local", "KEY=mine\n")?;
    world.write(&deeper, "scripts/build/notes/run.log", "proof\n")?;
    world.write(&outputs, "target/app", "made\n")?;
    world.write(&outputs, "scripts/build/__pycache__/a.pyc", "made\n")?;
    let out = world.tidy()?;
    out.kept(&own_env, "scripts/build/.env.local")?;
    out.kept(&deeper, "scripts/build/notes/run.log")?;
    out.gone(&outputs)?;
    Ok(())
}

#[test]
fn what_a_link_in_a_worktree_points_to_stays() -> Tested {
    let world = World::new("tidy-links")?;
    let kept = world.top.join("elsewhere");
    fs::create_dir_all(&kept)?;
    fs::write(kept.join("data"), "data\n")?;
    let tree = world.add("linked")?;
    symlink(&kept, tree.join("shared"))?;
    world.git(&tree, &["add", "shared"])?;
    world.git(&tree, &["commit", "-q", "-m", "link"])?;
    world.squash("linked")?;
    world.fetch()?;
    fs::create_dir_all(tree.join("node_modules"))?;
    symlink(&kept, tree.join("node_modules/dependency"))?;
    let out = world.tidy()?;
    out.gone(&tree)?;
    assert_eq!(fs::read_to_string(kept.join("data"))?, "data\n");
    Ok(())
}

#[test]
fn a_path_with_spaces_and_a_line_end_is_named_on_one_line_and_removed() -> Tested {
    let world = World::new("tidy-names")?;
    let tree = world.path("wt with a space\nand a line end");
    world.git(
        &world.main,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "odd",
            World::text(&tree)?,
            "origin/main",
        ],
    )?;
    world.commit(&tree, "a.txt", "a\n")?;
    let open = world.path("open one\ntoo");
    world.git(
        &world.main,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "open",
            World::text(&open)?,
            "origin/main",
        ],
    )?;
    world.commit(&open, "b.txt", "b\n")?;
    world.squash("odd")?;
    world.fetch()?;
    let out = world.tidy()?;
    out.gone(&tree)?;
    out.kept(&open, "is not in origin/main")?;
    assert_eq!(out.out.lines().count(), 2, "{}", out.all);
    Ok(())
}

#[test]
fn a_worktree_that_a_process_works_in_or_the_command_started_in_stays() -> Tested {
    let world = World::new("tidy-live")?;
    let busy = world.merged("busy")?;
    let started = world.merged("started")?;
    let inside = started.join("sub");
    fs::create_dir(&inside)?;
    world.fetch()?;
    let mut sleeper = Command::new("sleep")
        .arg("120")
        .current_dir(&busy)
        .stdout(Stdio::null())
        .spawn()?;
    let out = world.tidy_from(&inside, &[]);
    let ended = sleeper.kill().and_then(|()| sleeper.wait());
    let out = out?;
    ended?;
    out.kept(&busy, &format!("process {}", sleeper.id()))?;
    out.kept(&started, "started in it")?;
    let out = world.tidy()?;
    out.gone(&busy)?;
    out.gone(&started)?;
    assert!(!busy.exists() && !started.exists());
    Ok(())
}

#[test]
fn a_booking_and_a_lock_of_the_program_each_keep_a_worktree() -> Tested {
    let world = World::new("tidy-held")?;
    let booked = world.merged("booked")?;
    let reviewed = world.merged("reviewed")?;
    let free = world.merged("free")?;
    let unread = world.merged("unread")?;
    let temp = world.top.join("tmp");
    let run = temp.join(format!(
        "hard-eng-regression-1-{}",
        hard_eng::work::unique()
    ));
    fs::create_dir_all(&run)?;
    let scratch = run.join("old");
    world.git(
        &world.main,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            World::text(&scratch)?,
            "origin/main",
        ],
    )?;
    world.fetch()?;
    set_age(&world, &scratch, 2)?;
    let data = world.data()?;
    world.plant_booking(&data, &booked, std::process::id())?;
    world.plant_booking(&data, &free, u32::MAX - 7)?;
    world.plant_booking(&data, &unread, u32::MAX - 8)?;
    let guard = hard_eng::tools::sha256_hex(format!("{}-1", u32::MAX - 8).as_bytes());
    let guard = data.join("bookings").join(guard);
    std::os::unix::fs::symlink(&guard, &guard)?;
    let shelf = world.review_lock(&data, "reviewed")?;
    let held = File::create(shelf)?;
    held.lock()?;
    let run_lock = File::open(&run)?;
    run_lock.lock()?;
    let out = world.tidy()?;
    out.kept(&booked, "booking")?;
    out.kept(&reviewed, "review")?;
    out.kept(&scratch, "a run of hard-eng")?;
    out.kept(&unread, "")?;
    out.gone(&free)?;
    drop((held, run_lock));
    fs::remove_dir_all(data.join("bookings"))?;
    let out = world.tidy()?;
    out.gone(&booked)?;
    out.gone(&reviewed)?;
    out.gone(&scratch)?;
    Ok(())
}

#[test]
fn a_dry_run_says_the_same_and_changes_nothing() -> Tested {
    let world = World::new("tidy-dry")?;
    let done = world.merged("done")?;
    let open = world.work("open", "b.txt")?;
    world.fetch()?;
    let dry = world.tidy_from(&world.main, &["--dry-run"])?;
    assert!(done.exists() && open.exists() && world.has_branch("done")?);
    let real = world.tidy()?;
    let lines = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|line| !line.contains("dry run"))
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(lines(&dry.out), lines(&real.out));
    assert!(dry.out.contains("dry run"), "{}", dry.all);
    assert!(!done.exists() && open.exists());
    Ok(())
}

#[test]
fn with_no_sure_base_every_worktree_stays() -> Tested {
    let world = World::new("tidy-no-base")?;
    let done = world.merged("done")?;
    world.fetch()?;
    world.git(&world.main, &["remote", "set-head", "origin", "--delete"])?;
    let out = world.tidy()?;
    out.kept(&done, "the base branch is not known")?;
    fs::write(
        world.main.join("hard-eng.json"),
        "{\"schema_version\": 1, \"base_branch\": \"gone\"}",
    )?;
    let out = world.tidy()?;
    out.kept(&done, "origin/gone")?;
    fs::write(
        world.main.join("hard-eng.json"),
        "{\"schema_version\": 1, \"base_branch\": \"main\"}",
    )?;
    fs::write(world.main.join(".git/info/exclude"), "hard-eng.json\n")?;
    let shallow = world.main.join(".git/shallow");
    fs::write(
        &shallow,
        format!(
            "{}\n",
            world.git(&world.main, &["rev-list", "--max-parents=0", "origin/main"])?
        ),
    )?;
    let out = world.tidy()?;
    out.kept(&done, "shallow")?;
    fs::remove_file(&shallow)?;
    let out = world.tidy()?;
    out.gone(&done)?;
    Ok(())
}

#[test]
fn the_named_base_branch_counts_and_a_worktree_that_holds_it_stays() -> Tested {
    let world = World::new("tidy-named-base")?;
    let done = world.work("done", "a.txt")?;
    world.git(&done, &["push", "-q", "origin", "HEAD:develop"])?;
    world.fetch()?;
    let out = world.tidy()?;
    out.kept(&done, "is not in origin/main")?;
    world.write(
        &world.main,
        "hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"develop\"}",
    )?;
    let base = world.path("base");
    world.git(
        &world.main,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "develop",
            World::text(&base)?,
            "origin/develop",
        ],
    )?;
    set_age(&world, &base, 2)?;
    let out = world.tidy()?;
    out.gone(&done)?;
    out.kept(&base, "base branch")?;
    Ok(())
}

#[test]
fn an_old_state_of_origin_is_told_with_its_age() -> Tested {
    let world = World::new("tidy-age")?;
    world.merged("done")?;
    world.fetch()?;
    let out = world.tidy_from(&world.main, &["--dry-run"])?;
    assert!(!out.all.contains("days ago"), "{}", out.all);
    world.age_origin(3)?;
    let out = world.tidy_from(&world.main, &["--dry-run"])?;
    assert!(
        out.out.contains("origin/main was last updated 3 days ago")
            && out.out.contains("git fetch origin"),
        "{}",
        out.all
    );
    Ok(())
}

#[test]
fn a_branch_that_another_worktree_has_or_that_moved_stays() -> Tested {
    let world = World::new("tidy-shared-branch")?;
    let done = world.merged("done")?;
    let second = world.path("second");
    world.git(
        &world.main,
        &[
            "worktree",
            "add",
            "-q",
            "--force",
            World::text(&second)?,
            "done",
        ],
    )?;
    world.git(&world.main, &["worktree", "lock", World::text(&second)?])?;
    world.fetch()?;
    let out = world.tidy()?;
    out.gone(&done)?;
    out.kept(&second, "locked")?;
    assert!(world.has_branch("done")?, "{}", out.all);
    Ok(())
}

#[test]
fn a_worktree_with_submodules_goes_only_when_nothing_in_them_would_be_lost() -> Tested {
    let world = World::new("tidy-submodules")?;
    world.add_submodule()?;
    let names = [
        "clean", "plain", "dirty", "commit", "deinit", "stash", "ignored", "made",
    ];
    let mut trees = Vec::new();
    for name in names {
        trees.push(world.merged(name)?);
    }
    let [clean, plain, dirty, commit, deinit, stash, ignored, made] = &trees[..] else {
        return Err("not eight worktrees".into());
    };
    world.fetch()?;
    for tree in [clean, dirty, commit, deinit, stash, ignored, made] {
        world.git(tree, &["submodule", "update", "-q", "--init"])?;
    }
    fs::write(dirty.join("vendor/lib/lib.txt"), "changed\n")?;
    for tree in [commit, deinit] {
        let lib = tree.join("vendor/lib");
        let pinned = world.git(&lib, &["rev-parse", "HEAD"])?;
        world.commit(&lib, "new.txt", "only here\n")?;
        world.git(&lib, &["checkout", "-q", &pinned])?;
    }
    // Its folder is emptied as `deinit` does, but the settings that the main checkout shares stay.
    fs::remove_dir_all(deinit.join("vendor/lib"))?;
    fs::create_dir(deinit.join("vendor/lib"))?;
    let lib = stash.join("vendor/lib");
    fs::write(lib.join("lib.txt"), "stashed\n")?;
    world.git(&lib, &["stash", "push", "-q"])?;
    world.write(&ignored.join("vendor/lib"), "secret", "only here\n")?;
    world.write(&made.join("vendor/lib"), "node_modules/a.js", "made\n")?;
    let out = world.tidy()?;
    out.gone(clean)?;
    out.gone(plain)?;
    out.gone(made)?;
    out.kept(dirty, "vendor/lib")?;
    out.kept(commit, "origin does not have")?;
    out.kept(deinit, "origin does not have")?;
    out.kept(stash, "vendor/lib")?;
    out.kept(ignored, "vendor/lib/secret")?;
    assert!(
        world.main.join("vendor/lib/lib.txt").exists(),
        "the main checkout keeps its library"
    );
    assert!(
        !world
            .git(&world.main, &["submodule", "status"])?
            .starts_with('-')
    );
    assert_eq!(out.code, Some(0), "{}", out.all);
    Ok(())
}

const NEW: &str = "2099-01-01T00:00:00.5Z";
const OLD: &str = "2001-01-01T00:00:00+02:00";

#[test]
fn the_containers_of_a_removed_worktree_go_with_their_volumes_and_networks() -> Tested {
    let world = World::new("tidy-docker")?;
    let done = world.merged("done")?;
    world.fetch()?;
    let anonymous = "a".repeat(64);
    world.containers(&[
        (
            "c1",
            "sha256:one",
            "wt-done",
            &done,
            &["wt-done_data", &anonymous],
        ),
        ("c2", "sha256:two", "wt-done", &done, &["outside"]),
        ("c3", "sha256:two", "rest", &world.main, &[]),
    ])?;
    world.project(
        "wt-done",
        &["wt-done_data", "wt-done_old"],
        &["wt-done_default"],
    )?;
    world.volumes(&[
        ("wt-done_data", NEW),
        ("wt-done_old", OLD),
        (&anonymous, NEW),
    ])?;
    let dry = world.tidy_from(&world.main, &["--dry-run"])?;
    assert!(
        world.calls().iter().all(|call| {
            [
                "ps ",
                "inspect ",
                "volume ls ",
                "volume inspect ",
                "network ls ",
                "context inspect ",
            ]
            .iter()
            .any(|question| call.starts_with(question))
        }),
        "{:?}",
        world.calls()
    );
    let out = world.tidy()?;
    out.gone(&done)?;
    let calls = world.calls();
    for wanted in [
        "stop c1 c2".to_owned(),
        "rm c1 c2".to_owned(),
        "network rm wt-done_default".to_owned(),
    ] {
        assert!(calls.contains(&wanted), "{wanted:?} not in {calls:?}");
    }
    assert!(
        !calls.iter().any(|call| call.starts_with("volume rm")),
        "{calls:?}"
    );
    for words in [
        format!("`docker volume rm {anonymous} wt-done_data`"),
        "`docker volume rm wt-done_old`".to_owned(),
    ] {
        assert!(out.out.contains(&words), "{words:?} not in {}", out.all);
    }
    assert!(!out.out.contains("outside"), "{}", out.all);
    assert!(
        out.out.contains("1 image") && out.out.contains("docker image prune"),
        "{}",
        out.all
    );
    assert!(
        !calls
            .iter()
            .any(|call| call.starts_with("image") || call.starts_with("rmi"))
    );
    let named = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|line| !line.contains("dry run"))
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(named(&dry.out), named(&out.out));
    Ok(())
}

#[test]
fn a_compose_project_that_also_runs_elsewhere_stays_whole() -> Tested {
    let world = World::new("tidy-docker-shared")?;
    let done = world.merged("done")?;
    world.fetch()?;
    world.containers(&[
        ("c1", "sha256:one", "shared", &done, &["shared_data"]),
        ("c2", "sha256:one", "shared", &world.main, &[]),
    ])?;
    world.project("shared", &["shared_data"], &["shared_default"])?;
    world.volumes(&[("shared_data", NEW)])?;
    let out = world.tidy()?;
    out.gone(&done)?;
    assert!(
        !world
            .calls()
            .iter()
            .any(|call| call.starts_with("stop") || call.contains("rm ")),
        "{:?}",
        world.calls()
    );
    assert!(out.out.contains("shared"), "{}", out.all);
    Ok(())
}

#[test]
fn a_docker_that_does_not_answer_or_refuses_keeps_the_worktree() -> Tested {
    let world = World::new("tidy-docker-silent")?;
    let done = world.merged("done")?;
    world.fetch()?;
    fs::write(world.docker.join("fail"), "")?;
    let out = world.tidy()?;
    out.kept(&done, "Cannot connect to the Docker daemon")?;
    fs::remove_file(world.docker.join("fail"))?;
    fs::write(world.docker.join("hang"), "")?;
    let begin = std::time::Instant::now();
    let out = world.tidy()?;
    out.kept(&done, "10 seconds")?;
    assert!(begin.elapsed().as_secs() < 25, "{:?}", begin.elapsed());
    fs::remove_file(world.docker.join("hang"))?;
    world.containers(&[("c1", "sha256:one", "wt-done", &done, &[])])?;
    world.project("wt-done", &["wt-done_data"], &[])?;
    world.volumes(&[("wt-done_data", NEW)])?;
    world.project("wt-done", &["wt-done_data"], &["wt-done_default"])?;
    fs::write(world.docker.join("busy-network"), "")?;
    let out = world.tidy()?;
    out.kept(&done, "network is in use")?;
    out.kept(&done, "`docker volume rm wt-done_data`")?;
    assert!(world.has_branch("done")?);
    assert_eq!(out.code, Some(1), "{}", out.all);
    world.no_docker()?;
    let before = world.calls();
    let out = world.tidy()?;
    out.gone(&done)?;
    assert_eq!(world.calls(), before);
    Ok(())
}

#[test]
fn a_file_that_comes_after_the_checks_keeps_the_worktree() -> Tested {
    let world = World::new("tidy-late")?;
    let done = world.merged("done")?;
    world.fetch()?;
    world.containers(&[("c1", "sha256:one", "own", &done, &[])])?;
    world.project("own", &[], &[])?;
    let late = done.join("late.txt");
    fs::write(
        world.docker.join("on-stop"),
        format!("echo written > '{}'\n", World::text(&late)?),
    )?;
    let out = world.tidy()?;
    out.kept(&done, "late.txt")?;
    out.kept(&done, "its containers are already removed")?;
    assert!(late.exists() && world.has_branch("done")?);
    Ok(())
}

#[test]
fn a_folder_that_is_no_longer_the_worktree_that_git_lists_stays() -> Tested {
    let world = World::new("tidy-replaced")?;
    let replaced = world.merged("replaced")?;
    let nested = world.main.join("trees/nested");
    world.git(
        &world.main,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "nested",
            World::text(&nested)?,
            "origin/main",
        ],
    )?;
    set_age(&world, &nested, 2)?;
    world.fetch()?;
    fs::remove_file(replaced.join(".git"))?;
    world.git(&replaced, &["init", "-q"])?;
    world.commit(&replaced, "own.txt", "only here\n")?;
    fs::remove_file(nested.join(".git"))?;
    let out = world.tidy()?;
    out.kept(&replaced, "not the worktree that Git lists")?;
    let line = format!("hard-eng tidy: kept {}: ", World::shown(&nested));
    assert!(out.out.contains(&line), "{}", out.all);
    assert!(replaced.join("own.txt").exists() && nested.join("README.md").exists());
    Ok(())
}

#[test]
fn a_worktree_that_changes_while_its_containers_go_stays() -> Tested {
    let world = World::new("tidy-changes")?;
    let committed = world.merged("committed")?;
    let locked = world.merged("locked")?;
    world.fetch()?;
    world.git(&committed, &["checkout", "-q", "--detach"])?;
    world.containers(&[
        ("c1", "sha256:one", "first", &committed, &[]),
        ("c2", "sha256:one", "second", &locked, &[]),
    ])?;
    fs::write(
        world.docker.join("on-stop"),
        format!(
            "case \"$last\" in\nc1) git -C '{}' -c user.name=late -c user.email=late@example.invalid commit -q --allow-empty -m late ;;\nc2) git -C '{}' worktree lock '{}' ;;\nesac\n",
            World::text(&committed)?,
            World::text(&world.main)?,
            World::text(&locked)?,
        ),
    )?;
    let out = world.tidy()?;
    out.kept(&committed, "changed while")?;
    out.kept(&locked, "locked")?;
    let late = world.git(&committed, &["log", "-1", "--format=%s"])?;
    assert_eq!(late, "late");
    Ok(())
}

#[test]
fn a_folder_that_this_account_cannot_empty_keeps_the_whole_worktree() -> Tested {
    let world = World::new("tidy-rights")?;
    let shut = world.merged("shut")?;
    let unread = world.merged("unread")?;
    world.fetch()?;
    world.write(&shut, "node_modules/made/file", "made\n")?;
    world.write(&unread, "kept/file", "only here\n")?;
    let modes = [
        (shut.join("node_modules/made"), 0o500),
        (unread.join("kept"), 0o000),
    ];
    for (folder, mode) in &modes {
        fs::set_permissions(folder, fs::Permissions::from_mode(*mode))?;
    }
    let out = world.tidy();
    for (folder, _) in &modes {
        let _ = fs::set_permissions(folder, fs::Permissions::from_mode(0o755));
    }
    let out = out?;
    out.kept(&shut, "node_modules/made")?;
    out.kept(&unread, "kept")?;
    assert!(shut.join("README.md").exists() && unread.join("README.md").exists());
    Ok(())
}

#[test]
fn a_branch_that_another_worktree_rebases_stays() -> Tested {
    let world = World::new("tidy-rebasing")?;
    let done = world.merged("done")?;
    let other = world.path("other");
    world.git(
        &world.main,
        &[
            "worktree",
            "add",
            "-q",
            "--force",
            World::text(&other)?,
            "done",
        ],
    )?;
    world.fetch()?;
    let stopped = world.git(&other, &["rebase", "--exec", "false", "HEAD~1"]);
    assert!(stopped.is_err(), "the case needs a rebase that stops");
    let out = world.tidy()?;
    out.gone(&done)?;
    out.kept(&other, "a rebase")?;
    assert!(world.has_branch("done")?, "{}", out.all);
    assert!(!out.all.contains("with its branch done"), "{}", out.all);
    assert_eq!(out.code, Some(0), "{}", out.all);
    Ok(())
}

#[test]
fn a_docker_that_does_not_answer_is_asked_one_time_in_a_run() -> Tested {
    let world = World::new("tidy-docker-once")?;
    let first = world.merged("first")?;
    let second = world.merged("second")?;
    world.fetch()?;
    fs::write(world.docker.join("fail"), "")?;
    let out = world.tidy()?;
    out.kept(&first, "Cannot connect")?;
    out.kept(&second, "Cannot connect")?;
    assert_eq!(world.calls().len(), 2, "{:?}", world.calls());
    Ok(())
}

/// No call may remove a volume or a network with one of these names.
fn stays(world: &World, names: &[&str]) {
    let calls = world.calls();
    for name in names {
        assert!(
            !calls.iter().any(|call| {
                (call.starts_with("volume rm ") || call.starts_with("network rm "))
                    && call.split(' ').any(|word| word == *name)
            }),
            "{name} in {calls:?}"
        );
    }
}

#[test]
fn a_volume_of_the_main_checkout_with_the_same_project_name_stays() -> Tested {
    let world = World::new("tidy-docker-infra")?;
    world.write(&world.main, "infra/compose.yaml", "services: {}\n")?;
    let done = world.merged("done")?;
    world.fetch()?;
    // The main checkout ran `up` then `down` after the worktree was made: only its volume is left.
    let anonymous = "b".repeat(64);
    let inside = done.join("infra");
    world.containers(&[(
        "c1",
        "sha256:one",
        "infra",
        &inside,
        &["infra_db", &anonymous],
    )])?;
    world.project("infra", &["infra_db"], &["infra_default"])?;
    world.volumes(&[("infra_db", NEW), (&anonymous, NEW)])?;
    let out = world.tidy()?;
    out.gone(&done)?;
    stays(&world, &["infra_db", "infra_default"]);
    let calls = world.calls();
    stays(&world, &[&anonymous]);
    assert!(calls.contains(&"rm c1".to_owned()), "{calls:?}");
    let unnamed = format!("`docker volume rm {anonymous}`");
    for words in [
        unnamed.as_str(),
        "compose project infra",
        "`docker volume rm infra_db`",
        "`docker network rm infra_default`",
    ] {
        assert!(out.out.contains(words), "{words:?} not in {}", out.all);
    }
    Ok(())
}

#[test]
fn a_project_name_that_another_checkout_can_use_keeps_its_volumes() -> Tested {
    let world = World::new("tidy-docker-names")?;
    world.commit(&world.host, "infra/compose.yaml", "services: {}\n")?;
    world.push_host()?;
    world.fetch()?;
    // A name from `name:`, `-p` or `COMPOSE_PROJECT_NAME`.
    let named = world.merged("named")?;
    // The folder name of another worktree, and of the main checkout.
    let twin = world.path("a/app");
    let other = world.path("b/app");
    let like_main = world.path("c/main");
    // Started below the top, with the folder name of the worktree from `-p`.
    let below = world.merged("below")?;
    for (branch, to) in [
        ("twin", &twin),
        ("other", &other),
        ("like-main", &like_main),
    ] {
        let tree = world.merged(branch)?;
        fs::create_dir_all(to.parent().ok_or("no folder")?)?;
        world.git(
            &world.main,
            &["worktree", "move", World::text(&tree)?, World::text(to)?],
        )?;
    }
    world.fetch()?;
    let inside = below.join("sub");
    world.containers(&[
        ("c1", "sha256:one", "shared", &named, &[]),
        ("c2", "sha256:one", "app", &twin, &[]),
        ("c3", "sha256:one", "main", &like_main, &[]),
        ("c4", "sha256:one", "wt-below", &inside, &[]),
    ])?;
    let projects = ["shared", "app", "main", "wt-below"];
    let mut volumes = Vec::new();
    for project in projects {
        let data = format!("{project}_data");
        let network = format!("{project}_default");
        world.project(project, &[&data], &[&network])?;
        volumes.push((data, network));
    }
    let made: Vec<(&str, &str)> = volumes.iter().map(|one| (one.0.as_str(), NEW)).collect();
    world.volumes(&made)?;
    let out = world.tidy()?;
    for tree in [&named, &twin, &other, &like_main, &below] {
        out.gone(tree)?;
    }
    for (data, network) in &volumes {
        stays(&world, &[data, network]);
        let command = format!("`docker volume rm {data}`");
        assert!(out.out.contains(&command), "{command} not in {}", out.all);
    }
    // The last case: a worktree with the name of a folder that the repository has.
    let deep = world.path("d/infra");
    world.git(
        &world.main,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "deep",
            World::text(&deep)?,
            "origin/main",
        ],
    )?;
    set_age(&world, &deep, 2)?;
    world.containers(&[("c5", "sha256:one", "infra", &deep, &[])])?;
    world.project("infra", &["infra_data"], &["infra_default"])?;
    world.volumes(&[("infra_data", NEW)])?;
    let out = world.tidy()?;
    out.gone(&deep)?;
    stays(&world, &["infra_data", "infra_default"]);
    Ok(())
}

#[test]
fn the_folder_name_counts_in_the_form_that_compose_makes_of_it() -> Tested {
    let world = World::new("tidy-docker-form")?;
    let tree = world.merged("form")?;
    let odd = world.path("_Wt.Two X-1");
    world.git(
        &world.main,
        &["worktree", "move", World::text(&tree)?, World::text(&odd)?],
    )?;
    world.fetch()?;
    world.containers(&[("c1", "sha256:one", "wttwox-1", &odd, &[])])?;
    world.project("wttwox-1", &["wttwox-1_data"], &["wttwox-1_default"])?;
    world.volumes(&[("wttwox-1_data", NEW)])?;
    let out = world.tidy()?;
    out.gone(&odd)?;
    let calls = world.calls();
    stays(&world, &["wttwox-1_data"]);
    let own = "network rm wttwox-1_default";
    assert!(calls.iter().any(|call| call == own), "{calls:?}");
    let command = "`docker volume rm wttwox-1_data`";
    assert!(out.out.contains(command), "{}", out.all);
    Ok(())
}

#[test]
fn a_bare_repository_is_refused_with_the_way_to_remove_a_worktree() -> Tested {
    let world = World::new("tidy-bare")?;
    let bare = world.path("bare.git");
    let origin = world.path("origin.git");
    let clone = [
        "clone",
        "-q",
        "--bare",
        World::text(&origin)?,
        World::text(&bare)?,
    ];
    world.git(&world.top, &clone)?;
    let tree = world.path("wt-b");
    let add = [
        "worktree",
        "add",
        "-q",
        "-b",
        "b",
        World::text(&tree)?,
        "main",
    ];
    world.git(&bare, &add)?;
    for folder in [&bare, &tree] {
        let out = world.tidy_from(folder, &[])?;
        assert_eq!(out.code, Some(1), "{}", out.all);
        for words in [
            "bare",
            "Nothing was removed",
            "`git worktree remove <folder>`",
        ] {
            assert!(out.all.contains(words), "{words:?} not in {}", out.all);
        }
    }
    assert!(tree.join(".git").exists());
    Ok(())
}

/// A worktree that is merged with these files, and one container that compose started in its top.
fn stack_of(
    world: &World,
    branch: &str,
    files: &[(&str, &str)],
) -> Result<PathBuf, Box<dyn Error>> {
    let tree = world.add(branch)?;
    world.commit(&tree, &format!("{branch}.txt"), "work\n")?;
    for (name, text) in files {
        world.commit(&tree, name, text)?;
    }
    world.squash(branch)?;
    Ok(tree)
}

/// Writes the same ignored file in the main checkout and in the worktree, so it is no work.
fn both(world: &World, tree: &Path, name: &str, text: &str) -> Tested {
    world.write(&world.main, name, text)?;
    world.write(tree, name, text)
}

#[test]
fn a_name_in_the_compose_files_keeps_the_named_volumes_and_networks() -> Tested {
    let world = World::new("tidy-docker-files")?;
    let named = "name: wt-named\nservices: {}\n";
    let trees = [
        ("named", vec![("named/compose.yaml", named)]),
        (
            "override",
            vec![("override/more.yaml", "services: {}\n---\nname: x\n")],
        ),
        (
            "merged-in",
            vec![("merged-in/compose.yaml", "x-a: &a {name: x}\n<<: *a\n")],
        ),
        (
            "used",
            vec![(
                "used/compose.yaml",
                "services:\n  a:\n    image: ${COMPOSE_PROJECT_NAME}\n",
            )],
        ),
        ("broken", vec![("broken/compose.yaml", "services: [\n")]),
        ("dot-env", vec![("dot-env/compose.yaml", "services: {}\n")]),
        (
            "env-file",
            vec![("env-file/stack.env", "COMPOSE_PROJECT_NAME=x\n")],
        ),
        (
            "env-link",
            vec![("env-link/compose.yaml", "services: {}\n")],
        ),
        ("gone", vec![]),
        ("outside", vec![]),
        ("unlisted", vec![]),
        // The good twins: a `name:` below the top, and env files with no project name.
        (
            "inner-name",
            vec![(
                "inner-name/compose.yaml",
                "services: {}\nvolumes:\n  data:\n    name: x\n",
            )],
        ),
        (
            "plain-env",
            vec![
                ("plain-env/compose.yaml", "services: {}\n"),
                ("plain-env/stack.env", "A=1\n"),
            ],
        ),
    ];
    let mut made = Vec::new();
    for (branch, files) in &trees {
        made.push((*branch, stack_of(&world, branch, files)?));
    }
    world.fetch()?;
    let tree = |branch: &str| -> Result<PathBuf, Box<dyn Error>> {
        let found = made.iter().find(|one| one.0 == branch);
        Ok(found.ok_or("no such worktree")?.1.clone())
    };
    both(
        &world,
        &tree("dot-env")?,
        "dot-env/.env",
        "COMPOSE_PROJECT_NAME=wt-dot-env\n",
    )?;
    both(&world, &tree("plain-env")?, "plain-env/.env", "A=1\n")?;
    world.write(&world.main, "env-link/.env", "A=1\n")?;
    symlink(
        world.main.join("env-link/.env"),
        tree("env-link")?.join("env-link/.env"),
    )?;

    let projects: Vec<String> = made.iter().map(|one| format!("wt-{}", one.0)).collect();
    let containers: Vec<(&str, &str, &str, &Path, &[&str])> = made
        .iter()
        .zip(&projects)
        .map(|(one, project)| {
            let volumes: &[&str] = &[];
            (
                one.0,
                "sha256:one",
                project.as_str(),
                one.1.as_path(),
                volumes,
            )
        })
        .collect();
    world.containers(&containers)?;
    let files = |branch: &str, names: &[&str]| -> Result<String, Box<dyn Error>> {
        let tree = tree(branch)?;
        let all: Vec<String> = names
            .iter()
            .map(|name| World::text(&tree.join(name)).map(str::to_owned))
            .collect::<Result<_, _>>()?;
        Ok(all.join(","))
    };
    for (branch, names) in [
        ("named", &["named/compose.yaml"][..]),
        ("override", &["compose.yaml", "override/more.yaml"]),
        ("merged-in", &["merged-in/compose.yaml"]),
        ("used", &["used/compose.yaml"]),
        ("broken", &["broken/compose.yaml"]),
        ("dot-env", &["dot-env/compose.yaml"]),
        ("env-link", &["env-link/compose.yaml"]),
        ("gone", &["compose.yaml", "no-such.yaml"]),
        ("inner-name", &["inner-name/compose.yaml"]),
        ("plain-env", &["plain-env/compose.yaml"]),
    ] {
        let listed = files(branch, names)?;
        world.label(branch, "project.config_files", Some(&listed))?;
    }
    for branch in ["env-file", "plain-env"] {
        let listed = files(branch, &[&format!("{branch}/stack.env")])?;
        world.label(branch, "project.environment_file", Some(&listed))?;
    }
    let of_main = world.main.join("compose.yaml");
    world.label(
        "outside",
        "project.config_files",
        Some(World::text(&of_main)?),
    )?;
    world.label("unlisted", "project.config_files", None)?;

    let names: Vec<(String, String)> = projects
        .iter()
        .map(|one| (format!("{one}_data"), format!("{one}_default")))
        .collect();
    for (project, (data, network)) in projects.iter().zip(&names) {
        world.project(project, &[data], &[network])?;
    }
    let volumes: Vec<(&str, &str)> = names.iter().map(|one| (one.0.as_str(), NEW)).collect();
    world.volumes(&volumes)?;

    let out = world.tidy()?;
    let calls = world.calls();
    for (branch, tree) in &made {
        out.gone(tree)?;
        let (data, network) = (format!("wt-{branch}_data"), format!("wt-{branch}_default"));
        if ["inner-name", "plain-env"].contains(branch) {
            stays(&world, &[&data]);
            let removed = calls.iter().any(|call| {
                call.starts_with("network rm ") && call.split(' ').any(|word| word == network)
            });
            assert!(removed, "{network} not in {calls:?}\n{}", out.all);
        } else {
            stays(&world, &[&data, &network]);
            for command in [
                format!("`docker volume rm {data}`"),
                format!("`docker network rm {network}`"),
            ] {
                assert!(out.out.contains(&command), "{command} not in {}", out.all);
            }
        }
    }
    for words in [
        "named/compose.yaml gives the project a name",
        "dot-env/.env holds COMPOSE_PROJECT_NAME",
        "env-file/stack.env holds COMPOSE_PROJECT_NAME",
        "no-such.yaml was not read",
        "is not in the worktree",
        "lists no compose file",
    ] {
        assert!(out.out.contains(words), "{words:?} not in {}", out.all);
    }
    Ok(())
}
