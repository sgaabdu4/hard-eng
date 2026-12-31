mod command;
mod scratch;
mod sealed;
mod support;

use scratch::scratch;
use sealed::own_git;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use support::write;

type Tested = Result<(), Box<dyn Error>>;

const START: &str = "Lines of this change shape a call to an AI model";
const NO_EVAL: &str = "no eval lists this file";

const CHAT: &str = "import OpenAI from \"openai\";

const client = new OpenAI();
export async function answer(question: string) {
  const reply = await client.chat.completions.create({
    model: \"m\",
    messages: [{ role: \"user\", content: question }],
  });
  return reply.choices[0]?.message.content ?? \"\";
}
";

struct Lab {
    root: PathBuf,
    top: PathBuf,
}

impl Lab {
    fn new(name: &str, files: &[(&str, &str)]) -> Result<Lab, Box<dyn Error>> {
        let top = scratch(name)?;
        let lab = Lab {
            root: top.join("project"),
            top,
        };
        fs::create_dir_all(&lab.root)?;
        lab.git(&["init", "-q", "-b", "main"])?;
        lab.commit(&[("base.txt", "one\n")])?;
        lab.commit(files)?;
        lab.git(&["switch", "-q", "-c", "work"])?;
        Ok(lab)
    }

    fn git(&self, args: &[&str]) -> Tested {
        let out = own_git(&self.root).args(args).output()?;
        assert!(out.status.success(), "{args:?} {out:?}");
        Ok(())
    }

    fn commit(&self, files: &[(&str, &str)]) -> Tested {
        for (path, text) in files {
            write(&self.root, path, text)?;
        }
        self.git(&["add", "-A"])?;
        self.git(&["commit", "-q", "--allow-empty", "-m", "change"])
    }

    fn brief(&self) -> Result<String, Box<dyn Error>> {
        self.review(&[])
    }

    fn review(&self, more: &[&str]) -> Result<String, Box<dyn Error>> {
        let out = command::program()?
            .args(["review", "--base", "main"])
            .args(more)
            .env("XDG_DATA_HOME", self.top.join("data"))
            .env("HOME", "/absent/home")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .current_dir(&self.root)
            .output()?;
        assert!(out.status.success(), "{out:?}");
        Ok(String::from_utf8(out.stdout)?)
    }

    /// The places that the brief names, none when it does not ask.
    fn places(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let brief = self.brief()?;
        let (own, _) = brief
            .split_once("\nChanged files:\n")
            .ok_or("no list of files")?;
        Ok(own.split_once(START).map_or(Vec::new(), |(_, rest)| {
            let lines = rest.lines().filter_map(|line| line.strip_prefix("  "));
            lines.map(str::to_owned).collect()
        }))
    }
}

fn asks_about(name: &str, cases: &[(&str, &str, u32, &str)]) -> Tested {
    let lab = Lab::new(name, &[])?;
    for (number, (path, text, line, call)) in cases.iter().enumerate() {
        lab.git(&["switch", "-q", "-C", &format!("case-{number}"), "main"])?;
        lab.commit(&[(path, text)])?;
        assert_eq!(
            lab.places()?,
            [format!("{path}:{line} ({call}), {NO_EVAL}")],
            "{text}"
        );
    }
    Ok(())
}

fn stays_silent(name: &str, cases: &[(&str, &str)]) -> Tested {
    let lab = Lab::new(name, &[])?;
    for (number, (path, text)) in cases.iter().enumerate() {
        lab.git(&["switch", "-q", "-C", &format!("case-{number}"), "main"])?;
        lab.commit(&[(path, text)])?;
        assert_eq!(lab.places()?, Vec::<String>::new(), "{path}: {text}");
    }
    Ok(())
}

#[test]
fn each_known_way_to_call_a_model_from_typescript_is_asked_about() -> Tested {
    asks_about(
        "model-ts",
        &[
            ("src/a.ts", CHAT, 5, "chat.completions.create"),
            (
                "src/b.ts",
                "import { generateText as run } from \"ai\";\nexport const a = () => run({ model, prompt });\n",
                2,
                "generateText",
            ),
            (
                "src/c.tsx",
                "import * as ai from 'ai';\nexport const a = () => ai.streamText<X>({ model });\n",
                2,
                "streamText",
            ),
            (
                "src/d.mjs",
                "const Anthropic = require(\"@anthropic-ai/sdk\");\nnew Anthropic().messages.create({ model: \"m\" });\n",
                2,
                "messages.create",
            ),
            (
                "supabase/functions/f/index.ts",
                "import { GoogleGenAI } from \"npm:@google/genai@3.12.0\";\nawait ai?.models!\n  .generateContent({ model });\n",
                3,
                "models.generateContent",
            ),
            (
                "src/e.ts",
                "import OpenAI from \"https://esm.sh/openai@7.82.0?target=deno\";\nawait client.responses.create({ model });\n",
                2,
                "responses.create",
            ),
            (
                "src/f.ts",
                "import { client } from \"./client\";\nexport const a = () => client.responses.create({ model: \"m\", input });\n",
                2,
                "responses.create",
            ),
        ],
    )
}

#[test]
fn each_known_way_to_call_a_model_from_python_and_dart_is_asked_about() -> Tested {
    asks_about(
        "model-py-dart",
        &[
            (
                "app/a.py",
                "from openai import OpenAI\n\nclient = OpenAI()\n\n\ndef answer(text):\n    return client.responses.create(model=\"m\", input=text)\n",
                7,
                "responses.create",
            ),
            (
                "app/b.py",
                "import anthropic as a\n\nreply = a.Anthropic().messages.create(model=\"m\")\n",
                3,
                "messages.create",
            ),
            (
                "app/c.py",
                "from google import genai\n\nreply = client.models.generate_content(model=\"m\")\n",
                3,
                "models.generate_content",
            ),
            (
                "app/d.py",
                "from litellm import completion\n\nreply = completion(model=\"m\")\n",
                3,
                "completion",
            ),
            (
                "lib/a.dart",
                "import 'package:firebase_ai/firebase_ai.dart';\n\nFuture<String?> answer(GenerativeModel model, String text) async {\n  final reply = await model.generateContent([Content.text(text)]);\n  return reply.text;\n}\n",
                4,
                "generateContent",
            ),
        ],
    )
}

#[test]
fn a_call_through_an_own_client_with_only_the_type_of_the_kit_is_asked_about() -> Tested {
    asks_about(
        "model-type",
        &[(
            "src/read.ts",
            "import type Anthropic from \"@anthropic-ai/sdk\";\nimport { clientOf } from \"./client\";\nexport const read = (request: Anthropic.MessageCreateParams) =>\n  clientOf(key).messages.create({ ...request, max_tokens: 9 });\n",
            4,
            "messages.create",
        )],
    )
}

#[test]
fn a_request_to_the_address_of_a_model_is_asked_about_without_a_kit() -> Tested {
    asks_about(
        "model-address",
        &[
            (
                "src/a.ts",
                "export async function ask(input: string) {\n  const reply = await fetch(\"https://api.openai.com/v1/responses\", {\n    method: \"POST\",\n    body: JSON.stringify({ model: \"m\", input }),\n  });\n  return reply.json();\n}\n",
                2,
                "model address",
            ),
            (
                "src/b.ts",
                "const key = 1;\nawait fetch(`https://generativelanguage.googleapis.com/v1beta/models/${model}:generateContent`, { body });\n",
                2,
                "model address",
            ),
            (
                "app/a.py",
                "import httpx\n\n\nasync def ask(base, text):\n    async with httpx.AsyncClient() as client:\n        return await client.post(\n            f\"{base}/chat/completions\",\n            json={\"model\": \"m\", \"messages\": text},\n        )\n",
                6,
                "model address",
            ),
            (
                "lib/a.dart",
                "final other = Uri.https('api.example.com', '/v1/items');\nfinal chat = Uri.https('router.huggingface.co', '/v1/chat/completions');\n",
                2,
                "model address",
            ),
        ],
    )
}

#[test]
fn a_changed_line_of_the_body_of_such_a_request_counts() -> Tested {
    let file = "export const ask = (input: string) =>\n  fetch(\"https://api.anthropic.com/v1/messages\", {\n    body: JSON.stringify({ model: \"m\", input }),\n  });\nexport const other = 1;\n";
    let lab = Lab::new("model-address-body", &[("src/a.ts", file)])?;
    lab.commit(&[("src/a.ts", &file.replace("other = 1", "other = 2"))])?;
    assert_eq!(lab.places()?, Vec::<String>::new());
    lab.commit(&[("src/a.ts", &file.replace("\"m\"", "\"n\""))])?;
    assert_eq!(
        lab.places()?,
        [format!("src/a.ts:3 (model address), {NO_EVAL}")]
    );
    Ok(())
}

#[test]
fn a_changed_body_beside_a_parsed_address_counts() -> Tested {
    let file = "import 'package:http/http.dart' as http;\n\nFuture<http.Response> ask(String text) => http.post(\n  Uri.parse('https://openrouter.ai/api/v1/chat/completions'),\n  body: jsonEncode({'model': 'm', 'input': text}),\n);\n";
    let lab = Lab::new("model-parsed", &[("lib/a.dart", file)])?;
    lab.commit(&[("lib/a.dart", &file.replace("'m'", "'n'"))])?;
    assert_eq!(
        lab.places()?,
        [format!("lib/a.dart:5 (model address), {NO_EVAL}")]
    );
    Ok(())
}

#[test]
fn code_that_only_looks_like_a_model_call_is_not_asked_about() -> Tested {
    stays_silent(
        "model-near",
        &[
            (
                "src/sms.ts",
                "import twilio from \"twilio\";\nawait client.messages.create({ to, body });\n",
            ),
            (
                "src/type.ts",
                "import type { generateText } from \"ai\";\nexport type A = typeof generateText;\n",
            ),
            (
                "src/type-call.ts",
                "import type OpenAI from \"openai\";\nexport const a = (x: OpenAI) => x.models.list();\n",
            ),
            (
                "src/again.ts",
                "import { embed } from \"ai\";\nexport const a = () => regenerateText({ model });\n",
            ),
            ("src/api.gen.ts", &format!("// @generated\n{CHAT}")),
            (
                "src/embed.ts",
                "import { embed } from \"ai\";\nexport const a = () => embed({ model, value });\n",
            ),
            (
                "src/own.ts",
                "import { z } from \"zod\";\nexport const a = () => generateText({ prompt });\nfunction generateText(x: unknown) {\n  return x;\n}\n",
            ),
            (
                "src/note.ts",
                "import OpenAI from \"openai\";\n// client.responses.create({ model })\nexport const text = \"client.responses.create({ model })\";\n",
            ),
            (
                "src/fake.ts",
                "import OpenAI from \"openai-fake\";\nc.responses.create(request);\n",
            ),
            (
                "src/paid.ts",
                "export const isPaid = (url: URL) =>\n  url.hostname === \"api.anthropic.com\" && url.pathname === \"/v1/messages\";\n",
            ),
            (
                "app/paid.py",
                "def is_paid(host, path):\n    return host == \"api.openai.com\" and path == \"/v1/responses\"\n",
            ),
            (
                "lib/paid.dart",
                "bool isPaid(Uri url) =>\n    url.host == 'api.openai.com' && url.path == '/v1/responses';\n",
            ),
            (
                "src/usage.ts",
                "export const usage = () => fetch(\"https://api.anthropic.com/api/oauth/usage\");\n",
            ),
            (
                "src/told.ts",
                "export const told = \"The address must end in /chat/completions of your provider.\";\n",
            ),
            (
                "src/weights.ts",
                "export const weights = () => fetch(\"https://huggingface.co/a/b/resolve/main/model.onnx\");\n",
            ),
            ("src/a.test.ts", CHAT),
            ("node_modules/x/a.ts", CHAT),
            (
                "app/orm.py",
                "from app import completion\n\nrow = completion(name=\"m\")\n",
            ),
            (
                "lib/own.dart",
                "import 'package:own/own.dart';\n\nfinal text = model.generateContent('a');\n",
            ),
            ("docs/a.md", CHAT),
        ],
    )
}

#[test]
fn only_an_added_line_of_the_call_or_of_a_long_text_beside_it_counts() -> Tested {
    let prompt = "Answer the question of the customer in one short line and never name a price that is not in the list.";
    let file = format!("{CHAT}\nconst PROMPT = `{prompt}`;\nexport const other = \"short\";\n");
    let lab = Lab::new("model-lines", &[("src/a.ts", &file)])?;
    lab.commit(&[("src/a.ts", &file.replace("\"short\"", "\"longer\""))])?;
    assert_eq!(lab.places()?, Vec::<String>::new());
    lab.commit(&[("src/a.ts", &file.replace("one short line", "two lines"))])?;
    let places = lab.places()?;
    assert_eq!(places, [format!("src/a.ts:12 (text), {NO_EVAL}")]);
    lab.commit(&[("src/a.ts", &file.replace("model: \"m\"", "model: \"n\""))])?;
    let places = lab.places()?;
    assert_eq!(
        places,
        [format!("src/a.ts:6 (chat.completions.create), {NO_EVAL}")]
    );
    Ok(())
}

fn changes(name: &str, cases: &[(&str, &str, &str, &str, u32, &str)]) -> Tested {
    let lab = Lab::new(name, &[])?;
    for (number, (path, text, old, new, line, what)) in cases.iter().enumerate() {
        lab.git(&["switch", "-q", "-C", "main", "main"])?;
        lab.commit(&[(path, text)])?;
        lab.git(&["switch", "-q", "-C", &format!("case-{number}")])?;
        let changed = text.replacen(old, new, 1);
        assert_ne!(&changed, text);
        lab.commit(&[(path, &changed)])?;
        let wanted = match line {
            0 => Vec::new(),
            _ => vec![format!("{path}:{line} ({what}), {NO_EVAL}")],
        };
        assert_eq!(lab.places()?, wanted, "{changed}");
    }
    Ok(())
}

const VALUE: &str = "value for responses.create";

#[test]
fn a_model_a_setting_or_a_message_outside_of_the_call_counts() -> Tested {
    let kit = "import OpenAI from \"openai\";\n";
    let constant = format!(
        "{kit}const MODEL = \"gpt-a\";\nconst TEMP = 0;\nexport const a = (input: string) =>\n  c.responses.create({{ model: MODEL, temperature: TEMP, input }});\n"
    );
    let object = format!(
        "{kit}export async function a(input: string) {{\n  const params = {{\n    model: \"gpt-a\",\n    input,\n  }} as const;\n  return c.responses.create(params);\n}}\n"
    );
    let messages = format!(
        "{kit}export async function a(content: string) {{\n  const system = \"Answer in one line.\";\n  const input = [{{ role: \"system\", content: system }}, {{ role: \"user\", content }}];\n  return c.responses.create({{ model, input }});\n}}\n"
    );
    let body = "const body = JSON.stringify({ model: \"gpt-a\" });\nexport const a = () => fetch(\"https://api.openai.com/v1/responses\", { body });\n";
    let python = "from openai import OpenAI\n\nMODEL = \"gpt-a\"\n\n\ndef a(text):\n    params = {\"model\": MODEL}\n    return OpenAI().responses.create(**params, input=text)\n";
    changes(
        "model-values",
        &[
            ("src/a.ts", &constant, "gpt-a", "gpt-b", 2, VALUE),
            ("src/b.ts", &constant, "TEMP = 0", "TEMP = 1", 3, VALUE),
            ("src/c.ts", &object, "gpt-a", "gpt-b", 4, VALUE),
            ("src/d.ts", &messages, "one line", "two lines", 3, VALUE),
            (
                "src/e.ts",
                body,
                "gpt-a",
                "gpt-b",
                1,
                "value for model address",
            ),
            ("app/a.py", python, "gpt-a", "gpt-b", 3, VALUE),
        ],
    )
}

#[test]
fn a_model_that_is_named_where_the_kit_makes_its_client_counts() -> Tested {
    let web = "import { GoogleGenerativeAI } from \"@google/generative-ai\";\nconst model = new GoogleGenerativeAI(key).getGenerativeModel({ model: \"gemini-a\" });\nexport const a = (text: string) => model.generateContent(text);\n";
    let dart = "import 'package:firebase_ai/firebase_ai.dart';\n\nclass Reply {\n  static const _name = 'gemini-a';\n  final _config = GenerationConfig(temperature: 0);\n  late final model = FirebaseAI.googleAI().generativeModel(\n    model: _name,\n    generationConfig: _config,\n  );\n}\n";
    let value = "value for generativeModel";
    changes(
        "model-clients",
        &[
            (
                "src/a.ts",
                web,
                "gemini-a",
                "gemini-b",
                2,
                "getGenerativeModel",
            ),
            ("lib/a.dart", dart, "gemini-a", "gemini-b", 4, value),
            (
                "lib/b.dart",
                dart,
                "temperature: 0",
                "temperature: 1",
                5,
                value,
            ),
        ],
    )
}

#[test]
fn a_value_that_the_call_does_not_use_or_that_is_read_at_run_time_is_silent() -> Tested {
    let file = "import OpenAI from \"openai\";\nconst LIMIT = 4;\nexport async function a(request: Request) {\n  const input = await request.text();\n  const model = \"near\";\n  return c.responses.create({ model, input, tools: [() => LIMIT] });\n}\nexport function b() {\n  const model = \"other\";\n  return model;\n}\n";
    let cast = "import OpenAI from \"openai\";\nconst model = env.A as string;\nc.responses.create({ model });\n";
    let around = "run(\"first\", () => {\n  fetch(\"https://api.openai.com/v1/responses\", { body });\n});\n";
    let key =
        "from openai import OpenAI\n\ninput = \"near\"\nOpenAI().responses.create(input=text)\n";
    let outer = file.replace("const LIMIT = 4;", "const model = \"far\";");
    changes(
        "model-other-values",
        &[
            ("src/a.ts", file, "LIMIT = 4", "LIMIT = 5", 0, ""),
            ("src/b.ts", file, "request.text()", "request.json()", 0, ""),
            ("src/c.ts", file, "\"other\"", "\"another\"", 0, ""),
            ("src/d.ts", &outer, "\"far\"", "\"further\"", 0, ""),
            ("src/e.ts", &outer, "\"near\"", "\"nearer\"", 5, VALUE),
            ("src/f.ts", cast, "env.A", "env.B", 0, ""),
            ("src/g.ts", around, "\"first\"", "\"second\"", 0, ""),
            ("app/a.py", key, "\"near\"", "\"far\"", 0, ""),
        ],
    )
}

#[test]
fn an_address_in_two_parts_and_an_import_with_a_longer_path_count() -> Tested {
    asks_about(
        "model-parts",
        &[
            (
                "lib/a.dart",
                "final chat = http.post(\n  Uri.https('api.openai.com', '/v1/responses'),\n);\n",
                1,
                "model address",
            ),
            (
                "src/a.ts",
                "import OpenAI from \"openai/index.mjs\";\nexport const a = () => c.responses.create(request);\n",
                2,
                "responses.create",
            ),
            (
                "src/deno.ts",
                "import OpenAI from \"https://esm.sh/openai?target=deno\";\nexport const a = () => c.responses.create(request);\n",
                2,
                "responses.create",
            ),
            (
                "src/b.ts",
                "const ai = await import(\"openai\");\nexport const a = () => c.responses.create(request);\n",
                2,
                "responses.create",
            ),
        ],
    )?;
    let split = "const BASE = \"https://api.anthropic.com\";\n\nexport const a = (body: string) =>\n  fetch(`${BASE}/v1/messages`, { headers: { \"x-version\": \"1\" }, body });\n";
    changes(
        "model-parts-changed",
        &[
            ("src/c.ts", split, "\"1\"", "\"2\"", 4, "model address"),
            (
                "src/d.ts",
                "const BASE = \"https://api.example.com\";\nfetch(`${BASE}/v1/messages`);\n",
                "example",
                "other",
                0,
                "",
            ),
        ],
    )
}

/// Each of these took from half a minute to minutes when a node or a name was read again for each call around it.
#[test]
fn calls_names_and_texts_inside_each_other_are_read_one_time() -> Tested {
    let nest = |open: &str, close: &str, deep: usize| {
        format!(
            "import OpenAI from \"openai\";\nconst m = \"a\";\nexport const a = {}1{};\n",
            open.repeat(deep),
            close.repeat(deep)
        )
    };
    let names = format!(
        "import OpenAI from \"openai\";\n{}{}",
        "const m = \"a\";\n".repeat(20_000),
        "c.responses.create({ model: m });\n".repeat(15_000)
    );
    let lab = Lab::new("model-deep", &[])?;
    for (number, text) in [
        nest("f(\"x/chat/completions\", ", ")", 2000),
        nest("c.responses.create({ model: m, a: ", "})", 4000),
        nest("`${", "}`", 40_000) + "c.responses.create({ model: m });\n",
        names,
        format!(
            "import OpenAI from \"openai\";\nc.responses.create({{ model: 1 }});\n{}{}{}",
            "{".repeat(100_000),
            "x=\"\";".repeat(100_000),
            "}".repeat(100_000)
        ),
    ]
    .iter()
    .enumerate()
    {
        lab.git(&["switch", "-q", "-C", &format!("case-{number}"), "main"])?;
        lab.commit(&[("src/a.ts", text)])?;
        let start = std::time::Instant::now();
        assert!(!lab.places()?.is_empty(), "case {number}");
        let took = start.elapsed();
        assert!(took.as_secs() < 20, "case {number}: {took:?}");
    }
    Ok(())
}

#[test]
fn a_value_that_is_written_in_another_usual_form_counts() -> Tested {
    let web = |body: &str| format!("import OpenAI from \"openai\";\n{body}\n");
    let call = "c.responses.create({ model, input });";
    let later = web(&format!(
        "function f(p: boolean) {{\n  let model = \"a\";\n  if (p) {{\n    model = \"near\";\n  }}\n  {call}\n}}"
    ));
    let default = web(&format!(
        "function f(input: string,\n  model = \"near\") {{\n  {call}\n}}"
    ));
    let taken = web(&format!(
        "function f(options: Options) {{\n  const {{\n    model = \"near\",\n  }} = options;\n  {call}\n}}"
    ));
    let tagged = web(&format!("const input = dedent`near`;\n{call}"));
    let trimmed = web(&format!("const input = `near`.trim();\n{call}"));
    let joined = web(&format!(
        "const input = [\"near\", \"b\"].join(\" \");\n{call}"
    ));
    let retry = "const M = \"near\";\nexport const f = () =>\n  retry(() => fetch(\"https://api.openai.com/v1/responses\", { body: JSON.stringify({ model: M }) }));\n";
    let python = |body: &str| format!("from openai import OpenAI\n\n\n{body}\n");
    let branch = python(
        "def f(pro):\n    if pro:\n        model = \"near\"\n    else:\n        model = \"b\"\n    c.responses.create(model=model)",
    );
    let given = python("def f(\n    model=\"near\",\n):\n    c.responses.create(model=model)");
    let more = python("P = \"a\"\nP += \"near\"\nc.responses.create(input=P)");
    let dart = |body: &str| {
        format!("import 'package:firebase_ai/firebase_ai.dart';\n\nvoid f(p) {{\n{body}\n}}\n")
    };
    let content = "  model.generateContent([Content.text(text)]);";
    let typed = dart(&format!("  final String text = 'near';\n{content}"));
    let again = dart(&format!(
        "  var text = 'a';\n  if (p) {{\n    text = 'near';\n  }}\n{content}"
    ));
    let named = "import 'package:firebase_ai/firebase_ai.dart';\n\nvoid f({\n  String text = 'near',\n}) {\n  model.generateContent([Content.text(text)]);\n}\n";
    let value = "value for generateContent";
    changes(
        "model-forms",
        &[
            ("src/a.ts", &later, "near", "far", 5, VALUE),
            ("src/b.ts", &default, "near", "far", 3, VALUE),
            ("src/c.ts", &taken, "near", "far", 4, VALUE),
            ("src/d.ts", &tagged, "near", "far", 2, VALUE),
            ("src/e.ts", &trimmed, "near", "far", 2, VALUE),
            ("src/f.ts", &joined, "near", "far", 2, VALUE),
            (
                "src/g.ts",
                retry,
                "near",
                "far",
                1,
                "value for model address",
            ),
            ("app/a.py", &branch, "near", "far", 6, VALUE),
            ("app/b.py", &given, "near", "far", 5, VALUE),
            ("app/c.py", &more, "near", "far", 5, VALUE),
            ("lib/a.dart", &typed, "near", "far", 4, value),
            ("lib/b.dart", &again, "near", "far", 6, value),
            ("lib/c.dart", named, "near", "far", 4, value),
        ],
    )
}

#[test]
fn a_name_that_a_parameter_or_a_run_time_value_hides_is_silent() -> Tested {
    let web =
        |body: &str| format!("import OpenAI from \"openai\";\nconst text = \"near\";\n{body}\n");
    let call = "c.responses.create({ input: text })";
    let parameter = web(&format!("function f(text: string) {{\n  {call};\n}}"));
    let short = web(&format!("const f = text => {call};"));
    let parts = web(&format!("function f({{ text }}: P) {{\n  {call};\n}}"));
    let read = web(&format!(
        "async function f() {{\n  const text = await read();\n  {call};\n}}"
    ));
    let own = web("const input = own(text);\nc.responses.create({ input });");
    let entry = web("const input = all[text];\nc.responses.create({ input });");
    let python = "from openai import OpenAI\n\nstrip = \"near\"\n\n\ndef f(text):\n    c.responses.create(input=text.strip(), key=lambda: strip)\n";
    let argument = "from openai import OpenAI\n\ntext = \"near\"\n\n\ndef f(text):\n    c.responses.create(input=text)\n";
    let dart = "import 'package:firebase_ai/firebase_ai.dart';\n\nconst id = 'near';\nconst model = 'near';\nvoid f(x, m) {\n  m.generateContent(x.id, model: x);\n}\n";
    changes(
        "model-hidden",
        &[
            ("src/a.ts", &parameter, "near", "far", 0, ""),
            ("src/b.ts", &short, "near", "far", 0, ""),
            ("src/c.ts", &parts, "near", "far", 0, ""),
            ("src/d.ts", &read, "near", "far", 0, ""),
            ("src/e.ts", &own, "near", "far", 0, ""),
            ("src/f.ts", &entry, "near", "far", 0, ""),
            ("app/a.py", python, "near", "far", 0, ""),
            ("app/b.py", argument, "near", "far", 0, ""),
            ("lib/a.dart", dart, "id = 'near'", "id = 'far'", 0, ""),
            ("lib/b.dart", dart, "model = 'near'", "model = 'far'", 0, ""),
        ],
    )
}

#[test]
fn a_long_text_that_is_no_prose_is_no_prompt_and_joined_texts_are_one() -> Tested {
    let start = "from openai import OpenAI\n\nreply = OpenAI().responses.create(model=\"m\")\n";
    let lab = Lab::new("model-prose", &[("app/a.py", start)])?;
    let pattern =
        "january|february|march|april|may|june|july|august|september|october|november|december";
    lab.commit(&[("app/a.py", &format!("{start}MONTH = \"{pattern}\"\n"))])?;
    assert_eq!(lab.places()?, Vec::<String>::new());
    let label = "It is a text of nine words but short.";
    lab.commit(&[("app/a.py", &format!("{start}LABEL = \"{label}\"\n"))])?;
    assert_eq!(lab.places()?, Vec::<String>::new());
    let joined = "RULES = (\n    \"Answer the question of the customer \"\n    \"in one short line and never name \"\n    \"a price that is not in the list.\"\n)\n";
    lab.commit(&[("app/a.py", &format!("{start}{joined}"))])?;
    assert_eq!(lab.places()?, [format!("app/a.py:5 (text), {NO_EVAL}")]);
    let other = "RULES = \"お客様の質問に一行で短く答えてください。リストにない価格は決して書かないでください。\"\n";
    lab.commit(&[("app/a.py", &format!("{start}{other}"))])?;
    assert_eq!(lab.places()?, [format!("app/a.py:4 (text), {NO_EVAL}")]);
    Ok(())
}

#[test]
fn a_file_that_an_eval_lists_is_told_apart_and_the_eval_is_asked_about() -> Tested {
    let eval = r#"{"schema_version":1,"feature":"reply","model":"m","files":["src/a.ts"],"score":"bun score.ts","floors":{"test_per_1000":{"least":900}}}"#;
    let lab = Lab::new("model-listed", &[("evals/hard-eng-eval.json", eval)])?;
    lab.commit(&[("src/a.ts", CHAT)])?;
    assert_eq!(
        lab.places()?,
        ["src/a.ts:5 (chat.completions.create), in the eval reply"]
    );
    lab.commit(&[("src/b.ts", CHAT)])?;
    let brief = lab.brief()?;
    assert!(brief.contains("src/a.ts:5"), "{brief}");
    assert!(brief.contains(&format!("src/b.ts:5 (chat.completions.create), {NO_EVAL}")));
    Ok(())
}

#[test]
fn a_brief_names_ten_places_at_most_and_counts_the_rest() -> Tested {
    let lab = Lab::new("model-many", &[])?;
    let files: Vec<String> = (10..23).map(|number| format!("src/{number}.ts")).collect();
    let files: Vec<(&str, &str)> = files.iter().map(|path| (path.as_str(), CHAT)).collect();
    lab.commit(&files)?;
    let places = lab.places()?;
    assert_eq!(places.len(), 11);
    assert_eq!(places.last().map(String::as_str), Some("and 3 more"));
    Ok(())
}

#[test]
fn a_change_with_no_model_call_has_no_word_of_it_in_the_brief() -> Tested {
    let lab = Lab::new("model-none", &[("src/a.ts", CHAT)])?;
    lab.commit(&[("src/other.ts", "export const other = 1;\n")])?;
    let brief = lab.brief()?;
    assert!(!brief.contains(START), "{brief}");
    Ok(())
}

#[test]
fn a_later_round_asks_only_about_its_own_lines() -> Tested {
    let lab = Lab::new("model-later", &[])?;
    lab.commit(&[("src/a.ts", CHAT)])?;
    let brief = lab.brief()?;
    let (_, rest) = brief
        .split_once("With no defect, reply ")
        .ok_or("no form")?;
    let (reply, _) = rest.split_once(". `diff` is").ok_or("no end of the form")?;
    let (_, end) = brief.rsplit_once("\nEnd mark: ").ok_or("no end mark")?;
    let end = end.lines().next().ok_or("no word of the end mark")?;
    let file = lab.top.join("reply.json");
    let reply = reply.replace("<end mark>", end);
    let reply = reply.replace("<file>:<line>", "src/a.ts:1");
    fs::write(&file, reply)?;
    let file = hard_eng::git::path_text(&file)?.to_owned();
    let said = lab.review(&["--reply", &file])?;
    assert!(said.starts_with("hard-eng review: clean\n"), "{said}");
    lab.commit(&[("src/b.ts", CHAT)])?;
    let places = lab.places()?;
    assert_eq!(
        places,
        [format!("src/b.ts:5 (chat.completions.create), {NO_EVAL}")]
    );
    Ok(())
}

#[test]
fn a_name_in_a_type_hides_no_value_and_a_plain_name_is_followed() -> Tested {
    let web =
        |body: &str| format!("import OpenAI from \"openai\";\nconst model = \"near\";\n{body}\n");
    let call = "c.responses.create({ model, input: 1 });";
    let given = web(&format!(
        "function f(done: (model: string) => void) {{\n  {call}\n}}"
    ));
    let method = web(&format!(
        "function f(o: {{ done(model: string): void }}) {{\n  {call}\n}}"
    ));
    let loops = web(&format!(
        "function f() {{\n  for (const model of all) {{\n    show(model);\n  }}\n  {call}\n}}"
    ));
    let named = web("const M = model;\nc.responses.create({ model: M });");
    let default = web(
        "const A = 1;\nconst B = 2;\nfunction f(\n  temperature = A,\n) {\n  c.responses.create({ temperature });\n}",
    );
    let python = "from openai import OpenAI\n\nmodel = \"near\"\n\n\ndef f(model=model):\n    c.responses.create(model=model)\n";
    let own = "from openai import OpenAI\n\nM = \"near\"\n\n\ndef f():\n    model = M\n    c.responses.create(model=model)\n";
    let make = web(&format!(
        "function f(done: new (model: string) => X, o: {{ new (model: string): X }}) {{\n  {call}\n}}"
    ));
    let all = |names: &str| {
        format!(
            "from openai import OpenAI\n\nmodel = \"near\"\n\n\ndef f(xs):\n    names = {names}\n    c.responses.create(model=model)\n"
        )
    };
    let list = all("[model for model in xs]");
    let table = all("{model: 1 for model in xs}");
    changes(
        "model-type",
        &[
            ("src/a.ts", &given, "near", "far", 2, VALUE),
            ("src/b.ts", &method, "near", "far", 2, VALUE),
            ("src/c.ts", &loops, "near", "far", 2, VALUE),
            ("src/d.ts", &named, "near", "far", 2, VALUE),
            ("src/e.ts", &default, "= A,", "= B,", 6, VALUE),
            ("app/a.py", python, "near", "far", 3, VALUE),
            ("app/b.py", own, "near", "far", 3, VALUE),
            ("src/f.ts", &make, "near", "far", 2, VALUE),
            ("app/c.py", &list, "near", "far", 3, VALUE),
            ("app/d.py", &table, "near", "far", 3, VALUE),
        ],
    )
}

#[test]
fn a_name_of_a_loop_an_error_or_an_inner_function_hides_the_value() -> Tested {
    let web =
        |body: &str| format!("import OpenAI from \"openai\";\nconst input = \"near\";\n{body}\n");
    let call = "c.responses.create({ input });";
    let each = web(&format!("for (const input of all) {{\n  {call}\n}}"));
    let caught = web(&format!(
        "try {{\n  f();\n}} catch (input) {{\n  {call}\n}}"
    ));
    let inner = web(&format!(
        "function f() {{\n  function input() {{}}\n  {call}\n}}"
    ));
    let python = |body: &str| {
        format!("from openai import OpenAI\n\ntext = \"near\"\n\n\ndef f(all):\n{body}\n")
    };
    let read = "import OpenAI from \"openai\";\nexport function f(all: string, more: string) {\n  const input = all as string;\n  c.responses.create({ input });\n}\n";
    let row = python("    for text in all:\n        c.responses.create(input=text)");
    let opened = python("    with open(all) as text:\n        c.responses.create(input=text)");
    let each_row = python("    return [c.responses.create(input=text) for text in all]");
    changes(
        "model-loops",
        &[
            ("src/a.ts", &each, "near", "far", 0, ""),
            ("src/b.ts", &caught, "near", "far", 0, ""),
            ("src/c.ts", &inner, "near", "far", 0, ""),
            ("src/d.ts", read, "= all", "= more", 0, ""),
            ("app/a.py", &row, "near", "far", 0, ""),
            ("app/b.py", &opened, "near", "far", 0, ""),
            ("app/c.py", &each_row, "near", "far", 0, ""),
        ],
    )
}

/// The brief is the one place where a reader judges the proof of a new part.
#[test]
fn the_brief_names_each_new_part_with_its_sentences_and_a_change_of_the_design_rules() -> Tested {
    let part = |name: &str| format!("export function {name}() {{\n  return null;\n}}\n");
    let project = r#"{"schema_version":1,"screens":{"library":["ui"]}}"#;
    let base = [
        ("hard-eng.json", project),
        ("ui/select.tsx", &part("Select")),
        ("DESIGN.md", "Blue links.\n"),
    ];
    let lab = Lab::new("brief-parts", &base)?;
    lab.commit(&[("app/page.tsx", &part("Page"))])?;
    assert!(!lab.brief()?.contains("design library"));
    let said = "Not Select: it holds one value only, and a level needs several.";
    let more = format!("// {said}\n{}", part("LevelSelect"));
    lab.commit(&[
        ("ui/level.tsx", &more),
        ("DESIGN.md", "Blue links, no line.\n"),
    ])?;
    let brief = lab.brief()?;
    for wanted in [
        "This change adds to the design library",
        "  LevelSelect (ui/level.tsx)\n",
        said,
        "This change edits DESIGN.md",
    ] {
        assert!(brief.contains(wanted), "{wanted}: {brief}");
    }
    Ok(())
}
