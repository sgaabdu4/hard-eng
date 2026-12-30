use super::{Swap, file, judge, judge_rows, no, said, yes};

const ROOT: &str = r#"{
  "name": "top",
  "workspaces": {
    "packages": ["packages/*"],
    "catalog": { "kappa": "1.0.0" },
    "catalogs": { "old": { "kappa": "0.9.0" } }
  },
  "scripts": { "build": "bun build.ts" },
  "dependencies": { "alpha": "1.9.0", "beta": "^2.0.0" },
  "devDependencies": { "own": "workspace:*", "zeta": "1.0.0 || 2.0.0", "tau": "1.0.0-rc.1" },
  "overrides": { "delta": "1.4.0", "beta": { "epsilon": "3.0.0" } },
  "trustedDependencies": ["alpha"]
}"#;

const APP: &str = r#"{
  "name": "app",
  "version": "1.0.0",
  "dependencies": { "alpha": "1.8.0", "gamma": "~1.2.0", "kappa": "catalog:" },
  "peerDependencies": { "beta": ">=2.0.0" }
}"#;

const LOCK: &str = r#"{
  "lockfileVersion": 3,
  "configVersion": 1,
  "workspaces": {
    "": {
      "name": "top",
      "dependencies": { "alpha": "1.9.0", "beta": "^2.0.0" },
      "devDependencies": { "own": "workspace:*", "tau": "1.0.0-rc.1", "zeta": "1.0.0 || 2.0.0" },
    },
    "packages/app": {
      "name": "app",
      "version": "1.0.0",
      "dependencies": { "alpha": "1.8.0", "gamma": "~1.2.0", "kappa": "catalog:" },
      "peerDependencies": { "beta": ">=2.0.0" },
    },
    "packages/own": { "name": "own" },
  },
  "trustedDependencies": ["alpha"],
  "overrides": { "beta": { "epsilon": "3.0.0" }, "delta": "1.4.0" },
  "catalog": { "kappa": "1.0.0" },
  "catalogs": { "old": { "kappa": "0.9.0" } },
  "packages": {
    "alpha": ["alpha@1.9.0", "", { "dependencies": { "delta": "^1.0.0" } }, "sha512-alpha190"],
    "app": ["app@workspace:packages/app"],
    "beta": ["beta@2.0.0", "", { "dependencies": { "epsilon": "*" }, "bin": { "beta": "b.js" } }, "sha512-beta200"],
    "delta": ["delta@1.4.0", "", {}, "sha512-delta140"],
    "epsilon": ["epsilon@3.0.0", "", {}, "sha512-epsilon300"],
    "forge": ["forge@github:a/b#1234567", {}, "a-b-1234567", "sha512-forge"],
    "gamma": ["gamma@1.2.0", "", { "peerDependencies": { "absent": "^1.0.0" }, "dependencies": { "forge": "a/b" } }, "sha512-gamma120"],
    "kappa": ["kappa@1.0.0", "", {}, "sha512-kappa100"],
    "own": ["own@workspace:packages/own"],
    "tau": ["tau@1.0.0-rc.1", "", {}, "sha512-tau100rc1"],
    "zeta": ["zeta@1.0.0", "", {}, "sha512-zeta100"],
    "app/alpha": ["alpha@1.8.0", "", { "dependencies": { "delta": "^1.0.0" } }, "sha512-alpha180"],
  }
}"#;

const TOP: &str = "package.json";
const INNER: &str = "packages/app/package.json";
const LOCKED: &str = "bun.lock";

const PROJECT: [(&str, &str); 3] = [(TOP, ROOT), (INNER, APP), (LOCKED, LOCK)];
/// Swaps the whole entry of beta for one of version 2.1.0, with these facts.
macro_rules! beta {
    ($facts:literal) => {
        [
            (LOCKED, "beta@2.0.0", "beta@2.1.0"),
            (
                LOCKED,
                r#"{ "dependencies": { "epsilon": "*" }, "bin": { "beta": "b.js" } }, "sha512-beta200""#,
                concat!($facts, r#", "sha512-beta210""#),
            ),
        ]
    };
}

#[test]
fn a_move_of_versions_of_bun_packages_is_a_yes() {
    let gamma = [
        (INNER, "~1.2.0", "~1.3.1"),
        (LOCKED, "~1.2.0", "~1.3.1"),
        (LOCKED, "gamma@1.2.0", "gamma@1.3.1"),
        (LOCKED, "sha512-gamma120", "sha512-gamma131"),
    ];
    let delta = [
        (TOP, r#""delta": "1.4.0""#, r#""delta": "1.10.0""#),
        (LOCKED, r#""delta": "1.4.0""#, r#""delta": "1.10.0""#),
        (LOCKED, "delta@1.4.0", "delta@1.10.0"),
        (LOCKED, "sha512-delta140", "sha512-delta1100"),
    ];
    let rows = vec![
        yes(
            "one version, from 1.9.0 to 1.10.0",
            &[
                (TOP, "1.9.0", "1.10.0"),
                (LOCKED, "1.9.0", "1.10.0"),
                (LOCKED, "alpha@1.9.0", "alpha@1.10.0"),
                (LOCKED, "sha512-alpha190", "sha512-alpha1100"),
            ],
            &[
                "package.json: alpha 1.9.0 -> 1.10.0",
                "bun.lock: alpha 1.9.0 -> 1.10.0",
            ],
        ),
        yes(
            "a major version, a sign that stays and the last pre-release",
            &[
                (TOP, "^2.0.0", "^3.0.0"),
                (LOCKED, "^2.0.0", "^3.0.0"),
                (LOCKED, "beta@2.0.0", "beta@3.0.0"),
                (LOCKED, "sha512-beta200", "sha512-beta300"),
                (TOP, "1.0.0-rc.1", "1.0.0"),
                (LOCKED, "1.0.0-rc.1", "1.0.0"),
                (LOCKED, "tau@1.0.0-rc.1", "tau@1.0.0"),
                (LOCKED, "sha512-tau100rc1", "sha512-tau100"),
            ],
            &[
                "package.json: beta ^2.0.0 -> ^3.0.0",
                "package.json: tau 1.0.0-rc.1 -> 1.0.0",
                "bun.lock: beta 2.0.0 -> 3.0.0",
                "bun.lock: tau 1.0.0-rc.1 -> 1.0.0",
            ],
        ),
        yes(
            "one workspace",
            &gamma,
            &[
                "packages/app/package.json: gamma ~1.2.0 -> ~1.3.1",
                "bun.lock: gamma 1.2.0 -> 1.3.1",
            ],
        ),
        yes(
            "two workspaces and an override",
            &[&gamma[..], &delta].concat(),
            &[
                "package.json: delta 1.4.0 -> 1.10.0",
                "packages/app/package.json: gamma ~1.2.0 -> ~1.3.1",
                "bun.lock: delta 1.4.0 -> 1.10.0",
                "bun.lock: gamma 1.2.0 -> 1.3.1",
            ],
        ),
        yes(
            "a nested override",
            &[
                (TOP, "3.0.0", "3.0.1"),
                (LOCKED, "3.0.0", "3.0.1"),
                (LOCKED, "epsilon@3.0.0", "epsilon@3.0.1"),
                (LOCKED, "sha512-epsilon300", "sha512-epsilon301"),
            ],
            &[
                "package.json: epsilon 3.0.0 -> 3.0.1",
                "bun.lock: epsilon 3.0.0 -> 3.0.1",
            ],
        ),
        yes(
            "a catalog",
            &[
                (TOP, r#""kappa": "1.0.0""#, r#""kappa": "1.0.2""#),
                (LOCKED, r#""kappa": "1.0.0""#, r#""kappa": "1.0.2""#),
                (LOCKED, "kappa@1.0.0", "kappa@1.0.2"),
                (LOCKED, "sha512-kappa100", "sha512-kappa102"),
            ],
            &[
                "package.json: kappa 1.0.0 -> 1.0.2",
                "bun.lock: kappa 1.0.0 -> 1.0.2",
            ],
        ),
        yes(
            "only the lock, in a range that stands, and a transitive package goes",
            &[
                &beta!(r#"{}"#)[..],
                &[(
                    LOCKED,
                    r#""epsilon": ["epsilon@3.0.0", "", {}, "sha512-epsilon300"],"#,
                    "",
                )],
            ]
            .concat(),
            &["bun.lock: beta 2.0.0 -> 2.1.0", "bun.lock: epsilon 3.0.0 is gone"],
        ),
        yes(
            "a transitive package comes, one of them nested, and one that is not there is no need",
            &[
                &beta!(r#"{ "dependencies": { "epsilon": "*", "theta": "^1.0.0", "zeta": "2.x" }, "optionalPeers": ["x"], "peerDependencies": { "x": "1" } }"#)[..],
                &[(
                    LOCKED,
                    r#""zeta": ["#,
                    r#""theta": ["theta@1.0.0", "", {}, "sha512-theta100"], "beta/zeta": ["zeta@2.0.0", "", {}, "sha512-zeta200"], "zeta": ["#,
                )],
            ]
            .concat(),
            &[
                "bun.lock: beta 2.0.0 -> 2.1.0",
                "bun.lock: theta 1.0.0 is new",
                "bun.lock: zeta 2.0.0 is new",
            ],
        ),
        yes(
            "a transitive package under another name",
            &[
                &beta!(r#"{ "dependencies": { "epsilon": "*", "old-theta": "npm:theta@^1.0.0" } }"#)[..],
                &[(
                    LOCKED,
                    r#""own": ["#,
                    r#""old-theta": ["theta@1.2.0", "", {}, "sha512-theta120"], "own": ["#,
                )],
            ]
            .concat(),
            &["bun.lock: beta 2.0.0 -> 2.1.0", "bun.lock: theta 1.2.0 is new"],
        ),
        yes(
            "a package that names a folder of programs",
            &beta!(r#"{ "dependencies": { "epsilon": "*" }, "binDir": "./bin" }"#),
            &["bun.lock: beta 2.0.0 -> 2.1.0"],
        ),
        yes(
            "another order and other space",
            &[
                &gamma[..],
                &[(
                    INNER,
                    r#""name": "app",
  "version": "1.0.0","#,
                    r#""version":"1.0.0","name":"\u0061pp","#,
                )],
            ]
            .concat(),
            &[
                "packages/app/package.json: gamma ~1.2.0 -> ~1.3.1",
                "bun.lock: gamma 1.2.0 -> 1.3.1",
            ],
        ),
    ];
    judge_rows(&PROJECT, &[LOCKED], rows);
}

#[test]
fn a_package_file_with_another_change_is_a_no() {
    let moved = (TOP, "1.9.0", "1.10.0");
    let with = |more: (&'static str, &'static str, &'static str)| [moved, more];
    let rows = vec![
        no(
            "an added package",
            &with((TOP, r#""alpha": "#, r#""new": "1.0.0", "alpha": "#)),
            "package.json new is added to dependencies",
        ),
        no(
            "a removed package",
            &with((TOP, r#""own": "workspace:*", "#, "")),
            "package.json own is removed from devDependencies",
        ),
        no(
            "a renamed key",
            &with((TOP, r#""beta": "^2"#, r#""betas": "^2"#)),
            "package.json beta is removed from dependencies",
        ),
        no(
            "an added override",
            &with((TOP, r#""delta": "#, r#""alpha": "1.10.0", "delta": "#)),
            "package.json alpha is added to overrides",
        ),
        no(
            "an added nested override",
            &with((
                TOP,
                r#"{ "epsilon": "3.0.0" }"#,
                r#"{ "epsilon": "3.0.0", "a": "1.0.0" }"#,
            )),
            "package.json a is added to overrides beta",
        ),
        no(
            "an override of another form",
            &with((TOP, r#""delta": "1.4.0""#, r#""delta": { ".": "1.4.0" }"#)),
            "package.json overrides delta changes its form",
        ),
        no(
            "a script",
            &with((TOP, "bun build.ts", "bun other.ts")),
            "package.json scripts changes, and it is no table of versions",
        ),
        no(
            "a trusted package",
            &with((TOP, r#"["alpha"]"#, r#"["alpha", "beta"]"#)),
            "package.json trustedDependencies changes, and it is no table of versions",
        ),
        no(
            "a new field",
            &with((
                TOP,
                r#""name": "top","#,
                r#""name": "top", "packageManager": "bun@1.5.0","#,
            )),
            "package.json packageManager is added",
        ),
        no(
            "a workspace folder",
            &with((TOP, "packages/*", "apps/*")),
            "package.json workspaces packages changes, and it is no table of versions",
        ),
        no(
            "the version of the package itself",
            &[(INNER, r#""version": "1.0.0""#, r#""version": "1.0.1""#)],
            "packages/app/package.json version changes, and it is no table of versions",
        ),
        no(
            "a lower version",
            &[(TOP, "1.9.0", "1.8.10")],
            "package.json alpha in dependencies does not move to a higher version, 1.9.0 to 1.8.10",
        ),
        no(
            "a sign that comes",
            &[(TOP, "1.9.0", "^1.10.0")],
            "package.json alpha in dependencies changes the sign of the version, 1.9.0 to ^1.10.0",
        ),
        no(
            "a star",
            &[(TOP, "^2.0.0", "*")],
            "package.json beta in dependencies changes the value *, which is no plain version of three numbers",
        ),
        no(
            "a pre-release",
            &[(TOP, "1.9.0", "2.0.0-rc.1")],
            "package.json alpha in dependencies moves to a pre-release, 1.9.0 to 2.0.0-rc.1",
        ),
        no(
            "a range of two parts",
            &[(TOP, "1.0.0 || 2.0.0", "1.0.0 || 2.0.1")],
            "package.json zeta in devDependencies changes the value 1.0.0 || 2.0.0, which is no plain version of three numbers",
        ),
        no(
            "a workspace that becomes a version",
            &[(TOP, "workspace:*", "1.0.0")],
            "package.json own in devDependencies changes the value workspace:*, which is no plain version of three numbers",
        ),
        no(
            "a catalog that becomes a version",
            &[(INNER, "catalog:", "1.0.1")],
            "packages/app/package.json kappa in dependencies changes the value catalog:, which is no plain version of three numbers",
        ),
        no(
            "another package under the same name",
            &[(TOP, "1.9.0", "npm:other@1.10.0")],
            "package.json alpha in dependencies changes the value npm:other@1.10.0, which is no plain version of three numbers",
        ),
        no(
            "a Git address",
            &[(TOP, "1.9.0", "git+https://example.invalid/a.git#1.10.0")],
            "package.json alpha in dependencies changes the value git+https://example.invalid/a.git#1.10.0, which is no plain version of three numbers",
        ),
        no(
            "a name that stands two times",
            &with((TOP, r#""name": "top","#, r#""name": "top", "name": "top","#)),
            "package.json cannot be read: the name name stands two times in one object",
        ),
        no(
            "a comment",
            &with((TOP, r#""name": "top","#, "\"name\": \"top\", // free\n")),
            "package.json changes a comment",
        ),
        no(
            "only space",
            &[(TOP, r#""name": "top""#, r#""name":"top""#)],
            "package.json moves no version",
        ),
        no(
            "the lock stays behind",
            &[moved],
            "bun.lock does not hold the dependencies of the workspace .",
        ),
        no(
            "the lock stays behind an override",
            &[(TOP, r#""delta": "1.4.0""#, r#""delta": "1.5.0""#)],
            "bun.lock does not hold the overrides of the workspace .",
        ),
    ];
    judge_rows(&PROJECT, &[LOCKED], rows);
}

#[test]
fn a_lock_with_another_change_is_a_no() {
    const EPSILON: &str = r#""epsilon": ["epsilon@3.0.0", "", {}, "sha512-epsilon300"],"#;
    let good = beta!(r#"{ "dependencies": { "epsilon": "*" }, "bin": { "beta": "b.js" } }"#);
    let with = |more: (&'static str, &'static str, &'static str)| [&good[..], &[more]].concat();
    let form = "which is no package of the standard registry in the known form";
    let form = |key: &str| -> &'static str {
        Box::leak(format!("bun.lock changes the entry {key}, {form}").into_boxed_str())
    };
    let rows = vec![
        yes("the good case", &good, &["bun.lock: beta 2.0.0 -> 2.1.0"]),
        no(
            "another registry",
            &[
                &good[..1],
                &[
                    (
                        LOCKED,
                        r#"beta@2.1.0", """#,
                        r#"beta@2.1.0", "https://example.invalid/b.tgz""#,
                    ),
                    good[1],
                ],
            ]
            .concat(),
            form("beta"),
        ),
        no(
            "a Git address",
            &with((LOCKED, "a/b#1234567", "a/b#7654321")),
            form("forge"),
        ),
        no(
            "an entry with a fact that is not known",
            &beta!(r#"{ "dependencies": { "epsilon": "*" }, "hooks": 1 }"#),
            form("beta"),
        ),
        no(
            "a new version with the hash of the old one",
            &[
                (INNER, "~1.2.0", "~1.3.1"),
                (LOCKED, "~1.2.0", "~1.3.1"),
                (LOCKED, "gamma@1.2.0", "gamma@1.3.1"),
            ],
            "bun.lock gives gamma@1.3.1 the hash of another package",
        ),
        no(
            "an entry of three parts",
            &with((
                LOCKED,
                r#", {}, "sha512-kappa100""#,
                r#", "sha512-kappa100""#,
            )),
            "bun.lock changes the entry of kappa@1.0.0, and its version stays",
        ),
        no(
            "an integrity that changes alone",
            &with((LOCKED, "sha512-epsilon300", "sha512-other")),
            "bun.lock changes the entry of epsilon@3.0.0, and its version stays",
        ),
        no(
            "a new entry with the version of another one and other bytes",
            &with((
                LOCKED,
                EPSILON,
                r#""epsilon": ["epsilon@3.0.0", "", {}, "sha512-epsilon300"], "beta/epsilon": ["epsilon@3.0.0", "", {}, "sha512-other"],"#,
            )),
            "bun.lock changes the entry of epsilon@3.0.0, and its version stays",
        ),
        no(
            "two new entries of one version with other bytes",
            &[
                &beta!(r#"{ "dependencies": { "epsilon": "*", "theta": "1.0.0" } }"#)[..],
                &[(
                    LOCKED,
                    r#""own": ["#,
                    r#""beta/theta": ["theta@1.0.0", "", {}, "sha512-theta"], "theta": ["theta@1.0.0", "", {}, "sha512-other"], "own": ["#,
                )],
            ]
            .concat(),
            "bun.lock has two different entries of theta@1.0.0",
        ),
        no(
            "an entry that no package needs",
            &with((
                LOCKED,
                EPSILON,
                r#""epsilon": ["epsilon@3.0.0", "", {}, "sha512-epsilon300"], "evil": ["evil@1.0.0", "", {}, "sha512-evil"],"#,
            )),
            "bun.lock has the entry evil, which no package needs",
        ),
        no(
            "a package under the name of another one",
            &with((
                LOCKED,
                r#"["epsilon@3.0.0", "", {}, "sha512-epsilon300"]"#,
                r#"["evil@3.0.0", "", {}, "sha512-evil"]"#,
            )),
            "bun.lock has evil@3.0.0 for * of epsilon in beta, and the program does not understand that",
        ),
        no(
            "a package under another name than the dependency says",
            &beta!(r#"{ "dependencies": { "epsilon": "npm:theta@^3.0.0" } }"#),
            "bun.lock has epsilon@3.0.0 for npm:theta@^3.0.0 of epsilon in beta, and the program does not understand that",
        ),
        no(
            "a version outside the range of the other name",
            &[
                &beta!(r#"{ "dependencies": { "epsilon": "npm:theta@^3.0.0" } }"#)[..],
                &[(
                    LOCKED,
                    r#"["epsilon@3.0.0", "", {}, "sha512-epsilon300"]"#,
                    r#"["theta@4.0.0", "", {}, "sha512-theta400"]"#,
                )],
            ]
            .concat(),
            "bun.lock has theta@4.0.0, which is not in the range npm:theta@^3.0.0 of beta",
        ),
        no(
            "an entry that is needed and gone",
            &with((LOCKED, EPSILON, "")),
            "bun.lock epsilon is gone from its place in bun.lock, but beta still asks for it. Next step: run the install again so that the lock holds it",
        ),
        no(
            "a version outside the range that stands",
            &[
                (LOCKED, "beta@2.0.0", "beta@3.0.0"),
                (LOCKED, "sha512-beta200", "sha512-beta300"),
            ],
            "bun.lock has beta@3.0.0, which is not in the range ^2.0.0 of the workspace .",
        ),
        no(
            "a lower version than its override",
            &with((
                LOCKED,
                r#"["epsilon@3.0.0", "", {}, "sha512-epsilon300"]"#,
                r#"["epsilon@2.0.0", "", {}, "sha512-epsilon200"]"#,
            )),
            "bun.lock has epsilon@2.0.0, which is not in the range 3.0.0 of beta",
        ),
        no(
            "a range in the lock alone",
            &[
                (LOCKED, "^2.0.0", "^2.0.1"),
                (LOCKED, "beta@2.0.0", "beta@2.1.0"),
                (LOCKED, "sha512-beta200", "sha512-beta210"),
            ],
            "bun.lock changes a range of package.json, and that file does not change",
        ),
        no(
            "a trusted package",
            &with((
                LOCKED,
                r#""trustedDependencies": ["alpha"]"#,
                r#""trustedDependencies": ["alpha", "beta"]"#,
            )),
            "bun.lock trustedDependencies changes, and it is no table of versions",
        ),
        no(
            "a patched package",
            &with((
                LOCKED,
                r#""configVersion": 1,"#,
                r#""configVersion": 1, "patchedDependencies": { "alpha@1.9.0": "a.patch" },"#,
            )),
            "bun.lock patchedDependencies is added",
        ),
        no(
            "an added override",
            &with((
                LOCKED,
                r#""delta": "1.4.0""#,
                r#""delta": "1.4.0", "alpha": "1.9.0""#,
            )),
            "bun.lock alpha is added to overrides",
        ),
        no(
            "an added workspace",
            &with((
                LOCKED,
                r#""packages/own": { "name": "own" },"#,
                r#""packages/own": { "name": "own" }, "packages/new": { "name": "new" },"#,
            )),
            "bun.lock adds or removes the workspace packages/new, or its form is unknown",
        ),
        no(
            "another name of a workspace",
            &with((LOCKED, r#"{ "name": "own" }"#, r#"{ "name": "mine" }"#)),
            "bun.lock the workspace packages/own name changes, and it is no table of versions",
        ),
        no(
            "an unknown lock version",
            &with((LOCKED, r#""lockfileVersion": 3"#, r#""lockfileVersion": 4"#)),
            "bun.lock has a lock version that the program does not know",
        ),
        no(
            "a known lock version that changes",
            &with((LOCKED, r#""lockfileVersion": 3"#, r#""lockfileVersion": 2"#)),
            "bun.lock lockfileVersion changes, and it is no table of versions",
        ),
        no(
            "two entries with one key",
            &with((
                LOCKED,
                EPSILON,
                r#""epsilon": ["epsilon@3.0.0", "", {}, "sha512-epsilon300"], "epsilon": ["evil@3.0.0", "", {}, "sha512-epsilon300"],"#,
            )),
            "bun.lock cannot be read: the name epsilon stands two times in one object",
        ),
    ];
    judge_rows(&PROJECT, &[LOCKED], rows);
}

#[test]
fn a_transitive_package_that_gets_a_lower_version_is_a_no() {
    let forced = r#""beta": { "epsilon": "3.0.0" }"#;
    let other = r#""beta": { "theta": "3.0.0" }"#;
    let (root, lock) = (ROOT.replace(forced, other), LOCK.replace(forced, other));
    let project = [(TOP, root.as_str()), (LOCKED, lock.as_str())];
    let epsilon = |to| {
        let from = r#"["epsilon@3.0.0", "", {}, "sha512-epsilon300"]"#;
        [(LOCKED, from, to)]
    };
    let rows = vec![
        yes(
            "a higher one",
            &epsilon(r#"["epsilon@4.0.0", "", {}, "sha512-epsilon400"]"#),
            &["bun.lock: epsilon 3.0.0 -> 4.0.0"],
        ),
        no(
            "a lower one",
            &epsilon(r#"["epsilon@2.0.0", "", {}, "sha512-epsilon200"]"#),
            "bun.lock moves epsilon to a lower version",
        ),
    ];
    judge_rows(&project, &[LOCKED], rows);
}

#[test]
fn a_direct_package_that_gets_a_lower_version_is_a_no() {
    let nested = r#""beta/zeta": ["zeta@1.0.0", "", {}, "sha512-zeta100"], "#;
    let lock = LOCK
        .replace("zeta@1.0.0", "zeta@2.0.0")
        .replace("sha512-zeta100", "sha512-zeta200")
        .replace(r#""epsilon": "*" }"#, r#""epsilon": "*", "zeta": "*" }"#)
        .replace(r#""zeta": ["#, &format!(r#"{nested}"zeta": ["#));
    let project = [(TOP, ROOT), (LOCKED, lock.as_str())];
    let rows = vec![no(
        "the two versions change their places",
        &[
            (LOCKED, "zeta@1.0.0", "zeta@0.0.0"),
            (LOCKED, "sha512-zeta100", "sha512-other"),
            (LOCKED, "zeta@2.0.0", "zeta@1.0.0"),
            (LOCKED, "sha512-zeta200", "sha512-zeta100"),
            (LOCKED, "zeta@0.0.0", "zeta@2.0.0"),
            (LOCKED, "sha512-other", "sha512-zeta200"),
        ],
        "bun.lock moves zeta of the workspace . to a lower version",
    )];
    judge_rows(&project, &[LOCKED], rows);
}

#[test]
fn a_version_in_resolutions_moves_and_an_added_key_there_does_not() {
    // Bun reads `resolutions` when there are no `overrides`, and writes them as `overrides`.
    let root = ROOT.replace(r#""overrides""#, r#""resolutions""#);
    let project = [(TOP, root.as_str()), (INNER, APP), (LOCKED, LOCK)];
    let delta = |file| (file, r#""delta": "1.4.0""#, r#""delta": "1.10.0""#);
    let moved = [
        delta(TOP),
        delta(LOCKED),
        (LOCKED, "delta@1.4.0", "delta@1.10.0"),
        (LOCKED, "sha512-delta140", "sha512-delta1100"),
    ];
    let added = |file| {
        (
            file,
            r#""delta": "1.4.0""#,
            r#""alpha": "1.9.0", "delta": "1.4.0""#,
        )
    };
    let rows = vec![
        yes(
            "a version that moves",
            &moved,
            &[
                "package.json: delta 1.4.0 -> 1.10.0",
                "bun.lock: delta 1.4.0 -> 1.10.0",
            ],
        ),
        no(
            "a key that is added",
            &[added(TOP), added(LOCKED)],
            "package.json alpha is added to resolutions",
        ),
    ];
    judge_rows(&project, &[LOCKED], rows);
}

#[test]
fn a_change_of_pnpm_overrides_is_no_move_of_versions() {
    // The program does not read the settings of pnpm, so it does not say that they only move.
    let root = ROOT.replace(
        r#""trustedDependencies""#,
        r#""pnpm": { "overrides": { "delta": "1.4.0" } }, "trustedDependencies""#,
    );
    let project = [(TOP, root.as_str()), (INNER, APP), (LOCKED, LOCK)];
    let rows = vec![
        no(
            "a version that moves",
            &[(
                TOP,
                r#""pnpm": { "overrides": { "delta": "1.4.0""#,
                r#""pnpm": { "overrides": { "delta": "1.4.1""#,
            )],
            "package.json pnpm changes, and it is no table of versions",
        ),
        no(
            "a key that is added",
            &[(
                TOP,
                r#""pnpm": { "overrides": { "#,
                r#""pnpm": { "overrides": { "alpha": "1.9.0", "#,
            )],
            "package.json pnpm changes, and it is no table of versions",
        ),
    ];
    judge_rows(&project, &[LOCKED], rows);
}

/// Two packages ask for epsilon, and the one that had the higher version moves.
#[test]
fn a_higher_version_that_nobody_asks_for_any_more_may_go() {
    let forced = r#""beta": { "epsilon": "3.0.0" }"#;
    let other = r#""beta": { "theta": "3.0.0" }"#;
    let asks = |lock: &str| {
        let gamma = r#""dependencies": { "forge": "a/b" }"#;
        let nested = r#""gamma/epsilon": ["epsilon@2.0.0", "", {}, "sha512-epsilon200"],"#;
        lock.replace(forced, other)
            .replace(
                gamma,
                r#""dependencies": { "epsilon": "^2.0.0", "forge": "a/b" }"#,
            )
            .replace(r#""kappa": ["#, &format!(r#"{nested} "kappa": ["#))
    };
    let (root, lock) = (ROOT.replace(forced, other), asks(LOCK));
    let project = [(TOP, root.as_str()), (LOCKED, lock.as_str())];
    let now_one = [
        (
            LOCKED,
            r#""epsilon": ["epsilon@3.0.0", "", {}, "sha512-epsilon300"]"#,
            r#""epsilon": ["epsilon@2.0.0", "", {}, "sha512-epsilon200"]"#,
        ),
        (
            LOCKED,
            r#""gamma/epsilon": ["epsilon@2.0.0", "", {}, "sha512-epsilon200"],"#,
            "",
        ),
    ];
    let with = |beta: &[(&'static str, &'static str, &'static str)]| [beta, &now_one].concat();
    let moved = [
        "bun.lock: beta 2.0.0 -> 2.1.0",
        "bun.lock: epsilon 3.0.0 is gone",
    ];
    let rows = vec![
        yes("asked for no more", &with(&beta!("{}")), &moved),
        no(
            "asked for in an older range",
            &with(&beta!(r#"{ "dependencies": { "epsilon": "^2.0.0" } }"#)),
            "bun.lock moves epsilon to a lower version",
        ),
        no(
            "a range that takes both",
            &with(&beta!(r#"{ "dependencies": { "epsilon": ">=2.0.0" } }"#)),
            "bun.lock moves epsilon to a lower version",
        ),
        no(
            "a package that stays",
            &now_one,
            "bun.lock moves epsilon to a lower version",
        ),
    ];
    judge_rows(&project, &[LOCKED], rows);
}

/// Two versions of alpha ask for delta. In the first project one of them has the lower version already, and in the
/// second one an override for some versions gives both the higher one.
#[test]
fn a_lower_version_is_told_for_each_place_and_against_an_override_for_some_versions() {
    let own = r#""delta": ["delta@1.4.0", "", {}, "sha512-delta140"],"#;
    let lower = r#""delta": ["delta@1.2.0", "", {}, "sha512-delta120"],"#;
    let nested = r#""app/alpha/delta": ["delta@1.2.0", "", {}, "sha512-delta120"],"#;
    let end = r#""app/alpha": ["#;
    let why = "bun.lock moves delta to a lower version";

    let without = |text: &str| {
        text.replace(r#""delta": "1.4.0", "#, "")
            .replace(r#", "delta": "1.4.0""#, "")
            .replace(r#""alpha": "1.9.0""#, r#""alpha": "^1.9.0""#)
    };
    let (root, lock) = (without(ROOT), without(LOCK));
    let lock = lock.replace(end, &format!("{nested} {end}"));
    let project = [(TOP, root.as_str()), (LOCKED, lock.as_str())];
    let gone = [(LOCKED, own, lower), (LOCKED, nested, "")];
    let up = [
        ("alpha@1.9.0", "alpha@1.9.1"),
        ("sha512-alpha190", "sha512-alpha191"),
    ];
    let up = up.map(|(old, new)| (LOCKED, old, new));
    let moved = [&up[..], &gone].concat();
    judge_rows(
        &project,
        &[LOCKED],
        vec![
            no("one of two places", &gone, why),
            no("a place whose package moves too", &moved, why),
        ],
    );

    let some = r#""delta@<1.3.0": "1.4.0""#;
    let root = ROOT.replace(r#""delta": "1.4.0""#, some);
    let lock = LOCK
        .replace(r#""delta": "1.4.0""#, r#""delta@<1.3.0": { ".": "1.4.0" }"#)
        .replace(r#""delta": "^1.0.0""#, r#""delta": "1.2.0""#);
    let project = [(TOP, root.as_str()), (LOCKED, lock.as_str())];
    let row = no(
        "an override that counts no more",
        &[(LOCKED, own, lower)],
        why,
    );
    judge_rows(&project, &[LOCKED], vec![row]);
}

/// The entry of a package is compared with the entry that it follows, not with each one of its name.
#[test]
fn a_package_that_stands_twice_is_compared_with_the_entry_that_it_follows() {
    let lock = |entries: &[Swap]| {
        let entry = |(key, id, needs): &Swap| {
            let hash = id.replace(['@', '.'], "");
            format!(
                r#""{key}": ["{id}", "", {{ "dependencies": {{ {needs} }} }}, "sha512-{hash}"]"#
            )
        };
        let all: Vec<String> = entries.iter().map(entry).collect();
        format!(
            r#"{{ "lockfileVersion": 1, "workspaces": {{ "": {{ "name": "top", "dependencies": {{ "a": "^1.0.0", "b": "^1.0.0" }} }} }}, "packages": {{ {} }} }}"#,
            all.join(", ")
        )
    };
    let root = r#"{ "name": "top", "dependencies": { "a": "^1.0.0", "b": "^1.0.0" } }"#;
    let why = "moves delta to a lower version";
    let any = r#""delta": "^1.0.0""#;
    let other = ("x", "x@2.0.0", "");
    let of_b = ("b", "b@1.0.0", r#""x": "^1.0.0", "y": "1.0.0""#);
    let of_y = (
        "y",
        "y@1.0.0",
        r#""x": "2.0.0", "delta": "~1.2.0 || ~1.3.0""#,
    );
    let twice = lock(&[
        ("a", "a@1.0.0", r#""x": "^1.0.0", "delta": "1.4.0""#),
        of_b,
        of_y,
        other,
        ("delta", "delta@1.2.0", ""),
        ("a/x", "x@1.0.0", any),
        ("a/delta", "delta@1.4.0", ""),
        ("b/x", "x@1.0.0", any),
    ]);
    let falls = lock(&[
        ("a", "a@1.1.0", r#""x": "^1.0.0", "delta": "1.2.0""#),
        of_b,
        of_y,
        other,
        ("delta", "delta@1.2.0", ""),
        ("a/x", "x@1.0.0", any),
        ("b/x", "x@1.0.0", any),
    ]);
    let rises = lock(&[
        ("a", "a@1.1.0", ""),
        of_b,
        of_y,
        other,
        ("delta", "delta@1.3.0", ""),
        ("b/x", "x@1.0.0", any),
    ]);
    let two = |top: Swap, of_top: Swap, nested: Swap, of_nested: Swap, of_a, of_b| {
        lock(&[
            ("a", "a@1.0.0", of_a),
            ("b", "b@1.0.0", of_b),
            top,
            of_top,
            nested,
            of_nested,
        ])
    };
    let (low, high) = (r#""x": "~1.8.0""#, r#""x": "^1.9.0""#);
    let one = |of_b, x, delta| {
        lock(&[
            ("a", "a@1.1.0", ""),
            ("b", "b@1.0.0", of_b),
            ("x", x, any),
            ("delta", delta, ""),
        ])
    };
    let newer_on_top = two(
        ("x", "x@1.9.0", any),
        ("delta", "delta@1.4.0", ""),
        ("b/x", "x@1.8.0", any),
        ("b/x/delta", "delta@1.2.0", ""),
        high,
        low,
    );
    let older_on_top = two(
        ("x", "x@1.8.0", any),
        ("delta", "delta@1.2.0", ""),
        ("b/x", "x@1.9.0", any),
        ("b/x/delta", "delta@1.4.0", ""),
        low,
        high,
    );
    // The highest one stays, and another place falls.
    let beside = |delta| {
        lock(&[
            ("a", "a@1.0.0", r#""delta": "~1.2.0 || ~1.4.0""#),
            ("b", "b@1.0.0", any),
            ("delta", "delta@1.5.0", ""),
            ("a/delta", delta, ""),
        ])
    };
    // Both versions stay, and one place goes from the high one to the low one.
    let high_twice = lock(&[
        ("a", "a@1.0.0", any),
        ("b", "b@1.0.0", any),
        ("delta", "delta@1.2.0", ""),
        ("a/delta", "delta@1.5.0", ""),
        ("b/delta", "delta@1.5.0", ""),
    ]);
    let high_once = lock(&[
        ("a", "a@1.0.0", any),
        ("b", "b@1.0.0", any),
        ("delta", "delta@1.2.0", ""),
        ("b/delta", "delta@1.5.0", ""),
    ]);
    // One package stands twice with two versions of delta, and each place climbs.
    let climbs = |top_x, top, nested_x, nested| {
        two(
            ("x", top_x, any),
            ("delta", top, ""),
            ("b/x", nested_x, any),
            ("b/x/delta", nested, ""),
            r#""x": "^1.0.0""#,
            r#""x": "^1.0.0""#,
        )
    };
    let low_places = climbs("x@1.0.0", "delta@1.5.0", "x@1.0.0", "delta@1.2.0");
    // A package that the lock did not have asks for delta in place of a.
    let direct = |delta: &'static str| {
        lock(&[
            ("a", "a@1.0.0", any),
            ("b", "b@1.0.0", ""),
            ("delta", delta, ""),
        ])
    };
    let through = |range: &'static str, delta: &'static str| {
        lock(&[
            ("a", "a@1.1.0", r#""new": "^1.0.0""#),
            ("b", "b@1.0.0", ""),
            ("new", "new@1.0.0", range),
            ("delta", delta, ""),
        ])
    };
    let had = direct("delta@1.5.0");
    for (before, after, is_lower) in [
        (&had, through(any, "delta@1.0.0"), true),
        (&had, through(r#""delta": "~1.0.0""#, "delta@1.0.0"), true),
        (&had, through(any, "delta@1.5.0"), false),
        (&had, through(any, "delta@1.6.0"), false),
        (&high_twice, high_once, true),
        (
            &low_places,
            climbs("x@1.1.0", "delta@1.6.0", "x@1.1.0", "delta@1.3.0"),
            false,
        ),
        (
            &low_places,
            climbs("x@1.1.0", "delta@1.4.0", "x@1.1.0", "delta@1.3.0"),
            true,
        ),
        (
            &climbs("x@1.8.0", "delta@1.2.0", "x@1.9.0", "delta@1.4.0"),
            climbs("x@1.10.0", "delta@1.3.0", "x@1.10.0", "delta@1.5.0"),
            false,
        ),
        (&beside("delta@1.4.0"), beside("delta@1.2.0"), true),
        (&beside("delta@1.2.0"), beside("delta@1.4.0"), false),
        (&twice, falls, true),
        (&twice, rises, false),
        (&newer_on_top, one(low, "x@1.8.1", "delta@1.2.0"), false),
        (&older_on_top, one(high, "x@1.9.1", "delta@1.3.0"), true),
    ] {
        let got = said(judge(&[
            file(TOP, root, root),
            file(LOCKED, before, &after),
        ]));
        let is_told = got == Err(format!("{LOCKED} {why}"));
        assert_eq!((is_told, got.is_err()), (is_lower, is_lower), "{got:?}");
    }
}
