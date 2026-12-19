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

pub const TEST_KEY: &str = "preload";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestIssue {
    Key(String),
    IgnoredTimeout,
    PreloadValue(String),
}

fn preload_value_issue(value: &DeValue<'_>) -> Option<TestIssue> {
    match value {
        DeValue::String(_) => None,
        DeValue::Array(items) => items
            .iter()
            .find(|item| !matches!(item.get_ref(), DeValue::String(_)))
            .map(|item| {
                TestIssue::PreloadValue(format!(
                    "an array with {} entry",
                    item.get_ref().type_str()
                ))
            }),
        other => Some(TestIssue::PreloadValue(other.type_str().to_owned())),
    }
}

pub fn test_table_issue(text: &str) -> Result<Option<TestIssue>, String> {
    let table = DeTable::parse(text).map_err(|_| "the file does not parse as TOML".to_owned())?;
    let Some((_, value)) = table
        .get_ref()
        .iter()
        .find(|(key, _)| key.get_ref().as_ref() == "test")
    else {
        return Ok(None);
    };
    let DeValue::Table(inner) = value.get_ref() else {
        return Err("the test setting is not a table".to_owned());
    };
    for (key, entry) in inner {
        let issue = match key.get_ref().as_ref() {
            TEST_KEY => preload_value_issue(entry.get_ref()),
            "timeout" => Some(TestIssue::IgnoredTimeout),
            other => Some(TestIssue::Key(other.to_owned())),
        };
        if issue.is_some() {
            return Ok(issue);
        }
    }
    Ok(None)
}

pub fn define_names(text: &str) -> Result<Vec<String>, String> {
    let table = DeTable::parse(text).map_err(|_| "the file does not parse as TOML".to_owned())?;
    let mut names = Vec::new();
    if let Some((_, value)) = table
        .get_ref()
        .iter()
        .find(|(key, _)| key.get_ref().as_ref() == "define")
    {
        join_names(value.get_ref(), "", &mut names);
    }
    Ok(names)
}

fn join_names(value: &DeValue<'_>, prefix: &str, names: &mut Vec<String>) {
    if let DeValue::Table(inner) = value {
        for (key, entry) in inner {
            let name = if prefix.is_empty() {
                key.get_ref().to_string()
            } else {
                format!("{prefix}.{}", key.get_ref())
            };
            names.push(name.clone());
            join_names(entry.get_ref(), &name, names);
        }
    }
}

fn written(text: &str, value: &Spanned<DeValue<'_>>) -> String {
    let own = text.get(value.span());
    match value.get_ref() {
        DeValue::Table(entries) if own.is_none_or(|shown| !shown.starts_with('{')) => entries
            .iter()
            .map(|(key, entry)| {
                let name = text.get(key.span()).unwrap_or_else(|| key.get_ref());
                format!("{name} = {}", written(text, entry))
            })
            .collect::<Vec<_>>()
            .join("\n"),
        DeValue::Array(items)
            if own.is_some_and(|shown| shown.starts_with("[["))
                && items.iter().any(|item| item.get_ref().is_table()) =>
        {
            items
                .iter()
                .map(|item| written(text, item))
                .collect::<Vec<_>>()
                .join("\n")
        }
        other => own.unwrap_or_else(|| other.type_str()).to_owned(),
    }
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
