use super::{judge_rows, no, yes};

const ROOT: &str = r#"{
  "name": "toy",
  "devDependencies": { "formatter": "1.0.0" },
  "optionalDependencies": { "extra": "1.0.0" }
}"#;

const LOCK: &str = r#"{
  "lockfileVersion": 1,
  "workspaces": {
    "": { "name": "toy", "devDependencies": { "formatter": "1.0.0" }, "optionalDependencies": { "extra": "1.0.0" } }
  },
  "packages": {
    "extra": ["extra@1.0.0", "", {}, "sha512-‹e0›"],
    "fmt-arm64": ["fmt-arm64@1.0.0", "", { "cpu": "arm64" }, "sha512-‹a0›"],
    "fmt-x64": ["fmt-x64@1.0.0", "", { "cpu": "x64" }, "sha512-‹x0›"],
    "formatter": ["formatter@1.0.0", "", { "optionalDependencies": { "fmt-arm64": "1.0.0", "fmt-x64": "1.0.0" } }, "sha512-‹f0›"]
  }
}"#;

#[test]
fn a_package_of_bun_that_is_gone_and_still_asked_for_is_a_no() {
    const LOCKED: &str = "bun.lock";
    const ARM: &str = r#""fmt-arm64": ["fmt-arm64@1.0.0", "", { "cpu": "arm64" }, "sha512-‹a0›"],"#;
    const NAMED: &str = r#""optionalDependencies": { "fmt-arm64": "1.0.0", "fmt-x64": "1.0.0" } }"#;
    let bumped = |named: &'static str| {
        [
            (
                "package.json",
                r#""formatter": "1.0.0""#,
                r#""formatter": "1.0.1""#,
            ),
            (LOCKED, r#""formatter": "1.0.0""#, r#""formatter": "1.0.1""#),
            (LOCKED, "formatter@1.0.0", "formatter@1.0.1"),
            (LOCKED, "sha512-‹f0›", "sha512-‹f1›"),
            (LOCKED, "fmt-x64@1.0.0", "fmt-x64@1.0.1"),
            (LOCKED, "sha512-‹x0›", "sha512-‹x1›"),
            (LOCKED, NAMED, named),
        ]
    };
    let gone = |named| [&bumped(named)[..], &[(LOCKED, ARM, "")]].concat();
    let moves = [
        "package.json: formatter 1.0.0 -> 1.0.1",
        "bun.lock: fmt-arm64 1.0.0 is gone",
        "bun.lock: fmt-x64 1.0.0 -> 1.0.1",
        "bun.lock: formatter 1.0.0 -> 1.0.1",
    ];
    let lost = "bun.lock fmt-arm64 is gone from its place in bun.lock, but formatter still asks for it. Next step: run the install again so that the lock holds it";
    let still = r#""optionalDependencies": { "fmt-arm64": "1.0.1", "fmt-x64": "1.0.1" } }"#;
    let dropped = r#""optionalDependencies": { "fmt-x64": "1.0.1" } }"#;
    let peer = r#""optionalDependencies": { "fmt-x64": "1.0.1" }, "peerDependencies": { "fmt-arm64": "*" } }"#;
    let optional = r#""optionalDependencies": { "fmt-x64": "1.0.1" }, "peerDependencies": { "fmt-arm64": "*" }, "optionalPeers": ["fmt-arm64"] }"#;
    let extra = [(
        LOCKED,
        r#""extra": ["extra@1.0.0", "", {}, "sha512-‹e0›"],"#,
        "",
    )];
    // The same package below another one does not stand for the lost one.
    let below = r#""other/fmt-arm64": ["fmt-arm64@0.9.0", "", { "cpu": "arm64" }, "sha512-‹b0›"],"#;
    let other = r#""other": ["other@1.0.0", "", { "dependencies": { "fmt-arm64": "0.9.0" } }, "sha512-‹o0›"],"#;
    let root = ROOT.replace(
        r#""formatter": "1.0.0" }"#,
        r#""formatter": "1.0.0", "other": "1.0.0" }"#,
    );
    let lock = LOCK
        .replace(
            r#""formatter": "1.0.0" }"#,
            r#""formatter": "1.0.0", "other": "1.0.0" }"#,
        )
        .replace(
            r#""packages": {"#,
            &format!("\"packages\": {{ {other} {below}"),
        );
    judge_rows(
        &[("package.json", &root), (LOCKED, &lock)],
        &[LOCKED],
        vec![no("the same package elsewhere", &gone(still), lost)],
    );
    let rows = vec![
        no("a platform of a package", &gone(still), lost),
        yes("asked for no more", &gone(dropped), &moves),
        yes("an optional peer", &gone(optional), &moves),
        no("a needed peer", &gone(peer), lost),
        no(
            "a dependency of a workspace",
            &extra,
            "bun.lock extra is gone from its place in bun.lock, but the workspace . still asks for it. Next step: run the install again so that the lock holds it",
        ),
    ];
    let project = [("package.json", ROOT), (LOCKED, LOCK)];
    judge_rows(&project, &[LOCKED], rows);
}
