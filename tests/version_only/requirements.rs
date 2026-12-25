use super::{judge_rows, no, yes};

const PLAIN: &str = r#"--index-url https://pypi.org/simple
-r base.txt
flask==3.0.0
Requests[socks, security] == 2.31.0 ; python_version >= "3.9"  # for the proxy
urllib3>=1.26
idna==3.4
tool @ https://example.invalid/tool-1.0.0.tar.gz
gunicorn==21.2.0
"#;

/// As `pip-compile --generate-hashes` writes it.
const HASHED: &str = r#"# made by pip-compile
flask==3.0.0 \
    --hash=sha256:«aa11» \
    --hash=sha256:«bb22»
    # via -r requirements.in
numpy==1.26.0 ; python_version < "3.13" \
    --hash=sha256:«cc33»
"#;

const TOP: &str = "requirements.txt";
const LOCKED: &str = "api/requirements-dev.txt";
const PROJECT: [(&str, &str); 2] = [(TOP, PLAIN), (LOCKED, HASHED)];

#[test]
fn a_move_of_pins_of_a_requirements_file_is_a_yes() {
    let rows = vec![
        yes(
            "one line",
            &[(TOP, "3.0.0", "3.0.10")],
            &["requirements.txt: flask 3.0.0 -> 3.0.10"],
        ),
        yes(
            "four numbers",
            &[(TOP, "3.0.0", "3.0.0.20261104")],
            &["requirements.txt: flask 3.0.0 -> 3.0.0.20261104"],
        ),
        yes(
            "extras, a marker and a comment that stay",
            &[(TOP, "security] == 2.31.0", "security]==2.32.0")],
            &["requirements.txt: Requests[socks, security] 2.31.0 -> 2.32.0"],
        ),
        yes(
            "hashes go with their package, one less of them",
            &[
                (LOCKED, "3.0.0 \\", "3.1.0 \\"),
                (
                    LOCKED,
                    "sha256:«aa11» \\\n    --hash=sha256:«bb22»",
                    "sha256:«dd44»",
                ),
            ],
            &["api/requirements-dev.txt: flask 3.0.0 -> 3.1.0"],
        ),
        yes(
            "two files, and hashes in another order",
            &[
                (TOP, "21.2.0", "22.0.0"),
                (LOCKED, "1.26.0", "1.26.1"),
                (LOCKED, "cc33", "ee55"),
                (LOCKED, "aa11", "xx"),
                (LOCKED, "bb22", "aa11"),
                (LOCKED, "xx", "bb22"),
            ],
            &[
                "requirements.txt: gunicorn 21.2.0 -> 22.0.0",
                "api/requirements-dev.txt: numpy 1.26.0 -> 1.26.1",
            ],
        ),
    ];
    judge_rows(&PROJECT, &[], rows);
}

#[test]
fn another_change_of_a_requirements_file_is_a_no() {
    let moved = (TOP, "3.0.0", "3.0.1");
    let other = "requirements.txt changes a line that is no pin of the form name==x.y.z: ";
    let line =
        |text: &str| -> &'static str { Box::leak(format!("{other}{text}").into_boxed_str()) };
    let count = "requirements.txt adds or removes a line";
    let rows = vec![
        no(
            "an added line",
            &[moved, (TOP, "idna==3.4", "idna==3.4\nmore==1.0.0")],
            count,
        ),
        no(
            "a removed line",
            &[moved, (TOP, "gunicorn==21.2.0\n", "")],
            count,
        ),
        no(
            "another package",
            &[(TOP, "flask==3.0.0", "flasq==3.0.1")],
            "requirements.txt changes more than the version of flask",
        ),
        no(
            "another extra",
            &[(TOP, "socks, security] == 2.31.0", "socks] == 2.32.0")],
            "requirements.txt changes more than the version of Requests[socks, security]",
        ),
        no(
            "another marker",
            &[(
                TOP,
                "2.31.0 ; python_version >= \"3.9\"",
                "2.32.0 ; python_version >= \"3.8\"",
            )],
            "requirements.txt changes more than the version of Requests[socks, security]",
        ),
        no(
            "another comment",
            &[
                (TOP, "2.31.0", "2.32.0"),
                (TOP, "for the proxy", "for a proxy"),
            ],
            "requirements.txt changes more than the version of Requests[socks, security]",
        ),
        no(
            "a lower version",
            &[(TOP, "21.2.0", "20.9.0")],
            "requirements.txt gunicorn does not move to a higher version, 21.2.0 to 20.9.0",
        ),
        no(
            "a sign that goes",
            &[(TOP, "flask==3.0.0", "flask>=3.0.1")],
            line("flask>=3.0.1"),
        ),
        no(
            "a star",
            &[(TOP, "flask==3.0.0", "flask==3.*")],
            line("flask==3.*"),
        ),
        no(
            "a range",
            &[(TOP, ">=1.26", ">=1.27")],
            line("urllib3>=1.27"),
        ),
        no(
            "a pre-release in the form of Python",
            &[(TOP, "idna==3.4", "idna==3.5rc1")],
            line("idna==3.5rc1"),
        ),
        no(
            "the index",
            &[
                moved,
                (
                    TOP,
                    "https://pypi.org/simple",
                    "https://pypi.example.invalid/simple",
                ),
            ],
            line("--index-url https://pypi.example.invalid/simple"),
        ),
        no(
            "an address",
            &[(TOP, "tool-1.0.0", "tool-1.0.1")],
            line("tool @ https://example.invalid/tool-1.0.1.tar.gz"),
        ),
        no(
            "another file",
            &[moved, (TOP, "base.txt", "other.txt")],
            line("-r other.txt"),
        ),
        no(
            "an option on the line",
            &[(TOP, "flask==3.0.0", "flask==3.0.1 --global-option=x")],
            line("flask==3.0.1 --global-option=x"),
        ),
        no(
            "a hash alone",
            &[(LOCKED, "aa11", "ab11")],
            "api/requirements-dev.txt changes a hash of flask, and its version stays",
        ),
        no(
            "a version whose hash stays",
            &[(LOCKED, "1.26.0", "1.26.1")],
            "api/requirements-dev.txt moves the version of numpy, and a hash of it stays",
        ),
        no(
            "a version that loses its hashes",
            &[(
                LOCKED,
                "1.26.0 ; python_version < \"3.13\" \\\n    --hash=sha256:«cc33»",
                "1.26.1 ; python_version < \"3.13\"",
            )],
            "api/requirements-dev.txt adds or removes the hashes of numpy",
        ),
        no(
            "the hash of another package",
            &[
                (LOCKED, "1.26.0", "1.26.1"),
                (LOCKED, "cc33", "ee55"),
                (LOCKED, "bb22", "bc22"),
            ],
            "api/requirements-dev.txt changes a hash of flask, and its version stays",
        ),
        no(
            "a comment line",
            &[moved, (LOCKED, "via -r requirements.in", "via me")],
            "api/requirements-dev.txt changes a line that is no pin of the form name==x.y.z: # via me",
        ),
    ];
    judge_rows(&PROJECT, &[], rows);
}

#[test]
fn a_control_character_that_pip_reads_as_a_new_line_is_a_no() {
    let held = "requirements.txt holds a control character";
    let control = |name, new| no(name, &[(TOP, "2.31.0 ; python_version", new)], held);
    let rows = vec![
        yes(
            "a tab between the words",
            &[(TOP, "2.31.0 ; python_version", "2.32.0 ;\tpython_version")],
            &["requirements.txt: Requests[socks, security] 2.31.0 -> 2.32.0"],
        ),
        yes(
            "lines that end as on Windows",
            &[
                (TOP, "3.0.0\n", "3.0.1\r\n"),
                (TOP, "21.2.0\n", "21.2.0\r\n"),
            ],
            &["requirements.txt: flask 3.0.0 -> 3.0.1"],
        ),
        control("a form feed", "2.32.0 ;\u{c}python_version"),
        control("a carriage return", "2.32.0 ;\rpython_version"),
        control("a next line", "2.32.0 ;\u{85}python_version"),
        control("a line separator", "2.32.0 ;\u{2028}python_version"),
    ];
    judge_rows(&PROJECT, &[], rows);
}
