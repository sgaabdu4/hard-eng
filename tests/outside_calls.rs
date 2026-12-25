#[path = "command/mod.rs"]
mod command;
mod scratch;

use scratch::scratch;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type Tested = Result<(), Box<dyn Error>>;

const CRITERIA: &str = "features/pay/criteria.json";
const HEADER: &str = "outside calls that this change adds or changes";
const NOT_JUDGED: &str = "outside calls not judged";

fn criteria(rows: &str) -> String {
    format!(
        r#"{{"schema_version":1,"outcome":"An order is paid","scope":"pay","undo":"revert","criteria":[{{"id":"paid","text":"An order is paid","proof":{{"kind":"test","file":"src/later.test.ts","test":"pays"}}}}{rows}]}}"#
    )
}

struct Project {
    root: PathBuf,
    base: String,
}

struct Told {
    out: String,
}

impl Told {
    fn says(&self, texts: &[&str]) -> &Told {
        for text in texts {
            assert!(self.out.contains(text), "no {text:?} in:\n{}", self.out);
        }
        self
    }

    fn lacks(&self, texts: &[&str]) -> &Told {
        for text in texts {
            assert!(!self.out.contains(text), "{text:?} in:\n{}", self.out);
        }
        self
    }

    fn listed(&self) -> Vec<&str> {
        self.out
            .lines()
            .filter_map(|line| line.strip_prefix("  "))
            .collect()
    }
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

impl Project {
    /// The base holds the files and the criteria file. What a test writes after that is the change.
    fn new(name: &str, files: &[(&str, &str)]) -> Result<Project, Box<dyn Error>> {
        let mut project = Project {
            root: scratch(name)?.join("repo"),
            base: String::new(),
        };
        project.write(files)?;
        project.write(&[(CRITERIA, &criteria(""))])?;
        git(&project.root, &["init", "-q", "-b", "main"])?;
        git(&project.root, &["add", "-A"])?;
        git(&project.root, &["commit", "-q", "-m", "base"])?;
        project.base = git(&project.root, &["rev-parse", "HEAD"])?;
        Ok(project)
    }

    fn write(&self, files: &[(&str, &str)]) -> Tested {
        for (path, text) in files {
            let path = self.root.join(path);
            fs::create_dir_all(path.parent().ok_or("a file has a folder")?)?;
            fs::write(path, text)?;
        }
        Ok(())
    }

    fn plan(&self) -> Result<Told, Box<dyn Error>> {
        let out = command::program()?
            .current_dir(&self.root)
            .args(["plan", "--base", &self.base, "--file", CRITERIA])
            .args(["--moment", "plan"])
            .output()?;
        let out_text = String::from_utf8(out.stdout)?;
        let told = Told {
            out: format!("{out_text}{}", String::from_utf8(out.stderr)?),
        };
        assert_eq!(out.status.code(), Some(0), "{}", told.out);
        Ok(told)
    }
}

const PAY: &str = "import Stripe from \"stripe\";\n\nconst stripe = new Stripe(process.env.STRIPE_KEY ?? \"\");\n\nexport async function pay(amount: number) {\n  return stripe.paymentIntents.create({ amount, currency: \"eur\" });\n}\n";

const TELL: &str = "export const tell = (order: string) =>\n  fetch(\"https://mail.example.org/send\", { method: \"POST\", body: order });\n";

#[test]
fn two_changed_outside_calls_are_listed_with_the_run_that_they_need() -> Tested {
    let project = Project::new("outside-two", &[])?;
    project.write(&[("src/pay.ts", PAY), ("src/tell.ts", TELL)])?;
    let told = project.plan()?;
    told.says(&[
        HEADER,
        "record one real run of each before the push",
        &format!(
            "hard-eng service --base {} --file {CRITERIA} --row <id> --root ",
            project.base
        ),
        "the criteria file is in form",
    ]);
    assert_eq!(
        told.listed(),
        [
            "src/pay.ts:6: stripe, stripe.paymentIntents.create",
            "src/tell.ts:2: mail.example.org, fetch",
        ],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn a_change_with_no_outside_call_has_no_list() -> Tested {
    let project = Project::new("outside-none", &[("src/pay.ts", PAY)])?;
    let own = "import { join } from \"node:path\";\nimport { z } from \"zod\";\nexport const load = (id: string) => [\n  fetch(\"/api/orders\"),\n  fetch(`/api/orders/${id}`),\n  fetch(\"http://localhost:54321/rest\"),\n  fetch(\"http://127.0.0.1:3000/health\"),\n  fetch(\"http://api:8000/health\"),\n  z.string().parse(join(id, \"a\")),\n  new Map<string, string>().get(id),\n];\n";
    project.write(&[("src/own.ts", own)])?;
    project
        .plan()?
        .lacks(&[HEADER, NOT_JUDGED, "hard-eng service"]);
    Ok(())
}

#[test]
fn a_call_that_only_moved_is_not_listed_and_a_changed_one_is() -> Tested {
    let project = Project::new(
        "outside-moved",
        &[("src/pay.ts", PAY), ("src/tell.ts", TELL)],
    )?;
    let moved = PAY.replace(
        "export async function pay",
        "export const VAT = 21;\n\nexport async function pay",
    );
    let wrapped = TELL.replace(
        "fetch(\"https://mail.example.org/send\", { method: \"POST\", body: order });",
        "fetch(\"https://mail.example.org/send\", {\n    method: \"POST\",\n    body: order,\n  });",
    );
    project.write(&[("src/pay.ts", &moved), ("src/tell.ts", &wrapped)])?;
    project.plan()?.lacks(&[HEADER]);

    fs::remove_file(project.root.join("src/tell.ts"))?;
    project.write(&[("src/notify/tell.ts", TELL)])?;
    project.plan()?.lacks(&[HEADER]);

    let changed = moved.replace("\"eur\"", "\"usd\"");
    project.write(&[("src/pay.ts", &changed)])?;
    let told = project.plan()?;
    assert_eq!(
        told.listed(),
        ["src/pay.ts:8: stripe, stripe.paymentIntents.create"],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn a_second_call_of_the_same_words_is_listed_at_its_own_line() -> Tested {
    let project = Project::new("outside-copied", &[("src/tell.ts", TELL)])?;
    let twice = format!("{TELL}{}", TELL.replace("const tell", "const again"));
    project.write(&[("src/tell.ts", &twice)])?;
    let told = project.plan()?;
    assert_eq!(
        told.listed(),
        ["src/tell.ts:4: mail.example.org, fetch"],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn a_call_with_a_settings_address_or_a_named_one_is_listed() -> Tested {
    let project = Project::new(
        "outside-address",
        &[("src/api.ts", "export const a = 1;\n")],
    )?;
    let api = "import axios from \"axios\";\nimport ky from \"ky\";\n\nconst HOST = \"https://rates.example.org\";\nconst billing = axios.create({ baseURL: process.env.BILLING_URL });\nconst own = ky.create({ prefixUrl: \"http://localhost:8787\" });\n\nexport const run = (id: string) => [\n  fetch(`${process.env.ORDERS_URL}/orders/${id}`),\n  fetch(import.meta.env.VITE_CRM_URL),\n  fetch(`${HOST}/today`),\n  billing.get(\"/invoices\"),\n  own.get(\"health\"),\n  axios.isAxiosError(id),\n  axios.post(\"https://hooks.example.org/in\", { id }),\n];\n";
    project.write(&[("src/api.ts", api)])?;
    let told = project.plan()?;
    assert_eq!(
        told.listed(),
        [
            "src/api.ts:9: setting ORDERS_URL, fetch",
            "src/api.ts:10: setting VITE_CRM_URL, fetch",
            "src/api.ts:11: rates.example.org, fetch",
            "src/api.ts:12: setting BILLING_URL, billing.get",
            "src/api.ts:15: hooks.example.org, axios.post",
        ],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn a_constant_address_that_changed_lists_the_call_that_uses_it() -> Tested {
    let at = "const HOST = \"https://old.example.org\";\nexport const get = () => fetch(HOST);\n";
    let project = Project::new("outside-constant", &[("src/api.ts", at)])?;
    project.write(&[("src/api.ts", &at.replace("old.", "new."))])?;
    let told = project.plan()?;
    assert_eq!(
        told.listed(),
        ["src/api.ts:2: new.example.org, fetch"],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn a_client_of_a_listed_package_is_followed_and_its_setup_is_not_a_call() -> Tested {
    let store = "import { createClient } from \"@supabase/supabase-js\";\nexport const supabase = createClient(\"u\", \"k\");\n";
    let project = Project::new("outside-clients", &[("src/store.ts", store)])?;
    let use_it = "import { supabase } from \"./store\";\nimport type { SupabaseClient } from \"@supabase/supabase-js\";\nimport * as Sentry from \"@sentry/node\";\nimport { generateText, tool } from \"ai\";\nimport { getFirestore, collection, getDocs } from \"firebase/firestore\";\nimport { S3Client, PutObjectCommand } from \"@aws-sdk/client-s3\";\nconst { Resend } = require(\"resend\");\n\nconst s3 = new S3Client({});\nconst mail = new Resend(\"k\");\nconst db = getFirestore();\n\nexport async function run(other: SupabaseClient, body: string) {\n  await supabase\n    .from(\"orders\")\n    .select(\"*\")\n    .then((rows) => rows);\n  await other.rpc(\"close\");\n  Sentry.captureException(body);\n  Sentry.setTag(\"a\", body);\n  await generateText({ prompt: body, tools: { t: tool({}) } });\n  await getDocs(collection(db, \"orders\"));\n  await s3.send(new PutObjectCommand({ Body: body }));\n  await mail.emails.send({ html: body });\n}\n";
    project.write(&[("src/use.ts", use_it)])?;
    let told = project.plan()?;
    assert_eq!(
        told.listed(),
        [
            "src/use.ts:14: @supabase/supabase-js, supabase.from().select",
            "src/use.ts:18: @supabase/supabase-js, other.rpc",
            "src/use.ts:19: @sentry/node, Sentry.captureException",
            "src/use.ts:21: ai, generateText",
            "src/use.ts:22: firebase, getDocs",
            "src/use.ts:23: @aws-sdk/client-s3, s3.send",
            "src/use.ts:24: resend, mail.emails.send",
        ],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn tests_mocks_and_fixtures_are_left_out() -> Tested {
    let project = Project::new("outside-tests", &[])?;
    project.write(&[
        ("src/tell.test.ts", TELL),
        ("src/__mocks__/tell.ts", TELL),
        ("src/fixtures/tell.ts", TELL),
        ("e2e/tell.ts", TELL),
        ("tests/tell.ts", TELL),
        ("src/tell.mock.ts", TELL),
        ("src/tell.stories.tsx", TELL),
    ])?;
    project.plan()?.lacks(&[HEADER, NOT_JUDGED]);
    Ok(())
}

#[test]
fn at_most_twenty_calls_are_listed_and_the_rest_is_a_count() -> Tested {
    let project = Project::new("outside-many", &[])?;
    let many: String = (0..23)
        .map(|at| format!("export const f{at} = () => fetch(\"https://a.example.org/{at}\");\n"))
        .collect();
    project.write(&[("src/many.ts", &many)])?;
    let told = project.plan()?;
    told.says(&["and 3 more calls"]).lacks(&["src/many.ts:21:"]);
    assert_eq!(told.listed().len(), 20, "{}", told.out);
    Ok(())
}

#[test]
fn what_cannot_be_read_is_named_as_not_judged() -> Tested {
    let project = Project::new("outside-unread", &[])?;
    project.write(&[
        (
            "src/any.ts",
            "export const get = (url: string) => fetch(url);\n",
        ),
        ("src/broken.ts", "export const = fetch(;\n"),
        ("lib/api.dart", "void main() {}\n"),
    ])?;
    project.plan()?.lacks(&[HEADER]).says(&[
        "outside calls not judged: the address of 1 changed call cannot be read: src/any.ts:1",
        "outside calls not judged in 1 file that cannot be parsed: src/broken.ts",
        "outside calls not judged in 1 changed file of another language (Dart): lib/api.dart",
    ]);
    Ok(())
}

#[test]
fn a_service_row_of_the_file_is_named_in_the_command() -> Tested {
    let project = Project::new("outside-row", &[])?;
    let row = r#",{"id":"charge","text":"A card is charged","proof":{"kind":"service","service":"stripe","environment":"staging","script":"live/charge.ts"}}"#;
    project.write(&[("src/pay.ts", PAY), (CRITERIA, &criteria(row))])?;
    project.plan()?.says(&[&format!(
        "hard-eng service --base {} --file {CRITERIA} --row charge --root ",
        project.base
    )]);
    Ok(())
}

#[test]
fn a_client_that_is_made_in_the_chain_still_lists_its_create_call() -> Tested {
    let project = Project::new("outside-chain", &[])?;
    let made = "import OpenAI from \"openai\";\nimport twilio from \"twilio\";\nimport Stripe from \"stripe\";\n\nexport const run = async (k: string) => {\n  await new OpenAI().chat.completions.create({ messages: [] });\n  await twilio(k, k).messages.create({ body: k });\n  await new Stripe(k).customers.create();\n};\n";
    project.write(&[("src/made.ts", made)])?;
    let told = project.plan()?;
    assert_eq!(
        told.listed(),
        [
            "src/made.ts:6: openai, OpenAI.chat.completions.create",
            "src/made.ts:7: twilio, twilio().messages.create",
            "src/made.ts:8: stripe, Stripe.customers.create",
        ],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn an_unread_path_of_a_client_goes_to_its_base_and_the_own_page_is_this_app() -> Tested {
    let project = Project::new("outside-base", &[])?;
    let api = "import axios from \"axios\";\nimport { PATHS } from \"./paths\";\n\nconst billing = axios.create({ baseURL: \"https://billing.example.org\" });\nexport const run = (path: string) => [\n  billing.get(path),\n  billing.post(PATHS.pay),\n  fetch(`${window.location.origin}/api/orders`),\n  fetch(new URL(\"/api\", location.href)),\n];\n";
    project.write(&[("src/api.ts", api)])?;
    let told = project.plan()?;
    told.lacks(&[NOT_JUDGED]);
    assert_eq!(
        told.listed(),
        [
            "src/api.ts:6: billing.example.org, billing.get",
            "src/api.ts:7: billing.example.org, billing.post",
        ],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn the_script_of_a_service_row_is_the_run_and_is_not_listed() -> Tested {
    let project = Project::new("outside-script", &[])?;
    let row = r#",{"id":"mail","text":"A mail goes out","proof":{"kind":"service","service":"mail","environment":"staging","script":"live/tell.ts"}}"#;
    project.write(&[("live/tell.ts", TELL), (CRITERIA, &criteria(row))])?;
    project.plan()?.lacks(&[HEADER, NOT_JUDGED]);
    Ok(())
}

#[test]
fn a_change_of_only_prose_or_data_has_no_line_about_calls() -> Tested {
    let project = Project::new("outside-prose", &[])?;
    project.write(&[("README.md", "stripe\n"), ("src/data.json", "{}\n")])?;
    project.plan()?.lacks(&["outside calls"]);
    Ok(())
}

#[test]
fn an_import_of_a_function_on_the_edge_is_the_same_package() -> Tested {
    let project = Project::new("outside-edge", &[])?;
    let edge = "import { createClient } from \"npm:@supabase/supabase-js@2\";\nimport Stripe from \"https://esm.sh/stripe@14.21.0?target=deno\";\nimport { Resend } from \"jsr:resend\";\n\nconst stripe = new Stripe(Deno.env.get(\"STRIPE_KEY\"));\nDeno.serve(async (request) => {\n  const supabase = createClient(Deno.env.get(\"SUPABASE_URL\"), \"k\");\n  await supabase.from(\"orders\").insert({});\n  await stripe.refunds.create({});\n  await new Resend(\"k\").emails.send({});\n  return fetch(request);\n});\n";
    project.write(&[("supabase/functions/pay/index.ts", edge)])?;
    let told = project.plan()?;
    assert_eq!(
        told.listed(),
        [
            "supabase/functions/pay/index.ts:8: @supabase/supabase-js, supabase.from().insert",
            "supabase/functions/pay/index.ts:9: stripe, stripe.refunds.create",
            "supabase/functions/pay/index.ts:10: resend, Resend.emails.send",
        ],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn the_setup_and_the_value_helpers_of_a_package_are_not_calls() -> Tested {
    let project = Project::new("outside-helpers", &[])?;
    let admin = "import { Client, Databases, ID, Query } from \"node-appwrite\";\nimport { Timestamp } from \"firebase/firestore\";\n\nconst client = new Client().setEndpoint(process.env.APPWRITE_URL).setProject(\"p\").setKey(\"k\");\nconst databases = new Databases(client);\n\nexport const run = async () => {\n  await databases.createDocument(\"d\", \"c\", ID.unique(), { at: Timestamp.now() });\n  await databases.listDocuments(\"d\", \"c\", [Query.equal(\"a\", 1)]);\n  await client.ping();\n};\n";
    project.write(&[("src/admin.ts", admin)])?;
    let told = project.plan()?;
    assert_eq!(
        told.listed(),
        [
            "src/admin.ts:8: node-appwrite, databases.createDocument",
            "src/admin.ts:9: node-appwrite, databases.listDocuments",
            "src/admin.ts:10: node-appwrite, client.ping",
        ],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn names_that_are_given_each_other_many_times_do_not_stall_the_check() -> Tested {
    let project = Project::new("outside-circle", &[])?;
    let circle = format!(
        "let a;\nlet b;\n{}fetch(a);\n",
        "a = b;\nb = a;\n".repeat(26)
    );
    project.write(&[("src/min.js", &circle)])?;
    let started = std::time::Instant::now();
    project
        .plan()?
        .says(&["the address of 1 changed call cannot be read"]);
    assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
    Ok(())
}

const TOO_DEEP: &str = "built too deep to read";
const MAY_MISS: &str = "The list can miss calls and does not prove that there are none.";

fn secrets_are_not_told(told: &Told) {
    let lower = told.out.to_ascii_lowercase();
    for secret in ["fakesecret", "secretq", "hunter2", "sk_test", "tok.part"] {
        assert!(!lower.contains(secret), "{secret} in:\n{}", told.out);
    }
}

#[test]
fn source_that_is_very_deep_is_named_as_not_judged_and_does_not_stop_the_check() -> Tested {
    let project = Project::new("outside-deep", &[])?;
    let sum = format!("export const t = {}\"a\";\n", "\"a\" + ".repeat(15_000));
    let client = format!(
        "import Stripe from \"stripe\";\nconst s = new Stripe();\ns{};\n",
        ".a()".repeat(10_000)
    );
    let unknown = format!("x{};\n", ".a()".repeat(20_000));
    let either = format!(
        "import Stripe from \"stripe\";\nconst s = {}new Stripe();\n",
        "q || ".repeat(1_000)
    );
    let large = format!("export const a = \"{}\";\n", "a".repeat(1_100_000));
    project.write(&[
        ("src/sum.ts", &sum),
        ("src/client.ts", &client),
        ("src/unknown.ts", &unknown),
        ("src/either.ts", &either),
        ("src/large.ts", &large),
        ("src/tell.ts", TELL),
    ])?;
    let told = project.plan()?;
    told.says(&[
        TOO_DEEP,
        "src/client.ts:3",
        "src/unknown.ts:1",
        "src/either.ts:2",
        "1 file over 1000000 bytes: src/large.ts",
        "src/tell.ts:2: mail.example.org, fetch",
    ])
    .lacks(&["src/sum.ts"]);
    Ok(())
}

#[test]
fn forms_that_took_long_are_read_in_a_short_time() -> Tested {
    let project = Project::new("outside-slow", &[])?;
    let names: String = (0..4_000)
        .map(|at| format!("const c{at} = c{}.doc(\"a\");\n", at + 1))
        .collect();
    let reverse = format!(
        "import {{ getFirestore }} from \"firebase/firestore\";\n{names}const c4000 = getFirestore();\nexport const run = async () => await c0.get();\n"
    );
    let nested = format!(
        "export const n = {}1{};\n",
        "f(".repeat(4_000),
        ")".repeat(4_000)
    );
    project.write(&[("src/reverse.ts", &reverse), ("src/nested.ts", &nested)])?;
    let started = std::time::Instant::now();
    project
        .plan()?
        .says(&["src/reverse.ts:4003: firebase, c0.get"]);
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
    Ok(())
}

#[test]
fn a_user_part_or_a_query_of_an_address_is_never_printed() -> Tested {
    let project = Project::new("outside-secrets", &[])?;
    let api = "const START = \"https://tok.part:\";\nexport const run = async (x: string, pw: string) => [\n  fetch(`https://SG.fakesecret123.abcDEF:@api.vendor.example/v1/${x}`),\n  fetch(`https://sk_test_FAKE:@api.stripe.com/v1/${x}`),\n  fetch(`https://user:hunter2@pay.example.org/${x}`),\n  fetch(`https://tok.part:${pw}@one.example.org/x`),\n  fetch(\"https://tok.part:\" + pw + \"@two.example.org/x\"),\n  fetch(\"https://tok.part:\" + pw),\n  fetch(START + pw + \"@three.example.org\"),\n  fetch(`${START}${pw}@four.example.org`),\n  fetch(`https://api.example.org:${x}/v1`),\n  (await import(\"https://esm.sh/stripe?token=SECRETQ\")).default(\"k\").customers.create({}),\n];\n";
    project.write(&[("src/api.ts", api)])?;
    let told = project.plan()?;
    secrets_are_not_told(&told);
    told.says(&[
        "src/api.ts:3: api.vendor.example, fetch",
        "src/api.ts:4: api.stripe.com, fetch",
        "src/api.ts:5: pay.example.org, fetch",
        "src/api.ts:6: one.example.org, fetch",
        "src/api.ts:7: two.example.org, fetch",
        "src/api.ts:8: an address built from parts, fetch",
        "src/api.ts:9: three.example.org, fetch",
        "src/api.ts:10: four.example.org, fetch",
        "src/api.ts:11: an address built from parts, fetch",
        "src/api.ts:12: stripe, require(\"stripe\").default().customers.create",
        MAY_MISS,
    ]);
    Ok(())
}

#[test]
fn an_address_that_can_be_outside_is_not_taken_for_a_path_of_the_app() -> Tested {
    let project = Project::new("outside-or-path", &[])?;
    let api = "const url = \"/api/x\";\nexport const own = () => fetch(url);\nexport const run = (cfg: { apiUrl?: string }) => {\n  const base = cfg.apiUrl ?? \"\";\n  return fetch(`${base}/v1/pay`);\n};\nexport const two = (o: { baseUrl?: string }) => fetch((o.baseUrl || \"\") + \"/v1/pay\");\nexport const three = (url: string) => fetch(url);\nexport const four = (flag: boolean) => {\n  let at = null;\n  at = flag ? \"/api/a\" : undefined;\n  return fetch(at);\n};\n";
    project.write(&[("src/api.ts", api)])?;
    project.plan()?.lacks(&[HEADER]).says(&[
        "the address of 3 changed calls cannot be read: src/api.ts:5, src/api.ts:7, src/api.ts:8",
        MAY_MISS,
    ]);
    Ok(())
}

#[test]
fn a_name_fetch_of_one_function_does_not_hide_the_calls_of_another() -> Tested {
    let project = Project::new("outside-own-fetch", &[])?;
    let api = "export const make = (fetch: typeof globalThis.fetch) => ({ fetch });\nexport const pay = () => fetch(\"https://pay.example.org/charge\");\nexport const any = (url: string) => fetch(url);\nexport const all = () => global.fetch(\"https://all.example.org\");\n";
    let wrapped = "const fetch = (...args) => import(\"node-fetch\").then(({ default: f }) => f(...args));\nexport const run = (url) => [\n  fetch(\"https://wrap.example.org\"),\n  fetch(url),\n];\n";
    let own = "export async function fetch(id: string) {\n  return id;\n}\nexport const run = (id: string) => fetch(id);\nexport const out = (fetch: (at: string) => void) => fetch(\"https://given.example.org\");\n";
    project.write(&[
        ("src/api.ts", api),
        ("src/wrapped.js", wrapped),
        ("src/own.ts", own),
    ])?;
    let told = project.plan()?;
    assert_eq!(
        told.listed(),
        [
            "src/api.ts:2: pay.example.org, fetch",
            "src/api.ts:4: all.example.org, global.fetch",
            "src/own.ts:5: given.example.org, fetch",
            "src/wrapped.js:3: wrap.example.org, fetch",
        ],
        "{}",
        told.out
    );
    told.says(&["the address of 2 changed calls cannot be read: src/api.ts:3, src/wrapped.js:4"])
        .lacks(&["src/own.ts:4"]);
    Ok(())
}

#[test]
fn the_common_forms_of_an_address_package_are_read() -> Tested {
    let project = Project::new("outside-forms", &[])?;
    let deno = "import axios from \"npm:axios@1.7.0\";\nimport ky from \"https://esm.sh/ky@1\";\nimport { $fetch } from \"ofetch\";\nconst http = require(\"axios\").default;\nconst { post } = require(\"axios\").default;\nexport const run = () => [\n  axios.get(\"https://a.example.org\"),\n  ky(\"https://b.example.org\"),\n  $fetch(\"https://c.example.org\"),\n  http.post(\"https://d.example.org\"),\n  require(\"axios\").default.post(\"https://e.example.org\"),\n  post(\"https://f.example.org\"),\n];\n";
    project.write(&[("src/deno.ts", deno)])?;
    let told = project.plan()?;
    let hosts: Vec<&str> = told
        .listed()
        .iter()
        .filter_map(|line| line.split(' ').nth(1))
        .collect();
    assert_eq!(
        hosts,
        [
            "a.example.org,",
            "b.example.org,",
            "c.example.org,",
            "d.example.org,",
            "e.example.org,",
            "f.example.org,",
        ],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn a_base_address_in_the_defaults_or_the_options_of_a_call_counts() -> Tested {
    let project = Project::new("outside-defaults", &[])?;
    let api = "import axios from \"axios\";\nimport { ofetch } from \"ofetch\";\naxios.defaults.baseURL = process.env.API_URL;\nconst other = axios.create();\nother.defaults.baseURL = \"https://other.example.org\";\nexport const run = (cfg: { url: string }, body: object) => [\n  axios.get(\"/d\"),\n  other.get(\"/d\"),\n  ofetch(\"/d\", { baseURL: \"https://opt.example.org\" }),\n  other.post(\"/d\", { baseURL: \"https://data.example.org\" }),\n  other.put(\"/d\", body, { baseURL: \"https://put.example.org\" }),\n  other.get(\"/d\", { baseURL: cfg.url }),\n  fetch(\"/d\", { baseURL: \"https://ignored.example.org\" }),\n];\n";
    project.write(&[("src/api.ts", api)])?;
    let told = project.plan()?;
    assert_eq!(
        told.listed(),
        [
            "src/api.ts:7: setting API_URL, axios.get",
            "src/api.ts:8: other.example.org, other.get",
            "src/api.ts:9: opt.example.org, ofetch",
            "src/api.ts:10: other.example.org, other.post",
            "src/api.ts:11: put.example.org, other.put",
        ],
        "{}",
        told.out
    );
    told.says(&["the address of 1 changed call cannot be read: src/api.ts:12"]);
    Ok(())
}

#[test]
fn a_file_that_is_not_read_and_holds_an_address_is_named() -> Tested {
    let project = Project::new("outside-skipped", &[])?;
    let at = "https://hooks.example.org/in";
    let files = [
        ("db/fn.sql", format!("select net.http_post('{at}');\n")),
        (
            "web/index.html",
            format!("<script>fetch(\"{at}\")</script>\n"),
        ),
        (".github/workflows/tell.yml", format!("run: curl {at}\n")),
        ("ops/tell.ps1", format!("Invoke-RestMethod {at}\n")),
        ("ops/tell.lua", format!("http.request(\"{at}\")\n")),
        ("app/Tell.scala", format!("val at = \"{at}\"\n")),
        ("infra/main.tf", format!("url = \"{at}\"\n")),
        ("ops/deploy", "#!/bin/sh\ncurl \"$URL\"\n".to_owned()),
        ("ops/TELL.PY", "print()\n".to_owned()),
    ];
    for (path, text) in &files {
        project.write(&[(path, text)])?;
    }
    let told = project.plan()?;
    for (path, _) in &files {
        told.says(&[path]);
    }
    Ok(())
}

#[test]
fn prose_data_and_local_addresses_are_not_named() -> Tested {
    let project = Project::new("outside-quiet", &[])?;
    project.write(&[
        ("README.md", "https://docs.example.org\n"),
        ("src/data.json", "{\"at\": \"https://a.example.org\"}\n"),
        ("LICENSE", "https://a.example.org\n"),
        (".env.example", "URL=https://a.example.org\n"),
        (
            "src/logo.svg",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"/>\n",
        ),
        ("db/local.sql", "select 'http://localhost:54321';\n"),
        ("ops/values.yml", "name: a\n"),
    ])?;
    project.plan()?.lacks(&["outside calls", MAY_MISS]);
    Ok(())
}

#[test]
fn a_generated_file_is_named_as_not_read() -> Tested {
    let project = Project::new("outside-generated", &[])?;
    let client = format!("// Code generated by openapi-gen. DO NOT EDIT.\n{TELL}");
    project.write(&[("src/api-client.ts", &client)])?;
    project.plan()?.lacks(&[HEADER]).says(&[
        "outside calls not judged in 1 generated file: src/api-client.ts",
        MAY_MISS,
    ]);
    Ok(())
}

#[test]
fn a_changed_constant_of_a_call_lists_it_and_another_constant_does_not() -> Tested {
    let api = "const ROOT = \"https://api.example.org\";\nconst PAY = `${ROOT}/v1/pay`;\nconst BODY = { plan: \"a\" };\nconst OTHER = 1;\nexport const pay = () => fetch(PAY);\nexport const tell = () =>\n  fetch(\"https://mail.example.org\", { method: \"POST\", body: JSON.stringify(BODY) });\n";
    let project = Project::new("outside-path", &[("src/api.ts", api)])?;
    project.write(&[("src/api.ts", &api.replace("OTHER = 1", "OTHER = 2"))])?;
    project.plan()?.lacks(&[HEADER]);
    let changed = api
        .replace("/v1/pay", "/v2/refund")
        .replace("plan: \"a\"", "plan: \"b\"");
    project.write(&[("src/api.ts", &changed)])?;
    let told = project.plan()?;
    assert_eq!(
        told.listed(),
        [
            "src/api.ts:5: api.example.org, fetch",
            "src/api.ts:7: mail.example.org, fetch",
        ],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn a_chain_on_a_client_is_listed_one_time_at_its_last_call() -> Tested {
    let project = Project::new("outside-inner", &[])?;
    let store = "import { createClient } from \"@supabase/supabase-js\";\nconst db = createClient(\"u\", \"k\");\nexport const add = async (row: object) =>\n  await db.from(\"orders\").insert(row).select().single();\n";
    project.write(&[("src/store.ts", store)])?;
    let told = project.plan()?;
    assert_eq!(
        told.listed(),
        ["src/store.ts:4: @supabase/supabase-js, db.from().insert().select().single"],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn harmless_forms_are_not_named_as_calls_that_cannot_be_read() -> Tested {
    let project = Project::new("outside-harmless", &[])?;
    let routes: String = (0..150)
        .map(|at| format!("  .get(\"/r{at}\", (c) => c)\n"))
        .collect();
    let app =
        format!("import {{ Hono }} from \"hono\";\nexport const app = new Hono()\n{routes};\n");
    let api = "const url = \"/api/x\";\ntype Load = (url: string) => void;\nexport interface Store {\n  get(url: string): void;\n}\nexport const own = () => fetch(url);\nexport const go = () => fetch(\"/go?to=https://a.example.org\");\nexport const back = (id: string) => fetch(\"/go/\" + id + \"?to=https://a.example.org\");\n";
    project.write(&[
        ("src/app.ts", &app),
        ("src/api.ts", api),
        (
            "pnpm-lock.yaml",
            "tarball: https://registry.example.org/a.tgz\n",
        ),
    ])?;
    project.plan()?.lacks(&["outside calls", MAY_MISS]);
    Ok(())
}

#[test]
fn a_scheme_in_parts_is_unread_and_a_broken_user_part_is_not_printed() -> Tested {
    let project = Project::new("outside-broken", &[])?;
    let api = "export const a = (s: string) => fetch(\"http\" + s + \"://api.example.org\");\nexport const b = (x: string) => fetch(`https://tok.part:pa#ss@api.example.org/${x}`);\n";
    project.write(&[("src/api.ts", api)])?;
    let told = project.plan()?;
    secrets_are_not_told(&told);
    told.says(&[
        "src/api.ts:2: an address built from parts, fetch",
        "the address of 1 changed call cannot be read: src/api.ts:1",
    ]);
    Ok(())
}

#[test]
fn many_names_that_are_given_late_are_read_in_a_short_time() -> Tested {
    let project = Project::new("outside-late", &[])?;
    let either: String = (0..40).map(|at| format!("c ? a{at}.of() : ")).collect();
    let later: String = (0..40)
        .map(|at| format!("const a{at} = new Stripe();\n"))
        .collect();
    let text = format!(
        "import Stripe from \"stripe\";\nconst x = {either}null;\n{later}export const run = () => a39.customers.create({{}});\n"
    );
    project.write(&[("src/late.ts", &text)])?;
    let started = std::time::Instant::now();
    project.plan()?.says(&["a0.of", "and 21 more calls"]);
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
    Ok(())
}

#[test]
fn a_large_constant_of_many_calls_and_a_client_with_no_base_are_read() -> Tested {
    let project = Project::new("outside-shared-constant", &[])?;
    let keys: Vec<String> = (0..3_000).map(|at| format!("k{at}: {at}")).collect();
    let calls = "fetch(\"https://y.example.org\", BIG);\n".repeat(2_000);
    let big = format!("const BIG = {{ {} }};\n{calls}", keys.join(", "));
    let own = "import axios from \"axios\";\nconst slow = axios.create({ timeout: 5000 });\nexport const one = () => slow.get(\"/own\");\n";
    project.write(&[("src/big.ts", &big), ("src/own.ts", own)])?;
    project
        .plan()?
        .says(&["src/big.ts:2: y.example.org, fetch", "and 1980 more calls"])
        .lacks(&[NOT_JUDGED]);
    Ok(())
}

#[test]
fn a_changed_large_constant_lists_the_calls_that_read_it() -> Tested {
    let keys: Vec<String> = (0..3_000).map(|at| format!("k{at}: {at}")).collect();
    let api = format!(
        "const BIG = {{ {} }};\nexport const send = () => fetch(\"https://y.example.org\", BIG);\n",
        keys.join(", ")
    );
    let project = Project::new("outside-large-constant", &[("src/api.ts", &api)])?;
    project.write(&[("src/api.ts", &api.replace("k2999: 2999", "k2999: 1"))])?;
    project
        .plan()?
        .says(&["src/api.ts:2: y.example.org, fetch"]);
    Ok(())
}

#[test]
fn many_calls_of_one_large_name_are_read_in_a_short_time() -> Tested {
    let project = Project::new("outside-repeated", &[])?;
    let turns = format!(
        "let a;\nlet b;\n{}{}",
        "a = b;\nb = a;\n".repeat(2_000),
        "fetch(a);\n".repeat(600)
    );
    let wrapper = format!(
        "const fetch = () => {{ {} }};\n{}",
        "x();".repeat(40_000),
        "fetch(\"/a\");\n".repeat(10_000)
    );
    let long = format!(
        "const u = \"https://long.example.org/{}\";\n{}",
        "a".repeat(400_000),
        "fetch(u);\n".repeat(10_000)
    );
    project.write(&[
        ("src/turns.ts", &turns),
        ("src/wrapper.ts", &wrapper),
        ("src/long.ts", &long),
    ])?;
    let started = std::time::Instant::now();
    project.plan()?.says(&["cannot be read"]);
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
    Ok(())
}

#[test]
fn a_user_part_behind_an_escape_or_a_value_is_never_printed() -> Tested {
    let project = Project::new("outside-escapes", &[])?;
    let api = r#"const K = "https://SG.fakesecret.x";
const at = "@api.vendor.example";
export const run = (x: string, q: string) => [
  fetch(`https://SG.fakesecret.abc\u0040api.vendor.example/v1/${x}`),
  fetch(`https://SG.fakesecret.abc\x40api.vendor.example/v1/${x}`),
  fetch(`https://SG.fakesecret.abc\u{003a}pw@api.vendor.example/v1/${x}`),
  fetch(`https://SG.fakesecret.abc\t@api.vendor.example/v1/${x}`),
  fetch(`https://SG.fakesecret.abc\
@api.vendor.example/v1/${x}`),
  fetch("https://SG.fakesecret.abc\u0040api.vendor.example/v1"),
  fetch(K + at),
  fetch(K + q),
  fetch(`${K}${q}/v1`),
  fetch(`https://SG.fakesecret.abc:${q}/v1`),
  fetch("https://SG.fakesecret.abc\uD800@api.vendor.example"),
  fetch(`https://SG.fakesecret.abc\uD800@api.vendor.example/${x}`),
  fetch("https://good.example.org\u002fv1"),
];
"#;
    project.write(&[("src/api.ts", api)])?;
    let told = project.plan()?;
    secrets_are_not_told(&told);
    assert_eq!(
        told.listed(),
        [
            "src/api.ts:4: api.vendor.example, fetch",
            "src/api.ts:5: api.vendor.example, fetch",
            "src/api.ts:6: api.vendor.example, fetch",
            "src/api.ts:7: api.vendor.example, fetch",
            "src/api.ts:8: api.vendor.example, fetch",
            "src/api.ts:10: api.vendor.example, fetch",
            "src/api.ts:11: api.vendor.example, fetch",
            "src/api.ts:12: an address built from parts, fetch",
            "src/api.ts:13: an address built from parts, fetch",
            "src/api.ts:14: an address built from parts, fetch",
            "src/api.ts:17: good.example.org, fetch",
        ],
        "{}",
        told.out
    );
    told.says(&["the address of 2 changed calls cannot be read: src/api.ts:15, src/api.ts:16"]);
    Ok(())
}

#[test]
fn many_local_addresses_in_one_line_of_another_file_are_read_in_a_short_time() -> Tested {
    let project = Project::new("outside-one-line", &[])?;
    let local = "http://localhost/a|".repeat(100_000);
    let bare = "http://localhost|".repeat(100_000);
    project.write(&[("web/a.html", &local), ("web/b.html", &bare)])?;
    let started = std::time::Instant::now();
    project.plan()?.says(&["web/b.html"]).lacks(&["web/a.html"]);
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
    Ok(())
}

#[test]
fn many_calls_of_large_names_share_one_budget_and_are_named() -> Tested {
    let project = Project::new("outside-budget", &[])?;
    let keys: Vec<String> = (0..700).map(|at| format!("k{at}:1")).collect();
    let object = format!("u = {{{}}};\n", keys.join(","));
    let objects = format!(
        "import axios from \"axios\";\nlet u;\n{}{}",
        object.repeat(100),
        "axios(u);\n".repeat(10_000)
    );
    let sum = format!(
        "export const run = (q: string) => {{\nconst B = \"{}\" + q;\n{}}};\n",
        "a".repeat(600_000),
        "fetch(B);\n".repeat(20_000)
    );
    project.write(&[("src/objects.ts", &objects), ("src/sum.ts", &sum)])?;
    let started = std::time::Instant::now();
    project
        .plan()?
        .says(&["the address of 30000 changed calls cannot be read"]);
    assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
    Ok(())
}

#[test]
fn a_scheme_in_a_value_is_not_taken_for_a_path_of_the_app() -> Tested {
    let project = Project::new("outside-scheme", &[])?;
    let api = r#"const p = "https";
const c = "https:";
export const run = (tls: boolean, host: string, url: string) => {
  const s = tls ? "https" : "http";
  return [
    fetch(`${s}://${host}/v1`),
    fetch((tls ? "https" : "http") + "://api.example.org/v1"),
    fetch(`${p}://api.example.org/v1`),
    fetch(`${c}//api.example.org/x`),
    fetch("https:" + url),
  ];
};
"#;
    project.write(&[("src/api.ts", api)])?;
    let told = project.plan()?;
    assert_eq!(
        told.listed(),
        [
            "src/api.ts:6: an address built from parts, fetch",
            "src/api.ts:7: api.example.org, fetch",
            "src/api.ts:8: api.example.org, fetch",
            "src/api.ts:9: api.example.org, fetch",
        ],
        "{}",
        told.out
    );
    told.says(&["the address of 1 changed call cannot be read: src/api.ts:10"]);
    Ok(())
}

#[test]
fn a_name_that_gets_its_value_by_another_form_is_not_read() -> Tested {
    let project = Project::new("outside-forms-of-giving", &[])?;
    let api = r#"export async function run(urls: string[], conf: () => Promise<any>) {
  let a = "";
  a += "https://api.example.org/x";
  fetch(a);
  let b = "/own";
  b ||= process.env.API;
  fetch(b);
  let c = "/own";
  ({ c } = await conf());
  fetch(c);
  let d = "/own";
  [d] = await conf();
  fetch(d);
  let e = "/own";
  for (e of urls) fetch(e);
  let f = "https://SG.fakesecret.x";
  f += "@api.vendor.example";
  fetch(f);
  let g = "/own";
  g = "/other";
  fetch(g);
  let h = "https://SG.fakesecret.x";
  h = h + "@api.vendor.example";
  fetch(h);
  let i = "https://SG.fakesecret.x";
  i = `${i}@api.vendor.example`;
  fetch(i);
}
"#;
    project.write(&[("src/api.ts", api)])?;
    let told = project.plan()?;
    secrets_are_not_told(&told);
    told.lacks(&[HEADER]).says(&[
        "the address of 8 changed calls cannot be read: src/api.ts:4, src/api.ts:7, src/api.ts:10, src/api.ts:13, src/api.ts:15, src/api.ts:18, src/api.ts:24, src/api.ts:27",
    ]);
    Ok(())
}

#[test]
fn this_machine_is_known_by_its_host_however_the_address_is_built() -> Tested {
    let project = Project::new("outside-own-host", &[])?;
    let api = r#"import axios from "axios";
const PORT = process.env.PORT || 3000;
const c = axios.create({ baseURL: `http://localhost:${PORT}` });
const B = `http://localhost:${PORT}`;
const H = "localhost";
const V4 = "127.0.0.1";
const V6 = "::1";
const ANY = "0.0.0.0";
export const run = (port: number, path: string) => [
  c.get("/x"),
  c.get(path),
  fetch(`${B}/x`),
  fetch("http://localhost:" + port),
  fetch(`http://${H}:3000/x`),
  fetch(`http://${V4}:${port}/x`),
  fetch(`http://${V6}:3000/x`),
  fetch("http://" + ANY + ":" + port),
  fetch("http://localhost:3000" + path),
];
"#;
    project.write(&[("src/api.ts", api)])?;
    project.plan()?.lacks(&[HEADER, NOT_JUDGED]);

    let outside = api.replace("localhost", "db.example.org");
    project.write(&[("src/api.ts", &outside)])?;
    project.plan()?.says(&[HEADER, "src/api.ts:13: "]);
    Ok(())
}

#[test]
fn a_host_of_a_constant_is_named() -> Tested {
    let project = Project::new("outside-host-name", &[])?;
    let api =
        "const HOST = \"api.example.org\";\nexport const run = () => fetch(`https://${HOST}/x`);\n";
    project.write(&[("src/api.ts", api)])?;
    let told = project.plan()?;
    assert_eq!(
        told.listed(),
        ["src/api.ts:2: api.example.org, fetch"],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn a_base_address_in_a_large_object_is_read() -> Tested {
    let project = Project::new("outside-large-options", &[])?;
    let keys: Vec<String> = (0..2_100).map(|at| format!("k{at}: 1")).collect();
    let keys = keys.join(", ");
    let api = format!(
        "import axios from \"axios\";\nconst c = axios.create({{ {keys}, baseURL: \"https://made.example.org\" }});\nexport const run = () => [\n  c.get(\"/d\"),\n  axios.get(\"/d\", {{ {keys}, baseURL: \"https://given.example.org\" }}),\n];\n"
    );
    project.write(&[("src/api.ts", &api)])?;
    project.plan()?.says(&[
        "src/api.ts:4: made.example.org, c.get",
        "src/api.ts:5: given.example.org, axios.get",
    ]);
    Ok(())
}

#[test]
fn a_new_call_on_a_client_that_was_too_deep_to_read_is_named() -> Tested {
    let store = format!(
        "import Stripe from \"stripe\";\nconst s = {}new Stripe();\n",
        "q || ".repeat(1_000)
    );
    let project = Project::new("outside-deep-client", &[("src/s.ts", &store)])?;
    let used = format!("{store}export const run = () => s.customers.create({{}});\n");
    project.write(&[("src/s.ts", &used)])?;
    project.plan()?.says(&[TOO_DEEP, "src/s.ts:3"]);
    Ok(())
}

#[test]
fn a_client_that_waits_for_many_names_is_read_in_a_short_time() -> Tested {
    let project = Project::new("outside-waiting", &[])?;
    let either: String = (0..40).map(|at| format!("c ? a{at}.foo() : ")).collect();
    let later: String = (0..40)
        .map(|at| format!("const a{at} = a{}.doc(\"a\");\n", at + 1))
        .collect();
    let text = format!(
        "import {{ getFirestore }} from \"firebase/firestore\";\nconst x = {either}null;\n{later}const a40 = getFirestore();\n"
    );
    project.write(&[("src/late.ts", &text)])?;
    let started = std::time::Instant::now();
    project.plan()?.says(&["a0.foo", "and 20 more calls"]);
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
    Ok(())
}

#[test]
fn a_very_long_text_is_not_read_as_an_address() -> Tested {
    let project = Project::new("outside-long", &[])?;
    let long = "a".repeat(20_000);
    let api = format!(
        "import axios from \"axios\";\nexport const run = () => [\n  fetch(\"https://long.example.org/{long}\"),\n  fetch(`https://wide.example.org/{long}`),\n  fetch(\"https://short.example.org/\"),\n];\n"
    );
    project.write(&[("src/api.ts", &api)])?;
    let told = project.plan()?;
    told.says(&["the address of 2 changed calls cannot be read: src/api.ts:3, src/api.ts:4"]);
    assert_eq!(
        told.listed(),
        ["src/api.ts:5: short.example.org, fetch"],
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn many_calls_inside_each_other_are_read_in_a_short_time() -> Tested {
    let project = Project::new("outside-nested", &[])?;
    let nested = format!(
        "export const n = {}\"https://y.example.org\"{};\n",
        "fetch(".repeat(20_000),
        ")".repeat(20_000)
    );
    project.write(&[("src/nested.ts", &nested)])?;
    let started = std::time::Instant::now();
    project.plan()?.says(&[TOO_DEEP]);
    assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
    Ok(())
}

#[test]
fn many_calls_in_very_deep_blocks_are_read_in_a_short_time() -> Tested {
    let project = Project::new("outside-blocks", &[])?;
    let blocks = format!(
        "{}{}{}\n",
        "{".repeat(20_000),
        "fetch(u);\n".repeat(20_000),
        "}".repeat(20_000)
    );
    project.write(&[("src/blocks.ts", &blocks)])?;
    let started = std::time::Instant::now();
    project.plan()?.says(&["cannot be read"]);
    assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
    Ok(())
}

#[test]
fn one_address_of_many_turns_does_not_use_up_the_budget_of_the_next_call() -> Tested {
    let project = Project::new("outside-next-call", &[])?;
    let circle = format!(
        "let a;\nlet b;\n{}fetch(a);\nfetch(\"https://next.example.org\");\n",
        "a = b;\nb = a;\n".repeat(26)
    );
    project.write(&[("src/min.js", &circle)])?;
    project.plan()?.says(&[
        "src/min.js:56: next.example.org, fetch",
        "the address of 1 changed call cannot be read: src/min.js:55",
    ]);
    Ok(())
}
