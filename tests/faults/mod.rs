use std::error::Error;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const NONE_KNOWN: &str = "a@1.0.0 X CWE-1\n";

/// Stores a fault list of that age in seconds, as `packages refresh` does, beside the pinned Bun.
pub fn store_list(xdg: &Path, faults: &str, age: u64) -> Result<(), Box<dyn Error>> {
    let bun = xdg.join("hard-eng/tools/bun");
    if !bun.exists() {
        super::ws::command::link_tree(&super::ws::command::bun_dir()?, &bun)?;
    }
    let list = xdg.join("hard-eng/advisories");
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let record = serde_json::json!({
        "sha256": hard_eng::tools::sha256_hex(faults.as_bytes()),
        "confirmed": now - age,
    });
    fs::create_dir_all(list.join("osv-scalibr/npm"))?;
    fs::write(list.join("osv-scalibr/npm/all.zip"), faults)?;
    Ok(fs::write(list.join("npm.json"), record.to_string())?)
}
