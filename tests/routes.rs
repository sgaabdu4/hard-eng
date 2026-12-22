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

fn cut_parent(key: &str) -> Option<(&str, &str)> {
    let mut end = key.len();
    while let Some(at) = key.get(..end)?.rfind(['/', '>']) {
        let (before, after) = (key.get(..at)?, key.get(at + 1..)?);
        let last = before.rsplit(['/', '>']).next()?;
        let is_scope = key.get(at..)?.starts_with('/') && last.starts_with('@');
        let is_any = key.get(at..)?.starts_with('/') && last == "**";
        let is_sign = after.starts_with(|letter: char| letter == '=' || letter.is_ascii_digit());
        if !is_scope && !is_any && !is_sign {
            return Some((before, after));
        }
        end = at;
    }
    None
}

fn twins(root: &Value) -> Vec<Value> {
    let mut found = Vec::new();
    for field in ["overrides", "resolutions"] {
        let entries = root.get(field).and_then(Value::as_object);
        for (key, value) in entries.into_iter().flatten() {
            let whole = key.as_str();
            let (mut key, mut value) = (whole, value.clone());
            while let Some((parent, name)) = cut_parent(key) {
                value = json!({name: value});
                let mut twin = root.clone();
                if let Some(entries) = twin[field].as_object_mut() {
                    entries.remove(whole);
                    entries.insert(parent.to_owned(), value.clone());
                }
                found.push(twin);
                key = parent;
            }
        }
    }
    found
}

fn judge(table: &str, rows: &[Row]) -> Fine {
    let objects = rows.iter().flat_map(|one| {
        twins(&one.root).into_iter().map(|root| Row {
            name: format!("{} as {root}", one.name),
            root,
            app: one.app.clone(),
            ..*one
        })
    });
    let objects: Vec<Row> = objects.collect();
    let rows: Vec<&Row> = rows.iter().chain(&objects).collect();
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
        ("file:./vendor/v", Refused, Every),
        ("../shared", Refused, Every),
        ("file:../shared", Refused, Every),
        ("file:../../packages/shared", Refused, Every),
        ("link:../shared", Refused, Every),
        ("workspace:../shared", Refused, Every),
        ("~/x", Refused, Every),
        ("./packages/shared-two", Refused, Every),
        ("workspace:*", Refused, Every),
        ("workspace:packages/shared", Refused, Every),
        ("packages/shared", Free, Every),
        ("@f/shared", Free, Every),
        ("1.0.0", Free, Free),
        ("catalog:x", Free, Every),
        ("", Free, Every),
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
    for value in ["1.0.0", "workspace:*", "workspace:packages/shared"] {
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
    for value in [
        "workspace:*",
        "workspace:^",
        "workspace:~",
        "workspace:^1.0.0",
        "*",
        "3.0.0",
        "1.0.0",
        "catalog:",
        "$x",
    ] {
        add(
            &format!("own key, {value}"),
            json!({"root": {field: {NAME: value}}}),
            Every,
        );
    }
    for (key, reach) in [
        ("@f/shared-two", Free),
        ("@f/shared/left", Free),
        ("shared", Free),
        ("@types/shared", Free),
        ("@x/@f/shared-two", Every),
        ("x@f/shared", Every),
    ] {
        add(key, json!({"root": {field: {key: "1.0.0"}}}), reach);
        let name = format!("{key} with workspace:*");
        add(&name, json!({"root": {field: {key: "workspace:*"}}}), Every);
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
    add("a list", json!({"root": {field: [ALIAS]}}), Every);
    add("a text", json!({"root": {field: ALIAS}}), Every);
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
        Every,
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
    add("catalog: with no entry", json!({"root": other}), Every);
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
        for (key, value, reach) in [
            ("plain-two>plain", "workspace:*", Every),
            ("plain-two/plain", "workspace:*", Every),
            ("plain-two>plain@0.5.0", "workspace:*", Every),
            ("@plain/ext>plain", "workspace:*", Every),
            ("plain", "1.0.0", Every),
            ("ext>plain", "1.0.0", Every),
            ("ext/plain", "1.0.0", Every),
            ("plain@1.0.0", "1.0.0", Every),
            ("plain-two>plain", "1.0.0", Every),
            ("my-plain", "1.0.0", Free),
            ("ext>my-plain", "1.0.0", Free),
        ] {
            rows.push(Row {
                target: PLAIN,
                ..row(
                    format!("{field} {key} {value}"),
                    json!({field: {key: value}}),
                    uses("1.0.0"),
                    reach,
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

const WORKSPACE_PATHS: [(&str, &str, &str, Reach); 46] = [
    ("packages/@f", SCOPED, FAILS, Free),
    ("packages/shared", SHARED, LINKS, Free),
    ("./packages/shared", SHARED, LINKS, Free),
    ("packages/custom_dir", CUSTOM, LINKS, Free),
    ("custom_top", TOP, LINKS, Free),
    ("./custom_top", TOP, LINKS, Free),
    ("packages/@f/scoped", SCOPED, LINKS, Free),
    ("./packages/@f/scoped", SCOPED, LINKS, Free),
    ("packages/a@b", AT, LINKS, Free),
    ("packages/shared/", SHARED, LINKS, Free),
    ("custom_top/", TOP, LINKS, Free),
    ("packages//shared", SHARED, LINKS, Free),
    ("packages\\shared", SHARED, LINKS, Free),
    ("custom_top\\", TOP, LINKS, Free),
    ("packages/../packages/shared", SHARED, LINKS, Free),
    ("x/../packages/shared", SHARED, LINKS, Every),
    ("ROOT/packages/shared", SHARED, LINKS, Free),
    ("//ROOT/packages/shared", SHARED, LINKS, Free),
    ("packages/shared/vendor/v", SHARED, INSIDE, Free),
    ("packages", SHARED, ABOVE, Every),
    ("packages/", SHARED, ABOVE, Every),
    ("", SHARED, ABOVE, Every),
    (".", SHARED, ABOVE, Every),
    ("packages/shared ", SHARED, FAILS, Free),
    ("vendor/v", SHARED, OTHER, Every),
    ("none", SHARED, FAILS, Every),
    ("packages/none", SHARED, FAILS, Every),
    ("packages/shared-two", SHARED, FAILS, Every),
    ("../shared", SHARED, FAILS, Every),
    ("~/x", SHARED, FAILS, Every),
    ("shared", SHARED, FAILS, Every),
    ("top", TOP, FAILS, Every),
    ("custom", CUSTOM, FAILS, Every),
    (" packages/shared", SHARED, FAILS, Every),
    ("/", SHARED, FAILS, Every),
    ("*", SHARED, FAILS, Every),
    ("^", SHARED, FAILS, Every),
    ("~", SHARED, FAILS, Every),
    ("1.0.0", SHARED, FAILS, Every),
    ("^1.0.0", SHARED, FAILS, Every),
    (">=1.0.0", SHARED, FAILS, Every),
    ("1.x", SHARED, FAILS, Every),
    ("1.0.0 - 2.0.0", SHARED, FAILS, Every),
    ("^1 || ^2", SHARED, FAILS, Every),
    ("latest", SHARED, FAILS, Every),
    ("packages/shared@*", SHARED, FAILS, Every),
];

fn wrapped(field: &str, value: &str) -> Vec<(&'static str, Value)> {
    vec![
        ("value", json!({field: {"alias": value}})),
        (
            "space before",
            json!({field: {"alias": format!(" {value}")}}),
        ),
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

fn workspace_values(field: &str, path: &str) -> Vec<(&'static str, Value)> {
    let mut found = wrapped(field, &format!("workspace:{path}"));
    found.push(("file:", json!({field: {"alias": format!("file:{path}")}})));
    found.push(("link:", json!({field: {"alias": format!("link:{path}")}})));
    found
}

fn apart(base: &Path, head: &Path) -> Option<Reach> {
    let result = change(base, head, LONE);
    if result.is_all() {
        None
    } else if result.packages() == BTreeSet::from([LONE]) {
        Some(Free)
    } else if result.packages() == BTreeSet::from([APP, SHARED, PLAIN, LONE]) {
        Some(Every)
    } else {
        None
    }
}

fn judge_apart(table: &str, rows: &[(String, Value, Value, Reach)]) -> Fine {
    let objects = rows.iter().flat_map(|(name, root, app, reach)| {
        let twin = move |root| (format!("{name} as {root}"), root, app.clone(), *reach);
        twins(root).into_iter().map(twin)
    });
    let objects: Vec<_> = objects.collect();
    let rows: Vec<_> = rows.iter().chain(&objects).collect();
    let (base, head) = sides(&format!("routes-{table}"))?;
    let mut wrong = Vec::new();
    for (name, root, app, reach) in &rows {
        for side in [&base, &head] {
            put(side, root, app)?;
            let text = json!({"name": "v", "version": "1.0.0"}).to_string();
            write(side, "packages/shared/vendor/v/package.json", &text)?;
        }
        let found = apart(&base, &head);
        if found != Some(*reach) {
            wrong.push(format!("{name}: expected {reach:?}, found {found:?}"));
        }
        for side in [&base, &head] {
            let closure = with_dependencies(side, &BTreeSet::from([APP.to_owned()]));
            let is_reached = closure.is_ok_and(|dirs| dirs.contains(LONE));
            if is_reached != (*reach == Every) {
                wrong.push(format!("{name}: one side alone gives another result"));
            }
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

const LEAVING: [&str; 18] = [
    "workspace:../head",
    "workspace:../head/",
    "workspace:..\\head",
    "workspace:./../head",
    "workspace:packages/../../head",
    "workspace:ROOT/../head",
    "file:../head",
    "link:../head",
    "../head",
    "..\\head",
    "packages/../../head",
    "workspace:../head/REL",
    "workspace:./../head/REL",
    "workspace:packages/../../head/REL",
    "workspace:ROOT/../head/REL",
    "file:../head/REL",
    "link:../head/REL",
    "../head/REL",
];

#[test]
fn a_path_that_steps_above_the_root_and_comes_back_reaches_every_package() -> Fine {
    let mut rows = Vec::new();
    for field in ["overrides", "resolutions"] {
        for value in LEAVING {
            let places = if value.ends_with("REL") {
                &[
                    "packages",
                    "packages/shared",
                    "packages/shared/vendor/v",
                    "packages/gone",
                ][..]
            } else {
                &[""][..]
            };
            for place in places {
                let value = value.replace("REL", place);
                for (form, root) in wrapped(field, &value) {
                    let name = format!("{field} {form} {value:?}");
                    rows.push((name, root, uses("1.0.0"), Every));
                }
            }
        }
    }
    judge_apart("leaving", &rows)
}

#[test]
fn a_parent_key_that_ends_with_white_space_reaches_every_package() -> Fine {
    let mut rows = Vec::new();
    for field in ["overrides", "resolutions"] {
        for key in [
            "extname>@f/shared",
            "extname> @f/shared",
            " extname>@f/shared",
            "plain-two>plain",
            "@plain/ext>plain",
            "app>alias",
        ] {
            for space in [" ", "   ", "\t", "\n", "\r", "\r\n"] {
                for value in [
                    "workspace:*",
                    "workspace:^",
                    "3.0.0",
                    "1.0.0",
                    "*",
                    "catalog:",
                    "catalog:x",
                    "$x",
                ] {
                    let key = format!("{key}{space}");
                    let name = format!("{field} {key:?} {value}");
                    let entry = json!({"@f/shared": "1.0.0", "plain": "1.0.0", "alias": "1.0.0"});
                    let root = json!({
                        field: {key: value},
                        "dependencies": {"x": "1.0.0"},
                        "catalog": entry,
                        "catalogs": {"x": entry}
                    });
                    rows.push((name, root, uses("1.0.0"), Every));
                }
            }
        }
    }
    judge_apart("white-space", &rows)
}

const KEYS: [(&str, &str, &str); 25] = [
    ("name", "left", ".left"),
    ("name", "left", "-left"),
    ("range of a parent", "ext@1.0.0>left", "ext@>=1.0.0>left"),
    ("name", "left", "left "),
    ("name", "left", " left"),
    ("name", "left", "left\u{a0}"),
    ("name", "left", "Left"),
    ("name", "left", "le%ft"),
    ("name with a digit, a dot, _ and -", "2le_f.t-1", "_left"),
    ("name with a scope", "@x/left", "@x/"),
    ("name with a scope", "@x/left", "@/left"),
    ("name with a scope", "@x/left", "@x/@y/left"),
    ("parent with >", "ext>left", "ext>>left"),
    ("parent with >", "ext>left", "ext> left"),
    ("parent with >", "ext>left", ">left"),
    ("parent with /", "ext/left", "ext//left"),
    ("parent with /", "@x/ext/left", "/left"),
    ("any parent", "**/left", "*/left"),
    ("any parent below a parent", "app/**/left", "app/***/left"),
    ("range", "left@1.0.0", "left@"),
    ("range", "left@>=1.0.0 <2.0.0", "left@>=1.0.0 <2.0.0 "),
    ("range", "left@^1", "left@next"),
    ("range of a parent", "ext@1.0.0>left", "ext@1.0.0>left>"),
    ("range of a parent", "ext@^1/left", "ext@next/left"),
    ("range of a parent", "@x/ext@1.x>left", "@x/ext@1.x >left"),
];

const VALUES: [(&str, &str, &str); 53] = [
    ("npm: name and tag", "npm:other@next", "npm:other@plain"),
    ("part of a version", "1.X", "1.Y"),
    ("part of a version", "1.*", "1.**"),
    ("any version", "X", "X."),
    ("label", "1.0.0-beta.1", "1.0.0-beta.rc"),
    ("$ to a free value", "$free", " $free"),
    ("catalog: by name", "catalog:x", " catalog:x"),
    ("catalog: by name", "catalog:x", "catalog: x"),
    ("version", "1.0.0", "1.0.0 "),
    ("version", "1.0.0", " 1.0.0"),
    ("version", "1.0.0", "1.0.0.0"),
    ("version", "1.0.0", "1.0.0.tgz"),
    ("version", "1.0.0", "v1.0.0"),
    ("version", "1.0.0", "1.0.0+b"),
    ("part of a version", "1", "1."),
    ("part of a version", "1.2", "1..2"),
    ("part of a version", "1.x", "1.y"),
    ("any version", "*", "**"),
    ("any version", "x", "x.tgz"),
    ("label", "1.0.0-beta.1", "1.0.0-beta.tgz"),
    ("label", "1.0.0-rc-66855b96-20241106", "1.0.0-"),
    ("sign", "^1.0.0", "^"),
    ("sign", "~1.2", "~"),
    ("sign", "~1.2", "~/1.2"),
    ("sign", "=1.0.0", "==1.0.0"),
    ("sign", ">1", "> 1"),
    ("sign", "<=2.0.0", "=<2.0.0"),
    ("two signs", ">=1.0.0 <2.0.0", ">=1.0.0  <2.0.0"),
    ("two signs", ">=1.0.0 <2.0.0", "1.0.0 - 2.0.0"),
    ("two ranges", "^1 || ^2", "^1||^2"),
    ("tag", "latest", "latest "),
    ("tag", "latest", "latest.tgz"),
    ("tag", "next-14_a", "next/14"),
    ("tag", "next", "-next"),
    ("tag", "next", "plain"),
    ("npm: name", "npm:other", "npm:"),
    ("npm: name", "npm:other", "npm:Other"),
    ("npm: name", "npm:other", " npm:other"),
    ("npm: name", "npm:other", "npm: other"),
    ("npm: name", "npm:other", "NPM:other"),
    ("npm: name with a scope", "npm:@x/other", "npm:@x"),
    ("npm: name and range", "npm:other@^1.0.0", "npm:other@"),
    (
        "npm: name and range",
        "npm:other@^1.0.0",
        "npm:other@^1.0.0 ",
    ),
    ("npm: name and tag", "npm:other@next", "npm:other@file:x"),
    ("$ to a free value", "$free", "$fre"),
    ("$ to a free value", "$free", "$"),
    ("$ to a free value", "$free", "$far"),
    ("catalog:", "catalog:", "catalog"),
    ("catalog: by name", "catalog:x", "catalog:y"),
    ("catalog: by name", "catalog:x", "catalog:far"),
    ("catalog: by name", "catalog:x", "catalog:number"),
    ("no address", "1.0.0", "https://x.invalid/a.tgz"),
    ("no address", "1.0.0", "github:a/b"),
];

#[test]
fn an_entry_is_free_only_in_a_form_of_the_closed_list() -> Fine {
    let mut rows = Vec::new();
    for field in ["overrides", "resolutions"] {
        let mut add = |name: String, entries: Value, reach| {
            let entry = |value: Value| json!({"left": value, "alias": "1.0.0"});
            let root = json!({
                field: entries,
                "dependencies": {"free": "1.0.0", "far": "file:../far"},
                "catalog": entry(json!("1.0.0")),
                "catalogs": {
                    "x": entry(json!("^1.0.0")),
                    "far": entry(json!("file:../far")),
                    "number": entry(json!(1))
                }
            });
            rows.push((format!("{field} {name}"), root, uses("1.0.0"), reach));
        };
        for (form, key, near) in KEYS {
            add(format!("key {form} {key:?}"), json!({key: "1.0.0"}), Free);
            add(
                format!("key not {form} {near:?}"),
                json!({near: "1.0.0"}),
                Every,
            );
        }
        for (form, value, near) in VALUES {
            let reach = if near == "catalog" { Free } else { Every };
            add(
                format!("value {form} {value:?}"),
                json!({"left": value}),
                Free,
            );
            add(
                format!("value not {form} {near:?}"),
                json!({"left": near}),
                reach,
            );
            add(
                format!("value with a dot {value:?}"),
                json!({"left": {".": value}}),
                Free,
            );
            add(
                format!("value below a parent {near:?}"),
                json!({"@x/ext": {"left": near}}),
                reach,
            );
        }
        for (name, entries, reach) in [
            ("no entry", json!({}), Free),
            ("null", json!(null), Every),
            (
                "object below a name",
                json!({"ext": {"left": "1.0.0"}}),
                Free,
            ),
            ("empty object below a name", json!({"ext": {}}), Every),
            (
                "space in a parent",
                json!({"ext ": {"left": "1.0.0"}}),
                Every,
            ),
            ("dot with no parent", json!({".": "1.0.0"}), Every),
            ("number", json!({"left": 1}), Every),
            ("null value", json!({"left": null}), Every),
            ("list value", json!({"left": ["1.0.0"]}), Every),
            (
                "one free and one unread",
                json!({"left": "1.0.0", "right": "./x"}),
                Every,
            ),
            ("link", json!({"left": "npm:plain@1.0.0"}), Free),
            (
                "link with an unread end",
                json!({"left": "npm:plain@file:x"}),
                Every,
            ),
            ("empty list", json!([]), Every),
            ("empty text", json!(""), Every),
            ("link by name", json!({"plain": "1.0.0"}), Free),
            (
                "link by the name of a parent",
                json!({"plain@1.0.0>left": "1.0.0"}),
                Free,
            ),
            (
                "link by name to a far place",
                json!({"plain": "../far"}),
                Every,
            ),
            (
                "link by name and path",
                json!({"plain": "./packages/plain"}),
                Free,
            ),
            (
                "link by path",
                json!({"left": "workspace:packages/plain"}),
                Free,
            ),
            (
                "link with spaces",
                json!({"left": " npm:plain@1.0.0 "}),
                Free,
            ),
            (
                "workspace:* beside a name",
                json!({"plain": "workspace:*"}),
                Free,
            ),
            (
                "workspace:^ beside a name",
                json!({"plain": "workspace:^"}),
                Free,
            ),
            (
                "workspace:~ beside a name",
                json!({"plain": "workspace:~"}),
                Free,
            ),
            (
                "a range beside a name",
                json!({"plain": "workspace:^1.0.0"}),
                Free,
            ),
            (
                "a scope beside workspace:*",
                json!({NAME: "workspace:*"}),
                Free,
            ),
            (
                "a scope beside workspace:^",
                json!({NAME: "workspace:^"}),
                Free,
            ),
            (
                "a scope beside workspace:~",
                json!({NAME: "workspace:~"}),
                Free,
            ),
            (
                "a scope beside a range",
                json!({NAME: "workspace:^1.0.0"}),
                Free,
            ),
            (
                "a parent before the name",
                json!({"ext>plain": "workspace:*"}),
                Free,
            ),
            (
                "no name beside workspace:*",
                json!({"left": "workspace:*"}),
                Every,
            ),
            (
                "no name beside workspace:^",
                json!({"left": "workspace:^"}),
                Every,
            ),
            (
                "no name beside workspace:~",
                json!({"left": "workspace:~"}),
                Every,
            ),
            (
                "no name beside a range",
                json!({"left": "workspace:^1.0.0"}),
                Every,
            ),
            (
                "no range beside a name",
                json!({"plain": "workspace:^^1.0.0"}),
                Every,
            ),
            (
                "nothing beside a name",
                json!({"plain": "workspace:"}),
                Every,
            ),
            (
                "name after workspace:",
                json!({"left": "workspace:plain@^1.0.0"}),
                Every,
            ),
            (
                "unread end after workspace:",
                json!({"left": "workspace:plain@file:x"}),
                Every,
            ),
        ] {
            add(name.to_owned(), entries, reach);
        }
    }
    judge_apart("closed", &rows)
}

#[test]
fn a_workspace_value_names_one_package_only_when_its_place_exists() -> Fine {
    let (base, head) = sides("routes-missing-place")?;
    let inner = "@f";
    let all = BTreeSet::from([APP, SHARED, PLAIN, LONE, inner]);
    let mut wrong = Vec::new();
    for field in ["overrides", "resolutions"] {
        for key in ["left", NAME] {
            for (range, is_there) in [
                ("1.0.0", false),
                ("^", false),
                ("~", false),
                ("*", false),
                ("2.0.0", true),
            ] {
                let value = format!("workspace:{NAME}@{range}");
                let root = json!({field: {key: value}, "workspaces": ["packages/*", inner]});
                for side in [&base, &head] {
                    put(side, &root, &uses("1.0.0"))?;
                    for (dir, name) in [(inner, "inner"), ("@f/shared@2.0.0", "deep")] {
                        let text = json!({"name": name, "version": "1.0.0"}).to_string();
                        write(side, &format!("{dir}/package.json"), &text)?;
                    }
                }
                for changed in [SHARED, inner, LONE] {
                    let expected = if is_there && changed == LONE {
                        BTreeSet::from([LONE])
                    } else {
                        all.clone()
                    };
                    let found = change(&base, &head, changed);
                    if found.is_all() || found.packages() != expected {
                        wrong.push(format!(
                            "{field} {key} {value}, {changed} changes: found {:?}",
                            found.packages()
                        ));
                    }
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
fn an_object_parent_gives_the_result_of_the_same_parent_in_the_key() -> Fine {
    let mut rows = Vec::new();
    for field in ["overrides", "resolutions"] {
        for (name, entries, reach) in [
            ("object", json!({"plain@1.0.0": {"left": "1.0.0"}}), Every),
            ("key", json!({"plain@1.0.0>left": "1.0.0"}), Every),
            (
                "range cut in two",
                json!({"ext@": {"1.0.0": "1.0.0"}}),
                Every,
            ),
            ("no range", json!({"plain": {"left": "1.0.0"}}), Free),
            (
                "dot below",
                json!({"plain@1.0.0": {"left": {".": "1.0.0"}}}),
                Every,
            ),
            (
                "two objects",
                json!({"plain@1.0.0": {"ext": {"left": "1.0.0"}}}),
                Every,
            ),
        ] {
            rows.push(Row {
                target: PLAIN,
                ..row(
                    format!("{field} {name}"),
                    json!({field: entries}),
                    uses("1.0.0"),
                    reach,
                )
            });
        }
    }
    judge("object-parent", &rows)
}

#[test]
fn a_double_star_parent_as_an_object_reaches_every_package() -> Fine {
    let mut rows = Vec::new();
    for field in ["overrides", "resolutions"] {
        for (entry, reach) in [
            (json!({"**/left": "1.0.0"}), Free),
            (json!({"**": {"left": "1.0.0"}}), Every),
            (json!({"**": {".": "1.0.0"}}), Every),
            (json!({"**": "1.0.0"}), Every),
        ] {
            let name = format!("{field} {entry}");
            rows.push((name, json!({field: entry}), uses("1.0.0"), reach));
        }
    }
    judge_apart("double-star", &rows)
}

#[test]
fn an_object_parent_in_resolutions_links_what_its_key_form_links() -> Fine {
    let (base, head) = sides("routes-resolutions-object")?;
    let all = BTreeSet::from([APP, SHARED, PLAIN, LONE]);
    for value in ["1.0.0", "workspace:*"] {
        for entries in [
            json!({"plain@1.0.0>left": value}),
            json!({"plain@1.0.0": {"left": value}}),
        ] {
            for side in [&base, &head] {
                put(side, &json!({"resolutions": entries}), &uses("1.0.0"))?;
            }
            for (changed, expected) in [
                (PLAIN, &all),
                (SHARED, &BTreeSet::from([SHARED])),
                (LONE, &BTreeSet::from([LONE])),
            ] {
                let found = change(&base, &head, changed);
                assert!(!found.is_all(), "{entries} {changed}");
                assert_eq!(found.packages(), *expected, "{entries} {changed}");
            }
        }
    }
    Ok(())
}

#[test]
fn a_catalog_value_of_an_override_needs_an_entry_of_its_own_name() -> Fine {
    let mut rows = Vec::new();
    for field in ["overrides", "resolutions"] {
        for (key, catalog, reach) in [
            ("p@1.0.0>ext", json!({"p": "1.0.0"}), Every),
            ("p@1.0.0/ext", json!({"p": "1.0.0"}), Every),
            ("@f/shared@1.0.0>ext", json!({NAME: "1.0.0"}), Every),
            ("p@1.0.0>ext", json!({"p": "1.0.0", "ext": "1.0.0"}), Free),
            ("p@1.0.0>ext", json!({"p": 1, "ext": "1.0.0"}), Every),
            ("p@1.0.0>ext", json!({"ext": "1.0.0"}), Free),
            ("p>ext", json!({"p": "1.0.0"}), Every),
            ("ext", json!({"ext": "1.0.0"}), Free),
            ("ext", json!({"ext": "1.0.0", "other": ALIAS}), Free),
            ("p@1.0.0>ext", json!({"ext": "1.0.0", "other": 1}), Free),
        ] {
            let name = format!("{field} {key} {catalog}");
            let root = json!({field: {key: "catalog:"}, "catalog": catalog});
            rows.push((name, root, uses("1.0.0"), reach));
            let root = json!({field: {key: "$left"}, "dependencies": {"left": "catalog:"}, "catalog": catalog});
            rows.push((
                format!("{field} {key} $ {catalog}"),
                root,
                uses("1.0.0"),
                reach,
            ));
        }
    }
    judge_apart("own-catalog", &rows)
}

#[test]
fn a_catalog_entry_of_a_parent_keeps_its_link() -> Fine {
    let catalog = json!({"p": ALIAS, "ext": "1.0.0"});
    let root = json!({"overrides": {"p@1.0.0>ext": "catalog:"}, "catalog": catalog});
    judge(
        "parent-catalog",
        &[row("a link of a parent", root, uses("1.0.0"), Every)],
    )
}

#[test]
fn a_range_after_workspace_that_is_also_a_folder_names_the_package_in_it() -> Fine {
    let (base, head) = sides("routes-range-folder")?;
    let deep = "2.x";
    let all = BTreeSet::from([APP, SHARED, PLAIN, LONE, deep]);
    for field in ["overrides", "resolutions"] {
        for (key, changed, expected) in [
            (NAME, SHARED, &all),
            (NAME, deep, &all),
            (NAME, LONE, &BTreeSet::from([LONE])),
            ("left", SHARED, &BTreeSet::from([SHARED])),
            ("left", deep, &all),
            ("left", LONE, &BTreeSet::from([LONE])),
        ] {
            let root = json!({field: {key: "workspace:2.x"}, "workspaces": ["packages/*", deep]});
            for side in [&base, &head] {
                put(side, &root, &uses("1.0.0"))?;
                let text = json!({"name": "deep", "version": "1.0.0"}).to_string();
                write(side, "2.x/package.json", &text)?;
            }
            let found = change(&base, &head, changed);
            assert!(!found.is_all(), "{field} {key} {changed}");
            assert_eq!(found.packages(), *expected, "{field} {key} {changed}");
        }
    }
    Ok(())
}

#[test]
fn a_key_that_is_an_alias_of_a_workspace_package_is_not_free() -> Fine {
    let mut rows = Vec::new();
    for field in ["overrides", "resolutions"] {
        for (name, spec, reach) in [
            ("a version", "1.0.0", Free),
            ("another package", "npm:other@1.0.0", Free),
            ("an alias", ALIAS, Every),
            ("a name after workspace:", "workspace:@f/shared@*", Every),
            ("a path", "file:../shared", Every),
            ("a catalog value", "catalog:", Every),
        ] {
            let root = json!({field: {"alias": "2.0.0"}, "catalog": {"alias": ALIAS}});
            rows.push((format!("{field} {name}"), root, uses(spec), reach));
        }
        for (value, reach) in [
            ("1.0.0", Free),
            (ALIAS, Every),
            ("file:packages/shared", Every),
        ] {
            let root = json!({field: {"left": "2.0.0"}, "dependencies": {"left": value}});
            let name = format!("{field} the root {value}");
            rows.push((name, root, uses("1.0.0"), reach));
        }
    }
    for (entries, reach) in [
        (json!({"right": "npm:left"}), Free),
        (json!({"right": "npm:left@^1.0.0"}), Free),
        (json!({"plain@1.0.0>right": "1.0.0"}), Free),
        (json!({"plain@1.0.0>left": "1.0.0"}), Every),
    ] {
        let name = format!("a second name beside {entries}");
        let root = json!({"overrides": entries, "dependencies": {"left": ALIAS}});
        rows.push((name, root, uses("1.0.0"), reach));
    }
    for field in ["overrides", "resolutions"] {
        let app = json!({"dependencies": {NAME: "workspace:*"}});
        let root = json!({field: {NAME: "workspace:*"}});
        let name = format!("{field} the name of a package that a package uses");
        rows.push((name, root, app, Free));
    }
    let root = json!({"overrides": {"left": "2.0.0"}, "dependencies": {"a": 1, "left": ALIAS}});
    rows.push(("unread root".to_owned(), root, uses("1.0.0"), Every));
    judge_apart("known-alias", &rows)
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
                let far = if reach == Every {
                    every.clone()
                } else {
                    BTreeSet::from([LONE])
                };
                for (changed, expected) in [(target, &every), (LONE, &far)] {
                    let result = change(&base, &head, changed);
                    if result.is_all() || result.packages() != *expected {
                        wrong.push(format!(
                            "{field} {form} {path:?}, {changed}: expected {expected:?} (Bun: {bun}), found {:?}",
                            result.packages()
                        ));
                    }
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
