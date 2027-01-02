//! The questions of the review brief about rights, payments, uploads, personal data and messages that go out.

use crate::added_places::{asked, is_test};
use crate::delicate::{holds_rights, words};
use crate::git::{self, ChangedText, GitError};
use crate::rules;
use crate::work::has_modules_folder;
use std::collections::BTreeSet;
use std::path::Path;

const LISTED: usize = 5;
const RIGHTS: &str = "Lines of this change touch sign-in, rights, payments, uploads or personal data. Answer these for the places below and the code around them, and report only an answer that is a defect:
- Who is the caller, and does the server take the user, role, tenant, owner and price from its own session or store, never from the request?
- Does each way to read, list, export, change or delete this data check the right of the caller to this one record?
- What does this change, or the code around it, end: an old password or address, a used or expired code, a membership, a right? For each, list every other way in that stays open: a session, a key, a connected app, a token, a link, a read right on a stored row or file. A comment that calls one safe is no proof.
- Does the code take an email, a phone or an account for somebody's own before that person proved it?
- Can input change a query, a path, an address, a markup or the kind and size of a file?
- Does a secret or personal data reach a log, an error, the browser or another service?";
const SENDS: &str = "This change touches code that sends messages, or code that starts alone. Follow each start that no person makes, such as a timer, a queue or a retry, to each message that it sends. When the job fails half way and starts again, which stored record keeps a person from getting the message again, and what limits the count? A limit in memory is none. Can a test or a staging run reach a real person? Report a place only when the answer is a defect:";

const ENDS: &str = "ts tsx js jsx mjs cjs mts cts py dart swift kt go php rb rs java cs sql rules prisma vue svelte";
/// Words of uploads and personal data that `delicate` does not hold.
const MORE_WORDS: &str = "birth birthdate birthday diagnoses diagnosis dob email emails impersonate medical multipart otp passcode passport patient patients phone phones postcode postcodes ssn street upload uploads zipcode";
// A bare address or health stands for a server or a health check, so each counts only with the word that makes it personal.
const RIGHT_PAIRS: [&str; 35] = [
    "access token",
    "allow create",
    "allow get",
    "allow list",
    "allow read",
    "allow write",
    "alter policy",
    "api key",
    "billing address",
    "create policy",
    "current user",
    "date of birth",
    "get session",
    "health data",
    "health record",
    "health records",
    "home address",
    "is admin",
    "is owner",
    "is staff",
    "log in",
    "log out",
    "national id",
    "personal data",
    "postal address",
    "require auth",
    "reset token",
    "row level",
    "security definer",
    "service role",
    "shipping address",
    "sign in",
    "signed url",
    "verify token",
    "zip code",
];
const SEND_VERBS: &str = "send notify deliver";
const MESSAGES: &str = "email emails mail mails sms whatsapp push notification notifications multicast newsletter reminder reminders";
const SEND_CALLS: [&str; 10] = [
    "emails.send(",
    "sgMail.send(",
    "essaging().send(",
    "sendmail(",
    "sendMail(",
    "createEmail(",
    "createSms(",
    "createPush(",
    "chat.postMessage(",
    "send_message(",
];
const STARTS: [&str; 7] = [
    ".schedule(",
    "onSchedule",
    "new Worker(",
    "createFunction(",
    "schedules.task(",
    "@shared_task",
    "periodic_task",
];
/// These stand in many files that start nothing alone, so they count only beside a message.
const WEAK_STARTS: [&str; 2] = ["setInterval(", "schedule:"];

/// The questions with the first added place of each file, or an empty text without one.
pub(crate) fn questions(top: &Path, from: &str, to: &str) -> Result<String, GitError> {
    let is_wanted = |path: &str| {
        !is_test(path) && !has_modules_folder(path) && (is_source(path) || is_settings(path))
    };
    let mut rights = Vec::new();
    let mut sends = Vec::new();
    let files = git::texts_between(top, from, to, is_wanted)?;
    for (path, text) in git::removed_between(top, from, to, |p| is_wanted(p) && is_source(p))? {
        let is_moved = files.iter().any(|now| now.text == text);
        if !is_moved
            && text
                .lines()
                .any(|line| is_code(&path, line) && touches_rights(&path, line))
        {
            rights.push(format!("  {path} (removed file)\n"));
        }
    }
    for file in files {
        if rules::is_generated(&file.path, &file.text) {
            continue;
        }
        let added = added_lines(&file);
        let place = |line: usize| format!("  {}:{line}\n", file.path);
        if !is_source(&file.path) {
            let first = added.iter().find(|(_, line)| {
                let is_empty = line.trim_end_matches(',').ends_with("\"\"");
                (line.contains("\"schedule\"") || line.contains("cron")) && !is_empty
            });
            sends.extend(first.map(|(number, _)| place(*number)));
            continue;
        }
        let first = added
            .iter()
            .find(|(_, line)| touches_rights(&file.path, line));
        match first {
            Some((number, _)) => rights.push(place(*number)),
            None if loses_rights(&file) => {
                rights.push(format!("  {} (removed lines)\n", file.path))
            }
            None => {}
        }
        let code = || file.text.lines().filter(|line| is_code(&file.path, line));
        let is_twilio = file.text.contains("twilio");
        let sends_here =
            |line: &str| sends_a_message(line) || is_twilio && line.contains("messages.create(");
        let is_sender = code().any(sends_here);
        let is_weak = |line: &str| WEAK_STARTS.iter().any(|start| line.contains(start));
        // In a job that sends, each line can decide who gets a message again.
        let is_job = is_sender && code().any(|line| starts_alone(line) || is_weak(line));
        let first = added
            .iter()
            .find(|(_, line)| is_job || starts_alone(line) || is_sender && sends_here(line));
        sends.extend(first.map(|(number, _)| place(*number)));
    }
    Ok(asked(RIGHTS, &rights, LISTED) + &asked(SENDS, &sends, LISTED))
}

fn is_source(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, end)| ENDS.split(' ').any(|one| one == end))
}

/// A file that can hold the times of a job.
fn is_settings(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    [
        "vercel.json",
        "appwrite.json",
        "appwrite.config.json",
        "wrangler.toml",
        "wrangler.jsonc",
    ]
    .contains(&name)
}

/// The added lines that are code, with their numbers.
fn added_lines(file: &ChangedText) -> Vec<(usize, &str)> {
    let added = file.added();
    file.text
        .lines()
        .enumerate()
        .map(|(row, line)| (row + 1, line.trim()))
        .filter(|(number, line)| {
            u32::try_from(*number).is_ok_and(|number| added.contains(&number))
                && is_code(&file.path, line)
        })
        .collect()
}

/// Whether the line holds more than a comment or an import.
fn is_code(path: &str, line: &str) -> bool {
    let line = line.trim_start();
    // In SQL and other files a line that starts with `from` names what is read.
    let is_from_import = path.ends_with(".py") && line.starts_with("from ");
    !line.is_empty()
        && !is_from_import
        && !["//", "#", "*", "/*", "--", "import ", "export *"]
            .iter()
            .any(|start| line.starts_with(start))
}

/// A removed check of a right leaves no new line behind.
fn loses_rights(file: &ChangedText) -> bool {
    let left: BTreeSet<&str> = file.text.lines().map(str::trim).collect();
    let mut before = file.before().lines().map(str::trim);
    before.any(|line| {
        is_code(&file.path, line) && !left.contains(line) && touches_rights(&file.path, line)
    })
}

/// A `role` of a markup tag says what a part of the screen is, and gives nobody a right.
fn without_markup_roles(path: &str, line: &str) -> String {
    let is_markup = [".tsx", ".jsx", ".vue", ".svelte", ".html"]
        .iter()
        .any(|end| path.ends_with(end));
    let (code, tags) = match line.split_once('<') {
        _ if is_markup => ("", line.to_owned()),
        Some((code, tags)) => (code, format!("<{tags}")),
        None => (line, String::new()),
    };
    format!("{code}{}", tags.replace("role=\"", " "))
}

fn touches_rights(path: &str, line: &str) -> bool {
    let line = without_markup_roles(path, line).replace("getByRole", "");
    let words = words(&line);
    let is_pair = |two: &[String]| RIGHT_PAIRS.contains(&two.join(" ").as_str());
    let is_right = |word: &String| {
        holds_rights(std::slice::from_ref(word)) || MORE_WORDS.split(' ').any(|one| one == word)
    };
    words.iter().any(is_right) || words.windows(2).any(is_pair)
}

fn sends_a_message(line: &str) -> bool {
    SEND_CALLS.iter().any(|call| line.contains(call))
        || line.split('(').rev().skip(1).any(|before| {
            let name = before
                .rsplit(|sign: char| !sign.is_alphanumeric() && sign != '_')
                .next()
                .unwrap_or_default();
            let words = words(name);
            let holds = |list: &str| {
                words
                    .iter()
                    .any(|word| list.split(' ').any(|one| one == word))
            };
            holds(SEND_VERBS) && holds(MESSAGES)
        })
}

fn starts_alone(line: &str) -> bool {
    // A worker of a browser is started by its caller.
    let line = &line.replace("new Worker(new URL(", "");
    STARTS.iter().any(|start| line.contains(start))
        || words(line)
            .iter()
            .any(|word| word == "cron" || word == "crons")
}
