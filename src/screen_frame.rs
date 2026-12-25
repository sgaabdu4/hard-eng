use crate::approval;
use crate::git;
use crate::screen_page::Shared;
use crate::screen_run::{Place, screen_text};
use crate::tools::sha256_hex;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The shared parts that each screen of one app shows.
pub type Seen = BTreeMap<Place, BTreeSet<Shared>>;

/// A shared part that a page of the head does not show, although it should.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lost {
    pub place: Place,
    pub shared: Shared,
    /// The pages of the base beside a new page, which all show the part. Empty for a page that the base has.
    pub beside: Vec<String>,
}

/// One page can be another layout, so a new page is compared only when this many pages of its section agree.
const FEWEST_BESIDE: usize = 2;
/// An app shows its own error pages at these routes, often with no menu.
const ERROR_PAGES: [&str; 2] = ["/404", "/500"];

/// A route with no query and no slash at its end. A query names no other page, and a slash in it no section.
fn bare(route: &str) -> String {
    let (before, query) = route.split_once('?').unwrap_or((route, ""));
    let whole = match query.split_once('#') {
        Some((_, hash)) => format!("{before}#{hash}"),
        None => before.to_owned(),
    };
    whole.strip_suffix('/').unwrap_or(&whole).to_owned()
}

/// The route above a page, with no slash at its end. The start page has none.
fn above(route: &str) -> Option<String> {
    bare(route)
        .rsplit_once('/')
        .map(|(above, _)| above.to_owned())
}

fn is_error_page(route: &str) -> bool {
    ERROR_PAGES.contains(&bare(route).as_str())
}

/// The plain pages of the base in the section of a new page, at its width.
fn beside<'a>(base: &'a Seen, place: &Place) -> Vec<(&'a str, &'a BTreeSet<Shared>)> {
    let (route, _, width) = place;
    let Some(section) = above(route).filter(|_| !is_error_page(route)) else {
        return Vec::new();
    };
    base.iter()
        .filter(|((other, state, at), _)| {
            state.is_none()
                && at == width
                && !is_error_page(other)
                && (bare(other) == section || above(other).as_ref() == Some(&section))
        })
        .map(|((other, ..), shared)| (other.as_str(), shared))
        .collect()
}

fn is_new(base: &Seen, place: &Place) -> bool {
    let (route, state, width) = place;
    state.is_none() && !base.contains_key(&(route.clone(), None, *width))
}

/// A page of the base is compared with itself, and a new page with the pages of its section.
pub fn lost(base: &Seen, head: &Seen) -> Vec<Lost> {
    let mut all = Vec::new();
    for (place, shown) in head {
        let (expected, beside) = if let Some(own) = base.get(place) {
            (own.clone(), Vec::new())
        } else if is_new(base, place) {
            let beside = beside(base, place);
            if beside.len() < FEWEST_BESIDE {
                continue;
            }
            let every = Shared::ALL.into_iter();
            let agreed = every.filter(|one| beside.iter().all(|(_, shared)| shared.contains(one)));
            let routes = beside.iter().map(|(route, _)| (*route).to_owned());
            (agreed.collect(), routes.collect())
        } else {
            continue;
        };
        all.extend(expected.difference(shown).map(|&shared| Lost {
            place: place.clone(),
            shared,
            beside: beside.clone(),
        }));
    }
    all
}

/// The new pages that lack a part, and whose measured pages beside them do not tell whether they should show it: there are too few, or they do not agree. When two measured pages of the base show no part, the site has none. One can be a page of its own kind, such as a sign-in page.
pub fn uncompared(base: &Seen, head: &Seen) -> Vec<String> {
    let mut known: BTreeSet<Shared> = base.values().flatten().copied().collect();
    let pages = base
        .keys()
        .filter(|(route, state, _)| state.is_none() && !is_error_page(route));
    let pages: BTreeSet<String> = pages.map(|(route, ..)| bare(route)).collect();
    if known.is_empty() && pages.len() < FEWEST_BESIDE {
        known = Shared::ALL.into();
    }
    let is_open = |place: &Place, shown: &BTreeSet<Shared>| {
        let beside = beside(base, place);
        let mut missed = known.difference(shown);
        missed.any(|part| {
            let showing = beside.iter().filter(|(_, shared)| shared.contains(part));
            let count = showing.count();
            beside.len() < FEWEST_BESIDE || (count > 0 && count < beside.len())
        })
    };
    let routes: BTreeSet<&String> = head
        .iter()
        .filter(|(place, shown)| {
            is_new(base, place) && !is_error_page(&place.0) && is_open(place, shown)
        })
        .map(|((route, ..), _)| route)
        .collect();
    routes.into_iter().cloned().collect()
}

/// The start of a line on a part that is lost with a yes of the person.
pub(crate) const LEFT_OUT: &str = "left out: ";
const ACT: &str = "screen-frame";
const ASKED: &str = "May these pages leave out a part that the site shows on its pages? ";
const ASKED_OF_APP: &str = "This is the app in the folder ";
/// A question holds at most 1,000 characters.
const MOST_TEXT: usize = 980;
/// A scope holds at most 200 characters.
const MOST_TASK: usize = 160;

/// The project whose person answers, and the folder of the app that this program started.
#[derive(Debug, Clone)]
pub(crate) struct Project {
    pub root: PathBuf,
    pub app: Option<String>,
}

/// What an answer is bound to beside the pages: the branch and the app.
struct Task {
    scope: String,
    asked: String,
}

/// What a question names: the part, the route, the state and the width, in the form of the question.
type Item = (&'static str, String, Option<String>, u32);

/// The marks between the items of a question do not stand inside an item.
fn plain(text: &str) -> String {
    text.replace(' ', "%20")
        .replace(',', "%2C")
        .replace(';', "%3B")
}

fn item(lost: &Lost) -> Item {
    let (route, state, width) = &lost.place;
    let state = state.as_deref().map(plain);
    (lost.shared.word(), plain(route), state, *width)
}

/// All items in one line. Pages that lack the same parts at the same widths stand together.
fn named(items: &BTreeSet<Item>) -> String {
    let mut parts: BTreeMap<(&str, Option<&str>, u32), Vec<&str>> = BTreeMap::new();
    for (part, route, state, width) in items {
        let screen = (route.as_str(), state.as_deref(), *width);
        parts.entry(screen).or_default().push(part);
    }
    let mut widths: BTreeMap<_, Vec<String>> = BTreeMap::new();
    for ((route, state, width), parts) in parts {
        let page = (parts.join(", "), state, route);
        widths.entry(page).or_default().push(format!("{width} px"));
    }
    let mut groups: BTreeMap<_, Vec<&str>> = BTreeMap::new();
    for ((parts, state, route), widths) in widths {
        let group = (parts, state, widths.join(", "));
        groups.entry(group).or_default().push(route);
    }
    let texts = groups.into_iter().map(|((parts, state, widths), routes)| {
        let state = state.map_or(String::new(), |state| format!(" in state {state}"));
        format!("{parts} of {}{state} at {widths}", routes.join(", "))
    });
    texts.collect::<Vec<_>>().join("; ")
}

fn read_items(asked: &str, question: &str) -> Option<BTreeSet<Item>> {
    let mut items = BTreeSet::new();
    for group in question.strip_prefix(asked)?.split("; ") {
        let (parts, rest) = group.split_once(" of ")?;
        let known = |part: &str| {
            let all = Shared::ALL.map(Shared::word);
            all.into_iter().find(|one| *one == part)
        };
        let parts: Vec<&'static str> = parts.split(", ").map(known).collect::<Option<_>>()?;
        let (pages, widths) = rest.rsplit_once(" at ")?;
        let (routes, state) = match pages.split_once(" in state ") {
            Some((routes, state)) => (routes, Some(state.to_owned())),
            None => (pages, None),
        };
        for width in widths.split(", ") {
            let width = width.strip_suffix(" px")?.parse().ok()?;
            for route in routes.split(", ") {
                let item = |&part| (part, route.to_owned(), state.clone(), width);
                items.extend(parts.iter().map(item));
            }
        }
    }
    Some(items)
}

/// The record of `hard-eng ask`. The scope holds the items, so that a later question does not take the place of this one.
fn record(task: &Task, items: &BTreeSet<Item>) -> String {
    let named = named(items);
    let digest = sha256_hex(named.as_bytes());
    json!({
        "act": ACT,
        "scope": format!("{}, parts {}", task.scope, digest.get(..12).unwrap_or(&digest)),
        "question": format!("{}{named}", task.asked),
        "options": [
            {"label": "Yes", "consequence": "The pages stay without these parts."},
            {"label": "No", "consequence": "The pages show these parts."},
        ],
        "recommended": 2,
        "kind": "act",
    })
    .to_string()
}

fn records(task: &Task, items: BTreeSet<Item>) -> Vec<String> {
    let length = |text: &str| text.chars().count();
    if items.len() < 2 || length(&task.asked) + length(&named(&items)) <= MOST_TEXT {
        return vec![record(task, &items)];
    }
    let mut first: Vec<Item> = items.into_iter().collect();
    let second = first.split_off(first.len() / 2);
    [first, second]
        .into_iter()
        .flat_map(|half| records(task, half.into_iter().collect()))
        .collect()
}

/// The branch of the task, or its commit when no branch is checked out, with the app.
fn task(project: &Project) -> Result<Task, String> {
    let root = &project.root;
    let branch = git::branch(root).map_err(|error| error.to_string())?;
    let mut scope = match branch {
        Some(name) => format!("branch {name}"),
        None => {
            let head = git::resolve(root, "HEAD").map_err(|error| error.to_string())?;
            format!("commit {head}")
        }
    };
    let mut asked = ASKED.to_owned();
    if let Some(app) = project
        .app
        .as_ref()
        .filter(|app| !matches!(app.as_str(), "" | "."))
    {
        scope.push_str(&format!(", app {app}"));
        asked.push_str(&format!("{ASKED_OF_APP}{app}. "));
    }
    if scope.chars().count() > MOST_TASK {
        scope = format!("the work with the digest {}", sha256_hex(scope.as_bytes()));
    }
    Ok(Task { scope, asked })
}

/// What the person said last on each item: nothing for a yes, and the id of the question for a no. A question counts only when it is, in each word, the one that this check prints.
fn answers(root: &Path, task: &Task) -> Result<BTreeMap<Item, Option<String>>, String> {
    let mut said = BTreeMap::new();
    for answer in approval::answered(root, &|act| act == ACT)? {
        let given = answer.given;
        let refused = (!answer.is_yes).then(|| given.id.clone());
        let Some(items) = read_items(&task.asked, &given.question) else {
            continue;
        };
        if approval::id_of(&record(task, &items))? == given.id {
            said.extend(items.into_iter().map(|item| (item, refused.clone())));
        }
    }
    Ok(said)
}

/// The lines on all that is lost.
#[derive(Default)]
pub(crate) struct Report {
    /// Lost with a yes of the person.
    pub allowed: Vec<String>,
    pub new: Vec<String>,
    /// What to do about the new ones.
    pub step: Option<String>,
}

fn line(lost: &Lost) -> String {
    let (route, state, width) = &lost.place;
    let screen = screen_text(route, state.as_deref(), *width);
    let part = lost.shared.word();
    if lost.beside.is_empty() {
        return format!("{screen}: the {part} is gone, and the base shows one on this page");
    }
    let some: Vec<&str> = lost.beside.iter().take(3).map(String::as_str).collect();
    format!(
        "{screen}: this new page has no {part}, and each page of its section that was measured at the base shows one, such as {}",
        some.join(", ")
    )
}

pub(crate) fn report(project: &Project, all: &[Lost]) -> Report {
    let mut report = Report::default();
    if all.is_empty() {
        return report;
    }
    let mut step =
        "Show each lost part on its page again, as a <header>, <nav> or <footer> element. A <header> or <footer> inside <main>, <section>, <aside> or <article> belongs to that element, and a <nav> inside <main> or <article> to the content, so it does not count."
            .to_owned();
    let root = project.root.as_path();
    let read = task(project).and_then(|task| Ok((answers(root, &task)?, task)));
    let (said, task) = match read {
        Ok((said, task)) => (said, Some(task)),
        Err(why) => {
            step.push_str(&format!(" No answer of the person can be read: {why}"));
            (BTreeMap::new(), None)
        }
    };
    let mut open = BTreeSet::new();
    for one in all {
        let item = item(one);
        match said.get(&item) {
            Some(None) => report
                .allowed
                .push(format!("{}; the person said yes to this", line(one))),
            Some(Some(id)) => report.new.push(format!(
                "{}; the person said no to leaving it out, and writes `{id} 1` to change that",
                line(one)
            )),
            None => {
                report.new.push(line(one));
                open.insert(item);
            }
        }
    }
    if let Some(task) = task.filter(|_| !open.is_empty()) {
        step.push_str(" Only when the person wants the pages without it, ask them:");
        let folder = if root == Path::new(".") {
            String::new()
        } else {
            format!("cd {} && ", git::shell_word(root))
        };
        for record in records(&task, open) {
            step.push_str(&format!("\n{folder}hard-eng ask <<'ASK'\n{record}\nASK"));
        }
    }
    report.step = (!report.new.is_empty()).then_some(step);
    report
}

#[cfg(test)]
mod tests {
    use super::{Item, Project, read_items, record, records, task};
    use crate::approval;
    use crate::work::{TempFolder, tool_command};
    use std::collections::BTreeSet;
    use std::error::Error;
    use std::path::Path;

    fn all(pages: usize, long: &str) -> BTreeSet<Item> {
        let routes = (0..pages).map(|page| format!("/{long}{page}"));
        let widths = |route: String| [390, 1280].map(|width| (route.clone(), width));
        let screens: Vec<_> = routes.flat_map(widths).collect();
        let parts = ["header", "navigation", "footer"];
        let items = |part| {
            let one = move |(route, width): &(String, u32)| (part, route.clone(), None, *width);
            screens.iter().map(one).collect::<Vec<Item>>()
        };
        parts.into_iter().flat_map(items).collect()
    }

    #[test]
    fn a_question_names_its_app_and_each_page_one_time() -> Result<(), Box<dyn Error>> {
        let folder = TempFolder::create("frame-app")?;
        let made = tool_command(Path::new("git"), folder.path())
            .args(["init", "-q", "-b", "task/one"])
            .status()?;
        assert!(made.success());
        let of = |app: Option<&str>| {
            task(&Project {
                root: folder.path().to_owned(),
                app: app.map(str::to_owned),
            })
        };
        let [web, admin] = [of(Some("apps/web"))?, of(Some("apps/admin"))?];
        let mut items = all(10, &"a".repeat(60));
        items.insert(("footer", "/x".into(), Some("menu%20of%2Ctwo".into()), 390));
        let asked = records(&web, items.clone());
        assert_eq!(asked.len(), 1, "{asked:?}");
        let question = |record: &str| -> Result<String, Box<dyn Error>> {
            let record: serde_json::Value = serde_json::from_str(record)?;
            Ok(record["question"].as_str().ok_or("no question")?.to_owned())
        };
        let text = question(asked.first().ok_or("nothing is asked")?)?;
        assert!(text.contains("apps/web"), "{text}");
        assert_eq!(read_items(&web.asked, &text), Some(items.clone()));
        assert_eq!(read_items(&admin.asked, &text), None);
        let ids = [&web, &admin].map(|task| approval::id_of(&record(task, &items)));
        let [web_id, admin_id] = ids;
        assert_ne!(web_id?, admin_id?);
        assert_eq!(of(Some("."))?.scope, of(None)?.scope);

        // What does not fit into one question is asked in more, and each of them can be asked.
        let many = all(60, &"b".repeat(60));
        let mut read = BTreeSet::new();
        for one in records(&web, many.clone()) {
            approval::id_of(&one)?;
            read.extend(read_items(&web.asked, &question(&one)?).ok_or("not read")?);
        }
        assert_eq!(read, many);
        let long = of(Some(&"c".repeat(180)))?;
        approval::id_of(&record(&long, &all(1, "")))?;
        Ok(())
    }
}
