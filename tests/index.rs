mod scratch;

use hard_eng::git::{TreeHasher, temp_dir};
use std::error::Error;
use std::fs;
use std::path::Path;

fn copies() -> std::io::Result<Vec<String>> {
    let prefix = format!("hard-eng-index-{}-", std::process::id());
    let mut files = Vec::new();
    for entry in fs::read_dir(temp_dir())? {
        if let Ok(name) = entry?.file_name().into_string()
            && name.starts_with(&prefix)
        {
            files.push(name);
        }
    }
    Ok(files)
}

#[test]
fn each_hash_releases_its_index_before_the_next_job() -> Result<(), Box<dyn Error>> {
    let root = scratch::scratch("hash-lifetime")?;
    let git = |args: &[&str]| {
        hard_eng::work::tool_command(Path::new("git"), &root)
            .args(args)
            .status()
    };
    assert!(git(&["init", "-q"])?.success());
    fs::write(root.join("file"), "staged")?;
    assert!(git(&["add", "file"])?.success());
    let hasher = TreeHasher::new(&root);
    hasher.hash()?;
    let success = copies()?;
    assert!(git(&["init", "-q", "nested"])?.success());
    let error = hasher.hash().err().ok_or("accepted an unborn repository")?;
    assert!(error.to_string().contains("nested"), "{error}");
    let failure = copies()?;
    assert!(
        success.is_empty() && failure.is_empty(),
        "{success:?} {failure:?}"
    );
    Ok(())
}
