//! What stays and what goes in the folders of tools, case by case.
use super::safe::{keeps, made_at, world};
use super::tidy_world::{Tested, World};
use std::os::unix::fs::symlink;

#[test]
fn a_repository_in_a_tool_folder_keeps_the_worktree() -> Tested {
    let (world, trees) = world("tidy-rest-repository", &["package.json"], &["cloned"])?;
    let tree = trees.first().ok_or("no worktree")?;
    for folder in ["build/clone", "node_modules"] {
        keeps(
            &world,
            tree,
            &format!("{folder}/.git"),
            &format!("{folder}/.git"),
        )?;
    }
    world.write(tree, "node_modules/.git/HEAD", "ref: refs/heads/own\n")?;
    world
        .tidy_from(&world.main, &["--dry-run"])?
        .kept(tree, "node_modules/.git")?;
    std::fs::remove_dir_all(tree.join("node_modules/.git"))?;
    let clone = tree.join("build/deep/clone");
    world.write(&clone, "made.o", "made\n")?;
    world.git(&clone, &["init", "-q"])?;
    world.commit(&clone, "only-here.txt", "only here\n")?;
    let out = world.tidy()?;
    out.kept(tree, "build/deep/clone/.git")?;
    std::fs::remove_dir_all(clone.join(".git"))?;
    let mirror = "build/mirror";
    world.git(tree, &["init", "-q", "--bare", mirror])?;
    world.tidy()?.kept(tree, mirror)?;
    std::fs::remove_dir_all(tree.join(mirror))?;
    world.tidy()?.gone(tree)?;
    Ok(())
}

#[test]
fn a_private_key_with_no_ending_and_a_shell_environment_keep_the_worktree() -> Tested {
    let (world, trees) = world("tidy-rest-keys", &["package.json"], &["keys"])?;
    let tree = trees.first().ok_or("no worktree")?;
    for name in ["id_rsa", "id_ed25519", "id_ecdsa", "id_dsa", ".envrc"] {
        let file = format!("build/{name}");
        world.write(tree, "build/made.o", "made\n")?;
        keeps(&world, tree, &file, &file)?;
    }
    for name in ["build/id_rsa.pub", "build/identity", "build/envrc.js.map"] {
        world.write(tree, name, "made\n")?;
    }
    world.tidy()?.gone(tree)?;
    Ok(())
}

#[test]
fn a_route_of_a_next_app_with_the_name_uploads_is_output() -> Tested {
    let (world, trees) = world("tidy-rest-route", &["package.json"], &["route"])?;
    let tree = trees.first().ok_or("no worktree")?;
    for name in [
        ".next/uploads/u.png",
        ".next/standalone/public/uploads/u.png",
        ".next/standalone/public/static/uploads/u.png",
        ".next/server/app/api/uploads/uploads/u.png",
        ".next/static/uploads/u.pdf",
        ".next/standalone/.next/static/uploads/u.png",
    ] {
        keeps(&world, tree, name, name)?;
    }
    for name in [
        ".next/server/app/uploads/page.js",
        ".next/static/chunks/app/uploads/page.js",
        ".next/types/app/uploads/page.ts",
        ".next/server/app/uploads/page.js.nft.json",
        ".next/server/app/uploads/index.html",
        ".next/server/app/uploads/index.rsc",
        ".next/server/app/uploads/index.meta",
        ".next/dev/server/app/uploads/page.js",
        ".next/standalone/.next/server/app/uploads/page.js",
    ] {
        world.write(tree, name, "made\n")?;
    }
    world.tidy()?.gone(tree)?;
    Ok(())
}

#[test]
fn a_database_of_a_cache_goes_only_with_the_proof_of_its_tool() -> Tested {
    const TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n# This file is a cache directory tag automatically created by mypy.\n";
    let tracked = [
        "ng/angular.json",
        "pa/package.json",
        "ga/package.json",
        "ga/gatsby-config.ts",
        "bare/package.json",
    ];
    let (world, trees) = world("tidy-rest-cache", &tracked, &["cache"])?;
    let tree = trees.first().ok_or("no worktree")?;
    world.write(
        &world.main,
        ".git/info/exclude",
        ".angular/\n.parcel-cache/\n.mypy_cache/\n.cache/\n",
    )?;
    // Without the proof each one keeps the worktree.
    for name in [
        "bare/.angular/cache/20.1.0/app/angular-compiler.db",
        "bare/.parcel-cache/data.mdb",
        "bare/.cache/data/datastore/data.mdb",
        "bare/.mypy_cache/3.13/cache.db",
    ] {
        keeps(&world, tree, name, name)?;
    }
    // With the proof a database under another name or at another place still does.
    world.write(tree, "py/.mypy_cache/CACHEDIR.TAG", TAG)?;
    for name in [
        "ng/.angular/cache/20.1.0/app/own.db",
        "ng/.angular/angular-compiler.db",
        "ga/.cache/own.mdb",
        "ga/.cache/data/datastore/own.db",
        "py/.mypy_cache/3.13/own.db",
        "py/.mypy_cache/own/cache.db",
    ] {
        keeps(&world, tree, name, name)?;
    }
    world.write(
        tree,
        "pa/package.json",
        "{\"devDependencies\":{\"parcel\":\"2\"}}\n",
    )?;
    world.git(tree, &["commit", "-q", "-am", "parcel"])?;
    world.squash("cache")?;
    world.fetch()?;
    let own = "pa/.parcel-cache/own.mdb";
    keeps(&world, tree, own, own)?;
    for name in [
        "ng/.angular/cache/20.1.0/app/angular-i18n.db",
        "ng/.angular/cache/20.1.0/app/angular-i18n-sqlite.db",
        "ng/.angular/cache/20.1.0/app/angular-compiler.db",
        "ng/.angular/cache/20.1.0/app/angular-compiler-sqlite.db",
        "pa/.parcel-cache/data.mdb",
        "pa/.parcel-cache/lock.mdb",
        "ga/.cache/data/datastore/data.mdb",
        "ga/.cache/caches-lmdb/lock.mdb",
        "py/.mypy_cache/3.13/cache.db",
        "py/.mypy_cache/3.13/cache.2.db",
        "py/.mypy_cache/3.13/cache.db-wal",
        "ng/.angular/cache/20.1.0/app/angular-compiler.db-lock",
    ] {
        world.write(tree, name, "made\n")?;
    }
    world.tidy()?.gone(tree)?;
    Ok(())
}

#[test]
fn a_container_that_removes_itself_is_not_removed_a_second_time() -> Tested {
    let (world, trees) = world("tidy-rest-rm", &[], &["named"])?;
    let tree = trees.first().ok_or("no worktree")?;
    world.containers(&[
        ("c1", "sha256:one", "wt-named", tree, &["wt-named_data"]),
        ("c2", "sha256:one", "wt-named", tree, &[]),
    ])?;
    world.removes_itself("c1")?;
    world.project("wt-named", &["wt-named_data"], &["wt-named_default"])?;
    world.volumes(&[("wt-named_data", "2099-01-01T00:00:00Z")])?;
    let out = world.tidy()?;
    out.gone(tree)?;
    assert_eq!(out.code, Some(0), "{}", out.all);
    let calls = world.calls();
    for call in ["rm c2", "network rm wt-named_default"] {
        assert!(calls.iter().any(|one| one == call), "{call} {calls:?}");
    }
    Ok(())
}

/// #1921
#[test]
fn a_compose_project_whose_folder_is_gone_is_named_and_stays() -> Tested {
    let (world, trees) = world("tidy-rest-lost", &[], &["there"])?;
    let there = trees.first().ok_or("no worktree")?;
    let lost = world.top.join("deleted by hand");
    world.containers(&[
        ("c1", "sha256:one", "wt-lost", &lost, &["wt-lost_data"]),
        ("c2", "sha256:one", "wt-main", &world.main, &[]),
        ("c3", "sha256:one", "wt-half", &lost, &[]),
        ("c4", "sha256:one", "wt-half", &world.main, &[]),
    ])?;
    let out = world.tidy()?;
    out.gone(there)?;
    let told = "the containers of the compose project wt-lost stay";
    assert!(out.all.contains(told), "{}", out.all);
    let step = "`docker compose --project-name wt-lost down` removes them and keeps their volumes";
    assert!(out.all.contains(step), "{}", out.all);
    assert!(
        !out.all.contains("wt-main") && !out.all.contains("wt-half"),
        "{}",
        out.all
    );
    assert!(
        !world
            .calls()
            .iter()
            .any(|call| call.contains("c1") && !call.starts_with("inspect"))
    );
    Ok(())
}

#[test]
fn a_worktree_that_changes_while_its_containers_go_is_told_its_volumes() -> Tested {
    let (world, trees) = world("tidy-rest-late", &[], &["done"])?;
    let done = trees.first().ok_or("no worktree")?;
    world.containers(&[("c1", "sha256:one", "wt-done", done, &["wt-done_data"])])?;
    world.project("wt-done", &["wt-done_data"], &[])?;
    world.volumes(&[("wt-done_data", "2099-01-01T00:00:00Z")])?;
    let late = done.join("late.txt");
    std::fs::write(
        world.docker.join("on-stop"),
        format!("echo written > '{}'\n", World::text(&late)?),
    )?;
    let out = world.tidy()?;
    out.kept(done, "its containers are already removed")?;
    out.kept(done, "`docker volume rm wt-done_data`")?;
    Ok(())
}

#[test]
fn a_data_file_and_the_scripts_of_packages_say_nothing_of_the_age_of_a_build() -> Tested {
    let (world, trees) = world("tidy-rest-ages", &["package.json"], &["data", "packages"])?;
    let [data, packages] = &trees[..] else {
        return Err("not two worktrees".into());
    };
    made_at(data, "build/a.db", 10_800)?;
    made_at(data, "build/deploy.sh", 7_200)?;
    made_at(data, "build/out.o", 60)?;
    made_at(packages, "build/node_modules/pkg/index.js", 7_200)?;
    made_at(packages, "build/out.o", 60)?;
    let out = world.tidy()?;
    out.kept(data, "build/deploy.sh")?;
    out.gone(packages)?;
    Ok(())
}

#[test]
fn a_link_with_the_name_of_data_and_a_file_deep_in_a_package_say_nothing() -> Tested {
    let (world, trees) = world("tidy-rest-deep", &["package.json"], &["link", "deep"])?;
    let [link, deep] = &trees[..] else {
        return Err("not two worktrees".into());
    };
    world.write(&world.main, ".git/info/exclude", "build/\n")?;
    let outside = world.top.join("own.db");
    std::fs::write(&outside, "outside\n")?;
    std::fs::create_dir(link.join("build"))?;
    symlink(&outside, link.join("build/linked.db"))?;
    // Nothing ignores this folder itself, so Git names the one ignored file deep in it.
    world.write(deep, ".venv/pkg/deep/.env", "of a package\n")?;
    let out = world.tidy()?;
    out.gone(link)?;
    out.gone(deep)?;
    assert_eq!(std::fs::read_to_string(&outside)?, "outside\n");
    Ok(())
}
