//! Pictures of each screen that a change alters, for the look of a separate reader.
use super::{
    App, Browser, Entry, NotMeasured, Place, Plan, Shown, Taken, Why, asked, browser_path, moved,
    screen_page,
};
use crate::screen_moved::{Shapes, changed_ways, changes_text};
use crate::screen_page::said;
use crate::tools::sha256_hex;
use crate::work::{CheckError, io};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The list that stands beside the pictures of one app.
pub(crate) const LIST: &str = "pictures.json";
/// The views of one screen that get a picture, each as large as the window.
const MOST_VIEWS: usize = 4;
const VIEWS_SCRIPT: &str = include_str!("../screen_views.js");
const TEXT_SCRIPT: &str = "document.body?.innerText ?? ''";

/// One screen of the head that does not look the same as at the base.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pictured {
    pub route: String,
    pub state: Option<String>,
    pub width: u32,
    /// The digest of all that the page shows.
    pub look: String,
    pub text: String,
    /// What is not the same as at the base.
    pub moved: Vec<String>,
    /// The digest of each changed element with what it showed and shows.
    pub change: String,
    pub shapes: Shapes,
    /// The hosts outside this machine that the pages of the change called and did not reach.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub blocked: BTreeSet<String>,
    /// Each element with its tag and its first words. Those that end hidden stand here once more, under `ENDS_HIDDEN`,
    /// because an older program in another worktree reads no field that it does not know.
    pub names: BTreeMap<String, String>,
    /// The files with the views of the page at the head, and at the base.
    pub head: Vec<String>,
    pub base: Vec<String>,
    /// The changed elements that stand in no picture.
    pub left_out: usize,
}

const ENDS_HIDDEN: &str = "ends hidden ";

impl Pictured {
    /// The parts that end hidden. The pictures show each at the moment when it is seen best.
    pub fn held(&self) -> Vec<String> {
        let all = self.names.iter();
        let held = all.filter(|(way, _)| way.starts_with(ENDS_HIDDEN));
        held.map(|(_, name)| name.clone()).collect()
    }
}

struct Page {
    files: Vec<String>,
    text: String,
    names: BTreeMap<String, String>,
    left_out: usize,
    /// A picture of the page from its top to its end.
    whole: String,
    /// The changed elements inside a scroll area that no picture shows from end to end.
    cut: usize,
}

fn shown<'a>(plan: &'a Plan, (route, state, width): &'a Place) -> Option<Shown<'a>> {
    let route = plan.routes.get(route)?;
    let state = match state {
        None => None,
        Some(name) if screen_page::is_view(name) => Some((name.as_str(), &[][..])),
        Some(name) => {
            let of_route = plan.told.states.get(route)?;
            let (name, steps) = of_route.iter().find(|(own, _)| *own == name)?;
            Some((name.as_str(), steps.as_slice()))
        }
    };
    Some(Shown {
        route,
        state,
        width: *width,
        sign_in: plan.told.sign_in(route),
        see: plan.told.see.get(route).map_or(&[], Vec::as_slice),
        ends: &[],
    })
}

impl Browser<'_> {
    fn view_script<T: serde::de::DeserializeOwned>(
        &self,
        input: &serde_json::Value,
    ) -> Result<T, Why> {
        let answer =
            said(&self.eval(&format!("{}({input})", screen_page::as_value(VIEWS_SCRIPT)))?)
                .map_err(Why::Unread)?;
        serde_json::from_str(&answer).map_err(|_| Why::Unread(screen_page::Unread::AnswerForm))
    }

    /// Pictures of the page as it opens, and then of each view with one of `ways` that no picture before shows.
    fn picture(
        &self,
        origin: &str,
        shown: &Shown<'_>,
        (all, mut ways): (&Shapes, Vec<String>),
        folder: &Path,
        name: &str,
    ) -> Result<Page, Why> {
        let path = browser_path(origin, shown.route);
        let (asked, steps) = asked(origin, &path, shown);
        // Another screen can stand open from before.
        self.first.take();
        self.show(&asked, steps, Entry::of(shown), None)?;
        let text = said(&self.eval(TEXT_SCRIPT)?).map_err(Why::Unread)?;
        let all: Vec<&String> = all.keys().collect();
        let mut names: BTreeMap<String, String> =
            self.view_script(&serde_json::json!({ "names": all }))?;
        let held: Vec<String> = self.view_script(&serde_json::json!({ "held": true }))?;
        let held = held.into_iter().enumerate();
        names.extend(held.map(|(at, name)| (format!("{ENDS_HIDDEN}{at:03}"), name)));
        let mut files: Vec<String> = Vec::new();
        let mut cut = ways.clone();
        loop {
            let file = format!("{name}-{}.png", files.len() + 1);
            let place = folder.join(&file);
            self.act(&["screenshot", place.to_str().ok_or(Why::NoStart)?])?;
            files.push(file);
            cut = self.view_script(&serde_json::json!({ "cut": cut }))?;
            ways = self.view_script(&serde_json::json!({ "ways": ways }))?;
            if files.len() == MOST_VIEWS || !self.next_view(&mut ways)? {
                break;
            }
        }
        let whole = format!("{name}-whole.png");
        let place = folder.join(&whole);
        let place = place.to_str().ok_or(Why::NoStart)?;
        self.act(&["screenshot", "--full", place])?;
        Ok(Page {
            files,
            text,
            names,
            left_out: ways.len(),
            whole,
            cut: cut.len(),
        })
    }

    /// Scrolls to the first of `ways` that can come into view, and takes it and those before it out.
    fn next_view(&self, ways: &mut Vec<String>) -> Result<bool, Why> {
        while !ways.is_empty() {
            let to = ways.remove(0);
            if self.view_script(&serde_json::json!({ "to": to }))? {
                // The parts that load when they come into view get their time.
                self.act(&["wait", "250"])?;
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Whether a person could see no difference: the words, each picture and the picture of the whole page are the same, and no changed element is without one. An animation that a script draws changes a value of its element by less than a point.
fn shows_the_same(old: &Page, new: &Page, folder: &Path) -> std::io::Result<bool> {
    if old.text != new.text
        || old.files.len() != new.files.len()
        || old.left_out + new.left_out + old.cut + new.cut > 0
    {
        return Ok(false);
    }
    let whole = std::iter::once((&old.whole, &new.whole));
    for (one, other) in old.files.iter().zip(&new.files).chain(whole) {
        if fs::read(folder.join(one))? != fs::read(folder.join(other))? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Takes the pictures of `changed` in both apps, which still run, and writes the list of them.
pub(super) fn take(
    plan: &Plan,
    tool: &Path,
    folder: &Path,
    changed: &[Place],
    (base, head): (&Taken, &Taken),
) -> Result<(), CheckError> {
    let folder: PathBuf = std::path::absolute(folder).map_err(io)?;
    let of = |app: App| -> Result<Vec<Option<Page>>, CheckError> {
        let origin = match app {
            App::Base => &plan.base,
            App::Head => &plan.head,
        };
        let browser = Browser::new(app, 0, tool, plan)?;
        let mut pages = Vec::new();
        for (at, place) in changed.iter().enumerate() {
            let is_there = app == App::Head || base.looks.contains_key(place);
            let Some(shown) = shown(plan, place).filter(|_| is_there) else {
                pages.push(None);
                continue;
            };
            let none = Shapes::new();
            let old = base.shapes.get(place).unwrap_or(&none);
            let new = head.shapes.get(place).unwrap_or(&none);
            let (now, before) = changed_ways(old, new);
            let ways = if app == App::Head {
                (new, now)
            } else {
                (old, before)
            };
            let name = format!("{}-{}", at + 1, app.word());
            let page = browser.picture(origin, &shown, ways, &folder, &name);
            pages.push(Some(page.map_err(|why| {
                let missed = NotMeasured {
                    app,
                    route: place.0.clone(),
                    state: place.1.clone(),
                    width: place.2,
                    why,
                };
                CheckError(format!("a changed screen got no picture. {missed}"))
            })?));
        }
        Ok(pages)
    };
    let (old, new) = std::thread::scope(|scope| {
        let old = scope.spawn(|| of(App::Base));
        let new = of(App::Head);
        (old.join(), new)
    });
    let old = old.unwrap_or_else(|panic| std::panic::resume_unwind(panic))?;
    let mut list = Vec::new();
    for ((place, old), new) in changed.iter().zip(old).zip(new?) {
        let (Some(new), Some(look)) = (new, head.looks.get(place)) else {
            continue;
        };
        if let Some(old) = &old
            && shows_the_same(old, &new, &folder).map_err(io)?
        {
            println!(
                "told: {}: it differs from the base only in what no picture shows",
                super::screen_text(&place.0, place.1.as_deref(), place.2)
            );
            continue;
        }
        let (route, state, width) = place.clone();
        let shapes = head.shapes.get(place).cloned().unwrap_or_default();
        let before = base.shapes.get(place);
        list.push(Pictured {
            route,
            state,
            width,
            look: look.clone(),
            text: new.text,
            names: new.names,
            change: sha256_hex(changes_text(before.unwrap_or(&Shapes::new()), &shapes).as_bytes()),
            moved: before.map_or_else(Vec::new, |before| moved(before, &shapes)),
            shapes,
            head: new.files,
            base: old.map_or_else(Vec::new, |old| old.files),
            left_out: new.left_out,
            blocked: &base.blocked | &head.blocked,
        });
    }
    let bytes = serde_json::to_vec(&list).map_err(|error| CheckError(error.to_string()))?;
    fs::write(folder.join(LIST), bytes).map_err(io)
}
