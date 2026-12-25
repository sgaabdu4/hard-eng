use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::ws::{Repo, ready, single_entry, text};

type Fine = Result<(), Box<dyn Error>>;

/// A file with correct code and its twin with the fault, and the lines of the twin that the rule names.
struct Case {
    rule: &'static str,
    end: &'static str,
    good: &'static str,
    bad: &'static str,
    lines: &'static [u32],
}

const CASES: [Case; 10] = [
    Case {
        rule: "button-has-type",
        end: "tsx",
        good: r#"export function Plain({ type = "button", ...props }: Props) {
  return <button type={type} {...props} />;
}
export const Named = ({ type: kind = "submit" }: Props) => <button type={kind}>é</button>;
export function Late(props: Props) {
  const { type = "reset" } = props;
  return [1].map((one) => <button key={one} type={type} />);
}
export function Turns({ type = "button" }: Props) {
  for (let n = 0; n < 2; n++) rows.push(<button type={type} />);
  return rows;
}
export function Either({ type, isLast }: Props) {
  return <button type={isLast ? "submit" : (type ?? "button")} />;
}
"#,
        bad: r#"export const Bare = () => <button onClick={open}>é</button>;
export const Open = ({ type }: Props) => <button type={type} />;
export const Wrong = ({ type = "knob" }: Props) => <button type={type} />;
export const Loose = ({ type = "button", kind }: Props) => <button type={kind ?? type.name} />;
export function Hidden({ type = "button" }: Props) {
  return [type].map((type) => <button key={type} type={type} />);
}
export function Moved() {
  let type = "button";
  type = "knob";
  return <button type={type} />;
}
export function Loop({ type = "button" }: Props) {
  for (const type of all) out.push(<button type={type} />);
  return type;
}
export function Arm({ type = "button" }: Props) {
  switch (kind) {
    case 1: const type = "knob"; return <button type={type} />;
  }
}
export function Again({ type = "button" }: Props) {
  type = "knob";
  return <button type={type} />;
}
export function Circle() { const type = type; return <button type={type} />; }
"#,
        lines: &[1, 2, 3, 4, 6, 11, 14, 19, 24, 26],
    },
    Case {
        rule: "no-invalid-void-type",
        end: "ts",
        good: "export const gate = Promise.withResolvers<void>();\nexport const sent = useSend<string, void>();\n",
        bad: "export let nothing: void;\nexport const some = useSend<string | void>();\nexport const list = (one: void): number => 1;\n",
        lines: &[1, 2, 3],
    },
    Case {
        rule: "consistent-type-imports",
        end: "ts",
        good: "export type Lib = typeof import(\"./index\");\n",
        bad: "import { Metadata } from \"./meta\";\n\nexport const page: Metadata = { title: \"a\" };\n",
        lines: &[1],
    },
    Case {
        rule: "no-empty-object-type",
        end: "ts",
        good: "declare module \"bun:test\" {\n  interface Matchers<T> extends Extra<T, void> {}\n}\n",
        bad: "export interface Nothing {}\nexport const any: {} = 1;\n",
        lines: &[1, 2],
    },
    Case {
        rule: "no-empty-interface",
        end: "ts",
        good: "export interface Admin extends User {}\n",
        bad: "",
        lines: &[],
    },
    Case {
        rule: "interactive-supports-focus",
        end: "tsx",
        good: r#"export const Tabs = ({ move, all, children }: Props) => (
  <main>
    <div role="tablist" aria-label="é" onKeyDown={move}>
      {all.map((one) => (
        <button key={one} type="button" role="tab" aria-selected>
          {one}
        </button>
      ))}
    </div>
    <div role="tablist" onKeyDown={move}>
      <span role="tab" tabIndex={-1} />
    </div>
    <div role="menu" onKeyDown={move}>
      <Item />
    </div>
    <div role="radiogroup" onKeyDown={move}>
      <input type="radio" />
    </div>
    <div role="listbox" onKeyDown={move}>
      {children}
    </div>
    <div role="menu" onKeyDown={move}>
      <div>{children && (children ?? all)}</div>
    </div>
    <div role="listbox" onKeyDown={move}>
      {all.map((one) => <div key={one}>{renderOne(one)}</div>)}
    </div>
    <div role="menu" onKeyDown={move}>
      {all.map((one) => <li key={one}>{all.map(renderOne)}</li>)}
    </div>
    <div role="menu" onKeyDown={move}>
      <div onClick={move}>{children}</div>
    </div>
    <div role="menu" onKeyDown={move}>
      <div onClick={move}>{on && children}</div>
    </div>
    <div role="menu" onKeyDown={move}>
      <div onClick={move}>{on ? children : null}</div>
    </div>
    <div role="menu" onKeyDown={move}>
      <div onClick={move}>{children ?? all}</div>
    </div>
    <div role="menu" onKeyDown={move}>
      <div onClick={move}>{on && renderOne(move)}</div>
    </div>
    <div role="menu" onKeyDown={move}>
      <div onClick={move}>{renderOne?.(move)}</div>
    </div>
  </main>
);
"#,
        bad: r#"export const Tabs = ({ move }: Props) => (
  <main>
    <div role="tablist" onKeyDown={move}>
      <span role="tab">é</span>
    </div>
    <div role="tablist" onKeyDown={move}>
      <button type="button" role="tab" />
      <a role="tab">b</a>
    </div>
    <div role="menu" onKeyDown={move}>
      <p>nothing to choose</p>
    </div>
    <div role="button" onClick={move}>
      <button type="button" role="tab" />
    </div>
    <span role="tab" onClick={move} />
    <div role="menu" onKeyDown={move}><p onClick={move}>Copy</p> <b>Edit</b>{" "}</div>
    <div role="menu" onKeyDown={move}>{/* later */}</div>
    <div role="listbox" onClick={move}>{"plain"}</div>
    <div role="listbox" onClick={move}>{(42)}</div>
    <div role="listbox" onClick={move}>{`of ${move}`}</div>
    <div role="menu" onKeyDown={move}><p onClick={move}>{t("copy")}</p></div>
    <div role="menu" onKeyDown={move}><p onClick={move}>{label}</p></div>
    <div role="listbox" onKeyDown={move}>{items.map((i) => <li key={i.id}>{i.label}</li>)}</div>
    <div role="menu" onKeyDown={move}>{null}{true}{undefined}{"a" + b}{" " as string}</div>
    <div role="menu" onKeyDown={move}>{on ? "a" : "b"}</div>
    <div role="menu" onKeyDown={move}><p onClick={move}>{children ? label : null}</p></div>
  </main>
);
"#,
        lines: &[3, 6, 10, 13, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27],
    },
    Case {
        rule: "label-has-associated-control",
        end: "tsx",
        good: r#"export const Plan = ({ name }: Props) => (
  <form>
    <label>
      <ChoiceInput name="plan" type="radio" value={name} />
      <span>
        <span>
          <span>{name}</span>
        </span>
      </span>
    </label>
    <label>
      Mail <TextField type="email" />
    </label>
    <label>
      Light <Switch />
    </label>
  </form>
);
"#,
        bad: r#"export const Plan = () => (
  <form>
    <label>
      <ChoiceInput name="plan" />
      <span />
    </label>
    <label>
      <input type="radio" />
    </label>
    <label htmlFor="mail" />
    <label>Mail</label>
    <label>
      Mail <MailIcon />
    </label>
  </form>
);
"#,
        lines: &[3, 7, 10, 11, 12],
    },
    Case {
        rule: "jsx-no-target-blank",
        end: "tsx",
        good: r#"export const Outside = ({ href }: Props) => (
  <a
    href={href}
    title="é"
    target={href.startsWith("http") ? "_blank" : undefined}
    rel={href.startsWith("http") ? "noopener noreferrer" : undefined}
  >
    Open
  </a>
);
"#,
        bad: r#"export const Outside = ({ href }: Props) => (
  <p>
    <a href={href} target="_blank">é</a>
    <a href={href} target={href.startsWith("http") ? "_blank" : undefined}>b</a>
    <a href={href} target={href.startsWith("h") ? "_blank" : ""} rel={href.startsWith("x") ? "noopener" : ""}>c</a>
    <a href={href} target={href.startsWith("h") ? "_blank" : ""} rel={href.startsWith("h") ? "" : "noopener"}>d</a>
    <a href={href} target={href.startsWith("h") ? "_blank" : ""} rel={href.startsWith("h") ? "nofollow" : ""}>e</a>
  </p>
);
"#,
        lines: &[3, 4, 5, 6, 7],
    },
    Case {
        rule: "no-template-curly-in-string",
        end: "ts",
        good: "export const line = \"é: records-${{ runner.os }}-${{ github.sha }}\";\n",
        bad: "export const hello = \"é, ${name}\";\nexport const both = \"${{ runner.os }}-${name}\";\nexport const open = \"x ${{ a.b } y\";\nexport const two = \"${{name}, ${{x\";\n",
        lines: &[1, 2, 3, 4],
    },
    Case {
        rule: "no-explicit-any",
        end: "d.ts",
        good: "export type Text = string;\n",
        bad: "export type Any = any;\n",
        lines: &[1],
    },
];

#[test]
fn correct_code_has_no_finding_of_its_rule_and_the_twin_with_the_fault_has_each_one() -> Fine {
    let repo = ready("lint-alarms")?;
    let folder = "packages/app-one/src";
    for (number, case) in CASES.iter().enumerate() {
        for (kind, body) in [("good", case.good), ("bad", case.bad)] {
            let file = format!("{folder}/{kind}{number}.{}", case.end);
            fs::write(repo.root.join(file), body)?;
        }
    }
    let out = repo.run("check")?;
    let said = text(&[out.stdout, out.stderr].concat());
    let lines = |file: &str, rule: &str| -> BTreeSet<u32> {
        said.lines()
            .filter(|line| line.ends_with("(js-lint)") && line.contains(&format!("({rule})")))
            .filter_map(|line| line.strip_prefix(&format!("{file}:"))?.split(' ').next())
            .filter_map(|line| line.parse().ok())
            .collect()
    };
    let mut wrong = Vec::new();
    for (number, case) in CASES.iter().enumerate() {
        let of = |kind: &str| lines(&format!("{folder}/{kind}{number}.{}", case.end), case.rule);
        let (good, bad) = (of("good"), of("bad"));
        let wanted = case.lines.iter().copied().collect::<BTreeSet<_>>();
        if !good.is_empty() || bad != wanted {
            wrong.push(format!(
                "{}: correct code {good:?}, faults {bad:?}, not {wanted:?}",
                case.rule
            ));
        }
    }
    assert!(wrong.is_empty(), "{}\n{said}", wrong.join("\n"));
    let report = lint_report(&repo)?;
    assert!(
        report["left_out_findings"].as_u64().is_some_and(|n| n > 0),
        "{report}"
    );
    Ok(())
}

fn lint_report(repo: &Repo) -> Result<Value, Box<dyn Error>> {
    let tree = single_entry(&repo.records)?.ok_or("no records")?;
    Ok(serde_json::from_slice(&fs::read(
        tree.join("js-lint.evidence.json"),
    )?)?)
}

#[test]
fn correct_code_of_a_large_size_is_judged_in_a_time_that_grows_with_its_size() -> Fine {
    let repo = ready("lint-alarms-size")?;
    let folder = "packages/app-one/src";
    let buttons = |name: &str| format!("  <button type={{{name}}} />,\n").repeat(4000);
    let chain = "kind ?? ".repeat(20_000);
    let files = [
        (
            "bound.tsx",
            format!(
                "export const Bound = ({{ type = \"button\" }}: Props) => [\n{}];\n",
                buttons("type")
            ),
        ),
        (
            "open.tsx",
            format!("export const open = [\n{}];\n", buttons("x")),
        ),
        (
            "words.ts",
            format!(
                "export const words = [\n{}];\n",
                "  \"${name}\",\n".repeat(2500)
            ),
        ),
        (
            "chain.tsx",
            format!("export const Chain = () => <button type={{{chain}\"button\"}} />;\n"),
        ),
    ];
    for (name, body) in &files {
        fs::write(repo.root.join(format!("{folder}/{name}")), body)?;
    }
    let started = Instant::now();
    let out = repo.run("check")?;
    let taken = started.elapsed();
    assert!(taken < Duration::from_secs(150), "{taken:?}");
    assert!(out.status.code().is_some(), "{:?}", out.status);
    let report = lint_report(&repo)?;
    let count = |file: &str, code: &str| {
        report["diagnostics"].as_array().map_or(0, |all| {
            let is_here = |one: &&Value| {
                one["code"] == code
                    && one["filename"]
                        .as_str()
                        .is_some_and(|path| path.ends_with(file))
            };
            all.iter().filter(is_here).count()
        })
    };
    let button = "react(button-has-type)";
    assert_eq!(count("bound.tsx", button), 0);
    assert_eq!(count("open.tsx", button), 4000);
    assert_eq!(count("chain.tsx", button), 0);
    assert_eq!(
        count("words.ts", "eslint(no-template-curly-in-string)"),
        2500
    );
    println!("size: {taken:?}");
    Ok(())
}

#[test]
fn many_lines_with_exceptions_are_judged_in_a_time_that_grows_with_their_number() -> Fine {
    let repo = ready("own-exceptions-size")?;
    let skips = format!("const ctl = make();\n{}", "ctl.skip(\"a\");\n".repeat(2000));
    let each = |line: &str| -> String {
        (0..5000)
            .map(|n| line.replace('#', &n.to_string()))
            .collect()
    };
    let many_skips = each("export function run#() { const c# = make(); c#.skip(\"a\"); }\n");
    let many_races = String::from("import \"@playwright/test\";\n")
        + &each(
            "export async function run#(work) {\n  const late# = new Promise((r) => setTimeout(r, 5000));\n  await Promise.race([work, late#]);\n}\n",
        );
    let races = format!(
        "import \"@playwright/test\";\nconst limit = (ms) => new Promise((r) => setTimeout(r, ms));\n{}",
        "await Promise.race([work, limit(5000)]);\n".repeat(1000)
    );
    let spans = format!(
        "import {{ expect }} from \"bun:test\";\nconst began = Date.now();\n{}",
        "expect(Date.now() - began).toBeLessThan(5);\n".repeat(1000)
    );
    let steps = format!(
        "export const deep = \"auth.jwt(){}\";\n",
        " -> 'a'".repeat(10_000)
    );
    for (path, body) in [
        ("packages/shared/src/skips.test.ts", skips),
        ("packages/shared/src/many.test.ts", many_skips),
        ("scripts/e2e/many.mjs", many_races),
        ("scripts/e2e/races.mjs", races),
        ("packages/shared/src/spans.test.ts", spans),
        ("packages/shared/src/steps.ts", steps),
    ] {
        let path = repo.root.join(path);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        fs::write(path, body)?;
    }
    let started = Instant::now();
    let out = repo.run("check")?;
    let taken = started.elapsed();
    let said = text(&[out.stdout, out.stderr].concat());
    // With the square of the lines the first two files alone took 104 seconds. The risky-code job reads these files beside the rules.
    assert!(taken < Duration::from_secs(60), "{taken:?}\n{said}");
    assert!(!said.contains("(switch-offs-added)"), "{said}");
    assert!(!said.contains("fixed-waits-tests"), "{said}");
    println!("size: {taken:?}");
    Ok(())
}
