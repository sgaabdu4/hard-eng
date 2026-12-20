use super::{Language, Tree, View};
use ast_grep_core::{Doc, Node};
use std::ops::{Range, RangeInclusive};

#[derive(Debug, PartialEq, Eq)]
pub struct UnreadRange {
    /// Zero-based half-open byte offsets. A missing token can have zero width.
    pub bytes: Range<usize>,
    /// Inclusive one-based lines and byte columns of the first and last byte.
    pub lines: RangeInclusive<usize>,
    pub start_column: usize,
    pub end_column: usize,
}

pub(super) fn overlaps(unread: &[UnreadRange], span: Range<usize>) -> bool {
    unread
        .iter()
        .any(|r| r.bytes.start.max(span.start) < r.bytes.end.min(span.end))
}

#[derive(Debug)]
pub struct PartialFile {
    pub file: String,
    pub ranges: Vec<UnreadRange>,
}

impl std::fmt::Display for PartialFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} not fully read (", self.file)?;
        for (i, range) in self.ranges.iter().enumerate() {
            if i != 0 {
                write!(f, ", ")?;
            }
            let (first, last) = (range.lines.start(), range.lines.end());
            if first == last {
                write!(
                    f,
                    "line {first}, columns {} to {}",
                    range.start_column, range.end_column
                )?;
            } else {
                write!(
                    f,
                    "line {first}, column {} to line {last}, column {}",
                    range.start_column, range.end_column
                )?;
            }
        }
        write!(f, ")")
    }
}

// Recovery may split a font source across a declaration and an adjacent error.
// In that case the delimiters of the enclosing block bound the whole field.
fn css(node: &Node<'_, View>, source: &str) -> Range<usize> {
    for parent in node.ancestors() {
        match parent.kind().as_ref() {
            "media_statement" => {
                if let Some(block) = parent.children().find(|n| n.kind() == "block") {
                    return parent.range().start..block.range().start;
                }
            }
            "declaration" if !parent.text().starts_with("src:") => return parent.range(),
            "block" => {
                let range = node.range();
                let start = source
                    .get(..range.start)
                    .unwrap_or_default()
                    .rfind([';', '{', '}'])
                    .map_or(range.start, |i| i + 1);
                let end = source
                    .get(range.end..)
                    .unwrap_or_default()
                    .find([';', '{', '}'])
                    .map_or(range.end, |i| range.end + i);
                return start..end;
            }
            "rule_set" | "at_rule" => return parent.range(),
            _ => {}
        }
    }
    node.range()
}

fn construct(node: &Node<'_, View>) -> Range<usize> {
    for parent in node.ancestors() {
        match parent.kind().as_ref() {
            // A broken opening can turn a Dart body into a sequence of
            // apparent external declarations up to its unmatched closer.
            "external_function_declaration"
                if parent.lang() == &Language::Dart && parent.text().contains('{') =>
            {
                let mut next = parent.next();
                while let Some(part) = next {
                    if part.is_error() && part.text().starts_with('}') {
                        return parent.range().start..part.range().start + 1;
                    }
                    if part.kind() != "external_function_declaration" {
                        break;
                    }
                    next = part.next();
                }
                return parent.range();
            }
            // Recovery can attach a stray closer to a complete expression.
            "expression_statement"
                if node.prev().is_some_and(|sibling| {
                    sibling.is_named() && !sibling.get_inner_node().damaged()
                }) =>
            {
                return node.range();
            }
            "type_assertion" if node.text() == ";" => return node.range(),
            "arguments" | "argument_list" | "value_arguments" | "call_suffix" => continue,
            "block" | "statement_block" | "module" | "source_file" | "program" | "stream"
            | "document" | "class_body" | "declaration_list" | "function_body" | "switch_body" => {
                break;
            }
            "variable_declarator" if node.text() == ";" => {
                return parent.range().start..node.range().end;
            }
            "call"
            | "call_expression"
            | "new_expression"
            | "invocation_expression"
            | "method_invocation"
            | "subscript_expression"
            | "index_expression"
            | "macro_invocation"
            | "attribute_item"
            | "pair"
            | "type_arguments"
            | "parenthesized_expression"
            | "array"
            | "object"
            | "list"
            | "tuple"
            | "dictionary"
            | "block_mapping_pair"
            | "flow_pair"
            | "element"
            | "start_tag"
            | "end_tag"
            | "attribute"
            | "command"
            | "string"
            | "string_literal" => return parent.range(),
            k if k.ends_with("_statement")
                || k.ends_with("_declarator")
                || k.ends_with("_declaration")
                || k.ends_with("_expression") =>
            {
                return parent.range();
            }
            _ => (),
        }
    }
    node.range()
}

pub(super) fn unread(tree: &Tree, types: &[Range<usize>]) -> Vec<UnreadRange> {
    let root = tree.root();
    let source = root.get_doc().get_source();
    let mut ranges = types.to_vec();
    for node in root.dfs().filter(|n| n.is_error() || n.is_missing()) {
        if node.ancestors().any(|n| n.is_error()) {
            continue;
        }
        let range = if root.lang() == &Language::Css {
            css(&node, source)
        } else if root.lang() == &Language::Bash && node.parent().is_none() {
            // No program remains for the shell configuration reader.
            node.range()
        } else if node.is_missing()
            && let Some(group) = node
                .parent()
                .filter(|n| n.kind() == "parenthesized_expression")
        {
            group.range()
        } else if node.parent().is_some_and(|p| p.kind() == "export_clause")
            && let Some(spec) = node.prev().filter(|p| p.kind() == "export_specifier")
        {
            spec.range().start..node.range().end
        } else if let Some(spec) = node.ancestors().find(|n| n.kind() == "export_specifier") {
            spec.range()
        } else if node.is_error()
            && root.lang() != &Language::Yaml
            && node
                .children()
                .any(|c| c.is_named() && !c.is_extra() && c.children().count() > 0)
        {
            let initial = ranges.len();
            let mut start = node.range().start;
            for intact in node.dfs().filter(|c| {
                c.is_named()
                    && !c.is_extra()
                    && !c.get_inner_node().damaged()
                    && c.children().count() > 0
            }) {
                if intact.range().start < start {
                    continue;
                }
                if start < intact.range().start {
                    ranges.push(start..intact.range().start);
                }
                start = intact.range().end;
            }
            if start < node.range().end {
                ranges.push(start..node.range().end);
            }
            if ranges.len() == initial {
                ranges.push(node.range());
            }
            continue;
        } else {
            construct(&node)
        };
        ranges.push(range);
    }
    ranges.sort_by_key(|r| (r.start, std::cmp::Reverse(r.end)));
    if root.lang() == &Language::Yaml
        && let Some(last) = ranges.last_mut()
    {
        last.end = source.len();
    }
    let mut starts = vec![0];
    starts.extend(source.match_indices('\n').map(|(i, _)| i + 1));
    let locate = |byte| {
        let line = starts.partition_point(|&i| i <= byte);
        (line, byte - starts[line - 1] + 1)
    };
    let mut result = Vec::<UnreadRange>::new();
    for bytes in ranges {
        if result.last().is_some_and(|r| r.bytes.end >= bytes.end) {
            continue;
        }
        let (first, start_column) = locate(bytes.start);
        let (last, end_column) = locate(bytes.end.saturating_sub(1).max(bytes.start));
        result.push(UnreadRange {
            bytes,
            lines: first..=last,
            start_column,
            end_column,
        });
    }
    result
}

pub(super) fn damaged_types(tree: &Tree) -> Vec<Range<usize>> {
    let root = tree.root();
    if !matches!(root.lang(), Language::TypeScript | Language::Tsx)
        || !root.get_inner_node().damaged()
    {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    for node in root.dfs() {
        let damaged = node.get_inner_node().damaged();
        let attributes = match node.kind().as_ref() {
            "ambient_declaration" if !damaged => {
                node.next().filter(|n| n.is_error() && n.text() == "with")
            }
            _ => None,
        };
        let declaration = match node.kind().as_ref() {
            "interface_declaration" | "type_alias_declaration" | "ambient_declaration" => true,
            "class_declaration" | "class" if damaged => node.text().contains("import("),
            "export_statement" => node.text().starts_with("export type"),
            "expression_statement" => node.text().starts_with("export default function"),
            _ => false,
        };
        if !(damaged && declaration || attributes.is_some()) {
            continue;
        }
        let first = node.range().start;
        let mut last = node.range().end;
        if let Some(body) = attributes.and_then(|a| a.next()).and_then(|a| a.next())
            && body.kind() == "statement_block"
        {
            last = body.range().end;
        }
        if node.kind() == "type_alias_declaration"
            && node.text().contains("import(")
            && let Some(next) = node.next()
            && next.text().starts_with('<')
            && let Some(args) = next
                .dfs()
                .find(|n| matches!(n.kind().as_ref(), "type_arguments" | "type_parameters"))
        {
            last = args.range().end;
        }
        ranges.push(first..last);
    }
    ranges
}
