use super::{judge_rows, no, yes};

const SPEC: &str = r#"{
  // what the app takes
  "imports": {
    "@std/assert": "jsr:@std/assert@^1.0.0",
    "@std/path/": "jsr:/@std/path@1.0.0/",
    "dom": "npm:dom@18.2.0/client",
    "local": "./src/local.ts",
    "web": "https://example.invalid/x@1.0.0/mod.ts",
    "open": "npm:open"
  },
  "scopes": { "x/": { "pad": "npm:pad@1.2.0" } },
  "tasks": { "dev": "deno run main.ts" },
}"#;

const LOCK: &str = r#"{
  "version": "5",
  "specifiers": {
    "jsr:@std/assert@1": "1.0.19",
    "jsr:@std/internal@^1.0.12": "1.0.14",
    "jsr:@std/path@1.0.0": "1.0.0",
    "npm:dom@18.2.0": "18.2.0_react@18.2.0",
    "npm:in-code@2.0.0": "2.0.0"
  },
  "jsr": {
    "@std/assert@1.0.19": { "integrity": "«a1»", "dependencies": ["jsr:@std/internal"] },
    "@std/internal@1.0.14": { "integrity": "«a2»" },
    "@std/path@1.0.0": { "integrity": "«a3»" }
  },
  "npm": {
    "dom@18.2.0_react@18.2.0": { "integrity": "sha512-‹d1›", "dependencies": ["envify", "react"], "bin": true },
    "envify@1.4.0": { "integrity": "sha512-‹e1›" },
    "in-code@2.0.0": { "integrity": "sha512-‹i1›", "dependencies": ["react@18.2.0"] },
    "react@18.2.0": { "integrity": "sha512-‹r1›", "optionalDependencies": ["envify-old@npm:envify@1.4.0"] }
  },
  "workspace": {
    "dependencies": ["jsr:@std/assert@1", "jsr:@std/path@1.0.0", "npm:dom@18.2.0"],
    "members": { "m": { "dependencies": [] } }
  }
}"#;

const TOP: &str = "deno.json";
const LOCKED: &str = "deno.lock";
const PROJECT: [(&str, &str); 2] = [(TOP, SPEC), (LOCKED, LOCK)];

const PATH: [(&str, &str, &str); 6] = [
    (TOP, "path@1.0.0", "path@1.1.0"),
    (
        LOCKED,
        "jsr:@std/path@1.0.0\": \"1.0.0",
        "jsr:@std/path@1.1.0\": \"1.1.0",
    ),
    (LOCKED, "\"@std/path@1.0.0", "\"@std/path@1.1.0"),
    (LOCKED, "a3", "a4"),
    (LOCKED, "jsr:@std/path@1.0.0", "jsr:@std/path@1.1.0"),
    (TOP, "  // what the app takes", "// what the app takes"),
];

#[test]
fn a_move_of_versions_of_deno_imports_is_a_yes() {
    let rows = vec![
        yes(
            "one import",
            &PATH,
            &[
                "deno.json: jsr:@std/path 1.0.0 -> 1.1.0",
                "deno.lock: jsr:@std/path 1.0.0 -> 1.1.0",
            ],
        ),
        yes(
            "a range that Deno writes in another form, and a package that goes",
            &[
                (TOP, "@^1.0.0", "@^1.2.0"),
                (
                    LOCKED,
                    "jsr:@std/assert@1\": \"1.0.19",
                    "jsr:@std/assert@^1.2.0\": \"1.2.3",
                ),
                (LOCKED, "\"jsr:@std/internal@^1.0.12\": \"1.0.14\",", ""),
                (
                    LOCKED,
                    "@std/assert@1.0.19\": { \"integrity\": \"«a1»\", \"dependencies\": [\"jsr:@std/internal\"] }",
                    "@std/assert@1.2.3\": { \"integrity\": \"«a9»\" }",
                ),
                (
                    LOCKED,
                    "\"@std/internal@1.0.14\": { \"integrity\": \"«a2»\" },",
                    "",
                ),
                (LOCKED, "jsr:@std/assert@1\"", "jsr:@std/assert@^1.2.0\""),
            ],
            &[
                "deno.json: jsr:@std/assert ^1.0.0 -> ^1.2.0",
                "deno.lock: jsr:@std/assert 1.0.19 -> 1.2.3",
                "deno.lock: jsr:@std/internal 1.0.14 is gone",
            ],
        ),
        yes(
            "only the lock, in a range that stands",
            &[
                (LOCKED, "1.0.14", "1.0.15"),
                (LOCKED, "1.0.14", "1.0.15"),
                (LOCKED, "a2", "a5"),
            ],
            &["deno.lock: jsr:@std/internal 1.0.14 -> 1.0.15"],
        ),
        yes(
            "a package of npm with a peer, and a new one",
            &[
                (TOP, "18.2.0/client", "18.3.1/client"),
                (
                    LOCKED,
                    "npm:dom@18.2.0\": \"18.2.0_",
                    "npm:dom@18.3.1\": \"18.3.1_",
                ),
                (
                    LOCKED,
                    "dom@18.2.0_react@18.2.0\": { \"integrity\": \"sha512-‹d1›\", \"dependencies\": [\"envify\"",
                    "dom@18.3.1_react@18.2.0\": { \"integrity\": \"sha512-‹d2›\", \"dependencies\": [\"more\"",
                ),
                (
                    LOCKED,
                    "\"react@18.2.0\": {",
                    "\"more@0.1.0\": { \"integrity\": \"sha512-‹m1›\" },\n    \"react@18.2.0\": {",
                ),
                (LOCKED, "npm:dom@18.2.0", "npm:dom@18.3.1"),
            ],
            &[
                "deno.json: npm:dom 18.2.0 -> 18.3.1",
                "deno.lock: npm:dom 18.2.0 -> 18.3.1",
                "deno.lock: npm:more 0.1.0 is new",
            ],
        ),
    ];
    judge_rows(&PROJECT, &[LOCKED], rows);
}

#[test]
fn another_change_of_deno_settings_is_a_no() {
    let unread = "which has no version that the program understands";
    let with = |more: (&'static str, &'static str, &'static str)| [&PATH[..], &[more]].concat();
    let form = |value: &str| -> &'static str {
        Box::leak(format!("deno.json changes the import {value}, {unread}").into_boxed_str())
    };
    let rows = vec![
        no(
            "a task",
            &with((TOP, "main.ts", "other.ts")),
            "deno.json tasks changes, and it is no table of versions",
        ),
        no(
            "a scope",
            &with((TOP, "pad@1.2.0", "pad@1.3.0")),
            "deno.json scopes changes, and it is no table of versions",
        ),
        no(
            "a new import",
            &with((TOP, "\"local\"", "\"more\": \"npm:more@1.0.0\", \"local\"")),
            "deno.json more is added to imports",
        ),
        no(
            "a local file",
            &with((TOP, "local.ts", "other.ts")),
            form("local"),
        ),
        no(
            "a web address",
            &with((TOP, "x@1.0.0", "x@1.1.0")),
            form("web"),
        ),
        no(
            "a package that gets a version",
            &with((TOP, "npm:open", "npm:open@1.0.0")),
            form("open"),
        ),
        no(
            "another package",
            &[(TOP, "npm:dom@18.2.0", "npm:mod@18.3.0")],
            "deno.json changes more than the version of the import dom",
        ),
        no(
            "another registry",
            &[(TOP, "npm:dom@18.2.0", "jsr:dom@18.3.0")],
            "deno.json changes more than the version of the import dom",
        ),
        no(
            "another part of the package",
            &[(TOP, "18.2.0/client", "18.3.0/server")],
            "deno.json changes more than the version of the import dom",
        ),
        no(
            "a lower version",
            &[(TOP, "18.2.0", "18.1.0")],
            "deno.json dom in imports does not move to a higher version, 18.2.0 to 18.1.0",
        ),
        no(
            "a comment",
            &with((TOP, "what the app", "what this app")),
            "deno.json changes a comment",
        ),
        no(
            "the lock stays behind",
            &PATH[..1],
            "deno.lock does not hold the import jsr:@std/path@1.1.0 of deno.json",
        ),
    ];
    judge_rows(&PROJECT, &[LOCKED], rows);
}

#[test]
fn another_change_of_a_deno_lock_is_a_no() {
    let with = |more: (&'static str, &'static str, &'static str)| [&PATH[..], &[more]].concat();
    let rows = vec![
        no("a hash alone", &with((LOCKED, "sha512-‹e1›", "sha512-‹e2›")), "deno.lock changes npm:envify@1.4.0, and its version stays"),
        no("a version whose hash stays", &[&PATH[..3], &PATH[4..]].concat(), "deno.lock has the hash of another version for jsr:@std/path@1.1.0"),
        no(
            "a package that nothing needs",
            &with((LOCKED, "\"react@18.2.0\": {", "\"evil@1.0.0\": { \"integrity\": \"sha512-‹x›\" }, \"react@18.2.0\": {")),
            "deno.lock has npm:evil@1.0.0, which no package needs",
        ),
        no(
            "a specifier that nothing needs",
            &with((LOCKED, "\"npm:in-code@2.0.0\"", "\"npm:react@18\": \"18.2.0\", \"npm:in-code@2.0.0\"")),
            "deno.lock has the specifier npm:react@18, which no package needs",
        ),
        no(
            "a version outside the range",
            &[(LOCKED, "1.0.19", "2.0.0"), (LOCKED, "1.0.19", "2.0.0"), (LOCKED, "a1", "a9")],
            "deno.lock has 2.0.0 for jsr:@std/assert@1, which is not in that range",
        ),
        no(
            "a need of a version that is not there",
            &with((LOCKED, "\"react@18.2.0\"]", "\"react@18.2.1\"]")),
            "deno.lock has not one npm:react that npm:in-code@2.0.0 can need",
        ),
        no(
            "an entry that is needed and gone",
            &with((LOCKED, "\"@std/internal@1.0.14\": { \"integrity\": \"«a2»\" },", "")),
            "deno.lock has not one jsr:@std/internal@1.0.14 that the specifier jsr:@std/internal@^1.0.12 can need",
        ),
        no(
            "a tarball of its own",
            &[&PATH[..], &[
                (LOCKED, "\"envify@1.4.0\": { \"integrity\": \"sha512-‹e1›\"", "\"envify@1.4.1\": { \"integrity\": \"sha512-‹e2›\", \"tarball\": \"https://example.invalid/e.tgz\""),
                (LOCKED, "npm:envify@1.4.0", "npm:envify@1.4.1"),
            ]].concat(),
            "deno.lock has no known form of npm:envify@1.4.1",
        ),
        no(
            "a field that is not known",
            &with((LOCKED, "\"integrity\": \"«a4»\"", "\"integrity\": \"«a4»\", \"tarball\": \"x\"")),
            "deno.lock has no known form of jsr:@std/path@1.1.0",
        ),
        no(
            "the workspace in the lock alone",
            &PATH[1..5],
            "deno.lock has the import jsr:@std/path@1.1.0, and no changed file asks for it",
        ),
        no(
            "a member",
            &with((LOCKED, "\"m\": { \"dependencies\": [] }", "\"m\": { \"dependencies\": [\"npm:dom@18.2.0\"] }")),
            "deno.lock adds or removes an import of the workspace",
        ),
        no(
            "a remote file",
            &with((LOCKED, "\"version\": \"5\",", "\"version\": \"5\", \"remote\": { \"https://example.invalid/a.ts\": \"00\" },")),
            "deno.lock remote is added",
        ),
        no("an unknown lock version", &with((LOCKED, "\"5\"", "\"6\"")), "deno.lock has a lock version that the program does not know"),
        no(
            "a lower version",
            &[(LOCKED, "1.0.19", "1.0.9"), (LOCKED, "1.0.19", "1.0.9"), (LOCKED, "a1", "a9")],
            "deno.lock moves jsr:@std/assert to a lower version",
        ),
    ];
    judge_rows(&PROJECT, &[LOCKED], rows);
}
