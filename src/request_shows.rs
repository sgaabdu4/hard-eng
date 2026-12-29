//! What a request shows the person: each changed screen before and after, and how the way that something works changes.
use crate::criteria::{Flow, Header};
use crate::git::{self, shell_word};
use crate::look::{self, Pair};
use crate::request::{self, FILL, Fault};
use std::fmt::Write as _;
use std::path::Path;

/// More screens than this are named and not shown.
const SHOWN: usize = 4;
/// A release holds the plans of many requests, which showed their drawings already.
const FLOWS: usize = 3;
const ATTACH: &str = "gh 2.99 or newer uploads them";

/// The plan of one criteria file that the branch adds or edits.
pub(crate) struct Planned {
    pub header: Header,
    pub asks_for_flow: bool,
    /// The plan stood at the start with this flow already.
    pub is_old_flow: bool,
}

/// What a branch has to show.
pub(crate) struct Shows {
    pub planned: Vec<Planned>,
    pairs: Vec<Pair>,
}

/// What GitHub would cut off in a drawing of the plan.
pub(crate) fn cut_label(flow: &Flow) -> Option<String> {
    let Flow::Drawn { before, after } = flow else {
        return None;
    };
    let mut all = before.iter().chain([after]);
    let (_, label, most) = all.find_map(|one| request::cut_label(one))?;
    Some(format!(
        "flow: GitHub can cut off the label \"{}\". Next step: break it with <br/> into lines of at most {most} letters.",
        crate::plain::one_line(label)
    ))
}

pub(crate) fn is_gitlab(root: &Path) -> bool {
    let top = git::repository(root).unwrap_or_else(|_| root.to_owned());
    let remotes = git::remote_addresses(root).unwrap_or_default();
    let hosts = remotes.iter().map(|one| {
        let address = one.split_once("://").map_or(&**one, |(_, address)| address);
        let host = address.split('/').next().unwrap_or_default();
        host.rsplit('@').next().unwrap_or_default()
    });
    let is_named = |host: &str| {
        host.split(':')
            .next()
            .unwrap_or_default()
            .contains("gitlab")
    };
    top.join(".gitlab-ci.yml").is_file() || hosts.into_iter().any(is_named)
}

/// The screens with the most different routes first.
fn chosen(pairs: &[Pair]) -> (Vec<&Pair>, Vec<&Pair>) {
    let is_first = |at: usize, pair: &Pair| {
        let before = pairs.iter().take(at);
        !before.into_iter().any(|one| one.route == pair.route)
    };
    let (first, more): (Vec<_>, Vec<_>) =
        (pairs.iter().enumerate()).partition(|(at, pair)| is_first(*at, pair));
    let mut all: Vec<&Pair> = first
        .into_iter()
        .chain(more)
        .map(|(_, pair)| pair)
        .collect();
    let rest = all.split_off(all.len().min(SHOWN));
    (all, rest)
}

impl Shows {
    pub fn of(root: &Path, start: &str) -> Result<Shows, String> {
        Ok(Shows {
            planned: request::planned(root, start)?,
            pairs: look::pairs(root, start).map_err(|why| why.0)?,
        })
    }

    /// The outcome of each plan that draws a flow of this change, with the way before and the new way.
    fn drawn(&self) -> Vec<(&str, Option<&String>, &String)> {
        let own = self.planned.iter().filter(|one| !one.is_old_flow);
        let drawn = own.filter_map(|one| match one.header.flow() {
            Some(Flow::Drawn { before, after }) => {
                Some((one.header.outcome(), before.as_ref(), after))
            }
            _ => None,
        });
        drawn.take(FLOWS).collect()
    }

    /// A new plan says nothing about the way.
    fn unsaid(&self) -> bool {
        let mut planned = self.planned.iter();
        planned.any(|one| one.asks_for_flow && one.header.flow().is_none())
    }

    /// The part of the body, or nothing where nothing looks or works in another way.
    pub fn text(&self) -> String {
        let mut out = String::new();
        let drawn = self.drawn();
        if !drawn.is_empty() {
            out.push_str("\n## How it works\n");
        }
        for (outcome, before, after) in &drawn {
            if drawn.len() > 1 {
                let _ = write!(out, "\n- {}\n", crate::plain::one_line(outcome));
            }
            let named = [("Before", *before), ("After", Some(*after))];
            for (name, drawing) in named {
                if let Some(drawing) = drawing {
                    let _ = write!(out, "\n**{name}**\n\n```mermaid\n{}\n```\n", drawing.trim());
                }
            }
        }
        if drawn.is_empty() && self.unsaid() {
            let _ = write!(
                out,
                "\nFlow: {FILL} why the way that it works stays the same, or draw it\n"
            );
        }
        let (shown, rest) = chosen(&self.pairs);
        if !shown.is_empty() {
            out.push_str("\n## Before and after\n");
        }
        for pair in shown {
            let picture = |name: &str, file: &Path| format!("![{name}](<{}>)", git::shown(file));
            let _ = match &pair.before {
                Some(before) => write!(
                    out,
                    "\n**{}**\n\n| Before | After |\n|---|---|\n| {} | {} |\n",
                    pair.name,
                    picture("Before", before),
                    picture("After", &pair.after)
                ),
                None => write!(
                    out,
                    "\n**{}** is new.\n\n{}\n",
                    pair.name,
                    picture("After", &pair.after)
                ),
            };
        }
        if !rest.is_empty() {
            let _ = write!(out, "\n{} more screens look different:\n\n", rest.len());
            for pair in rest.iter().take(10) {
                let _ = writeln!(out, "- {}", pair.name);
            }
        }
        out
    }

    /// How the pictures of the body reach the host, where only people who can see the project see them.
    pub fn upload(&self, is_gitlab: bool) -> Option<String> {
        let (shown, _) = chosen(&self.pairs);
        let files = shown
            .iter()
            .flat_map(|pair| pair.before.iter().chain([&pair.after]));
        let files: Vec<String> = files.map(|file| shell_word(file)).collect();
        if files.is_empty() {
            return None;
        }
        Some(if is_gitlab {
            format!(
                "the body holds pictures of this machine. Next step: upload them and put their addresses into the body file, with BODY as its name: for f in {}; do u=$(glab api projects/:fullpath/uploads --form \"file=@$f\" | sed -nE 's/.*\"url\": *\"([^\"]*)\".*/\\1/p'); [ -n \"$u\" ] && sed -i.old \"s|$f|$u|\" BODY; done",
                files.join(" ")
            )
        } else {
            format!(
                "the body holds pictures of this machine. Next step: open the request with these options too, and {ATTACH}: --attach {}. When gh says that an upload failed, give the same body and options to gh pr edit.",
                files.join(" --attach ")
            )
        })
    }

    /// What the body does not show though the branch has it.
    pub fn owed(&self, body: &str) -> Vec<Fault> {
        let (pictures, drawings) = request::shown_in(body);
        let mut faults = Vec::new();
        let mut fault = |text: String| faults.push(Fault { line: 1, text });
        let wanted = match self.pairs.iter().any(|pair| pair.before.is_some()) {
            _ if self.pairs.is_empty() => 0,
            true => 2,
            false => 1,
        };
        if pictures < wanted && !request::has_line(body, "Pictures") {
            fault(format!(
                "{} screens look different, first {}, and the body does not show them before and after. Next step: take the part `Before and after` from `hard-eng request write --base <branch>`, which has the pictures. Only when they can't be uploaded, say why in a line that starts with `Pictures:`.",
                self.pairs.len(),
                self.pairs.first().map_or("", |pair| &pair.name)
            ));
        }
        if request::has_line(body, "Flow") {
            return faults;
        }
        let drawn = self.drawn();
        let wanted: usize = drawn
            .iter()
            .map(|one| 1 + usize::from(one.1.is_some()))
            .sum();
        if drawings < wanted {
            fault("the plan draws how the way changes, and the body does not show it. Next step: take the part `How it works` from `hard-eng request write --base <branch>`, or say in a line that starts with `Flow:` why it is not shown.".into());
        } else if drawings == 0 && self.unsaid() {
            fault("neither the plan nor the body says how the way that something works changes. Next step: show a Mermaid drawing of the way before and one of the new way, or say in a line that starts with `Flow:` why it stays the same.".into());
        }
        faults
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_changed_screens_make_a_body_that_passes() {
        let pair = |at: usize| Pair {
            name: format!("/orders/{at} at 390 px"),
            route: format!("/orders/{at}"),
            before: None,
            after: format!("/looks/{at}.png").into(),
        };
        let shows = Shows {
            planned: Vec::new(),
            pairs: (0..12).map(pair).collect(),
        };
        let text = shows.text();
        assert_eq!(text.matches("![After]").count(), SHOWN);
        assert!(text.contains("8 more screens look different:\n\n- /orders/4 at 390 px\n"));
    }
}
