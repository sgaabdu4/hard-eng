use super::live::writes;
use super::options::{Argument, Form, is_on, scan};
use super::shell::{RUN_TIME, Word};
use super::{Refusal, program};

struct Tool {
    names: &'static [&'static str],
    values: &'static str,
    long: &'static [&'static str],
    /// Subcommand words, then options that have to stand with them; `@` words look at a value.
    acts: &'static [&'static str],
}

const TOOLS: [Tool; 12] = [
    Tool {
        names: &["supabase"],
        values: "po",
        long: &[
            "workdir",
            "project-ref",
            "password",
            "db-url",
            "profile",
            "output",
        ],
        acts: &[
            "db push",
            "db reset --linked",
            "db reset --remote",
            "functions deploy",
            "migration up --linked",
            "migration up --db-url",
            "secrets set",
        ],
    },
    Tool {
        names: &["vercel", "vc"],
        values: "tSAQTebm",
        long: &[
            "token",
            "scope",
            "local-config",
            "global-config",
            "cwd",
            "team",
            "env",
            "build-env",
            "meta",
            "target",
            "project",
            "environment",
        ],
        acts: &[
            "--prod",
            "--target=production",
            "deploy --prod",
            "deploy --target=production",
            "promote",
            "env add @production",
            "env rm @production",
            "env remove @production",
            "env update @production",
        ],
    },
    Tool {
        names: &["netlify", "netlify-cli", "ntl"],
        values: "dfms",
        long: &[
            "dir",
            "functions",
            "message",
            "site",
            "auth",
            "filter",
            "alias",
            "context",
        ],
        acts: &["deploy --prod", "deploy -p", "deploy --prod-if-unlocked"],
    },
    Tool {
        names: &["firebase", "firebase-tools"],
        values: "Ppm",
        long: &[
            "project", "account", "config", "only", "except", "public", "message",
        ],
        acts: &[
            "deploy",
            "firestore:delete",
            "database:remove",
            "database:set",
            "database:update",
        ],
    },
    Tool {
        names: &["wrangler"],
        values: "ce",
        long: &["config", "env", "cwd", "env-file", "command", "file"],
        acts: &[
            "deploy",
            "publish",
            "pages deploy",
            "d1 execute --remote @writes",
            "d1 migrations apply --remote",
        ],
    },
    Tool {
        names: &["fly", "flyctl"],
        values: "act",
        long: &["app", "config", "access-token"],
        acts: &["deploy"],
    },
    Tool {
        names: &["eas", "eas-cli"],
        values: "pe",
        long: &["platform", "profile"],
        acts: &["submit"],
    },
    Tool {
        names: &["fastlane"],
        values: "",
        long: &["env"],
        acts: &[
            "deploy",
            "release",
            "ios deploy",
            "ios release",
            "android deploy",
            "android release",
        ],
    },
    Tool {
        names: &["terraform", "tofu"],
        values: "",
        long: &[],
        acts: &["apply", "destroy"],
    },
    Tool {
        names: &["kubectl"],
        values: "nfslok",
        long: &[
            "context",
            "namespace",
            "cluster",
            "user",
            "kubeconfig",
            "server",
            "filename",
            "selector",
            "output",
            "kustomize",
            "token",
            "as",
        ],
        acts: &["apply @prod", "delete @prod"],
    },
    Tool {
        names: &["gh"],
        values: "R",
        long: &["repo"],
        acts: &[
            "secret set",
            "secret delete",
            "secret remove",
            "variable delete",
            "variable remove",
            "release delete",
        ],
    },
    Tool {
        names: &["glab"],
        values: "Rgs",
        long: &["repo", "group", "scope"],
        acts: &[
            "variable set",
            "variable update",
            "variable delete",
            "variable remove",
            "release delete",
        ],
    },
];

/// Words with which these tools change nothing outside this machine.
const LOCAL: [&str; 6] = ["--dry-run", "--help", "-help", "-h", "--local", "--stack"];

/// Refuses a deploy, or a change of production settings, from this machine.
pub(super) fn judge(first: &str, words: &[Word]) -> Option<Refusal> {
    let (name, words) = started(first, words)?;
    let tool = TOOLS.iter().find(|tool| tool.names.contains(&&*name))?;
    let is_local = |word: &Word| {
        let (option, value) = word.text.split_once('=').unwrap_or((&word.text, "true"));
        LOCAL.contains(&option) && (is_on(value) || ["client", "server"].contains(&value))
            || word.text.contains("localhost")
            || word.text.contains("127.0.0.1")
    };
    if words.iter().any(is_local) {
        return None;
    }
    let form = Form {
        values: tool.values,
        long: tool.long,
        ..Form::default()
    };
    let (arguments, _) = scan(words, form, false);
    let act = tool.acts.iter().find(|act| is_act(act, &arguments))?;
    let act = act.split(" @").next().unwrap_or(act);
    if ["gh", "glab"].contains(&&*name) && !act.ends_with("set") && !act.ends_with("update") {
        return Some(Refusal::Named(format!(
            "`{name} {act}` deletes something on the host for good. Leave it to the person: say what and why."
        )));
    }
    Some(Refusal::Named(format!(
        "`{name} {act}` changes what runs outside this machine. A deploy goes through the workflow of the project. When the person asked for this very command, they run it themselves."
    )))
}

fn is_act(act: &str, arguments: &[Argument]) -> bool {
    let is_word = |word: &&str| !word.starts_with(['-', '@']);
    let operands = || {
        arguments.iter().filter_map(|argument| match argument {
            Argument::Operand(word) => Some(&*word.text),
            _ => None,
        })
    };
    let words: Vec<&str> = act.split(' ').filter(is_word).collect();
    let starts = if words.is_empty() {
        operands()
            .next()
            .is_none_or(|word| word == "." || word.contains('/'))
    } else {
        operands().take(words.len()).eq(words.iter().copied())
    };
    let has = |asked: &str| {
        arguments.iter().any(|argument| match (argument, asked) {
            (Argument::Operand(word), "@production") => word.text == "production",
            (Argument::Value(name, value), "@production") => {
                name == "--environment" && value.text.split(',').any(|one| one == "production")
            }
            (Argument::Value(name, value), "@prod") => {
                ["-n", "--namespace", "--context", "--cluster"].contains(&&**name)
                    && names_production(&value.text)
            }
            (Argument::Value(name, value), "@writes") => {
                name == "--file"
                    || name == "--command" && (writes(&value.text) || value.text.contains(RUN_TIME))
            }
            (Argument::Flag(name), _) => name == asked,
            (Argument::Value(name, value), _) => match asked.split_once('=') {
                Some((option, one)) => name == option && value.text == one,
                None => name == asked && value.text != "false",
            },
            _ => false,
        })
    };
    starts && act.split(' ').filter(|word| !is_word(word)).all(has)
}

pub(super) fn names_production(value: &str) -> bool {
    let parts = || value.split(|c: char| !c.is_ascii_alphabetic());
    let has = |names: &[&str]| {
        parts().any(|part| names.iter().any(|name| part.eq_ignore_ascii_case(name)))
    };
    has(&["prod", "production", "prd", "live"]) && !has(&["non", "pre", "preview", "previews"])
}

/// The tool that a package runner starts, or the program itself.
pub(super) fn started<'w>(first: &str, words: &'w [Word]) -> Option<(String, &'w [Word])> {
    let form = Form {
        values: if first.starts_with("np") {
            "pcwC"
        } else {
            "pcFC"
        },
        long: &[
            "package",
            "call",
            "filter",
            "dir",
            "cwd",
            "prefix",
            "workspace",
        ],
        ..Form::default()
    };
    let mut starts = match first {
        "npx" | "bunx" | "pnpx" | "pnpm" | "yarn" | "bun" => true,
        "npm" | "bundle" => false,
        _ => return Some((first.to_owned(), words)),
    };
    let mut words = words;
    loop {
        let (_, at) = scan(words, form, true);
        let (next, rest) = words.get(at..)?.split_first()?;
        words = match (first, &*next.text) {
            ("npm" | "pnpm" | "yarn" | "bun" | "bundle", "dlx" | "exec" | "x") => rest,
            ("yarn" | "bun", "run") => rest,
            ("yarn", "workspace") => rest.get(1..)?,
            _ if starts => {
                let name = program(&next.text).split('@').next().unwrap_or_default();
                let is_mark = |word: &Word| first == "npm" && word.text == "--";
                let is_marked = rest.first().is_some_and(is_mark);
                return Some((name.to_owned(), rest.get(usize::from(is_marked)..)?));
            }
            _ => return None,
        };
        starts = true;
    }
}
