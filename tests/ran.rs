mod scratch;
mod ws;

use hard_eng::record::Evidence;
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::Path;
use ws::{Repo, git, ready, text};

type Done = Result<(), Box<dyn Error>>;

const PARTS: &str = "packages/shared/src/parts.ts";
const CODE: &str = "import { join } from \"node:path\";\n\nconst start = 1;\n\nexport function one(a: number): number {\n  return a + start;\n}\n\nexport function two(a: number): number {\n  const twice = a + a;\n  return twice;\n}\n\nexport const three = (a: string): string => {\n  return join(\"x\", a);\n};\n";

fn testing(name: &str, call: &str) -> String {
    format!(
        "import {{ expect, test }} from \"bun:test\";\nimport {{ {name} }} from \"./parts\";\n\ntest(\"{name}\", () => {{\n  expect({name}({call}));\n}});\n"
    )
    .replace("));\n", &format!(")).toBe({});\n", answer(name)))
}

fn answer(name: &str) -> &'static str {
    match name {
        "one" => "3",
        "two" => "4",
        _ => "\"x/2\"",
    }
}

/// A project whose tests each ran one function of the same file, and what they ran is known.
struct Known(Repo);

impl Known {
    fn new(name: &str, more: &[(&str, &str)]) -> Result<Self, Box<dyn Error>> {
        let mut repo = ready(name)?;
        fs::write(repo.root.join(PARTS), CODE)?;
        for (name, call) in [("one", "2"), ("two", "2"), ("three", "\"2\"")] {
            let file = format!("packages/shared/src/{name}.test.ts");
            fs::write(repo.root.join(file), testing(name, call))?;
        }
        for (file, body) in more {
            let path = repo.root.join(file);
            fs::create_dir_all(path.parent().ok_or("no folder")?)?;
            fs::write(path, body)?;
        }
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-q", "-m", "parts"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        let known = Known(repo);
        // Any test can depend on such a file, so all run now and none is left out for another reason later.
        fs::write(known.0.root.join("notes.txt"), "One note.\n")?;
        let (is_green, ran, said) = known.verify(&[])?;
        assert!(is_green, "{said}");
        let mut tests = more.iter().filter(|(file, _)| file.contains(".test."));
        let is_run = |name: &str| ran.iter().any(|file| name.ends_with(file));
        assert!(ran.is_superset(&names(&ALL)), "{ran:?}: {said}");
        assert!(tests.all(|(file, _)| is_run(file)), "{ran:?}: {said}");
        Ok(known)
    }

    fn edit(&self, old: &str, new: &str) -> Done {
        self.edit_in(PARTS, old, new)
    }

    fn edit_in(&self, file: &str, old: &str, new: &str) -> Done {
        let before = fs::read_to_string(self.0.root.join(file))?;
        assert!(before.contains(old), "{old} is not in {file}");
        self.0.edit(file, |text| text.replacen(old, new, 1))
    }

    /// Whether it was green, the names of the test files that Bun started, and what was said.
    fn verify(
        &self,
        env: &[(&str, &str)],
    ) -> Result<(bool, BTreeSet<String>, String), Box<dyn Error>> {
        if self.0.records.exists() {
            fs::remove_dir_all(&self.0.records)?;
        }
        let out = match env {
            [] => self.0.run("verify")?,
            _ => self.0.run_with_env("verify", env)?,
        };
        let said = format!("{}{}", text(&out.stdout), text(&out.stderr));
        let records = self.0.records(&["js-test"])?;
        let record = records.get("js-test").ok_or("no js-test record")?;
        let Evidence::ToolReport { path } = &record.evidence else {
            return Err("the evidence is not a report".into());
        };
        let folder = Path::new(path).parent().ok_or("no folder")?;
        let log = fs::read_to_string(folder.join("js-test.output.txt"))?;
        let names = log.lines().filter_map(|line| line.strip_suffix(':'));
        let names = names.filter(|line| line.contains(".test."));
        let names = names.filter_map(|line| line.rsplit('/').next());
        let ran = names.map(str::to_owned).collect();
        Ok((out.status.success(), ran, said))
    }

    /// The tests that run after this edit, which has to be green or red.
    fn after(
        &self,
        is_green: bool,
        old: &str,
        new: &str,
    ) -> Result<BTreeSet<String>, Box<dyn Error>> {
        self.edit(old, new)?;
        let (was_green, ran, said) = self.verify(&[])?;
        assert_eq!(was_green, is_green, "{old} -> {new}: {said}");
        Ok(ran)
    }
}

fn names(all: &[&str]) -> BTreeSet<String> {
    all.iter().map(|name| format!("{name}.test.ts")).collect()
}

#[test]
fn an_edit_runs_the_tests_that_ran_the_changed_code_again() -> Done {
    let known = Known::new("ran-edit", &[])?;
    let ran = known.after(
        true,
        "return a + start;",
        "const sum = a + start;\n  return sum;",
    )?;
    assert_eq!(ran, names(&["one"]));
    // The lines behind it moved, and the records with them.
    let ran = known.after(true, "a + a;", "a * 2;")?;
    assert_eq!(ran, names(&["two"]));
    let ran = known.after(false, "a * 2;", "a * 3;")?;
    assert_eq!(ran, names(&["two"]));
    // A red test has no record, so it runs until it is green.
    let ran = known.after(false, "return sum;", "return sum + 0;")?;
    assert_eq!(ran, names(&["one", "two"]));
    // Nothing tells whether a red test loads the changed file, so the test that needs the fewest files runs with it.
    let ran = known.after(true, "a * 3;", "a + a;")?;
    assert_eq!(ran, names(&["one", "two"]));
    Ok(())
}

/// The tests that an edit runs after all of these passed.
struct Case<'a> {
    name: &'a str,
    files: &'a [(&'a str, &'a str)],
    file: &'a str,
    edit: (&'a str, &'a str),
    is_green: bool,
    ran: &'a [&'a str],
}

fn hold(cases: &[Case<'_>]) -> Done {
    for case in cases {
        let known = Known::new(&format!("ran-{}", case.name), case.files)?;
        known.edit_in(case.file, case.edit.0, case.edit.1)?;
        let (is_green, ran, said) = known.verify(&[])?;
        assert_eq!(is_green, case.is_green, "{}: {said}", case.name);
        assert_eq!(ran, names(case.ran), "{}: {said}", case.name);
    }
    Ok(())
}

const ALL: [&str; 3] = ["one", "three", "two"];
const TWO: (&str, &str) = ("return twice;", "return twice + 0;");

#[test]
fn an_edit_that_reaches_a_test_beside_its_calls_runs_it() -> Done {
    let reader = "import { expect, test } from \"bun:test\";\nimport { readFileSync } from \"node:fs\";\n\ntest(\"reads\", () => {\n  expect(readFileSync(`${import.meta.dir}/parts.ts`, \"utf8\")).toContain(\"twice\");\n});\n";
    let lister = "import { expect, test } from \"bun:test\";\nimport * as parts from \"./parts\";\n\ntest(\"lists\", () => {\n  expect(Object.keys(parts)).toHaveLength(3);\n});\n";
    let starter = "import { expect, test } from \"bun:test\";\n\ntest(\"starts\", () => {\n  const said = Bun.spawnSync([process.execPath, \"-e\", `const p = await import(\"${import.meta.dir}/parts.ts\"); console.log(p.two(2))`]);\n  expect(said.stdout.toString().trim()).toBe(\"4\");\n});\n";
    let opener = "import { expect, test } from \"bun:test\";\nimport { readFileSync } from \"node:fs\";\n\nconst name = [\"one\", \"test\", \"ts\"].join(\".\");\n\ntest(\"opens\", () => {\n  expect(readFileSync(`${import.meta.dir}/${name}`, \"utf8\")).toContain(\"one\");\n});\n";
    let hidden = "import { expect, test } from \"bun:test\";\n\nconst name = [\"parts\", \"ts\"].join(\".\");\n\ntest(\"hidden\", async () => {\n  expect(await Bun.file(`${import.meta.dir}/${name}`).text()).toContain(\"twice\");\n});\n";
    let paged = "import { expect, test } from \"bun:test\";\nimport page from \"./page.html\";\n\ntest(\"page\", () => {\n  expect(page).toBeDefined();\n});\n";
    let taken = "import { expect, test } from \"bun:test\";\nimport text from \"./parts.ts\" with { type: \"text\" };\n\ntest(\"text\", () => {\n  expect(String(text)).toContain(\"twice\");\n});\n";
    hold(&[
        Case {
            name: "calls",
            files: &[],
            file: PARTS,
            edit: TWO,
            is_green: true,
            ran: &["two"],
        },
        Case {
            name: "reads",
            files: &[("packages/shared/src/reads.test.ts", reader)],
            file: PARTS,
            edit: TWO,
            is_green: true,
            ran: &["reads", "two"],
        },
        Case {
            name: "starts",
            files: &[("packages/shared/src/starts.test.ts", starter)],
            file: PARTS,
            edit: ("return twice;", "return twice + 1;"),
            is_green: false,
            ran: &["starts", "two"],
        },
        Case {
            name: "opens-another",
            files: &[("packages/shared/src/opens.test.ts", opener)],
            file: PARTS,
            edit: TWO,
            is_green: true,
            ran: &["two"],
        },
        Case {
            name: "opens",
            files: &[("packages/shared/src/opens.test.ts", opener)],
            file: "packages/shared/src/one.test.ts",
            edit: ("toBe(3)", "toBe(2 + 1)"),
            is_green: true,
            ran: &["one", "opens"],
        },
        Case {
            name: "hidden",
            files: &[("packages/shared/src/hidden.test.ts", hidden)],
            file: PARTS,
            edit: TWO,
            is_green: true,
            ran: &["hidden", "two"],
        },
        Case {
            name: "page",
            files: &[
                ("packages/shared/src/page.test.ts", paged),
                (
                    "packages/shared/src/start.ts",
                    "import { two } from \"./parts\";\n\ntwo(1);\n",
                ),
                (
                    "packages/shared/src/page.html",
                    "<script type=\"module\" src=\"./start.ts\"></script>\n",
                ),
            ],
            file: PARTS,
            edit: TWO,
            is_green: true,
            ran: &["page", "two"],
        },
        Case {
            name: "text",
            files: &[("packages/shared/src/text-of.test.ts", taken)],
            file: PARTS,
            edit: ("const start = 1;", "const start = 1; // The first."),
            is_green: true,
            ran: &["text-of"],
        },
        Case {
            name: "lists",
            files: &[("packages/shared/src/lists.test.ts", lister)],
            file: PARTS,
            edit: (
                "export const three",
                "export function four(): void {}\n\nexport const three",
            ),
            is_green: false,
            ran: &["lists"],
        },
        Case {
            name: "load",
            files: &[],
            file: PARTS,
            edit: ("const start = 1;", "const start = 2;"),
            is_green: false,
            ran: &ALL,
        },
        Case {
            name: "import",
            files: &[],
            file: PARTS,
            edit: (
                "import { join } from \"node:path\";",
                "import { join } from \"node:path/posix\";",
            ),
            is_green: true,
            ran: &ALL,
        },
        Case {
            name: "test",
            files: &[],
            file: "packages/shared/src/two.test.ts",
            edit: ("toBe(4)", "toBe(5)"),
            is_green: false,
            ran: &["two"],
        },
        Case {
            name: "comment",
            files: &[],
            file: PARTS,
            edit: ("return twice;", "return twice; // The sum."),
            is_green: true,
            ran: &["one"],
        },
    ])
}

/// `one`, `two` and `three` stand on code of forms that Bun writes down in another order, or as other functions.
const FORMS: &str = "const first = (): number => {\n  return 1;\n};\n\nclass Pair {\n  get(): number {\n    return 2;\n  }\n}\n\nclass Slip extends Error {\n  said(): string {\n    return \"x\";\n  }\n}\n\nexport default (a: string): string => {\n  return new Slip().said() + \"/\" + a;\n};\n\nexport const one = (a: number): number => {\n  return a + first();\n};\n\nexport const two = (a: number): number => {\n  return a + new Pair().get();\n};\n\nexport const three = (a: string): string => {\n  return new Slip().said() + \"/\" + a;\n};\n";
const MADE: &str = "const adding =\n  (more: number) =>\n  (a: number): number =>\n    a + more;\n\nexport const one = adding(1);\nexport const two = adding(2);\nexport function three(a: string): string {\n  return `x/${a}`;\n}\n";
const NAMED: &str = "enum Kind {\n  One = 1,\n  Two = 2,\n}\n\nexport function one(a: number): number {\n  return a + Kind.One;\n}\n\nexport function two(a: number): number {\n  return a + Kind.Two;\n}\n\nexport function three(a: string): string {\n  return `x/${a}`;\n}\n";

#[test]
fn a_function_is_known_whatever_form_bun_gives_it() -> Done {
    let case = |name, code, edit, ran| Case {
        name,
        files: code,
        file: PARTS,
        edit,
        is_green: false,
        ran,
    };
    hold(&[
        case(
            "arrow",
            &[(PARTS, FORMS)],
            ("return 1;", "return 8;"),
            &["one"],
        ),
        case(
            "class",
            &[(PARTS, FORMS)],
            ("return 2;", "return 8;"),
            &["two"],
        ),
        case(
            "sub-class",
            &[(PARTS, FORMS)],
            ("return \"x\";", "return \"y\";"),
            &["three"],
        ),
        case(
            "inner",
            &[(PARTS, MADE)],
            ("a + more;", "a - more;"),
            &["one", "two"],
        ),
        case(
            "outer",
            &[(PARTS, MADE)],
            (
                "(a: number): number =>\n    a + more;",
                "(): number => more;",
            ),
            &ALL,
        ),
        // Bun writes a function of its own for these, so no count is taken for sure.
        case(
            "enum",
            &[(PARTS, NAMED)],
            ("a + Kind.Two;", "a - Kind.Two;"),
            &ALL,
        ),
    ])
}

#[test]
fn code_that_a_preload_ran_belongs_to_each_test() -> Done {
    let known = Known::new(
        "ran-preload",
        &[
            ("bunfig.toml", "[test]\npreload = [\"./early.ts\"]\n"),
            (
                "early.ts",
                "import { two } from \"./packages/shared/src/parts\";\n\nReflect.set(globalThis, \"early\", two(2));\n",
            ),
        ],
    )?;
    let ran = known.after(true, TWO.0, TWO.1)?;
    assert_eq!(ran.len(), 11, "{ran:?}");
    Ok(())
}

#[test]
fn a_change_beside_the_code_runs_the_tests_that_it_can_reach() -> Done {
    let known = Known::new("ran-beside", &[])?;
    // The new text of a script needs one load, so the test that needs the fewest files runs.
    known.0.append(PARTS, "// One line.\n")?;
    let (is_green, ran, said) = known.verify(&[])?;
    assert!(is_green && ran.len() == 1, "{ran:?}: {said}");
    let readme = known.0.root.join("README.md");
    fs::write(&readme, "One line.\n")?;
    let (is_green, ran, said) = known.verify(&[])?;
    assert!(is_green && ran.is_empty(), "{ran:?}: {said}");
    let package = known.0.root.join("node_modules/odd/index.js");
    fs::create_dir_all(package.parent().ok_or("no folder")?)?;
    fs::write(package, "module.exports = 1;\n")?;
    let (is_green, ran, said) = known.verify(&[])?;
    assert!(is_green, "{said}");
    assert!(ran.is_superset(&names(&ALL)), "{ran:?}: {said}");
    fs::write(&readme, "Another line.\n")?;
    let (_, ran, said) = known.verify(&[("CI", "true")])?;
    assert!(ran.is_superset(&names(&ALL)), "{ran:?}: {said}");
    Ok(())
}

#[test]
fn a_line_that_only_an_earlier_text_of_a_test_ran_counts_as_missed() -> Done {
    let known = Known::new("ran-missed", &[])?;
    let ran = known.after(true, TWO.0, "const more = 0;\n  return twice + more;")?;
    assert_eq!(ran, names(&["two"]));
    let test = "packages/shared/src/two.test.ts";
    known.edit_in(
        test,
        "expect(two(2)).toBe(4);",
        "expect(two.length).toBe(1);",
    )?;
    let (is_green, ran, said) = known.verify(&[])?;
    assert!(
        !is_green && said.contains("no test reaches this line"),
        "{said}"
    );
    assert_eq!(ran, names(&["two"]));
    Ok(())
}

#[test]
fn a_file_that_is_gone_runs_the_tests_that_used_it() -> Done {
    let user = "import { expect, test } from \"bun:test\";\nimport { left } from \"./left.ts\";\n\ntest(\"uses\", () => {\n  expect(left).toBe(1);\n});\n";
    let asker = "import { expect, test } from \"bun:test\";\nimport { existsSync } from \"node:fs\";\n\ntest(\"asks\", () => {\n  expect(existsSync(`${import.meta.dir}/left.ts`)).toBe(true);\n});\n";
    let files = [
        ("packages/shared/src/uses.test.ts", user),
        ("packages/shared/src/asks.test.ts", asker),
        ("packages/shared/src/left.ts", "export const left = 1;\n"),
        ("packages/shared/src/apart.ts", "export const apart = 1;\n"),
    ];
    for (name, ran) in [("left.ts", &["asks", "uses"][..]), ("apart.ts", &[])] {
        let known = Known::new(&format!("ran-gone-{}", name.replace('.', "-")), &files)?;
        fs::remove_file(known.0.root.join("packages/shared/src").join(name))?;
        let (_, found, said) = known.verify(&[])?;
        assert_eq!(found, names(ran), "{name}: {said}");
    }
    Ok(())
}

#[test]
fn a_new_file_runs_the_tests_that_looked_for_it() -> Done {
    let lister = "import { expect, test } from \"bun:test\";\nimport { existsSync, readdirSync } from \"node:fs\";\n\ntest(\"looks\", () => {\n  expect(readdirSync(`${import.meta.dir}/kept`)).toHaveLength(1);\n  expect(existsSync(`${import.meta.dir}/late.ts`)).toBe(false);\n  expect([...new Bun.Glob(\"*.ts\").scanSync(`${import.meta.dir}/found`)]).toHaveLength(1);\n});\n";
    let files = [
        ("packages/shared/src/looks.test.ts", lister),
        (
            "packages/shared/src/kept/first.ts",
            "export const first = 1;\n",
        ),
        (
            "packages/shared/src/found/first.ts",
            "export const first = 1;\n",
        ),
    ];
    for (name, ran) in [
        ("late.ts", &["looks"][..]),
        ("kept/second.ts", &["looks"]),
        ("found/second.ts", &["looks"]),
        ("found/deep/third.ts", &["looks"]),
        ("kept/deep/third.ts", &["looks"]),
        ("apart.ts", &[]),
    ] {
        let known = Known::new(
            &format!("ran-new-{}", name.replace(['/', '.'], "-")),
            &files,
        )?;
        let file = known.0.root.join("packages/shared/src").join(name);
        fs::create_dir_all(file.parent().ok_or("no folder")?)?;
        fs::write(file, "export const late = 1;\n")?;
        let (_, found, said) = known.verify(&[])?;
        assert_eq!(found, names(ran), "{name}: {said}");
    }
    Ok(())
}

fn one_test(name: &str, imports: &str, body: &str) -> String {
    format!(
        "import {{ expect, test }} from \"bun:test\";\n{imports}\n\ntest(\"{name}\", async () => {{\n  {body}\n}});\n"
    )
}

#[test]
fn an_edit_that_changes_what_loads_or_where_code_stands_runs_the_tests_that_see_it() -> Done {
    let setup = "Reflect.set(globalThis, \"isSet\", true);\n\nexport type Kind = { a: number };\n\nexport const mode = (kind: Kind): number => kind.a;\n";
    let drops = "import { type Kind, mode } from \"./setup\";\n\nexport const other = (kind: Kind): number => mode(kind);\n\nexport const plain = (): boolean => Reflect.get(globalThis, \"isSet\") === true;\n";
    let (with, without) = drops
        .split_once("\n\nexport const plain")
        .ok_or("no such code")?;
    assert!(!without.is_empty());
    let types = with
        .replace("Kind, mode }", "Kind }")
        .replace("mode(kind)", "kind.a");
    let plain = one_test(
        "plain",
        "import { plain } from \"./drops\";",
        "expect(plain()).toBe(true);",
    );
    let other = one_test(
        "other",
        "import { other } from \"./drops\";",
        "expect(other({ a: 1 })).toBe(1);",
    );
    let fails = one_test(
        "fails",
        "",
        "await expect(import(\"./bad\")).rejects.toThrow(\"no key\");",
    );
    let bad = "const isReady = false;\nif (!isReady) throw new Error(\"no key\");\n\nexport const ready = isReady;\n";
    let cached = one_test(
        "cached",
        "import { two } from \"./parts\";",
        "expect(two(3)).toBe(6);\n  delete require.cache[require.resolve(\"./parts\")];",
    );
    let fetched = one_test(
        "fetched",
        "",
        "const said = await fetch(new URL(\"./parts.ts\", import.meta.url));\n  expect(await said.text()).toContain(\"return twice;\");",
    );
    let made = one_test(
        "made",
        "import { made } from \"./macro\" with { type: \"macro\" };",
        "expect(await made()).toBe(7);",
    );
    let traced = one_test(
        "traced",
        "import { where } from \"./line\";",
        "expect(where()).toContain(\"line.ts:6\");",
    );
    let line = "export const idle = (): number => {\n  return 1;\n};\n\nexport const where = (): string =>\n  String(new Error(\"here\").stack);\n";
    hold(&[
        Case {
            name: "drops",
            files: &[
                ("packages/shared/src/setup.ts", setup),
                ("packages/shared/src/drops.ts", drops),
                ("packages/shared/src/plain.test.ts", &plain),
                ("packages/shared/src/other.test.ts", &other),
            ],
            file: "packages/shared/src/drops.ts",
            edit: (with, &types),
            is_green: false,
            ran: &["other", "plain"],
        },
        Case {
            name: "fails",
            files: &[
                ("packages/shared/src/bad.ts", bad),
                ("packages/shared/src/fails.test.ts", &fails),
            ],
            file: "packages/shared/src/bad.ts",
            edit: ("isReady = false", "isReady = true"),
            is_green: false,
            ran: &["fails"],
        },
        Case {
            name: "cached",
            files: &[("packages/shared/src/cached.test.ts", &cached)],
            file: PARTS,
            edit: ("a + a;", "a * a;"),
            is_green: false,
            ran: &["cached", "two"],
        },
        Case {
            name: "fetched",
            files: &[("packages/shared/src/fetched.test.ts", &fetched)],
            file: PARTS,
            edit: TWO,
            is_green: false,
            ran: &["fetched", "two"],
        },
        Case {
            name: "macro",
            files: &[
                ("packages/shared/src/made.test.ts", &made),
                (
                    "packages/shared/src/macro.ts",
                    "import { helped } from \"./helper\";\n\nexport const made = (): number => helped();\n",
                ),
                (
                    "packages/shared/src/helper.ts",
                    "export const helped = (): number => 7;\n",
                ),
            ],
            file: "packages/shared/src/helper.ts",
            edit: ("7", "8"),
            is_green: false,
            ran: &["made"],
        },
        Case {
            name: "line",
            files: &[
                ("packages/shared/src/traced.test.ts", &traced),
                ("packages/shared/src/line.ts", line),
            ],
            file: "packages/shared/src/line.ts",
            edit: ("  return 1;", "  // One.\n  return 1;"),
            is_green: false,
            ran: &["traced"],
        },
    ])
}

#[test]
fn a_file_that_comes_or_goes_runs_the_tests_that_asked_for_it_by_name() -> Done {
    let found = one_test(
        "found",
        "",
        "expect(require.resolve(\"./left.ts\")).toContain(\"left\");",
    );
    let real = one_test(
        "real",
        "import { realpathSync } from \"node:fs\";",
        "expect(realpathSync.native(`${import.meta.dir}/left.ts`)).toContain(\"left\");",
    );
    let extra = one_test(
        "extra",
        "\nconst name = [\"./ex\", \"tra\"].join(\"\");",
        "const said = await import(name).then(() => \"some\", () => \"none\");\n  expect(said).toBe(\"none\");",
    );
    let files = [
        ("packages/shared/src/found.test.ts", found.as_str()),
        ("packages/shared/src/real.test.ts", &real),
        ("packages/shared/src/extra.test.ts", &extra),
        ("packages/shared/src/left.ts", "export const left = 1;\n"),
    ];
    let known = Known::new("ran-asked-gone", &files)?;
    fs::remove_file(known.0.root.join("packages/shared/src/left.ts"))?;
    let (is_green, found, said) = known.verify(&[])?;
    assert!(!is_green, "{said}");
    assert!(
        found.is_superset(&names(&["found", "real"])),
        "{found:?}: {said}"
    );
    let known = Known::new("ran-asked-new", &files)?;
    fs::write(
        known.0.root.join("packages/shared/src/extra.ts"),
        "export {};\n",
    )?;
    let (is_green, found, said) = known.verify(&[])?;
    assert!(!is_green, "{said}");
    assert_eq!(found, names(&["extra"]), "{said}");
    Ok(())
}

#[test]
fn a_test_that_did_not_load_has_no_record() -> Done {
    let dep = ("packages/shared/src/dep.js", "export const a = () => 1;\n");
    let lib = "import { a } from \"./dep\";\n\nexport const used = () => a();\n\nexport const idle = () => 1;\n";
    let used = one_test(
        "used",
        "import { used } from \"./lib\";",
        "expect(used()).toBe(1);",
    );
    let files = [
        dep,
        ("packages/shared/src/lib.js", lib),
        ("packages/shared/src/used.test.ts", &used),
    ];
    let known = Known::new("ran-not-loaded", &files)?;
    let file = "packages/shared/src/lib.js";
    known.edit_in(file, "{ a }", "{ a, gone }")?;
    known.edit_in(file, "=> 1", "=> gone()")?;
    for _ in 0..2 {
        let (is_green, ran, said) = known.verify(&[])?;
        assert!(!is_green, "{said}");
        assert_eq!(ran, names(&["used"]), "{said}");
    }
    Ok(())
}

#[test]
fn a_file_seen_by_another_name_or_only_when_it_fails_runs_its_test() -> Done {
    let keys = one_test(
        "keys",
        "import * as all from \"./lib\";",
        "expect(Object.keys(all)).toHaveLength(1);",
    );
    let shown = one_test(
        "shown",
        "import { where } from \"./line\";",
        "expect(Bun.inspect(where())).toContain(\"line.ts:6\");",
    );
    let line = "export const idle = (): number => {\n  return 1;\n};\n\nexport const where = (): Error =>\n  new Error(\"here\");\n";
    let threw = one_test(
        "threw",
        "",
        "await expect(import(\"./mid\")).rejects.toThrow(\"no key\");\n  for (let i = 0; i < 5; i++) {\n    await Bun.sleep(1);\n    Bun.gc(true);\n  }",
    );
    let bad = "const isReady = false;\nif (!isReady) throw new Error(\"no key\");\n\nexport const ready = isReady;\n";
    let tag = "import { h } from \"./setup\";\n\nexport const other = (): unknown => <a />;\n\nexport const plain = (): boolean => Reflect.get(globalThis, \"isSet\") === true;\n";
    let plain = one_test(
        "plain",
        "import { plain } from \"./drops\";",
        "expect(plain()).toBe(true);",
    );
    hold(&[
        Case {
            name: "keys",
            files: &[
                ("packages/shared/src/lib/index.ts", "export const x = 1;\n"),
                ("packages/shared/src/keys.test.ts", &keys),
            ],
            file: "packages/shared/src/lib/index.ts",
            edit: ("x = 1;\n", "x = 1;\n\nexport const y = (): number => 2;\n"),
            is_green: false,
            ran: &["keys"],
        },
        Case {
            name: "shown",
            files: &[
                ("packages/shared/src/line.ts", line),
                ("packages/shared/src/shown.test.ts", &shown),
            ],
            file: "packages/shared/src/line.ts",
            edit: ("  return 1;", "  // One.\n  return 1;"),
            is_green: false,
            ran: &["shown"],
        },
        Case {
            name: "threw",
            files: &[
                ("packages/shared/src/bad.ts", bad),
                (
                    "packages/shared/src/mid.ts",
                    "import { ready } from \"./bad\";\n\nexport const mid = ready;\n",
                ),
                ("packages/shared/src/threw.test.ts", &threw),
            ],
            file: "packages/shared/src/bad.ts",
            edit: ("isReady = false", "isReady = true"),
            is_green: false,
            ran: &["threw"],
        },
        Case {
            name: "tag",
            files: &[
                (
                    "tsconfig.json",
                    "{ \"compilerOptions\": { \"jsx\": \"react\", \"jsxFactory\": \"h\" } }\n",
                ),
                (
                    "packages/shared/tsconfig.json",
                    "{ \"extends\": \"../../tsconfig.base.json\", \"compilerOptions\": { \"jsx\": \"react\", \"jsxFactory\": \"h\" }, \"include\": [\"src\"] }\n",
                ),
                (
                    "packages/shared/src/setup.ts",
                    "Reflect.set(globalThis, \"isSet\", true);\n\nexport const h = (name: string): string => name;\n",
                ),
                ("packages/shared/src/drops.tsx", tag),
                ("packages/shared/src/plain.test.ts", &plain),
            ],
            file: "packages/shared/src/drops.tsx",
            edit: ("<a />", "\"a\""),
            is_green: false,
            ran: &["plain"],
        },
    ])
}

#[test]
fn a_new_file_that_takes_the_place_of_another_runs_the_tests_that_name_it() -> Done {
    let taken = one_test(
        "taken",
        "import { value } from \"./mid\";",
        "expect(value).toBe(1);",
    );
    let above = one_test(
        "above",
        "",
        "const said = await import(\"..\").then(() => \"some\", () => \"none\");\n  expect(said).toBe(\"none\");",
    );
    let paths = [
        (
            "packages/shared/tsconfig.json",
            "{ \"extends\": \"../../tsconfig.base.json\", \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/over/*\", \"./src/*\"] } }, \"include\": [\"src\"] }\n",
        ),
        ("packages/shared/src/left.ts", "export const value = 1;\n"),
        (
            "packages/shared/src/mid.ts",
            "export { value } from \"@/left\";\n",
        ),
        ("packages/shared/src/taken.test.ts", taken.as_str()),
    ];
    let above = [(
        "packages/shared/src/nest/deep/above.test.ts",
        above.as_str(),
    )];
    for (files, file, ran) in [
        (&paths[..], "over/left.ts", "taken"),
        (&above, "nest/index.ts", "above"),
    ] {
        let known = Known::new(&format!("ran-place-{ran}"), files)?;
        let file = known.0.root.join("packages/shared/src").join(file);
        fs::create_dir_all(file.parent().ok_or("no folder")?)?;
        fs::write(file, "export const value = 2;\n")?;
        let (is_green, found, said) = known.verify(&[])?;
        assert!(!is_green, "{said}");
        assert_eq!(found, names(&[ran]), "{said}");
    }
    Ok(())
}

#[test]
fn what_a_failed_load_or_a_quoted_function_hides_runs_its_test() -> Done {
    let paths = (
        "packages/shared/tsconfig.json",
        "{ \"extends\": \"../../tsconfig.base.json\", \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"] } }, \"include\": [\"src\"] }\n",
    );
    let bad = "if (Reflect.get(globalThis, \"key\") === undefined) throw new Error(\"no key\");\n\nexport const ready = 1;\n";
    let mid = "import { ready } from \"./bad\";\n\nexport const mid = ready;\n";
    let threw = |name: &str| {
        one_test(
            "threw",
            "const name = \"mid.ts\";\n\ntest(\"works\", () => {\n  expect(name).toHaveLength(6);\n});",
            &format!("await expect(import({name})).rejects.toThrow(\"no key\");"),
        )
    };
    let alias = threw("\"@/lost/mid\"");
    let started = threw("`./lost/${name}`");
    let any = threw("[\"./lost\", name].join(\"/\")");
    let quoted = one_test(
        "quoted",
        "import { show } from \"./show\";\nimport { two } from \"./parts\";",
        "expect(show(two)).toContain(\"twice\");",
    );
    let show = "export const show = (made: (a: number) => number): string => `<script>(${made})()</script>`;\n";
    let worker = one_test(
        "worker",
        "\nconst { Worker: Thread } = globalThis;",
        "const one = new Thread(new URL(\"./work.ts\", import.meta.url).href);\n  const said = await new Promise((done) => {\n    one.onmessage = (event) => done(event.data);\n  });\n  expect(said).toBe(4);",
    );
    let lost = |name, test| Case {
        name,
        files: test,
        file: "packages/shared/src/lost/bad.ts",
        edit: ("throw new Error(\"no key\")", "void 0"),
        is_green: false,
        ran: &["threw"],
    };
    let bad = ("packages/shared/src/lost/bad.ts", bad);
    let mid = ("packages/shared/src/lost/mid.ts", mid);
    let test = "packages/shared/src/threw.test.ts";
    hold(&[
        lost("lost-alias", &[paths, bad, mid, (test, &alias)]),
        lost("lost-start", &[bad, mid, (test, &started)]),
        lost("lost-any", &[bad, mid, (test, &any)]),
        Case {
            name: "quoted",
            files: &[
                ("packages/shared/src/show.ts", show),
                ("packages/shared/src/quoted.test.ts", &quoted),
            ],
            file: PARTS,
            edit: ("const twice = a + a;\n  return twice;", "return a + a;"),
            is_green: false,
            ran: &["quoted", "two"],
        },
        Case {
            name: "worker",
            files: &[
                (
                    "packages/shared/src/work.ts",
                    "import { two } from \"./parts\";\n\npostMessage(two(2));\n",
                ),
                ("packages/shared/src/worker.test.ts", &worker),
            ],
            file: PARTS,
            edit: ("a + a;", "a * a;"),
            is_green: true,
            ran: &["two", "worker"],
        },
    ])
}

#[test]
fn a_stale_test_that_can_leave_the_edited_file_out_proves_no_load_of_it() -> Done {
    let lib = "import { a } from \"./dep\";\n\nexport const used = () => a();\n\nexport const idle = () => 1;\n";
    let of = |name: &str| {
        one_test(
            name,
            &format!("import {{ {name} }} from \"./lib\";"),
            &format!("expect({name}()).toBe(1);"),
        )
    };
    let (used, idle) = (of("used"), of("idle").replace("./lib", "./help"));
    let known = Known::new(
        "ran-stale-drops",
        &[
            ("packages/shared/src/dep.js", "export const a = () => 1;\n"),
            ("packages/shared/src/lib.js", lib),
            (
                "packages/shared/src/help.js",
                "export { idle } from \"./lib\";\n",
            ),
            ("packages/shared/src/used.test.ts", &used),
            ("packages/shared/src/idle.test.ts", &idle),
        ],
    )?;
    let file = "packages/shared/src/lib.js";
    known.edit_in(file, "{ a }", "{ a, gone }")?;
    known.edit_in(file, "=> 1", "=> gone()")?;
    let help = "packages/shared/src/help.js";
    known.edit_in(
        help,
        "export { idle } from \"./lib\";",
        "export const idle = () => 1;",
    )?;
    let (is_green, ran, said) = known.verify(&[])?;
    assert!(!is_green, "{said}");
    assert_eq!(ran, names(&["idle", "used"]), "{said}");
    Ok(())
}

#[test]
fn a_run_that_fails_for_no_named_test_leaves_no_record() -> Done {
    let ends = one_test(
        "ends",
        "import { two } from \"./parts\";",
        "if (two(1) === 3) process.exitCode = 1;\n  expect(two(1)).toBeDefined();",
    );
    let files = [("packages/shared/src/ends.test.ts", ends.as_str())];
    let known = Known::new("ran-ends", &files)?;
    fs::remove_file(known.0.root.join("packages/shared/src/two.test.ts"))?;
    let _ = known.verify(&[])?;
    known.edit("a + a", "a * 3")?;
    for _ in 0..2 {
        let (is_green, ran, said) = known.verify(&[])?;
        assert!(!is_green, "{said}");
        assert!(ran.is_superset(&names(&["ends"])), "{ran:?}: {said}");
    }
    Ok(())
}

/// Another checkout of the same repository, with its packages, on the commit of the first one.
fn beside(known: &Known, name: &str) -> Result<Known, Box<dyn Error>> {
    let first = &known.0;
    let top = first.root.parent().ok_or("no folder")?;
    let root = top.join(name);
    let path = root.to_str().ok_or("no text")?;
    git(&first.root, &["worktree", "add", "-q", "--detach", path])?;
    // The packages are not in Git, and each checkout installs its own.
    copy_packages(&first.root, &root)?;
    Ok(Known(Repo {
        records: top.join(format!("{name}-records")),
        xdg: first.xdg.clone(),
        base: first.base.clone(),
        root,
    }))
}

fn copy_packages(from: &Path, to: &Path) -> Done {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_name() == "node_modules" {
            ws::copy_tree(&entry.path(), &target, true)?;
        } else if entry.file_type()?.is_dir() && target.is_dir() {
            copy_packages(&entry.path(), &target)?;
        }
    }
    Ok(())
}

#[test]
fn a_new_checkout_takes_over_what_the_last_one_ran() -> Done {
    let known = Known::new("ran-beside", &[])?;
    let new = beside(&known, "new")?;
    // Any test can depend on such a file, so it is the same in both.
    fs::write(new.0.root.join("notes.txt"), "One note.\n")?;
    let ran = new.after(true, TWO.0, TWO.1)?;
    assert_eq!(ran, names(&["two"]));
    // The first one goes on with its own records.
    let ran = known.after(true, "return a + start;", "return start + a;")?;
    assert_eq!(ran, names(&["one"]));
    Ok(())
}

#[test]
fn a_new_checkout_with_another_package_or_a_red_test_takes_over_nothing_of_them() -> Done {
    let known = Known::new("ran-beside-other", &[])?;
    known.after(false, "return twice;", "return twice + 1;")?;
    let new = beside(&known, "red")?;
    // The red test has no record, and the text that its file has here is another one than there.
    let ran = new.after(true, "return a + start;", "return start + a;")?;
    assert!(ran.is_superset(&names(&["one", "two"])), "{ran:?}");
    let other = beside(&known, "other")?;
    fs::create_dir_all(other.0.root.join("node_modules/another"))?;
    fs::write(
        other.0.root.join("node_modules/another/package.json"),
        "{\"name\":\"another\",\"version\":\"1.0.0\"}\n",
    )?;
    fs::write(other.0.root.join("notes.txt"), "One note.\n")?;
    let (is_green, ran, said) = other.verify(&[])?;
    assert!(is_green, "{said}");
    assert!(ran.is_superset(&names(&ALL)), "{ran:?}: {said}");
    Ok(())
}

#[test]
fn a_result_that_names_its_checkout_stays_there() -> Done {
    let place = "import { expect, test } from \"bun:test\";\n\ntest(`in ${process.cwd()}`, () => {\n  expect(1).toBe(1);\n});\n";
    let file = "packages/shared/src/place.test.ts";
    let known = Known::new("ran-beside-place", &[(file, place)])?;
    let new = beside(&known, "new")?;
    // Each test can depend on such a file, so only a record keeps one from running.
    fs::write(new.0.root.join("notes.txt"), "One note.\n")?;
    let (is_green, ran, said) = new.verify(&[])?;
    assert!(is_green, "{said}");
    assert_eq!(ran, names(&["place"]), "{said}");
    Ok(())
}

#[test]
fn a_test_that_can_tell_its_checkout_from_another_runs_in_each() -> Done {
    let kind = one_test(
        "kind",
        "import { statSync } from \"node:fs\";",
        "expect(statSync(`${import.meta.dir}/../../../.git`).isDirectory()).toBe(true);",
    );
    let head = one_test(
        "head",
        "import { existsSync } from \"node:fs\";",
        "expect(existsSync(`${import.meta.dir}/../../../.git/HEAD`)).toBe(true);",
    );
    let started = one_test(
        "started",
        "",
        "expect(Bun.spawnSync([\"git\", \"-C\", import.meta.dir, \"branch\", \"--show-current\"]).stdout.toString().trim()).not.toBe(\"\");",
    );
    let shell = one_test(
        "shell",
        "",
        "expect((await Bun.$`git -C ${import.meta.dir} branch --show-current`.text()).trim()).not.toBe(\"\");",
    );
    let folder = one_test(
        "folder",
        "import { basename } from \"node:path\";",
        "expect(basename(process.cwd())).toBe(\"ws\");",
    );
    let list = one_test(
        "list",
        "import { readdirSync } from \"node:fs\";",
        "expect(readdirSync(`${import.meta.dir}/../../..`, { withFileTypes: true }).filter((one) => one.isDirectory()).map((one) => one.name)).toContain([\".\", \"git\"].join(\"\"));",
    );
    let walk = one_test(
        "walk",
        "import { readdirSync } from \"node:fs\";",
        "expect(readdirSync(`${import.meta.dir}/../../..`, { recursive: true })).toContain([\".\", \"git/HEAD\"].join(\"\"));",
    );
    let dot = one_test(
        "dot",
        "import { basename, resolve } from \"node:path\";",
        "expect(basename(resolve(\".\"))).toBe(\"ws\");",
    );
    let none = one_test(
        "none",
        "import { basename, resolve } from \"node:path\";",
        "expect(basename(resolve())).toBe(\"ws\");",
    );
    let page = one_test(
        "page",
        "import { basename } from \"node:path\";\nimport { pathToFileURL } from \"node:url\";",
        "expect(basename(pathToFileURL(\".\").pathname)).toBe(\"ws\");",
    );
    // A promise that ends says nothing about a folder.
    let waits = one_test(
        "waits",
        "",
        "expect(await new Promise<void>((resolve) => { resolve(); })).toBe(undefined);",
    );
    let tests = [
        ("dot", dot),
        ("folder", folder),
        ("head", head),
        ("kind", kind),
        ("list", list),
        ("none", none),
        ("page", page),
        ("shell", shell),
        ("started", started),
        ("walk", walk),
    ];
    let all: Vec<&str> = tests.iter().map(|(name, _)| *name).collect();
    let of = |name: &str| format!("packages/shared/src/{name}.test.ts");
    let mut files: Vec<_> = tests.iter().map(|(name, body)| (of(name), body)).collect();
    files.push((of("waits"), &waits));
    let files: Vec<_> = files
        .iter()
        .map(|(file, body)| (file.as_str(), body.as_str()))
        .collect();
    let known = Known::new("ran-beside-git", &files)?;
    // The same files on another base, so that no result of the whole job is there.
    let mut same = beside(&known, "same")?;
    same.0.base = git(&same.0.root, &["rev-parse", "HEAD~1"])?;
    fs::write(same.0.root.join("notes.txt"), "One note.\n")?;
    let (is_green, ran, said) = same.verify(&[])?;
    assert!(!is_green, "{said}");
    assert_eq!(ran, names(&all), "{said}");
    let edited = beside(&known, "edited")?;
    fs::write(edited.0.root.join("notes.txt"), "One note.\n")?;
    let ran = edited.after(false, TWO.0, TWO.1)?;
    assert_eq!(ran, names(&[&all[..], &["two"]].concat()));
    Ok(())
}
