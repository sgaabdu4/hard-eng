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
        .collect();
    all.sort();
    all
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
    let name = folder
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("no name")?;
    let (_, rest) = name.split_once('-').ok_or("no time")?;
    let old = folder.with_file_name(format!("5-{rest}"));
    fs::rename(folder, &old)?;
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
    fs::write(world.docker.join("fail"), "")?;
    note(&world, &["off"], None)?;
    run(&world)?;
    assert!(!trees[0].exists());
    Ok(())
}

#[test]
fn a_folder_that_somebody_deleted_frees_its_branch_only_when_its_disk_is_there() -> Tested {
    let (world, trees) = world("merged-by-rm", &[], &["here"])?;
    let away = world.path("disk/wt-away");
    fs::create_dir(world.path("disk"))?;
    let add = [
        "worktree",
        "add",
        "-q",
        "-b",
        "away",
        World::text(&away)?,
        "origin/main",
    ];
    world.git(&world.main, &add)?;
    fs::remove_dir_all(&trees[0])?;
    fs::rename(world.path("disk"), world.path("unplugged"))?;
    note(&world, &["here", "away"], None)?;
    run(&world)?;
    assert!(!world.has_branch("here")?);
    why(&world, "away", "not there")?;
    Ok(())
}
