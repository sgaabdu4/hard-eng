//! A test function in Python. Its name is its title, and the classes around it are its groups.

use super::{Call, GROUP, NotParsed};
use crate::code;
use tree_sitter::Node;

const TURNED: [&str; 2] = ["xfail", "expectedFailure"];

pub(super) fn found<'a>(source: &'a str, name: &str) -> Result<Vec<Call<'a>>, NotParsed> {
    let tree = code::tree("test.py", source).ok_or(NotParsed)?;
    let mut waiting = vec![(tree.root_node(), String::new(), true)];
    let mut calls = Vec::new();
    while let Some((node, groups, is_plain)) = waiting.pop() {
        let own = node
            .child_by_field_name("name")
            .and_then(|own| Some((own, source.get(own.byte_range())?)));
        let (groups, is_plain) = match (node.kind(), own) {
            ("function_definition", Some((title, own))) => {
                let path = format!("{groups}{own}");
                if own.starts_with("test") && [own, &path].contains(&name) {
                    calls.extend(call(source, node, title, path, is_plain));
                }
                continue;
            }
            ("class_definition", Some((_, own))) => (format!("{groups}{own}{GROUP}"), is_plain),
            ("module" | "block" | "decorated_definition", _) => (groups, is_plain),
            _ => (groups, false),
        };
        let children = code::children(node).into_iter();
        waiting.extend(children.map(|child| (child, groups.clone(), is_plain)));
    }
    Ok(calls)
}

fn call<'a>(
    source: &'a str,
    function: Node<'_>,
    title: Node<'_>,
    path: String,
    is_plain: bool,
) -> Option<Call<'a>> {
    // A mark can hold the cases of the test.
    let marked = function.parent();
    let marked = marked.filter(|outer| outer.kind() == "decorated_definition");
    let whole = marked.unwrap_or(function);
    let start = whole.start_byte();
    let marks = source.get(start..function.start_byte())?;
    Some(Call {
        text: source.get(whole.byte_range())?,
        title: title.start_byte().checked_sub(start)?..title.end_byte().checked_sub(start)?,
        is_failing: TURNED.iter().any(|word| marks.contains(word)),
        start,
        path: Some(path),
        is_plain,
    })
}
