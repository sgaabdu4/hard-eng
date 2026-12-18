use toml::{Table, Value};

pub fn preloads(text: &str) -> Option<Vec<String>> {
    let table: Table = text.parse().ok()?;
    let mut found = Vec::new();
    collect(&table, &mut found)?;
    Some(found)
}

fn collect(table: &Table, found: &mut Vec<String>) -> Option<()> {
    for (key, value) in table {
        if key == "preload" {
            match value {
                Value::String(one) => found.push(one.clone()),
                Value::Array(items) => {
                    for item in items {
                        found.push(item.as_str()?.to_owned());
                    }
                }
                _ => return None,
            }
        } else {
            descend(value, found)?;
        }
    }
    Some(())
}

fn descend(value: &Value, found: &mut Vec<String>) -> Option<()> {
    match value {
        Value::Table(inner) => collect(inner, found),
        Value::Array(items) => {
            for item in items {
                descend(item, found)?;
            }
            Some(())
        }
        _ => Some(()),
    }
}
