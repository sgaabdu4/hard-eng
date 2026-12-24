use crate::forms::is_name;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Click(String),
    Hover(String),
    Press(String),
    Fill(String, String),
}

impl Step {
    pub(crate) fn words(&self) -> Vec<&str> {
        match self {
            Step::Click(element) => vec!["click", element],
            Step::Hover(element) => vec!["hover", element],
            Step::Press(key) => vec!["press", key],
            Step::Fill(element, text) => vec!["fill", element, text],
        }
    }

    pub(crate) fn is_click(&self) -> bool {
        matches!(self, Step::Click(_))
    }

    /// The browser tool reads a word with `-` at its start as one of its own flags.
    fn is_good(&self) -> bool {
        self.words().iter().all(|word| {
            !word.is_empty() && !word.starts_with('-') && !word.contains(char::is_control)
        })
    }
}

pub type States = BTreeMap<String, BTreeMap<String, Vec<Step>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BadState {
    NoRoute(usize),
    Name(usize),
    Twice(usize),
    NoStep(usize),
    Step(usize),
    StepWithNoState,
}

struct Told<'a> {
    route: Option<&'a str>,
    name: &'a str,
    steps: Vec<Step>,
}

/// Reads the states in the order of the command: a state belongs to the route before it, and a step to the state before it.
#[derive(Default)]
pub(crate) struct Reader<'a> {
    route: Option<&'a str>,
    is_open: bool,
    told: Vec<Told<'a>>,
    has_loose_step: bool,
}

impl<'a> Reader<'a> {
    pub(crate) fn route(&mut self, route: &'a str) {
        self.route = Some(route);
        self.is_open = false;
    }

    pub(crate) fn state(&mut self, name: &'a str) {
        self.is_open = true;
        self.told.push(Told {
            route: self.route,
            name,
            steps: Vec::new(),
        });
    }

    pub(crate) fn step(&mut self, step: Step) {
        match self.told.last_mut() {
            Some(state) if self.is_open => state.steps.push(step),
            _ => self.has_loose_step = true,
        }
    }

    pub(crate) fn finish(self) -> Result<States, Vec<BadState>> {
        let mut bad = Vec::new();
        if self.has_loose_step {
            bad.push(BadState::StepWithNoState);
        }
        let mut states = States::new();
        for (at, state) in self.told.into_iter().enumerate() {
            if !is_name(state.name) {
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
            let of_route = states.entry(route.to_owned()).or_default();
            if of_route
                .insert(state.name.to_owned(), state.steps)
                .is_some()
            {
                bad.push(BadState::Twice(at));
            }
        }
        if bad.is_empty() { Ok(states) } else { Err(bad) }
    }
}
