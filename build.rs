use serde_saphyr::from_str;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::{env, fs, io};

#[path = "src/rules/schema.rs"]
mod schema;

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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(env::var("OUT_DIR")?);
    let made = out.join("rules");
    if made.exists() {
        fs::remove_dir_all(&made)?;
    }
    fs::create_dir(&made)?;
    let mut files = Vec::new();
    for entry in fs::read_dir("rules")? {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "invalid rule filename")?;
        if !entry.file_type()?.is_file() || !name.ends_with(".yml") {
            return Err(format!("rules/{name}: expected a YAML rule file").into());
        }
        let text = fs::read_to_string(entry.path())?;
        let mut rules = vec![(name.clone(), text.clone())];
        if let Some(base) = name.strip_suffix(".typescript.yml") {
            let twin = format!("{base}.javascript.yml");
            if !Path::new("rules").join(&twin).exists() {
                let language = ["\nlanguage: TypeScript\n", "\nlanguage: JavaScript\n"];
                let text = text.replacen(language[0], language[1], 1);
                rules.push((twin, text.replace(".tsx", ".jsx")));
            }
        }
        for (name, text) in rules {
            schema::documents(&name, &text).map_err(|e| format!("rules/{name}: {e}"))?;
            fs::write(made.join(&name), text)?;
            files.push(name);
        }
    }
    files.sort();
    let mut source = String::from("&[\n");
    for name in files {
        source.push_str(&format!(
            "({name:?}, include_str!(concat!(env!(\"OUT_DIR\"), \"/rules/\", {name:?}))),\n"
        ));
    }
    source.push(']');
    fs::write(out.join("rules.rs"), source)?;
    let mut digest = Sha256::new();
    for input in [
        "build.rs",
        "Cargo.toml",
        "Cargo.lock",
        "tools.lock.json",
        "src",
        "rules",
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
