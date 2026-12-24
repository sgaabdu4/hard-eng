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
        let out = command::program()?
            .args(["review", "--base", "main"])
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

#[test]
fn a_long_text_that_is_no_prose_is_no_prompt_and_joined_texts_are_one() -> Tested {
    let start = "from openai import OpenAI\n\nreply = OpenAI().responses.create(model=\"m\")\n";
    let lab = Lab::new("model-prose", &[("app/a.py", start)])?;
    let pattern =
        "january|february|march|april|may|june|july|august|september|october|november|december";
    lab.commit(&[("app/a.py", &format!("{start}MONTH = \"{pattern}\"\n"))])?;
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
