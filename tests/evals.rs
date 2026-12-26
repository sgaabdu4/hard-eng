mod command;
mod scratch;
mod sealed;
mod support;

use command::program;
use hard_eng::tools::sha256_hex;
use scratch::scratch;
use sealed::own_git;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use support::write;

type Tested = Result<(), Box<dyn Error>>;

const EVAL: &str = "evals/reply/hard-eng-eval.json";
const RECORD: &str = "evals/reply/hard-eng-eval-record.json";
const PROMPT: &str = "src/reply/prompt.ts";
const CHECKS: u64 = 10;

/// A project with one AI feature. `project` is the folder of the project in the repository.
struct Lab {
    top: PathBuf,
    root: PathBuf,
    base: String,
    /// The global Git settings of the person.
    settings: Option<PathBuf>,
}

struct Said {
    code: Option<i32>,
    out: String,
    err: String,
}

impl Said {
    fn refuses(&self, word: &str, part: &str) {
        assert_eq!(self.code, Some(1), "{}{}", self.out, self.err);
        let start = format!("{word}: ");
        let line = self.err.lines().find(|line| line.starts_with(&start));
        let line = line.unwrap_or_default();
        assert!(line.contains(part), "{word} {part:?} not in {}", self.err);
        assert!(line.contains("Next step: "), "{line}");
    }

    fn passes(&self, part: &str) {
        assert_eq!(self.code, Some(0), "{}{}", self.out, self.err);
        assert!(self.out.contains(part), "{part:?} not in {}", self.out);
    }
}

fn is_held_out(feature: &str, case: &str) -> bool {
    let hash = sha256_hex(format!("{feature}/{case}").as_bytes());
    hash.get(..2).is_some_and(|byte| byte < "4d")
}

fn names() -> impl Iterator<Item = String> {
    (1..=40).map(|number| format!("case-{number}"))
}

fn first_held_out() -> Result<String, Box<dyn Error>> {
    Ok(names()
        .find(|name| is_held_out("reply", name))
        .ok_or("no held-out case")?)
}

/// Three runs in which each case passes `passed` checks, except the ones that `odd` names.
fn cases(passed: u64, odd: &[(&str, [u64; 3])]) -> BTreeMap<String, Value> {
    names()
        .map(|name| {
            let own = odd.iter().find(|(odd, _)| *odd == name);
            let runs = own.map_or([passed; 3], |(_, runs)| *runs);
            (name, json!({"of": CHECKS, "runs": runs}))
        })
        .collect()
}

fn eval(floors: Value) -> Value {
    json!({
        "schema_version": 1,
        "feature": "reply",
        "model": "model-a",
        "effort": "low",
        "files": ["src/reply/send.ts", PROMPT, "evals/reply/cases.json"],
        "score": "bun evals/reply/score.ts",
        "floors": floors,
    })
}

fn floors() -> Value {
    json!({"test_per_1000": {"least": 500}, "p95_ms": {"most": 4000}})
}

impl Lab {
    fn new(name: &str) -> Result<Lab, Box<dyn Error>> {
        Lab::inside(name, "")
    }

    /// The feature is measured at the base with 9 of 10 checks in each case.
    fn inside(name: &str, folder: &str) -> Result<Lab, Box<dyn Error>> {
        let mut lab = Lab::unmeasured(name, folder)?;
        lab.measure(cases(9, &[]))?;
        lab.base = lab.commit("measured")?;
        Ok(lab)
    }

    fn unmeasured(name: &str, folder: &str) -> Result<Lab, Box<dyn Error>> {
        let top = scratch(name)?.join("repo");
        let root = if folder.is_empty() {
            top.clone()
        } else {
            top.join(folder)
        };
        fs::create_dir_all(&root)?;
        let lab = Lab {
            top,
            root,
            base: String::new(),
            settings: None,
        };
        lab.git(&["init", "-q"])?;
        lab.put("src/reply/send.ts", "export const send = 1;\n")?;
        lab.put(PROMPT, "export const prompt = \"Answer the question.\";\n")?;
        lab.put("evals/reply/cases.json", "[]\n")?;
        lab.put("src/other.ts", "export const other = 1;\n")?;
        lab.put(EVAL, &eval(floors()).to_string())?;
        let base = lab.commit("base")?;
        Ok(Lab { base, ..lab })
    }

    fn put(&self, file: &str, text: &str) -> Tested {
        write(&self.root, file, text)
    }

    fn git(&self, args: &[&str]) -> Result<String, Box<dyn Error>> {
        let mut git = own_git(&self.top);
        if let Some(file) = &self.settings {
            git.env("GIT_CONFIG_GLOBAL", file);
        }
        let out = git.args(args).output()?;
        assert!(out.status.success(), "{args:?} {out:?}");
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    }

    fn commit(&self, message: &str) -> Result<String, Box<dyn Error>> {
        self.git(&["add", "-A"])?;
        self.git(&["commit", "-q", "--allow-empty", "-m", message])?;
        self.git(&["rev-parse", "HEAD"])
    }

    fn eval(&self, words: &[&str]) -> Result<Said, Box<dyn Error>> {
        let mut program = program()?;
        if let Some(file) = &self.settings {
            program.env("GIT_CONFIG_GLOBAL", file);
        }
        let out = program
            .arg("eval")
            .args(words)
            .current_dir(&self.root)
            .output()?;
        Ok(Said {
            code: out.status.code(),
            out: String::from_utf8(out.stdout)?,
            err: String::from_utf8(out.stderr)?,
        })
    }

    fn digest(&self) -> Result<String, Box<dyn Error>> {
        let said = self.eval(&["--feature", "reply"])?;
        said.passes("Next step: ");
        let start = said.out.split("has the digest ").nth(1);
        let digest = start.and_then(|rest| rest.split_whitespace().next());
        let digest = digest.ok_or("no digest")?;
        Ok(digest.to_owned())
    }

    fn take(&self, marks: &str) -> Result<Said, Box<dyn Error>> {
        let file = self.top.with_file_name("marks.json");
        fs::write(&file, marks)?;
        let file = hard_eng::git::path_text(&file)?.to_owned();
        self.eval(&["--feature", "reply", "--marks", &file])
    }

    fn measure_with(&self, cases: BTreeMap<String, Value>, p95: u64) -> Tested {
        let marks = json!({"digest": self.digest()?, "cases": cases, "measured": {"p95_ms": p95}});
        self.take(&marks.to_string())?.passes("reply");
        Ok(())
    }

    fn measure(&self, cases: BTreeMap<String, Value>) -> Tested {
        self.measure_with(cases, 3000)
    }

    fn change_prompt(&self) -> Tested {
        self.put(PROMPT, "export const prompt = \"Answer in one line.\";\n")
    }

    fn judged(&self) -> Result<Said, Box<dyn Error>> {
        self.commit("change")?;
        self.eval(&["--base", &self.base])
    }
}

#[test]
fn a_changed_prompt_with_the_old_record_is_stale_until_it_is_measured() -> Tested {
    let lab = Lab::new("evals-stale")?;
    lab.change_prompt()?;
    lab.judged()?.refuses("eval-stale", PROMPT);
    lab.measure(cases(9, &[]))?;
    lab.judged()?.passes("reply");
    Ok(())
}

#[test]
fn a_changed_model_or_effort_or_file_list_is_stale_and_a_stricter_floor_is_not() -> Tested {
    let lab = Lab::new("evals-settings")?;
    let mut stricter = eval(floors());
    stricter["floors"]["p95_ms"]["most"] = json!(3500);
    lab.put(EVAL, &stricter.to_string())?;
    lab.judged()?.passes("reply");
    for (field, value) in [
        ("model", json!("model-b")),
        ("effort", json!("high")),
        ("score", json!("bun other.ts")),
        ("files", json!([PROMPT, "src/other.ts"])),
    ] {
        let mut changed = eval(floors());
        changed[field] = value;
        lab.put(EVAL, &changed.to_string())?;
        lab.judged()?.refuses("eval-stale", field);
    }
    Ok(())
}

#[test]
fn a_feature_that_was_declared_and_never_measured_is_refused() -> Tested {
    let lab = Lab::unmeasured("evals-never", "")?;
    lab.judged()?.passes("no feature");
    lab.change_prompt()?;
    lab.judged()?.refuses("eval-stale", "was never measured");
    Ok(())
}

#[test]
fn a_change_that_touches_no_file_of_the_feature_is_silent_about_it() -> Tested {
    let lab = Lab::new("evals-untouched")?;
    lab.put("src/other.ts", "export const other = 2;\n")?;
    lab.judged()?.passes("no feature");
    Ok(())
}

#[test]
fn an_old_stale_record_does_not_stop_a_change_elsewhere() -> Tested {
    let mut lab = Lab::new("evals-old-stale")?;
    lab.change_prompt()?;
    lab.base = lab.commit("stale at the base")?;
    lab.put("src/other.ts", "export const other = 2;\n")?;
    lab.judged()?.passes("no feature");
    lab.put("src/reply/send.ts", "export const send = 2;\n")?;
    lab.judged()?.refuses("eval-stale", PROMPT);
    Ok(())
}

#[test]
fn a_held_out_score_below_the_base_minus_its_noise_is_worse() -> Tested {
    let lab = Lab::new("evals-worse")?;
    lab.change_prompt()?;
    let case = first_held_out()?;
    lab.measure(cases(9, &[(&case, [8, 8, 8])]))?;
    lab.judged()?.passes("reply");
    lab.measure(cases(9, &[(&case, [8, 8, 7])]))?;
    lab.judged()?.refuses("eval-worse", "noise 1");
    Ok(())
}

#[test]
fn the_noise_of_the_base_counts_and_a_wide_noise_of_the_change_gives_no_margin() -> Tested {
    let mut lab = Lab::new("evals-noise")?;
    let case = first_held_out()?;
    lab.change_prompt()?;
    lab.measure(cases(9, &[(&case, [9, 0, 0])]))?;
    lab.judged()?.refuses("eval-worse", "noise 1");
    lab.measure(cases(9, &[(&case, [9, 5, 7])]))?;
    lab.base = lab.commit("a base with noise 4")?;
    lab.put(PROMPT, "export const prompt = \"Answer in two lines.\";\n")?;
    lab.measure(cases(9, &[(&case, [3, 3, 3])]))?;
    lab.judged()?.passes("reply");
    lab.measure(cases(9, &[(&case, [3, 3, 2])]))?;
    lab.judged()?.refuses("eval-worse", "noise 4");
    Ok(())
}

#[test]
fn a_loss_in_the_train_cases_alone_is_told_and_does_not_stop() -> Tested {
    let lab = Lab::new("evals-train")?;
    lab.change_prompt()?;
    let train = names()
        .find(|name| !is_held_out("reply", name))
        .ok_or("no train case")?;
    lab.measure(cases(9, &[(&train, [0, 0, 0])]))?;
    lab.judged()?.passes("train");
    Ok(())
}

#[test]
fn a_missed_floor_is_refused_also_with_no_base_record() -> Tested {
    let lab = Lab::unmeasured("evals-floor", "")?;
    lab.measure_with(cases(9, &[]), 4001)?;
    lab.judged()?.refuses("eval-floor", "p95_ms");
    lab.measure_with(cases(4, &[]), 4000)?;
    lab.judged()?.refuses("eval-floor", "test_per_1000");
    lab.measure_with(cases(5, &[]), 4000)?;
    lab.judged()?.passes("reply");
    Ok(())
}

#[test]
fn a_loosened_or_removed_floor_is_refused() -> Tested {
    let lab = Lab::new("evals-loose")?;
    for (floors, name) in [
        (
            json!({"test_per_1000": {"least": 499}, "p95_ms": {"most": 4000}}),
            "test_per_1000",
        ),
        (
            json!({"test_per_1000": {"least": 500}, "p95_ms": {"most": 4001}}),
            "p95_ms",
        ),
        (
            json!({"test_per_1000": {"least": 500}, "p95_ms": {"least": 1}}),
            "p95_ms",
        ),
        (json!({"test_per_1000": {"least": 500}}), "p95_ms"),
    ] {
        lab.put(EVAL, &eval(floors).to_string())?;
        lab.judged()?.refuses("eval-floor", name);
    }
    Ok(())
}

#[test]
fn a_held_out_case_that_is_gone_or_has_fewer_checks_is_refused() -> Tested {
    let lab = Lab::new("evals-cases")?;
    let case = first_held_out()?;
    lab.change_prompt()?;
    let mut less = cases(9, &[]);
    less.remove(&case);
    lab.measure(less)?;
    lab.judged()?.refuses("eval-cases", &case);
    let mut fewer = cases(9, &[]);
    fewer.insert(case.clone(), json!({"of": 9, "runs": [9, 9, 9]}));
    lab.measure(fewer)?;
    lab.judged()?.refuses("eval-cases", &case);
    Ok(())
}

#[test]
fn a_held_out_case_with_more_checks_is_left_out_of_the_comparison_and_named() -> Tested {
    let lab = Lab::new("evals-more-checks")?;
    let case = first_held_out()?;
    lab.change_prompt()?;
    let mut more = cases(9, &[]);
    more.insert(case.clone(), json!({"of": 20, "runs": [9, 9, 9]}));
    lab.measure(more)?;
    lab.judged()?.passes(&case);
    Ok(())
}

#[test]
fn a_feature_goes_only_together_with_its_files() -> Tested {
    let lab = Lab::new("evals-gone")?;
    fs::remove_dir_all(lab.root.join("evals"))?;
    lab.judged()?.refuses("eval-missing", "src/reply/send.ts");
    fs::remove_dir_all(lab.root.join("src/reply"))?;
    let said = lab.judged()?;
    said.passes("p95_ms at most 4000, test_per_1000 at least 500");
    Ok(())
}

#[test]
fn a_feature_whose_files_moved_does_not_lose_its_floors() -> Tested {
    let lab = Lab::new("evals-moved")?;
    fs::rename(lab.root.join("src/reply"), lab.root.join("src/answer"))?;
    fs::remove_dir_all(lab.root.join("evals"))?;
    lab.judged()?
        .refuses("eval-missing", "src/answer/prompt.ts");
    let mut renamed = eval(json!({"test_per_1000": {"least": 0}}));
    renamed["feature"] = json!("answer");
    renamed["files"] = json!(["src/answer/send.ts", "src/answer/prompt.ts"]);
    lab.put("evals/answer/hard-eng-eval.json", &renamed.to_string())?;
    lab.judged()?
        .refuses("eval-missing", "src/answer/prompt.ts");
    Ok(())
}

#[test]
fn a_new_file_with_a_very_short_text_is_no_moved_one() -> Tested {
    let lab = Lab::new("evals-short")?;
    fs::remove_dir_all(lab.root.join("src/reply"))?;
    fs::remove_dir_all(lab.root.join("evals"))?;
    lab.put("src/new.json", "[]\n")?;
    lab.judged()?.passes("is gone, with the floors");
    Ok(())
}

/// The same text stood at both places before, so nothing moved.
#[test]
fn a_file_that_equals_one_of_a_feature_that_is_gone_is_not_that_feature() -> Tested {
    let mut lab = Lab::unmeasured("evals-equal", "")?;
    lab.put(
        "src/copy.ts",
        "export const prompt = \"Answer the question.\";\n",
    )?;
    lab.base = lab.commit("a copy")?;
    fs::remove_dir_all(lab.root.join("src/reply"))?;
    fs::remove_dir_all(lab.root.join("evals"))?;
    lab.judged()?.passes("is gone, with the floors");
    Ok(())
}

#[test]
fn an_eval_that_goes_because_another_one_took_its_files_is_named() -> Tested {
    let mut lab = Lab::new("evals-taken")?;
    let mut second = eval(json!({"test_per_1000": {"least": 0}}));
    second["feature"] = json!("second");
    lab.put("evals/second/hard-eng-eval.json", &second.to_string())?;
    lab.base = lab.commit("second")?;
    fs::remove_file(lab.root.join(EVAL))?;
    fs::remove_file(lab.root.join(RECORD))?;
    lab.judged()?
        .passes("reply: its eval evals/reply/hard-eng-eval.json is gone");
    Ok(())
}

#[test]
fn a_feature_with_a_new_name_does_not_leave_its_base_behind() -> Tested {
    let lab = Lab::new("evals-new-name")?;
    let mut renamed = eval(json!({"test_per_1000": {"least": 0}}));
    renamed["feature"] = json!("answer");
    lab.put(EVAL, &renamed.to_string())?;
    lab.judged()?.refuses("eval-missing", "src/reply/send.ts");
    Ok(())
}

#[test]
fn a_record_that_is_gone_while_its_eval_stays_is_refused() -> Tested {
    let lab = Lab::new("evals-record-gone")?;
    fs::remove_file(lab.root.join(RECORD))?;
    lab.judged()?.refuses("eval-stale", "was never measured");
    Ok(())
}

#[test]
fn two_features_that_share_a_file_are_judged_apart_and_a_moved_eval_keeps_its_base() -> Tested {
    let mut lab = Lab::new("evals-shared")?;
    let mut second = eval(floors());
    second["feature"] = json!("title");
    second["files"] = json!([PROMPT]);
    lab.put("evals/title/hard-eng-eval.json", &second.to_string())?;
    lab.commit("second")?;
    lab.eval(&["--base", &lab.base])?
        .refuses("eval-stale", "evals/title");
    lab.base = lab.commit("base")?;
    fs::rename(lab.root.join("evals/reply"), lab.root.join("evals/answer"))?;
    let mut moved = eval(floors());
    moved["files"] = json!(["src/reply/send.ts", PROMPT, "evals/answer/cases.json"]);
    lab.put("evals/answer/hard-eng-eval.json", &moved.to_string())?;
    lab.measure(cases(5, &[]))?;
    lab.judged()?.refuses("eval-worse", "evals/answer");
    Ok(())
}

#[test]
fn an_eval_that_the_program_cannot_read_is_refused_by_name() -> Tested {
    let lab = Lab::new("evals-unread")?;
    let with = |field: &str, value: Value| {
        let mut changed = eval(floors());
        changed[field] = value;
        changed.to_string()
    };
    for (text, part) in [
        ("{".to_owned(), EVAL),
        (with("schema_version", json!(2)), "schema_version"),
        (with("feature", json!("")), "feature"),
        (with("model", json!(" ")), "model"),
        (with("effort", json!("low\u{1}")), "effort"),
        (with("score", json!("")), "score"),
        (with("files", json!([PROMPT, RECORD])), "its own record"),
        (
            eval(floors())
                .to_string()
                .replace("\"p95_ms\":", "\"test_per_1000\":{\"least\":1},\"p95_ms\":"),
            "stands two times",
        ),
        (with("other", json!(1)), "other"),
        (with("files", json!([])), "files"),
        (with("files", json!([PROMPT, PROMPT])), PROMPT),
        (with("files", json!(["../outside.ts"])), "../outside.ts"),
        (with("files", json!(["src/none.ts"])), "src/none.ts"),
        (
            with("floors", json!({"p95_ms": {"most": 1}})),
            "test_per_1000",
        ),
        (
            with("floors", json!({"test_per_1000": {"most": 1}})),
            "test_per_1000",
        ),
    ] {
        lab.put(EVAL, &text)?;
        lab.judged()?.refuses("eval-unreadable", part);
    }
    lab.put(EVAL, &eval(floors()).to_string())?;
    lab.put(
        "evals/second/hard-eng-eval.json",
        &eval(floors()).to_string(),
    )?;
    lab.judged()?.refuses("eval-unreadable", "two evals");
    Ok(())
}

#[test]
fn a_damaged_record_is_refused() -> Tested {
    let lab = Lab::new("evals-damaged")?;
    let good = fs::read_to_string(lab.root.join(RECORD))?;
    let mut above: Value = serde_json::from_str(&good)?;
    above["cases"]["case-1"]["runs"] = json!([11, 9, 9]);
    let twice = good.replacen("\"case-1\":", "\"case-2\":", 1);
    assert_ne!(twice, good);
    let version = good.replacen("\"schema_version\": 1", "\"schema_version\": 2", 1);
    for (text, part) in [
        ("{}".to_owned(), "missing field"),
        (version, "schema_version"),
        (above.to_string(), "case-1"),
        (twice, "case-2"),
    ] {
        lab.put(RECORD, &text)?;
        lab.judged()?.refuses("eval-unreadable", part);
    }
    Ok(())
}

/// Both changes hold a fresh record, and nobody measured the two together.
#[test]
fn two_measured_changes_of_one_feature_never_join_in_silence() -> Tested {
    let lab = Lab::new("evals-join")?;
    lab.git(&["checkout", "-q", "-b", "one"])?;
    lab.change_prompt()?;
    lab.measure(cases(9, &[]))?;
    lab.judged()?.passes("reply");
    lab.git(&["checkout", "-q", "-b", "two", &lab.base])?;
    lab.put("src/reply/send.ts", "export const send = 2;\n")?;
    lab.measure(cases(9, &[]))?;
    lab.judged()?.passes("reply");
    let joined = own_git(&lab.top).args(["merge", "-q", "one"]).output()?;
    assert_eq!(joined.status.code(), Some(1), "{joined:?}");
    lab.git(&["checkout", "-q", "--ours", "--", "."])?;
    let ours = lab.root.join(RECORD);
    let mut forged: Value = serde_json::from_str(&fs::read_to_string(&ours)?)?;
    forged["on"]["files"][PROMPT] = json!(lab.git(&["hash-object", PROMPT])?);
    lab.put(RECORD, &forged.to_string())?;
    lab.judged()?.refuses("eval-unreadable", "digest");
    Ok(())
}

#[test]
fn marks_are_taken_only_for_the_files_that_they_measured() -> Tested {
    let lab = Lab::new("evals-marks")?;
    let digest = lab.digest()?;
    let before = fs::read_to_string(lab.root.join(RECORD))?;
    let marks = |digest: &str, cases: Value, measured: Value| {
        json!({"digest": digest, "cases": cases, "measured": measured}).to_string()
    };
    let good = || json!(cases(9, &[]));
    let p95 = || json!({"p95_ms": 1});
    let one = |of: u64, runs: Value| {
        let mut all = cases(9, &[]);
        all.insert("case-1".into(), json!({"of": of, "runs": runs}));
        json!(all)
    };
    let all = |runs: usize| {
        let case = json!({"of": CHECKS, "runs": vec![9; runs]});
        names()
            .map(|name| (name, case.clone()))
            .collect::<BTreeMap<_, _>>()
    };
    let mut odd_name = all(3);
    odd_name.insert("a case".into(), json!({"of": 1, "runs": [1, 1, 1]}));
    let many_cases: BTreeMap<_, _> = (0..=100_000)
        .map(|number| (format!("c{number}"), json!({"of": 1, "runs": [1, 1, 1]})))
        .collect();
    let (two_runs, odd_name) = (json!(all(2)), json!(odd_name));
    let (many_runs, many_cases) = (json!(all(1001)), json!(many_cases));
    for (text, part) in [
        (marks(&digest, one(10, json!([9, 9])), p95()), "case-1"),
        (marks(&digest, one(10, json!([9, 9, 11])), p95()), "case-1"),
        (marks(&digest, one(0, json!([0, 0, 0])), p95()), "case-1"),
        (
            marks(&digest, one(1_000_001, json!([9, 9, 9])), p95()),
            "case-1",
        ),
        (marks(&digest, json!({}), p95()), "held-out"),
        (marks(&digest, two_runs, p95()), "at least 3"),
        (marks(&digest, odd_name, p95()), "no name"),
        (marks(&digest, many_runs, p95()), "1000 runs"),
        (marks(&digest, many_cases, p95()), "100000 cases"),
        (marks(&digest, good(), json!({})), "p95_ms"),
        ("[]".to_owned(), "marks"),
    ] {
        let said = lab.take(&text)?;
        assert_eq!(said.code, Some(1), "{}", said.out);
        assert!(said.err.contains(part), "{part:?} not in {}", said.err);
        assert!(said.err.contains("Next step: "), "{}", said.err);
    }
    lab.change_prompt()?;
    let said = lab.take(&marks(&digest, good(), p95()))?;
    assert_eq!(said.code, Some(1), "{}", said.out);
    assert!(said.err.contains("other files"), "{}", said.err);
    assert_eq!(fs::read_to_string(lab.root.join(RECORD))?, before);
    Ok(())
}

#[test]
fn the_marks_of_the_base_given_again_are_named() -> Tested {
    let lab = Lab::new("evals-same-marks")?;
    lab.change_prompt()?;
    lab.measure(cases(9, &[]))?;
    lab.judged()?.passes("every mark equals the base");
    Ok(())
}

#[test]
fn a_file_that_the_eval_no_longer_lists_is_named() -> Tested {
    let lab = Lab::new("evals-dropped")?;
    let mut less = eval(floors());
    less["files"] = json!(["src/reply/send.ts", "evals/reply/cases.json"]);
    lab.put(EVAL, &less.to_string())?;
    lab.measure(cases(9, &[]))?;
    lab.judged()?.passes(&format!("no longer lists {PROMPT}"));
    Ok(())
}

#[test]
fn a_project_in_a_folder_reads_its_own_evals_only() -> Tested {
    let lab = Lab::inside("evals-folder", "apps/one [a]")?;
    write(&lab.top, "other/hard-eng-eval.json", "{")?;
    lab.judged()?.passes("no feature");
    lab.change_prompt()?;
    lab.judged()?.refuses("eval-stale", PROMPT);
    lab.measure(cases(9, &[]))?;
    lab.judged()?.passes("reply");
    Ok(())
}

#[test]
fn a_listed_file_with_a_strange_name_or_other_line_ends_on_disk_is_measured() -> Tested {
    let lab = Lab::new("evals-names")?;
    lab.put(".gitattributes", "*.ts text eol=crlf\n")?;
    lab.put("src/reply/ü x.ts", "export const x = 1;\r\n")?;
    let mut more = eval(floors());
    more["files"] = json!([PROMPT, "src/reply/%C3%BC x.ts"]);
    lab.put(EVAL, &more.to_string())?;
    lab.measure(cases(9, &[]))?;
    lab.judged()?.passes("reply");
    Ok(())
}

/// `git add` keeps the line ends of a file that the index already holds with CRLF.
#[test]
fn a_file_that_stands_with_crlf_in_the_repository_gets_a_record_that_is_fresh() -> Tested {
    for (number, setting) in ["true", "input"].iter().enumerate() {
        let mut lab = Lab::unmeasured(&format!("evals-crlf-{number}"), "")?;
        lab.put(PROMPT, "export const a = 1;\r\nexport const b = 2;\r\n")?;
        lab.commit("crlf")?;
        lab.settings = Some(lab.top.with_file_name("gitconfig"));
        fs::write(
            lab.top.with_file_name("gitconfig"),
            format!("[core]\n\tautocrlf = {setting}\n"),
        )?;
        lab.measure(cases(9, &[]))?;
        lab.judged()?.passes("reply");
        lab.put(PROMPT, "export const a = 3;\r\nexport const b = 2;\r\n")?;
        lab.measure(cases(9, &[]))?;
        lab.judged()?.passes("reply");
        assert_eq!(lab.git(&["status", "--porcelain"])?, "");
    }
    Ok(())
}

/// `git add` of the person follows these settings, so the marks must be of the same bytes.
#[test]
fn the_own_git_settings_of_the_person_count_for_the_measured_bytes() -> Tested {
    let lab = Lab::new("evals-person-git")?;
    let settings = lab.top.with_file_name("gitconfig");
    fs::write(&settings, "[core]\n\tautocrlf = true\n")?;
    lab.put(PROMPT, "export const prompt = \"One line.\";\r\n")?;
    let ask = || -> Result<String, Box<dyn Error>> {
        let out = program()?
            .args(["eval", "--feature", "reply"])
            .env("GIT_CONFIG_GLOBAL", &settings)
            .current_dir(&lab.root)
            .output()?;
        assert!(out.status.success(), "{out:?}");
        Ok(String::from_utf8(out.stdout)?)
    };
    let before = ask()?;
    lab.put(PROMPT, "export const prompt = \"One line.\";\n")?;
    assert_eq!(before, ask()?);
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_listed_file_that_is_a_link_is_refused() -> Tested {
    let lab = Lab::new("evals-link")?;
    fs::remove_file(lab.root.join(PROMPT))?;
    std::os::unix::fs::symlink("send.ts", lab.root.join(PROMPT))?;
    lab.judged()?.refuses("eval-unreadable", PROMPT);
    Ok(())
}

#[test]
fn a_wrong_command_line_changes_nothing() -> Tested {
    let lab = Lab::new("evals-usage")?;
    for words in [
        &[][..],
        &["--feature"],
        &["--feature", "reply", "--base", "HEAD"],
        &["--marks", "x"],
        &["--base", "HEAD", "--base", "HEAD"],
    ] {
        let said = lab.eval(words)?;
        assert_eq!(said.code, Some(2), "{words:?} {}", said.out);
        assert!(said.err.contains("usage: hard-eng eval"), "{}", said.err);
    }
    let said = lab.eval(&["--feature", "none"])?;
    assert_eq!(said.code, Some(1));
    assert!(said.err.contains("none"), "{}", said.err);
    Ok(())
}

/// The digest is only a question about the files, so it adds nothing to the store of the project.
#[test]
fn a_digest_leaves_the_objects_of_the_project_as_they_are() -> Tested {
    let lab = Lab::new("evals-objects")?;
    lab.put(
        PROMPT,
        "export const prompt = \"A text that no commit holds.\";\n",
    )?;
    let before = lab.git(&["count-objects", "-v"])?;
    lab.digest()?;
    assert_eq!(lab.git(&["count-objects", "-v"])?, before);
    Ok(())
}

#[test]
fn a_listed_file_with_an_odd_name_or_an_ignored_one_is_measured() -> Tested {
    for (number, name) in ["%3Ax.ts", "ignored.ts"].iter().enumerate() {
        let lab = Lab::unmeasured(&format!("evals-odd-{number}"), "")?;
        lab.put(".gitignore", "ignored.ts\n")?;
        lab.put(&name.replace("%3A", ":"), "export const a = \"one\";\n")?;
        let mut own = eval(floors());
        own["files"] = json!([name]);
        lab.put(EVAL, &own.to_string())?;
        lab.measure(cases(9, &[]))?;
    }
    Ok(())
}

#[test]
fn a_listed_file_outside_of_a_sparse_checkout_is_measured() -> Tested {
    let lab = Lab::new("evals-sparse")?;
    lab.git(&["sparse-checkout", "set", "evals"])?;
    for file in ["src/reply/send.ts", PROMPT] {
        lab.put(file, "export const a = \"one\";\n")?;
    }
    lab.measure(cases(9, &[]))
}

#[test]
fn a_changed_listed_file_that_the_index_hides_is_refused_by_name() -> Tested {
    for mark in ["skip-worktree", "assume-unchanged"] {
        let lab = Lab::new(&format!("evals-{mark}"))?;
        lab.git(&["update-index", &format!("--{mark}"), PROMPT])?;
        lab.change_prompt()?;
        let said = lab.eval(&["--feature", "reply"])?;
        assert_eq!(said.code, Some(1), "{}{}", said.out, said.err);
        let told = format!("The first is {PROMPT}, marked {mark}. Next step: ");
        assert!(said.err.contains(&told), "{}", said.err);
    }
    Ok(())
}
