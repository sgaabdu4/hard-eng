//! The questions about `await` in a loop and about React keys and copied state.

mod careful;

use super::{Lab, Tested, places_of};

const AWAIT: &str = "Can these calls run together, or does each need the one before?";
const REACT: &str = "Can the list change its order, or the prop change after the first render?";

const LOOP: &str = "export async function send(ids) {
  for (const id of ids) {
    await post(id);
  }
}
";

/// Each added file with the line that the brief names for this question.
fn asks(name: &str, question: &str, cases: &[(&str, &str, u32)]) -> Tested {
    for (number, some) in cases.chunks(5).enumerate() {
        let lab = Lab::new(&format!("{name}-{number}"), &[])?;
        let files: Vec<_> = some.iter().map(|(path, text, _)| (*path, *text)).collect();
        lab.commit(&files)?;
        let mut wanted: Vec<String> = some
            .iter()
            .map(|(path, _, line)| format!("{path}:{line}"))
            .collect();
        wanted.sort();
        let text = lab.brief()?.text;
        assert_eq!(places_of(&text, question), wanted, "{text}");
    }
    Ok(())
}

fn asks_neither(name: &str, files: &[(&str, &str)]) -> Tested {
    let lab = Lab::new(name, &[])?;
    lab.commit(files)?;
    let text = lab.brief()?.text;
    assert!(!text.contains(AWAIT), "{text}");
    assert!(!text.contains(REACT), "{text}");
    Ok(())
}

#[test]
fn an_await_directly_in_a_loop_is_asked_about() -> Tested {
    asks(
        "forms-await",
        AWAIT,
        &[
            ("src/a.ts", LOOP, 3),
            (
                "src/b.js",
                "async function f(n) {\n  for (let i = 0; i < n; i += 1) {\n    if (i) {\n      rows.push(await read(i));\n    }\n  }\n}\n",
                4,
            ),
            (
                "src/c.tsx",
                "async function f(all) {\n  while (all.length) {\n    const next = all.pop();\n    await save(next);\n  }\n}\n",
                4,
            ),
            (
                "src/d.mjs",
                "let page = 1;\ndo {\n  page = await load(page);\n} while (page);\n",
                3,
            ),
            (
                "src/e.ts",
                "for (const key in rows) await api.get<Row>(key);\n",
                1,
            ),
        ],
    )
}

#[test]
fn a_loop_that_waits_for_each_item_on_purpose_is_not_asked_about() -> Tested {
    asks_neither(
        "forms-await-free",
        &[
            (
                "src/stream.ts",
                "async function f(stream) {\n  for await (const part of stream) {\n    use(part);\n  }\n}\n",
            ),
            (
                "src/late.ts",
                "async function f(stream) {\n  for await (const part of stream) {\n    await use(part);\n  }\n}\n",
            ),
            (
                "src/poll.ts",
                "async function f() {\n  while (!(await ready())) {\n    await sleep(100);\n  }\n}\n",
            ),
            (
                "src/retry.js",
                "async function f() {\n  for (let n = 0; n < 3; n += 1) {\n    const out = await send();\n    if (out) return out;\n    await new Promise((done) => setTimeout(done, 500));\n  }\n}\n",
            ),
            (
                "src/inner.ts",
                "for (const id of ids) {\n  jobs.push(async () => await post(id));\n}\nawait Promise.all(jobs);\n",
            ),
            (
                "src/source.ts",
                "for (const id of await list()) use(id);\nawait Promise.all(ids.map(post));\n",
            ),
            ("tests/send.ts", LOOP),
            ("src/send.test.ts", LOOP),
            ("scripts/send.py", "for id in ids:\n    await post(id)\n"),
        ],
    )
}

#[test]
fn an_index_key_and_a_state_copied_from_a_prop_are_asked_about() -> Tested {
    asks(
        "forms-react",
        REACT,
        &[
            (
                "src/a.tsx",
                "export const List = ({ rows }) =>\n  rows.map((row, index) => (\n    <Row\n      key={index}\n      row={row}\n    />\n  ));\n",
                4,
            ),
            (
                "src/b.jsx",
                "export function List({ rows }) {\n  return rows.map(function (row, at) {\n    return <li key={at}>{row}</li>;\n  });\n}\n",
                3,
            ),
            (
                "src/c.tsx",
                "export function Edit(props: Props) {\n  const [name] = useState(props.name);\n  return <p>{name}</p>;\n}\n",
                2,
            ),
            (
                "src/d.tsx",
                "export function Edit({ user: { name }, rows = [] }: Props) {\n  const [all] = React.useState<Row[]>(rows);\n  return <p>{all}</p>;\n}\n",
                2,
            ),
            (
                "src/e.jsx",
                "export function Edit(props) {\n  const { value: shown } = props;\n  const [text] = useState(shown);\n  return <p>{text}</p>;\n}\n",
                3,
            ),
        ],
    )
}

#[test]
fn other_keys_and_states_are_not_asked_about() -> Tested {
    asks_neither(
        "forms-react-free",
        &[
            (
                "src/a.tsx",
                "export const List = ({ rows }) =>\n  rows.map((row, index) => <Row key={row.id} at={index} />);\n",
            ),
            (
                "src/b.tsx",
                "export const List = ({ rows }) =>\n  rows.map((index) => <Row key={index} />);\nexport const Grid = () => Array.from(cells, (_, index) => <Cell key={index} />);\n",
            ),
            (
                "src/c.tsx",
                "export function Edit({ initialName, defaultOpen }) {\n  const [a] = useState(initialName);\n  const [b] = useState(defaultOpen);\n  return null;\n}\nexport function Other(props) {\n  const [a] = useState(props.initialName);\n  const [b] = useState(\"\");\n  return null;\n}\n",
            ),
            (
                "src/d.tsx",
                "const start = 1;\nexport function Edit({ rows }) {\n  const [a] = useState(start);\n  const count = rows.length;\n  const [b] = useState(count);\n  return null;\n}\nexport function Other(rows) {\n  const [a] = useState(rows);\n  return null;\n}\n",
            ),
            (
                "src/e.test.tsx",
                "export const List = ({ rows }) => rows.map((row, index) => <Row key={index} />);\n",
            ),
        ],
    )
}

#[test]
fn a_form_on_an_old_line_is_not_asked_about() -> Tested {
    let lab = Lab::new("forms-old", &[("src/send.ts", LOOP)])?;
    lab.commit(&[("src/send.ts", &format!("// first\n{LOOP}"))])?;
    let text = lab.brief()?.text;
    assert!(!text.contains(AWAIT), "{text}");
    lab.commit(&[("src/send.ts", &LOOP.replace("post(id)", "put(id)"))])?;
    assert_eq!(places_of(&lab.brief()?.text, AWAIT), ["src/send.ts:3"]);
    Ok(())
}

#[test]
fn five_places_of_each_question_are_named_and_the_rest_is_counted() -> Tested {
    let lab = Lab::new("forms-many", &[])?;
    let loops: String = (0..7)
        .map(|at| LOOP.replace("send", &format!("send{at}")))
        .collect();
    let lists = "export const L = (rows) => rows.map((row, i) => <Row key={i} />);\n".repeat(6);
    lab.commit(&[("src/many.ts", &loops), ("src/many.tsx", &lists)])?;
    let text = lab.brief()?.text;
    let five: Vec<String> = [3, 8, 13, 18, 23]
        .iter()
        .map(|line| format!("src/many.ts:{line}"))
        .chain(["and 2 more".to_owned()])
        .collect();
    assert_eq!(places_of(&text, AWAIT), five, "{text}");
    let five: Vec<String> = (1..6)
        .map(|line| format!("src/many.tsx:{line}"))
        .chain(["and 1 more".to_owned()])
        .collect();
    assert_eq!(places_of(&text, REACT), five, "{text}");
    Ok(())
}
