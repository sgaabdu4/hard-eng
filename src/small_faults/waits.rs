//! Rule `hot-path-await-in-loop` for Dart, Python and Swift: a loop that only reads one thing after the other and keeps each answer.

use crate::code::{self, below, children};
use ast_grep_language::{LanguageExt as _, SupportLang};
use fancy_regex::Regex;
use std::sync::LazyLock;
use tree_sitter::Node;

const RULE: &str = "hot-path-await-in-loop";

static FORMS: LazyLock<Option<Forms>> = LazyLock::new(forms);

struct Forms {
    header: Regex,
    kept_now: Regex,
    kept_later: Regex,
    given: Regex,
    in_order: Regex,
    fixed: Regex,
}

/// The line with the read of each loop whose reads wait for each other.
pub(super) fn found(path: &str, text: &str) -> Vec<(u32, &'static str, String)> {
    let is_known = [".dart", ".py", ".swift"]
        .iter()
        .any(|end| path.ends_with(end));
    if !is_known || !text.contains("await ") || !text.contains("for ") {
        return Vec::new();
    }
    let tree = if path.ends_with(".swift") {
        code::whole(text, &SupportLang::Swift.get_ts_language())
    } else {
        code::tree(path, text)
    };
    let (Some(tree), Some(forms)) = (tree, &*FORMS) else {
        return Vec::new();
    };
    let nodes = below(tree.root_node()).into_iter();
    let loops = nodes.filter(|node| node.kind() == "for_statement");
    loops
        .filter_map(|node| forms.read(node, text))
        .map(|read| {
            let words = crate::rule_words::of(RULE).unwrap_or_default();
            (super::line(read), RULE, words.to_owned())
        })
        .collect()
}

fn forms() -> Option<Forms> {
    // A read of one thing by its name, such as `getUserById(id)` or `http.get(url)`.
    let read = r"\(?\s*(?:try\s+)?await\s+(?:(?:[\w!?]+\.)*(?:get|fetch|load|find|read)(?:[A-Z_]\w*)?(?:ById|ByID|_by_id|Unique|One|_one)|(?:api|client|dio|http|httpx)\.get|URLSession\.shared\.data)\((?<given>[^;]*)\)";
    let new = |form: &str| Regex::new(form).ok();
    Some(Forms {
        header: new(
            r"^for\s*\(?\s*(?:try\s+)?(?:(?:final|var|let)\s+)?(?:[A-Z][\w<>?, ]*\s)?\s*(?<one>\w+)\s+in\s+(?<list>[^{]+?)\s*[:)]?\s*$",
        )?,
        kept_now: new(&format!(
            r"^(?:(?<kept>\w+)\.(?:add|append|insert)\({read}\s*\)?|(?<kept2>\w+)\[[^\]]+\]\s*=\s*{}\s*);?$",
            read.replace("<given>", "<given2>")
        ))?,
        kept_later: new(&format!(
            r"^(?:(?:final|var|let|const)\s+)?(?:[A-Z][\w<>?, ]*\s+)?(?<name>\w+)\s*=\s*{read}\s*;?$"
        ))?,
        given: new(
            r"^(?<kept>\w+)(?:\.(?:add|addAll|append|extend|insert)\(|\[[^\]]+\]\s*=)[^;]*;?$",
        )?,
        // One session of a database takes one question at a time.
        in_order: new(
            r"(?i)(?:session|connection|transaction|cursor|limiter|queue|lock|stream|socket|page|batch|chunk)|\b(?:tx|trx|conn|em|uow)\b",
        )?,
        fixed: new(
            r"^(?:const\s*)?[\[({<]|\b[A-Z][A-Z0-9_]+\b|\.values$|(?i:split|group|part|slice|range|window|offset|enumerate)",
        )?,
    })
}

impl Forms {
    /// The statement that reads, when the loop does nothing but read and keep.
    fn read<'t>(&self, node: Node<'t>, text: &str) -> Option<Node<'t>> {
        let of = |node: Node<'_>| text.get(node.byte_range()).unwrap_or_default();
        // A comment in the loop or above it can give the reason for the order.
        let is_comment = |one: &Node<'_>| one.kind().contains("comment");
        if node.prev_sibling().is_some_and(|one| is_comment(&one))
            || below(node).iter().any(is_comment)
        {
            return None;
        }
        let bodies = children(node);
        let body = bodies
            .iter()
            .rfind(|one| ["block", "statements"].contains(&one.kind()))?;
        let header = text.get(node.start_byte()..body.start_byte())?;
        let header = self
            .header
            .captures(header.trim_end().trim_end_matches('{').trim_end())
            .ok()??;
        let (one, list) = (
            header.name("one")?.as_str(),
            header.name("list")?.as_str().trim_end_matches(')'),
        );
        let is = |form: &Regex, text: &str| form.is_match(text).unwrap_or(true);
        if is(&self.in_order, of(node)) || is(&self.fixed, list) || is_short_list(text, list) {
            return None;
        }
        let (kept, given) = match children(*body)[..] {
            [all] => {
                let found = self.kept_now.captures(of(all)).ok()??;
                let part = |a, b| found.name(a).or_else(|| found.name(b));
                (
                    part("kept", "kept2")?.as_str(),
                    part("given", "given2")?.as_str(),
                )
            }
            [first, then] => {
                let read = self.kept_later.captures(of(first)).ok()??;
                let keep = self.given.captures(of(then)).ok()??;
                let name = read.name("name")?.as_str();
                if of(then).contains("await ") || !has_word(of(then), name) {
                    return None;
                }
                (keep.name("kept")?.as_str(), read.name("given")?.as_str())
            }
            _ => return None,
        };
        let is_free = has_word(given, one) && !has_word(given, kept) && !has_word(list, kept);
        children(*body).first().copied().filter(|_| is_free)
    }
}

fn has_word(text: &str, word: &str) -> bool {
    text.split(|sign: char| !sign.is_alphanumeric() && sign != '_')
        .any(|part| part == word)
}

/// Whether the file writes the list out, so it is short and known.
fn is_short_list(text: &str, list: &str) -> bool {
    text.lines().any(|line| {
        let Some((name, value)) = line.split_once('=') else {
            return false;
        };
        let value = value.trim_start().trim_start_matches("const ");
        let is_written = value.starts_with(['[', '{', '('])
            && !["[]", "{}", "()"]
                .iter()
                .any(|empty| value.starts_with(empty));
        is_written && has_word(name, list)
    })
}

#[cfg(test)]
mod tests {
    use super::found;

    #[test]
    fn a_loop_that_reads_one_after_the_other_is_named() {
        let bad = [
            (
                "a.py",
                "async def a(ids):\n    out = []\n    for id in ids:\n        out.append(await get_user_by_id(id))\n    return out\n",
            ),
            (
                "a.py",
                "async def a(urls):\n    out = []\n    for url in urls:\n        answer = await client.get(url)\n        out.append(answer.json())\n    return out\n",
            ),
            (
                "a.py",
                "async def a(ids):\n    for id in ids:\n        users[id] = await db.fetch_user_by_id(id)\n",
            ),
            (
                "a.dart",
                "Future<void> a(List<String> ids) async {\n  final out = <User>[];\n  for (final id in ids) {\n    out.add(await repo.getUserById(id));\n  }\n}\n",
            ),
            (
                "a.dart",
                "Future<void> a(List<Uri> urls) async {\n  for (final url in urls) {\n    final answer = await http.get(url);\n    out.add(answer.body);\n  }\n}\n",
            ),
            (
                "a.swift",
                "func a(ids: [String]) async throws {\n  for id in ids {\n    out.append(try await repo.loadUserById(id))\n  }\n}\n",
            ),
            (
                "a.swift",
                "func a(urls: [URL]) async throws {\n  for url in urls {\n    let user = try await api.get(url)\n    out.append(user)\n  }\n}\n",
            ),
        ];
        for (path, text) in bad {
            assert_eq!(found(path, text).len(), 1, "{path}\n{text}");
        }
        let good = [
            (
                "a.py",
                "async def a(ids):\n    for id in ids:\n        user = await get_user_by_id(id)\n        if user:\n            return user\n",
            ),
            (
                "a.py",
                "async def a(ids):\n    for id in ids:\n        out.append(await session.get_user_by_id(id))\n",
            ),
            (
                "a.py",
                "async def a(ids):\n    for id in ids:\n        out.append(await create_user(id))\n",
            ),
            (
                "a.py",
                "async def a(todo):\n    for id in todo:\n        kids = await get_kids_by_id(id)\n        todo.extend(kids)\n",
            ),
            (
                "a.py",
                "async def a():\n    for kind in [\"a\", \"b\"]:\n        out.append(await get_kind_by_id(kind))\n",
            ),
            (
                "a.py",
                "async def a():\n    kinds = [\"a\", \"b\"]\n    for kind in kinds:\n        out.append(await get_kind_by_id(kind))\n",
            ),
            (
                "a.py",
                "async def a(ids):\n    async for id in ids:\n        out.append(await get_user_by_id(id))\n",
            ),
            (
                "a.py",
                "async def a(ids):\n    out = await gather(*(get_user_by_id(id) for id in ids))\n",
            ),
            (
                "a.dart",
                "Future<void> a(List<String> ids) async {\n  for (final id in ids) {\n    await repo.saveUserById(id);\n  }\n}\n",
            ),
            (
                "a.dart",
                "Future<void> a(List<String> ids) async {\n  for (final id in ids) {\n    out.add(await repo.getUserById(id, out));\n  }\n}\n",
            ),
            (
                "a.dart",
                "Future<void> a() async {\n  for (final role in Role.values) {\n    out.add(await repo.getUserById(role));\n  }\n}\n",
            ),
            (
                "a.swift",
                "func a(ids: [String]) async throws {\n  for try await id in ids {\n    out.append(try await repo.loadUserById(id))\n  }\n}\n",
            ),
        ];
        for (path, text) in good {
            assert!(found(path, text).is_empty(), "{path}\n{text}");
        }
    }
}
