use super::options::{Argument, Form, scan};
use super::shell::Word;
use super::{Refusal, program};

struct Tool {
    names: &'static [&'static str],
    values: &'static str,
    long: &'static [&'static str],
    /// Subcommand words, then options that have to stand with them; `@` words look at a value.
    acts: &'static [&'static str],
}

const TOOLS: [Tool; 11] = [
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
            "env pull @production",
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
        acts: &["deploy"],
    },
    Tool {
        names: &["wrangler"],
        values: "ce",
        long: &["config", "env", "cwd", "env-file"],
        acts: &["deploy", "publish"],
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
        acts: &["secret set"],
    },
];

/// Words with which these tools change nothing outside this machine.
const LOCAL: [&str; 6] = ["--dry-run", "--help", "-help", "-h", "--local", "--stack"];

/// Refuses a deploy, or a change of production settings, from this machine.
pub(super) fn judge(first: &str, words: &[Word]) -> Option<Refusal> {
    let (name, words) = started(first, words)?;
    let tool = TOOLS.iter().find(|tool| tool.names.contains(&&*name))?;
    let is_local = |word: &Word| {
        let (option, value) = word.text.split_once('=').unwrap_or((&word.text, ""));
        LOCAL.contains(&option) && !["none", "false"].contains(&value)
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
        operands().next().is_none()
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

fn names_production(value: &str) -> bool {
    value.split(|c: char| !c.is_ascii_alphabetic()).any(|part| {
        ["prod", "production"]
            .iter()
            .any(|name| part.eq_ignore_ascii_case(name))
    })
}

/// The tool that a package runner starts, or the program itself.
fn started<'w>(first: &str, words: &'w [Word]) -> Option<(String, &'w [Word])> {
    let form = Form {
        values: "pcFC",
        long: &["package", "call", "filter", "dir", "cwd", "prefix"],
        ..Form::default()
    };
    let after = |words: &'w [Word]| {
        let (_, at) = scan(words, form, true);
        let (first, rest) = words.get(at..)?.split_first()?;
        Some((first, rest))
    };
    let found = match first {
        "npx" | "bunx" | "pnpx" => after(words)?,
        "npm" | "pnpm" | "yarn" | "bun" | "bundle" => {
            let (next, rest) = after(words)?;
            match &*next.text {
                "dlx" | "exec" | "x" => after(rest)?,
                _ if ["pnpm", "yarn"].contains(&first) => (next, rest),
                _ => return None,
            }
        }
        _ => return Some((first.to_owned(), words)),
    };
    let name = program(&found.0.text);
    let name = name.split('@').next().unwrap_or(name);
    Some((name.to_owned(), found.1))
}
