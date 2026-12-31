use std::error::Error;
use std::path::Path;

/// A line that the change `range` adds, as `<file>:<line>`, or else line 1 of its first changed file, for "checked".
/// None when the range changes no file.
pub fn line(root: &Path, range: &str) -> Result<Option<String>, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), root)
        .args(["diff", "-U0", "--no-renames", range])
        .output()?;
    let rows: Vec<String> = out
        .stdout
        .split(|byte| *byte == b'\n')
        .filter_map(|row| String::from_utf8(row.to_vec()).ok())
        .collect();
    let mut file = None;
    for row in &rows {
        if let Some(name) = row.strip_prefix("+++ b/") {
            file = Some(name);
        } else if row == "+++ /dev/null" {
            file = None;
        } else if let (Some(name), Some(hunk)) = (file, row.strip_prefix("@@ ")) {
            let new = hunk
                .split(' ')
                .nth(1)
                .and_then(|part| part.strip_prefix('+'));
            let (at, count) = new
                .map(|part| part.split_once(',').unwrap_or((part, "1")))
                .ok_or("no hunk")?;
            if count != "0" {
                return Ok(Some(format!("{name}:{at}")));
            }
        }
    }
    let first = rows.iter().find_map(|row| {
        let names = row.strip_prefix("diff --git a/")?;
        Some(names.split_once(" b/")?.0)
    });
    Ok(first.map(|name| format!("{name}:1")))
}
