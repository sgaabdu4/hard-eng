use super::fake_host::{Reply, serve};
use super::{command, scratch};
use serde_json::{Value, json};
use std::error::Error;

type Tested = Result<(), Box<dyn Error>>;
type Edit = fn(&mut World);

const REPO: &str = "group/deep/app";
const API: &str = "/api/v4/projects/group%2Fdeep%2Fapp";
const TOKEN: &str = "token-that-must-stay-hidden";

struct World {
    project: Value,
    branches: Vec<&'static str>,
    rules: Value,
}

fn rule(name: &str, push: u64) -> Value {
    let described = if push == 0 { "No one" } else { "Maintainers" };
    json!({
        "name": name,
        "push_access_levels": [{"access_level": push, "access_level_description": described, "deploy_key_id": null}],
        "merge_access_levels": [{"access_level": 40, "access_level_description": "Maintainers"}],
        "allow_force_push": false
    })
}

fn standard() -> World {
    World {
        project: json!({
            "default_branch": "main", "only_allow_merge_if_pipeline_succeeds": true,
            "allow_merge_on_skipped_pipeline": null,
            "only_allow_merge_if_all_discussions_are_resolved": true
        }),
        branches: vec!["main", "develop", "task"],
        rules: json!([rule("main", 0), rule("develop", 0)]),
    }
}

fn told(name: &str, world: World, more: &[&str]) -> Result<(Option<i32>, String), Box<dyn Error>> {
    let fake = serve(move |seen, _| {
        let path = seen.target.split('?').next().unwrap_or_default();
        match path.strip_prefix(API) {
            Some("") => Reply::json(&world.project),
            Some("/repository/branches") => {
                let named = world.branches.iter().map(|name| json!({"name": name}));
                Reply::json(&named.collect())
            }
            Some("/protected_branches") => Reply::json(&world.rules),
            _ => Reply::missing(),
        }
    })?;
    let out = command::program()?
        .current_dir(scratch::scratch(name)?)
        .env("GITLAB_TOKEN", TOKEN)
        .args(["branch-rules", "--repo", REPO, "--gitlab", &fake.address()])
        .args(more)
        .output()?;
    let said = String::from_utf8([out.stdout, out.stderr].concat())?;
    assert!(!said.contains(TOKEN), "{said}");
    // The command only reads: a person runs the repairs that it prints.
    let asked = fake.targets();
    assert!(
        !asked.is_empty() && asked.iter().all(|seen| seen.request.starts_with("GET ")),
        "{asked:?}"
    );
    Ok((out.status.code(), said))
}

#[test]
fn two_branches_that_only_a_green_merge_request_changes_pass() -> Tested {
    let (code, said) = told("held", standard(), &[])?;
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.contains("judged: main (default branch), develop (work base)"),
        "{said}"
    );
    assert!(!said.contains("repair: "), "{said}");
    let mut world = standard();
    world.rules = json!([rule("ma*", 0), rule("*", 0)]);
    let (code, said) = told("wild", world, &["--base", "task"])?;
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("task (work base)"), "{said}");
    Ok(())
}

#[test]
fn each_way_around_a_merge_request_is_named_with_its_repair() -> Tested {
    let create = "  glab api --hostname 127.0.0.1 --method POST 'projects/group%2Fdeep%2Fapp/protected_branches' -f name=develop -F push_access_level=0 -F merge_access_level=40 -F allow_force_push=false";
    let delete = "  glab api --hostname 127.0.0.1 --method DELETE 'projects/group%2Fdeep%2Fapp/protected_branches/develop'";
    let by_hand = "in the settings of the project, Repository, Protected branches";
    let cases: [(&str, Edit, &str, &[&str]); 10] = [
        (
            "no rule",
            |w| w.rules = json!([rule("main", 0)]),
            "merge-request-not-required: develop: the branch is not protected",
            &[create],
        ),
        (
            "maintainers push",
            |w| w.rules[1] = rule("develop", 40),
            "merge-request-not-required: develop: the rule \"develop\" lets these push to the branch with no merge request: Maintainers",
            &[delete, create],
        ),
        (
            "a wider rule",
            |w| w.rules[2] = rule("dev*", 40),
            "merge-request-not-required: develop: the rule \"dev*\"",
            &[by_hand],
        ),
        (
            "a deploy key",
            |w| w.rules[1]["push_access_levels"][0]["deploy_key_id"] = json!(3),
            "merge-request-not-required: develop",
            &[delete, create],
        ),
        (
            "a named person merges",
            |w| {
                w.rules[1] = rule("develop", 40);
                w.rules[1]["merge_access_levels"][0]["user_id"] = json!(5);
            },
            "merge-request-not-required: develop",
            &[by_hand],
        ),
        (
            "a force push",
            |w| w.rules[1]["allow_force_push"] = json!(true),
            "force-push-allowed: develop",
            &[delete, create],
        ),
        (
            "a red pipeline",
            |w| w.project["only_allow_merge_if_pipeline_succeeds"] = json!(false),
            "pipeline-not-required: group/deep/app",
            &["PUT 'projects/group%2Fdeep%2Fapp' -F only_allow_merge_if_pipeline_succeeds=true"],
        ),
        (
            "open remarks",
            |w| w.project["only_allow_merge_if_all_discussions_are_resolved"] = json!(false),
            "open-remarks-merge: group/deep/app",
            &[
                "PUT 'projects/group%2Fdeep%2Fapp' -F only_allow_merge_if_all_discussions_are_resolved=true",
            ],
        ),
        (
            "a skipped pipeline",
            |w| w.project["allow_merge_on_skipped_pipeline"] = json!(true),
            "skipped-pipeline-counts: group/deep/app",
            &["-F allow_merge_on_skipped_pipeline=false"],
        ),
        (
            "merged results",
            |w| w.project["merge_pipelines_enabled"] = json!(true),
            "merged-results: group/deep/app",
            &["-F merge_pipelines_enabled=false"],
        ),
    ];
    for (at, (name, edit, fault, repairs)) in cases.into_iter().enumerate() {
        let mut world = standard();
        if name == "a wider rule" {
            world.rules = json!([rule("main", 0), rule("develop", 0), null]);
        }
        edit(&mut world);
        let (code, said) = told(&format!("fault-{at}"), world, &[])?;
        assert_eq!(code, Some(1), "{name}: {said}");
        assert!(
            said.lines().any(|line| line.starts_with(fault)),
            "{name}: {said}"
        );
        for repair in repairs {
            assert!(said.contains(repair), "{name}: {said}");
        }
        assert!(
            said.contains("repair: a person does this"),
            "{name}: {said}"
        );
    }
    Ok(())
}

#[test]
fn a_branch_that_is_not_there_is_judged_as_nothing() -> Tested {
    let (code, said) = told("no-branch", standard(), &["--base", "next"])?;
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("not-checked: the project has no branch \"next\""),
        "{said}"
    );
    Ok(())
}
