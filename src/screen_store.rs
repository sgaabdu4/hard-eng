use crate::forms::is_digest;
use crate::screen::CaptureFacts;
use crate::screen_page::{
    AUDIT_TAGS, BLOCK_SCRIPT, Capture, PAGE_SCRIPT, SETTLE_SCRIPT, START_SCRIPT, is_way,
};
use crate::screen_state::Step;
use crate::store::{Lookup, Store};
use crate::tools::sha256_hex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const FORMAT: &str = "hard-eng-screen 4";

pub struct Sources {
    /// The digest of all that the app is built from and serves: files, settings and data. The same for `head`.
    pub base: String,
    pub head: String,
    pub tool: String,
    /// The digest of the folder of the browser, and of the name of the program in it.
    pub browser: String,
    pub program: String,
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
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    format: String,
    look: String,
    dead_look: Option<String>,
    ways: BTreeMap<String, String>,
    facts: CaptureFacts,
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
        line(&["program", env!("CARGO_PKG_VERSION"), env!("PROGRAM_BUILD")]);
        line(&["system", std::env::consts::OS, std::env::consts::ARCH]);
        line(&["app", self.app]);
        line(&["tool", &self.sources.tool]);
        line(&["browser", &self.sources.browser, &self.sources.program]);
        line(&["audit", AUDIT_TAGS]);
        line(&[
            "scripts",
            &sha256_hex(START_SCRIPT.as_bytes()),
            &sha256_hex(SETTLE_SCRIPT.as_bytes()),
            &sha256_hex(BLOCK_SCRIPT.as_bytes()),
            &sha256_hex(PAGE_SCRIPT.as_bytes()),
        ]);
        line(&["height", crate::screen_run::PAGE_HEIGHT]);
        line(&["width", &shown.width.to_string()]);
        line(&["route", shown.route]);
        if let Some((name, steps)) = shown.state {
            line(&[
                "state",
                name,
                if is_proved { "proved" } else { "not proved" },
            ]);
            for step in steps {
                line(&step.words());
            }
        }
        sha256_hex(text.as_bytes())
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
        let record: Record = serde_json::from_slice(&bytes).ok()?;
        let facts = record.facts;
        let is_asked = record.format == FORMAT
            && is_digest(&record.look)
            && record.dead_look.as_deref().is_none_or(is_digest)
            && record.ways.values().all(|way| is_way(way))
            && facts.route == shown.route
            && facts.state.as_deref() == shown.state.map(|(name, _)| name)
            && facts.width == shown.width;
        is_asked.then_some(Capture {
            facts,
            look: record.look,
            dead_look: record.dead_look,
            ways: record.ways,
        })
    }

    /// A capture that cannot be stored is taken again by the next run.
    pub(crate) fn save(&self, shown: &Shown<'_>, is_proved: bool, capture: &Capture) {
        let record = Record {
            format: FORMAT.into(),
            look: capture.look.clone(),
            dead_look: capture.dead_look.clone(),
            ways: capture.ways.clone(),
            facts: capture.facts.clone(),
        };
        if let Ok(bytes) = serde_json::to_vec(&record) {
            let _ = self.store.save_report(&self.key(shown, is_proved), &bytes);
        }
    }
}
