use crate::forms::is_digest;
use crate::screen_flow::HOLD_SCRIPT;
use crate::screen_flow::SWITCH_SCRIPT;
use crate::screen_layout::BOXES_SCRIPT;
use crate::screen_page::{
    AUDIT_TAGS, BLOCK_SCRIPT, Capture, PAGE_SCRIPT, SAVED_SCRIPT, SETTLE_SCRIPT, START_SCRIPT,
    is_way,
};
use crate::screen_state::{SignIn, Step};
use crate::store::{Lookup, Store};
use crate::tools::sha256_hex;
use crate::work::{KEPT_ENV, TOOL_ENV};

const FORMAT: &str = "hard-eng-screen 8";

/// Files of a screen check that only choose what is measured, judge what was, or take the pictures for a look.
#[cfg(test)]
const OTHERS: [&str; 8] = [
    "screen_apps.rs",
    "screen_job.rs",
    "screen_frame.rs",
    "screen_moved.rs",
    "screen_owed",
    "screen_owed.rs",
    "screen_run",
    "screen_views.js",
];

/// All that takes, reads or keeps a capture. A change of any other file of this program leaves the stored captures good.
const SOURCES: [(&str, &str); 23] = [
    ("screen.rs", include_str!("screen.rs")),
    ("screen_block.js", BLOCK_SCRIPT),
    ("screen_boxes.js", BOXES_SCRIPT),
    ("screen_browser.rs", include_str!("screen_browser.rs")),
    ("screen_fill.js", include_str!("screen_fill.js")),
    ("screen_drag.js", include_str!("screen_drag.js")),
    ("screen_drag.rs", include_str!("screen_drag.rs")),
    ("screen_flow.js", include_str!("screen_flow.js")),
    ("screen_flow.rs", include_str!("screen_flow.rs")),
    ("screen_hold.js", HOLD_SCRIPT),
    ("screen_layout.js", include_str!("screen_layout.js")),
    ("screen_layout.rs", include_str!("screen_layout.rs")),
    ("screen_page.js", PAGE_SCRIPT),
    ("screen_page.rs", include_str!("screen_page.rs")),
    ("screen_paint.rs", include_str!("screen_paint.rs")),
    ("screen_run.rs", include_str!("screen_run.rs")),
    ("screen_saved.js", SAVED_SCRIPT),
    ("screen_settle.js", SETTLE_SCRIPT),
    ("screen_start.js", START_SCRIPT),
    ("screen_state.rs", include_str!("screen_state.rs")),
    ("screen_switch.js", SWITCH_SCRIPT),
    ("screen_store.rs", include_str!("screen_store.rs")),
    ("forms.rs", include_str!("forms.rs")),
];

pub struct Sources {
    /// The digest of all that the app is built from and serves: files, settings and data. The same for `head`.
    pub base: String,
    pub head: String,
    pub tool: String,
    /// The digest of the folder of the browser, and of the name of the program in it.
    pub browser: String,
    pub program: String,
    /// The hosts that a page may call beside this machine.
    pub open: String,
}

/// The captures of earlier runs. The caller answers for each source: no part of this module can prove what an address serves.
pub struct Kept<'a> {
    store: &'a Store,
    sources: Sources,
}

impl<'a> Kept<'a> {
    pub fn new(store: &'a Store, sources: Sources) -> Option<Self> {
        let all = [
            &sources.base,
            &sources.head,
            &sources.tool,
            &sources.browser,
            &sources.program,
        ];
        all.iter()
            .all(|digest| is_digest(digest))
            .then_some(Self { store, sources })
    }

    /// The stored times to the first content of a page at the base and at the head, which were measured together.
    pub(crate) fn read_white(&self, route: &str) -> Option<(Option<u32>, u32)> {
        let Lookup::Report(bytes) = self.store.lookup(&self.white(route)) else {
            return None;
        };
        serde_json::from_slice(&bytes).ok()
    }

    pub(crate) fn save_white(&self, route: &str, times: (Option<u32>, u32)) {
        if let Ok(bytes) = serde_json::to_vec(&times) {
            let _ = self.store.save_report(&self.white(route), &bytes);
        }
    }

    fn white(&self, route: &str) -> String {
        let pair = format!("{route} {}", self.sources.base);
        self.of(crate::screen_run::App::Head).white(&pair)
    }

    pub(crate) fn of(&self, app: crate::screen_run::App) -> KeptApp<'_> {
        KeptApp {
            store: self.store,
            sources: &self.sources,
            app: match app {
                crate::screen_run::App::Base => &self.sources.base,
                crate::screen_run::App::Head => &self.sources.head,
            },
        }
    }
}

pub(crate) struct KeptApp<'a> {
    store: &'a Store,
    sources: &'a Sources,
    app: &'a str,
}

#[derive(Clone, Copy)]
pub struct Shown<'a> {
    pub route: &'a str,
    pub state: Option<(&'a str, &'a [Step])>,
    pub width: u32,
    pub sign_in: Option<&'a SignIn>,
    pub see: &'a [String],
    /// The other widths that the open page is resized to.
    pub ends: &'a [u32],
}

fn told(line: &mut impl FnMut(&[&str]), step: &Step) {
    let words = step.key_words();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    line(&words);
}

impl KeptApp<'_> {
    /// A state whose click is not proved to do something has a key of its own.
    fn key(&self, shown: &Shown<'_>, is_proved: bool) -> String {
        let mut text = String::new();
        let mut line = |words: &[&str]| {
            for word in words {
                text.push_str(&format!("{word:?} "));
            }
            text.push('\n');
        };
        line(&[FORMAT]);
        line(&["system", std::env::consts::OS, std::env::consts::ARCH]);
        line(&["app", self.app]);
        line(&["tool", &self.sources.tool]);
        line(&["browser", &self.sources.browser, &self.sources.program]);
        line(&["open", &self.sources.open]);
        line(&["audit", AUDIT_TAGS]);
        for (name, source) in SOURCES {
            line(&["source", name, &sha256_hex(source.as_bytes())]);
        }
        line(&[&["settings"], &KEPT_ENV[..]].concat());
        for (name, value) in TOOL_ENV {
            line(&["setting", name, value]);
        }
        line(&["height", crate::screen_run::PAGE_HEIGHT]);
        line(&["width", &shown.width.to_string()]);
        line(&["ends", &format!("{:?}", shown.ends)]);
        line(&["route", shown.route]);
        if let Some((name, steps)) = shown.state {
            line(&[
                "state",
                name,
                if is_proved { "proved" } else { "not proved" },
            ]);
            for step in steps {
                told(&mut line, step);
            }
        }
        for element in shown.see {
            line(&["see", element]);
        }
        if let Some(sign_in) = shown.sign_in {
            line(&["sign-in", &sign_in.name, &sign_in.route]);
            for step in &sign_in.steps {
                told(&mut line, step);
            }
        }
        sha256_hex(text.as_bytes())
    }

    /// Width 0 keeps the key apart from that of each capture.
    fn white(&self, route: &str) -> String {
        let shown = Shown {
            route,
            state: None,
            width: 0,
            sign_in: None,
            see: &[],
            ends: &[],
        };
        self.key(&shown, true)
    }

    /// An entry that is not there, is damaged or is of another screen is a miss.
    pub(crate) fn read(&self, shown: &Shown<'_>, is_proved: bool) -> Option<Capture> {
        let found = self.entry(shown, true);
        if is_proved {
            return found;
        }
        found.or_else(|| self.entry(shown, false))
    }

    fn entry(&self, shown: &Shown<'_>, is_proved: bool) -> Option<Capture> {
        let Lookup::Report(bytes) = self.store.lookup(&self.key(shown, is_proved)) else {
            return None;
        };
        let capture: Capture = serde_json::from_slice(&bytes).ok()?;
        let facts = &capture.facts;
        let is_asked = is_digest(&capture.look)
            && capture.dead_look.as_deref().is_none_or(is_digest)
            && capture.ways.values().all(|way| is_way(way))
            && capture.shapes.keys().all(|way| is_way(way))
            && facts.route == shown.route
            && facts.state.as_deref() == shown.state.map(|(name, _)| name)
            && facts.width == shown.width;
        is_asked.then_some(capture)
    }

    /// A capture that cannot be stored is taken again by the next run.
    pub(crate) fn save(&self, shown: &Shown<'_>, is_proved: bool, capture: &Capture) {
        if let Ok(bytes) = serde_json::to_vec(capture) {
            let _ = self.store.save_report(&self.key(shown, is_proved), &bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{OTHERS, SOURCES};
    use std::collections::BTreeSet;

    #[test]
    fn each_source_of_a_screen_check_is_in_the_key_of_a_stored_capture() -> std::io::Result<()> {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let mut files = BTreeSet::from(["forms.rs".to_owned()]);
        for entry in std::fs::read_dir(folder)? {
            let name = entry?.file_name().into_string().unwrap_or_default();
            let is_screen = name == "screen.rs" || name.starts_with("screen_");
            if is_screen && !OTHERS.contains(&name.as_str()) {
                files.insert(name);
            }
        }
        let named = SOURCES.map(|(name, _)| name.to_owned());
        assert_eq!(files, BTreeSet::from(named));
        Ok(())
    }
}
