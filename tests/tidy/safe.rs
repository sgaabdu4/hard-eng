//! What `tidy` must never delete.
use super::tidy_world::{Tested, World};
use std::error::Error;
use std::fs::{self, File};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const NEW: &str = "2099-01-01T00:00:00Z";
const MORE_IGNORED: &str = "dist/\n.cache/\nPods/\nDerivedData/\ntest-results/\nplaywright-report/\n.next/\n.venv/\n.gradle/\n";

/// A repository with these tracked files, and a merged worktree for each branch.
pub fn world(
    name: &str,
    tracked: &[&str],
    branches: &[&str],
) -> Result<(World, Vec<PathBuf>), Box<dyn Error>> {
    let world = World::new(name)?;
    for one in tracked {
        world.write(&world.host, one, "{}\n")?;
    }
    world.commit(&world.host, "tracked.txt", "tracked\n")?;
    world.push_host()?;
    world.fetch()?;
    world.write(&world.main, ".git/info/exclude", MORE_IGNORED)?;
    let mut trees = Vec::new();
    for branch in branches {
        trees.push(world.merged(branch)?);
    }
    world.fetch()?;
    Ok((world, trees))
}

pub fn made_at(tree: &Path, name: &str, seconds_ago: u64) -> Tested {
    let path = tree.join(name);
    fs::create_dir_all(path.parent().ok_or("no folder")?)?;
    fs::write(&path, "made\n")?;
    let then = SystemTime::now() - Duration::from_secs(seconds_ago);
    File::options().write(true).open(path)?.set_modified(then)?;
    Ok(())
}

/// The file alone keeps the worktree and is named. It is taken away again.
pub fn keeps(world: &World, tree: &Path, file: &str, named: &str) -> Tested {
    world.write(tree, file, "only here\n")?;
    let out = world.tidy_from(&world.main, &["--dry-run"])?;
    out.kept(tree, named)?;
    out.kept(tree, "copy what you need")?;
    out.kept(tree, "delete by hand what is not needed")?;
    Ok(fs::remove_file(tree.join(file))?)
}

#[test]
fn an_ordinary_folder_name_counts_only_beside_a_file_of_its_tool() -> Tested {
    let cases = [
        ("build", "build.gradle.kts"),
        ("dist", "pyproject.toml"),
        ("target", "Cargo.toml"),
        ("coverage", "pubspec.yaml"),
        (".cache", "package.json"),
        ("Pods", "Podfile"),
        ("DerivedData", "App.xcodeproj/project.pbxproj"),
        ("test-results", "settings.gradle"),
    ];
    let tracked: Vec<String> = cases
        .iter()
        .enumerate()
        .map(|(at, (_, tool))| format!("with{at}/{tool}"))
        .collect();
    let tracked: Vec<&str> = tracked.iter().map(String::as_str).collect();
    let (world, trees) = world("tidy-safe-tools", &tracked, &["bare", "tooled"])?;
    let [bare, tooled] = &trees[..] else {
        return Err("not two worktrees".into());
    };
    for (at, (word, _)) in cases.iter().enumerate() {
        keeps(
            &world,
            bare,
            &format!("{word}/own.txt"),
            &format!("{word}/own.txt"),
        )?;
        world.write(tooled, &format!("with{at}/{word}/made.o"), "made\n")?;
    }
    world.tidy()?.gone(tooled)?;
    Ok(())
}

#[test]
fn data_and_a_file_of_a_person_in_a_tool_folder_keep_the_worktree() -> Tested {
    let (world, trees) = world("tidy-safe-data", &["web/package.json"], &["data"])?;
    let tree = trees.first().ok_or("no worktree")?;
    for name in [
        "release.keystore",
        "a.jks",
        "a.p12",
        "a.pfx",
        "a.p8",
        "a.pem",
        "a.key",
        "a.mobileprovision",
        "local.db",
        "local.sqlite",
        "local.sqlite-wal",
        "local.sqlite3",
        "local.db-wal",
        "local.db-shm",
        "local.db-journal",
        "a.mdb",
        "a.realm",
        ".env",
        ".env.local",
        "prod.env",
        "notes.ipynb",
        "m.gguf",
        "m.safetensors",
        "m.onnx",
        "m.pt",
        "m.pth",
        "a.dump",
        "a.sql.gz",
        "a.bak",
        "app.symbols",
        "rec.mp4",
        "rec.MOV",
    ] {
        let file = format!("web/build/deep/{name}");
        world.write(tree, "web/build/deep/made.o", "made\n")?;
        keeps(&world, tree, &file, &file)?;
    }
    keeps(
        &world,
        tree,
        "web/build/App.dSYM/Contents/Info.plist",
        "web/build/App.dSYM",
    )?;
    fs::remove_dir_all(tree.join("web/build/App.dSYM"))?;
    keeps(
        &world,
        tree,
        "web/.next/uploads/u.png",
        "web/.next/uploads/u.png",
    )?;
    // The good twins.
    for name in [
        "web/build/.env.example",
        "web/build/deep/x.tar.gz",
        "web/build/uploads/u.png",
        "web/.next/server/page.html",
        "web/test-results/run/video.mp4",
        "web/playwright-report/data/video.mov",
    ] {
        world.write(tree, name, "made\n")?;
    }
    world.tidy()?.gone(tree)?;
    Ok(())
}

const TABLE: &str = "CREATE TABLE public.notes (id int, body text);\n";
const COPY: &str = "COPY public.notes (id, body) FROM stdin;\n1\tkept\n\\.\n";
/// Tables and rows, as a build copies them from the steps of a schema too.
const FILLED: &str = "CREATE TABLE kinds (id int);\nINSERT INTO kinds VALUES (1);\n";

#[test]
fn the_only_export_of_a_database_in_a_tool_folder_keeps_the_worktree() -> Tested {
    let (world, trees) = world("tidy-safe-export", &["web/package.json"], &["export"])?;
    let tree = trees.first().ok_or("no worktree")?;
    let file = "web/build/backup/notes.sql";
    let long = format!("-- {}\n", "x".repeat(1 << 20));
    let dump = "--\n-- PostgreSQL database dump\n--\n\n";
    for text in [
        format!("{TABLE}INSERT INTO public.notes VALUES (1, 'kept');\n"),
        format!("{TABLE}INSERT  IGNORE INTO `notes` VALUES (1, 'kept');\n"),
        format!("{TABLE}REPLACE INTO `notes` VALUES (1, 'kept');\n"),
        format!("{TABLE}INSERT [dbo].[notes] ([id]) VALUES (1)\n"),
        format!("{TABLE}{COPY}"),
        format!("{TABLE}{long}"),
        // Rows alone.
        COPY.to_owned(),
        format!("{dump}INSERT INTO public.notes VALUES (1, 'kept');\n"),
        "-- MySQL dump 10.13\nINSERT INTO `notes` VALUES (1,'kept');\n".to_owned(),
        // Two bytes a letter.
        "C\0R\0E\0A\0T\0E\0".to_owned(),
    ] {
        world.write(tree, "web/build/made.o", "made\n")?;
        world.write(tree, file, &text)?;
        let out = world.tidy_from(&world.main, &["--dry-run"])?;
        out.kept(tree, file)?;
    }
    fs::remove_file(tree.join(file))?;
    for name in ["a.sql.zst", "a.sql.bz2"] {
        let packed = format!("web/build/{name}");
        keeps(&world, tree, &packed, &packed)?;
    }
    for name in [
        "web/node_modules/.cache/backup/full.sql",
        "web/node_modules/.cache/full.sql.gz",
    ] {
        world.write(tree, name, FILLED)?;
        world
            .tidy_from(&world.main, &["--dry-run"])?
            .kept(tree, name)?;
        fs::remove_file(tree.join(name))?;
    }
    for (name, text) in [
        ("web/build/migrations/1.sql", TABLE),
        (
            "web/build/migrations/2.sql",
            "INSERT INTO kinds VALUES (1);\n",
        ),
        (
            "web/build/migrations/3.sql",
            "CREATE TABLE a (id int);\nCREATE POLICY own ON a FOR INSERT WITH CHECK (true);\nCREATE TRIGGER t AFTER INSERT ON a EXECUTE FUNCTION f();\n",
        ),
        ("web/node_modules/pkg/test/full.sql", FILLED),
        ("web/node_modules/.cache/tool/own.db", "of a tool\n"),
    ] {
        world.write(tree, name, text)?;
    }
    world.tidy()?.gone(tree)?;
    Ok(())
}

#[test]
fn a_copy_of_a_tracked_sql_file_in_a_tool_folder_keeps_nothing() -> Tested {
    let world = World::new("tidy-safe-steps")?;
    world.write(&world.host, "package.json", "{}\n")?;
    world.commit(&world.host, "db/1.sql", FILLED)?;
    world.push_host()?;
    world.fetch()?;
    world.write(&world.main, ".git/info/exclude", MORE_IGNORED)?;
    let tree = world.merged("steps")?;
    world.fetch()?;
    let copy = "build/db/1.sql";
    world.write(
        &tree,
        copy,
        &format!("{FILLED}INSERT INTO kinds VALUES (2);\n"),
    )?;
    world
        .tidy_from(&world.main, &["--dry-run"])?
        .kept(&tree, copy)?;
    world.write(&tree, copy, FILLED)?;
    world.tidy()?.gone(&tree)?;
    Ok(())
}

#[test]
fn installed_packages_are_asked_at_their_top_only() -> Tested {
    let (world, trees) = world("tidy-safe-packages", &["Podfile"], &["installed"])?;
    let tree = trees.first().ok_or("no worktree")?;
    for folder in ["node_modules", ".venv", "Pods", ".dart_tool", ".gradle"] {
        for name in [
            "pkg/cacert.pem",
            "pkg/test.key",
            "pkg/sample.db",
            "pkg/.env",
        ] {
            world.write(tree, &format!("{folder}/{name}"), "of a package\n")?;
        }
    }
    for file in [
        "node_modules/.env",
        ".venv/.env",
        ".venv/note.ipynb",
        "Pods/own.keystore",
        ".dart_tool/own.sqlite",
        ".gradle/own.jks",
    ] {
        keeps(&world, tree, file, file)?;
    }
    world.tidy()?.gone(tree)?;
    Ok(())
}

#[test]
fn a_folder_that_ignores_itself_is_asked_as_one_folder() -> Tested {
    let (world, trees) = world("tidy-safe-self", &[], &["venv"])?;
    let tree = trees.first().ok_or("no worktree")?;
    // `python -m venv` writes this, and then Git lists each name in the folder on its own.
    world.write(&world.main, ".git/info/exclude", "")?;
    world.write(tree, ".venv/.gitignore", "*\n")?;
    world.write(tree, ".venv/lib/certifi/cacert.pem", "of a package\n")?;
    keeps(&world, tree, ".venv/.env", ".venv/.env")?;
    world.tidy()?.gone(tree)?;
    Ok(())
}

#[test]
fn what_the_main_checkout_has_is_not_lost_and_what_is_not_read_is_kept() -> Tested {
    let (world, trees) = world(
        "tidy-safe-copy",
        &["package.json"],
        &["copy", "shut", "many"],
    )?;
    let [copy, shut, many] = &trees[..] else {
        return Err("not three worktrees".into());
    };
    world.write(&world.main, "build/debug.keystore", "same\n")?;
    world.write(copy, "build/debug.keystore", "same\n")?;
    let outside = world.top.join("outside");
    world.write(&outside, "own.db", "outside\n")?;
    symlink(&outside, copy.join("build/linked"))?;
    world.write(shut, "build/shut/own.txt", "only here\n")?;
    for name in ["a.db", "b.db", "c.db", "d.db"] {
        world.write(many, &format!("build/{name}"), "only here\n")?;
    }
    let mode =
        |mode| fs::set_permissions(shut.join("build/shut"), fs::Permissions::from_mode(mode));
    mode(0o000)?;
    let out = world.tidy();
    mode(0o755)?;
    let out = out?;
    out.gone(copy)?;
    out.kept(shut, "only it has: build/shut")?;
    out.kept(many, "build/a.db, build/b.db, build/c.db, and maybe more")?;
    assert!(!out.out.contains("d.db"), "{}", out.all);
    assert!(outside.join("own.db").exists());
    Ok(())
}

#[test]
fn a_script_that_is_older_than_the_build_or_stands_alone_keeps_the_worktree() -> Tested {
    let (world, trees) = world(
        "tidy-safe-scripts",
        &["package.json"],
        &["older", "alone", "made", "typed"],
    )?;
    let [older, alone, made, typed] = &trees[..] else {
        return Err("not four worktrees".into());
    };
    made_at(older, "build/deploy.sh", 7_200)?;
    made_at(older, "build/app/out.o", 60)?;
    made_at(alone, "dist/webpack.config.js", 0)?;
    made_at(alone, "dist/tools/run.py", 0)?;
    // A source map is a file of the build, so a script of the same age is not older than it.
    made_at(made, "dist/app.js", 7_200)?;
    made_at(made, "dist/app.js.map", 7_200)?;
    // Written by the same build.
    made_at(made, "build/first.sh", 62)?;
    made_at(made, "build/out.o", 60)?;
    made_at(made, "build/last.cjs", 0)?;
    made_at(alone, "dist/x.py", 0)?;
    made_at(alone, "dist/y.py", 0)?;
    // A type file, and the script beside it, are of the tool that wrote them.
    made_at(typed, "dist/lib.js", 0)?;
    made_at(typed, "dist/lib.d.ts", 0)?;
    made_at(typed, "dist/index.mjs", 20)?;
    made_at(typed, "dist/index.d.mts", 0)?;
    made_at(typed, "dist/index.cjs", 20)?;
    made_at(typed, "dist/index.d.cts", 0)?;
    let out = world.tidy()?;
    out.kept(older, "build/deploy.sh")?;
    out.kept(alone, "dist/tools/run.py")?;
    out.kept(alone, "dist/webpack.config.js")?;
    assert!(!out.out.contains("dist/y.py"), "{}", out.all);
    out.gone(made)?;
    out.gone(typed)?;
    Ok(())
}

#[test]
fn a_docker_server_of_another_machine_is_not_asked() -> Tested {
    let (world, trees) = world("tidy-safe-remote", &[], &["done"])?;
    let done = trees.first().ok_or("no worktree")?;
    world.containers(&[("c1", "sha256:one", "wt-done", done, &[])])?;
    world.project("wt-done", &[], &[])?;
    for endpoint in ["tcp://127.0.0.1:2375", "ssh://user@host.invalid", ""] {
        fs::write(world.docker.join("endpoint"), format!("{endpoint}\n"))?;
        let out = world.tidy()?;
        out.kept(done, "not on this machine")?;
        out.kept(done, "DOCKER_HOST")?;
    }
    assert!(
        world
            .calls()
            .iter()
            .all(|call| call.starts_with("context inspect ")),
        "{:?}",
        world.calls()
    );
    fs::write(
        world.docker.join("endpoint"),
        "unix:///run/user/1/docker.sock\n",
    )?;
    world.tidy()?.gone(done)?;
    assert!(world.calls().contains(&"rm c1".to_owned()));
    Ok(())
}

#[test]
fn a_container_that_takes_its_volume_with_it_keeps_the_worktree() -> Tested {
    let (world, trees) = world("tidy-safe-rm", &[], &["once", "named"])?;
    let [once, named] = &trees[..] else {
        return Err("not two worktrees".into());
    };
    let anonymous = "c".repeat(64);
    world.containers(&[
        ("c1", "sha256:one", "wt-once", once, &[&anonymous]),
        ("c2", "sha256:one", "wt-named", named, &["wt-named_data"]),
    ])?;
    world.removes_itself("c1")?;
    world.removes_itself("c2")?;
    world.project("wt-named", &["wt-named_data"], &[])?;
    world.volumes(&[(anonymous.as_str(), NEW), ("wt-named_data", NEW)])?;
    let out = world.tidy()?;
    out.kept(once, "removes itself")?;
    out.kept(once, "docker stop c1")?;
    out.gone(named)?;
    assert!(
        !world.calls().iter().any(|call| call.starts_with("stop c1")),
        "{:?}",
        world.calls()
    );
    Ok(())
}
