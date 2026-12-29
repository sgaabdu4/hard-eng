//! The run that `merge` and a session start begin beside themselves.
use super::safe::world;
use super::tidy_world::{Tested, World, set_age};
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn common(world: &World) -> PathBuf {
    world.main.join(".git")
}

fn notes(world: &World) -> Result<Vec<Value>, Box<dyn Error>> {
    match fs::read(common(world).join("hard-eng-merged.json")) {
        Ok(text) => Ok(serde_json::from_slice(&text)?),
        Err(_) => Ok(Vec::new()),
    }
}

/// The note of a merge of each branch at the commit that it has now.
fn note(world: &World, branches: &[&str], needed: Option<&str>) -> Tested {
    let mut all = Vec::new();
    for branch in branches {
        let head = world.git(&world.main, &["rev-parse", &format!("refs/heads/{branch}")])?;
        all.push(json!({
            "repo": "owner/name", "pull": 7, "branch": branch, "head": head, "tip": head,
            "needed": needed, "at": 1, "due": 1, "why": null,
        }));
    }
    let file = common(world).join("hard-eng-merged.json");
    Ok(fs::write(file, serde_json::to_vec(&all)?)?)
}

fn run(world: &World) -> Tested {
    let told = world.program_in(&common(world), &["hook", "tidy-merged"])?;
    assert_eq!(told.code, Some(0), "{}", told.all);
    assert_eq!(told.out, "", "{}", told.all);
    Ok(())
}

fn aside(world: &World) -> Vec<PathBuf> {
    let found = fs::read_dir(common(world).join("hard-eng-removed"));
    let mut all: Vec<PathBuf> = found
        .into_iter()
        .flatten()
        .flatten()
        .map(|one| one.path())
        .filter(|one| {
            one.file_name()
                .is_some_and(|name| name.as_encoded_bytes().contains(&b'-'))
        })
        .collect();
    all.sort();
    all
}

/// Gives a set aside folder a name as if it lay there for years.
fn make_old(world: &World, folder: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let name = folder.file_name().and_then(|name| name.to_str());
    let name = name.ok_or("no name")?;
    let (_, rest) = name.split_once('-').ok_or("no time")?;
    let all = common(world).join("hard-eng-removed");
    let old = format!("5-{rest}");
    fs::rename(folder, all.join(&old))?;
    fs::rename(
        all.join("markers").join(name),
        all.join("markers").join(&old),
    )?;
    Ok(all.join(old))
}

fn set_aside(world: &World, branch: &str) -> Result<PathBuf, Box<dyn Error>> {
    let end = format!("-wt_{branch}");
    let is_its = |one: &PathBuf| one.to_str().is_some_and(|one| one.ends_with(&end));
    Ok(aside(world)
        .into_iter()
        .find(is_its)
        .ok_or("not set aside")?)
}

/// What a marker begins with: when Git made the folder of the worktree.
fn made_at(world: &World, id: &str) -> Result<String, Box<dyn Error>> {
    use std::os::unix::fs::MetadataExt;
    let made = fs::metadata(common(world).join("worktrees").join(id).join("commondir"))?;
    Ok(format!("{}.{} seen", made.mtime(), made.mtime_nsec()))
}

fn why(world: &World, branch: &str, words: &str) -> Tested {
    let all = notes(world)?;
    let one = all
        .iter()
        .find(|note| note["branch"] == branch)
        .ok_or("no note")?;
    let why = one["why"].as_str().unwrap_or_default();
    assert!(why.contains(words), "{branch}: {words:?} not in {why:?}");
    assert!(world.has_branch(branch)?, "{branch}");
    Ok(())
}

#[test]
fn a_merged_worktree_is_set_aside_with_its_branch_and_can_come_back() -> Tested {
    let (world, trees) = world(
        "merged-goes",
        &["package.json", "Cargo.toml"],
        &["done", "bare"],
    )?;
    let [done, bare] = &trees[..] else {
        return Err("not two".into());
    };
    world.write(done, "dist/notes.md", "a note\n")?;
    world.write(done, "node_modules/a/index.js", "made\n")?;
    world.write(done, "target/CACHEDIR.TAG", "made\n")?;
    // An experiment that the agent took back. No word of the log says what made it.
    world.git(done, &["commit", "-q", "--allow-empty", "-m", "try"])?;
    let made = world.git(done, &["rev-parse", "HEAD"])?;
    world.git(done, &["reset", "-q", "--hard", "HEAD~1"])?;
    world.git(done, &["update-ref", "-m", "am: try", "HEAD", &made])?;
    let lost = world.git(done, &["rev-parse", "HEAD"])?;
    world.git(done, &["reset", "-q", "--hard", "HEAD~1"])?;
    let head = world.git(done, &["rev-parse", "HEAD"])?;
    set_age(&world, done, 1)?;
    // This branch has no worktree any more.
    world.git(&world.main, &["worktree", "remove", World::text(bare)?])?;
    // The base here knows nothing of the merge: the note is the proof.
    world.git(
        &world.main,
        &[
            "update-ref",
            "refs/remotes/origin/main",
            "refs/remotes/origin/main~2",
        ],
    )?;
    note(&world, &["done", "bare"], None)?;
    run(&world)?;
    assert_eq!(notes(&world)?, Vec::<Value>::new());
    assert!(!done.exists());
    assert!(!world.has_branch("done")? && !world.has_branch("bare")?);
    let listed = world.git(&world.main, &["worktree", "list"])?;
    assert_eq!(listed.lines().count(), 1, "{listed}");
    let kept = aside(&world);
    let folder = kept
        .iter()
        .find(|one| one.join("dist").exists())
        .ok_or("not set aside")?;
    assert_eq!(
        fs::read_to_string(folder.join("dist/notes.md"))?,
        "a note\n"
    );
    assert!(!folder.join("node_modules").exists());
    let refs = world.git(
        &world.main,
        &["for-each-ref", "--format=%(objectname)", "refs/hard-eng"],
    )?;
    assert!(refs.contains(&lost) && refs.contains(&head), "{refs}");
    assert!(
        world
            .git(
                &world.main,
                &["rev-parse", "--verify", "-q", "refs/remotes/origin/done"]
            )
            .is_err()
    );
    // After its days it goes for good, and a younger one stays.
    let old = make_old(&world, folder)?;
    let rest = "wt_done";
    world.git(
        &world.main,
        &[
            "update-ref",
            &format!("refs/hard-eng/removed/5-{rest}/{lost}"),
            &lost,
        ],
    )?;
    run(&world)?;
    assert!(!old.exists());
    assert_eq!(aside(&world).len(), kept.len() - 1);
    let refs = world.git(&world.main, &["for-each-ref", "refs/hard-eng/removed/"])?;
    assert!(!refs.contains("removed/5-") && !refs.is_empty(), "{refs}");
    Ok(())
}

#[test]
fn what_only_a_merged_worktree_has_keeps_it_and_its_branch() -> Tested {
    let files = [
        ("export", "dist/users.csv"),
        ("dump", "build/dump.sql.gz"),
        ("rows", "coverage/orders.parquet"),
        ("packed", "dist/users.csv.gz"),
        ("archive", "build/backup.tar.gz"),
        ("json", "dist/export.json"),
        ("secret", ".env.local"),
        ("new", "new.txt"),
    ];
    let mut branches: Vec<&str> = files.iter().map(|(branch, _)| *branch).collect();
    branches.extend([
        "changed", "ahead", "stashed", "locked", "young", "later", "bare",
    ]);
    let (world, trees) = world("merged-stays", &["package.json"], &branches)?;
    note(&world, &branches, None)?;
    for ((_, file), tree) in files.iter().zip(&trees) {
        world.write(tree, file, "only here\n")?;
    }
    let of = |name: &str| world.path(&format!("wt-{name}"));
    world.write(&of("changed"), "changed.txt", "more\n")?;
    world.commit(&of("ahead"), "ahead.txt", "more\n")?;
    world.write(&of("stashed"), "stashed.txt", "more\n")?;
    world.git(&of("stashed"), &["stash", "-q"])?;
    world.git(
        &world.main,
        &["worktree", "lock", World::text(&of("locked"))?],
    )?;
    for tree in trees.iter().filter(|tree| **tree != of("young")) {
        set_age(&world, tree, 1)?;
    }
    // These two have no worktree now: one got a commit after the merge, the other has a stash.
    world.commit(&of("later"), "later.txt", "more\n")?;
    world.write(&of("bare"), "bare.txt", "more\n")?;
    world.git(&of("bare"), &["stash", "-q"])?;
    for name in ["later", "bare"] {
        world.git(
            &world.main,
            &["worktree", "remove", World::text(&of(name))?],
        )?;
    }
    run(&world)?;
    why(&world, "later", "not merged")?;
    why(&world, "bare", "stash")?;
    for (branch, file) in files {
        why(&world, branch, file)?;
        assert!(of(branch).join(file).exists());
    }
    for (branch, words) in [
        ("changed", "changed.txt"),
        ("ahead", "not merged"),
        ("stashed", "stash"),
        ("locked", "locked"),
        ("young", "last hour"),
    ] {
        why(&world, branch, words)?;
        assert!(of(branch).exists());
    }
    assert_eq!(aside(&world).len(), 0);
    // What waits is not asked for again at once.
    let due = notes(&world)?[0]["due"].as_u64().ok_or("no time")?;
    assert!(due > 1_000_000);
    Ok(())
}

#[test]
fn a_worktree_in_use_or_with_containers_or_a_needed_branch_stays() -> Tested {
    let (world, trees) = world("merged-used", &[], &["session", "stack", "stacked"])?;
    let [session, stack, stacked] = &trees[..] else {
        return Err("not three".into());
    };
    for tree in &trees {
        set_age(&world, tree, 1)?;
    }
    note(&world, &["session", "stack"], None)?;
    let owner = hard_eng::tools::sha256_hex(session.as_os_str().as_encoded_bytes());
    let slot = world.data()?.join("turn-at-work").join(owner);
    fs::create_dir_all(slot.parent().ok_or("no folder")?)?;
    fs::write(&slot, format!("one {}", std::process::id()))?;
    world.containers(&[("c1", "image", "wt-stack", stack, &[])])?;
    run(&world)?;
    why(&world, "session", "a session is open in it")?;
    why(&world, "stack", "containers")?;
    assert!(session.exists() && stack.exists());
    let calls = world.calls();
    assert!(
        !calls
            .iter()
            .any(|call| call.starts_with("rm") || call.starts_with("stop")),
        "{calls:?}"
    );
    note(
        &world,
        &["stacked"],
        Some("the open request 9 is built on it"),
    )?;
    run(&world)?;
    assert!(stacked.exists() && world.has_branch("stacked")?);
    // The branch that the main checkout stands on stays too.
    world.git(&world.main, &["checkout", "-q", "-b", "here"])?;
    note(&world, &["here"], None)?;
    run(&world)?;
    why(&world, "here", "main checkout")?;
    // The client is gone.
    fs::write(&slot, "one 0")?;
    note(&world, &["session"], None)?;
    run(&world)?;
    assert!(!session.exists());
    Ok(())
}

#[test]
fn tidy_by_hand_takes_the_word_of_a_merge_with_no_fetch() -> Tested {
    let (world, trees) = world("merged-by-hand", &[], &["done", "needed"])?;
    world.git(
        &world.main,
        &[
            "update-ref",
            "refs/remotes/origin/main",
            "refs/remotes/origin/main~2",
        ],
    )?;
    note(&world, &["needed"], Some("a request"))?;
    world
        .tidy_from(&world.main, &[])?
        .kept(&trees[1], "its work is not in")?;
    note(&world, &["done"], None)?;
    world.tidy_from(&world.main, &[])?.gone(&trees[0])?;
    assert!(!Path::new(&trees[0]).exists());
    Ok(())
}

#[test]
fn a_session_start_begins_the_run_when_a_merge_left_something() -> Tested {
    let (world, trees) = world("merged-session", &[], &["done"])?;
    set_age(&world, &trees[0], 1)?;
    let block = format!("{}\n<!-- hard-eng:end -->\n", hard_eng::install::START);
    world.write(&world.main, "AGENTS.md", &block)?;
    let started = |source: &str| -> Tested {
        let event = json!({
            "session_id": source, "cwd": world.main, "hook_event_name": "SessionStart", "source": source,
        });
        world.hook(&event)
    };
    started("startup")?;
    std::thread::sleep(Duration::from_millis(500));
    assert!(trees[0].exists());
    note(&world, &["done"], None)?;
    started("resume")?;
    let until = Instant::now() + Duration::from_secs(20);
    while trees[0].exists() || !notes(&world)?.is_empty() {
        assert!(Instant::now() < until, "{:?}", notes(&world)?);
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!world.has_branch("done")?);
    Ok(())
}

#[test]
fn a_docker_with_no_server_keeps_nothing_and_one_that_has_a_fault_keeps_the_worktree() -> Tested {
    let (world, trees) = world("merged-docker", &[], &["off", "fault"])?;
    for tree in &trees {
        set_age(&world, tree, 1)?;
    }
    fs::write(world.docker.join("endpoint"), "tcp://elsewhere:2375")?;
    note(&world, &["fault"], None)?;
    run(&world)?;
    assert!(trees[1].exists());
    fs::remove_file(world.docker.join("endpoint"))?;
    // The words of Docker 29 for an account that may not ask a server that runs.
    fs::write(
        world.docker.join("fail"),
        "permission denied while trying to connect to the docker API at unix:///var/run/docker.sock\n",
    )?;
    run(&world)?;
    assert!(trees[1].exists());
    note(&world, &["fault"], None)?;
    run(&world)?;
    why(&world, "fault", "permission denied")?;
    fs::write(world.docker.join("fail"), "")?;
    note(&world, &["off"], None)?;
    run(&world)?;
    assert!(!trees[0].exists());
    Ok(())
}

#[test]
fn a_worktree_whose_folder_was_moved_keeps_its_index_until_git_prunes_it() -> Tested {
    let (world, trees) = world("merged-moved", &[], &["moved"])?;
    let away = world.path("away");
    world.write(&trees[0], "staged.txt", "only in the index\n")?;
    world.git(&trees[0], &["add", "staged.txt"])?;
    fs::rename(&trees[0], &away)?;
    note(&world, &["moved"], None)?;
    run(&world)?;
    why(&world, "moved", "not there")?;
    let staged = world.git(&away, &["show", ":staged.txt"])?;
    assert_eq!(staged, "only in the index");
    world.git(&world.main, &["worktree", "prune", "--expire", "now"])?;
    note(&world, &["moved"], None)?;
    run(&world)?;
    assert!(!world.has_branch("moved")?);
    Ok(())
}

/// The memory disk of Linux is another disk than that of the repository.
#[cfg(target_os = "linux")]
#[test]
fn a_worktree_on_another_disk_stays_and_leaves_no_names_behind() -> Tested {
    let (world, _) = world("merged-disk", &[], &[])?;
    let away = PathBuf::from(format!("/dev/shm/hard-eng-disk-{}", std::process::id()));
    let place = World::text(&away)?;
    world.git(
        &world.main,
        &["worktree", "add", "-q", "-b", "away", place, "origin/main"],
    )?;
    set_age(&world, &away, 1)?;
    note(&world, &["away"], None)?;
    let ran = run(&world);
    let is_there = away.exists();
    fs::remove_dir_all(&away)?;
    ran?;
    assert!(is_there);
    why(&world, "away", "another disk")?;
    let refs = world.git(&world.main, &["for-each-ref", "refs/hard-eng/removed/"])?;
    assert!(refs.is_empty() && aside(&world).is_empty(), "{refs}");
    Ok(())
}

#[test]
fn what_a_build_writes_under_the_name_of_an_export_keeps_no_worktree() -> Tested {
    let (world, trees) = world(
        "merged-built",
        &["package.json", "pyproject.toml"],
        &["built", "put"],
    )?;
    for tree in &trees {
        world.write(tree, ".next/export-marker.json", "{}\n")?;
        world.write(tree, ".next/export-detail.json", "{}\n")?;
        world.write(tree, "dist/app-0.1.tar.gz", "made\n")?;
        world.write(tree, "dist/app-0.1-py3-none-any.whl", "made\n")?;
    }
    world.write(&trees[1], "dist/old.tar.gz", "only here\n")?;
    for tree in &trees {
        set_age(&world, tree, 1)?;
    }
    note(&world, &["built", "put"], None)?;
    run(&world)?;
    assert!(!trees[0].exists());
    why(&world, "put", "dist/old.tar.gz")?;
    Ok(())
}

#[test]
fn an_edit_while_the_run_looks_or_moves_keeps_the_worktree_in_its_place() -> Tested {
    let (world, trees) = world("merged-late", &[], &["asked", "moved"])?;
    for tree in &trees {
        set_age(&world, tree, 1)?;
    }
    let late = trees[0].join("late.txt");
    let edit = format!("echo late > {}", World::shown(&late));
    let on_ask = world.docker.join("on-ask");
    fs::write(&on_ask, edit)?;
    note(&world, &["asked"], None)?;
    run(&world)?;
    why(&world, "asked", "late.txt")?;
    assert_eq!(fs::read_to_string(&late)?, "late\n");
    fs::remove_file(on_ask)?;
    // A program that stands in the folder writes on after the move.
    world.before_git("*/.hard-eng-wt-moved*", "echo late > \"$PWD/late.txt\"")?;
    note(&world, &["moved"], None)?;
    run(&world)?;
    why(&world, "moved", "late.txt")?;
    assert_eq!(fs::read_to_string(trees[1].join("late.txt"))?, "late\n");
    world.git(&trees[1], &["status"])?;
    assert_eq!(aside(&world).len(), 0);
    Ok(())
}

#[test]
fn a_moved_worktree_whose_place_is_taken_stays_beside_it_and_comes_back() -> Tested {
    let (world, trees) = world("merged-taken", &[], &["taken"])?;
    let tree = &trees[0];
    set_age(&world, tree, 1)?;
    let new = World::shown(&tree.join("new.txt"));
    let script = format!(
        "echo late > \"$PWD/late.txt\"; /bin/mkdir -p {}; echo new > {new}",
        World::shown(tree)
    );
    world.before_git("*/.hard-eng-wt-taken*", &script)?;
    note(&world, &["taken"], None)?;
    run(&world)?;
    let beside = tree.with_file_name(".hard-eng-wt-taken");
    why(&world, "taken", ".hard-eng-wt-taken")?;
    assert_eq!(fs::read_to_string(beside.join("late.txt"))?, "late\n");
    assert_eq!(fs::read_to_string(tree.join("new.txt"))?, "new\n");
    note(&world, &["taken"], None)?;
    run(&world)?;
    why(&world, "taken", ".hard-eng-wt-taken")?;
    // With its place free again it goes back.
    fs::remove_dir_all(tree)?;
    note(&world, &["taken"], None)?;
    run(&world)?;
    why(&world, "taken", "late.txt")?;
    assert_eq!(fs::read_to_string(tree.join("late.txt"))?, "late\n");
    Ok(())
}

#[test]
fn commits_that_only_the_log_of_the_branch_holds_get_names() -> Tested {
    let (world, trees) = world("merged-branch-log", &[], &["done"])?;
    let tree = &trees[0];
    world.git(tree, &["commit", "-q", "--allow-empty", "-m", "try"])?;
    let lost = world.git(tree, &["rev-parse", "HEAD"])?;
    world.git(tree, &["reset", "-q", "--hard", "HEAD~1"])?;
    // With its worktree its log is gone, and only that of the branch is left.
    world.git(&world.main, &["worktree", "remove", World::text(tree)?])?;
    note(&world, &["done"], None)?;
    run(&world)?;
    assert!(!world.has_branch("done")?);
    let list = ["for-each-ref", "--format=%(objectname)", "refs/hard-eng"];
    let refs = world.git(&world.main, &list)?;
    assert!(refs.contains(&lost), "{refs}");
    Ok(())
}

#[test]
fn a_worktree_with_a_submodule_goes_and_a_late_edit_in_the_submodule_keeps_it() -> Tested {
    let world = World::new("merged-submodule")?;
    world.add_submodule()?;
    let trees = [world.merged("done")?, world.merged("late")?];
    for tree in &trees {
        world.git(tree, &["submodule", "update", "-q", "--init"])?;
        set_age(&world, tree, 1)?;
    }
    world.fetch()?;
    let links = world.git(&trees[1], &["ls-files", "--stage"])?;
    let link = links.lines().find(|line| line.starts_with("160000 "));
    let (_, name) = link
        .and_then(|line| line.split_once('\t'))
        .ok_or("no submodule")?;
    let late = trees[1]
        .with_file_name(".hard-eng-wt-late")
        .join(name)
        .join("late.txt");
    let script = format!("echo late > {}", World::shown(&late));
    world.before_git("*/.hard-eng-wt-late*", &script)?;
    note(&world, &["done", "late"], None)?;
    run(&world)?;
    assert!(
        trees[0].symlink_metadata().is_err() && !world.has_branch("done")?,
        "{:?}",
        notes(&world)?
    );
    why(&world, "late", "not committed: vendor/lib")?;
    assert!(trees[1].symlink_metadata()?.is_dir());
    assert_eq!(
        fs::read_to_string(trees[1].join(name).join("late.txt"))?,
        "late\n"
    );
    Ok(())
}

#[test]
fn a_branch_that_a_running_rebase_will_move_stays() -> Tested {
    let (world, trees) = world("merged-rebase", &[], &["base", "top"])?;
    world.git(&trees[1], &["reset", "-q", "--hard", "base"])?;
    world.commit(&trees[1], "top.txt", "top\n")?;
    note(&world, &["base"], None)?;
    world.git(
        &world.main,
        &["worktree", "remove", World::text(&trees[0])?],
    )?;
    // It stops after the branch was passed, and moves it only at its end.
    let stop = "test ! -f top.txt";
    let words = ["rebase", "--update-refs", "--exec", stop, "base~1"];
    assert!(world.git(&trees[1], &words).is_err());
    run(&world)?;
    why(&world, "base", "a rebase")?;
    Ok(())
}

#[test]
fn a_worktree_of_a_stopped_run_is_named_by_tidy_and_goes_back_with_its_new_commit() -> Tested {
    let (world, trees) = world("merged-stopped", &[], &["left"])?;
    let moved = trees[0].with_file_name(".hard-eng-wt-left");
    note(&world, &["left"], None)?;
    fs::rename(&trees[0], &moved)?;
    world.commit(&moved, "late.txt", "late\n")?;
    let told = world.tidy_from(&world.main, &["--dry-run"])?;
    assert!(
        told.all.contains(".hard-eng-wt-left") && !told.all.contains("prune"),
        "{}",
        told.all
    );
    run(&world)?;
    why(&world, "left", "not merged")?;
    assert!(trees[0].join("late.txt").exists() && !moved.exists());
    Ok(())
}

#[test]
fn a_repository_whose_log_is_not_read_here_keeps_the_worktree() -> Tested {
    let (world, trees) = world("merged-reftable", &[], &["done"])?;
    set_age(&world, &trees[0], 1)?;
    fs::create_dir(common(&world).join("reftable"))?;
    note(&world, &["done"], None)?;
    run(&world)?;
    why(&world, "done", "reftable")?;
    assert!(trees[0].exists());
    Ok(())
}

#[test]
fn a_repository_between_installed_packages_keeps_the_worktree() -> Tested {
    let (world, trees) = world(
        "merged-inner",
        &["package.json", "pyproject.toml"],
        &["package", "linked", "python", "cache"],
    )?;
    let places = [
        "node_modules/pkg",
        "node_modules/.pnpm/a@1/node_modules/@b/c",
        ".venv/src/lib",
        "node_modules/.cache/tool",
    ];
    for (tree, place) in trees.iter().zip(places) {
        world.write(tree, &format!("{place}/index.js"), "made\n")?;
        world.write(tree, ".venv/pyvenv.cfg", "home = /usr\n")?;
        world.git(&tree.join(place), &["init", "-q"])?;
        world.commit(&tree.join(place), "own.js", "only here\n")?;
        set_age(&world, tree, 1)?;
    }
    let branches = ["package", "linked", "python", "cache"];
    note(&world, &branches, None)?;
    run(&world)?;
    for (branch, place) in branches.iter().zip(places).take(3) {
        why(&world, branch, &format!("{place}/.git"))?;
    }
    // A tool keeps repositories of its own in its cache.
    assert!(!trees[3].exists());
    Ok(())
}

#[test]
fn a_stash_in_a_submodule_during_the_last_look_keeps_the_worktree() -> Tested {
    let world = World::new("merged-late-stash")?;
    world.add_submodule()?;
    let tree = world.merged("late")?;
    world.git(&tree, &["submodule", "update", "-q", "--init"])?;
    set_age(&world, &tree, 1)?;
    world.fetch()?;
    let git = World::shown(&fs::read_link(world.path("bin/git"))?);
    let flag = World::shown(&world.path("stashed"));
    let who = "-c user.name=a -c user.email=a@example.invalid";
    let script = format!(
        "[ -e {flag} ] || (cd \"$PWD/vendor/lib\" && echo more > more.txt && {git} {who} stash -q -u && echo > {flag})"
    );
    world.before_git("*/.hard-eng-wt-late*status*", &script)?;
    note(&world, &["late"], None)?;
    run(&world)?;
    assert!(world.path("stashed").exists());
    why(&world, "late", "stash")?;
    assert!(tree.join("vendor/lib/.git").exists());
    Ok(())
}

#[test]
fn a_set_aside_folder_that_somebody_uses_is_not_deleted() -> Tested {
    let (world, _) = world("merged-aside", &[], &[])?;
    let all = common(&world).join("hard-eng-removed");
    for name in ["5-written", "5-used", "5-old"] {
        fs::create_dir_all(all.join(name))?;
    }
    world.write(&all, "5-written/deep/late.txt", "late\n")?;
    let mut inside = std::process::Command::new("sleep")
        .arg("60")
        .current_dir(all.join("5-used"))
        .spawn()?;
    let ran = run(&world);
    inside.kill()?;
    inside.wait()?;
    ran?;
    let left = aside(&world);
    let names: Vec<_> = left.iter().filter_map(|one| one.file_name()).collect();
    assert_eq!(names, ["5-used", "kept-5-written"]);
    assert!(all.join("kept-5-written/deep/late.txt").exists());
    // One that waits starts no run at each session start.
    assert!(all.join("asked").exists());
    Ok(())
}

#[test]
fn each_set_aside_worktree_keeps_its_own_names_and_a_stopped_removal_is_finished() -> Tested {
    let (world, trees) = world("merged-names", &[], &["one", "two", "half"])?;
    let made = |tree: &Path, words: &str| -> Result<String, Box<dyn Error>> {
        let root = world.git(tree, &["rev-parse", "HEAD^{tree}"])?;
        world.git(tree, &["commit-tree", "-m", words, &root])
    };
    let shared = made(&trees[0], "shared")?;
    let own = made(&trees[1], "own")?;
    for tree in &trees[..2] {
        let head = world.git(tree, &["rev-parse", "HEAD"])?;
        world.git(tree, &["reset", "-q", "--hard", &shared])?;
        world.git(tree, &["reset", "-q", "--hard", &head])?;
    }
    world.git(&trees[1], &["update-ref", "refs/worktree/mine", &own])?;
    for tree in &trees {
        set_age(&world, tree, 1)?;
    }
    // The run was stopped before Git forgot this one.
    let all = common(&world).join("hard-eng-removed");
    fs::create_dir_all(all.join("markers"))?;
    let name = format!("{}-wt_half", u32::MAX);
    let half = all.join(&name);
    fs::rename(&trees[2], &half)?;
    fs::write(all.join("markers").join(&name), made_at(&world, "wt-half")?)?;
    note(&world, &["one", "two", "half"], None)?;
    run(&world)?;
    assert_eq!(notes(&world)?, Vec::<Value>::new());
    assert!(half.exists() && !world.has_branch("half")?);
    let listed = world.git(&world.main, &["worktree", "list"])?;
    assert_eq!(listed.lines().count(), 1, "{listed}");
    let list = ["for-each-ref", "refs/hard-eng/removed/"];
    let refs = world.git(&world.main, &list)?;
    let count = |id: &str| {
        refs.lines()
            .filter(|line| line.contains("-wt_") && line.contains(&format!("/{id}")))
            .count()
    };
    assert_eq!((count(&shared), count(&own)), (2, 1), "{refs}");
    Ok(())
}

#[test]
fn a_set_aside_rust_worktree_goes_after_its_days_and_what_was_moved_into_one_stays() -> Tested {
    let (world, trees) = world("merged-days", &["Cargo.toml"], &["rust", "moved"])?;
    let parts = ["target/debug", "target/x86_64-unknown-linux-gnu/debug"];
    for tree in &trees {
        world.write(tree, "target/CACHEDIR.TAG", "made\n")?;
        for part in parts {
            world.write(tree, &format!("{part}/.fingerprint/a/b"), "made\n")?;
            world.write(tree, &format!("{part}/deps/app-1"), "made\n")?;
            fs::hard_link(
                tree.join(part).join("deps/app-1"),
                tree.join(part).join("app"),
            )?;
        }
        set_age(&world, tree, 1)?;
    }
    note(&world, &["rust", "moved"], None)?;
    run(&world)?;
    let (rust, moved) = (set_aside(&world, "rust")?, set_aside(&world, "moved")?);
    for part in parts {
        for made in ["deps", ".fingerprint"] {
            assert!(!rust.join(part).join(made).exists(), "{part}/{made}");
        }
    }
    // A move keeps the times of what is in the folder.
    let notes = world.path("notes");
    world.write(&notes, "old.txt", "only here\n")?;
    fs::rename(&notes, moved.join("target/notes"))?;
    for folder in [&rust, &moved] {
        make_old(&world, folder)?;
    }
    run(&world)?;
    let all = common(&world).join("hard-eng-removed");
    assert!(!all.join("5-wt_rust").exists() && !all.join("kept-5-wt_rust").exists());
    let kept = fs::read_to_string(all.join("kept-5-wt_moved/target/notes/old.txt"))?;
    assert_eq!(kept, "only here\n");
    // A person took what they needed: the commits of the folder have no use now.
    let list = ["for-each-ref", "refs/hard-eng/removed/5-wt_moved/"];
    world.git(
        &world.main,
        &["update-ref", "refs/hard-eng/removed/5-wt_moved/a", "HEAD"],
    )?;
    run(&world)?;
    assert!(!world.git(&world.main, &list)?.is_empty());
    // Its marker is the reason of the next run.
    assert!(all.join("markers/5-wt_moved").exists());
    fs::remove_dir_all(all.join("kept-5-wt_moved"))?;
    run(&world)?;
    assert_eq!(world.git(&world.main, &list)?, "");
    Ok(())
}

#[test]
fn a_stopped_removal_is_finished_with_relative_places_too() -> Tested {
    let (world, trees) = world("merged-relative", &[], &["half"])?;
    let admin = common(&world).join("worktrees/wt-half");
    let all = common(&world).join("hard-eng-removed");
    fs::create_dir_all(all.join("markers"))?;
    let name = format!("{}-wt_half", u32::MAX);
    fs::write(
        trees[0].join(".git"),
        "gitdir: ../main/.git/worktrees/wt-half\n",
    )?;
    fs::write(admin.join("gitdir"), "../../../../wt-half/.git\n")?;
    world.git(&trees[0], &["status"])?;
    set_age(&world, &trees[0], 1)?;
    fs::write(all.join("markers").join(&name), made_at(&world, "wt-half")?)?;
    fs::rename(&trees[0], all.join(&name))?;
    note(&world, &["half"], None)?;
    run(&world)?;
    assert_eq!(notes(&world)?, Vec::<Value>::new());
    assert!(!world.has_branch("half")? && !admin.exists());
    Ok(())
}

#[test]
fn a_new_worktree_of_a_name_that_was_set_aside_before_is_not_taken_for_it() -> Tested {
    let (world, trees) = world("merged-again", &[], &["again"])?;
    set_age(&world, &trees[0], 1)?;
    note(&world, &["again"], None)?;
    run(&world)?;
    assert!(!world.has_branch("again")?);
    let tree = world.work("again", "new.txt")?;
    fs::rename(&tree, world.path("away"))?;
    note(&world, &["again"], None)?;
    run(&world)?;
    why(&world, "again", "its folder is not there")?;
    world.git(&world.path("away"), &["status"])?;
    Ok(())
}

#[test]
fn a_run_that_was_stopped_while_it_deleted_goes_on_and_a_locked_branch_leaves_no_folder() -> Tested
{
    let (world, trees) = world("merged-trash", &[], &["locked"])?;
    let all = common(&world).join("hard-eng-removed");
    world.write(&all, "trash/0/dist/part.js", "half deleted\n")?;
    world.git(
        &world.main,
        &["worktree", "remove", World::text(&trees[0])?],
    )?;
    fs::write(common(&world).join("refs/heads/locked.lock"), "")?;
    note(&world, &["locked"], None)?;
    run(&world)?;
    assert!(world.has_branch("locked")? && !all.join("trash").exists());
    assert_eq!(aside(&world).len(), 0);
    let refs = world.git(&world.main, &["for-each-ref", "refs/hard-eng/"])?;
    assert_eq!(refs, "");
    Ok(())
}

#[test]
fn a_write_at_any_moment_after_the_last_look_keeps_the_folder() -> Tested {
    let names = ["during", "back", "copy", "same"];
    let (world, trees) = world("merged-moments", &["package.json"], &names)?;
    for tree in &trees {
        world.write(tree, "node_modules/a/index.js", "made\n")?;
        set_age(&world, tree, 1)?;
    }
    // Git forgets the worktree when its folder is in the Git folder already.
    let all = common(&world).join("hard-eng-removed");
    let script = format!(
        "for one in {}/*-wt_during; do [ -e $one/.git ] && [ ! -e $one/late.txt ] && echo late > $one/late.txt; done",
        World::shown(&all)
    );
    world.before_git("*'worktree remove'*", &script)?;
    note(&world, &names, None)?;
    run(&world)?;
    let during = set_aside(&world, "during")?;
    assert!(during.join("late.txt").exists() && !during.join("node_modules").exists());
    make_old(&world, &during)?;
    // The time of an edit says nothing when the clock was set back, so the size and the number count too.
    let back = make_old(&world, &set_aside(&world, "back")?)?;
    fs::write(back.join("package.json"), "{\"own\": 1}\n")?;
    // A copy of the whole repository can have all times new.
    let copy = make_old(&world, &set_aside(&world, "copy")?)?;
    let other = world.path("other");
    let copied = std::process::Command::new("cp")
        .arg("-a")
        .arg(&copy)
        .arg(&other)
        .status()?;
    assert!(copied.success());
    fs::remove_dir_all(&copy)?;
    fs::rename(&other, &copy)?;
    make_old(&world, &set_aside(&world, "same")?)?;
    run(&world)?;
    let left = aside(&world);
    let left: Vec<&str> = left
        .iter()
        .filter_map(|one| one.file_name()?.to_str())
        .collect();
    let left: Vec<&&str> = left.iter().filter(|name| name.contains("-wt_")).collect();
    let kept = ["kept-5-wt_back", "kept-5-wt_copy", "kept-5-wt_during"];
    assert_eq!(left, kept.iter().collect::<Vec<_>>());
    Ok(())
}

#[test]
fn a_refused_worktree_gets_its_installed_packages_back() -> Tested {
    let (world, trees) = world("merged-packages", &["package.json"], &["late", "link"])?;
    for tree in &trees {
        world.write(tree, "node_modules/a/index.js", "made\n")?;
        set_age(&world, tree, 1)?;
    }
    let script = "[ -e \"$PWD/edit.txt\" ] || echo late > \"$PWD/edit.txt\"";
    world.before_git("*/.hard-eng-wt-late*", script)?;
    // A worktree that was moved, with a link to it at its old place.
    fs::rename(&trees[1], world.path("elsewhere"))?;
    std::os::unix::fs::symlink(world.path("elsewhere"), &trees[1])?;
    note(&world, &["late", "link"], None)?;
    run(&world)?;
    why(&world, "late", "edit.txt")?;
    assert!(trees[0].join("node_modules/a/index.js").exists());
    why(&world, "link", "link")?;
    assert!(trees[1].join("node_modules/a/index.js").exists());
    Ok(())
}

#[test]
fn a_session_start_goes_on_with_a_deletion_that_was_stopped() -> Tested {
    let (world, _) = world("merged-goes-on", &[], &[])?;
    let all = common(&world).join("hard-eng-removed");
    let block = format!("{}\n<!-- hard-eng:end -->\n", hard_eng::install::START);
    world.write(&world.main, "AGENTS.md", &block)?;
    for left in ["trash/0/part.js", "markers/5-wt_gone"] {
        world.write(&all, left, "left\n")?;
        let event = json!({
            "session_id": "one", "cwd": world.main, "hook_event_name": "SessionStart", "source": "startup",
        });
        world.hook(&event)?;
        let until = Instant::now() + Duration::from_secs(20);
        while all.join(left).exists() {
            assert!(Instant::now() < until, "{left} is still there");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    Ok(())
}

#[test]
fn committed_packages_and_a_second_name_of_a_made_file_keep_no_worktree() -> Tested {
    let (world, trees) = world("merged-tracked", &["package.json"], &["pods", "names"])?;
    world.write(&trees[0], "Pods/a/own.js", "committed\n")?;
    world.git(&trees[0], &["add", "-f", "Pods"])?;
    world.git(&trees[0], &["commit", "-q", "-m", "packages"])?;
    world.write(&trees[1], "node_modules/a/x.css", "made\n")?;
    fs::create_dir_all(trees[1].join("dist"))?;
    fs::hard_link(
        trees[1].join("node_modules/a/x.css"),
        trees[1].join("dist/x.css"),
    )?;
    for tree in &trees {
        set_age(&world, tree, 1)?;
    }
    note(&world, &["pods", "names"], None)?;
    run(&world)?;
    assert_eq!(notes(&world)?, Vec::<Value>::new());
    let pods = set_aside(&world, "pods")?;
    assert!(pods.join("Pods/a/own.js").exists());
    make_old(&world, &pods)?;
    let names = set_aside(&world, "names")?;
    assert!(!names.join("node_modules").exists() && names.join("dist/x.css").exists());
    make_old(&world, &names)?;
    run(&world)?;
    let left = aside(&world);
    let left = left.iter().filter_map(|one| one.to_str());
    let left: Vec<&str> = left.filter(|one| one.contains("-wt_")).collect();
    assert_eq!(left, Vec::<&str>::new());
    Ok(())
}

#[test]
fn data_between_installed_packages_lies_the_days_of_its_worktree() -> Tested {
    let data = [
        "node_modules/p/.env",
        "node_modules/.prisma/dev.db",
        ".venv/var/app.sqlite3",
    ];
    let branches = ["env", "prisma", "flask", "none"];
    let (world, trees) = world(
        "merged-data",
        &["package.json", "pyproject.toml"],
        &branches,
    )?;
    for (at, tree) in trees.iter().enumerate() {
        // Packages bring keys and certificates.
        world.write(tree, "node_modules/p/test/cert.pem", "made\n")?;
        world.write(tree, ".venv/pyvenv.cfg", "home = /usr\n")?;
        if let Some(file) = data.get(at) {
            world.write(tree, file, "only here\n")?;
        }
        set_age(&world, tree, 1)?;
    }
    note(&world, &branches, None)?;
    run(&world)?;
    for (branch, file) in branches.iter().zip(data) {
        let folder = set_aside(&world, branch)?;
        assert_eq!(fs::read_to_string(folder.join(file))?, "only here\n");
    }
    assert!(!set_aside(&world, "none")?.join("node_modules").exists());
    Ok(())
}

#[test]
fn a_worktree_of_a_person_with_the_name_of_a_moved_one_stays_in_its_place() -> Tested {
    let (world, trees) = world("merged-own-name", &[], &["done"])?;
    let own = trees[0].with_file_name(".hard-eng-wt-done");
    let args = ["worktree", "add", "-q", "-b", "own", World::text(&own)?];
    world.git(&world.main, &args)?;
    fs::rename(&trees[0], world.path("away"))?;
    note(&world, &["done"], None)?;
    run(&world)?;
    assert!(own.join(".git").exists() && !trees[0].exists());
    Ok(())
}

#[test]
fn packages_that_cannot_go_back_stay_beside_what_took_their_place() -> Tested {
    let (world, trees) = world("merged-new-packages", &["package.json"], &["new"])?;
    world.write(&trees[0], "node_modules/a/index.js", "made\n")?;
    set_age(&world, &trees[0], 1)?;
    let script = "[ -e \"$PWD/node_modules\" ] || { mkdir -p \"$PWD/node_modules\"; echo new > \"$PWD/node_modules/new.js\"; echo late > \"$PWD/edit.txt\"; }";
    world.before_git(
        "*/.hard-eng-wt-new*",
        &script.replace("mkdir", "/bin/mkdir"),
    )?;
    note(&world, &["new"], None)?;
    run(&world)?;
    why(&world, "new", "edit.txt")?;
    assert!(trees[0].join("node_modules/new.js").exists());
    let left = aside(&world);
    assert!(
        left.iter().any(|one| one.join("a/index.js").exists()),
        "{left:?}"
    );
    Ok(())
}

#[test]
fn a_run_that_cannot_open_the_repository_says_so_and_waits() -> Tested {
    let (world, trees) = world("merged-separate", &[], &["done"])?;
    set_age(&world, &trees[0], 1)?;
    note(&world, &["done"], None)?;
    // Git does not tell where the checkout of such a Git folder is.
    let apart = world.path("apart");
    fs::rename(common(&world), &apart)?;
    fs::write(
        common(&world),
        format!("gitdir: {}\n", World::text(&apart)?),
    )?;
    world.program_in(&apart, &["hook", "tidy-merged"])?;
    let notes: Value = serde_json::from_slice(&fs::read(apart.join("hard-eng-merged.json"))?)?;
    assert!(
        notes[0]["due"].as_u64() > Some(1) && notes[0]["why"].is_string(),
        "{notes}"
    );
    Ok(())
}
