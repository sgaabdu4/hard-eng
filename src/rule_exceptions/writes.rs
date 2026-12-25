use super::{WRAPPERS, call_of, each, holds, is_wrapper};
use crate::code::{
    Code, DECLARATORS, DEPTH, ancestors, arguments, below, children, field, is_function, taker,
};
use std::collections::BTreeSet;
use tree_sitter::Node;

const WRITES: [&str; 4] = ["post", "put", "patch", "delete"];
const BODY: [&str; 3] = ["json", "text", "body"];
/// What a test does with a page and that is no step on it.
const OPENS: [&str; 5] = ["goto", "request", "url", "waitForLoadState", "waitForURL"];

pub(super) fn are_no_step(code: Code<'_>, row: usize) -> bool {
    let writes: Vec<_> = code
        .on_row(row)
        .iter()
        .copied()
        .filter(|node| node.kind() == "call_expression" && is_write(code, *node))
        .collect();
    each(&writes, |write| {
        whole_test(code, write)
            .is_some_and(|test| prepares(code, write, test) || is_the_step(code, write, test))
    })
}

fn is_write(code: Code<'_>, call: Node<'_>) -> bool {
    let Some(member) = field(call, "function") else {
        return false;
    };
    let is_request = field(member, "object").is_some_and(|object| {
        code.property(object).unwrap_or_else(|| code.said(object)) == "request"
    });
    is_request
        && code
            .property(member)
            .is_some_and(|word| WRITES.contains(&word))
}

/// The outermost function that a test runner gets.
fn whole_test<'t>(code: Code<'t>, node: Node<'t>) -> Option<Node<'t>> {
    let is_group = |called: Node<'t>| {
        let mut words = code.said(called).split(['.', '(']);
        words.any(|word| matches!(word, "describe" | "suite" | "context"))
    };
    ancestors(node)
        .filter(|outer| is_function(*outer))
        .filter(|outer| {
            let called = taker(*outer).and_then(|call| field(call, "function"));
            called.is_some_and(|called| code.is_test(called) && !is_group(called))
        })
        .last()
}

/// The fixtures and options of Playwright, which open no page by themselves.
const NO_PAGE: [&str; 40] = [
    "page",
    "request",
    "context",
    "browser",
    "browserName",
    "baseURL",
    "playwright",
    "viewport",
    "isMobile",
    "hasTouch",
    "locale",
    "timezoneId",
    "colorScheme",
    "deviceScaleFactor",
    "userAgent",
    "geolocation",
    "permissions",
    "offline",
    "javaScriptEnabled",
    "acceptDownloads",
    "bypassCSP",
    "extraHTTPHeaders",
    "httpCredentials",
    "ignoreHTTPSErrors",
    "proxy",
    "storageState",
    "serviceWorkers",
    "clientCertificates",
    "headless",
    "channel",
    "launchOptions",
    "contextOptions",
    "connectOptions",
    "defaultBrowserType",
    "testIdAttribute",
    "actionTimeout",
    "navigationTimeout",
    "screenshot",
    "trace",
    "video",
];
const HOOKS: [&str; 2] = ["beforeEach", "beforeAll"];

/// Whether a hook of the file, a fixture of the test or a `test` that is not the one of Playwright can have used a page that the body does not show.
fn has_hidden_page<'t>(code: Code<'t>, test: Node<'t>) -> bool {
    let has_hook = HOOKS.iter().any(|hook| {
        code.named(hook, code.root).iter().any(|name| {
            let called = name
                .parent()
                .filter(|member| field(*member, "property") == Some(*name))
                .unwrap_or(*name);
            call_of(called).is_some()
        })
    });
    let list = field(test, "parameters").map(children).unwrap_or_default();
    has_hook
        || !is_plain_test(code, test)
        || list.into_iter().take(1).any(|part| {
            let pattern = field(part, "pattern").unwrap_or(part);
            pattern.kind() != "object_pattern"
                || children(pattern).into_iter().any(|one| {
                    let name = field(one, "key")
                        .or_else(|| field(one, "left"))
                        .unwrap_or(one);
                    !NO_PAGE.contains(&code.said(name))
                })
        })
}

/// Whether each declaration of `test` in the file takes it from Playwright and the file adds no fixture.
fn is_plain_test<'t>(code: Code<'t>, test: Node<'t>) -> bool {
    let called = taker(test).and_then(|call| field(call, "function"));
    let is_playwright = called
        .and_then(|called| code.chain(called))
        .is_some_and(|(head, _)| {
            let names = code.named(code.said(head), code.root);
            let bound: Vec<_> = names
                .iter()
                .filter_map(|name| Code::binder(*name))
                .collect();
            !bound.is_empty() && bound.into_iter().all(|by| is_from_playwright(code, by))
        });
    let adds_no_fixture = |name: &Node<'t>| {
        let object = name.parent().and_then(|member| field(member, "object"));
        object.is_some_and(|object| code.said(object) == "expect")
    };
    is_playwright && code.named("extend", code.root).iter().all(adds_no_fixture)
}

/// An import of `@playwright/test`, or a declaration with a `require` of it.
fn is_from_playwright<'t>(code: Code<'t>, by: Node<'t>) -> bool {
    let module = match by.kind() {
        "import_specifier" | "import_clause" | "namespace_import" => ancestors(by)
            .find(|node| node.kind() == "import_statement")
            .and_then(|from| field(from, "source")),
        "variable_declarator" => field(by, "value")
            .and_then(|value| match value.kind() {
                "member_expression" => field(value, "object"),
                _ => Some(value),
            })
            .filter(|call| {
                field(*call, "function").is_some_and(|called| code.said(called) == "require")
            })
            .and_then(|call| arguments(call).first().copied()),
        _ => None,
    };
    module.is_some_and(|module| code.said(module).trim_matches(['"', '\'']) == "@playwright/test")
}

/// Each use of a page in the test, except the one of the write itself.
fn pages<'t>(code: Code<'t>, write: Node<'t>, test: Node<'t>) -> Vec<Node<'t>> {
    let Some(body) = field(test, "body") else {
        return Vec::new();
    };
    let all = code.listed(body, || {
        below(body)
            .into_iter()
            .filter(|node| matches!(node.kind(), "identifier" | "property_identifier"))
            .filter(|node| code.said(*node).to_ascii_lowercase().ends_with("page"))
            .collect()
    });
    all.into_iter()
        .filter(|node| !holds(write, *node))
        .collect()
}

/// A write to a test route, or to this machine before the test opens a page.
fn prepares<'t>(code: Code<'t>, write: Node<'t>, test: Node<'t>) -> bool {
    let Some(address) = arguments(write)
        .first()
        .and_then(|first| address(code, *first, DEPTH))
    else {
        return false;
    };
    let is_first = !has_hidden_page(code, test)
        && pages(code, write, test)
            .iter()
            .all(|page| page.start_byte() > write.end_byte());
    has_test_part(&address) || is_first && is_this_machine(&address)
}

/// The text of an address, with a control character for each part that the file does not tell.
fn address<'t>(code: Code<'t>, node: Node<'t>, depth: usize) -> Option<String> {
    const UNKNOWN: &str = "\u{1}";
    if depth == 0 {
        return None;
    }
    match node.kind() {
        "string" => {
            let text = code.said(node);
            text.get(1..text.len().checked_sub(1)?).map(str::to_owned)
        }
        "template_string" => {
            let mut text = String::new();
            for part in node.named_children(&mut node.walk()) {
                if part.kind() == "string_fragment" {
                    text += code.said(part);
                } else {
                    let inner = part.named_child(0);
                    let known = inner.and_then(|inner| address(code, inner, depth - 1));
                    text += known.as_deref().unwrap_or(UNKNOWN);
                }
            }
            Some(text)
        }
        "binary_expression" if operator(code, node) == "+" => {
            let side = |name| {
                let known = field(node, name).and_then(|side| address(code, side, depth - 1));
                known.unwrap_or_else(|| UNKNOWN.to_owned())
            };
            Some(side("left") + &side("right"))
        }
        "identifier" => address(code, code.value(node)?, depth - 1),
        kind if WRAPPERS.contains(&kind) => address(code, node.named_child(0)?, depth - 1),
        _ => None,
    }
}

fn operator<'t>(code: Code<'t>, node: Node<'t>) -> &'t str {
    field(node, "operator").map_or("", |sign| code.said(sign))
}

/// A part `test` with a further part below it, as in `/v1/test/seed`. A last part `test` can be the product's own word.
fn has_test_part(address: &str) -> bool {
    let path = address.split(['?', '#']).next().unwrap_or_default();
    let path = path.split_once("://").map_or(path, |(_, rest)| rest);
    let parts: Vec<&str> = path.split('/').skip(1).collect();
    let is_dots = |part: &&str| {
        matches!(
            part.replace("%2e", ".").replace("%2E", ".").as_str(),
            "." | ".."
        )
    };
    if parts.iter().any(is_dots) {
        return false;
    }
    let at = parts
        .iter()
        .position(|part| part.trim_matches(['_', '-']) == "test");
    at.and_then(|at| parts.get(at + 1))
        .is_some_and(|next| !next.is_empty())
}

fn is_this_machine(address: &str) -> bool {
    match url::Url::parse(address).as_ref().map(url::Url::host) {
        Ok(Some(url::Host::Ipv4(ip))) => ip.is_loopback(),
        Ok(Some(url::Host::Ipv6(ip))) => ip.is_loopback(),
        Ok(Some(url::Host::Domain(name))) => name == "localhost",
        _ => false,
    }
}

/// The reply itself is what the test asserts, and no page is used after the write.
/// After a step on a page the reply's body must be asserted: its status alone also fits a write past the page.
fn is_the_step<'t>(code: Code<'t>, write: Node<'t>, test: Node<'t>) -> bool {
    let is_step = |page: &Node<'t>| {
        let whole = page
            .parent()
            .filter(|member| field(*member, "property") == Some(*page))
            .unwrap_or(*page);
        let word = whole.parent().and_then(|member| code.property(member));
        !word.is_some_and(|word| OPENS.contains(&word))
    };
    let (before, after): (Vec<_>, Vec<_>) = pages(code, write, test)
        .into_iter()
        .partition(|page| page.start_byte() < write.start_byte());
    if !after.is_empty() {
        return false;
    }
    if has_hidden_page(code, test) || before.iter().any(is_step) {
        is_asserted(code, body(code, write))
    } else {
        is_asserted(code, vec![write])
    }
}

/// Where the test reads the body of the reply.
fn body<'t>(code: Code<'t>, write: Node<'t>) -> Vec<Node<'t>> {
    let mut whole = write;
    while let Some(parent) = whole
        .parent()
        .filter(|parent| parent.kind() == "await_expression" || is_wrapper(*parent))
    {
        whole = parent;
    }
    let replies = match whole.parent() {
        Some(named) if named.kind() == "variable_declarator" => field(named, "name")
            .map(|name| code.uses(named, name))
            .unwrap_or_default(),
        _ => vec![whole],
    };
    replies
        .into_iter()
        .filter_map(|reply| reply.parent())
        .filter(|member| {
            let word = code.property(*member);
            word.is_some_and(|word| BODY.contains(&word)) && call_of(*member).is_some()
        })
        .collect()
}

/// Follows values through names and returned values to the argument of an `expect`.
fn is_asserted<'t>(code: Code<'t>, sources: Vec<Node<'t>>) -> bool {
    let mut seen = BTreeSet::new();
    let mut waiting = sources;
    while let Some(source) = waiting.pop() {
        if !seen.insert(source.id()) {
            continue;
        }
        let mut is_returned = false;
        for outer in ancestors(source) {
            match outer.kind() {
                "return_statement" => is_returned = true,
                "statement_block" if !is_returned => break,
                "call_expression" if is_expect(code, outer) && !is_retry(code, outer) => {
                    return true;
                }
                kind if DECLARATORS.contains(&kind) => {
                    let names = field(outer, "name")
                        .and_then(|name| part_of(name, source))
                        .map(|part| code.names_in(part));
                    for name in names.unwrap_or_default() {
                        waiting.extend(code.uses(outer, name));
                    }
                    break;
                }
                _ if is_function(outer) => is_returned = false,
                _ => {}
            }
        }
    }
    false
}

/// The part of an array pattern that gets `source`, when `source` is one item of an array on the right.
fn part_of<'t>(pattern: Node<'t>, source: Node<'t>) -> Option<Node<'t>> {
    let item = std::iter::successors(Some(source), Node::parent)
        .find(|node| node.parent().is_some_and(|list| list.kind() == "array"));
    let Some((item, list)) = item
        .and_then(|item| Some((item, item.parent()?)))
        .filter(|_| pattern.kind() == "array_pattern")
    else {
        return Some(pattern);
    };
    let at = children(list).into_iter().position(|one| one == item)?;
    let mut place = 0;
    for part in pattern.children(&mut pattern.walk()) {
        if part.kind() == "," {
            place += 1;
        } else if part.is_named() && place == at {
            return Some(part);
        }
    }
    None
}

/// `expect(work).toPass()` only asks that the work throws nothing.
fn is_retry(code: Code<'_>, expect: Node<'_>) -> bool {
    let member = expect.parent().and_then(|member| code.property(member));
    member == Some("toPass")
}

fn is_expect(code: Code<'_>, call: Node<'_>) -> bool {
    let called = field(call, "function").map_or("", |called| code.said(called));
    matches!(called, "expect" | "expect.soft" | "expect.poll")
}
