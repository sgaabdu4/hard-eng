use sha2::{Digest, Sha256};
use std::fs;
use std::io;
use std::path::Path;

fn hash(path: &Path, digest: &mut Sha256) -> io::Result<()> {
    if path.is_dir() {
        let mut files = fs::read_dir(path)?
            .map(|entry| entry.map(|file| file.path()))
            .collect::<io::Result<Vec<_>>>()?;
        files.sort();
        for file in files {
            hash(&file, digest)?;
        }
    } else {
        let name = path.as_os_str().as_encoded_bytes();
        let bytes = fs::read(path)?;
        digest.update(name.len().to_le_bytes());
        digest.update(name);
        digest.update(bytes.len().to_le_bytes());
        digest.update(bytes);
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let mut digest = Sha256::new();
    for input in [
        "build.rs",
        "Cargo.toml",
        "Cargo.lock",
        "tools.lock.json",
        "src",
    ] {
        println!("cargo::rerun-if-changed={input}");
        hash(Path::new(input), &mut digest)?;
    }
    println!(
        "cargo::rustc-env=PROGRAM_BUILD={:02x?}",
        digest.finalize().as_slice()
    );
    Ok(())
}
