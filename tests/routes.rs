mod scratch;
mod support;

use hard_eng::graph::{Cause, Pick, Side, pick, with_dependencies};
use scratch::scratch;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::path::{Path, PathBuf};
use support::write;

type Fine = Result<(), Box<dyn Error>>;

const APP: &str = "packages/app";
const SHARED: &str = "packages/shared";
const PLAIN: &str = "packages/plain";
const LONE: &str = "packages/lone";
const NAME: &str = "@f/shared";
const ALIAS: &str = "npm:@f/shared@1.0.0";
const SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Reach {
    User,
    Every,
    Free,
    Refused,
    Widens,
}
use Reach::{Every, Free, Refused, User, Widens};

struct Row {
    name: String,
    root: Value,
    app: Value,
    target: &'static str,
    reach: Reach,
}

fn row(name: impl Into<String>, root: Value, app: Value, reach: Reach) -> Row {
    Row {
        name: name.into(),
        root,
        app,
        target: SHARED,
        reach,
    }
}

fn merged(mut to: Value, from: &Value) -> Value {
    if let (Some(to), Some(from)) = (to.as_object_mut(), from.as_object()) {
        to.extend(
            from.iter()
                .map(|(name, value)| (name.clone(), value.clone())),
        );
    }
    to
}

fn put(dir: &Path, root: &Value, app: &Value) -> Fine {
    let here = hard_eng::git::shown(&dir.with_file_name("head").canonicalize()?);
    let place = |value: Value| value.to_string().replace("ROOT", &here);
    let project = json!({"name": "r", "private": true, "workspaces": ["packages/*"]});
    write(dir, "package.json", &place(merged(project, root)))?;
    let own = json!({"name": "app", "version": "1.0.0"});
    write(dir, "packages/app/package.json", &place(merged(own, app)))?;
    for (folder, name) in [(SHARED, NAME), (PLAIN, "plain"), (LONE, "lone")] {
        let text = json!({"name": name, "version": "1.0.0"}).to_string();
        write(dir, &format!("{folder}/package.json"), &text)?;
    }
    Ok(())
}

fn sides(name: &str) -> Result<(PathBuf, PathBuf), Box<dyn Error>> {
    let top = scratch(name)?;
    let (base, head) = (top.join("base"), top.join("head"));
    std::fs::create_dir_all(&base)?;
    std::fs::create_dir_all(&head)?;
    Ok((base, head))
}

fn change(base: &Path, head: &Path, target: &str) -> Pick {
    pick(base, head, &[], &[format!("{target}/index.js")])
}

fn reached(result: &Pick, target: &'static str) -> Option<Reach> {
    if result.is_all() {
        let is_named = |side| {
            result
                .causes()
                .contains(&Cause::UnknownWorkspaceDependency {
                    side,
                    package: APP.into(),
                    dependency: "alias".into(),
                })
        };
        return match (is_named(Side::Base), is_named(Side::Head)) {
            (_, true) => Some(Refused),
            (true, false) => Some(Widens),
            (false, false) => None,
        };
    }
    let found = result.packages();
    if found == BTreeSet::from([target]) {
        Some(Free)
    } else if found == BTreeSet::from([target, APP]) {
        Some(User)
    } else if found == BTreeSet::from([APP, SHARED, PLAIN, LONE]) {
        Some(Every)
    } else {
        None
    }
}

fn judge(table: &str, rows: &[Row]) -> Fine {
    let mut wrong = Vec::new();
    for (number, row) in rows.iter().enumerate() {
        let (base, head) = sides(&format!("routes-{table}-{number}"))?;
        for side in [&base, &head] {
            put(side, &row.root, &row.app)?;
        }
        let result = change(&base, &head, row.target);
        let found = reached(&result, row.target);
        if found != Some(row.reach) {
            wrong.push(format!(
                "{}: expected {:?}, found {found:?} {:?}",
                row.name,
                row.reach,
                result.causes()
            ));
        }
        let closure = with_dependencies(&head, &BTreeSet::from([APP.to_owned()]));
        let expected = match row.reach {
            Refused => None,
            Free => Some(false),
            User | Every | Widens => Some(true),
        };
        if closure.ok().map(|dirs| dirs.contains(row.target)) != expected {
            wrong.push(format!("{}: the closure of the user is wrong", row.name));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} rows:\n{}",
        wrong.len(),
        rows.len(),
        wrong.join("\n")
    );
    Ok(())
}

fn uses(value: &str) -> Value {
    json!({"dependencies": {"alias": value}})
}

#[test]
fn each_form_of_a_dependency_value_gives_the_result_of_the_first_table() -> Fine {
    let mut rows = Vec::new();
    for (value, reach) in [
        ("npm:@f/shared", User),
        ("npm:@f/shared@1.0.0", User),
        ("npm:@f/shared@^1.0.0", User),
        ("npm:@f/shared@1", User),
        ("npm:@f/shared@*", User),
        ("npm:@f/shared@>=1", User),
        ("npm:@f/shared@next", User),
        ("npm:@f/shared@ 1.0.0", User),
        ("npm:@f/shared@1.0.0 ", User),
        (" npm:@f/shared@1.0.0", User),
        ("\tnpm:@f/shared@1.0.0", User),
        ("\nnpm:@f/shared", User),
        ("npm:@f/shared@npm:plain@1.0.0", User),
        ("npm:@f/shared@", User),
        ("npm:@f/shared@latest", User),
        ("npm:@f/shared@2.0.0", User),
        ("npm:@f/shared@^2.0.0", User),
        ("npm: @f/shared@1.0.0", Free),
        ("npm:@f/shared @1.0.0", Free),
        ("NPM:@f/shared@1.0.0", Free),
        ("npm:@F/Shared@1.0.0", Free),
        ("npm:@f%2fshared@1.0.0", Free),
        ("npm:@f/shared-two@1.0.0", Free),
        ("npm:@f/none@1.0.0", Free),
        ("npm:shared@1.0.0", Free),
        ("npm:1.0.0", Free),
        ("npm:*", Free),
        ("npm:", Free),
        ("@f/shared@1.0.0", Free),
        ("@f/shared", Free),
        ("workspace:@f/shared@*", User),
        ("workspace:@f/shared@^", User),
        ("workspace:@f/shared@~", User),
        ("workspace:@f/shared@^1.0.0", User),
        ("workspace:@f/shared@../shared", User),
        ("workspace:@f/shared@./../plain", User),
        ("workspace:@f/shared@file:../plain", User),
        ("workspace:@f/shared@catalog:", User),
        (" workspace:@f/shared@*", User),
        ("workspace:@f/shared@* ", User),
        ("workspace:@f/shared", Refused),
        ("workspace: @f/shared@*", Refused),
        ("workspace:none@*", Refused),
        ("workspace:none@../shared", Refused),
        ("workspace:*", Refused),
        ("workspace:^", Refused),
        ("workspace:1.0.0", Refused),
        ("workspace:", Refused),
        ("WORKSPACE:@f/shared@*", Free),
        ("1.0.0", Free),
        ("latest", Free),
        ("", Free),
    ] {
        rows.push(row(format!("{value:?}"), json!({}), uses(value), reach));
    }
    for (value, reach) in [
        ("npm:plain", User),
        ("npm:plain@1.0.0", User),
        ("npm:plain@^1", User),
        ("npm:plain@9", User),
        ("npm:plain-two@1", Free),
        ("plain", Free),
        ("plain@1.0.0", Free),
        ("workspace:plain@*", User),
        ("workspace:plain@../shared", User),
        ("workspace:plain", Refused),
    ] {
        rows.push(Row {
            target: PLAIN,
            ..row(format!("{value:?}"), json!({}), uses(value), reach)
        });
    }
    for section in SECTIONS {
        for value in [ALIAS, "workspace:@f/shared@*"] {
            let app = json!({section: {"alias": value}});
            rows.push(row(format!("{section} {value}"), json!({}), app, User));
        }
        let app = json!({section: {"alias": "catalog:"}});
        let root = json!({"catalog": {"alias": ALIAS}});
        rows.push(row(format!("{section} catalog:"), root, app, User));
    }
    judge("direct", &rows)
}

#[test]
fn each_value_of_a_root_field_gives_the_result_of_the_second_table() -> Fine {
    let mut rows = Vec::new();
    for (value, catalog, forced) in [
        ("npm:@f/shared@1.0.0", User, Every),
        ("npm:@f/shared", User, Every),
        (" npm:@f/shared@1.0.0 ", User, Every),
        ("npm:@f/shared@latest", User, Every),
        ("workspace:@f/shared@*", User, Every),
        ("npm:@f/shared-two@1.0.0", Free, Free),
        ("npm:other@1.0.0", Free, Free),
        ("./packages/shared", User, Every),
        (" ./packages/shared", User, Every),
        ("./packages/../packages/shared", User, Every),
        ("file:./packages/shared", User, Every),
        ("file:packages/shared", User, Every),
        ("link:./packages/shared", User, Every),
        ("link:packages/shared", User, Every),
        ("workspace:./packages/shared", User, Every),
        ("file:ROOT/packages/shared", Widens, Every),
        ("file://ROOT/packages/shared", Widens, Every),
        ("ROOT/packages/shared", Refused, Every),
        (".\\packages\\shared", Refused, Every),
        ("./packages/shared/vendor/v", Refused, Every),
        ("./packages", Refused, Every),
        (".", Refused, Every),
        ("file:", Refused, Every),
        ("file:./vendor/v", Refused, Free),
        ("../shared", Refused, Free),
        ("file:../shared", Refused, Free),
        ("file:../../packages/shared", Refused, Free),
        ("link:../shared", Refused, Free),
        ("workspace:../shared", Refused, Free),
        ("~/x", Refused, Free),
        ("./packages/shared-two", Refused, Free),
        ("workspace:*", Refused, Free),
        ("workspace:packages/shared", Refused, Every),
        ("packages/shared", Free, Free),
        ("@f/shared", Free, Free),
        ("1.0.0", Free, Free),
        ("catalog:x", Free, Free),
        ("", Free, Free),
    ] {
        let root = json!({"catalog": {"alias": value}});
        rows.push(row(
            format!("catalog {value:?}"),
            root,
            uses("catalog:"),
            catalog,
        ));
        for field in ["overrides", "resolutions"] {
            let root = json!({field: {"alias": value}});
            rows.push(row(
                format!("{field} {value:?}"),
                root,
                uses("1.0.0"),
                forced,
            ));
        }
    }
    judge("values", &rows)
}

fn catalog_places() -> Vec<Row> {
    let entry = || json!({"alias": ALIAS});
    let old = || json!({"alias": "1.0.0"});
    let spaces =
        |more: Value| json!({"workspaces": merged(json!({"packages": ["packages/*"]}), &more)});
    let top = || json!({"catalog": entry()});
    let both = |more: Value| merged(spaces(more), &top());
    let named = || json!({"catalogs": {"x": entry()}});
    let mut rows = Vec::new();
    for (name, root, spec, reach) in [
        ("top catalog", top(), "catalog:", User),
        ("top catalogs", named(), "catalog:x", User),
        ("workspaces.catalog", spaces(top()), "catalog:", User),
        ("workspaces.catalogs", spaces(named()), "catalog:x", User),
        (
            "both, workspaces has it",
            merged(spaces(top()), &json!({"catalog": old()})),
            "catalog:",
            User,
        ),
        (
            "both, top has it",
            both(json!({"catalog": old()})),
            "catalog:",
            Free,
        ),
        (
            "hidden by another name",
            both(json!({"catalog": {"left": "1.0.0"}})),
            "catalog:",
            Free,
        ),
        (
            "hidden by an empty catalog",
            both(json!({"catalog": {}})),
            "catalog:",
            Free,
        ),
        (
            "hidden by empty catalogs",
            both(json!({"catalogs": {}})),
            "catalog:",
            Free,
        ),
        (
            "hidden by null",
            both(json!({"catalogs": null})),
            "catalog:",
            Free,
        ),
        (
            "workspaces with no catalog",
            merged(spaces(json!({})), &named()),
            "catalog:x",
            User,
        ),
        (
            "catalogs.default",
            json!({"catalogs": {"default": entry()}}),
            "catalog:",
            User,
        ),
        (
            "catalogs with an empty name",
            json!({"catalogs": {"": entry()}}),
            "catalog:",
            User,
        ),
        (
            "catalogs.default by name",
            json!({"catalogs": {"default": entry()}}),
            "catalog:default",
            User,
        ),
        ("catalog as default", top(), "catalog:default", User),
        (
            "catalogs with an empty name, as default",
            json!({"catalogs": {"": entry()}}),
            "catalog:default",
            User,
        ),
        (
            "two tables, the first leaves the project",
            json!({"catalog": {"alias": "../../far"}, "catalogs": {"default": old()}}),
            "catalog:",
            Refused,
        ),
        (
            "two tables, the first names no package",
            json!({"catalog": {"alias": "workspace:*"}, "catalogs": {"default": entry()}}),
            "catalog:default",
            Refused,
        ),
        (
            "catalog and catalogs.default",
            json!({"catalog": {"left": "1.0.0"}, "catalogs": {"default": entry()}}),
            "catalog:",
            User,
        ),
        ("space before", top(), " catalog:", User),
        ("space after", top(), "catalog: ", User),
        ("space in the name", named(), "catalog: x ", User),
        ("tab in the name", top(), "catalog:\tdefault", User),
        (
            "space in the key",
            json!({"catalogs": {" x ": entry()}}),
            "catalog:x",
            Free,
        ),
        ("upper case", top(), "CATALOG:", Free),
        ("upper case name", named(), "catalog:X", Free),
        ("no such catalog", named(), "catalog:y", Free),
        (
            "no entry",
            json!({"catalog": {"left": ALIAS}}),
            "catalog:",
            Free,
        ),
        ("no catalog at all", json!({}), "catalog:", Free),
        (
            "unused entry",
            json!({"catalog": {"left": "../../far", "alias": "1.0.0"}}),
            "catalog:",
            Free,
        ),
        (
            "unused catalog",
            json!({"catalog": old(), "catalogs": {"x": {"alias": "../../far"}}}),
            "catalog:",
            Free,
        ),
        ("a list", json!({"catalog": [ALIAS]}), "catalog:", Free),
        (
            "a number",
            json!({"catalog": {"alias": 1}}),
            "catalog:",
            Free,
        ),
        (
            "a number beside it",
            json!({"catalog": {"left": 1, "alias": ALIAS}}),
            "catalog:",
            User,
        ),
    ] {
        rows.push(row(name, root, uses(spec), reach));
    }
    let own = merged(uses("catalog:"), &top());
    rows.push(row("catalog of a package", json!({}), own, Free));
    let by_name = json!({"dependencies": {NAME: "catalog:"}});
    for value in ["1.0.0", "workspace:*"] {
        let root = json!({"catalog": {NAME: value}});
        rows.push(row(
            format!("workspace name {value}"),
            root,
            by_name.clone(),
            User,
        ));
    }
    rows
}

fn override_keys(field: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut add = |name: &str, fields: Value, reach| {
        let app = merged(uses("1.0.0"), &fields["app"]);
        rows.push(row(
            format!("{field} {name}"),
            fields["root"].clone(),
            app,
            reach,
        ));
    };
    for key in [
        "alias",
        "alias@1.0.0",
        "alias@2.0.0",
        "alias@>=1.0.0",
        "**/alias",
        "app/alias",
        "app>alias",
        "app/**/alias",
        "ext/left",
        "ext>left",
        "ext@1.0.0>left",
        "left",
    ] {
        add(key, json!({"root": {field: {key: ALIAS}}}), Every);
    }
    for key in [
        "@f/shared",
        "extname>@f/shared",
        "extname> @f/shared",
        "extname/@f/shared",
        "**/@f/shared",
        "@f/shared@1.0.0",
        "@f/shared@^1.0.0",
        "@f/shared@>=1.0.0",
        "@f/shared@>0",
        "@f/shared@npm:x",
        "extname@1.0.0>@f/shared@^1.0.0",
        "my-@f/shared>@f/shared",
    ] {
        add(key, json!({"root": {field: {key: "workspace:*"}}}), Every);
    }
    for value in ["workspace:^", "*", "3.0.0", "1.0.0", "catalog:", "$x"] {
        add(
            &format!("own key, {value}"),
            json!({"root": {field: {NAME: value}}}),
            Every,
        );
    }
    for key in [
        "@f/shared-two",
        "@x/@f/shared-two",
        "@f/shared/left",
        "x@f/shared",
        "shared",
        "@types/shared",
    ] {
        add(key, json!({"root": {field: {key: "workspace:*"}}}), Free);
    }
    for (name, value) in [
        ("object with a dot", json!({"alias": {".": ALIAS}})),
        ("object of a parent", json!({"ext": {"left": ALIAS}})),
        (
            "object with both",
            json!({"ext": {".": "1.0.0", "left": ALIAS}}),
        ),
        ("own key in an object", json!({"ext": {NAME: "*"}})),
        ("own key with a dot", json!({NAME: {".": "*"}})),
        ("number beside it", json!({"left": 1, "alias": ALIAS})),
    ] {
        add(name, json!({"root": {field: value}}), Every);
    }
    add("a list", json!({"root": {field: [ALIAS]}}), Free);
    add("a text", json!({"root": {field: ALIAS}}), Free);
    add(
        "of a package",
        json!({"app": {field: {"alias": ALIAS}}}),
        Free,
    );
    for section in SECTIONS {
        let root = json!({field: {"alias": "$left"}, section: {"left": ALIAS}});
        add(
            &format!("$ from the root {section}"),
            json!({"root": root}),
            Every,
        );
    }
    let left = |value: &str| json!({field: {"alias": "$left"}, "dependencies": {"left": value}});
    let with = |more: Value, to: Value| json!({"root": merged(to, &more)});
    add(
        "$ to a path",
        with(json!({}), left("./packages/shared")),
        Every,
    );
    add("$ to a version", with(json!({}), left("1.0.0")), Free);
    add(
        "$ to a catalog value of the key",
        with(
            json!({"catalog": {"left": "1.0.0", "alias": ALIAS}}),
            left("catalog:"),
        ),
        Every,
    );
    add(
        "$ with no such name",
        json!({"root": {field: {"alias": "$left"}}}),
        Free,
    );
    for key in ["alias", "**/alias", "alias@>=1.0.0"] {
        let root = json!({field: {key: "catalog:"}, "catalog": {"alias": ALIAS}});
        add(&format!("{key} catalog:"), json!({"root": root}), Every);
    }
    let empty = json!({field: {"alias": "catalog:default"}, "catalogs": {"": {"alias": ALIAS}}});
    add("catalog:default", json!({"root": empty}), Every);
    let named = json!({field: {"alias": " catalog:x"}, "catalogs": {"x": {"alias": ALIAS}}});
    add("catalog:x", json!({"root": named}), Every);
    let other = json!({field: {"alias": "catalog:"}, "catalog": {"left": ALIAS}});
    add("catalog: with no entry", json!({"root": other}), Free);
    rows
}

#[test]
fn each_place_and_key_of_a_root_field_gives_the_result_of_the_third_table() -> Fine {
    let mut rows = catalog_places();
    for field in ["overrides", "resolutions"] {
        rows.extend(override_keys(field));
        let app = json!({"dependencies": {"alias": "1.0.0", "left": ALIAS}});
        let root = json!({field: {"other": "$left"}});
        rows.push(row(format!("{field} $ from a package"), root, app, Every));
    }
    for (name, first, second) in [
        ("overrides hides resolutions", "1.0.0", ALIAS),
        ("overrides has it", ALIAS, "1.0.0"),
    ] {
        let root = json!({"overrides": {"alias": first}, "resolutions": {"alias": second}});
        rows.push(row(name, root, uses("1.0.0"), Every));
    }
    for field in ["overrides", "resolutions"] {
        for key in [
            "plain-two>plain",
            "plain-two/plain",
            "plain-two>plain@0.5.0",
            "@plain/ext>plain",
        ] {
            rows.push(Row {
                target: PLAIN,
                ..row(
                    format!("{field} {key}"),
                    json!({field: {key: "workspace:*"}}),
                    uses("1.0.0"),
                    Every,
                )
            });
        }
    }
    let pnpm = json!({"pnpm": {"overrides": {"alias": ALIAS}}});
    rows.push(row("pnpm.overrides", pnpm, uses("1.0.0"), Free));
    judge("places", &rows)
}

const LINKS: &str = "links the package";
const INSIDE: &str = "links a folder in the package";
const ABOVE: &str = "links a folder above the package";
const OTHER: &str = "links a folder with no package";
const FAILS: &str = "the install fails";
const TOP: &str = "custom_top";
const CUSTOM: &str = "packages/custom_dir";
const SCOPED: &str = "packages/@f/scoped";
const AT: &str = "packages/a@b";

const WORKSPACE_PATHS: [(&str, &str, &str, Reach); 45] = [
    ("packages/shared", SHARED, LINKS, Every),
    ("./packages/shared", SHARED, LINKS, Every),
    ("packages/custom_dir", CUSTOM, LINKS, Every),
    ("custom_top", TOP, LINKS, Every),
    ("./custom_top", TOP, LINKS, Every),
    ("packages/@f/scoped", SCOPED, LINKS, Every),
    ("./packages/@f/scoped", SCOPED, LINKS, Every),
    ("packages/a@b", AT, LINKS, Every),
    ("packages/shared/", SHARED, LINKS, Every),
    ("custom_top/", TOP, LINKS, Every),
    ("packages//shared", SHARED, LINKS, Every),
    ("packages\\shared", SHARED, LINKS, Every),
    ("custom_top\\", TOP, LINKS, Every),
    ("packages/../packages/shared", SHARED, LINKS, Every),
    ("x/../packages/shared", SHARED, LINKS, Every),
    ("ROOT/packages/shared", SHARED, LINKS, Every),
    ("//ROOT/packages/shared", SHARED, LINKS, Every),
    ("packages/shared/vendor/v", SHARED, INSIDE, Every),
    ("packages", SHARED, ABOVE, Every),
    ("packages/", SHARED, ABOVE, Every),
    ("", SHARED, ABOVE, Every),
    (".", SHARED, ABOVE, Every),
    ("packages/shared ", SHARED, FAILS, Every),
    ("vendor/v", SHARED, OTHER, Free),
    ("none", SHARED, FAILS, Free),
    ("packages/none", SHARED, FAILS, Free),
    ("packages/shared-two", SHARED, FAILS, Free),
    ("../shared", SHARED, FAILS, Free),
    ("~/x", SHARED, FAILS, Free),
    ("shared", SHARED, FAILS, Free),
    ("top", TOP, FAILS, Free),
    ("custom", CUSTOM, FAILS, Free),
    (" packages/shared", SHARED, FAILS, Free),
    ("/", SHARED, FAILS, Free),
    ("*", SHARED, FAILS, Free),
    ("^", SHARED, FAILS, Free),
    ("~", SHARED, FAILS, Free),
    ("1.0.0", SHARED, FAILS, Free),
    ("^1.0.0", SHARED, FAILS, Free),
    (">=1.0.0", SHARED, FAILS, Free),
    ("1.x", SHARED, FAILS, Free),
    ("1.0.0 - 2.0.0", SHARED, FAILS, Free),
    ("^1 || ^2", SHARED, FAILS, Free),
    ("latest", SHARED, FAILS, Free),
    ("packages/shared@*", SHARED, FAILS, Free),
];

fn workspace_values(field: &str, path: &str) -> Vec<(&'static str, Value)> {
    let value = format!("workspace:{path}");
    vec![
        ("value", json!({field: {"alias": value}})),
        (
            "space before",
            json!({field: {"alias": format!(" {value}")}}),
        ),
        ("file:", json!({field: {"alias": format!("file:{path}")}})),
        ("link:", json!({field: {"alias": format!("link:{path}")}})),
        ("parent /", json!({field: {"app/alias": value}})),
        ("parent >", json!({field: {"app>alias": value}})),
        ("object with a dot", json!({field: {"alias": {".": value}}})),
        (
            "object of a parent",
            json!({field: {"app": {"alias": value}}}),
        ),
        (
            "$ to the root",
            json!({field: {"alias": "$left"}, "dependencies": {"left": value}}),
        ),
        (
            "catalog:",
            json!({field: {"alias": "catalog:"}, "catalog": {"alias": value}}),
        ),
        (
            "catalog:x",
            json!({field: {"alias": "catalog:x"}, "catalogs": {"x": {"alias": value}}}),
        ),
    ]
}

#[test]
fn a_workspace_path_of_an_override_gives_the_result_of_the_same_file_path() -> Fine {
    let (base, head) = sides("routes-workspace-path")?;
    let more = [
        (TOP, "top"),
        (CUSTOM, "custom"),
        (SCOPED, "@f/scoped"),
        (AT, "at"),
    ];
    let every: BTreeSet<&str> = [APP, SHARED, PLAIN, LONE]
        .into_iter()
        .chain(more.map(|(dir, _)| dir))
        .collect();
    let mut wrong = Vec::new();
    for field in ["overrides", "resolutions"] {
        for (path, target, bun, reach) in WORKSPACE_PATHS {
            for (form, fields) in workspace_values(field, path) {
                let spaces = json!({"workspaces": ["packages/*", "packages/@f/*", TOP]});
                for side in [&base, &head] {
                    put(side, &merged(fields.clone(), &spaces), &uses("1.0.0"))?;
                    let folders = [
                        ("packages", "above"),
                        ("packages/shared/vendor/v", "v"),
                        ("vendor/v", "v"),
                    ];
                    for (dir, name) in more.into_iter().chain(folders) {
                        let text = json!({"name": name, "version": "1.0.0"}).to_string();
                        write(side, &format!("{dir}/package.json"), &text)?;
                    }
                }
                let result = change(&base, &head, target);
                let expected = if reach == Every {
                    every.clone()
                } else {
                    BTreeSet::from([target])
                };
                if result.is_all() || result.packages() != expected {
                    wrong.push(format!(
                        "{field} {form} {path:?}: expected {reach:?} (Bun: {bun}), found {:?}",
                        result.packages()
                    ));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} rows:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    Ok(())
}

#[test]
fn a_route_that_the_head_removes_still_picks_its_users() -> Fine {
    for (name, root, app, reach) in [
        ("alias", json!({}), uses(ALIAS), User),
        (
            "catalog",
            json!({"catalog": {"alias": ALIAS}}),
            uses("catalog:"),
            User,
        ),
        (
            "overrides",
            json!({"overrides": {"alias": ALIAS}}),
            uses("1.0.0"),
            Every,
        ),
        (
            "path",
            json!({"resolutions": {"alias": "./packages/shared"}}),
            uses("1.0.0"),
            Every,
        ),
    ] {
        let (base, head) = sides(&format!("routes-removed-{name}"))?;
        put(&base, &root, &app)?;
        put(&head, &json!({}), &uses("1.0.0"))?;
        let found = reached(&change(&base, &head, SHARED), SHARED);
        assert_eq!(found, Some(reach), "{name}");
    }
    Ok(())
}

#[test]
fn a_package_that_the_head_removes_still_picks_the_users_of_a_root_field() -> Fine {
    for value in ["./packages/shared", "file:ROOT/packages/shared"] {
        let (base, head) = sides(&format!("routes-gone-{}", value.len()))?;
        put(
            &base,
            &json!({"overrides": {"alias": value}}),
            &uses("1.0.0"),
        )?;
        put(&head, &json!({}), &uses("1.0.0"))?;
        std::fs::remove_dir_all(head.join(SHARED))?;
        let result = change(&base, &head, SHARED);
        assert!(!result.is_all(), "{value}: {result:?}");
        let users = BTreeSet::from([APP, PLAIN, LONE]);
        assert_eq!(result.packages(), users, "{value}");
    }
    Ok(())
}

#[test]
fn a_path_of_a_root_field_follows_a_link_in_the_repository() -> Fine {
    let (base, head) = sides("routes-link")?;
    for side in [&base, &head] {
        put(
            side,
            &json!({"overrides": {"alias": "file:./current"}}),
            &uses("1.0.0"),
        )?;
    }
    std::os::unix::fs::symlink("packages/shared", head.join("current"))?;
    let found = reached(&change(&base, &head, SHARED), SHARED);
    assert_eq!(found, Some(Every));
    Ok(())
}

#[test]
fn root_fields_and_aliases_that_name_no_workspace_package_change_no_pick() -> Fine {
    let own = json!({"dependencies": {"left-pad": "1.3.0", "plain": "workspace:*"}});
    let root = json!({
        "dependencies": {"left-pad": "1.3.0", "ext": "file:../ext"},
        "catalog": {"react": "^19.0.0"},
        "catalogs": {"old": {"react": "^18.0.0"}},
        "overrides": {
            "left-pad": "1.3.1",
            "react": "npm:preact@10.0.0",
            "@types/plain": "1.0.0",
            "plain-two": "2.0.0",
            "far": "file:../fork",
            "near": "file:./vendor/v",
            "same": "$left-pad",
            "ext": {"left-pad": "1.3.2"}
        },
        "resolutions": {"**/lodash": "4.17.21", "@f/shared-two": "npm:@f/shared-three@1.0.0"}
    });
    let more = merged(
        own.clone(),
        &json!({"devDependencies": {
            "react": "npm:@preact/compat@17.0.0",
            "vue": "catalog:",
            "react-dom": "catalog:old"
        }}),
    );
    let mut found = Vec::new();
    for (name, root, app) in [("without", json!({}), own), ("with", root, more)] {
        let (base, head) = sides(&format!("routes-none-{name}"))?;
        for side in [&base, &head] {
            put(side, &root, &app)?;
        }
        let picks = [APP, SHARED, PLAIN, LONE].map(|dir| change(&base, &head, dir));
        let closures = [APP, SHARED, PLAIN, LONE]
            .map(|dir| with_dependencies(&head, &BTreeSet::from([dir.to_owned()])));
        found.push((picks, closures));
    }
    let picked = |at: usize| found[0].0[at].packages();
    assert_eq!(picked(0), BTreeSet::from([APP]));
    assert_eq!(picked(1), BTreeSet::from([SHARED]));
    assert_eq!(picked(2), BTreeSet::from([APP, PLAIN]));
    assert_eq!(picked(3), BTreeSet::from([LONE]));
    assert_eq!(found[0], found[1]);
    Ok(())
}
