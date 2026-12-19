use toml::{Table, Value};

pub fn preloads(text: &str) -> Result<Vec<String>, String> {
    let table: Table = text
        .parse()
        .map_err(|_| "the file does not parse as TOML".to_owned())?;
    let mut found = Vec::new();
    collect(&table, &mut Vec::new(), &mut found)?;
    Ok(found)
}

fn collect(table: &Table, path: &mut Vec<String>, found: &mut Vec<String>) -> Result<(), String> {
    for (key, value) in table {
        if key == "preload" {
            let at = if path.is_empty() {
                "preload".to_owned()
            } else {
                format!("{}.preload", path.join("."))
            };
            if *path != ["test"] {
                return Err(format!(
                    "a preload setting at {at}, and the pinned Bun loads only [test] preload"
                ));
            }
            match value {
                Value::String(one) => found.push(one.clone()),
                Value::Array(items) => {
                    for item in items {
                        let text = item.as_str().ok_or_else(|| {
                            format!("a preload entry at {at} that is not a string")
                        })?;
                        found.push(text.to_owned());
                    }
                }
                _ => {
                    return Err(format!(
                        "a preload value at {at} that is not a string or a list of strings"
                    ));
                }
            }
        } else {
            path.push(key.clone());
            descend(value, path, found)?;
            path.pop();
        }
    }
    Ok(())
}

fn descend(value: &Value, path: &mut Vec<String>, found: &mut Vec<String>) -> Result<(), String> {
    match value {
        Value::Table(inner) => collect(inner, path, found),
        Value::Array(items) => {
            for item in items {
                descend(item, path, found)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
