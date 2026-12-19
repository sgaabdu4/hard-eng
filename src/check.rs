use crate::covered;
use crate::git::{self, AddedLine, Change, TreeHasher};
use crate::graph::Pick;
use crate::jobs;
use crate::origin;
use crate::record::Writer;
use crate::report::{self, Format, JsonPlaces, JsonSpec, JsonType, Location, Outcome};
use crate::tools;
use crate::tsc;
use crate::verify::owns;
use crate::work::{
    self, INSTALL_STEPS, Job, Stamp, describe, has_modules_folder, identity, io, os, unique,
    write_record,
};
pub use crate::work::{CheckError, Summary};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

const SWITCH_OFFS: [&str; 14] = [
    "eslint-disable",
    "oxlint-disable",
    "oxfmt-ignore",
    "prettier-ignore",
    "biome-ignore",
    "@ts-ignore",
    "@ts-nocheck",
    "@ts-expect-error",
    ".only(",
    ".only.each(",
    ".skip(",
    ".skip.each(",
    ".skipIf(",
    ".todoIf(",
];

const CONDITIONAL_RUNS: [&str; 3] = ["test.if(", "it.if(", "describe.if("];

fn is_switch_off(text: &str) -> bool {
    SWITCH_OFFS.iter().any(|pattern| text.contains(pattern))
        || CONDITIONAL_RUNS.iter().any(|form| {
            text.match_indices(form).any(|(at, _)| {
                text.get(..at).is_none_or(|before| {
                    !before.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '$')
                })
            })
        })
}

pub const OXLINT_SETTINGS: &str = include_str!("oxlint-settings.json");

const OXFMT_SETTINGS: &str = r#"{
  "useTabs": false,
  "tabWidth": 2,
  "printWidth": 100,
  "endOfLine": "lf",
  "insertFinalNewline": true
}
"#;

pub struct Tools {
    pub oxlint: work::Tool,
    pub oxfmt: work::Tool,
    pub tsc: work::Tool,
}

pub type Options = work::Options<Tools>;

struct Context<'a> {
    writer: Writer,
    root: PathBuf,
    base: String,
    tree: String,
    dir: PathBuf,
    tsc: &'a work::Tool,
    oxlint: &'a work::Tool,
    oxfmt: &'a work::Tool,
    oxlint_pin: String,
    oxfmt_pin: String,
    tsc_version: String,
    changes: Vec<Change>,
    lintable: Vec<String>,
    pick: Pick,
    head_packages: BTreeSet<String>,
}

struct Exec {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

struct Said {
    first: Option<String>,
    full: String,
}

fn said(run: &Exec) -> Said {
    let own = |bytes: &[u8]| {
        String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.escape_ascii().to_string())
    };
    let full = format!("{}{}", own(&run.stdout), own(&run.stderr));
    let first = full
        .lines()
        .map(str::trim)
        .find(|line| line.contains("error TS"))
        .or_else(|| full.lines().map(str::trim).find(|line| !line.is_empty()))
        .map(str::to_owned);
    Said { first, full }
}

fn with_said(words: &str, said: &Said) -> String {
    match &said.first {
        Some(line) => format!("{words}: {line}"),
        None => words.to_owned(),
    }
}

pub fn run(options: &Options) -> Result<Summary, CheckError> {
    let writer = origin::current()?;
    let work::Loaded {
        root,
        base,
        changes,
        pick,
        head_packages,
        ..
    } = work::load(&options.root, &options.base)?;
    if changes.is_empty() {
        return Ok(Summary {
            passed: true,
            lines: vec!["hard-eng check: pass, no file changed".into()],
        });
    }
    let lintable = work::lintable(&root, &changes);

    let hasher = TreeHasher::new(&root);
    let tree = hasher.hash()?;
    let dir = work::absolute(&options.records)?.join(&tree);
    fs::create_dir_all(&dir).map_err(io)?;
    let context = Context {
        writer,
        root,
        base,
        tree,
        dir,
        tsc: &options.tools.tsc,
        oxlint: &options.tools.oxlint,
        oxfmt: &options.tools.oxfmt,
        oxlint_pin: pinned("oxlint")?,
        oxfmt_pin: pinned("oxfmt")?,
        tsc_version: pinned_version("typescript")?,
        changes,
        lintable,
        pick,
        head_packages,
    };

    let mut lines = Vec::new();
    let mut passed = true;
    let mut ran = 0;
    let mut format_findings = false;
    for run_job in [format_job, lint_job, switch_off_job, types_job] {
        let job = run_job(&context)?;
        if hasher.hash()? != context.tree {
            lines.push(format!(
                "{}: a file changed during the run, so no record was written",
                job.name
            ));
            lines.push("Next step: finish the edit, then run hard-eng check again.".to_owned());
            return Ok(Summary {
                passed: false,
                lines,
            });
        }
        write_record(&context.stamp(), &job)?;
        ran += 1;
        if !job.skipped && job.outcome != Outcome::Pass {
            passed = false;
            format_findings |=
                job.name == jobs::FORMAT && matches!(job.outcome, Outcome::Findings { .. });
            lines.extend(describe(&job));
        }
    }
    if passed {
        lines = vec![format!(
            "hard-eng check: pass ({ran} jobs, {} changed files, {} packages). Records: {}",
            context.changes.len(),
            context.pick.packages().len(),
            crate::git::shown(&context.dir)
        )];
    } else {
        let hint = if format_findings {
            let root = if options.root == Path::new(".") {
                String::new()
            } else {
                format!(" --root {}", crate::git::shell_word(&options.root))
            };
            format!(
                " The format findings are fixed by: hard-eng format --base {}{root}.",
                crate::git::shell_word(Path::new(&options.base))
            )
        } else {
            String::new()
        };
        lines.push(format!(
            "Next step: fix the findings above, then run hard-eng check again. Evidence is in {}.{hint}",
            crate::git::shown(&context.dir)
        ));
    }
    Ok(Summary { passed, lines })
}

impl Context<'_> {
    fn stamp(&self) -> Stamp<'_> {
        Stamp {
            writer: &self.writer,
            dir: &self.dir,
            tree: &self.tree,
            base: &self.base,
            changes: &self.changes,
        }
    }
}

fn pinned_version(name: &str) -> Result<String, CheckError> {
    let lock = tools::embedded_lock().map_err(|error| CheckError(error.to_string()))?;
    let platform = tools::platform()
        .ok_or_else(|| CheckError("this platform has no pinned tools".to_owned()))?;
    tools::pin(&lock, name, platform)
        .map(|pin| pin.version)
        .map_err(|error| CheckError(error.to_string()))
}

fn pinned(name: &str) -> Result<String, CheckError> {
    let lock = tools::embedded_lock().map_err(|error| CheckError(error.to_string()))?;
    let platform = tools::platform()
        .ok_or_else(|| CheckError("this platform has no pinned tools".to_owned()))?;
    let pin = tools::pin(&lock, name, platform).map_err(|error| CheckError(error.to_string()))?;
    Ok(format!("{name} {} {}", pin.version, pin.content_sha256))
}

fn exec(context: &Context<'_>, args: &[OsString]) -> Result<Exec, CheckError> {
    exec_pinned(context, "tsc", &context.tsc.path()?, args)
}

fn exec_pinned(
    context: &Context<'_>,
    tool: &str,
    program: &Path,
    args: &[OsString],
) -> Result<Exec, CheckError> {
    let mut command = work::tool_command(program, &context.root);
    command.args(args);
    run_command(context, tool, command, tool)
}

fn run_command(
    context: &Context<'_>,
    tool: &str,
    mut command: std::process::Command,
    starter: &str,
) -> Result<Exec, CheckError> {
    let output = command.output().map_err(|error| {
        CheckError(format!(
            "{starter} cannot start: {error}. Next step: {INSTALL_STEPS}."
        ))
    })?;
    if !output.stderr.is_empty() {
        let name = format!("{tool}-{}.stderr.txt", unique());
        fs::write(context.dir.join(name), &output.stderr).map_err(io)?;
    }
    Ok(Exec {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: output.stderr,
    })
}

fn skipped(context: &Context<'_>, name: &'static str, why: &str) -> Result<Job, CheckError> {
    let evidence = context.dir.join(format!("{name}.txt"));
    fs::write(&evidence, format!("{why}\n")).map_err(io)?;
    Ok(Job {
        name,
        outcome: Outcome::Pass,
        skipped: true,
        evidence,
        inputs: identity(&context.root, name, &[why.to_owned()], &[]),
    })
}

fn oxfmt_args(mode: &str, settings: &Path, files: &[String]) -> Vec<OsString> {
    let mut args = os(&[
        mode,
        "--disable-nested-config",
        "--no-ignore=cli,config",
        "-c",
    ]);
    args.push(settings.as_os_str().to_owned());
    args.extend(work::path_args(files));
    args
}

pub struct FormatTools {
    pub oxfmt: work::Tool,
}

fn escaped_output(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.escape_ascii().to_string())
}

pub fn format(options: &work::Options<FormatTools>) -> Result<Summary, CheckError> {
    let loaded = work::load(&options.root, &options.base)?;
    let files = work::lintable(&loaded.root, &loaded.changes);
    if files.is_empty() {
        return Ok(Summary {
            passed: true,
            lines: vec!["hard-eng format: no changed JavaScript or TypeScript file".into()],
        });
    }
    let folder = work::TempFolder::create("hard-eng-format")?;
    let settings = folder.path().join("js-format.settings.json");
    fs::write(&settings, OXFMT_SETTINGS).map_err(io)?;
    let before: Vec<Option<Vec<u8>>> = files
        .iter()
        .map(|file| git::read_project_file(&loaded.root, file))
        .collect();
    let mut command = work::tool_command(&options.tools.oxfmt.path()?, &loaded.root);
    command.args(oxfmt_args("--write", &settings, &files));
    let output = command.output().map_err(|error| {
        CheckError(format!(
            "oxfmt cannot start: {error}. Next step: {INSTALL_STEPS}."
        ))
    })?;
    let changed = files
        .iter()
        .zip(&before)
        .filter(|(file, before)| git::read_project_file(&loaded.root, file) != **before)
        .count();
    if output.status.success() {
        return Ok(Summary {
            passed: true,
            lines: vec![format!(
                "hard-eng format: {changed} files changed ({} files judged)",
                files.len()
            )],
        });
    }
    let lines: Vec<String> = [&output.stdout, &output.stderr]
        .into_iter()
        .map(|bytes| escaped_output(bytes))
        .filter(|text| !text.is_empty())
        .map(|text| text.strip_suffix('\n').unwrap_or(&text).to_owned())
        .collect();
    Ok(Summary {
        passed: false,
        lines,
    })
}

fn format_job(context: &Context<'_>) -> Result<Job, CheckError> {
    const NAME: &str = jobs::FORMAT;
    if context.lintable.is_empty() {
        return skipped(context, NAME, "no changed JavaScript or TypeScript file");
    }
    let settings = context.dir.join("js-format.settings.json");
    fs::write(&settings, OXFMT_SETTINGS).map_err(io)?;
    let args = oxfmt_args("--check", &settings, &context.lintable);
    let run = exec_pinned(context, "oxfmt", &context.oxfmt.path()?, &args)?;
    let evidence = context.dir.join("js-format.txt");
    fs::write(&evidence, &run.stdout).map_err(io)?;
    Ok(Job {
        name: NAME,
        outcome: report::read(&Format::Oxfmt, run.code, &evidence),
        skipped: false,
        inputs: identity(
            &context.root,
            NAME,
            &[OXFMT_SETTINGS.to_owned(), context.oxfmt_pin.clone()],
            &context.lintable,
        ),
        evidence,
    })
}

fn lint_job(context: &Context<'_>) -> Result<Job, CheckError> {
    const NAME: &str = jobs::LINT;
    if context.lintable.is_empty() {
        return skipped(context, NAME, "no changed JavaScript or TypeScript file");
    }
    let settings = context.dir.join("js-lint.settings.json");
    fs::write(&settings, OXLINT_SETTINGS).map_err(io)?;
    let mut args = os(&[
        "--disable-nested-config",
        "--no-ignore=cli,config",
        "-f",
        "sarif",
        "-c",
    ]);
    args.push(settings.clone().into_os_string());
    args.extend(work::path_args(&context.lintable));
    let run = exec_pinned(context, "oxlint", &context.oxlint.path()?, &args)?;
    let evidence = context.dir.join("js-lint.sarif");
    fs::write(&evidence, &run.stdout).map_err(io)?;
    Ok(Job {
        name: NAME,
        outcome: report::read(&Format::Sarif, run.code, &evidence),
        skipped: false,
        inputs: identity(
            &context.root,
            NAME,
            &[OXLINT_SETTINGS.to_owned(), context.oxlint_pin.clone()],
            &context.lintable,
        ),
        evidence,
    })
}

fn switch_off_job(context: &Context<'_>) -> Result<Job, CheckError> {
    const NAME: &str = jobs::SWITCH_OFFS;
    let all = git::added_lines(&context.root, &context.base, &context.changes)?;
    let added: Vec<AddedLine> = all
        .lines
        .into_iter()
        .filter(|line| tsc::is_source(&line.path) && !has_modules_folder(&line.path))
        .collect();
    let unknown = all
        .unknown
        .iter()
        .filter(|path| tsc::is_source(path) && !has_modules_folder(path))
        .map(|path| {
            serde_json::json!({
                "file": path,
                "line": 1,
                "rule": "unknown-changes",
                "text": "git cannot show the changed lines of this file",
            })
        });
    let findings: Vec<serde_json::Value> = added
        .iter()
        .filter(|line| is_switch_off(&line.text))
        .map(|line| {
            serde_json::json!({
                "file": line.path,
                "line": line.line,
                "rule": "switch-off",
                "text": line.text.trim(),
            })
        })
        .chain(unknown)
        .collect();
    let evidence = context.dir.join("switch-offs-added.evidence.json");
    let body = serde_json::json!({ "scanned": added.len(), "findings": findings });
    fs::write(&evidence, body.to_string()).map_err(io)?;
    let spec = Format::Json(JsonSpec {
        required: vec![("scanned".into(), JsonType::Number)],
        findings: "findings".into(),
        places: Some(JsonPlaces {
            file: "file".into(),
            line: "line".into(),
            rule: Some("rule".into()),
        }),
    });
    let texts: Vec<String> = added
        .iter()
        .map(|line| format!("{}:{}:{}", line.path, line.line, line.text))
        .collect();
    Ok(Job {
        name: NAME,
        outcome: report::read(&spec, Some(0), &evidence),
        skipped: false,
        inputs: identity(&context.root, NAME, &texts, &[]),
        evidence,
    })
}

fn project_args(context: &Context<'_>, file: &str, own_report: &str) -> Vec<OsString> {
    let mut args = vec![
        OsString::from("-p"),
        context.root.join(file).into_os_string(),
    ];
    args.extend(tsc::job_flags(own_report).into_iter().map(OsString::from));
    args
}

fn settings_of(context: &Context<'_>, file: &str) -> Result<Result<String, Said>, CheckError> {
    let run = exec(
        context,
        &[
            OsString::from("-p"),
            context.root.join(file).into_os_string(),
            OsString::from("--showConfig"),
        ],
    )?;
    let shown = git::strict_text(&run.stdout, "the compiler's settings report")?.to_owned();
    Ok(if run.code == Some(0) {
        Ok(shown)
    } else {
        Err(said(&run))
    })
}

struct Compiled {
    file: String,
    code: Option<i32>,
    text: String,
    verdict: Outcome,
}

struct Projects {
    found: Vec<(String, String)>,
    refused: bool,
}

fn package_projects(
    context: &Context<'_>,
    package: &str,
    identity_files: &mut Vec<String>,
    refusals: &mut Vec<Location>,
    outputs: &mut Vec<String>,
) -> Result<Projects, CheckError> {
    let root_file = format!("{package}/tsconfig.json");
    let mut found = Vec::new();
    let before = refusals.len();
    let shown = match settings_of(context, &root_file)? {
        Ok(shown) => shown,
        Err(heard) => {
            refusals.push(refusal(
                root_file,
                with_said("the compiler cannot read the effective settings", &heard),
            ));
            outputs.push(heard.full);
            return Ok(Projects {
                found,
                refused: true,
            });
        }
    };
    let references = tsc::references(&shown);
    if tsc::lists_files(&shown) {
        found.push((root_file.clone(), shown));
    } else if references.is_empty() {
        refusals.push(refusal(
            root_file.clone(),
            "lists no file and has no reference, so it compiles nothing".into(),
        ));
    }
    let mut seen: Vec<String> = Vec::new();
    for raw in references {
        if raw.starts_with('/') {
            refusals.push(refusal(
                root_file.clone(),
                format!("the reference {raw} is an absolute path, which is not supported; use a path relative to the settings file"),
            ));
            continue;
        }
        let inside = covered::project_path(package, &raw).filter(|joined| {
            joined == package
                || (joined.starts_with(&format!("{package}/"))
                    && owns(&context.head_packages, package, joined))
        });
        let Some(joined) = inside else {
            refusals.push(refusal(
                root_file.clone(),
                format!("the reference {raw} leaves the package, so it is not supported"),
            ));
            continue;
        };
        let target = if context.root.join(&joined).is_dir() {
            format!("{joined}/tsconfig.json")
        } else {
            joined
        };
        if target == root_file {
            refusals.push(refusal(
                root_file.clone(),
                format!("the reference {raw} refers to the settings file itself"),
            ));
            continue;
        }
        if seen.contains(&target) {
            continue;
        }
        seen.push(target.clone());
        if !git::is_project_file(&context.root, &target) {
            refusals.push(refusal(
                target,
                "cannot be read, or it is a link, or it is not a regular file".into(),
            ));
            continue;
        }
        identity_files.push(target.clone());
        let shown = match settings_of(context, &target)? {
            Ok(shown) => shown,
            Err(heard) => {
                refusals.push(refusal(
                    target,
                    with_said("the compiler cannot read the effective settings", &heard),
                ));
                outputs.push(heard.full);
                continue;
            }
        };
        if !tsc::references(&shown).is_empty() {
            refusals.push(refusal(
                target,
                "has references of its own, and this program supports no chain of references"
                    .into(),
            ));
            continue;
        }
        found.push((target, shown));
    }
    Ok(Projects {
        found,
        refused: refusals.len() > before,
    })
}

fn refusal(file: String, why: String) -> Location {
    Location {
        file,
        line: None,
        rule: Some(why),
    }
}

fn types_job(context: &Context<'_>) -> Result<Job, CheckError> {
    const NAME: &str = jobs::TYPES;
    let packages: Vec<String> = context
        .pick
        .packages()
        .into_iter()
        .map(str::to_owned)
        .collect();
    let evidence = context.dir.join("js-types.txt");
    if packages.is_empty() && !context.pick.removed().is_empty() {
        let gone: Vec<&str> = context.pick.removed().iter().map(String::as_str).collect();
        fs::write(
            &evidence,
            format!(
                "only removed packages are picked, so nothing is compiled: {}\n",
                gone.join(", ")
            ),
        )
        .map_err(io)?;
        return Ok(Job {
            name: NAME,
            outcome: Outcome::Pass,
            skipped: false,
            inputs: identity(&context.root, NAME, &[gone.join(",")], &[]),
            evidence,
        });
    }
    let version = context.tsc_version.clone();
    let default_strict = tsc::major(&version).is_some_and(|major| major >= 6);
    let mut identity_files = Vec::new();
    let mut reports: Vec<String> = vec![version.clone()];
    let mut refusals: Vec<Location> = Vec::new();
    let mut outputs: Vec<String> = Vec::new();
    let mut compiled: Vec<Compiled> = Vec::new();

    if packages.is_empty() {
        refusals.push(refusal(
            "package.json".into(),
            "no package was found, so the program cannot choose what to type check".into(),
        ));
    }
    for package in &packages {
        let project = format!("{package}/tsconfig.json");
        if !git::is_project_file(&context.root, &project) {
            refusals.push(refusal(
                project,
                "this package has no tsconfig.json, so it cannot be type checked".into(),
            ));
            continue;
        }
        identity_files.push(project);
        let mut projects = package_projects(
            context,
            package,
            &mut identity_files,
            &mut refusals,
            &mut outputs,
        )?;
        for (file, shown) in &projects.found {
            reports.push(format!("{file}\n{shown}"));
            let problems = tsc::judge(shown, default_strict);
            projects.refused |= !problems.is_empty();
            refusals.extend(problems.into_iter().map(|why| refusal(file.clone(), why)));
        }
        if projects.refused {
            continue;
        }
        let mut listed = String::new();
        let mut cannot_list = false;
        for (file, shown) in &projects.found {
            let mut args = project_args(context, file, shown);
            args.extend(
                ["--listFiles", "--pretty", "false", "--extendedDiagnostics"]
                    .into_iter()
                    .map(OsString::from),
            );
            let run = exec(context, &args)?;
            let output = git::strict_text(&run.stdout, "the compiler's output")?.to_owned();
            let (files, rest) = tsc::split_listing(&output);
            let alone = context.dir.join(format!("js-types.{}.txt", unique()));
            fs::write(&alone, &rest).map_err(io)?;
            let verdict = report::read(&Format::Tsc, run.code, &alone);
            let mut files = files;
            if run.code != Some(0) || matches!(verdict, Outcome::Invalid(_)) {
                let mut args = project_args(context, file, shown);
                args.push(OsString::from("--listFilesOnly"));
                let listing = exec(context, &args)?;
                if listing.code != Some(0) {
                    let heard = said(&listing);
                    refusals.push(refusal(
                        file.clone(),
                        with_said("the compiler cannot list the compiled files", &heard),
                    ));
                    outputs.push(heard.full);
                    cannot_list = true;
                }
                files = git::strict_text(&listing.stdout, "the compiler's file list")?.to_owned();
            }
            listed.push_str(&files);
            listed.push('\n');
            compiled.push(Compiled {
                file: file.clone(),
                code: run.code,
                text: rest,
                verdict,
            });
        }
        if cannot_list {
            continue;
        }
        let sources: Vec<String> = git::tree_files(&context.root, package)?
            .into_iter()
            .filter(|file| {
                tsc::is_source(file)
                    && !has_modules_folder(file)
                    && owns(&context.head_packages, package, file)
            })
            .collect();
        refusals.extend(
            tsc::left_out(&context.root, &listed, &sources)
                .into_iter()
                .map(|file| refusal(file, "this source file is not in the compiled set".into())),
        );
    }

    if !refusals.is_empty() {
        let text: String = refusals
            .iter()
            .map(|place| format!("{} {}\n", place.file, place.rule.as_deref().unwrap_or("")))
            .chain(outputs.iter().map(|full| format!("\n{full}")))
            .collect();
        fs::write(&evidence, text).map_err(io)?;
        return Ok(Job {
            name: NAME,
            outcome: Outcome::Findings {
                count: refusals.len(),
                locations: refusals,
            },
            skipped: false,
            inputs: identity(&context.root, NAME, &reports, &identity_files),
            evidence,
        });
    }

    let mut combined = Vec::new();
    let mut code = Some(0);
    for run in &compiled {
        if let Outcome::Invalid(why) = &run.verdict {
            fs::write(&evidence, &run.text).map_err(io)?;
            return Ok(Job {
                name: NAME,
                outcome: Outcome::Invalid(format!("{}: {why}", run.file)),
                skipped: false,
                inputs: identity(&context.root, NAME, &reports, &identity_files),
                evidence,
            });
        }
        combined.extend_from_slice(run.text.as_bytes());
        if code == Some(0) {
            code = run.code;
        }
    }
    fs::write(&evidence, &combined).map_err(io)?;
    let mut inputs = context
        .changes
        .iter()
        .map(|change| change.path.clone())
        .collect::<Vec<_>>();
    inputs.retain(|path| {
        !context
            .changes
            .iter()
            .any(|change| change.path == *path && change.deleted)
    });
    inputs.extend(identity_files);
    Ok(Job {
        name: NAME,
        outcome: report::read(&Format::Tsc, code, &evidence),
        skipped: false,
        inputs: identity(&context.root, NAME, &reports, &inputs),
        evidence,
    })
}
