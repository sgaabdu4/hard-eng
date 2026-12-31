use super::*;

#[test]
fn trees_join_with_a_merge_base_tree_and_only_a_real_conflict_is_one()
-> Result<(), Box<dyn std::error::Error>> {
    let (_folder, hasher) = guard_test_repo()?;
    let root = &hasher.root;
    let tree = |first: &str, last: &str| -> Result<String, Box<dyn std::error::Error>> {
        fs::write(root.join("file"), format!("{first}\n2\n3\n4\n5\n{last}\n"))?;
        git(root, &["add", "file"], None)?;
        Ok(utf8(&git(root, &["write-tree"], None)?)?.trim().to_owned())
    };
    let [from, onto, head, other] = [
        tree("1", "6")?,
        tree("one", "6")?,
        tree("1", "six")?,
        tree("uno", "6")?,
    ];
    let joined = tree("one", "six")?;
    let objects = ObjectGit::open(root)?;
    let join = |head| objects.join_read(EMPTY_TREE, [&from, &onto, head]);
    assert!(join(&head)? == TreeJoin::Tree(joined));
    assert!(join(&other)? == TreeJoin::Conflict);
    // A side that Git does not have is an error of Git, never a conflict.
    let missing = "0123456789abcdef0123456789abcdef01234567";
    assert!(
        objects
            .join_read(EMPTY_TREE, [missing, &onto, &head])
            .is_err()
    );
    Ok(())
}
