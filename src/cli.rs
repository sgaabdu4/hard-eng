use crate::check;
use crate::decide;
use crate::decision::Decision;
use crate::host::{self, Host, is_repo_name};
use crate::jobs;
use crate::project::Project;
use crate::record::decimal;
use crate::tools::{self, Https};
use crate::verify;
use crate::work;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

const USAGE: &str = "usage: hard-eng --version | tools install | tools path <name> | check --base <commit> [--root <dir>] [--records <dir>] | verify --base <commit> [--root <dir>] [--records <dir>] [--store <dir>] | format --base <commit> [--root <dir>] | jobs|units --base <commit> [--root <dir>] | decide --repo <owner>/<name> --pr <number> [--root <dir>] [--wait <seconds>]";

pub fn run(args: &[String]) -> ExitCode {
    crate::git::temp_dir();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["--version"] => {
            println!("hard-eng {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["tools", "install"] => finish(tools_install()),
        ["tools", "path", name] => finish(tools_path(name)),
        ["check", rest @ ..] => run_job_command(rest, CHECK_FLAGS, check_tools, check::run),
        ["verify", rest @ ..] => run_job_command(rest, VERIFY_FLAGS, verify_tools, verify::run),
        ["format", rest @ ..] => run_job_command(rest, FORMAT_FLAGS, format_tools, check::format),
        ["jobs", rest @ ..] => run_plan(rest, plan_jobs),
        ["units", rest @ ..] => run_plan(rest, plan_units),
        ["decide", rest @ ..] => run_decide(rest),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn finish(result: Result<(), tools::ToolsError>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("hard-eng: {error}");
            ExitCode::FAILURE
        }
    }
}

fn current_platform() -> Result<&'static str, tools::ToolsError> {
    tools::platform().ok_or_else(|| tools::ToolsError::NoPlatform {
        tool: "every tool".into(),
        platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
    })
}

fn tools_install() -> Result<(), tools::ToolsError> {
    let lock = tools::embedded_lock()?;
    let data = tools::data_dir_from_env()?;
    for (name, done) in tools::install_all(&lock, current_platform()?, &data, &Https)? {
        let state = if done.fresh {
            "installed"
        } else {
            "already installed"
        };
        println!(
            "{name} {} {state}: {}",
            done.version,
            crate::git::shown(&done.path)
        );
    }
    Ok(())
}

fn tools_path(name: &str) -> Result<(), tools::ToolsError> {
    let lock = tools::embedded_lock()?;
    let data = tools::data_dir_from_env()?;
    let path = tools::binary_path(&lock, name, current_platform()?, &data)?;
    println!("{}", crate::git::shown(&path));
    Ok(())
}

struct JobArgs {
    root: PathBuf,
    base: String,
    records: Option<PathBuf>,
    store: Option<PathBuf>,
}

#[derive(Clone, Copy)]
struct Flags {
    records: bool,
    store: bool,
}

const FORMAT_FLAGS: Flags = Flags {
    records: false,
    store: false,
};
const CHECK_FLAGS: Flags = Flags {
    records: true,
    store: false,
};
const VERIFY_FLAGS: Flags = Flags {
    records: true,
    store: true,
};

fn parse_job_args(words: &[&str], flags: Flags) -> Option<JobArgs> {
    let mut root = None;
    let mut base = None;
    let mut records = None;
    let mut store = None;
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let value = rest.next()?;
        let slot = match *flag {
            "--root" => &mut root,
            "--base" => &mut base,
            "--records" if flags.records => &mut records,
            "--store" if flags.store => &mut store,
            _ => return None,
        };
        if slot.replace((*value).to_owned()).is_some() {
            return None;
        }
    }
    Some(JobArgs {
        root: PathBuf::from(root.unwrap_or_else(|| ".".into())),
        base: base?,
        records: records.map(PathBuf::from),
        store: store.map(PathBuf::from),
    })
}

fn run_job_command<T>(
    words: &[&str],
    flags: Flags,
    resolve: fn(&Rc<Installed>, &JobArgs) -> T,
    run: fn(&work::Options<T>) -> Result<work::Summary, work::CheckError>,
) -> ExitCode {
    let Some(args) = parse_job_args(words, flags) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match prepare_job(args, resolve)
        .and_then(|options| run(&options).map_err(|error| error.to_string()))
    {
        Ok(summary) => {
            for line in &summary.lines {
                if summary.passed {
                    println!("{line}");
                } else {
                    eprintln!("{line}");
                }
            }
            if summary.passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(message) => {
            eprintln!("hard-eng: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run_plan(
    words: &[&str],
    plan: fn(&work::Loaded) -> Result<serde_json::Value, work::CheckError>,
) -> ExitCode {
    let Some(args) = parse_job_args(words, FORMAT_FLAGS) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match work::load(&args.root, &args.base).and_then(|loaded| plan(&loaded)) {
        Ok(value) => {
            println!("{value}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("hard-eng: {error}");
            ExitCode::FAILURE
        }
    }
}

fn plan_jobs(loaded: &work::Loaded) -> Result<serde_json::Value, work::CheckError> {
    let pairs: Vec<serde_json::Value> = jobs::expected(loaded)?
        .iter()
        .map(|item| serde_json::json!({ "workflow": item.workflow, "job": item.job }))
        .collect();
    Ok(serde_json::json!({ "jobs": pairs }))
}

fn plan_units(loaded: &work::Loaded) -> Result<serde_json::Value, work::CheckError> {
    let project =
        Project::read(&loaded.root).map_err(|error| work::CheckError(error.to_string()))?;
    let units: Vec<serde_json::Value> = project
        .units_for(&loaded.pick)
        .iter()
        .map(|unit| serde_json::json!({ "name": unit.name, "path": unit.path }))
        .collect();
    Ok(serde_json::json!({ "units": units }))
}

struct Installed {
    lock: tools::Lock,
    data: PathBuf,
    platform: &'static str,
}

impl Installed {
    fn path(&self, name: &str) -> Result<PathBuf, String> {
        tools::binary_path(&self.lock, name, self.platform, &self.data)
            .map_err(|error| error.to_string())
    }

    fn pin(&self, name: &str) -> Result<String, String> {
        tools::pin(&self.lock, name, self.platform)
            .map(|pin| pin.content_sha256)
            .map_err(|error| error.to_string())
    }
}

fn tool(installed: &Rc<Installed>, name: &'static str) -> work::Tool {
    let installed = Rc::clone(installed);
    work::Tool::lazy(move || installed.path(name))
}

fn check_tools(installed: &Rc<Installed>, _: &JobArgs) -> check::Tools {
    check::Tools {
        oxlint: tool(installed, "oxlint"),
        oxfmt: tool(installed, "oxfmt"),
        tsc: tool(installed, "typescript"),
    }
}

fn format_tools(installed: &Rc<Installed>, _: &JobArgs) -> check::FormatTools {
    check::FormatTools {
        oxfmt: tool(installed, "oxfmt"),
    }
}

fn verify_tools(installed: &Rc<Installed>, args: &JobArgs) -> verify::Tools {
    let pinned = Rc::clone(installed);
    let resolved = Rc::clone(installed);
    verify::Tools {
        bun: work::Tool::pinned(move || resolved.path("bun"), move || pinned.pin("bun")),
        store: Some(
            args.store
                .clone()
                .unwrap_or_else(|| installed.data.join("store")),
        ),
    }
}

fn prepare_job<T>(
    args: JobArgs,
    resolve: fn(&Rc<Installed>, &JobArgs) -> T,
) -> Result<work::Options<T>, String> {
    let installed = Rc::new(Installed {
        lock: tools::embedded_lock().map_err(|error| error.to_string())?,
        data: tools::data_dir_from_env().map_err(|error| error.to_string())?,
        platform: current_platform().map_err(|error| error.to_string())?,
    });
    Ok(work::Options {
        tools: resolve(&installed, &args),
        root: args.root,
        base: args.base,
        records: args
            .records
            .unwrap_or_else(|| installed.data.join("records")),
    })
}

fn parse_decide(words: &[&str]) -> Result<decide::Config, String> {
    let mut repo = None;
    let mut pull = None;
    let mut root = None;
    let mut wait = None;
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let value = *rest.next().ok_or_else(|| format!("{flag} has no value"))?;
        let slot = match *flag {
            "--repo" => &mut repo,
            "--pr" => &mut pull,
            "--root" => &mut root,
            "--wait" => &mut wait,
            other => return Err(format!("{other} is not a flag of decide")),
        };
        if slot.replace(value).is_some() {
            return Err(format!("{flag} is given twice"));
        }
    }
    let number = |flag: &str, text: &str| {
        decimal(text).ok_or_else(|| {
            format!("{flag} is {text:?}, and only a whole number in plain decimal spelling is understood (no sign, no leading zero)")
        })
    };
    let repo = repo
        .filter(|name| is_repo_name(name))
        .ok_or("--repo must be <owner>/<name>")?;
    let pull = number("--pr", pull.ok_or("--pr is required")?)?;
    if pull == 0 {
        return Err("--pr must be 1 or more".into());
    }
    Ok(decide::Config {
        repo: repo.to_owned(),
        pull,
        root: PathBuf::from(root.unwrap_or(".")),
        wait: Duration::from_secs(wait.map_or(Ok(0), |text| number("--wait", text))?),
        step: Duration::from_secs(10),
    })
}

fn connect() -> Result<Host, String> {
    let token = std::env::var("GITHUB_TOKEN")
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or("GITHUB_TOKEN is not set. Next step: set it to a token that can read pull requests and actions of the repository (a GitHub Actions job has one: pass secrets.GITHUB_TOKEN).")?;
    let in_actions = std::env::var("GITHUB_ACTIONS").is_ok_and(|value| value == "true");
    let given = std::env::var("GITHUB_API_URL").ok();
    let (api, loopback) =
        host::api_address(in_actions, given.as_deref()).map_err(|error| error.to_string())?;
    Ok(Host::new(api, loopback, token))
}

fn run_decide(words: &[&str]) -> ExitCode {
    let config = match parse_decide(words) {
        Ok(config) => config,
        Err(problem) => {
            eprintln!("hard-eng: {problem}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let outcome =
        connect().and_then(|host| decide::run(&config, &host).map_err(|error| error.to_string()));
    match outcome {
        Ok(outcome) => match outcome.decision {
            Decision::Allow => {
                println!(
                    "hard-eng decide: allow pull request {} of {} at {} ({} jobs: {})",
                    config.pull,
                    config.repo,
                    outcome.head,
                    outcome.jobs.len(),
                    outcome.jobs.join(", ")
                );
                ExitCode::SUCCESS
            }
            Decision::NothingExpected => {
                println!(
                    "hard-eng decide: no check job is expected for these paths (pull request {} of {} at {}); this is not a pass of any check",
                    config.pull, config.repo, outcome.head
                );
                ExitCode::SUCCESS
            }
            Decision::Refuse(refusals) => {
                for refusal in &refusals {
                    eprintln!("{refusal}");
                }
                eprintln!(
                    "hard-eng decide: refuse pull request {} of {}",
                    config.pull, config.repo
                );
                ExitCode::FAILURE
            }
        },
        Err(message) => {
            eprintln!("hard-eng: {message}");
            ExitCode::FAILURE
        }
    }
}
