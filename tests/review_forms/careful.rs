//! The questions about rights and personal data, and about messages that go out with no person.

use super::super::{Lab, Tested, places_of};

const RIGHTS: &str =
    "Does a secret or personal data reach a log, an error, the browser or another service?";
const SENDS: &str = "Can a test or a staging run reach a real person?";

const MANY: [(&str, &str); 9] = [
    (
        "src/team.ts",
        "export async function change(request) {\n  await rows.update({ role: request.body.role });\n}\n",
    ),
    (
        "src/files.ts",
        "export const link = (id) => storage.getSignedUrl(id);\n",
    ),
    ("db/a.sql", "create policy \"all\" on notes using (true);\n"),
    (
        "lib/refund.dart",
        "Future<void> back(Order order) => api.refund(order.total);\n",
    ),
    (
        "src/remind.ts",
        "export const run = async (all) => {\n  for (const one of all) await sendReminderEmail(one);\n};\n",
    ),
    (
        "src/hello.py",
        "def hello(person):\n    client.send_message(person.chat, 'Hello')\n",
    ),
    (
        "vercel.json",
        "{\n  \"jobs\": [\n    {\n      \"schedule\": \"0 5 * * *\"\n    }\n  ]\n}\n",
    ),
    (
        "src/plain.ts",
        "export const total = (rows) => rows.length;\n",
    ),
    (
        "src/note.ts",
        "// The role of the caller is read by sendMail(\nexport const note = <div role=\"status\" />;\n",
    ),
];

#[test]
fn each_file_with_rights_or_a_message_is_asked_about_at_its_first_added_place() -> Tested {
    let lab = Lab::new("careful", &[])?;
    for (path, text) in MANY {
        lab.commit(&[(path, text)])?;
    }
    let text = lab.brief()?.text;
    let rights = [
        "db/a.sql:1",
        "lib/refund.dart:1",
        "src/files.ts:1",
        "src/remind.ts:2",
        "src/team.ts:2",
    ];
    assert_eq!(places_of(&text, RIGHTS), rights, "{text}");
    let sends = ["src/hello.py:2", "src/remind.ts:2", "vercel.json:4"];
    assert_eq!(places_of(&text, SENDS), sends, "{text}");
    Ok(())
}

#[test]
fn personal_data_is_asked_about() -> Tested {
    let lab = Lab::new("careful-personal", &[])?;
    for (path, text) in [
        (
            "src/patients.py",
            "row = Row(phone=p, address=a, birthday=b, diagnosis=d)\n",
        ),
        ("src/person.py", "row = Row(date_of_birth=b)\n"),
        ("src/id.ts", "export const key = one.national_id;\n"),
        ("src/mail.ts", "export const to = one.email;\n"),
    ] {
        lab.commit(&[(path, text)])?;
    }
    let text = lab.brief()?.text;
    let rights = [
        "src/id.ts:1",
        "src/mail.ts:1",
        "src/patients.py:1",
        "src/person.py:1",
    ];
    assert_eq!(places_of(&text, RIGHTS), rights, "{text}");
    Ok(())
}

#[test]
fn a_role_given_in_code_is_asked_about_and_one_of_a_tag_is_not() -> Tested {
    let lab = Lab::new("careful-roles", &[])?;
    for (path, text) in [
        (
            "src/team.py",
            "User.objects.create(name=n, role=\"editor\")\n",
        ),
        (
            "src/box.tsx",
            "export const a = (\n  <div\n    role=\"note\"\n  />\n);\n",
        ),
        ("src/tag.ts", "export const a = '<p role=\"note\">';\n"),
    ] {
        lab.commit(&[(path, text)])?;
    }
    let text = lab.brief()?.text;
    assert_eq!(places_of(&text, RIGHTS), ["src/team.py:1"], "{text}");
    Ok(())
}

#[test]
fn a_test_a_document_and_an_old_line_are_not_asked_about() -> Tested {
    let lab = Lab::new(
        "careful-free",
        &[("src/team.ts", "export const role = 1;\n")],
    )?;
    lab.commit(&[
        (
            "src/team.ts",
            "export const role = 1;\nexport const size = 2;\n",
        ),
        ("src/team.test.ts", "expect(role).toBe(await sendMail());\n"),
        ("docs/roles.md", "The role of a tenant.\n"),
    ])?;
    let text = lab.brief()?.text;
    assert!(!text.contains(RIGHTS) && !text.contains(SENDS), "{text}");
    Ok(())
}

#[test]
fn in_a_job_that_sends_each_new_line_is_asked_about_and_beside_a_message_none() -> Tested {
    let send = "await sendMail(one);\n";
    let old = format!("cron.schedule('0 5 * * *', run);\n{send}");
    let lab = Lab::new(
        "careful-job",
        &[("src/job.ts", &old), ("src/form.ts", send)],
    )?;
    let more = |old: &str| format!("{old}const wait = 1;\n");
    lab.commit(&[("src/job.ts", &more(&old)), ("src/form.ts", &more(send))])?;
    let text = lab.brief()?.text;
    assert_eq!(places_of(&text, SENDS), ["src/job.ts:3"], "{text}");
    Ok(())
}

#[test]
fn a_removed_check_is_asked_about_and_a_clock_or_a_dialog_is_not() -> Tested {
    let old = "export const show = (all) => {\n  if (!all.hasPermission) return null;\n  return all.name;\n};\n";
    let gate = "export const gate = (one) => one.isAdmin;\n";
    let lab = Lab::new(
        "careful-gone",
        &[("src/show.ts", old), ("src/gate.ts", gate)],
    )?;
    lab.git(&["rm", "-q", "src/gate.ts"])?;
    let screen = "const work = new Worker(new URL('./size.ts', import.meta.url));\nexport type Row = { schedule: string; acronym: string };\nsetInterval(tick, 1000);\nexport const box = (\n  <div\n    role=\"dialog\"\n  />\n);\n";
    lab.commit(&[
        (
            "src/show.ts",
            "export const show = (all) => {\n  return all.name;\n};\n",
        ),
        ("src/box.tsx", screen),
        ("appwrite.json", "{\n  \"schedule\": \"\"\n}\n"),
    ])?;
    let text = lab.brief()?.text;
    assert_eq!(
        places_of(&text, RIGHTS),
        ["src/gate.ts (removed file)", "src/show.ts (removed lines)"],
        "{text}"
    );
    assert!(!text.contains(SENDS), "{text}");
    Ok(())
}

#[test]
fn a_removed_sign_in_or_role_check_of_any_written_form_is_asked_about() -> Tested {
    let sign_in = "export const a = (req, res) => {\n  if (!req.isAuthenticated()) return res.status(401).end();\n  return 1;\n};\n";
    let admin = "export const b = (req, res) => {\n  if (!req.user.roles.includes(\"admin\")) return res.status(403).end();\n  return 2;\n};\n";
    let lab = Lab::new(
        "careful-forms",
        &[("src/a.ts", sign_in), ("src/b.ts", admin)],
    )?;
    lab.commit(&[
        (
            "src/a.ts",
            "export const a = (req, res) => {\n  return 1;\n};\n",
        ),
        (
            "src/b.ts",
            "export const b = (req, res) => {\n  return 2;\n};\n",
        ),
    ])?;
    let text = lab.brief()?.text;
    assert_eq!(
        places_of(&text, RIGHTS),
        ["src/a.ts (removed lines)", "src/b.ts (removed lines)"],
        "{text}"
    );
    Ok(())
}
