//! The browser file of the screen tests that give one.
use std::path::PathBuf;

/// A browser that a program beside other files can start.
pub fn browser_file() -> Result<PathBuf, String> {
    if let [_, file] = super::screen_app::browser()?.as_slice() {
        return Ok(file.into());
    }
    [
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    ]
    .into_iter()
    .map(PathBuf::from)
    .find(|file| file.is_file())
    .ok_or_else(|| "no browser is known; give one in HARD_ENG_TEST_BROWSER".into())
}
