use crate::check;
use crate::decide;
use crate::decision::Decision;
use crate::host::{self, Host};
use crate::jobs;
use crate::project::Project;
use crate::tools::{self, Https};
use crate::verify;
use crate::work;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage: hard-eng --version | tools install | tools path <name> | check|verify --base <commit> [--root <dir>] [--records <dir>] | jobs|units --base <commit> [--root <dir>] | decide --repo <owner>/<name> --pr <number> [--root <dir>] [--wait <seconds>]";

pub fn run(args: &[String]) -> ExitCode {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["--version"] => {
            println!("hard-eng {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["tools", "install"] => finish(tools_install()),
        ["tools", "path", name] => finish(tools_path(name)),
        ["check", rest @ ..] => run_job_command(rest, check_tools, check::run),
        ["verify", rest @ ..] => run_job_command(rest, verify_tools, verify::run),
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
        println!("{name} {} {state}: {}", done.version, done.path.display());
    }
    Ok(())
}

fn tools_path(name: &str) -> Result<(), tools::ToolsError> {
    let lock = tools::embedded_lock()?;
    let data = tools::data_dir_from_env()?;
    let path = tools::binary_path(&lock, name, current_platform()?, &data)?;
    println!("{}", path.display());
    Ok(())
}

struct JobArgs {
    root: PathBuf,
    base: String,
    records: Option<PathBuf>,
}

fn parse_job_args(words: &[&str], with_records: bool) -> Option<JobArgs> {
    let mut root = None;
    let mut base = None;
    let mut records = None;
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let value = rest.next()?;
        let slot = match *flag {
            "--root" => &mut root,
            "--base" => &mut base,
            "--records" if with_records => &mut records,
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
    })
}

fn run_job_command<T>(
    words: &[&str],
    resolve: fn(&Installed) -> Result<T, String>,
    run: fn(&work::Options<T>) -> Result<work::Summary, work::CheckError>,
) -> ExitCode {
    let Some(args) = parse_job_args(words, true) else {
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
    let Some(args) = parse_job_args(words, false) else {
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
}

fn check_tools(installed: &Installed) -> Result<check::Tools, String> {
    Ok(check::Tools {
        oxlint: installed.path("oxlint")?,
        oxfmt: installed.path("oxfmt")?,
        tsc: installed.path("typescript")?,
    })
}

fn verify_tools(installed: &Installed) -> Result<verify::Tools, String> {
    Ok(verify::Tools {
        bun: installed.path("bun").map_err(|error| {
            format!("{error} Then run bun install --frozen-lockfile in the project.")
        })?,
    })
}

fn prepare_job<T>(
    args: JobArgs,
    resolve: fn(&Installed) -> Result<T, String>,
) -> Result<work::Options<T>, String> {
    let installed = Installed {
        lock: tools::embedded_lock().map_err(|error| error.to_string())?,
        data: tools::data_dir_from_env().map_err(|error| error.to_string())?,
        platform: current_platform().map_err(|error| error.to_string())?,
    };
    Ok(work::Options {
        root: args.root,
        base: args.base,
        records: args
            .records
            .unwrap_or_else(|| installed.data.join("records")),
        tools: resolve(&installed)?,
    })
}

fn parse_decide(words: &[&str]) -> Option<decide::Config> {
    let mut repo = None;
    let mut pull = None;
    let mut root = None;
    let mut wait = None;
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let value = *rest.next()?;
        let taken = match *flag {
            "--repo" => repo.replace(value.to_owned()).is_some(),
            "--pr" => pull.replace(value.to_owned()).is_some(),
            "--root" => root.replace(value.to_owned()).is_some(),
            "--wait" => wait.replace(value.to_owned()).is_some(),
            _ => return None,
        };
        if taken {
            return None;
        }
    }
    let repo = repo.filter(|name| is_repo_name(name))?;
    Some(decide::Config {
        repo,
        pull: pull?.parse().ok().filter(|number| *number > 0)?,
        root: PathBuf::from(root.unwrap_or_else(|| ".".into())),
        wait: Duration::from_secs(wait.map_or(Some(0), |text| text.parse().ok())?),
        step: Duration::from_secs(10),
    })
}

fn is_repo_name(name: &str) -> bool {
    let part = |text: &str| {
        !text.is_empty()
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    };
    name.split_once('/')
        .is_some_and(|(owner, repo)| part(owner) && part(repo))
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
    let Some(config) = parse_decide(words) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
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
