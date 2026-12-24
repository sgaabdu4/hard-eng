use crate::plain::Object;
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang;
use serde_json::Value;

/// The top table with the comments in their order. YAML of one document with names that are text.
pub(super) fn read(text: &str) -> Result<(Object, Vec<String>), String> {
    let unread = "cannot be read as YAML";
    let read: yaml_serde::Value = yaml_serde::from_str(text).map_err(|_| unread)?;
    let plain = plain(&read).ok_or("has a name or a tag that the program does not understand")?;
    let Value::Object(object) = plain else {
        return Err("holds no table".into());
    };
    Ok((object, comments(text).ok_or(unread)?))
}

fn plain(value: &yaml_serde::Value) -> Option<Value> {
    use yaml_serde::Value as Yaml;
    Some(match value {
        Yaml::Null => Value::Null,
        Yaml::Bool(value) => Value::Bool(*value),
        Yaml::String(text) => Value::String(text.clone()),
        Yaml::Number(_) => serde_json::to_value(value).ok().filter(Value::is_number)?,
        Yaml::Sequence(items) => Value::Array(items.iter().map(plain).collect::<Option<_>>()?),
        Yaml::Mapping(fields) => {
            let fields = fields
                .iter()
                .map(|(name, value)| Some((name.as_str()?.to_owned(), plain(value)?)));
            Value::Object(fields.collect::<Option<_>>()?)
        }
        Yaml::Tagged(_) => return None,
    })
}

/// The data has no comments, so the grammar names them.
fn comments(text: &str) -> Option<Vec<String>> {
    let doc = StrDoc::try_new(text, SupportLang::Yaml).ok()?;
    if doc.tree.root_node().has_error() {
        return None;
    }
    let mut found = Vec::new();
    let mut cursor = doc.tree.walk();
    loop {
        let node = cursor.node();
        if node.kind() == "comment" {
            found.push(text.get(node.byte_range())?.trim().to_owned());
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return Some(found);
            }
        }
    }
}
