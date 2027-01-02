use crate::check;
use crate::decide;
use crate::decision::Decision;
use crate::git::shell_word;
use crate::gitlab;
use crate::help;
use crate::host::{self, Host, is_repo_name};
use crate::install::{self, old_version::FLAG as REPLACE_OLD};
use crate::jobs;
use crate::project::Project;
use crate::record::decimal;
use crate::stage_run::Owners;
use crate::tools::{self, Https};
use crate::verify;
use crate::work;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

pub(crate) const USAGE: &str = "usage: hard-eng --version | tools install [<name>] | tools path <name> | packages refresh [--base <commit>] [--root <dir>] | check --base <commit> [--root <dir>] [--records <dir>] | verify --base <commit> [--root <dir>] [--records <dir>] | faults --base <commit> [--root <dir>] | scripts --base <commit> [--root <dir>] | format --base <commit> [--root <dir>] | plan --base <commit> --file <criteria> --moment <moment> [--root <dir>] | jobs|units|impact --base <commit> [--root <dir>] | decide --repo <owner>/<name> --pr <number> [--root <dir>] [--wait <seconds>] [--gitlab <url>] [--proofs-from-ci] | merge --repo <owner>/<name> --pr <number> --method <method> [--root <dir>] [--wait <seconds>] [--gitlab <url>] [--proofs-from-ci] | review --base <commit> [--root <dir>] [--reply <file>] [--decline <point> --reason <text>] [--case <point> --test <file> --title <title> | --case <point> --reason <text>] | look --base <commit> [--root <dir>] [--approved <picture> ...] [--reply <file>] [--decline <point> --reason <text>] | read [<guide>|web|makers] [<words>] [--root <dir>] | install [--root <dir>] [--replace-old] | parts <job>";

/// Commands that the block for agents leaves out: `whole` and `setup` are for a whole project, `push` is for the Git
/// hook, `merge` names `delivered` itself, `rows` and `live` are for live data, a refusal names `eval`,
/// `tidy` runs after a merge, the plan check prints the line of `service`,
/// and the finding of a project with no local backend names `stack`.
/// `branch-rules` and `pipeline` are for a host, and the guard names `request write`.
/// The turn end names `learn` itself.
pub(crate) const WHOLE_USAGE: &str = "whole [--root <dir>] [--records <dir>] | setup [--root <dir>] [--records <dir>] | push [--root <dir>] <remote> <url> | delivered --repo <owner>/<name> --pr <number> [--root <dir>] [--wait <seconds>] | new [--root <dir>] [--name <repository>] [--owner <organization>] [--local] | branch-rules --repo <owner>/<name> [--base <branch>] [--gitlab <url>] | pipeline [--root <dir>] | request write|check --base <branch> [--file <body>] [--root <dir>] | request closes <pull request address> | rows --ids <file> --before <file> [--after <file>] | live --script <path> --reads | live --script <path> --rows <count> --backup <file> | eval --base <commit>|--feature <name> [--marks <file>] [--root <dir>] | tidy [--root <dir>] [--dry-run] | service --base <commit> --file <criteria> --row <id> [--root <dir>] | stack [--root <dir>] [--app <dir>] [--wait <seconds>] [--stop] [-- <program> [<word>]...] | learn [--root <dir>] | learn --cause <id> --assumed <text> --seen <text> --result <text> [--root <dir>] | learn --escaped --rule <job or rule> --file <path> --missed-by <job> --now-by <test file or rule> [--root <dir>]";

/// The usage of every command that an agent or a workflow calls.
pub fn usages() -> [&'static str; 14] {
    [
        USAGE,
        WHOLE_USAGE,
        crate::approval::USAGE,
        crate::apps::USAGE,
        crate::screen_run::USAGE,
        crate::stage_run::USAGE,
        crate::apple::USAGE,
        crate::screen_apps::USAGE,
        crate::old::USAGE,
        crate::pin::USAGE,
        crate::pin_arrive::USAGE,
        crate::version_only::USAGE,
        crate::versions::USAGE,
        crate::blocked_write::USAGE,
    ]
}

/// `typed` is the word that started the program.
pub fn run(typed: Option<&str>, args: &[String]) -> ExitCode {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    crate::start::began(typed, &words);
    crate::clean_run::recorded(|| command(args))
}

fn command(args: &[String]) -> ExitCode {
    crate::git::temp_dir();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    if let Some(ended) = install::pin::start_pinned(&words) {
        return ended;
    }
    match words.as_slice() {
        ["help" | "--help" | "-h"] => {
            println!("{}", help::list());
            ExitCode::SUCCESS
        }
        ["help", command] | [command, "--help" | "-h"] if help::is_command(command) => {
            println!("{}", help::of(command).unwrap_or_default());
            ExitCode::SUCCESS
        }
        ["--version"] => {
            println!("hard-eng {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["tools", "install"] => tools_install(None),
        ["tools", "install", name] => tools_install(Some(name)),
        ["packages", "refresh", rest @ ..] => crate::refresh::command(rest),
        ["tools", "path", name] => finish(tools_path(name)),
        ["check", rest @ ..] => {
            crate::clean_store::after(run_job_command("check", rest, true, Arc::clone, |asked| {
                let options = |root: &Path, base: &str, records, tools| work::Options {
                    root: root.to_owned(),
                    base: base.to_owned(),
                    records,
                    tools,
                };
                let records = asked.records.clone();
                let own = options(&asked.root, &asked.base, records, bun_tools(&asked.tools));
                let mut ledger = work::RunLedger::default();
                let writer = crate::origin::current()?;
                let is_here =
                    !crate::origin::is_hosted(&writer) && crate::git::may_know_origin(&own.root);
                // The two read different things, so the check does not get longer.
                let (ran, plan) = std::thread::scope(|scope| {
                    let plan = scope.spawn(|| match is_here {
                        true => crate::plan_owed::told_here(&own.root, &own.base),
                        false => Ok(Vec::new()),
                    });
                    let ran = check::run_checks(&own, writer, std::env::var_os("CI"), &mut ledger);
                    (ran, plan.join())
                });
                let mut summary = ran.or_else(|error| ledger.stopped(&own, error))?;
                let plan = plan
                    .map_err(|_| work::CheckError("the reader of the plan stopped".into()))
                    .flatten()
                    .unwrap_or_else(|error| vec![format!("no plan is looked for: {error}")]);
                if ledger.asks_old {
                    summary = crate::old::checked(&own, summary, |root| {
                        let tools = verify::Tools {
                            store: None,
                            ..bun_tools(&asked.tools)
                        };
                        let records = asked.records.join(crate::record::WHOLE);
                        options(root, crate::git::EMPTY_TREE, records, tools)
                    })?;
                }
                let mut summary =
                    crate::plan_owed::with_refusal(summary, &asked.root, &asked.base)?;
                let before_end = summary.lines.len().saturating_sub(1);
                summary.lines.splice(before_end..before_end, plan);
                let summary = crate::pin_files::with_first_push(summary, &own.root, &own.base)?;
                let summary = crate::beside::told("check", &own.root, &own.base, summary)?;
                Ok(crate::codex::told(&own.root, summary))
            }))
        }
        ["verify", rest @ ..] => crate::clean_store::after(run_job_command(
            "verify",
            rest,
            true,
            bun_tools,
            |options| {
                let summary = verify::run(options)?;
                let summary = verify::with_gone_tests(summary, &options.root, &options.base)?;
                let summary = crate::beside::told("verify", &options.root, &options.base, summary)?;
                Ok(crate::codex::told(&options.root, summary))
            },
        )),
        ["faults", rest @ ..] => {
            run_job_command("faults", rest, false, bun_tools, crate::planted_run::report)
        }
        ["scripts", rest @ ..] => {
            run_job_command("scripts", rest, false, bun_tools, crate::own_scripts::run)
        }
        ["whole", rest @ ..] => {
            let words = [&["--base", crate::git::EMPTY_TREE], rest].concat();
            run_job_command("whole", &words, true, Arc::clone, |asked| {
                apart(asked, "whole", true, crate::whole::run)
            })
        }
        ["setup", rest @ ..] => {
            let words = [&["--base", crate::git::EMPTY_TREE], rest].concat();
            run_job_command("setup", &words, true, Arc::clone, |asked| {
                apart(asked, "setup", false, crate::setup::run)
            })
        }
        ["push", rest @ ..] => crate::push::command(rest),
        ["pipeline"] => crate::pipeline::command(Path::new(".")),
        ["pipeline", "--root", dir] => crate::pipeline::command(Path::new(dir)),
        ["pipeline", ..] => {
            eprintln!("usage: hard-eng {}", usage_of("pipeline"));
            ExitCode::from(2)
        }
        ["tidy", rest @ ..] => crate::tidy::command(rest),
        ["format", rest @ ..] => run_job_command("format", rest, false, bun_tools, check::format),
        ["plan", rest @ ..] => crate::stored_proof::command(rest, pinned_bun),
        ["service", rest @ ..] => crate::service_run::command(rest, pinned_bun),
        ["jobs", rest @ ..] => run_plan(rest, plan_jobs),
        ["units", rest @ ..] => run_plan(rest, plan_units),
        ["impact", rest @ ..] => run_plan(rest, crate::graph::impact),
        ["decide", rest @ ..] => run_decide(rest),
        ["merge", rest @ ..] => crate::merge::command(rest),
        ["delivered", rest @ ..] => crate::delivered::command(rest),
        ["new", rest @ ..] => crate::new_project::command(rest),
        ["branch-rules", rest @ ..] => crate::branch_rules::command(rest),
        ["old", rest @ ..] => crate::old::command(rest),
        ["pin", "move", rest @ ..] => crate::pin_arrive::command(rest),
        ["pin", rest @ ..] => crate::pin::command(rest, |root| {
            let args = JobArgs {
                root,
                base: crate::git::EMPTY_TREE.to_owned(),
                records: None,
            };
            prepare_job(args, bun_tools)
        }),
        ["version-only", rest @ ..] => crate::version_only::command(rest),
        ["versions", rest @ ..] => crate::versions::command(rest),
        ["learn", rest @ ..] => crate::learn_command::command(rest),
        ["apps", rest @ ..] => crate::apps::command(rest, pinned_bun),
        ["screen", rest @ ..] if crate::screen_apps::is_asked(rest) => {
            crate::screen_apps::command(rest, pinned_bun)
        }
        ["eval", rest @ ..] => crate::evals_run::command(rest),
        ["stack", rest @ ..] => crate::stack::command(rest),
        ["screen", rest @ ..] => crate::screen_run::command(rest),
        ["apple", rest @ ..] => crate::apple::command(rest, || {
            pinned_bun()?.path().map_err(|error| error.to_string())
        }),
        ["stage", crate::stage_passed::FLAG, rest @ ..] => crate::stage_passed::command(rest),
        ["stage", rest @ ..] => crate::stage_run::command(
            rest,
            connect,
            Owners {
                check: &check_keys,
                verify: &verify_keys,
            },
        ),
        ["request", rest @ ..] => crate::request::command(rest),
        ["review", rest @ ..] => crate::review_run::command(rest, pinned_bun),
        ["look", rest @ ..] => crate::look::command(rest),
        ["rows", rest @ ..] => crate::rows::command(rest),
        ["live", rest @ ..] => crate::live_run::command(rest),
        ["read", rest @ ..] => crate::guides::command(rest),
        ["ask" | "answers", ..] => crate::approval::command(&words),
        ["parts", job @ ..] => crate::design_find::command(job),
        ["hook", "fill-analyzer"] => crate::hook::fill(),
        ["hook", crate::versions::newest::JOB] => crate::versions::newest::fill(),
        ["hook"] => crate::hook::command(|root, base, found, branch| {
            let args = JobArgs {
                root,
                base,
                records: None,
            };
            let options = prepare_job(args, |installed| tools_for(installed, true))?;
            let mut ledger = crate::work::RunLedger::telling(found, branch);
            let writer = crate::origin::current().map_err(|error| error.to_string())?;
            check::run_checks(&options, writer, std::env::var_os("CI"), &mut ledger)
                .or_else(|error| ledger.stopped(&options, error))
                .map_err(|error| error.to_string())
        }),
        ["blocked", rest @ ..] => crate::blocked_write::command(
            rest,
            Owners {
                check: &check_keys,
                verify: &verify_keys_here,
            },
        ),
        ["install"] => run_install(None, false),
        ["install", REPLACE_OLD] => run_install(None, true),
        ["install", "--root", dir] => run_install(Some(dir), false),
        ["install", "--root", dir, REPLACE_OLD] | ["install", REPLACE_OLD, "--root", dir] => {
            run_install(Some(dir), true)
        }
        [] => {
            eprintln!("{}", help::list());
            ExitCode::from(2)
        }
        [command, ..] if help::is_command(command) => {
            eprintln!("usage: hard-eng {}", usage_of(command));
            ExitCode::from(2)
        }
        ["help", word, ..] | [word, ..] => {
            eprintln!("{}", help::unknown(word));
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

fn run_install(root: Option<&str>, replaces_old: bool) -> ExitCode {
    let command = match root {
        Some(dir) => format!("hard-eng install --root {}", shell_word(Path::new(dir))),
        None => "hard-eng install".into(),
    };
    if let Some(why) = root
        .is_none()
        .then(|| install::unnamed_below(Path::new(".")))
        .flatten()
    {
        eprintln!("hard-eng: {why}");
        return ExitCode::FAILURE;
    }
    match install::install(Path::new(root.unwrap_or(".")), &command, replaces_old) {
        Ok(outcome) => {
            println!("{outcome}");
            ExitCode::SUCCESS
        }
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

fn tools_install(only: Option<&str>) -> ExitCode {
    let done = tools::embedded_lock().and_then(|lock| {
        let data = tools::data_dir_from_env()?;
        let platform = current_platform()?;
        Ok(match only {
            Some(name) => vec![(
                name.to_owned(),
                tools::install(&lock, name, platform, &data, &Https),
            )],
            None => tools::install_all(&lock, platform, &data, &Https),
        })
    });
    let done = match done {
        Ok(done) => done,
        Err(error) => return finish(Err(error)),
    };
    let mut missing = Vec::new();
    let mut is_ready = true;
    for (name, done) in done {
        let done = match done {
            Ok(done) => done,
            Err(error) => {
                missing.push((name, error));
                continue;
            }
        };
        println!(
            "{name} {} {}: {}",
            done.version,
            if done.fresh {
                "installed"
            } else {
                "already installed"
            },
            crate::git::shown(&done.path)
        );
        if let Err(why) = crate::supply::prepare(&name, &done.path) {
            eprintln!("hard-eng: {name}: {why}");
            is_ready = false;
        }
    }
    if !missing.is_empty() {
        return finish(Err(tools::ToolsError::Missing(missing)));
    }
    if is_ready {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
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
}

/// The word after a flag. Another flag is no value.
pub(crate) fn value_of<'a>(rest: &mut std::slice::Iter<'_, &'a str>) -> Option<&'a str> {
    rest.next()
        .copied()
        .filter(|value| !value.starts_with("--"))
}

pub(crate) fn flag_values<'a, const N: usize>(
    words: &[&'a str],
    command: &str,
    names: [&str; N],
    takes_any: fn(&str) -> bool,
) -> Result<[Option<&'a str>; N], String> {
    let mut found = [None; N];
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let value = if takes_any(flag) {
            rest.next().copied()
        } else {
            value_of(&mut rest)
        };
        let value = value.ok_or_else(|| format!("{flag} has no value"))?;
        let mut slots = names.iter().zip(&mut found);
        let (_, slot) = slots
            .find(|(name, _)| *name == flag)
            .ok_or_else(|| format!("{flag} is not a flag of {command}"))?;
        if slot.replace(value).is_some() {
            return Err(format!("{flag} is given twice"));
        }
    }
    Ok(found)
}

fn parse_job_args(words: &[&str], allow_records: bool) -> Option<JobArgs> {
    let names = ["--root", "--base", "--records"];
    let [root, base, records] = flag_values(words, "", names, |_| false).ok()?;
    if records.is_some() && !allow_records {
        return None;
    }
    Some(JobArgs {
        root: PathBuf::from(root.unwrap_or(".")),
        base: base?.to_owned(),
        records: records.map(PathBuf::from),
    })
}

/// The forms of one command, in one line.
pub(crate) fn usage_of(command: &str) -> String {
    let forms = help::forms(command);
    if forms.is_empty() {
        return command.to_owned();
    }
    forms.join(" | ")
}

fn run_job_command<T>(
    command: &str,
    words: &[&str],
    allow_records: bool,
    resolve: fn(&Arc<Installed>) -> T,
    run: fn(&work::Options<T>) -> Result<work::Summary, work::CheckError>,
) -> ExitCode {
    const NOT_CHECKED: &str =
        "Nothing was checked, so fix the error above and run the same command again.";
    let Some(args) = parse_job_args(words, allow_records) else {
        eprintln!("usage: hard-eng {}", usage_of(command));
        if allow_records {
            eprintln!("{NOT_CHECKED}");
        }
        return ExitCode::from(2);
    };
    crate::clean_run::leftovers();
    if allow_records {
        crate::install::keep_push_hook(&args.root);
    }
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
            if allow_records {
                eprintln!("{NOT_CHECKED}");
            }
            if command == "check" && message.contains(crate::git::BY_VARIABLE) {
                eprintln!(
                    "The sandbox of an agent can set such a variable. Where the hooks are installed, the check at the end of a turn starts by itself outside of it, so the work does not stay unchecked."
                );
            }
            ExitCode::FAILURE
        }
    }
}

fn run_plan(
    words: &[&str],
    plan: fn(&std::path::Path, &str) -> Result<serde_json::Value, work::CheckError>,
) -> ExitCode {
    let Some(args) = parse_job_args(words, false) else {
        eprintln!("usage: hard-eng {}", usage_of("jobs"));
        return ExitCode::from(2);
    };
    match plan(&args.root, &args.base) {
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

fn plan_jobs(root: &std::path::Path, base: &str) -> Result<serde_json::Value, work::CheckError> {
    let pairs: Vec<serde_json::Value> = jobs::at(root, base)?
        .iter()
        .map(|item| serde_json::json!({ "workflow": jobs::WORKFLOW, "job": item.job }))
        .collect();
    Ok(serde_json::json!({ "jobs": pairs }))
}

fn plan_units(root: &std::path::Path, base: &str) -> Result<serde_json::Value, work::CheckError> {
    let loaded = work::load(root, base)?;
    let project =
        Project::read(&loaded.root).map_err(|error| work::CheckError(error.to_string()))?;
    let units: Vec<serde_json::Value> = project
        .units_for(&loaded.pick, &loaded.known_packages())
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
    fn path(&self, name: &str, proof: tools::Proof) -> Result<PathBuf, String> {
        proof
            .path(&self.lock, name, self.platform, &self.data)
            .map_err(|error| error.to_string())
    }

    fn pin(&self, name: &str) -> Result<String, String> {
        tools::pin(&self.lock, name, self.platform)
            .map(|pin| pin.content_sha256)
            .map_err(|error| error.to_string())
    }
}

fn bun_tools(installed: &Arc<Installed>) -> verify::Tools {
    tools_for(installed, false)
}

fn tools_for(installed: &Arc<Installed>, is_turn_end: bool) -> verify::Tools {
    let proof = tools::Proof::of(is_turn_end);
    let pinned = Arc::clone(installed);
    let resolved = Arc::clone(installed);
    verify::Tools {
        bun: work::Tool::pinned(
            move || resolved.path("bun", proof),
            move || pinned.pin("bun"),
        ),
        store: Some(crate::store::results(&installed.data)),
        is_turn_end,
    }
}

/// Its records have their own folder, because `check` writes the same names for the same files.
fn apart(
    asked: &work::Options<Arc<Installed>>,
    folder: &str,
    reuses: bool,
    run: fn(&check::Options) -> Result<work::Summary, work::CheckError>,
) -> Result<work::Summary, work::CheckError> {
    run(&work::Options {
        root: asked.root.clone(),
        base: asked.base.clone(),
        records: asked.records.join(folder),
        tools: verify::Tools {
            store: bun_tools(&asked.tools).store.filter(|_| reuses),
            ..bun_tools(&asked.tools)
        },
    })
}

fn installed() -> Result<Arc<Installed>, String> {
    Ok(Arc::new(Installed {
        lock: tools::embedded_lock().map_err(|error| error.to_string())?,
        data: tools::data_dir_from_env().map_err(|error| error.to_string())?,
        platform: current_platform().map_err(|error| error.to_string())?,
    }))
}

fn check_keys(project: &Path, base: &str) -> Result<check::Keys, String> {
    check::keys(project, base, &bun_tools(&installed()?).bun).map_err(|error| error.to_string())
}

fn verify_keys(
    project: &Path,
    base: &str,
    reports: &verify::Reports,
) -> Result<check::Keys, String> {
    verify::keys(&job_options(project, base)?, reports).map_err(|error| error.to_string())
}

/// The keys that `verify` writes where this command runs.
fn verify_keys_here(
    project: &Path,
    base: &str,
    reports: &verify::Reports,
) -> Result<check::Keys, String> {
    let writer = crate::origin::current().map_err(|error| error.to_string())?;
    let in_ci = crate::origin::in_ci(&writer, std::env::var_os("CI"));
    let options = job_options(project, base)?;
    verify::keys_of(&options, reports, in_ci).map_err(|error| error.to_string())
}

fn pinned_bun() -> Result<work::Tool, String> {
    Ok(bun_tools(&installed()?).bun)
}

/// The options that `check` and `verify` take for a project when the person names no folder.
pub(crate) fn job_options(root: &Path, base: &str) -> Result<check::Options, String> {
    let args = JobArgs {
        root: root.to_owned(),
        base: base.to_owned(),
        records: None,
    };
    prepare_job(args, bun_tools)
}

fn prepare_job<T>(
    args: JobArgs,
    resolve: fn(&Arc<Installed>) -> T,
) -> Result<work::Options<T>, String> {
    let installed = installed()?;
    let own = || work::own_records(&installed.data, &args.root);
    Ok(work::Options {
        tools: resolve(&installed),
        records: args.records.unwrap_or_else(own),
        root: args.root,
        base: crate::git::before_first_push(&args.base).to_owned(),
    })
}

pub(crate) fn parse_decide(words: &[&str], command: &str) -> Result<decide::Config, String> {
    parse_named(
        words,
        command,
        is_repo_name,
        "--repo must be <owner>/<name>",
    )
}

fn parse_named(
    words: &[&str],
    command: &str,
    is_name: fn(&str) -> bool,
    name_form: &str,
) -> Result<decide::Config, String> {
    let names = ["--repo", "--pr", "--root", "--wait"];
    let [repo, pull, root, wait] = flag_values(words, command, names, |_| false)?;
    let number = |flag: &str, text: &str| {
        decimal(text).ok_or_else(|| {
            format!("{flag} is {text:?}, and only a whole number in plain decimal spelling is understood (no sign, no leading zero)")
        })
    };
    let repo = repo.filter(|name| is_name(name)).ok_or(name_form)?;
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
        proofs_from_ci: false,
    })
}

pub(crate) const PROOFS_FROM_CI: &str = "--proofs-from-ci";

/// Takes a flag with no value out of the words. The value of another flag is left where it is.
pub(crate) fn take_switch<'a>(
    words: &[&'a str],
    name: &str,
) -> Result<(bool, Vec<&'a str>), String> {
    let mut is_given = false;
    let mut rest = Vec::new();
    let mut words = words.iter();
    while let Some(&word) = words.next() {
        if word != name {
            rest.push(word);
            rest.extend(words.next());
        } else if std::mem::replace(&mut is_given, true) {
            return Err(format!("{name} is given twice"));
        }
    }
    Ok((is_given, rest))
}

pub(crate) struct Access {
    pub(crate) api: String,
    pub(crate) loopback: bool,
    pub(crate) token: String,
}

pub(crate) fn access(rights: &str) -> Result<Access, String> {
    let token = std::env::var("GITHUB_TOKEN")
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("GITHUB_TOKEN is not set. Next step: set it to a token that can {rights} of the repository (a GitHub Actions job has one: pass secrets.GITHUB_TOKEN)."))?;
    let in_actions = std::env::var("GITHUB_ACTIONS").is_ok_and(|value| value == "true");
    let given = std::env::var("GITHUB_API_URL").ok();
    let (api, loopback) =
        host::api_address(in_actions, given.as_deref()).map_err(|error| error.to_string())?;
    Ok(Access {
        api,
        loopback,
        token,
    })
}

fn connect() -> Result<Host, String> {
    let Access {
        api,
        loopback,
        token,
    } = access("read pull requests, actions, checks and statuses")?;
    Ok(Host::new(api, loopback, token))
}

/// `--gitlab` is the only way to name GitLab: a token would follow a host taken from a remote.
pub(crate) fn parse_witnessed(
    words: &[&str],
    command: &str,
) -> Result<(decide::Config, Option<gitlab::Address>), String> {
    let (proofs_from_ci, words) = take_switch(words, PROOFS_FROM_CI)?;
    parse_switched(&words, command, proofs_from_ci)
}

/// The same for words from which the switch is taken.
pub(crate) fn parse_switched(
    words: &[&str],
    command: &str,
    proofs_from_ci: bool,
) -> Result<(decide::Config, Option<gitlab::Address>), String> {
    let mut address = None;
    let mut rest = Vec::new();
    for pair in words.chunks(2) {
        match *pair {
            ["--gitlab", url] => {
                if address.replace(gitlab::address(url)?).is_some() {
                    return Err("--gitlab is given twice".into());
                }
            }
            ["--gitlab"] => return Err("--gitlab has no value".into()),
            _ => rest.extend_from_slice(pair),
        }
    }
    if proofs_from_ci && address.is_some() {
        return Err(format!(
            "{PROOFS_FROM_CI} is for GitHub only. Leave it out with --gitlab."
        ));
    }
    let mut config = match address {
        None => parse_decide(&rest, command),
        Some(_) => parse_named(
            &rest,
            command,
            gitlab::is_project_path,
            "--repo must be <group>/<project>, with any subgroups between them",
        ),
    }?;
    config.proofs_from_ci = proofs_from_ci;
    Ok((config, address))
}

fn witness(address: Option<gitlab::Address>) -> Result<Box<dyn decide::Witness>, String> {
    let Some(address) = address else {
        return Ok(Box::new(connect()?));
    };
    Ok(Box::new(gitlab_host(address, "read_api")?))
}

pub(crate) fn gitlab_host(address: gitlab::Address, scope: &str) -> Result<gitlab::Gitlab, String> {
    let token = std::env::var("GITLAB_TOKEN")
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("GITLAB_TOKEN is not set. Next step: set it to a token with the scope {scope} that may see the project; CI_JOB_TOKEN is not enough."))?;
    gitlab::Gitlab::new(address, token).map_err(|error| error.to_string())
}

fn run_decide(words: &[&str]) -> ExitCode {
    let (config, address) = match parse_witnessed(words, "decide") {
        Ok(parsed) => parsed,
        Err(problem) => {
            eprintln!(
                "hard-eng: {problem}\nusage: hard-eng {}",
                usage_of("decide")
            );
            return ExitCode::from(2);
        }
    };
    let request = if address.is_some() {
        "merge request"
    } else {
        "pull request"
    };
    let outcome = witness(address)
        .and_then(|host| decide::run(&config, host.as_ref()).map_err(|error| error.to_string()));
    match outcome {
        Ok(outcome) => match outcome.decision {
            Decision::Allow => {
                println!(
                    "hard-eng decide: allow {request} {} of {} at {} ({} jobs: {}). {} {}{}",
                    config.pull,
                    config.repo,
                    outcome.head,
                    outcome.jobs.len(),
                    outcome.jobs.join(", "),
                    outcome.settled.review,
                    outcome.settled.proof_line(),
                    outcome.settled.eval
                );
                ExitCode::SUCCESS
            }
            Decision::NothingExpected => {
                println!(
                    "hard-eng decide: no check job is expected for these paths ({request} {} of {} at {}); this is not a pass of any check",
                    config.pull, config.repo, outcome.head
                );
                ExitCode::SUCCESS
            }
            Decision::Refuse(refusals) => {
                for refusal in &refusals {
                    eprintln!("{refusal}");
                }
                eprintln!(
                    "hard-eng decide: refuse {request} {} of {}",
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
