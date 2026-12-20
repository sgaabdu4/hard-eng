pub const START: &str = "<!-- hard-eng:start -->";
pub const END: &str = "<!-- hard-eng:end -->";
const BODY: &str = include_str!("../text/block.md");

pub fn marked_block() -> String {
    format!("{START}\n{BODY}{END}\n")
}
