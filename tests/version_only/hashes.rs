use super::{file, full, judge, said};

/// One lock per format with one package that moves from 1.0.0 to 1.1.0 and has the given hash.
fn cargo(version: &str, hash: &str) -> String {
    format!(
        r#"version = 4
[[package]]
name = "a"
version = "{version}"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "{hash}"
[[package]]
name = "top"
version = "0.1.0"
dependencies = ["a"]
"#
    )
}

fn uv(version: &str, hash: &str) -> String {
    format!(
        r#"version = 1
[[package]]
name = "app"
version = "0.1.0"
source = {{ virtual = "." }}
dependencies = [{{ name = "a" }}]
[[package]]
name = "a"
version = "{version}"
source = {{ registry = "https://pypi.org/simple" }}
sdist = {{ url = "https://files.example.invalid/a-{version}.tar.gz", hash = "{hash}" }}
"#
    )
}

fn pubspec(version: &str, hash: &str) -> String {
    format!(
        r#"packages:
  a:
    dependency: transitive
    description:
      name: a
      sha256: "{hash}"
      url: "https://pub.dev"
    source: hosted
    version: "{version}"
"#
    )
}

fn deno(registry: &str, version: &str, hash: &str) -> String {
    format!(
        r#"{{ "version": "5", "specifiers": {{ "{registry}:@s/a@1": "{version}" }},
          "{registry}": {{ "@s/a@{version}": {{ "integrity": "{hash}" }} }},
          "workspace": {{ "members": {{ "m": {{ "dependencies": ["{registry}:@s/a@1"] }} }} }} }}"#
    )
}

fn bun(version: &str, hash: &str) -> String {
    format!(
        r#"{{ "lockfileVersion": 3, "workspaces": {{ "": {{ "dependencies": {{ "a": "^1.0.0" }} }} }},
          "packages": {{ "a": ["a@{version}", "", {{}}, "{hash}"] }} }}"#
    )
}

fn requirements(version: &str, hash: &str) -> String {
    format!("a=={version} --hash={hash}\n")
}

type Lock = fn(&str, &str) -> String;

/// The file, its package, the good and the bad hashes, and the start of the reason.
type Row<'a> = (
    &'static str,
    &'static str,
    Lock,
    &'a [String],
    &'a [String],
    String,
);

fn part(text: &str, of: std::ops::Range<usize>) -> &str {
    text.get(of).unwrap_or_default()
}

#[test]
fn a_hash_has_the_word_and_the_length_of_its_lock() {
    let hex = full("«kl»");
    let upper = hex.to_uppercase();
    let (short, long) = (part(&hex, 1..64), format!("{hex}a"));
    let of_uv = |digest: &str| format!("sha256:{digest}");
    let base = full("sha512-‹a1›");
    let digest = base.trim_start_matches("sha512-");
    let none_hex = [
        String::new(),
        "zzz".into(),
        short.into(),
        long,
        upper,
        "g".repeat(64),
        of_uv(&hex),
    ];
    let none_uv = [
        String::new(),
        "sha256:".into(),
        hex.clone(),
        of_uv(short),
        of_uv(&hex.to_uppercase()),
        of_uv(&format!("{hex}{hex}")),
        format!("sha512:{hex}"),
        format!("md5:{}", part(&hex, 0..32)),
        format!("sha0:{hex}"),
    ];
    let none_npm = [
        String::new(),
        "sha512-".into(),
        "sha".into(),
        "sha0-zzz".into(),
        digest.into(),
        format!("sha256-{digest}"),
        format!("sha512-{}", part(digest, 4..88)),
        format!("sha512-{}", digest.replace('=', "A")),
        // The last sign holds bits that no byte takes, so this is another text of the same hash.
        base.replace("A==", "B=="),
        base.replace('a', "*"),
    ];
    // The other tests hold short ones, so the length is not judged here. See limits.md.
    let none_bun = [
        String::new(),
        "sha".into(),
        "sha-abcd".into(),
        "sha0-zzz".into(),
        "sha512-".into(),
        "sha512-====".into(),
        "sha512-a*".into(),
        "sha512-a=a".into(),
        "md5-abcd".into(),
        digest.into(),
    ];
    let good_uv = [
        of_uv(&hex),
        format!("sha384:{hex}{}", part(&hex, 0..32)),
        format!("sha512:{hex}{hex}"),
    ];
    let good_npm = [
        base.clone(),
        format!("sha1-{}A=", "b1".repeat(13)),
        format!("sha256-{}A=", "b".repeat(42)),
        format!("sha384-{}", "b1+/".repeat(16)),
    ];
    let hex = std::slice::from_ref(&hex);
    let jsr: Lock = |version, hash| deno("jsr", version, hash);
    let npm: Lock = |version, hash| deno("npm", version, hash);
    let known = "has no known form of";
    let bun_form =
        "changes the entry a, which is no package of the standard registry in the known form";
    let rows: [Row<'_>; 7] = [
        (
            "Cargo.lock",
            "a",
            cargo,
            hex,
            &none_hex,
            format!("{known} a@1.1.0"),
        ),
        (
            "uv.lock",
            "a",
            uv,
            &good_uv,
            &none_uv,
            format!("{known} a@1.1.0"),
        ),
        (
            "pubspec.lock",
            "a",
            pubspec,
            hex,
            &none_hex,
            "changes a, which is no hosted package in the known form".into(),
        ),
        (
            "deno.lock",
            "jsr:@s/a",
            jsr,
            hex,
            &none_hex,
            format!("{known} jsr:@s/a@1.1.0"),
        ),
        (
            "deno.lock",
            "npm:@s/a",
            npm,
            &good_npm,
            &none_npm,
            format!("{known} npm:@s/a@1.1.0"),
        ),
        ("bun.lock", "a", bun, &good_npm, &none_bun, bun_form.into()),
        (
            "requirements.txt",
            "a",
            requirements,
            &good_uv,
            &none_uv,
            "changes a line that is no pin of the form name==x.y.z: ".into(),
        ),
    ];
    for (path, name, lock, good, none, why) in rows {
        let old = match path {
            "uv.lock" | "requirements.txt" => full("sha256:«00»"),
            "bun.lock" => full("sha512-‹00›"),
            _ if name.starts_with("npm:") => full("sha512-‹00›"),
            _ => full("«00»"),
        };
        let judged = |hash: &str| {
            let (before, after) = (lock("1.0.0", &old), lock("1.1.0", hash));
            said(judge(&[file(path, &before, &after)]))
        };
        for hash in good {
            let wanted = vec![format!("{path}: {name} 1.0.0 -> 1.1.0")];
            assert_eq!(judged(hash), Ok(wanted), "{path} {hash}");
        }
        for hash in none {
            let got = judged(hash);
            let is_no = got
                .as_ref()
                .is_err_and(|got| got.starts_with(&format!("{path} {why}")));
            assert!(is_no, "{hash:?}: {got:?}");
        }
    }
}
