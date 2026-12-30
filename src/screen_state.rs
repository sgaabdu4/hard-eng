use crate::forms::is_name;
use crate::screen::is_route;
use crate::screen_page::VIEWS;
use crate::tools::sha256_hex;
use std::collections::{BTreeMap, BTreeSet};
use url::form_urlencoded;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Click(String),
    Hover(String),
    /// The element that is taken and the one that it is dropped on.
    Drag(String, String),
    Press(String),
    Fill(String, String),
    /// The element, the name of the environment variable and its value.
    FillSecret(String, String, Secret),
    /// Waits until the page shows the element.
    See(String),
}

/// A value that no output holds.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("[secret]")
    }
}

const FILL_SCRIPT: &str = include_str!("screen_fill.js");

impl Step {
    pub(crate) fn secret(element: &str, name: &str) -> Option<Self> {
        let value = std::env::var(name).ok().filter(|value| !value.is_empty())?;
        Some(Self::FillSecret(element.into(), name.into(), Secret(value)))
    }

    /// The script that fills a secret, because each user of the machine can read the words of a command.
    pub(crate) fn script(&self) -> Option<String> {
        let Self::FillSecret(element, _, Secret(value)) = self else {
            return None;
        };
        Some(Self::fill_script(element, value))
    }

    pub(crate) fn fill_script(element: &str, text: &str) -> String {
        let given = serde_json::json!([element, text]).to_string();
        FILL_SCRIPT.replace("GIVEN", &given)
    }

    /// The text with the name of the secret in the place of its value.
    pub(crate) fn hidden(&self, text: &str) -> String {
        let Self::FillSecret(_, name, Secret(value)) = self else {
            return text.to_owned();
        };
        let written: String = form_urlencoded::byte_serialize(value.as_bytes()).collect();
        text.replace(value.as_str(), name)
            .replace(&written, name)
            .replace(&written.replace('+', "%20"), name)
    }

    /// The words of the step for the key of a stored capture.
    pub(crate) fn key_words(&self) -> Vec<String> {
        let mut words: Vec<String> = self.words().into_iter().map(String::from).collect();
        if let Self::FillSecret(_, _, Secret(value)) = self {
            words.push(sha256_hex(value.as_bytes()));
        }
        words
    }

    pub(crate) fn words(&self) -> Vec<&str> {
        match self {
            Step::Click(element) => vec!["click", element],
            Step::Hover(element) => vec!["hover", element],
            Step::Drag(from, to) => vec!["drag", from, to],
            Step::Press(key) => vec!["press", key],
            Step::Fill(element, text) => vec!["fill", element, text],
            Step::FillSecret(element, name, _) => vec!["fill-secret", element, name],
            Step::See(element) => vec!["wait", element],
        }
    }

    pub(crate) fn is_click(&self) -> bool {
        matches!(self, Step::Click(_))
    }

    /// The browser tool reads a word with `-` at its start as one of its own flags.
    fn is_good(&self) -> bool {
        // The tool takes a number for a time to wait, and then each page would pass.
        let is_time = matches!(self, Step::See(element) if element.trim().parse::<f64>().is_ok());
        !is_time
            && self.words().iter().all(|word| {
                !word.is_empty() && !word.starts_with('-') && !word.contains(char::is_control)
            })
    }
}

pub type States = BTreeMap<String, BTreeMap<String, Vec<Step>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BadState {
    SignIn(usize),
    SignInRoute(usize),
    SignInTwice(usize),
    /// The last step is no `--see`, so nothing would prove the sign-in.
    NoProof(usize),
    /// No route has the role.
    Unused(usize),
    NoSignIn(usize),
    AsTwice(usize),
    NoRoute(usize),
    Name(usize),
    Twice(usize),
    NoStep(usize),
    Step(usize),
    StepWithNoState,
}

/// How the browser signs in before it opens a page of a role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignIn {
    pub name: String,
    pub route: String,
    pub steps: Vec<Step>,
}

/// What the command tells of its routes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Routes {
    pub states: States,
    /// What each screen of a route must show.
    pub see: BTreeMap<String, Vec<String>>,
    sign_ins: BTreeMap<String, SignIn>,
    /// The role of each route that names one, and of all the others.
    roles: BTreeMap<String, String>,
    role: Option<String>,
}

const NO_ROLE: &str = "none";

impl Routes {
    /// One line for the routes of each role, so that a page measured signed out does not pass in silence.
    pub(crate) fn role_lines(&self, routes: &BTreeSet<String>) -> Vec<String> {
        if self.sign_ins.is_empty() {
            return Vec::new();
        }
        let mut roles: BTreeMap<Option<&str>, Vec<&str>> = BTreeMap::new();
        for route in routes {
            let role = self.sign_in(route).map(|one| one.name.as_str());
            roles.entry(role).or_default().push(route);
        }
        let line = |(role, routes): (Option<&str>, Vec<&str>)| {
            let who = role.map_or("with no sign-in".into(), |name| {
                format!("signed in as {name}")
            });
            format!("measured {who}: {}", routes.join(", "))
        };
        roles.into_iter().map(line).collect()
    }

    pub(crate) fn has_sign_in(&self) -> bool {
        !self.sign_ins.is_empty()
    }

    pub fn sign_in(&self, route: &str) -> Option<&SignIn> {
        let role = self.roles.get(route).or(self.role.as_ref())?;
        self.sign_ins.get(role)
    }
}

struct Told<'a> {
    route: Option<&'a str>,
    name: &'a str,
    steps: Vec<Step>,
}

/// The part of the command that the next step belongs to.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Open {
    #[default]
    Nothing,
    Route,
    State,
    SignIn,
}

/// Reads the states in the order of the command: a state belongs to the route before it, and a step to the state or the sign-in before it.
#[derive(Default)]
pub(crate) struct Reader<'a> {
    route: Option<&'a str>,
    open: Open,
    told: Vec<Told<'a>>,
    sign_ins: Vec<SignIn>,
    see: BTreeMap<String, Vec<String>>,
    roles: Vec<(Option<&'a str>, &'a str)>,
    has_loose_step: bool,
}

impl<'a> Reader<'a> {
    pub(crate) fn route(&mut self, route: &'a str) {
        self.route = Some(route);
        self.open = Open::Route;
    }

    pub(crate) fn state(&mut self, name: &'a str) {
        self.open = Open::State;
        self.told.push(Told {
            route: self.route,
            name,
            steps: Vec::new(),
        });
    }

    pub(crate) fn sign_in(&mut self, name: &str, route: &str) {
        self.open = Open::SignIn;
        self.sign_ins.push(SignIn {
            name: name.into(),
            route: route.into(),
            steps: Vec::new(),
        });
    }

    pub(crate) fn role(&mut self, name: &'a str) {
        self.roles.push((self.route, name));
    }

    pub(crate) fn step(&mut self, step: Step) {
        let steps = match self.open {
            Open::State => self.told.last_mut().map(|state| &mut state.steps),
            Open::SignIn => self.sign_ins.last_mut().map(|one| &mut one.steps),
            Open::Nothing | Open::Route => None,
        };
        match (steps, step, self.route) {
            (Some(steps), step, _) => steps.push(step),
            (None, Step::See(element), Some(route)) => {
                self.see.entry(route.into()).or_default().push(element);
            }
            _ => self.has_loose_step = true,
        }
    }

    pub(crate) fn finish(self) -> Result<Routes, Vec<BadState>> {
        let mut bad = Vec::new();
        let sees = self.see.values().flatten();
        let is_bad_see = |element: &String| !Step::See(element.clone()).is_good();
        if self.has_loose_step || sees.into_iter().any(is_bad_see) {
            bad.push(BadState::StepWithNoState);
        }
        let mut read = Routes {
            see: self.see,
            ..Routes::default()
        };
        for (at, one) in self.sign_ins.into_iter().enumerate() {
            let is_named = is_name(&one.name) && one.name != NO_ROLE;
            if !is_named || one.steps.is_empty() || !one.steps.iter().all(Step::is_good) {
                bad.push(BadState::SignIn(at));
            }
            if !is_route(&one.route) {
                bad.push(BadState::SignInRoute(at));
            }
            if !matches!(one.steps.last(), Some(Step::See(_))) {
                bad.push(BadState::NoProof(at));
            }
            if !self.roles.iter().any(|(_, role)| *role == one.name) {
                bad.push(BadState::Unused(at));
            }
            if read.sign_ins.insert(one.name.clone(), one).is_some() {
                bad.push(BadState::SignInTwice(at));
            }
        }
        for (at, (route, name)) in self.roles.into_iter().enumerate() {
            if name != NO_ROLE && !read.sign_ins.contains_key(name) {
                bad.push(BadState::NoSignIn(at));
            }
            let old = match route {
                Some(route) => read.roles.insert(route.into(), name.into()),
                None => read.role.replace(name.into()),
            };
            if old.is_some() {
                bad.push(BadState::AsTwice(at));
            }
        }
        for (at, state) in self.told.into_iter().enumerate() {
            if !is_name(state.name) || VIEWS.contains(&state.name) {
                bad.push(BadState::Name(at));
            }
            if state.steps.is_empty() {
                bad.push(BadState::NoStep(at));
            }
            if !state.steps.iter().all(Step::is_good) {
                bad.push(BadState::Step(at));
            }
            let Some(route) = state.route else {
                bad.push(BadState::NoRoute(at));
                continue;
            };
            let of_route = read.states.entry(route.to_owned()).or_default();
            if of_route
                .insert(state.name.to_owned(), state.steps)
                .is_some()
            {
                bad.push(BadState::Twice(at));
            }
        }
        if bad.is_empty() { Ok(read) } else { Err(bad) }
    }
}

#[cfg(test)]
mod tests {
    use super::{Secret, Step};

    #[test]
    fn a_secret_changes_the_key_and_is_in_no_text() {
        let step = |value: &str| Step::FillSecret("#a".into(), "NAME".into(), Secret(value.into()));
        let (one, two) = (step("open sesame"), step("other"));
        assert_ne!(one.key_words(), two.key_words());
        let told = format!("{one:?} {:?} {:?}", one.words(), one.key_words());
        assert!(!told.contains("sesame"), "{told}");
        assert!(told.contains("NAME"), "{told}");
    }
}
