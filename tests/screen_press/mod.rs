//! The page with one button that the tests of a step share.
use super::screen_time::page;

/// A page whose button shows one more line. `click` runs on the press.
pub fn pressed(before: &str, click: &str) -> String {
    page(&format!(
        "<header><nav aria-label=top><a href=/ style='display:inline-block;padding:12px'>Home</a></nav></header><main>{before}<button id=go>Go</button><p id=out></p></main><script>go.onclick = () => {{ {click} }}</script>"
    ))
}

/// The press on that button.
pub const STEP: &[&str] = &["--click", "#go"];
