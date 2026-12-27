//! Rule `test-uses-any-server`: browser tests that take whatever already answers on one fixed port, so they can test the code of another copy of the project.

use crate::code::{self, below, children, field};
use tree_sitter::Node;

const RULE: &str = "test-uses-any-server";
const HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

/// The line of each `reuseExistingServer` of Playwright settings whose server has a written port.
pub(super) fn found(path: &str, text: &str) -> Vec<(u32, &'static str, String)> {
    let name = crate::work::base_name(path);
    let is_settings = name.starts_with("playwright") && name.contains(".config.");
    if !is_settings || !text.contains("reuseExistingServer") {
        return Vec::new();
    }
    let Some(tree) = code::tree(path, text) else {
        return Vec::new();
    };
    let of = |node: Node<'_>| text.get(node.byte_range()).unwrap_or_default();
    let servers = below(tree.root_node()).into_iter();
    servers
        .filter(|node| node.kind() == "object")
        .filter_map(|server| {
            let value = |key: &str| {
                let pairs = children(server).into_iter();
                let named = pairs.filter(|one| one.kind() == "pair");
                let mut named = named
                    .filter(|pair| field(*pair, "key").is_some_and(|name| unquoted(of(name)) == key));
                named.next().and_then(|pair| field(pair, "value"))
            };
            let reuse = value("reuseExistingServer")?;
            // `!process.env.CI` is false on the host alone.
            let is_taken = of(reuse) == "true" || of(reuse).starts_with('!');
            let port = value("port").filter(|port| port.kind() == "number");
            let port = port.map(of).or_else(|| {
                let address = value("url").filter(|url| url.kind() == "string")?;
                port_of(unquoted(of(address)))
            })?;
            is_taken.then(|| (super::line(reuse), RULE, format!("the tests take any server that already answers on port {port}, also the one of another copy of the project, and then pass or fail for its code. Write `reuseExistingServer: false`, or work the port out from the folder of this copy")))
        })
        .collect()
}

fn unquoted(text: &str) -> &str {
    text.trim_matches(['"', '\''])
}

/// The port that an address of this machine names.
fn port_of(address: &str) -> Option<&str> {
    let rest = address.split_once("://")?.1;
    let place = rest.split('/').next()?;
    let (host, port) = place.rsplit_once(':')?;
    let is_port = !port.is_empty() && port.bytes().all(|sign| sign.is_ascii_digit());
    (HOSTS.contains(&host) && is_port).then_some(port)
}
