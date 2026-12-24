mod command;
mod scratch;
mod support;

use hard_eng::graph::{Cause, Link, Pick, Reason, Side, pick, with_dependencies};
use scratch::scratch;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::path::Path;
use support::write;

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
    match pick {
        Pick::Some { entries, .. } => Ok(entries.get(dir).ok_or("package not picked")?),
        Pick::All { .. } => Err("the pick runs everything".into()),
    }
}

fn all(causes: Vec<Cause>, known: &[&str]) -> Pick {
    Pick::All {
        causes,
        known: known.iter().map(|dir| (*dir).to_owned()).collect(),
        removed: BTreeSet::new(),
    }
}

const EVERY: [&str; 4] = [SHARED, MID, APP, LONER];

#[test]
fn a_change_in_the_shared_package_picks_both_consumers_and_not_the_unrelated_package()
-> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("shared-change", &fixture, &fixture)?;
    let result = pick(&base, &head, &[], &changed_shared());
    assert_eq!(names(&result), set([SHARED, MID, APP]));
    assert!(!result.is_all());
    assert!(result.causes().is_empty());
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
    assert_eq!(
        result,
        all(
            vec![Cause::UnknownWorkspaceDependency {
                side: Side::Head,
                package: APP.into(),
                dependency: "@fx/gone".into(),
            }],
            &EVERY
        )
    );
    Ok(())
}

#[test]
fn an_external_dependency_does_not_widen_the_pick() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("external-dependency", &fixture, &fixture)?;
    let result = pick(&base, &head, &[], &["packages/mid/index.ts".into()]);
    assert_eq!(names(&result), set([MID, APP]));
    assert!(!result.is_all());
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
            result,
            all(vec![Cause::UnownedFile { path: path.into() }], &EVERY),
            "path {path}"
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
    assert_eq!(
        result,
        all(
            vec![Cause::UnreadableManifest {
                side: Side::Head,
                path: "packages/loner/package.json".into()
            }],
            &EVERY
        )
    );
    Ok(())
}

#[test]
fn a_missing_root_manifest_widens_the_pick() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("missing-root", &fixture, &fixture)?;
    std::fs::remove_file(base.join("package.json"))?;
    let result = pick(&base, &head, &[], &changed_shared());
    assert_eq!(
        result,
        all(
            vec![Cause::UnreadableManifest {
                side: Side::Base,
                path: "package.json".into()
            }],
            &EVERY
        )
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
    assert_eq!(
        result,
        all(
            vec![Cause::UnknownLink {
                name: "@fx/nobody".into()
            }],
            &EVERY
        )
    );
    Ok(())
}

#[test]
fn a_workspace_pattern_that_is_not_supported_widens_the_pick() -> Result<(), Box<dyn Error>> {
    let base = Fixture::new();
    let head = Fixture {
        workspaces: json!(["packages/{shared,mid}"]),
        ..Fixture::new()
    };
    let (base_dir, head_dir) = states("unsupported-pattern", &base, &head)?;
    let result = pick(&base_dir, &head_dir, &[], &changed_shared());
    assert!(result.is_all());
    assert_eq!(
        result.causes(),
        [Cause::UnsupportedWorkspacePattern {
            side: Side::Head,
            pattern: "packages/{shared,mid}".into()
        }]
    );
    Ok(())
}

#[test]
fn a_literal_scope_folder_is_a_supported_pattern_and_an_extended_glob_is_not()
-> Result<(), Box<dyn Error>> {
    let scoped = Fixture {
        workspaces: json!(["packages/@scope/pkg"]),
        ..Fixture::new()
    };
    let (base, head) = states("scope-literal", &scoped, &scoped)?;
    for side in [&base, &head] {
        write(
            side,
            "packages/@scope/pkg/package.json",
            &json!({"name": "@scope/pkg"}).to_string(),
        )?;
    }
    let found = pick(&base, &head, &[], &["packages/@scope/pkg/a.ts".into()]);
    assert!(!found.is_all(), "{found:?}");
    assert_eq!(names(&found), set(["packages/@scope/pkg"]));

    let glob = Fixture {
        workspaces: json!(["packages/@(shared|mid)"]),
        ..Fixture::new()
    };
    let (base, head) = states("scope-extglob", &glob, &glob)?;
    let found = pick(&base, &head, &[], &changed_shared());
    assert!(found.is_all());
    for side in [Side::Base, Side::Head] {
        assert!(
            found
                .causes()
                .contains(&Cause::UnsupportedWorkspacePattern {
                    side,
                    pattern: "packages/@(shared|mid)".into()
                }),
            "{found:?}"
        );
    }
    Ok(())
}

struct Unreadable(std::path::PathBuf);

impl Unreadable {
    fn new(path: std::path::PathBuf) -> Result<Unreadable, Box<dyn Error>> {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000))?;
        let closed = Unreadable(path);
        assert!(
            std::fs::read_dir(&closed.0).is_err(),
            "the folder is still readable, so this test cannot run as this user"
        );
        Ok(closed)
    }
}

impl Drop for Unreadable {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

#[test]
fn a_folder_that_cannot_be_read_during_the_walk_widens_the_pick_with_the_folder_named()
-> Result<(), Box<dyn Error>> {
    let fixture = Fixture {
        workspaces: json!(["packages/**"]),
        ..Fixture::new()
    };
    let (base, head) = states("unreadable-walk", &fixture, &fixture)?;
    write(&head, "packages/blocked/inner/package.json", "{}")?;
    let _closed = Unreadable::new(head.join("packages/blocked"))?;
    let result = pick(&base, &head, &[], &changed_shared());
    assert!(result.is_all(), "{result:?}");
    assert!(
        result.causes().contains(&Cause::UnreadableFolder {
            side: Side::Head,
            path: "packages/blocked".into()
        }),
        "{result:?}"
    );
    Ok(())
}

#[test]
fn a_matched_folder_whose_manifest_cannot_be_looked_up_widens_the_pick_with_the_folder_named()
-> Result<(), Box<dyn Error>> {
    let fixture = Fixture {
        workspaces: json!(["packages/*", "apps/*"]),
        ..Fixture::new()
    };
    let (base, head) = states("unreadable-lookup", &fixture, &fixture)?;
    write(
        &head,
        "apps/blocked/package.json",
        "{\"name\": \"blocked\"}",
    )?;
    write(&head, "apps/open/package.json", "{\"name\": \"open\"}")?;
    let _closed = Unreadable::new(head.join("apps/blocked"))?;
    let result = pick(&base, &head, &[], &changed_shared());
    assert!(result.is_all(), "{result:?}");
    assert!(
        result.causes().contains(&Cause::UnreadableFolder {
            side: Side::Head,
            path: "apps/blocked".into()
        }),
        "{result:?}"
    );
    Ok(())
}

#[test]
fn a_literal_workspace_folder_that_is_a_symbolic_link_is_not_followed() -> Result<(), Box<dyn Error>>
{
    let linked = Fixture {
        workspaces: json!(["packages/alias"]),
        ..Fixture::new()
    };
    let (base, head) = states("literal-link", &linked, &linked)?;
    for side in [&base, &head] {
        std::os::unix::fs::symlink("shared", side.join("packages/alias"))?;
    }
    let result = pick(&base, &head, &[], &["packages/alias/a.ts".into()]);
    assert!(result.is_all(), "{result:?}");
    assert!(names(&result).is_empty(), "{result:?}");
    Ok(())
}

#[test]
fn a_double_star_pattern_finds_the_packages_at_any_depth() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture {
        workspaces: json!(["apps/*", "packages/**"]),
        ..Fixture::new()
    };
    let (base, head) = states("double-star", &fixture, &fixture)?;
    for side in [&base, &head] {
        write(
            side,
            "packages/group/deep/package.json",
            &json!({"name": "@fx/deep", "dependencies": {"@fx/shared": "workspace:*"}}).to_string(),
        )?;
        write(
            side,
            "packages/group/deep/node_modules/hidden/package.json",
            &json!({"name": "@fx/hidden", "dependencies": {"@fx/shared": "workspace:*"}})
                .to_string(),
        )?;
    }
    let result = pick(&base, &head, &[], &changed_shared());
    assert!(!result.is_all(), "{result:?}");
    assert_eq!(
        names(&result),
        set([SHARED, MID, APP, "packages/group/deep"])
    );
    Ok(())
}

fn rewrite_loner(base: &Path, head: &Path, section: &str, name: &str, spec: &str) {
    let manifest = json!({"name": "@fx/loner", section: {name: spec}}).to_string();
    for side in [base, head] {
        assert!(write(side, "packages/loner/package.json", &manifest).is_ok());
    }
}

#[test]
fn a_dependency_with_a_path_links_to_the_package_at_that_path_whatever_its_name()
-> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    for (case, section, name, spec) in [
        ("path-file", "dependencies", "local-lib", "file:../shared"),
        (
            "path-link",
            "devDependencies",
            "local-lib",
            "link:../shared",
        ),
        (
            "path-workspace",
            "dependencies",
            "local-lib",
            "workspace:../shared",
        ),
        ("path-bare", "dependencies", "local-lib", "../shared"),
        ("path-dot", "devDependencies", "local-lib", "./../shared"),
        ("path-space", "dependencies", "local-lib", " ../shared"),
        (
            "path-optional",
            "optionalDependencies",
            "local-lib",
            "file:../shared/",
        ),
    ] {
        let (base, head) = states(case, &fixture, &fixture)?;
        rewrite_loner(&base, &head, section, name, spec);
        let result = pick(&base, &head, &[], &changed_shared());
        assert!(!result.is_all(), "{case}: {result:?}");
        assert!(names(&result).contains(LONER), "{case}: {result:?}");
    }
    Ok(())
}

#[test]
fn optional_and_peer_dependencies_link_like_ordinary_ones() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    for section in ["optionalDependencies", "peerDependencies"] {
        let (base, head) = states(section, &fixture, &fixture)?;
        rewrite_loner(&base, &head, section, "@fx/shared", "^1.0.0");
        let result = pick(&base, &head, &[], &changed_shared());
        assert!(names(&result).contains(LONER), "{section}: {result:?}");
    }
    Ok(())
}

#[test]
fn a_path_that_leaves_the_workspace_or_names_no_package_widens_the_pick_with_the_dependency_named()
-> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    for (case, spec) in [
        ("path-outside", "file:../../../elsewhere"),
        ("path-not-a-package", "link:../nothing"),
        ("path-archive", "file:./vendor.tgz"),
        ("path-bare-outside", "../../../elsewhere"),
        ("path-bare-nothing", "./nothing"),
        ("path-bare-archive", "./vendor.tgz"),
        ("path-backslash", "..\\shared"),
        ("path-root", "/packages/shared"),
        ("path-home", "~/shared"),
        ("path-workspace-root", "workspace:/packages/shared"),
        ("path-workspace-home", "workspace:~/shared"),
    ] {
        let (base, head) = states(case, &fixture, &fixture)?;
        rewrite_loner(&base, &head, "dependencies", "far", spec);
        let result = pick(&base, &head, &[], &changed_shared());
        assert!(result.is_all(), "{case}: {result:?}");
        for side in [Side::Base, Side::Head] {
            assert!(
                result
                    .causes()
                    .contains(&Cause::UnknownWorkspaceDependency {
                        side,
                        package: LONER.into(),
                        dependency: "far".into(),
                    }),
                "{case}: {result:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_package_behind_a_folder_link_has_no_dependency_closure() -> Result<(), Box<dyn Error>> {
    for (number, pattern) in ["packages/*", SHARED, "**", "*/shared"].iter().enumerate() {
        for (linked, target) in [(SHARED, "../moved"), ("packages", "moved")] {
            let root = scratch(&format!("closure-link-{number}-{target}").replace("../", "up-"))?;
            let fixture = Fixture {
                workspaces: json!([pattern]),
                ..Fixture::new()
            };
            fixture.write(&root)?;
            let dirs = BTreeSet::from([SHARED.to_owned()]);
            assert_eq!(
                with_dependencies(&root, &dirs),
                Ok(dirs.clone()),
                "{pattern}"
            );
            std::fs::rename(root.join(linked), root.join("moved"))?;
            std::os::unix::fs::symlink(target, root.join(linked))?;
            assert!(root.join(SHARED).join("package.json").is_file());
            assert!(
                with_dependencies(&root, &dirs).is_err(),
                "{pattern} {linked}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_symbolic_link_maps_to_its_package() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("path-symlink", &fixture, &fixture)?;
    for side in [&base, &head] {
        std::os::unix::fs::symlink("shared", side.join("packages/alias"))?;
    }
    rewrite_loner(&base, &head, "dependencies", "local-lib", "link:../alias");
    let result = pick(&base, &head, &[], &changed_shared());
    assert!(!result.is_all(), "{result:?}");
    assert!(names(&result).contains(LONER), "{result:?}");
    Ok(())
}

#[test]
fn an_absolute_path_dependency_widens_the_base_side_and_keeps_its_mapping_at_the_head()
-> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("path-absolute", &fixture, &fixture)?;
    let absolute = format!(
        "file:{}",
        hard_eng::git::shown(&head.canonicalize()?.join(SHARED))
    );
    rewrite_loner(&base, &head, "dependencies", "local-lib", &absolute);
    let result = pick(&base, &head, &[], &changed_shared());
    assert!(result.is_all(), "{result:?}");
    assert!(
        result
            .causes()
            .contains(&Cause::UnknownWorkspaceDependency {
                side: Side::Base,
                package: LONER.into(),
                dependency: "local-lib".into()
            }),
        "{result:?}"
    );
    assert!(
        !result.causes().iter().any(|cause| matches!(
            cause,
            Cause::UnknownWorkspaceDependency {
                side: Side::Head,
                ..
            }
        )),
        "{result:?}"
    );
    Ok(())
}

#[test]
fn an_absolute_path_through_a_link_that_was_retargeted_widens_the_pick()
-> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("path-retarget", &fixture, &fixture)?;
    for side in [&base, &head] {
        write(
            side,
            "packages/extra/package.json",
            "{\"name\": \"@fx/extra\"}",
        )?;
        write(side, "packages/redirect/readme.md", "link folder\n")?;
    }
    std::os::unix::fs::symlink("../shared", base.join("packages/redirect/current"))?;
    std::os::unix::fs::symlink("../extra", head.join("packages/redirect/current"))?;
    let absolute = format!(
        "file:{}",
        hard_eng::git::shown(&head.canonicalize()?.join("packages/redirect/current"))
    );
    rewrite_loner(&base, &head, "dependencies", "local-lib", &absolute);
    let result = pick(&base, &head, &[], &changed_shared());
    assert!(result.is_all(), "{result:?}");
    assert!(
        result
            .causes()
            .contains(&Cause::UnknownWorkspaceDependency {
                side: Side::Base,
                package: LONER.into(),
                dependency: "local-lib".into()
            }),
        "{result:?}"
    );
    Ok(())
}

#[test]
fn a_nested_package_that_the_head_adds_does_not_hide_the_old_owner_of_a_file()
-> Result<(), Box<dyn Error>> {
    let fixture = Fixture {
        workspaces: json!(["packages/*", "packages/*/plugins/*"]),
        ..Fixture::new()
    };
    let (base, head) = states("nested-owner", &fixture, &fixture)?;
    rewrite_loner(&base, &head, "dependencies", "@fx/app", "workspace:*");
    for side in [&base, &head] {
        write(side, "packages/app/plugins/editor/main.ts", "export {};\n")?;
    }
    write(
        &head,
        "packages/app/plugins/editor/package.json",
        &json!({"name": "@fx/editor"}).to_string(),
    )?;
    let result = pick(
        &base,
        &head,
        &[],
        &["packages/app/plugins/editor/main.ts".into()],
    );
    assert!(!result.is_all(), "{result:?}");
    assert_eq!(
        names(&result),
        set([APP, LONER, "packages/app/plugins/editor"])
    );
    Ok(())
}

#[test]
fn a_package_that_only_the_base_has_is_removed_and_its_dependents_are_picked()
-> Result<(), Box<dyn Error>> {
    let base = Fixture::new();
    let head = Fixture {
        mid_deps: json!({"left-pad": "1.3.0"}),
        ..Fixture::new()
    };
    let (base_dir, head_dir) = states("removed-package", &base, &head)?;
    std::fs::remove_dir_all(head_dir.join(SHARED))?;
    let result = pick(&base_dir, &head_dir, &[], &changed_shared());
    assert!(!result.is_all(), "{result:?}");
    assert_eq!(names(&result), set([MID, APP]));
    assert_eq!(result.removed(), &BTreeSet::from([SHARED.to_owned()]));
    assert_eq!(
        reasons(&result, MID)?,
        &BTreeSet::from([Reason::Dependent { on: SHARED.into() }])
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

#[test]
fn two_missing_root_manifests_widen_the_pick_with_the_unowned_files_and_both_manifest_causes()
-> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("no-roots", &fixture, &fixture)?;
    std::fs::remove_file(base.join("package.json"))?;
    std::fs::remove_file(head.join("package.json"))?;
    let result = pick(&base, &head, &[], &changed_shared());
    assert!(result.is_all());
    assert_eq!(
        result.causes(),
        [
            Cause::UnownedFile {
                path: "packages/shared/src/a.ts".into()
            },
            Cause::UnownedFile {
                path: "packages/shared/src/b.ts".into()
            },
            Cause::UnreadableManifest {
                side: Side::Base,
                path: "package.json".into()
            },
            Cause::UnreadableManifest {
                side: Side::Head,
                path: "package.json".into()
            },
        ]
    );
    Ok(())
}

#[test]
fn a_change_with_no_files_is_an_empty_pick_that_is_not_everything() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new();
    let (base, head) = states("no-change", &fixture, &fixture)?;
    let result = pick(&base, &head, &[], &[]);
    assert!(!result.is_all());
    assert!(result.packages().is_empty());
    Ok(())
}

/// The tests that `hard-eng impact` picks after a change of `units/lib/value.ts`, when a test of a package
/// with no link to `lib` holds `load`.
fn tests_after_a_change(name: &str, load: &str) -> Result<Value, Box<dyn Error>> {
    let root = scratch(name)?;
    write(&root, "package.json", r#"{"workspaces":["units/*"]}"#)?;
    for unit in ["lib", "other"] {
        let manifest = json!({"name": unit, "dependencies": {}}).to_string();
        write(&root, &format!("units/{unit}/package.json"), &manifest)?;
    }
    let units = ["lib", "other"].map(|unit| json!({"name": unit, "path": format!("units/{unit}")}));
    let config = json!({"schema_version": 1, "deploy_units": units}).to_string();
    write(&root, "hard-eng.json", &config)?;
    write(&root, "units/lib/value.ts", "export const n = 1;\n")?;
    write(&root, "units/lib/value.test.ts", "import './value';\n")?;
    write(&root, "units/other/load.test.ts", load)?;
    for args in [
        &["init", "-q"][..],
        &["add", "-A"],
        &["commit", "-qm", "base"],
    ] {
        let done = hard_eng::work::tool_command(Path::new("git"), &root)
            .args(["-c", "user.name=fixture"])
            .args(["-c", "user.email=fixture@example.invalid"])
            .args(args)
            .output()?;
        assert!(done.status.success(), "{}", done.stderr.escape_ascii());
    }
    write(&root, "units/lib/value.ts", "export const n = 2;\n")?;
    let out = command::program()?
        .current_dir(&root)
        .args(["impact", "--base", "HEAD"])
        .output()?;
    assert!(out.status.success(), "{}", out.stderr.escape_ascii());
    Ok(serde_json::from_slice::<Value>(&out.stdout)?["tests"].take())
}

#[test]
fn a_test_that_loads_a_file_through_another_form_of_require_is_chosen() -> Result<(), Box<dyn Error>>
{
    let forms = [
        "import { createRequire } from 'node:module';\nconst load = createRequire(import.meta.url);\nload('../lib/value');\n",
        "import * as tools from 'node:module';\ntools['createRequire'](import.meta.url)('../lib/value');\n",
        "import.meta.require('../lib/value');\n",
        "module.require('../lib/value');\n",
        "const load = require;\nload('../lib/value');\n",
        "const { require: load } = module;\nload('../lib/value');\n",
    ];
    for (at, load) in forms.into_iter().enumerate() {
        assert_eq!(
            tests_after_a_change(&format!("loader-{at}"), load)?,
            json!(["units/lib/value.test.ts", "units/other/load.test.ts"]),
            "{load}"
        );
    }
    Ok(())
}

#[test]
fn a_require_that_loads_nothing_else_leaves_the_pick_narrow() -> Result<(), Box<dyn Error>> {
    let load = "declare const require: any;\nconst options = { require: true };\ninterface Loads { require(name: string): void }\ntype Asked = { require: boolean };\nclass Rules { require = 1 }\nclass More { require() {} }\nif (typeof require === 'function' && require.main === module) options.constructor;\n";
    assert_eq!(
        tests_after_a_change("loader-none", load)?,
        json!(["units/lib/value.test.ts"])
    );
    Ok(())
}
