//! What becomes of the branch of a merged request, on the host and on this machine.
use super::*;

fn branch(commit: &str, is_protected: bool) -> Option<Value> {
    Some(json!({"name": "work", "protected": is_protected, "commit": {"sha": commit}}))
}

fn deletions(answer: &Answer) -> Vec<&Seen> {
    let is_one = |call: &&Seen| call.target == "/graphql";
    answer.calls.iter().filter(is_one).collect()
}

#[test]
fn the_branch_of_a_merged_request_goes_on_the_host_only_at_the_merged_commit() -> Tested {
    let case = case("merge-branch")?;
    let mut world = standard(&case)?;
    world.source = branch(&case.head, false);
    let answer = ask(&case, world)?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    let [call] = deletions(&answer)[..] else {
        return Err(format!("not one deletion: {:?}", answer.calls).into());
    };
    let (_, body) = call.request.split_once("\r\n\r\n").ok_or("no body")?;
    let body: Value = serde_json::from_str(body)?;
    assert_eq!(
        body["variables"],
        json!({"id": "R_1", "refs": [{
            "name": "refs/heads/work", "beforeOid": case.head, "afterOid": "0".repeat(40),
        }]})
    );
    let back = format!("git push origin '{}:refs/heads/work'", case.head);
    assert!(answer.out.contains(&back), "{}", answer.out);
    Ok(())
}

#[test]
fn a_branch_that_somebody_needs_or_that_is_not_known_stays_on_the_host_and_the_merge_is_done()
-> Tested {
    let case = case("merge-branch-stays")?;
    let own = branch(&case.head, false);
    let with = |change: &dyn Fn(&mut World)| -> Result<World, Box<dyn Error>> {
        let mut world = standard(&case)?;
        world.source = own.clone();
        change(&mut world);
        Ok(world)
    };
    let of =
        |name: &str| json!({"head": {"ref": name, "sha": case.head, "repo": {"full_name": REPO}}});
    let cases: Vec<(&str, World)> = vec![
        (
            "the open request 9 is built on it",
            with(&|world| {
                world.onto =
                    json!([{"number": 8, "state": "closed"}, {"number": 9, "state": "open"}]);
            })?,
        ),
        (
            "the request 8 was made for it",
            with(&|world| {
                world.onto = json!([{"number": 8, "state": "closed"}]);
            })?,
        ),
        (
            "the open request 6 comes from it too",
            with(&|world| {
                world.from = json!([{"number": 6, "state": "open"}]);
            })?,
        ),
        (
            "a rule of the host keeps it",
            with(&|world| world.kept_by = (200, json!([{"type": "deletion"}])))?,
        ),
        (
            "rules/branches/work",
            with(&|world| world.kept_by = (500, json!({})))?,
        ),
        (
            "it is protected",
            with(&|world| world.source = branch(&case.head, true))?,
        ),
        (
            "came after the merge",
            with(&|world| world.source = branch(&commit_id('c'), false))?,
        ),
        ("stays", with(&|world| world.onto = json!("no list"))?),
        (
            "a fork",
            with(&|world| {
                world.extra = json!({"base": {
                    "ref": BRANCH, "sha": case.base,
                    "repo": {"full_name": REPO, "node_id": "R_1", "default_branch": "main", "fork": true},
                }});
            })?,
        ),
        (
            "",
            with(&|world| {
                world.extra = json!({"base": {
                    "ref": BRANCH, "sha": case.base,
                    "repo": {"full_name": REPO, "node_id": "R_1", "default_branch": "work", "fork": false},
                }});
            })?,
        ),
        (
            "does not say that this head is merged",
            with(&|world| world.after.1 = json!({"merged": false}))?,
        ),
        (
            ".github/workflows/ci.yml names it",
            with(&|world| world.extra = of("ci"))?,
        ),
        ("", with(&|world| world.extra = of("main"))?),
        ("", with(&|world| world.extra = of("develop"))?),
        (
            "one of a release",
            with(&|world| world.extra = of("release/1.2"))?,
        ),
    ];
    for (words, world) in cases {
        let answer = ask(&case, world)?;
        assert_eq!(
            answer.code,
            Some(0),
            "{words}: {}{}",
            answer.out,
            answer.err
        );
        assert!(answer.out.contains("is merged as"), "{}", answer.out);
        assert!(
            answer.out.contains(words),
            "{words:?} not in {}",
            answer.out
        );
        assert_eq!(deletions(&answer).len(), 0, "{words}: {:?}", answer.calls);
        assert!(
            !answer.out.contains("deleted on the host"),
            "{}",
            answer.out
        );
        if words.is_empty() {
            assert_eq!(answer.out.lines().count(), 1, "{}", answer.out);
        }
    }
    let mut world = with(&|_| {})?;
    world.deleted = (
        200,
        json!({"data": {"updateRefs": null}, "errors": [{"message": "no right"}]}),
    );
    let answer = ask(&case, world)?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    assert!(answer.out.contains("no right"), "{}", answer.out);
    Ok(())
}

#[test]
fn a_needed_branch_is_asked_for_again_at_a_later_merge() -> Tested {
    let case = case("merge-branch-later")?;
    let root = &case.root;
    git(root, &["branch", "work", &case.head])?;
    let mut world = standard(&case)?;
    world.source = branch(&case.head, false);
    world.onto = json!([{"number": 9, "state": "open"}]);
    let answer = ask(&case, world)?;
    assert!(answer.out.contains("request 9"), "{}", answer.out);
    let notes = root.join(".git/hard-eng-merged.json");
    let mut kept: Value = serde_json::from_slice(&fs::read(&notes)?)?;
    assert_eq!(kept[0]["tip"], json!(case.head));
    assert!(kept[0]["needed"].is_string(), "{kept}");
    // Another merge comes, and nothing is built on the branch of request 5 now.
    kept[0]["pull"] = json!(5);
    fs::write(&notes, kept.to_string())?;
    let mut world = standard(&case)?;
    world.source = branch(&case.head, false);
    world.extra = json!({"head": {"ref": "other", "sha": case.head, "repo": {"full_name": REPO}}});
    let answer = ask(&case, world)?;
    let [call] = deletions(&answer)[..] else {
        return Err(format!("not one deletion: {:?}", answer.calls).into());
    };
    assert!(call.request.contains("refs/heads/work"), "{}", call.request);
    Ok(())
}

#[test]
fn a_merge_beside_its_worktree_keeps_a_note_and_says_that_the_worktree_goes_later() -> Tested {
    let case = case("merge-beside")?;
    let root = &case.root;
    let tree = root.with_file_name("merge-beside-linked");
    if tree.exists() {
        fs::remove_dir_all(&tree)?;
    }
    let path = tree.to_str().ok_or("no path")?;
    git(
        root,
        &["worktree", "add", "-q", "-b", "work", path, &case.head],
    )?;
    let answer = ask(&case, standard(&case)?)?;
    let [_, line] = answer.out.lines().collect::<Vec<_>>()[..] else {
        return Err(format!("not two lines: {}", answer.out).into());
    };
    assert!(
        line.contains(path) && line.contains("goes by itself"),
        "{line}"
    );
    let notes = fs::read_to_string(root.join(".git/hard-eng-merged.json"))?;
    assert!(notes.contains(&case.head), "{notes}");
    // Made a moment ago, so somebody can still work in it.
    assert!(tree.exists());
    Ok(())
}

#[test]
fn a_host_that_is_slow_or_wrong_leaves_a_note_and_true_words() -> Tested {
    let case = case("merge-slow")?;
    let notes = case.root.join(".git/hard-eng-merged.json");
    let mut world = standard(&case)?;
    world.source = branch(&case.head, false);
    world.onto = json!("no list");
    let answer = ask(&case, world)?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    let kept: Value = serde_json::from_slice(&fs::read(&notes)?)?;
    assert_eq!(kept[0]["branch"], json!("work"), "{kept}");
    fs::remove_file(&notes)?;
    let mut slow = standard(&case)?;
    slow.slow = Duration::from_secs(8);
    let mut lost = standard(&case)?;
    lost.deleted = (500, json!({}));
    lost.is_lost = true;
    for mut world in [slow, lost] {
        world.source = branch(&case.head, false);
        let answer = ask(&case, world)?;
        assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
        let words = "not known if the branch work is deleted";
        assert!(answer.out.contains(words), "{}", answer.out);
        assert!(answer.out.contains("refs/heads/work"), "{}", answer.out);
        fs::remove_file(&notes)?;
    }
    Ok(())
}

#[test]
fn a_reader_that_leaves_changes_no_exit_code_and_stops_no_clean_up() -> Tested {
    for (name, waits) in [("merge-reader", true), ("merge-reader-gone", false)] {
        let case = case(name)?;
        let mut world = standard(&case)?;
        world.source = branch(&case.head, false);
        world.slow = Duration::from_millis(500);
        let fake = start(world)?;
        let mut child = program()?
            .args(["merge", "--repo", REPO, "--pr", "7", "--method", "rebase"])
            .current_dir(&case.root)
            .env("GITHUB_ACTIONS", "true")
            .env("GITHUB_API_URL", fake.address())
            .env("GITHUB_TOKEN", "test-token")
            .stdout(std::process::Stdio::piped())
            .spawn()?;
        let out = child.stdout.take().ok_or("no output")?;
        if waits {
            let mut line = String::new();
            BufReader::new(out).read_line(&mut line)?;
            assert!(line.contains("is merged as"), "{line}");
        } else {
            drop(out);
        }
        assert_eq!(child.wait()?.code(), Some(0), "{name}");
        let calls = fake.targets();
        assert!(calls.iter().any(|call| call.target == "/graphql"), "{name}");
    }
    Ok(())
}

#[test]
fn a_merge_from_a_linked_worktree_says_that_it_is_done_and_what_keeps_it() -> Tested {
    let case = case("merge-worktree")?;
    let root = &case.root;
    fs::write(
        root.join(".git/info/exclude"),
        ".env.local\nnode_modules/\n",
    )?;
    let tree = root.with_file_name("merge-worktree-linked");
    if tree.exists() {
        fs::remove_dir_all(&tree)?;
    }
    let path = tree.to_str().ok_or("no path")?;
    git(
        root,
        &["worktree", "add", "-q", "--detach", path, &case.head],
    )?;
    fs::create_dir_all(tree.join("node_modules"))?;
    fs::write(tree.join("node_modules/made.js"), "")?;
    let linked = Case {
        root: tree.clone(),
        base: case.base.clone(),
        head: case.head.clone(),
        tree: case.tree.clone(),
        jobs: case.jobs.clone(),
    };
    let main = hard_eng::git::shell_word(&root.canonicalize()?);
    let answer = ask(&linked, standard(&linked)?)?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    let [merged, done] = answer.out.lines().collect::<Vec<_>>()[..] else {
        return Err(format!("not two lines: {}", answer.out).into());
    };
    assert!(merged.contains("is merged as"), "{merged}");
    for words in ["this worktree is done", &main, "hard-eng tidy"] {
        assert!(done.contains(words), "{words:?} not in {done}");
    }
    assert!(!done.contains("node_modules"), "{done}");
    fs::write(tree.join(".env.local"), "KEY=1\n")?;
    let answer = ask(&linked, standard(&linked)?)?;
    assert!(answer.out.contains(".env.local"), "{}", answer.out);
    git(&tree, &["checkout", "-q", "--detach", &case.base])?;
    let answer = ask(&linked, standard(&linked)?)?;
    assert_eq!(answer.out.lines().count(), 1, "{}", answer.out);
    git(&tree, &["checkout", "-q", "--detach", &case.head])?;
    git(&tree, &["commit", "-q", "--allow-empty", "-m", "more"])?;
    let answer = ask(&linked, standard(&linked)?)?;
    assert_eq!(answer.out.lines().count(), 1, "{}", answer.out);
    // A bare repository has no checkout to run `tidy` from.
    git(&tree, &["checkout", "-q", "--detach", &case.head])?;
    git(root, &["config", "core.bare", "true"])?;
    let answer = ask(&linked, standard(&linked)?)?;
    git(root, &["config", "core.bare", "false"])?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    assert!(!answer.out.contains("tidy"), "{}", answer.out);
    let answer = ask(&case, standard(&case)?)?;
    assert_eq!(answer.out.lines().count(), 1, "{}", answer.out);
    Ok(())
}
