use super::{judge_rows, no, yes};

const SPEC: &str = r#"[project]
name = "app"
version = "0.1.0"
requires-python = ">=3.12"
dependencies = ["flask==3.0.0", "requests[socks] >= 2.31.0", "wide>=1.0.0,<2.0.0"]

[project.optional-dependencies]
fast = ["orjson~=3.9.10; python_version >= '3.12'"]

[dependency-groups]
dev = ["iniconfig==2.0.0", { include-group = "fast" }]

[build-system]
requires = ["hatchling==1.0.0"]

[tool.uv]
constraint-dependencies = ["flask==3.0.0"]
"#;

const LOCK: &str = r#"version = 1
revision = 3
requires-python = ">=3.12"

[[package]]
name = "app"
version = "0.1.0"
source = { virtual = "." }
dependencies = [
    { name = "flask" },
    { name = "idna" },
]

[package.dev-dependencies]
dev = [{ name = "iniconfig" }]

[package.metadata]
requires-dist = [
    { name = "flask", specifier = "==3.0.0" },
    { name = "idna", marker = "extra == 'x'", specifier = ">=3.6.0" },
]

[[package]]
name = "blinker"
version = "1.9.0"
source = { registry = "https://pypi.org/simple" }
sdist = { url = "https://files.pythonhosted.org/packages/21/blinker-1.9.0.tar.gz", hash = "sha256:b1" }

[[package]]
name = "flask"
version = "3.0.0"
source = { registry = "https://pypi.org/simple" }
dependencies = [{ name = "blinker" }]
sdist = { url = "https://files.pythonhosted.org/packages/d8/flask-3.0.0.tar.gz", hash = "sha256:f1", size = 7 }
wheels = [
    { url = "https://files.pythonhosted.org/packages/36/flask-3.0.0-py3-none-any.whl", hash = "sha256:f2" },
]

[[package]]
name = "idna"
version = "3.9"
source = { registry = "https://pypi.org/simple" }
wheels = [{ url = "https://files.pythonhosted.org/packages/30/idna-3.9-py3-none-any.whl", hash = "sha256:d1" }]

[[package]]
name = "iniconfig"
version = "2.0.0"
source = { registry = "https://pypi.org/simple" }
wheels = [{ url = "https://files.pythonhosted.org/packages/ef/iniconfig-2.0.0-py3-none-any.whl", hash = "sha256:c1" }]
"#;

const TOP: &str = "py/pyproject.toml";
const LOCKED: &str = "py/uv.lock";
const PROJECT: [(&str, &str); 2] = [(TOP, SPEC), (LOCKED, LOCK)];

const FLASK: [(&str, &str, &str); 5] = [
    (LOCKED, "\"==3.0.0\"", "\"==3.1.0\""),
    (LOCKED, "version = \"3.0.0\"", "version = \"3.1.0\""),
    (LOCKED, "d8/flask-3.0.0", "89/flask-3.1.0"),
    (LOCKED, "sha256:f1", "sha256:f3"),
    (
        LOCKED,
        "36/flask-3.0.0-py3-none-any.whl\", hash = \"sha256:f2\"",
        "af/flask-3.1.0-py3-none-any.whl\", hash = \"sha256:f4\"",
    ),
];

#[test]
fn a_move_of_versions_of_a_python_project_is_a_yes() {
    let rows = vec![
        yes(
            "a pin and the lock",
            &[&[(TOP, "flask==3.0.0", "flask==3.1.0")][..], &FLASK].concat(),
            &[
                "py/pyproject.toml: flask ==3.0.0 -> ==3.1.0",
                "py/uv.lock: flask 3.0.0 -> 3.1.0",
            ],
        ),
        yes(
            "each table of versions",
            &[
                (TOP, ">= 2.31.0", ">=2.32.0"),
                (TOP, "~=3.9.10", "~=3.10.0"),
                (TOP, "iniconfig==2.0.0", "iniconfig==2.0.1"),
            ],
            &[
                "py/pyproject.toml: iniconfig ==2.0.0 -> ==2.0.1",
                "py/pyproject.toml: requests[socks] >=2.31.0 -> >=2.32.0",
                "py/pyproject.toml: orjson ~=3.9.10 -> ~=3.10.0",
            ],
        ),
        yes(
            "a version of two parts in the lock, and one package comes",
            &[
                (LOCKED, "version = \"3.9\"", "version = \"3.10\""),
                (
                    LOCKED,
                    "30/idna-3.9-py3-none-any.whl\", hash = \"sha256:d1\" }]",
                    "31/idna-3.10-py3-none-any.whl\", hash = \"sha256:d2\" }]\ndependencies = [{ name = \"more\", marker = \"x\" }]\n\n[[package]]\nname = \"more\"\nversion = \"1.0.0\"\nsource = { registry = \"https://pypi.org/simple\" }\nwheels = [{ url = \"https://files.pythonhosted.org/m.whl\", hash = \"sha256:e1\" }]",
                ),
            ],
            &[
                "py/uv.lock: idna 3.9 -> 3.10",
                "py/uv.lock: more 1.0.0 is new",
            ],
        ),
    ];
    judge_rows(&PROJECT, &[], rows);
}

#[test]
fn another_change_of_a_python_project_file_is_a_no() {
    let moved = (TOP, "flask==3.0.0", "flask==3.1.0");
    let rows = vec![
        no(
            "an added package",
            &[moved, (TOP, "\"wide", "\"more==1.0.0\", \"wide")],
            "py/pyproject.toml a package is added to project dependencies or removed from it",
        ),
        no(
            "another package",
            &[(TOP, "flask==3.0.0", "flasq==3.1.0")],
            "py/pyproject.toml project dependencies changes more than the version of flask",
        ),
        no(
            "an extra",
            &[(TOP, "[socks] >= 2.31.0", "[use] >= 2.32.0")],
            "py/pyproject.toml project dependencies changes more than the version of requests[socks]",
        ),
        no(
            "a marker",
            &[(
                TOP,
                "3.9.10; python_version >= '3.12'",
                "3.10.0; python_version >= '3.13'",
            )],
            "py/pyproject.toml project optional-dependencies fast changes more than the version of orjson",
        ),
        no(
            "a sign",
            &[(TOP, "flask==3.0.0", "flask>=3.1.0")],
            "py/pyproject.toml flask in project dependencies changes the sign of the version, ==3.0.0 to >=3.1.0",
        ),
        no(
            "a range of two parts",
            &[(TOP, "<2.0.0", "<3.0.0")],
            "py/pyproject.toml wide in project dependencies changes the value >=1.0.0,<2.0.0, which is no plain version of three numbers",
        ),
        no(
            "an address",
            &[(
                TOP,
                "flask==3.0.0",
                "flask @ https://example.invalid/flask-3.1.0.zip",
            )],
            "py/pyproject.toml project dependencies has a form that the program does not understand",
        ),
        no(
            "the build system",
            &[moved, (TOP, "hatchling==1.0.0", "hatchling==1.1.0")],
            "py/pyproject.toml build-system changes, and it is no table of versions",
        ),
        no(
            "a constraint",
            &[
                moved,
                (
                    TOP,
                    "dependencies = [\"flask==3.0.0\"]",
                    "dependencies = [\"flask==3.1.0\"]",
                ),
            ],
            "py/pyproject.toml tool changes, and it is no table of versions",
        ),
        no(
            "the Python version",
            &[moved, (TOP, ">=3.12", ">=3.13")],
            "py/pyproject.toml project requires-python changes, and it is no table of versions",
        ),
        no(
            "a group in a group",
            &[
                moved,
                (TOP, "include-group = \"fast\"", "include-group = \"slow\""),
            ],
            "py/pyproject.toml dependency-groups dev has a form that the program does not understand",
        ),
    ];
    judge_rows(&PROJECT, &[], rows);
}

#[test]
fn another_change_of_a_python_lock_is_a_no() {
    let with = |more: (&'static str, &'static str, &'static str)| [&FLASK[..], &[more]].concat();
    let rows = vec![
        no(
            "a hash alone",
            &with((LOCKED, "sha256:b1", "sha256:b2")),
            "py/uv.lock changes blinker@1.9.0, and its version stays",
        ),
        no(
            "a version whose hash stays",
            &FLASK[..3],
            "py/uv.lock has the hash of another version for flask@3.1.0",
        ),
        no(
            "a file on another host",
            &with((
                LOCKED,
                "https://files.pythonhosted.org/packages/af",
                "https://files.example.invalid/packages/af",
            )),
            "py/uv.lock takes flask@3.1.0 from another address than before",
        ),
        no(
            "another registry",
            &with((
                LOCKED,
                "version = \"3.1.0\"\nsource = { registry = \"https://pypi.org/simple\" }",
                "version = \"3.1.0\"\nsource = { registry = \"https://example.invalid/simple\" }",
            )),
            "py/uv.lock takes flask@3.1.0 from another source than before",
        ),
        no(
            "a package from Git",
            &with((
                LOCKED,
                "version = \"3.1.0\"\nsource = { registry = \"https://pypi.org/simple\" }",
                "version = \"3.1.0\"\nsource = { git = \"https://example.invalid/f\" }",
            )),
            "py/uv.lock adds or removes flask, which is from no registry",
        ),
        no(
            "a package that the project does not need",
            &with((
                LOCKED,
                "[[package]]\nname = \"iniconfig\"",
                "[[package]]\nname = \"evil\"\nversion = \"1.0.0\"\nsource = { registry = \"https://pypi.org/simple\" }\nwheels = [{ url = \"https://files.pythonhosted.org/e.whl\", hash = \"sha256:e1\" }]\n\n[[package]]\nname = \"iniconfig\"",
            )),
            "py/uv.lock has evil@1.0.0, which no package needs",
        ),
        no(
            "the project needs one more",
            &with((
                LOCKED,
                "    { name = \"idna\" },",
                "    { name = \"idna\" },\n    { name = \"blinker\" },",
            )),
            "py/uv.lock changes what app needs",
        ),
        no(
            "a marker of the project",
            &with((LOCKED, "extra == 'x'", "extra == 'y'")),
            "py/uv.lock changes metadata of app",
        ),
        no(
            "a lower specifier",
            &with((LOCKED, ">=3.6.0", ">=3.5.0")),
            "py/uv.lock changes metadata of app",
        ),
        no(
            "an option of the lock",
            &with((LOCKED, "revision = 3", "revision = 4")),
            "py/uv.lock revision changes, and it is no table of versions",
        ),
        no(
            "an unknown lock version",
            &with((LOCKED, "version = 1\n", "version = 2\n")),
            "py/uv.lock has a lock version that the program does not know",
        ),
        no(
            "a lower version",
            &[
                &FLASK[..],
                &[
                    (LOCKED, "version = \"3.9\"", "version = \"3.8\""),
                    (LOCKED, "idna-3.9", "idna-3.8"),
                    (LOCKED, "sha256:d1", "sha256:d0"),
                ],
            ]
            .concat(),
            "py/uv.lock moves idna to a lower version",
        ),
        no(
            "a version of four parts",
            &[
                &FLASK[..],
                &[
                    (LOCKED, "version = \"3.9\"", "version = \"3.9.1.1\""),
                    (LOCKED, "idna-3.9", "idna-3.9.1.1"),
                    (LOCKED, "sha256:d1", "sha256:d0"),
                ],
            ]
            .concat(),
            "py/uv.lock has the version idna@3.9.1.1, which the program cannot order",
        ),
    ];
    judge_rows(&PROJECT, &[], rows);
}
