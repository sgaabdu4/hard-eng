mod support;

use hard_eng::graph::{Cause, Link, Pick, Reason, Side, pick};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::path::Path;
use support::{scratch, write};

const SHARED: &str = "packages/shared";
const MID: &str = "packages/mid";
const APP: &str = "packages/app";
const LONER: &str = "packages/loner";

struct Fixture {
    mid_deps: Value,
    app_dev_deps: Value,
    loner_deps: Value,
    workspaces: Value,
}

impl Fixture {
    fn new() -> Self {
        Fixture {
            mid_deps: json!({"@fx/shared": "workspace:*", "left-pad": "1.3.0"}),
            app_dev_deps: json!({"@fx/mid": "workspace:*"}),
            loner_deps: json!({"left-pad": "1.3.0"}),
            workspaces: json!(["packages/*"]),
        }
    }

    fn write(&self, root: &Path) -> Result<(), Box<dyn Error>> {
        write(
            root,
            "package.json",
            &json!({"name": "root", "private": true, "workspaces": self.workspaces}).to_string(),
        )?;
        let manifests = [
            (SHARED, json!({"name": "@fx/shared"})),
            (
                MID,
                json!({"name": "@fx/mid", "dependencies": self.mid_deps}),
            ),
            (
                APP,
                json!({"name": "@fx/app", "devDependencies": self.app_dev_deps}),
            ),
            (
                LONER,
                json!({"name": "@fx/loner", "dependencies": self.loner_deps}),
            ),
        ];
        for (dir, manifest) in manifests {
            write(root, &format!("{dir}/package.json"), &manifest.to_string())?;
        }
        Ok(())
    }
}

fn states(
    name: &str,
    base: &Fixture,
    head: &Fixture,
) -> Result<(std::path::PathBuf, std::path::PathBuf), Box<dyn Error>> {
    let root = scratch(name)?;
    let (base_dir, head_dir) = (root.join("base"), root.join("head"));
    base.write(&base_dir)?;
    head.write(&head_dir)?;
    Ok((base_dir, head_dir))
}

fn names(pick: &Pick) -> BTreeSet<&str> {
    pick.packages()
}

fn set<const N: usize>(items: [&'static str; N]) -> BTreeSet<&'static str> {
    items.into_iter().collect()
}

fn changed_shared() -> Vec<String> {
    vec![
        "packages/shared/src/a.ts".into(),
        "packages/shared/src/b.ts".into(),
    ]
}

fn reasons<'a>(pick: &'a Pick, dir: &str) -> Result<&'a BTreeSet<Reason>, Box<dyn Error>> {
    Ok(pick.entries.get(dir).ok_or("package not picked")?)
}

#[test]
fn a_change_in_the_shared_package_picks_both_consumers_and_not_the_unrelated_package()
-> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("shared-change", &fixture, &fixture)?;
    let result = pick(&base, &head, &[], &changed_shared());
    assert_eq!(names(&result), set([SHARED, MID, APP]));
    assert!(result.widened_by.is_empty());
    assert_eq!(
        reasons(&result, SHARED)?,
        &BTreeSet::from([
            Reason::Owner {
                file: "packages/shared/src/a.ts".into()
            },
            Reason::Owner {
                file: "packages/shared/src/b.ts".into()
            },
        ])
    );
    assert_eq!(
        reasons(&result, MID)?,
        &BTreeSet::from([Reason::Dependent { on: SHARED.into() }])
    );
    assert_eq!(
        reasons(&result, APP)?,
        &BTreeSet::from([Reason::Dependent { on: MID.into() }])
    );
    Ok(())
}

#[test]
fn a_link_that_the_head_removes_still_picks_the_package_that_used_it_at_the_base()
-> Result<(), Box<dyn Error>> {
    let base = Fixture::new();
    let head = Fixture {
        mid_deps: json!({"left-pad": "1.3.0"}),
        ..Fixture::new()
    };
    let (base_dir, head_dir) = states("removed-link", &base, &head)?;
    let result = pick(&base_dir, &head_dir, &[], &changed_shared());
    assert_eq!(names(&result), set([SHARED, MID, APP]));

    let head_only = pick(&head_dir, &head_dir, &[], &changed_shared());
    assert_eq!(names(&head_only), set([SHARED]));
    Ok(())
}

#[test]
fn a_link_that_the_head_adds_picks_its_consumer() -> Result<(), Box<dyn Error>> {
    let base = Fixture::new();
    let head = Fixture {
        loner_deps: json!({"@fx/shared": "1.0.0"}),
        ..Fixture::new()
    };
    let (base_dir, head_dir) = states("added-link", &base, &head)?;
    let result = pick(&base_dir, &head_dir, &[], &changed_shared());
    assert_eq!(names(&result), set([SHARED, MID, APP, LONER]));
    Ok(())
}

#[test]
fn an_explicit_link_picks_its_consumer_with_the_dependent_rule() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("explicit-link", &fixture, &fixture)?;
    let links = [Link {
        from: "@fx/loner".into(),
        to: "@fx/shared".into(),
    }];
    let result = pick(&base, &head, &links, &changed_shared());
    assert_eq!(names(&result), set([SHARED, MID, APP, LONER]));
    assert_eq!(
        reasons(&result, LONER)?,
        &BTreeSet::from([Reason::Dependent { on: SHARED.into() }])
    );
    Ok(())
}

#[test]
fn a_change_in_the_unrelated_package_picks_only_that_package() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("loner-change", &fixture, &fixture)?;
    let result = pick(&base, &head, &[], &["packages/loner/index.ts".into()]);
    assert_eq!(names(&result), set([LONER]));
    Ok(())
}

#[test]
fn a_consumer_that_cannot_be_resolved_widens_the_pick_to_every_package()
-> Result<(), Box<dyn Error>> {
    let base = Fixture::new();
    let head = Fixture {
        app_dev_deps: json!({"@fx/mid": "workspace:*", "@fx/gone": "workspace:^"}),
        ..Fixture::new()
    };
    let (base_dir, head_dir) = states("unresolved-consumer", &base, &head)?;
    let result = pick(&base_dir, &head_dir, &[], &changed_shared());
    assert_eq!(names(&result), set([SHARED, MID, APP, LONER]));
    assert_eq!(
        result.widened_by,
        vec![Cause::UnknownWorkspaceDependency {
            side: Side::Head,
            package: APP.into(),
            dependency: "@fx/gone".into(),
        }]
    );
    for dir in [SHARED, MID, APP, LONER] {
        assert!(reasons(&result, dir)?.contains(&Reason::Widened));
    }
    Ok(())
}

#[test]
fn an_external_dependency_does_not_widen_the_pick() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("external-dependency", &fixture, &fixture)?;
    let result = pick(&base, &head, &[], &["packages/mid/index.ts".into()]);
    assert_eq!(names(&result), set([MID, APP]));
    assert!(result.widened_by.is_empty());
    Ok(())
}

#[test]
fn a_changed_file_that_no_package_owns_widens_the_pick() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("unowned-file", &fixture, &fixture)?;
    for path in [
        "README.md",
        "package.json",
        "packages/loner-two/index.ts",
        "packages/index.ts",
    ] {
        let result = pick(&base, &head, &[], &[path.into()]);
        assert_eq!(
            names(&result),
            set([SHARED, MID, APP, LONER]),
            "path {path}"
        );
        assert_eq!(
            result.widened_by,
            vec![Cause::UnownedFile { path: path.into() }]
        );
    }
    Ok(())
}

#[test]
fn a_manifest_that_cannot_be_parsed_widens_the_pick() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("broken-manifest", &fixture, &fixture)?;
    write(&head, "packages/loner/package.json", "{ \"name\": ")?;
    let result = pick(&base, &head, &[], &changed_shared());
    assert_eq!(names(&result), set([SHARED, MID, APP, LONER]));
    assert_eq!(
        result.widened_by,
        vec![Cause::UnreadableManifest {
            side: Side::Head,
            path: "packages/loner/package.json".into()
        }]
    );
    Ok(())
}

#[test]
fn a_missing_root_manifest_widens_the_pick() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("missing-root", &fixture, &fixture)?;
    std::fs::remove_file(base.join("package.json"))?;
    let result = pick(&base, &head, &[], &changed_shared());
    assert_eq!(names(&result), set([SHARED, MID, APP, LONER]));
    assert_eq!(
        result.widened_by,
        vec![Cause::UnreadableManifest {
            side: Side::Base,
            path: "package.json".into()
        }]
    );
    Ok(())
}

#[test]
fn an_unknown_name_in_an_explicit_link_widens_the_pick() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("unknown-link", &fixture, &fixture)?;
    let links = [Link {
        from: "@fx/nobody".into(),
        to: "@fx/shared".into(),
    }];
    let result = pick(&base, &head, &links, &changed_shared());
    assert_eq!(names(&result), set([SHARED, MID, APP, LONER]));
    assert_eq!(
        result.widened_by,
        vec![Cause::UnknownLink {
            name: "@fx/nobody".into()
        }]
    );
    Ok(())
}

#[test]
fn a_workspace_pattern_that_is_not_supported_widens_the_pick() -> Result<(), Box<dyn Error>> {
    let base = Fixture::new();
    let head = Fixture {
        workspaces: json!(["packages/**"]),
        ..Fixture::new()
    };
    let (base_dir, head_dir) = states("unsupported-pattern", &base, &head)?;
    let result = pick(&base_dir, &head_dir, &[], &changed_shared());
    assert_eq!(names(&result), set([SHARED, MID, APP, LONER]));
    assert_eq!(
        result.widened_by,
        vec![Cause::UnsupportedWorkspacePattern {
            side: Side::Head,
            pattern: "packages/**".into()
        }]
    );
    Ok(())
}

#[test]
fn workspaces_as_an_object_and_as_literal_paths_are_read() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture {
        workspaces: json!([
            "packages/shared",
            "packages/mid",
            "packages/app",
            "packages/loner"
        ]),
        ..Fixture::new()
    };
    let (base, head) = states("literal-workspaces", &fixture, &fixture)?;
    let literal = pick(&base, &head, &[], &changed_shared());
    assert_eq!(names(&literal), set([SHARED, MID, APP]));

    write(
        &base,
        "package.json",
        &json!({"name": "root", "workspaces": {"packages": ["packages/*"]}}).to_string(),
    )?;
    write(
        &head,
        "package.json",
        &json!({"name": "root", "workspaces": {"packages": ["packages/*"]}}).to_string(),
    )?;
    let object = pick(&base, &head, &[], &changed_shared());
    assert_eq!(names(&object), set([SHARED, MID, APP]));
    Ok(())
}
