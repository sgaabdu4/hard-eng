use super::{judge_rows, no, yes};

const SPEC: &str = r#"[package]
name = "top" # the "name" of it
version = "0.1.0"

[workspace.dependencies]
shared = "2.4.0"

[dependencies]
alpha = { version = "0.8.0", features = ["a#b"] }
member = { path = "member" }
"forged" = { git = "https://example.invalid/f", tag = "1.0.0", version = "1.0.0" }
shared = { workspace = true }

[target.'cfg(unix)'.dependencies]
unix = "=0.2.150"

[build-dependencies]
short = "1.0"

[features]
default = ["alpha"]

[patch.crates-io]
delta = "1.0.0"
"#;

const LOCK: &str = r#"# made by Cargo
version = 4

[[package]]
name = "alpha"
version = "0.8.23"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "«aa»"
dependencies = [
 "delta",
]

[[package]]
name = "delta"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "«dd»"

[[package]]
name = "forged"
version = "1.0.0"
source = "git+https://example.invalid/f?tag=1.0.0#abc"

[[package]]
name = "member"
version = "0.1.0"
dependencies = [
 "shared 1.3.2",
]

[[package]]
name = "shared"
version = "1.3.2"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "«s1»"

[[package]]
name = "shared"
version = "2.4.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "«s2»"

[[package]]
name = "top"
version = "0.1.0"
dependencies = [
 "alpha",
 "forged",
 "member",
 "shared 2.4.0",
]
"#;

const TOP: &str = "Cargo.toml";
const LOCKED: &str = "Cargo.lock";
const PROJECT: [(&str, &str); 2] = [(TOP, SPEC), (LOCKED, LOCK)];
const DELTA: &str = r#"[[package]]
name = "delta"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "«dd»"
"#;
const NEW: &str = r#"[[package]]
name = "eta"
version = "3.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "«ee»"
"#;

#[test]
fn a_move_of_versions_of_crates_is_a_yes() {
    let rows = vec![
        yes(
            "three tables of versions, and other quotes",
            &[
                (TOP, r#""0.8.0""#, "'0.9.0'"),
                (TOP, r#""=0.2.150""#, r#""=0.2.151""#),
                (TOP, r#"shared = "2.4.0""#, r#"shared = "2.10.0""#),
            ],
            &[
                "Cargo.toml: alpha 0.8.0 -> 0.9.0",
                "Cargo.toml: unix =0.2.150 -> =0.2.151",
                "Cargo.toml: shared 2.4.0 -> 2.10.0",
            ],
        ),
        yes(
            "a crate that moves, one that goes and one that comes",
            &[
                (LOCKED, "0.8.23", "0.9.12+spec-1.1.0"),
                (LOCKED, r#""«aa»""#, r#""«ab»""#),
                (LOCKED, " \"delta\"", " \"eta\""),
                (LOCKED, DELTA, NEW),
            ],
            &[
                "Cargo.lock: alpha 0.8.23 -> 0.9.12+spec-1.1.0",
                "Cargo.lock: delta 1.0.0 is gone",
                "Cargo.lock: eta 3.0.0 is new",
            ],
        ),
        yes(
            "one of two versions of a crate, with the edge that names it",
            &[
                (LOCKED, "shared 2.4.0", "shared 2.10.0"),
                (LOCKED, "version = \"2.4.0\"", "version = \"2.10.0\""),
                (LOCKED, r#""«s2»""#, r#""«s3»""#),
            ],
            &["Cargo.lock: shared 2.4.0 -> 2.10.0"],
        ),
    ];
    judge_rows(&PROJECT, &[], rows);
}

#[test]
fn another_change_of_a_crate_file_is_a_no() {
    let moved = (TOP, "0.8.0", "0.9.0");
    let rows = vec![
        no(
            "a feature",
            &[moved, (TOP, "a#b", "a#c")],
            "Cargo.toml features of alpha in dependencies changes",
        ),
        no(
            "a comment behind a value",
            &[
                moved,
                (TOP, "# the \"name\" of it", "# the \"names\" of it"),
            ],
            "Cargo.toml changes a comment",
        ),
        no(
            "an added crate",
            &[moved, (TOP, "member = {", "more = \"1.0.0\"\nmember = {")],
            "Cargo.toml more is added to dependencies",
        ),
        no(
            "a removed crate of a target",
            &[moved, (TOP, "unix = \"=0.2.150\"\n", "")],
            "Cargo.toml unix is removed from target cfg(unix) dependencies",
        ),
        no(
            "a Git tag",
            &[(TOP, "tag = \"1.0.0\"", "tag = \"1.1.0\"")],
            "Cargo.toml tag of forged in dependencies changes",
        ),
        no(
            "a sign that goes",
            &[(TOP, "=0.2.150", "0.2.151")],
            "Cargo.toml unix in target cfg(unix) dependencies changes the sign of the version, =0.2.150 to 0.2.151",
        ),
        no(
            "a version of two parts",
            &[(TOP, "\"1.0\"", "\"1.1\"")],
            "Cargo.toml short in build-dependencies changes the value 1.0, which is no plain version of three numbers",
        ),
        no(
            "a patch",
            &[(TOP, "delta = \"1.0.0\"", "delta = \"1.1.0\"")],
            "Cargo.toml patch changes, and it is no table of versions",
        ),
        no(
            "the version of the crate itself",
            &[moved, (TOP, "0.1.0", "0.2.0")],
            "Cargo.toml package changes, and it is no table of versions",
        ),
        no(
            "a key that stands two times",
            &[
                moved,
                (
                    TOP,
                    "short = \"1.0\"",
                    "short = \"1.0\"\n\"short\" = \"1.0\"",
                ),
            ],
            "Cargo.toml cannot be read as TOML",
        ),
        no(
            "a number that is none",
            &[
                moved,
                (
                    TOP,
                    "default = [\"alpha\"]",
                    "default = [\"alpha\"]\nx = inf",
                ),
            ],
            "Cargo.toml has a number that the program does not understand",
        ),
    ];
    judge_rows(&PROJECT, &[], rows);
}

#[test]
fn another_change_of_a_crate_lock_is_a_no() {
    let good = [
        (LOCKED, "0.8.23", "0.8.24"),
        (LOCKED, "\"«aa»\"", "\"«ab»\""),
    ];
    let with = |more: (&'static str, &'static str, &'static str)| [&good[..], &[more]].concat();
    let rows = vec![
        yes(
            "the good case",
            &good,
            &["Cargo.lock: alpha 0.8.23 -> 0.8.24"],
        ),
        no(
            "a checksum alone",
            &with((LOCKED, "\"«dd»\"", "\"«de»\"")),
            "Cargo.lock changes delta@1.0.0, and its version stays",
        ),
        no(
            "a version whose checksum stays",
            &good[..1],
            "Cargo.lock has the hash of another version for alpha@0.8.24",
        ),
        no(
            "a crate with no checksum",
            &[good[0], (LOCKED, "checksum = \"«aa»\"\n", "")],
            "Cargo.lock has no known form of alpha@0.8.24",
        ),
        no(
            "another registry",
            &[(
                LOCKED,
                "version = \"0.8.23\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"«aa»\"",
                "version = \"0.8.24\"\nsource = \"registry+https://example.invalid/index\"\nchecksum = \"«ab»\"",
            )],
            "Cargo.lock takes alpha@0.8.24 from another source than before",
        ),
        no(
            "a crate that no other one needs",
            &with((
                LOCKED,
                DELTA,
                "[[package]]\nname = \"delta\"\nversion = \"1.0.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"«dd»\"\n\n[[package]]\nname = \"evil\"\nversion = \"1.0.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"«ff»\"\n",
            )),
            "Cargo.lock has evil@1.0.0, which no package needs",
        ),
        no(
            "a lower version",
            &[(LOCKED, "0.8.23", "0.8.9"), good[1]],
            "Cargo.lock moves alpha to a lower version",
        ),
        no(
            "a crate of the project gets a new edge",
            &with((
                LOCKED,
                " \"alpha\",\n \"forged\"",
                " \"alpha\",\n \"delta\",\n \"forged\"",
            )),
            "Cargo.lock changes what top needs",
        ),
        no(
            "a crate of the project gets the older version of two",
            &[
                &good[..],
                &[
                    (LOCKED, "shared 1.3.2", "shared 2.4"),
                    (LOCKED, "shared 2.4.0", "shared 1.3.2"),
                    (LOCKED, "shared 2.4\"", "shared 2.4.0\""),
                ],
            ]
            .concat(),
            "Cargo.lock moves shared of top to a lower version",
        ),
        no(
            "a crate from Git",
            &with((LOCKED, "#abc", "#abd")),
            "Cargo.lock changes forged, which is from no registry",
        ),
        no(
            "an edge to a crate that is not there",
            &with((LOCKED, DELTA, "")),
            "Cargo.lock has not one delta that alpha@0.8.24 can need",
        ),
        no(
            "an unknown lock version",
            &with((LOCKED, "version = 4", "version = 5")),
            "Cargo.lock has a lock version that the program does not know",
        ),
        no(
            "an unknown field",
            &with((
                LOCKED,
                "checksum = \"«ab»\"",
                "checksum = \"«ab»\"\nreplace = \"x\"",
            )),
            "Cargo.lock has no known form of alpha@0.8.24",
        ),
    ];
    judge_rows(&PROJECT, &[], rows);
}
