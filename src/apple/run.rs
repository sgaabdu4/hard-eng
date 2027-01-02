//! `hard-eng apple`: format, copies, pods, build and tests of the iPhone and Mac code that a change reaches.

use super::report::{self, Coverage, Lines};
use super::{Kind, Place, asked, code};
use crate::booking;
use crate::work::{self, CheckError, Loaded, TempFolder, io};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

pub(crate) const USAGE: &str = "usage: hard-eng apple [plan] --base <commit> [--root <project>]";

/// Finds copied Swift code. The version is fixed, so the same code gets the same answer.
const COPIES: &str = "jscpd@5.4.3";
const REPORT: &str = "report";
/// Warnings stop the build of the app itself, not that of its packages.
const STRICT: [&str; 2] = [
    "SWIFT_TREAT_WARNINGS_AS_ERRORS=$(HARD_ENG_STRICT_$(PROJECT_NAME))",
    "HARD_ENG_STRICT_Runner=YES",
];
const PAID: &str = r#"this repository is private and names no machine for its iPhone and Mac code, and a Mac of GitHub costs minutes of your plan there, each counted ten times. Next step: set the repository variable CI_MACOS_RUNS_ON to your own runner, such as ["self-hosted", "macos"], or to "macos-latest" to use the Mac of GitHub"#;

pub(crate) fn command(words: &[&str], bun: fn() -> Result<PathBuf, String>) -> ExitCode {
    let (is_plan, words) = match words {
        ["plan", rest @ ..] => (true, rest),
        _ => (false, words),
    };
    let (root, base) = match words {
        ["--base", base] => (".", *base),
        ["--base", base, "--root", root] | ["--root", root, "--base", base] => (*root, *base),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let base = crate::git::before_first_push(base);
    let done = work::load(Path::new(root), base).and_then(|loaded| {
        if is_plan {
            plan(&loaded)
        } else {
            check(&loaded, bun)
        }
    });
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("hard-eng apple: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Says on a cheap machine whether the change needs a Mac.
fn plan(loaded: &Loaded) -> Result<bool, CheckError> {
    let found = asked(loaded, &BTreeSet::new())?.reached;
    let names: Vec<&str> = found.iter().map(Place::name).collect();
    if found.is_empty() {
        println!("hard-eng apple: the change reaches no iPhone or Mac code, so no Mac starts");
    } else {
        println!("hard-eng apple: a Mac judges {}", names.join(", "));
        let is = |name: &str, value: &str| std::env::var(name).is_ok_and(|held| held == value);
        if is("IS_PRIVATE", "true") && is("MAC", "") {
            eprintln!("hard-eng apple: {PAID}");
            return Ok(false);
        }
    }
    if let Some(output) = std::env::var_os("GITHUB_OUTPUT") {
        let mut file = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(output)
            .map_err(io)?;
        writeln!(file, "mac={}", !found.is_empty()).map_err(io)?;
    }
    Ok(true)
}

/// Runs a program in a folder with what it says on the terminal, and gives why it is no pass.
fn run(folder: &Path, program: &str, words: &[&str]) -> Result<(), String> {
    println!("== {program} {}", words.join(" "));
    let ended = booking::watched(&mut start(folder, program, words))
        .map_err(|why| failed(program, words, &why))?
        .status;
    if ended.success() {
        return Ok(());
    }
    Err(format!(
        "`{program} {}` failed ({ended}). Its output above says why",
        words.join(" ")
    ))
}

fn start(folder: &Path, program: &str, words: &[&str]) -> Command {
    let mut command = Command::new(program);
    command.args(words).current_dir(folder).stdin(Stdio::null());
    if std::env::var_os("LANG").is_none() {
        // CocoaPods stops where the language of the machine is not UTF-8.
        command.env("LANG", "en_US.UTF-8");
    }
    command
}

fn not_started(program: &str, why: &std::io::Error) -> String {
    format!(
        "{program} does not start: {why}. Next step: install Xcode with its command line tools, and what the project needs beside it"
    )
}

/// Why a program gave no answer: a limit stopped it, or it did not start.
fn failed(program: &str, words: &[&str], why: &std::io::Error) -> String {
    match booking::stopped_by_limit(why) {
        Some(told) => format!("`{program} {}` stopped: {told}", words.join(" ")),
        None => not_started(program, why),
    }
}

/// What a program writes to its output.
fn said(folder: &Path, program: &str, words: &[&str]) -> Result<String, String> {
    let mut command = start(folder, program, words);
    command.stdout(Stdio::piped()).stderr(Stdio::inherit());
    let output = booking::watched(&mut command).map_err(|why| failed(program, words, &why))?;
    if !output.status.success() {
        return Err(format!(
            "`{program} {}` failed ({})",
            words.join(" "),
            output.status
        ));
    }
    String::from_utf8(output.stdout).map_err(|_| format!("the output of {program} is no text"))
}

fn check(loaded: &Loaded, bun: fn() -> Result<PathBuf, String>) -> Result<bool, CheckError> {
    let found = asked(loaded, &starters())?.reached;
    if found.is_empty() {
        println!("hard-eng apple: the change reaches no iPhone or Mac code of the project");
        return Ok(true);
    }
    let ready = start(&loaded.root, "xcodebuild", &["-checkFirstLaunchStatus"]).status();
    match ready {
        Err(_) => {
            eprintln!(
                "hard-eng apple: this code builds only with Xcode, on a Mac, and there is none here. Next step: let the workflow of the pull request run it, or run the same command on a Mac"
            );
            return Ok(false);
        }
        Ok(ended) if !ended.success() => {
            eprintln!(
                "hard-eng apple: Xcode is not ready. Next step: a person with admin rights runs `sudo xcodebuild -runFirstLaunch` on this Mac"
            );
            return Ok(false);
        }
        Ok(_) => {}
    }
    let changed: BTreeSet<String> = loaded
        .changes
        .iter()
        .filter(|change| !change.deleted && loaded.root.join(&change.path).is_file())
        .map(|change| change.path.clone())
        .collect();
    let folder = TempFolder::create("hard-eng-apple")?;
    let mut findings = Vec::new();
    let settings = crate::project::Project::optional(&loaded.root)
        .map_err(|why| CheckError(why.to_string()))?
        .map(|project| project.xcode_settings)
        .unwrap_or_default();
    for (number, place) in found.iter().enumerate() {
        let work = folder.path().join(number.to_string());
        fs::create_dir(&work).map_err(io)?;
        let on = On {
            root: &loaded.root,
            place,
            changed: &changed,
            work: &work,
            settings: &settings,
        };
        let name = place.name();
        for step in [on.format(), on.copies(bun), on.build()] {
            match step {
                Ok(lines) => findings.extend(lines),
                Err(why) => findings.push(format!("{name}: {why}")),
            }
        }
    }
    for line in &findings {
        eprintln!("{line}");
    }
    if findings.is_empty() {
        println!("hard-eng apple: pass");
    } else {
        eprintln!("hard-eng apple: failed, {} findings", findings.len());
    }
    Ok(findings.is_empty())
}

/// The digests of the files that the Flutter on the PATH writes into a new app.
fn starters() -> BTreeSet<String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut folders = std::env::split_paths(&path);
    folders
        .find_map(|folder| folder.join("flutter").canonicalize().ok())
        .and_then(|program| Some(code::installed(program.parent()?.parent()?)))
        .unwrap_or_default()
}

struct On<'a> {
    root: &'a Path,
    place: &'a Place,
    /// The files of the change that are there.
    changed: &'a BTreeSet<String>,
    /// A folder of its own for reports.
    work: &'a Path,
    settings: &'a [String],
}

impl On<'_> {
    fn folder(&self) -> PathBuf {
        self.root.join(&self.place.folder)
    }

    fn report(&self, name: &str) -> Result<String, String> {
        let path = self.work.join(name);
        let path = path
            .to_str()
            .ok_or("the folder of the reports is no text")?;
        Ok(path.to_owned())
    }

    fn format(&self) -> Result<Vec<String>, String> {
        let place = self.place;
        let manifest = match place.kind {
            Kind::Package { .. } => Some(crate::graph::join(&place.folder, super::PACKAGE)),
            Kind::Runner { .. } => None,
        };
        let own = place.sources.iter().chain(&place.tests).chain(&manifest);
        let files: Vec<&str> = own
            .filter(|path| self.changed.contains(*path))
            .map(String::as_str)
            .collect();
        if files.is_empty() {
            return Ok(Vec::new());
        }
        let words = ["format", "lint", "--strict", "--parallel", "--"];
        run(self.root, "swift", &[&words[..], &files].concat()).map_err(|why| {
            format!("{why}. Next step: `swift format format --in-place` writes the format")
        })?;
        Ok(Vec::new())
    }

    fn copies(&self, bun: fn() -> Result<PathBuf, String>) -> Result<Vec<String>, String> {
        let sources = &self.place.sources;
        if !sources.iter().any(|path| self.changed.contains(path)) {
            return Ok(Vec::new());
        }
        let bun = bun()?;
        let bun = bun.to_str().ok_or("the path of Bun is no text")?;
        let out = self.report("copies")?;
        let paths = sources.iter().map(|path| self.root.join(path));
        let paths: Option<Vec<String>> =
            paths.map(|path| path.to_str().map(str::to_owned)).collect();
        let paths = paths.ok_or("a path is no text")?;
        let mut words = vec![
            "x",
            "--silent",
            COPIES,
            "--absolute",
            "--format",
            "swift",
            "--threshold",
            "100",
            "--max-size",
            "100mb",
            "--max-lines",
            "1000000",
            "--reporters",
            "json",
            "--output",
            &out,
        ];
        words.extend(paths.iter().map(String::as_str));
        // The settings of the project do not reach a program that starts in another folder.
        run(self.work, bun, &words)?;
        let text = read(&Path::new(&out).join("jscpd-report.json"))?;
        report::copies(&text, self.root, self.changed)
    }

    fn build(&self) -> Result<Vec<String>, String> {
        match &self.place.kind {
            Kind::Runner { platform, has_pods } => self.app(platform, *has_pods),
            Kind::Package { is_locked } => self.package(*is_locked),
        }
    }

    fn app(&self, platform: &str, has_pods: bool) -> Result<Vec<String>, String> {
        let folder = self.folder();
        let app = self.root.join(self.place.app());
        run(&app, "flutter", &["precache", &format!("--{platform}")])?;
        if has_pods {
            run(&folder, "pod", &["install", "--deployment"])?;
        }
        let destination = if platform == "macos" {
            let words = ["status", "--porcelain", "--untracked-files=all", "--", "."];
            let before = said(&folder, "git", &words)?;
            run(
                &app,
                "flutter",
                &["build", "macos", "--config-only", "--no-pub"],
            )?;
            if said(&folder, "git", &words)? != before {
                return Err("Flutter changed files in this folder while it prepared the project. Next step: run `flutter build macos --config-only`, look at the change and commit it".into());
            }
            "platform=macOS".to_owned()
        } else {
            let devices = said(
                &folder,
                "xcrun",
                &["simctl", "list", "devices", "available", "--json"],
            )?;
            format!("id={}", report::simulator(&devices)?)
        };
        let bundle = self.report("tests.xcresult")?;
        let mut words = vec![
            "test",
            "-quiet",
            "-workspace",
            "Runner.xcworkspace",
            "-scheme",
            "Runner",
            "-configuration",
            "Debug",
            "-destination",
            &destination,
            "-enableCodeCoverage",
            "YES",
            "-onlyUsePackageVersionsFromResolvedFile",
            "-resultBundlePath",
            &bundle,
        ];
        if platform == "ios" {
            // Without this Xcode starts a new copy of the simulator for each run.
            words.extend(["-parallel-testing-enabled", "NO"]);
        }
        words.extend(self.settings.iter().map(String::as_str));
        words.extend(STRICT);
        run(&folder, "xcodebuild", &words)?;
        let words = [
            "xcresulttool",
            "get",
            "test-results",
            "summary",
            "--path",
            &bundle,
        ];
        if let Some(fault) = report::tests_fault(&said(&folder, "xcrun", &words)?) {
            return Err(fault);
        }
        let text = self.xcode_coverage(&folder, &bundle)?;
        let own = &self.place.sources;
        let lines = report::xcode_lines(&text, self.root, own)?;
        Ok(self.judge(&lines, true))
    }

    /// Xcode cannot read each bundle by itself, so then its report comes out first.
    fn xcode_coverage(&self, folder: &Path, bundle: &str) -> Result<String, String> {
        let view = |path: &str| {
            said(
                folder,
                "xcrun",
                &["xccov", "view", "--report", "--json", path],
            )
        };
        view(bundle).or_else(|_| {
            let out = self.report("coverage")?;
            let words = [
                "xcresulttool",
                "export",
                "coverage",
                "--path",
                bundle,
                "--output-path",
                &out,
            ];
            run(folder, "xcrun", &words)?;
            let entries = fs::read_dir(&out).map_err(|why| why.to_string())?;
            let mut paths = entries.flatten().map(|entry| entry.path());
            let found = paths
                .find(|path| {
                    let name = path.file_name().and_then(OsStr::to_str);
                    name.is_some_and(|name| name.ends_with("_CoverageReport"))
                })
                .ok_or("Xcode gave no coverage report")?;
            let named = self.report("tests.xccovreport")?;
            fs::rename(found, &named).map_err(|why| why.to_string())?;
            view(&named)
        })
    }

    fn package(&self, is_locked: bool) -> Result<Vec<String>, String> {
        let folder = self.folder();
        if is_locked {
            let words = [
                "package",
                "resolve",
                "--only-use-versions-from-resolved-file",
            ];
            run(&folder, "swift", &words)?;
        }
        run(&folder, "swift", &["build"])?;
        let xml = self.report(&format!("{REPORT}.xml"))?;
        // Without `--parallel` Swift writes no report for tests of XCTest.
        let words = [
            "test",
            "--parallel",
            "--enable-code-coverage",
            "--xunit-output",
            &xml,
        ];
        run(&folder, "swift", &words)?;
        // Swift Testing writes a second report beside the one of XCTest.
        let names = [REPORT.to_owned(), format!("{REPORT}-swift-testing")];
        let texts: Vec<String> = names
            .iter()
            .filter_map(|name| fs::read_to_string(self.work.join(format!("{name}.xml"))).ok())
            .collect();
        if report::count_cases(&texts) == 0 {
            return Err("no test ran".into());
        }
        let path = said(&folder, "swift", &["test", "--show-codecov-path"])?;
        let text = read(Path::new(path.trim()))?;
        let lines = report::package_lines(&text, self.root, &self.place.sources)?;
        Ok(self.judge(&lines, false))
    }

    fn judge(&self, lines: &BTreeMap<String, Lines>, is_whole: bool) -> Vec<String> {
        let judged = report::coverage(
            &Coverage {
                root: self.root,
                folder: self.place.name(),
                own: &self.place.sources,
                changed: self.changed,
                is_whole,
            },
            lines,
        );
        for line in judged.told {
            println!("{line}");
        }
        judged.findings
    }
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path)
        .map_err(|why| format!("{} cannot be read: {why}", crate::git::shown(path)))
}
