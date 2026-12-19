use toml::Spanned;
use toml::de::{DeTable, DeValue};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub place: String,
    pub value: String,
    pub path: Option<String>,
}

pub fn preloads(text: &str) -> Result<Vec<Found>, String> {
    let table = DeTable::parse(text).map_err(|_| "the file does not parse as TOML".to_owned())?;
    let mut found = Vec::new();
    collect(text, table.get_ref(), &mut Vec::new(), &mut found);
    Ok(found)
}

fn written(text: &str, value: &Spanned<DeValue<'_>>) -> String {
    text.get(value.span())
        .unwrap_or_else(|| value.get_ref().type_str())
        .to_owned()
}

fn collect(text: &str, table: &DeTable<'_>, path: &mut Vec<String>, found: &mut Vec<Found>) {
    for (key, value) in table {
        let name = key.get_ref().to_string();
        if name != "preload" {
            path.push(name);
            descend(text, value.get_ref(), path, found);
            path.pop();
            continue;
        }
        let place = if path.is_empty() {
            name
        } else {
            format!("{}.{name}", path.join("."))
        };
        if *path != ["test"] {
            found.push(Found {
                place,
                value: written(text, value),
                path: None,
            });
            continue;
        }
        match value.get_ref() {
            DeValue::String(one) => found.push(Found {
                place,
                value: written(text, value),
                path: Some(one.to_string()),
            }),
            DeValue::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    found.push(Found {
                        place: format!("{place}[{index}]"),
                        value: written(text, item),
                        path: item.get_ref().as_str().map(str::to_owned),
                    });
                }
            }
            _ => found.push(Found {
                place,
                value: written(text, value),
                path: None,
            }),
        }
    }
}

fn descend(text: &str, value: &DeValue<'_>, path: &mut Vec<String>, found: &mut Vec<Found>) {
    match value {
        DeValue::Table(inner) => collect(text, inner, path, found),
        DeValue::Array(items) => {
            for item in items {
                descend(text, item.get_ref(), path, found);
            }
        }
        _ => {}
    }
}
