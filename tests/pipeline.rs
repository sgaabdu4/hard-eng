mod command;
mod scratch;

use hard_eng::pipeline::{Fault, judge};
use std::error::Error;
use std::fs;

const HOSTS: [&str; 2] = ["check", "verify"];
const VERIFY: &str = "verify:\n  needs: []\n  script: [hard-eng verify]\n";

/// A pipeline with these top keys and these more keys of the job `check`.
fn pipeline(top: &str, check: &str) -> String {
    format!("{top}check:\n  needs: []\n{check}{VERIFY}")
}

fn script(lines: &str) -> String {
    let lines: String = lines.lines().map(|line| format!("    {line}\n")).collect();
    pipeline("", &format!("  script:\n  - |\n{lines}"))
}

fn faults(yaml: &str) -> Vec<String> {
    judge(yaml, &HOSTS).iter().map(Fault::to_string).collect()
}

fn refuses(rows: &[(String, &str)]) {
    let mut wrong = Vec::new();
    for (yaml, part) in rows {
        let found = faults(yaml);
        if !found.iter().any(|fault| fault.contains(part)) {
            wrong.push(format!("{yaml}\n  expected {part:?}\n  found {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn passes(rows: &[String]) {
    for yaml in rows {
        assert_eq!(faults(yaml), Vec::<String>::new(), "{yaml}");
    }
}

fn sets(name: &str) -> String {
    format!("forbidden-variable: job `check` sets `{name}`")
}

fn script_rows(rows: &[(&str, &str)]) {
    let rows: Vec<(String, String)> = rows
        .iter()
        .map(|(line, name)| (script(line), sets(name)))
        .collect();
    let rows: Vec<(String, &str)> = rows
        .iter()
        .map(|(yaml, part)| (yaml.clone(), part.as_str()))
        .collect();
    refuses(&rows);
}

#[test]
fn a_second_assignment_on_one_export_line_is_refused() {
    script_rows(&[
        ("export A=1 PATH=x", "PATH"),
        ("export A=1 B=2 HARD_ENG_X=x", "HARD_ENG_X"),
        ("declare -x A=1 HOME=/x", "HOME"),
        ("typeset -x LD_PRELOAD=x", "LD_PRELOAD"),
        ("readonly A=1 CI_JOB_TOKEN=x", "CI_JOB_TOKEN"),
        ("f() { local BASH_ENV=x; }; f", "BASH_ENV"),
        ("builtin export A=1 NODE_OPTIONS=x", "NODE_OPTIONS"),
        ("PATH+=:x", "PATH"),
        ("GIT_DIR=/x git status", "GIT_DIR"),
        ("printf -v GITHUB_ENV '%s' x", "GITHUB_ENV"),
        ("read -r a BUN_INSTALL < f", "BUN_INSTALL"),
        ("for PATH in a b; do ok; done", "PATH"),
        (": \"${XDG_DATA_HOME:=/x}\"", "XDG_DATA_HOME"),
        ("unset CI", "CI"),
        ("n=export; $n TMPDIR=x", "TMPDIR"),
        ("eval 'export ENV=x'", "ENV"),
        (
            "bash -c 'export SSL_CERT_FILE=x; hard-eng check'",
            "SSL_CERT_FILE",
        ),
        ("sh <<'E'\nexport GITLAB_CI=x\nE", "GITLAB_CI"),
        ("trap 'export CI=x' EXIT", "CI"),
    ]);
}

#[test]
fn an_assignment_split_by_a_backslash_is_refused() {
    script_rows(&[
        ("export A=1 \\\n  PATH=x", "PATH"),
        ("export \\\n  HOME=/x", "HOME"),
        ("export PA\\\nTH=x", "PATH"),
        ("HA\\\nRD_ENG_X=1 hard-eng check", "HARD_ENG_X"),
    ]);
}

#[test]
fn a_variable_behind_timeout_xvfb_run_or_env_is_refused() {
    script_rows(&[
        ("timeout 600 env PATH=x hard-eng check", "PATH"),
        ("xvfb-run -a env HOME=/x npm test", "HOME"),
        ("env -i CI=1 hard-eng check", "CI"),
        ("nohup flock /tmp/l env -S 'BASH_ENV=x true'", "BASH_ENV"),
        ("sudo LD_PRELOAD=x true", "LD_PRELOAD"),
    ]);
}

#[test]
fn a_matrix_variable_is_refused() {
    refuses(&[
        (
            pipeline(
                "",
                "  parallel:\n    matrix:\n    - A: [1]\n    - PATH: [x]\n",
            ),
            &sets("PATH"),
        ),
        (
            pipeline(
                "",
                "  parallel:\n    matrix:\n    - GIT_STRATEGY: [fetch, none]\n",
            ),
            &sets("GIT_STRATEGY"),
        ),
    ]);
    passes(&[pipeline(
        "",
        "  parallel:\n    matrix:\n    - SHARD: [1, 2]\n",
    )]);
}

#[test]
fn each_yaml_place_of_a_variable_is_refused() {
    let top = |top: &str| pipeline(top, "  script: [ok]\n");
    let job = |job: &str| pipeline("", job);
    refuses(&[
        (top("variables:\n  PATH: x\n"), &sets("PATH")),
        (top("variables:\n  CI_X:\n    value: x\n"), &sets("CI_X")),
        (job("  variables: {HOME: /x}\n"), &sets("HOME")),
        (top("default:\n  variables: {ENV: x}\n"), &sets("ENV")),
        (
            top("workflow:\n  rules:\n  - if: $X\n    variables: {BUN_X: x}\n"),
            &sets("BUN_X"),
        ),
        (
            job("  rules:\n  - if: $X\n    variables: {LD_X: x}\n"),
            &sets("LD_X"),
        ),
        (
            job("  secrets:\n    GITHUB_TOKEN:\n      vault: a\n"),
            &sets("GITHUB_TOKEN"),
        ),
        (
            job("  id_tokens:\n    TMPDIR:\n      aud: a\n"),
            &sets("TMPDIR"),
        ),
        (
            top("default:\n  id_tokens:\n    CI:\n      aud: a\n"),
            &sets("CI"),
        ),
        (
            job("  variables: {GIT_STRATEGY: none}\n"),
            &sets("GIT_STRATEGY"),
        ),
        (
            job("  variables: {GIT_CONFIG_COUNT: 1}\n"),
            &sets("GIT_CONFIG_COUNT"),
        ),
        (
            top(".base: &base\n  PATH: x\nvariables:\n  <<: *base\n"),
            &sets("PATH"),
        ),
        (top("before_script: [export PATH=x]\n"), &sets("PATH")),
        (
            top("default:\n  before_script: [export PATH=x]\n"),
            &sets("PATH"),
        ),
        (
            top("default:\n  after_script: [export PATH=x]\n"),
            &sets("PATH"),
        ),
        (
            top("default:\n  hooks:\n    pre_get_sources_script: [export PATH=x]\n"),
            &sets("PATH"),
        ),
        (job("  before_script: export PATH=x\n"), &sets("PATH")),
        (job("  script: [[ok, [export PATH=x]]]\n"), &sets("PATH")),
        (
            job("  before_script: [\"export A=1 \\\\\"]\n  script: [PATH=x]\n"),
            &sets("PATH"),
        ),
        (job("  after_script: [export PATH=x]\n"), &sets("PATH")),
        (
            job("  hooks:\n    pre_get_sources_script: [export PATH=x]\n"),
            &sets("PATH"),
        ),
    ]);
}

#[test]
fn a_host_job_that_takes_artifacts_of_another_job_is_refused() {
    let check = |keys: &str| format!("check:\n{keys}  script: [ok]\n{VERIFY}");
    let taken = "job-input: job `check`";
    refuses(&[
        (check(""), taken),
        (check("  needs: [build]\n"), taken),
        (check("  dependencies: [build]\n"), taken),
        (check("  needs: []\n  dependencies: [build]\n"), taken),
        (
            check("  needs:\n  - project: a/b\n    job: x\n    ref: main\n  dependencies: []\n"),
            taken,
        ),
        (
            check("  needs: []\n  rules:\n  - if: $X\n    needs: [build]\n"),
            taken,
        ),
        (
            check("  needs: []\n  when: manual\n"),
            "manual-job: job `check`",
        ),
        (
            check("  needs: []\n  rules:\n  - if: $X\n    when: manual\n"),
            "manual-job: job `check`",
        ),
        (VERIFY.to_owned(), "pipeline-unread: the job `check`"),
    ]);
    passes(&[
        check("  needs: []\n"),
        check("  dependencies: []\n"),
        check("  <<: {needs: []}\n"),
    ]);
}

#[test]
fn a_repeated_key_or_an_unknown_tag_is_unread() {
    let unread = "pipeline-unread";
    let top = |top: &str| pipeline(top, "  script: [ok]\n");
    let bomb = format!(
        "a: &a [{}]\nb: &b [{}]\nc: &c [{}]\nd: [{}]\n",
        vec!["x"; 100].join(","),
        vec!["*a"; 100].join(","),
        vec!["*b"; 100].join(","),
        vec!["*c"; 100].join(","),
    );
    refuses(&[
        (top("variables: {A: 1}\nvariables: {B: 1}\n"), unread),
        (pipeline("", "  script: [ok]\n  script: [no]\n"), unread),
        (pipeline("", "  script: !custom [ok]\n"), unread),
        (
            pipeline("", "  script: [!reference [.a, script]]\n"),
            "`!reference`",
        ),
        (top("include: other.yml\n"), "`include`"),
        (pipeline("", "  extends: .base\n"), "`extends`"),
        (top(&bomb), unread),
        (top("a: [\n"), unread),
        (top("---\na: 1\n---\n"), unread),
        (
            pipeline(
                ".bad: &bad\n  script: [export PATH=x]\n",
                "  script: [ok]\n  <<: *bad\n",
            ),
            unread,
        ),
        (script("source ./env.sh"), unread),
        (script(". ./env.sh"), unread),
        (script("eval \"$SETUP\""), unread),
        (script("bash -c \"$SETUP\""), unread),
        (script("export \"$NAME=x\""), unread),
        (script("export $(cat .env)"), unread),
        (script("read -r \"$NAME\""), unread),
        (script("declare -n other=PATH"), unread),
        (pipeline("", "  script:\n  - echo: x\n"), unread),
        (pipeline("", "  run: []\n"), unread),
    ]);
}

#[test]
fn a_line_that_only_reads_the_variable_passes() {
    passes(&[
        script("echo NAME=$NAME"),
        script("echo PATH=$PATH HOME=$HOME"),
        script("echo \"export PATH=x\""),
        script("[ \"$CI\" = \"true\" ] && echo yes"),
        script("if [[ $CI == true ]]; then ok; fi"),
        script("hard-eng check --base \"$CI_MERGE_REQUEST_DIFF_BASE_SHA\""),
        script("export A=\"$PATH\" GIT_DEPTH=0"),
        pipeline(
            "variables:\n  GIT_DEPTH: \"0\"\n  GIT_STRATEGY: clone\n",
            "  script: [ok]\n",
        ),
    ]);
}

#[test]
fn a_forbidden_name_in_a_job_that_is_no_host_job_passes() {
    let other = "build:\n  extends: .base\n  variables: {PATH: x}\n  script: [export HOME=/x]\n";
    passes(&[pipeline(other, "  script: [ok]\n")]);
    passes(&[pipeline(
        "default:\n  before_script: [export PATH=x]\n",
        "  before_script: [ok]\n  script: [ok]\n",
    )
    .replace(
        VERIFY,
        &VERIFY.replace("verify:\n", "verify:\n  before_script: []\n"),
    )]);
}

#[test]
fn the_command_judges_the_pipeline_file_of_the_project() -> Result<(), Box<dyn Error>> {
    let dir = scratch::scratch("pipeline-command")?;
    let run = |yaml: Option<&str>| -> Result<(Option<i32>, String), Box<dyn Error>> {
        if let Some(yaml) = yaml {
            fs::write(dir.join(".gitlab-ci.yml"), yaml)?;
        }
        let mut program = command::program()?;
        let out = program.arg("pipeline").arg("--root").arg(&dir).output()?;
        let said = [out.stdout, out.stderr].concat();
        Ok((out.status.code(), String::from_utf8(said)?))
    };
    let (code, said) = run(None)?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("pipeline-unread"), "{said}");
    let (code, said) = run(Some(&script("ok")))?;
    assert_eq!(code, Some(0), "{said}");
    let (code, said) = run(Some(&script("export PATH=x")))?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains(&sets("PATH")), "{said}");
    Ok(())
}

#[test]
fn a_merge_inside_a_merged_mapping_is_resolved() {
    let chain = |first: &str| format!(".a: &a {first}\n.b: &b {{<<: *a}}\n");
    let script = chain("{script: [export PATH=x]}");
    let manual = chain("{when: manual}");
    let names = chain("{PATH: x}");
    let defaults = chain("{variables: {PATH: x}}");
    let deep = format!(".deep: {}x: 1{}\n", "{<<: ".repeat(80), "}".repeat(80));
    refuses(&[
        (pipeline(&script, "  <<: *b\n"), &sets("PATH")),
        (pipeline(&script, "  <<: [*b]\n"), &sets("PATH")),
        (
            pipeline(&manual, "  script: [ok]\n  <<: *b\n"),
            "manual-job: job `check`",
        ),
        (
            pipeline(&names, "  script: [ok]\n  variables: {<<: *b}\n"),
            &sets("PATH"),
        ),
        (
            pipeline(
                &format!("{defaults}default: {{<<: *b}}\n"),
                "  script: [ok]\n",
            ),
            &sets("PATH"),
        ),
        (
            pipeline(
                &chain("{script: [export PATH=x]}"),
                "  script: [ok]\n  <<: *b\n",
            ),
            "pipeline-unread",
        ),
        (
            pipeline(".a: {<<: [x]}\n", "  script: [ok]\n"),
            "pipeline-unread",
        ),
        (pipeline(&deep, "  script: [ok]\n"), "pipeline-unread"),
    ]);
    passes(&[pipeline(&chain("{script: [ok]}"), "  <<: *b\n")]);
}

#[test]
fn a_submodule_strategy_that_gets_the_files_passes() {
    let with = |value: &str| {
        pipeline(
            &format!("variables:\n  GIT_SUBMODULE_STRATEGY: {value}\n"),
            "  script: [ok]\n",
        )
    };
    passes(&[with("recursive"), with("normal")]);
    refuses(&[(with("other"), &sets("GIT_SUBMODULE_STRATEGY"))]);
}

#[test]
fn a_need_that_takes_no_file_is_accepted() {
    let check = |needs: &str| format!("check:\n  needs: {needs}\n  script: [ok]\n{VERIFY}");
    passes(&[check("[{job: build, artifacts: false}]")]);
    refuses(&[
        (check("[{job: build}]"), "job-input: job `check`"),
        (
            check("[{job: build, artifacts: false}, lint]"),
            "job-input: job `check`",
        ),
        (
            check("[{project: a/b, job: x, ref: main, artifacts: false}]"),
            "job-input: job `check`",
        ),
    ]);
}

#[test]
fn a_variable_that_env_unset_or_ash_takes_is_refused_or_unread() {
    script_rows(&[
        ("env -u CI hard-eng check", "CI"),
        ("env -uCI hard-eng check", "CI"),
        ("env --unset=CI hard-eng check", "CI"),
        ("timeout 9 env -u PATH true", "PATH"),
        ("ash -c 'PATH=x hard-eng check'", "PATH"),
    ]);
    let unread = |line: &str| (script(line), "pipeline-unread");
    refuses(&[
        unread("env -i hard-eng check"),
        unread("env --ignore-environment hard-eng check"),
        unread("env - hard-eng check"),
        unread("n=CI; unset $n"),
        unread("unset C{I,D}"),
        unread("export {PATH,A}=x"),
    ]);
}

#[test]
fn too_many_shell_texts_inside_one_text_are_unread() {
    let chain = format!("{}true", "eval ".repeat(3000));
    refuses(&[(script(&chain), "pipeline-unread")]);
    passes(&[script(&"eval 'echo a'\n".repeat(20))]);
}

#[test]
fn a_key_with_an_empty_value_is_as_a_key_that_is_not_there() {
    let job = |job: &str| pipeline("", &format!("{job}  script: [ok]\n"));
    let top = |top: &str, keys: &str| pipeline(top, &format!("{keys}  script: [ok]\n"));
    let mut hidden = Vec::new();
    for (key, value) in [
        ("before_script", "[export PATH=/x]"),
        ("after_script", "[export PATH=/x]"),
        ("hooks", "{pre_get_sources_script: [export PATH=/x]}"),
    ] {
        let empty = format!("  {key}:\n");
        let shared = format!("default:\n  {key}: {value}\n");
        let outer = format!("{key}: {value}\n");
        hidden.extend([
            top(&shared, &empty),
            top(&outer, &empty),
            top(&format!("default:\n  {key}:\n{outer}"), ""),
            top(&format!(".a: &a\n  {key}:\n{shared}"), "  <<: *a\n"),
            top(
                &format!(".a: &a\n  {key}: []\n{shared}"),
                &format!("  <<: *a\n{empty}"),
            ),
            top(
                &format!(".a: &a\n  {key}:\n.b: &b\n  {key}: []\n{shared}"),
                "  <<: [*a, *b]\n",
            ),
        ]);
    }
    let hidden: Vec<(String, &str)> = hidden
        .into_iter()
        .map(|yaml| (yaml, "sets `PATH`"))
        .collect();
    refuses(&hidden);
    let needs = |needs: &str| format!("check:\n{needs}  script: [ok]\n{VERIFY}");
    let mut absent = vec![
        needs("  needs: []\n  rules:\n  - if: $X\n    needs:\n"),
        needs("  needs:\n  dependencies: []\n"),
        needs("  needs: [{job: a, artifacts: false, pipeline: , project: }]\n"),
        needs("  needs: []\n  dependencies:\n"),
        job("  <<:\n"),
        job("  <<: [~, {when: on_success}]\n"),
        top("include:\n", ""),
        top("default:\n", ""),
        top("workflow:\n", ""),
        top("variables:\n", "  variables:\n"),
        top("default:\n  variables:\n", ""),
        top("workflow:\n  rules:\n", ""),
    ];
    for key in [
        "extends",
        "run",
        "trigger",
        "rules",
        "cache",
        "when",
        "parallel",
        "secrets",
        "id_tokens",
    ] {
        absent.push(job(&format!("  {key}:\n")));
    }
    passes(&absent);
    refuses(&[
        (needs("  needs:\n"), "job-input: job `check`"),
        (
            top("variables:\n  PATH: /x\n", "  variables:\n"),
            "sets `PATH`",
        ),
        (job("  variables:\n    PATH:\n"), "sets `PATH`"),
    ]);
}

#[test]
fn a_name_behind_quotes_time_coproc_wait_or_another_shell_is_refused() {
    script_rows(&[
        ("export PA\"\"TH=/x", "PATH"),
        ("export 'PA'TH=/x", "PATH"),
        ("export PA\\TH=/x", "PATH"),
        ("declare -x H\"O\"ME=/x", "HOME"),
        ("export \"PATH\"=/x", "PATH"),
        ("unset C\"\"I", "CI"),
        ("env PA\"\"TH=/x true", "PATH"),
        ("time PATH=/x hard-eng check", "PATH"),
        ("time -p HOME=/x hard-eng check", "HOME"),
        ("coproc PATH=/x hard-eng check", "PATH"),
        ("coproc PATH { hard-eng check; }", "PATH"),
        ("sleep 1 & wait -p PATH $!", "PATH"),
        ("wait -fnp HOME", "HOME"),
        ("ksh -c 'PATH=x hard-eng check'", "PATH"),
        ("busybox sh -c 'PATH=x hard-eng check'", "PATH"),
        ("/bin/busybox ash -c 'export HOME=/x'", "HOME"),
    ]);
    passes(&[
        script("time hard-eng check"),
        script("coproc hard-eng check"),
        script("coproc WORKER { hard-eng check; }"),
        script("sleep 1 & wait -n -p done_job"),
        script("export A\"\"B=1"),
    ]);
}
