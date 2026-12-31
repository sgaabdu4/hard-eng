//! Runs the tests of a package while each call of its database is written down.

use super::doors::{Doors, Files, Texts, at_once, has_sign};
use super::judge::{Found, Kind};
use super::rewrite::{self, Site};
use super::{Base, Source};
use crate::booking::{self, Booking, Bound};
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
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

const SCRIPT_COUNTER: &str = include_str!("counter.ts");
const DART_COUNTER: &str = include_str!("counter.dart");
/// Names the folder where the tests write down their calls.
pub(super) const PLACE: &str = "HARD_ENG_COUNT";
/// The copy of a Dart project.
pub(super) const TREE: &str = "tree";
pub(super) const COUNTER: &str = "hard_eng_counter.ts";
pub(super) const LIBRARY: &str = "hard_eng_counter.dart";
/// Where the programs that hold several test files lie in the copy.
const TOGETHER: &str = "test/hard_eng_count";
const SCRIPTS: [&str; 4] = [".ts", ".tsx", ".mts", ".cts"];
const PACKAGES: [&str; 2] = [
    ".dart_tool/package_config.json",
    ".dart_tool/package_graph.json",
];
/// Dart keeps its compiled test runner here, and to compile it again takes seconds.
const RUNNER: &str = ".dart_tool/dartdev/bin/test/bin";
/// Each process of a test writes its calls into a file here.
const LOGS: &str = "log";
/// And here the paths that it looked at.
pub(super) const READ: &str = "read";
pub(super) const RED: &str = "the tests do not pass with the counting in them";
const MOST_TIME: Duration = Duration::from_secs(300);

/// The code of one database and its tests: a Dart package, or all TypeScript of the project.
pub(super) struct Package {
    pub(super) folder: String,
    pub(super) is_dart: bool,
    pub(super) sources: BTreeSet<String>,
    /// The tests and all files that help them.
    pub(super) helpers: BTreeSet<String>,
}

/// Whether the counter itself asks for this path beside the copy.
pub(super) fn is_own(path: &Path) -> bool {
    [LOGS, READ, "project.json"]
        .iter()
        .any(|own| path.starts_with(own))
}

/// A path that a test file asked for, as one line in `READ`.
pub(super) fn looked_at(place: &Path) -> Result<Vec<(String, String)>, CheckError> {
    let mut found = Vec::new();
    for entry in fs::read_dir(place.join(READ)).map_err(io)? {
        let text = fs::read_to_string(entry.map_err(io)?.path()).map_err(io)?;
        for line in text.lines() {
            found.push(serde_json::from_str(line).map_err(|error| {
                CheckError(format!(
                    "the paths that a test looked at cannot be read: {error}"
                ))
            })?);
        }
    }
    Ok(found)
}

/// Bun loads this file before the tests, and it writes down their calls beside itself.
pub(super) fn count_with(
    command: &mut Command,
    counter: &Path,
    root: &Path,
) -> Result<(), CheckError> {
    let place = counter.parent().unwrap_or(root);
    command
        .arg(format!("--preload={}", git::path_text(counter)?))
        .env(PLACE, place)
        .env("HARD_ENG_ROOT", root);
    Ok(())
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

/// The files with a test that Dart marks as failed. The name of a program can stand before that of the file. Only newer
/// versions of Dart's `test` also list the failed tests at the end.
fn failed_files<'a>(files: &'a [(String, String)], red: Option<&Red>) -> Vec<&'a str> {
    let said = red.map(|red| red.said.as_str()).unwrap_or_default();
    let marked = |line: &'_ str| line.starts_with('+') && line.ends_with(" [E]");
    let named: BTreeSet<&str> = said
        .lines()
        .filter(|line| marked(line))
        .filter_map(|line| {
            let (_, test) = line.split_once(": ")?;
            let of_program = test.split_once("_test.dart: ");
            of_program.map_or(test, |(_, test)| test).split(' ').next()
        })
        .collect();
    let files = files.iter().map(|(inner, _)| inner.as_str());
    files
        .filter(|file| {
            file.strip_prefix("test/")
                .is_some_and(|file| named.contains(file))
        })
        .collect()
}

/// The calls in the code of a package, and that code with the counting in it.
pub(super) struct Written {
    pub(super) sites: Vec<Site>,
    pub(super) texts: Texts,
    pub(super) code: Source,
}

impl Written {
    pub(super) fn read(files: &Files) -> Written {
        let doors = Doors::read(files);
        let (mut sites, mut texts) = (Vec::new(), Texts::new());
        for (file, read) in files {
            if let Some(text) = rewrite::source(file, read, &doors, &mut sites) {
                texts.insert(file.clone(), text);
            }
        }
        let code = if sites.iter().any(|site| site.is_question) {
            Source::read(files)
        } else {
            Source::default()
        };
        Written { sites, texts, code }
    }

    /// The files with a question to the database.
    fn asking(&self) -> BTreeSet<String> {
        let asking = self.sites.iter().filter(|site| site.is_question);
        asking.map(|site| site.file.clone()).collect()
    }

    /// What the tests wrote down in this folder.
    pub(super) fn counted(&self, place: &Path) -> Result<Result<Found, String>, CheckError> {
        let mut rows = Vec::new();
        for entry in fs::read_dir(place.join(LOGS)).map_err(io)? {
            rows.push(fs::read_to_string(entry.map_err(io)?.path()).map_err(io)?);
        }
        // The names are by chance, and the first place that shows a waste is told.
        rows.sort_unstable();
        let names: Vec<String> = self
            .sites
            .iter()
            .map(|site| self.code.name_at(&site.file, site.line))
            .collect();
        let kind = |at: usize| {
            let (site, function) = (self.sites.get(at)?, names.get(at)?);
            Some(Kind {
                method: &site.method,
                is_read: site.is_read,
                is_question: site.is_question,
                groups: &site.groups,
                function,
            })
        };
        Ok(Found::read(&rows, kind)
            .map_err(|why| format!("the calls that the tests wrote down cannot be read: {why}")))
    }
}

fn text_of(loaded: &Loaded, file: &str, base: Option<&Base>) -> Option<String> {
    match base.filter(|base| base.files.contains_key(file)) {
        Some(base) => base.text(file),
        _ => loaded.text(file),
    }
}

/// Why a run does not count, and what the tests said.
pub(super) struct Red {
    pub(super) why: String,
    pub(super) said: String,
}

/// The files of a copy that a project would hold, each with a digest of its bytes.
pub(super) fn written_files(copy: &Path) -> Result<BTreeMap<PathBuf, u64>, CheckError> {
    let mut found = Vec::new();
    let mut open = vec![copy.to_path_buf()];
    while let Some(folder) = open.pop() {
        for entry in fs::read_dir(folder).map_err(io)? {
            let entry = entry.map_err(io)?;
            let kind = entry.file_type().map_err(io)?;
            if entry.file_name().as_encoded_bytes().starts_with(b".") {
                continue;
            }
            if kind.is_dir() {
                open.push(entry.path());
            } else if kind.is_file() {
                found.push(entry.path());
            }
        }
    }
    let digests = at_once(&found, |file| {
        let mut digest = DefaultHasher::new();
        fs::read(file).ok()?.hash(&mut digest);
        Some((file.clone(), digest.finish()))
    });
    Ok(digests.into_iter().collect())
}

/// An empty folder for what the tests write down.
pub(super) fn place() -> Result<TempFolder, CheckError> {
    let place = TempFolder::create("hard-eng-count")?;
    for folder in [LOGS, READ] {
        fs::create_dir(place.path().join(folder)).map_err(io)?;
    }
    Ok(place)
}

impl Run<'_> {
    /// `base`: these tests run on the code before the change. `Err`: why the run counts for nothing.
    pub(super) fn count(
        &self,
        written: &Written,
        base: Option<(&Base, &BTreeSet<String>)>,
    ) -> Result<Result<Found, String>, CheckError> {
        let (base, asked) = base.unzip();
        let place = place()?;
        let is_there = |file: &&String| text_of(self.loaded, file, base).is_some();
        let mut tests: BTreeSet<String> = self.tests.iter().filter(is_there).cloned().collect();
        // A name that is no test file comes from a test that a helper defines, so each file can hold it.
        if let Some(asked) = asked.filter(|asked| asked.is_subset(self.tests)) {
            tests.retain(|file| asked.contains(file));
        } else if !self.package.is_dart {
            let edges = graph::script_edges(
                &self.loaded.root,
                &self.loaded.listed,
                &self.loaded.separate,
            );
            let mut from = edges.unknown.clone();
            from.extend(written.asking());
            tests = tests
                .intersection(&edges.consumers(from))
                .cloned()
                .collect();
        }
        let ran = if tests.is_empty() {
            Ok(())
        } else if self.package.is_dart {
            self.dart(place.path(), written, &tests, base)?
        } else {
            let counter = self.preload(place.path(), written, base)?;
            self.scripts(place.path(), &tests, Some(&counter), None)?
        };
        match ran {
            Ok(()) => written.counted(place.path()),
            Err(red) => {
                if !red.said.is_empty() {
                    work::stat(&red.said);
                }
                Ok(Err(red.why))
            }
        }
    }

    /// The sources with the counting, and the tests with their steps.
    fn texts(&self, written: &Written, base: Option<&Base>) -> Texts {
        let mut texts = written.texts.clone();
        let helpers: Vec<&String> = self.package.helpers.iter().collect();
        let loaded = self.loaded;
        texts.extend(at_once(&helpers, |file| {
            Some((
                (*file).clone(),
                rewrite::test(file, &text_of(loaded, file, base)?)?,
            ))
        }));
        // Each changed script, also one that asks nothing: the folder holds its text of the head.
        if let Some(base) = base {
            for file in base.files.keys().filter(|file| is_script(file)) {
                if !texts.contains_key(file)
                    && let Some(text) = base.text(file)
                {
                    texts.insert(file.clone(), text);
                }
            }
        }
        texts
    }

    /// Bun reads the changed texts from memory, so the tests run in the project itself. The file to load before them.
    pub(super) fn preload(
        &self,
        place: &Path,
        written: &Written,
        base: Option<&Base>,
    ) -> Result<PathBuf, CheckError> {
        let root = &self.loaded.root;
        let full = |file: &String| git::path_text(&root.join(file)).map(str::to_owned);
        let mut all = BTreeMap::new();
        for (file, text) in self.texts(written, base) {
            all.insert(full(&file)?, text);
        }
        let project = serde_json::json!({
            "sources": self.package.sources.iter().map(full).collect::<Result<Vec<_>, _>>()?,
            "asking": written.asking().iter().map(full).collect::<Result<Vec<_>, _>>()?,
        });
        let texts = serde_json::to_vec(&all).map_err(|error| CheckError(error.to_string()))?;
        fs::write(place.join("texts.json"), texts).map_err(io)?;
        fs::write(place.join("project.json"), project.to_string()).map_err(io)?;
        let counter = place.join(COUNTER);
        fs::write(&counter, SCRIPT_COUNTER).map_err(io)?;
        Ok(counter)
    }

    /// Runs these tests, with the counting when there is a file to load before them.
    pub(super) fn scripts(
        &self,
        place: &Path,
        tests: &BTreeSet<String>,
        counter: Option<&Path>,
        held: Option<&Booking<'_>>,
    ) -> Result<Result<(), Red>, CheckError> {
        let root = &self.loaded.root;
        let (mut why, mut said) = (None, String::new());
        for (number, (folder, files)) in planted_run::starts(self.loaded, tests)
            .into_iter()
            .enumerate()
        {
            let settings = place.join(format!("bunfig.{number}.json"));
            let settings = work::test_settings_file(self.loaded, folder, settings)?;
            let paths: Vec<String> = files.iter().map(|file| format!("./{file}")).collect();
            let mut command = work::tool_command(&self.bun.fresh_path()?, &root.join(folder));
            command.args(["test", "--no-install", "--parallel-delay=0"]);
            if let Some(counter) = counter {
                count_with(&mut command, counter, root)?;
            }
            if let Some(file) = settings {
                command.arg(format!("--config={}", git::path_text(&file)?));
            }
            let args = work::path_args(&paths);
            let with_workers = |command: &mut Command, workers: u64| {
                command.arg(format!("--parallel={workers}")).args(&args);
            };
            if let Err(red) = self.start_within(held, command, with_workers)? {
                said.push_str(&red.said);
                why = Some(red.why);
            }
            // To count, one start that fails is enough.
            if why.is_some() && counter.is_some() {
                break;
            }
        }
        Ok(why.map_or(Ok(()), |why| Err(Red { why, said })))
    }

    /// Dart has no way to read a file from memory, so the tests run in a copy of the project. The library of the counter.
    pub(super) fn copy(
        &self,
        place: &Path,
        written: &Written,
        base: Option<&Base>,
    ) -> Result<Result<String, String>, CheckError> {
        let (root, folder) = (&self.loaded.root, self.package.folder.as_str());
        let Some(name) = dart_jobs::manifest(root, folder)?.0 else {
            return Ok(Err("the package has no name".to_owned()));
        };
        let texts = self.texts(written, base);
        let copy = place.join(TREE);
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
        for (file, text) in &texts {
            let original = text_of(self.loaded, file, base);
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
        let project = serde_json::json!({ "asking": written.asking() });
        fs::write(place.join("project.json"), project.to_string()).map_err(io)?;
        Ok(Ok(library))
    }

    fn dart(
        &self,
        place: &Path,
        written: &Written,
        tests: &BTreeSet<String>,
        base: Option<&Base>,
    ) -> Result<Result<(), Red>, CheckError> {
        let library = match self.copy(place, written, base)? {
            Ok(library) => library,
            Err(why) => {
                return Ok(Err(Red {
                    why,
                    said: String::new(),
                }));
            }
        };
        let (root, folder) = (&self.loaded.root, self.package.folder.as_str());
        let copy = place.join(TREE);
        let sdk = analyzer::dart_sdk(root, None)?;
        let command = || {
            let mut command = work::tool_command(&sdk.dart(), &copy.join(folder));
            if let Some(cache) = std::env::var_os("PUB_CACHE") {
                command.env("PUB_CACHE", cache);
            }
            command
                .args(["--suppress-analytics", "test", "--reporter=failures-only"])
                .env(PLACE, place);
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
        // Test files can disturb each other in one program. A file that is red by itself too ends the counting, so those that failed go first.
        let failed = failed_files(&files, together.as_ref().err());
        if !failed.is_empty() && failed.len() < files.len() {
            let alone = self.start(command(), |command, workers| {
                command
                    .arg(format!("--concurrency={workers}"))
                    .args(&failed);
            })?;
            if alone.is_err() {
                return Ok(alone);
            }
        }
        let logs = place.join(LOGS);
        fs::remove_dir_all(&logs).map_err(io)?;
        fs::create_dir(&logs).map_err(io)?;
        self.start(command(), |command, workers| {
            let files = files.iter().map(|(inner, _)| inner);
            command.arg(format!("--concurrency={workers}")).args(files);
        })
    }

    fn start(
        &self,
        command: Command,
        with_workers: impl FnOnce(&mut Command, u64),
    ) -> Result<Result<(), Red>, CheckError> {
        self.start_within(None, command, with_workers)
    }

    /// A run inside of another booking stands on that one. A second booking could wait for the first, which waits for this run.
    fn start_within(
        &self,
        held: Option<&Booking<'_>>,
        mut command: Command,
        with_workers: impl FnOnce(&mut Command, u64),
    ) -> Result<Result<(), Red>, CheckError> {
        let folder = self.package.folder.as_str();
        command.envs(work::TEST_ENV);
        let run = |lease: &Booking<'_>| {
            with_workers(&mut command, lease.workers);
            let bound = Bound {
                deadline: Some(Instant::now() + MOST_TIME),
                memory: u64::MAX,
                peak: Arc::default(),
            };
            lease.output_within(command, bound).map_err(io)
        };
        let ended = match held {
            Some(lease) => run(lease),
            None => {
                booking::run_tests(&self.loaded.root, jobs::DATABASE_CALLS, [folder], |lease| {
                    run(lease)
                })
            }
        }?;
        Ok(match ended {
            None => Err(Red {
                why: format!(
                    "the tests did not end in {} seconds with the counting in them",
                    MOST_TIME.as_secs()
                ),
                said: String::new(),
            }),
            Some(ended) if ended.status.success() => Ok(()),
            Some(ended) => {
                let said = [ended.stdout, ended.stderr].concat();
                Err(Red {
                    why: RED.to_owned(),
                    said: crate::git::escaped(&said),
                })
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Red, failed_files};

    #[test]
    fn only_the_files_that_dart_marks_as_failed_are_named() {
        let files = [
            "test/a_test.dart",
            "test/deep/a_test.dart",
            "test/b_test.dart",
        ];
        let files = files.map(|file| (file.to_owned(), format!("app/{file}")));
        let red = |said: &str| Red {
            why: String::new(),
            said: said.to_owned(),
        };
        let listed = red(
            "+0 -1: test/together/part_0_test.dart: deep/a_test.dart adds one [E]\n  Expected: <2>\n  test/a_test.dart 2:35  main.<fn>\n+3 -2: b_test.dart group: adds [E]\n+3 -2: Some tests failed.\n",
        );
        assert_eq!(
            failed_files(&files, Some(&listed)),
            ["test/deep/a_test.dart", "test/b_test.dart"]
        );
        for said in [
            "",
            "Failed to load",
            "+0 -1: loading test/together/part_0_test.dart [E]\n",
            "  the text a_test.dart of a test [E]\n",
        ] {
            assert!(failed_files(&files, Some(&red(said))).is_empty());
        }
        assert!(failed_files(&files, None).is_empty());
    }
}
