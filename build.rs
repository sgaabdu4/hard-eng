use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=rules");
    let mut files = Vec::new();
    for entry in fs::read_dir("rules")? {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "invalid rule filename")?;
        if name == "README.md" {
            continue;
        }
        if !entry.file_type()?.is_file() || !name.ends_with(".yml") {
            return Err(format!("rules/{name}: expected a YAML rule file").into());
        }
        files.push(name);
    }
    files.sort();
    let mut source = String::from("&[\n");
    for name in files {
        source.push_str(&format!(
            "({name:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/rules/\", {name:?}))),\n"
        ));
    }
    source.push(']');
    fs::write(PathBuf::from(env::var("OUT_DIR")?).join("rules.rs"), source)?;
    Ok(())
}
