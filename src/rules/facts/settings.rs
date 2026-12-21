use super::{Files, Record};
use serde_json::json;

pub(super) fn shell(files: &Files) -> Result<Vec<Record>, String> {
    let mut out = Vec::new();
    for (file, text) in files {
        if !matches!(
            file.rsplit('/').next(),
            Some("shellcheckrc" | ".shellcheckrc")
        ) {
            continue;
        }
        for (i, line) in super::super::tokens::normalize_lines(text)
            .lines()
            .enumerate()
        {
            let space = |c: char| c.is_whitespace() || c == '\x1f';
            if line.trim_start_matches(space).starts_with('#') {
                continue;
            }
            for word in line.split(space).filter(|w| !w.is_empty()) {
                let key = word.split('=').next().unwrap_or_default();
                out.push(Record::new(
                    file,
                    u32::try_from(i + 1).map_err(|_| format!("too many lines in {file}"))?,
                    json!({"option":key}),
                )?);
            }
        }
    }
    Ok(out)
}
