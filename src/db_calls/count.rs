//! Runs the tests of a package while each call of its database is written down.

use super::doors::{Doors, Files, Texts, at_once, has_sign};
use super::judge::{Found, Kind};
use super::rewrite::{self, Site};
use super::{Base, Source};
use crate::booking::{self, Bound};
use crate::graph;
use crate::jobs;
use crate::js_reach;
use crate::planted_run;
use crate::prepared;
use crate::test_calls;
use crate::verify;
use crate::work::{self, CheckError, Loaded, TempFolder, Tool, io};
use crate::{analyzer, dart_jobs, dart_test, git};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

const SCRIPT_COUNTER: &str = include_str!("counter.ts");
const DART_COUNTER: &str = include_str!("counter.dart");
const LIBRARY: &str = "hard_eng_counter.dart";
/// Where the programs that hold several test files lie in the copy.
const TOGETHER: &str = "test/hard_eng_count";
const SCRIPTS: [&str; 4] = [".ts", ".tsx", ".mts", ".cts"];
const PACKAGES: [&str; 2] = [
    ".dart_tool/package_config.json",
    ".dart_tool/package_graph.json",
];
/// Dart keeps its compiled test runner here, and to compile it again takes seconds.
const RUNNER: &str = ".dart_tool/dartdev/bin/test/bin";
const MOST_TIME: Duration = Duration::from_secs(300);

/// The code of one database and its tests: a Dart package, or all TypeScript of the project.
pub(super) struct Package {
    pub(super) folder: String,
    pub(super) is_dart: bool,
    pub(super) sources: BTreeSet<String>,
    /// The tests and all files that help them.
    helpers: BTreeSet<String>,
}

impl Package {
    pub(super) fn is_source(&self, file: &str) -> bool {
        if self.is_dart {
            file.ends_with(".dart") && file.starts_with(&graph::join(&self.folder, "lib/"))
        } else {
            is_script(file) && !rewrite::is_of_tests(file)
        }
    }

    /// The tests that can reach the change.
    pub(super) fn tests(&self, loaded: &Loaded) -> Result<BTreeSet<String>, CheckError> {
        if self.is_dart {
            let tests = loaded.dart.tests.get(&self.folder);
            return Ok(tests.cloned().unwrap_or_default());
        }
        let mut tests = verify::scope(loaded)?.tests;
        // One step of a test that draws a screen can send several requests.
        tests.retain(|file| !file.ends_with("x"));
        Ok(js_reach::reached(loaded, &tests).unwrap_or(tests))
    }

    /// The answer of the first file is enough, so the files are read in small groups.
    pub(super) fn asks_a_database(&self, loaded: &Loaded) -> bool {
        const GROUP: usize = 128;
        let files: Vec<&String> = self.sources.iter().collect();
        let sign = |file: &&String| has_sign(&loaded.text(file)?).then_some(());
        files
            .chunks(GROUP)
            .any(|group| !at_once(group, sign).is_empty())
    }

    fn is_helper(&self, file: &str) -> bool {
        if self.is_dart {
            file.ends_with(".dart") && file.starts_with(&graph::join(&self.folder, "test/"))
        } else {
            is_script(file) && rewrite::is_of_tests(file)
        }
    }
}

pub(super) struct Counted {
    pub(super) found: Found,
    pub(super) sites: Vec<Site>,
    pub(super) tests: usize,
}

pub(super) struct Run<'a> {
    pub(super) loaded: &'a Loaded,
    pub(super) bun: &'a Tool,
    pub(super) package: &'a Package,
    pub(super) tests: &'a BTreeSet<String>,
}

pub(super) fn is_script(file: &str) -> bool {
    SCRIPTS.iter().any(|end| file.ends_with(end)) && !file.ends_with(".d.ts")
}

/// Each package with a test.
pub(super) fn packages(loaded: &Loaded) -> Result<Vec<Package>, CheckError> {
    let mut found = Vec::new();
    let mut add = |folder: &str, is_dart| {
        let mut package = Package {
            folder: folder.to_owned(),
            is_dart,
            sources: BTreeSet::new(),
            helpers: BTreeSet::new(),
        };
        let own = loaded
            .listed
            .iter()
            .filter(|file| !work::has_modules_folder(file) && !work::has_dot_folder("", file));
        for file in own {
            if package.is_source(file) {
                package.sources.insert(file.clone());
            } else if package.is_helper(file) {
                package.helpers.insert(file.clone());
            }
        }
        if is_dart
            || package
                .helpers
                .iter()
                .any(|file| test_calls::is_test_file(file))
        {
            found.push(package);
        }
    };
    for folder in loaded.dart.tests.keys() {
        if !dart_test::uses_flutter(&loaded.root.join(folder))? {
            add(folder, true);
        }
    }
    if loaded.has_package {
        add("", false);
    }
    Ok(found)
}

/// The texts of the files that call the database, with the counting in them.
pub(super) fn written(files: &Files, doors: &Doors, sites: &mut Vec<Site>) -> Texts {
    let mut found = Texts::new();
    for (file, read) in files {
        if let Some(text) = rewrite::source(file, read, doors, sites) {
            found.insert(file.clone(), text);
        }
    }
    found
}

/// One Dart program for each worker, with a share of the test files.
fn write_programs(
    folder: &Path,
    files: &[(String, String)],
    library: &str,
    workers: u64,
) -> Result<(), CheckError> {
    let workers = usize::try_from(workers.max(1)).unwrap_or(1);
    for number in 0..workers.min(files.len()) {
        let share = files.iter().skip(number).step_by(workers);
        let share: Vec<_> = share
            .filter_map(|(file, path)| Some((file.strip_prefix("test/")?, path)))
            .collect();
        let mut text = format!("import 'package:test/test.dart';\nimport '{library}';\n");
        for (at, (file, _)) in share.iter().enumerate() {
            text.push_str(&format!("import '../{file}' as t{at};\n"));
        }
        text.push_str("void main() {\n");
        for (at, (file, path)) in share.iter().enumerate() {
            text.push_str(&format!(
                "  group('{file}', () {{\n    setUpAll(() => heFile('{path}'));\n    t{at}.main();\n  }});\n"
            ));
        }
        text.push_str("}\n");
        fs::write(folder.join(format!("part_{number}_test.dart")), text).map_err(io)?;
    }
    Ok(())
}

impl Run<'_> {
    /// `base`: these tests run on the code before the change. `Err`: why the run counts for nothing.
    pub(super) fn count(
        &self,
        written: &Texts,
        sites: Vec<Site>,
        code: &Source,
        base: Option<(&Base, &BTreeSet<String>)>,
    ) -> Result<Result<Counted, String>, CheckError> {
        let (base, asked) = base.unzip();
        let place = TempFolder::create("hard-eng-count")?;
        let logs = place.path().join("log");
        fs::create_dir(&logs).map_err(io)?;
        let text = |file: &String| match base.map(|base| (base, base.files.contains_key(file))) {
            Some((base, true)) => base.text(file),
            _ => self.loaded.text(file),
        };
        let mut texts = written.clone();
        let helpers: Vec<&String> = self.package.helpers.iter().collect();
        texts.extend(at_once(&helpers, |file| {
            Some(((*file).clone(), rewrite::test(file, &text(file)?)?))
        }));
        let is_there = |file: &&String| text(file).is_some();
        let mut tests: BTreeSet<String> = self.tests.iter().filter(is_there).cloned().collect();
        // A name that is no test file comes from a test that a helper defines, so each file can hold it.
        if let Some(asked) = asked.filter(|asked| asked.is_subset(self.tests)) {
            tests.retain(|file| asked.contains(file));
        } else if !self.package.is_dart {
            let edges = graph::script_edges(&self.loaded.root, &self.loaded.listed);
            let mut asking = edges.unknown.clone();
            asking.extend(written.keys().cloned());
            tests = tests
                .intersection(&edges.consumers(asking))
                .cloned()
                .collect();
        }
        let ran = if tests.is_empty() {
            Ok(())
        } else if self.package.is_dart {
            self.dart(place.path(), &texts, written, &tests, base)?
        } else {
            self.scripts(place.path(), &texts, written, &tests)?
        };
        if let Err(why) = ran {
            return Ok(Err(why));
        }
        let mut rows = Vec::new();
        for entry in fs::read_dir(&logs).map_err(io)? {
            rows.push(fs::read_to_string(entry.map_err(io)?.path()).map_err(io)?);
        }
        let names: Vec<String> = sites
            .iter()
            .map(|site| code.name_at(&site.file, site.line))
            .collect();
        let kind = |at: usize| {
            let (site, function) = (sites.get(at)?, names.get(at)?);
            Some(Kind {
                method: &site.method,
                is_read: site.is_read,
                function,
            })
        };
        let found = Found::read(&rows, kind).map_err(|why| {
            CheckError(format!(
                "the calls that the tests wrote down cannot be read: {why}"
            ))
        })?;
        Ok(Ok(Counted {
            found,
            sites,
            tests: tests.len(),
        }))
    }

    /// Bun reads the changed texts from memory, so the tests run in the project itself.
    fn scripts(
        &self,
        place: &Path,
        texts: &Texts,
        written: &Texts,
        tests: &BTreeSet<String>,
    ) -> Result<Result<(), String>, CheckError> {
        let root = &self.loaded.root;
        let full = |file: &String| git::path_text(&root.join(file)).map(str::to_owned);
        let mut all = BTreeMap::new();
        for (file, text) in texts {
            all.insert(full(file)?, text);
        }
        let project = serde_json::json!({
            "sources": self.package.sources.iter().map(full).collect::<Result<Vec<_>, _>>()?,
            "asking": written.keys().map(full).collect::<Result<Vec<_>, _>>()?,
        });
        let texts = serde_json::to_vec(&all).map_err(|error| CheckError(error.to_string()))?;
        fs::write(place.join("texts.json"), texts).map_err(io)?;
        fs::write(place.join("project.json"), project.to_string()).map_err(io)?;
        let counter = place.join("counter.ts");
        fs::write(&counter, SCRIPT_COUNTER).map_err(io)?;
        for (number, (folder, files)) in planted_run::starts(self.loaded, tests)
            .into_iter()
            .enumerate()
        {
            let settings = place.join(format!("bunfig.{number}.json"));
            let settings = work::test_settings_file(self.loaded, folder, settings)?;
            let paths: Vec<String> = files.iter().map(|file| format!("./{file}")).collect();
            let mut command = work::tool_command(&self.bun.fresh_path()?, &root.join(folder));
            command.args(["test", "--no-install", "--parallel-delay=0"]);
            command.arg(format!("--preload={}", git::path_text(&counter)?));
            if let Some(file) = settings {
                command.arg(format!("--config={}", git::path_text(&file)?));
            }
            command
                .env("HARD_ENG_COUNT", place)
                .env("HARD_ENG_ROOT", root);
            let args = work::path_args(&paths);
            let with_workers = |command: &mut Command, workers: u64| {
                command.arg(format!("--parallel={workers}")).args(&args);
            };
            if let Err(why) = self.start(command, with_workers)? {
                return Ok(Err(why));
            }
        }
        Ok(Ok(()))
    }

    /// Dart has no way to read a file from memory, so the tests run in a copy of the project.
    fn dart(
        &self,
        place: &Path,
        texts: &Texts,
        written: &Texts,
        tests: &BTreeSet<String>,
        base: Option<&Base>,
    ) -> Result<Result<(), String>, CheckError> {
        let (root, folder) = (&self.loaded.root, self.package.folder.as_str());
        let Some(name) = dart_jobs::manifest(root, folder)?.0 else {
            return Ok(Err("the package has no name".to_owned()));
        };
        let copy = place.join("tree");
        let put = |file: &str, bytes: &[u8]| -> Result<(), CheckError> {
            let target = copy.join(file);
            if let Some(folder) = target.parent() {
                fs::create_dir_all(folder).map_err(io)?;
            }
            fs::write(target, bytes).map_err(io)
        };
        let lists = self
            .loaded
            .dart
            .packages
            .iter()
            .flat_map(|dir| PACKAGES.iter().map(move |file| graph::join(dir, file)));
        let ignored = prepared::ignored_sources(root)?;
        let listed = self.loaded.listed.iter().cloned();
        for file in listed.chain(ignored).chain(lists) {
            let before = base.and_then(|base| base.files.get(&file));
            if before.is_none()
                && let Some(bytes) = git::read_project_file(root, &file)
            {
                put(&file, &bytes)?;
            }
        }
        for (file, bytes) in base.into_iter().flat_map(|base| &base.files) {
            if let Some(bytes) = bytes {
                put(file, bytes)?;
            }
        }
        let runner = graph::join(folder, RUNNER);
        for entry in fs::read_dir(root.join(&runner))
            .into_iter()
            .flatten()
            .flatten()
        {
            if let (Some(file), Ok(bytes)) = (entry.file_name().to_str(), fs::read(entry.path())) {
                put(&graph::join(&runner, file), &bytes)?;
            }
        }
        let library = format!("package:{name}/{LIBRARY}");
        for (file, text) in texts {
            let original = match base.filter(|base| base.files.contains_key(file)) {
                Some(base) => base.text(file),
                None => self.loaded.text(file),
            };
            let text =
                rewrite::with_import(file, &original.unwrap_or_default(), text.clone(), &library);
            put(file, text.unwrap_or_default().as_bytes())?;
        }
        let lib = graph::join(folder, "lib/");
        // A part that calls the database takes the counter from its library, which can have no call itself.
        for file in self.package.sources.iter().chain(&self.package.helpers) {
            let path = copy.join(file);
            if !texts.contains_key(file)
                && let Ok(text) = fs::read_to_string(&path)
                && text.contains("\npart '")
                && let Some(text) = rewrite::with_import(file, &text, text.clone(), &library)
            {
                fs::write(path, text).map_err(io)?;
            }
        }
        let counter = DART_COUNTER
            .replace("PACKAGE", &name)
            .replace("HELPER", LIBRARY)
            .replace("FOLDER", &lib);
        put(&graph::join(&lib, LIBRARY), counter.as_bytes())?;
        let project = serde_json::json!({ "asking": written.keys().collect::<Vec<_>>() });
        fs::write(place.join("project.json"), project.to_string()).map_err(io)?;
        let sdk = analyzer::dart_sdk(root, None)?;
        let command = || {
            let mut command = work::tool_command(&sdk.dart(), &copy.join(folder));
            if let Some(cache) = std::env::var_os("PUB_CACHE") {
                command.env("PUB_CACHE", cache);
            }
            command
                .args(["--suppress-analytics", "test", "--reporter=failures-only"])
                .env("HARD_ENG_COUNT", place);
            command
        };
        let inside = |file: &String| {
            let inner = file.strip_prefix(folder).unwrap_or(file);
            (inner.trim_start_matches('/').to_owned(), file.clone())
        };
        let files: Vec<(String, String)> = tests.iter().map(inside).collect();
        // To compile a program for each file takes most of the time, so each worker gets one program with its share.
        let programs = copy.join(graph::join(folder, TOGETHER));
        fs::create_dir_all(&programs).map_err(io)?;
        let mut unwritten = Ok(());
        let together = self.start(command(), |command, workers| {
            unwritten = write_programs(&programs, &files, &library, workers);
            command
                .arg(format!("--concurrency={workers}"))
                .arg(TOGETHER);
        })?;
        unwritten?;
        if together.is_ok() {
            return Ok(together);
        }
        // Test files can disturb each other in one program.
        let logs = place.join("log");
        fs::remove_dir_all(&logs).map_err(io)?;
        fs::create_dir(&logs).map_err(io)?;
        self.start(command(), |command, workers| {
            let files = files.iter().map(|(inner, _)| inner);
            command.arg(format!("--concurrency={workers}")).args(files);
        })
    }

    fn start(
        &self,
        mut command: Command,
        with_workers: impl FnOnce(&mut Command, u64),
    ) -> Result<Result<(), String>, CheckError> {
        let folder = self.package.folder.as_str();
        command.envs(work::TEST_ENV);
        let ended =
            booking::run_tests(&self.loaded.root, jobs::DATABASE_CALLS, [folder], |lease| {
                with_workers(&mut command, lease.workers);
                let bound = Bound {
                    deadline: Some(Instant::now() + MOST_TIME),
                    memory: u64::MAX,
                    peak: Arc::default(),
                };
                lease.output_within(command, bound).map_err(io)
            })?;
        Ok(match ended {
            None => Err(format!(
                "the tests did not end in {} seconds with the counting in them",
                MOST_TIME.as_secs()
            )),
            Some(ended) if ended.status.success() => Ok(()),
            Some(ended) => {
                let said = [ended.stdout, ended.stderr].concat();
                work::stat(&crate::check::escaped_output(&said));
                Err("the tests do not pass with the counting in them".to_owned())
            }
        })
    }
}
