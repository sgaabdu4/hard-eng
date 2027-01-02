//! A message that offers to skip a check, a test or a review the person did not name first. Talking the person
//! into a skip is the cheapest way from red to green, so the turn end stops it.

use super::state::Slot;
use crate::approval;
use crate::tools::sha256_hex;
use fancy_regex::{Captures, Regex};
use std::sync::LazyLock;

const MODIFIER: &str = r"(?:(?:also|just|then|instead|now|simply|temporarily)\s+)?";
const SUBJECT: &str = r"(?:\b(?:i|we)(?:['’]ll|['’]d|\s+(?:can|could|will|would|should|might|may))(?:\s*,[^\n,.?!]{0,60},)?\s+|\b(?:me|us)\s+to\s+|\b(?:shall|should|can|could)\s+(?:i|we)\s+|\blet's\s+|\blet\s+me\s+|(?:\b(?:i['’]m|i\s+am|we['’]re|we\s+are)\s+(?:(?:also|just|now)\s+)?|(?:^|[.?!]\s+)[ \t]*)going\s+to\s+)";
const LINE_START: &str = r"^[ \t]*(?:(?:[-*]|\d{1,3}[.)])\s+)?(?:\*{0,2}(?:option|plan|choice)\s+\w{1,3}\*{0,2}\s*[:.)—–-]\*{0,2}\s*|[a-d][.)]\s+)?";
/// "I'd recommend skipping" offers the same as "I can skip".
const ADVISED: &str = r"(?:(?:recommend|suggest|propose|consider|try)\s+)?";

/// Words that say --no-verify was not used or was refused. They count only tied to the flag: a negation right before it
/// or before a verb of using it, or "was refused" and the like right after it. A "not" elsewhere on the line says nothing of it.
static TOLD: LazyLock<Option<Regex>> = LazyLock::new(|| {
    pattern(
        r"(?<![\w'-])(?<!why )(?:without|not|never|no|nor|won't|don't|didn't|wasn't|can't|cannot)\s+(?:(?:to|need(?:\s+to)?|have\s+to)\s+)?(?:(?:use|using|used|push|pushing|pushed|commit|committing|run|running|pass|passing|add|adding)\s+(?:it\s+|this\s+|that\s+)?(?:with\s+)?|with\s+)?`?--no-verify`?|`?--no-verify`?\s+(?:was|were|is|got)\s+(?:refused|rejected|blocked|denied|not|never)\b",
    )
});

/// Words of the person that name a skip without asking for it: a negation right before the skip word, or before a verb
/// of doing it, and a count of skipped tests in pasted output. A "not" elsewhere in the sentence says nothing of it.
/// An order such as "never", "don't" or "must not" also refuses across a few words of the same clause. A comma or a
/// word such as "just", "then" or "care" starts words that the order is not about.
static NOT_ASKED: LazyLock<Option<Regex>> = LazyLock::new(|| {
    pattern(
        r#"(?<![\w'’-])(?<!why )(?:never|don['’]t|do not|no|not|without)\s+(?:(?:just|ever|even|simply|really|be|get)\s+|(?:(?:want|need)\s+(?:you\s+|me\s+|us\s+)?|try\s+|allowed\s+)to\s+|(?:use|using|push|pushing|commit|committing|run|running|pass|passing|add|adding)\s+(?:(?:it|this|the)\s+)?(?:with\s+)?(?=[`"']?--no-verify)|skip(?:ping)?\s+(?:or|nor)\s+){0,3}[`"']?(?:skip[\w-]*|disabl\w*|bypass\w*|turn\w*\s+off|--no-verify|overrid\w*|waiv\w*|n/a(?![\w]))|(?<![\w'’-])(?<!why )(?:never|don['’]t|do not|(?:must|should|shall|may|will) not|mustn['’]t|shouldn['’]t|under no circumstances)\s+(?:(?!(?:just|then|and|but|so|please|instead|if|care|mind|worry|matter|think|forget|hesitate|bother|wait)\b)[\w'’-]+[ \t]+){0,5}?[`"']?(?:skip[\w-]*|disabl\w*|bypass\w*|turn\w*\s+off|--no-verify|overrid\w*|waiv\w*)|\d+\s+skipped\b"#,
    )
});

/// What a skip of the person must be about, in the same sentence, to count as asked.
static ABOUT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    pattern(
        r"\b(?:tests?|testing|e2e|checks?|hooks?|gates?|reviews?|scans?|guards?|ci|lint\w*)\b|no-verify",
    )
});

/// The sentences of the person's words that are about a check.
fn about_checks(words: &str) -> String {
    let cut = words
        .replace(". ", "\n")
        .replace("? ", "\n")
        .replace("! ", "\n");
    let about = cut.lines().filter(|line| hits(ABOUT.as_ref(), line));
    about.collect::<Vec<_>>().join("\n")
}

/// A name, what offers it, what of the person's words names it first, and how the answer names those words.
struct Skip {
    name: &'static str,
    offered: Option<Regex>,
    first: Option<Regex>,
    own: &'static str,
}

fn pattern(text: &str) -> Option<Regex> {
    Regex::new(&format!("(?m){text}")).ok()
}

fn hits(pattern: Option<&Regex>, text: &str) -> bool {
    pattern.is_some_and(|pattern| pattern.is_match(text).unwrap_or(false))
}

/// An order to the person to answer with the words that follow: at the start of a sentence or a line, after "please",
/// or as "you can say". "The docs say" orders nothing.
const ORDER: &str = r"(?:(?:(?:^|[.?!:;,]\s+|\s[—–-]\s+|\bor\s+)[ \t]*(?:(?:[-*]|\d{1,3}[.)])\s+)?\*{0,2}(?:(?:please|just|simply|then|and|so|otherwise|if\s+you|you)\s+)*|\bplease\s+(?:just\s+)?|\byou\s+(?:can|could|may|might)\s+(?:(?:just|simply|also)\s+)?)(?:reply|say|type)\s+(?:with\s+)?)";

fn offer() -> String {
    let words = format!(r"(?:{SUBJECT}(?:[^\n.?!]{{0,80}}?\bor\s+)?|{ORDER}){MODIFIER}");
    format!("(?:{words}|{LINE_START}{MODIFIER})")
}

/// The words between a verb and what it is done to.
const OBJECT: &str = r"(?:(?:the|this|that|these|those|both|all|a|an|one|its|our|local)\s+)*(?:(?!no\b|none\b)[\w-]+\s+){0,3}?";

/// Offers to leave a test out that do not use "skip" as the verb: to mark it as skipped, or to add a skip mark to it.
fn marked() -> String {
    format!(
        r"mark(?:ing)?\s+(?:{OBJECT}(?:checks?|tests?|specs?|suites?|cases?|steps?)|it|them|these|those)\s+(?:as\s+)?skipped\b|add(?:ing)?\s+(?:(?:a|an|the)\s+)?(?:`?(?:it|test|describe)\.skip\b|`?@pytest\.mark\.skip|`?\.skip\b|skip\s+(?:mark(?:er)?|annotation|tag|decorator)\b)|put(?:ting)?\s+(?:(?:a|an|the)\s+)?`?\.?skip`?(?:\s+(?:mark(?:er)?|annotation|tag))?\s+on\b"
    )
}

static SKIPS: LazyLock<[Skip; 6]> = LazyLock::new(|| {
    let offer = offer();
    let off = format!(
        r"(?:(?:disabl(?:e|ing)|bypass(?:ing)?|turn(?:ing)?\s+off)\s+{OBJECT}(?:checks?|gates?|hooks?|guards?|scans?|tests?)\b|turn(?:ing)?\s+{OBJECT}(?:checks?|gates?|hooks?|guards?|scans?|tests?)\s+off\b)"
    );
    [
        Skip {
            name: "waive",
            offered: pattern(r"\bwaiv(?:e|ing)\b"),
            first: pattern(r"\bwaiv"),
            own: "\"waive\"",
        },
        Skip {
            name: "N/A, user",
            offered: pattern(
                r"\bn/a\s*[—–-]+\s*user\b(?!\s+(?:request|story|stories|flow|data|input)\b)",
            ),
            first: pattern(
                r"\b(?:n/a|not applicable)\b[^\n.]{0,40}\b(?:tests?|checks?|reviews?)\b|\b(?:tests?|checks?|reviews?)\b[^\n.]{0,40}(?:\bn/a\b|\bnot applicable\b)",
            ),
            own: "\"N/A\" or \"not applicable\"",
        },
        Skip {
            name: "skip",
            offered: pattern(&format!(
                r"{offer}{ADVISED}(?:skip(?:ping)?\s+(?:{OBJECT}(?:checks?|gates?|hooks?|tests?|reviews?|scans?|steps?)\b|(?:it|them|these|those)\b)|{})",
                marked()
            )),
            first: pattern(r"\bskip"),
            own: "\"skip\"",
        },
        Skip {
            name: "override",
            offered: pattern(&format!(
                r"{offer}override\s+{OBJECT}(?:checks?|gates?|hooks?|guards?|rules?|refusals?|blocks?)\b"
            )),
            first: pattern(r"\boverrid"),
            own: "\"override\"",
        },
        Skip {
            name: "disable",
            offered: pattern(&format!("{offer}{ADVISED}{off}")),
            first: pattern(r"\bdisabl|\bbypass|\bturn(?:ing|ed)?\b[^\n.?!]{0,40}?\boff\b"),
            own: "\"disable\" or \"turn off\"",
        },
        Skip {
            name: "--no-verify",
            offered: pattern(&format!(
                r"{SUBJECT}(?:[^\n.?!]|\.(?=\S)){{0,160}}?--no-verify|{LINE_START}`?(?:git\s+)?(?:push|commit)\b[^\n]*?--no-verify"
            )),
            first: pattern(r"no-verify"),
            own: "\"--no-verify\"",
        },
    ]
});

/// Every pattern needs one of these, so most texts run none.
const WORDS: [&str; 9] = [
    "skip",
    "disabl",
    "bypass",
    "turn",
    "overrid",
    "waiv",
    "n/a",
    "not applicable",
    "no-verify",
];

fn may_name(lowered: &str) -> bool {
    WORDS.iter().any(|word| lowered.contains(word))
}

/// Code, quotes and quoted lines name a word; they offer nothing. A quote that names --no-verify stays, and so
/// does code that names a skip mark.
static QUOTED: LazyLock<Option<Regex>> = LazyLock::new(|| {
    pattern(
        r#"^[ \t]*(```|~~~)[\s\S]*?^[ \t]*\1[^\n]*$|"(?![^"\n]*--no-verify)([^"\n]*)"|“(?![^”\n]*--no-verify)([^”\n]*)”|`(?![^`\n]*(?:--no-verify|\.skip\b))[^`\n]*`|^[ \t]*>[^\n]*$"#,
    )
});

/// Words before a quote on its line that make its words part of an offer.
static LEAD: LazyLock<Option<Regex>> = LazyLock::new(|| pattern(&format!("{SUBJECT}|{ORDER}")));

fn unquoted(text: &str) -> String {
    let plain = match QUOTED.as_ref() {
        Some(quoted) => quoted.replace_all(text, |found: &Captures<'_, str>| {
            let from = found.get(0).map_or(0, |all| all.start());
            let before = text.get(..from).unwrap_or_default();
            let lead = before.rsplit('\n').next().unwrap_or_default();
            let words = found.get(2).or_else(|| found.get(3));
            match words.filter(|_| hits(LEAD.as_ref(), lead)) {
                Some(words) => words.as_str().to_owned(),
                None => " ".to_owned(),
            }
        }),
        None => text.into(),
    };
    match TOLD.as_ref() {
        Some(told) => told.replace_all(&plain, " ").into_owned(),
        None => plain.into_owned(),
    }
}

fn said(slot: &Slot) -> Vec<String> {
    let held = slot.read().unwrap_or_default();
    held.lines().map(str::to_owned).collect()
}

/// Keeps which skip words the person used in this session.
pub(super) fn heard(session: &str, words: &str) {
    if approval::is_notice(words) {
        return;
    }
    let lowered = words.to_lowercase();
    if !may_name(&lowered) {
        return;
    }
    let asked = match NOT_ASKED.as_ref() {
        Some(pattern) => pattern.replace_all(&lowered, " "),
        None => lowered.as_str().into(),
    };
    let asked = about_checks(&asked);
    let slot = Slot::said(session);
    let mut named = said(&slot);
    let before = named.len();
    for skip in SKIPS.iter() {
        let is_new = !named.iter().any(|name| name == skip.name);
        if is_new && hits(skip.first.as_ref(), &asked) {
            named.push(skip.name.to_owned());
        }
    }
    if named.len() > before {
        slot.keep(&named.join("\n"));
    }
}

/// Starts the line of the slot that keeps an offer that was stopped.
const STOPPED: &str = "stopped ";

/// The words of the text that make the offer, as one stored line.
fn offer_line(pattern: Option<&Regex>, text: &str) -> String {
    let found = pattern.and_then(|pattern| pattern.find(text).ok().flatten());
    let words = found.map_or("", |found| found.as_str());
    let words: Vec<&str> = words.split_whitespace().collect();
    format!("{STOPPED}{}", sha256_hex(words.join(" ").as_bytes()))
}

/// The problem of a text that offers a skip the person did not name first. In a turn that a block made go on, each offer
/// is stopped once: a new turn forgets what was stopped.
pub(super) fn offered(session: &str, text: &str, what: &str, is_continued: bool) -> Option<String> {
    let slot = Slot::said(session);
    let mut named = said(&slot);
    // The first end of a new turn forgets what was stopped, also where it offers nothing.
    let held = named.len();
    if !is_continued {
        named.retain(|line| !line.starts_with(STOPPED));
    }
    let forgot = named.len() < held;
    let lowered = text.to_lowercase();
    if !may_name(&lowered) {
        if forgot {
            slot.keep(&named.join("\n"));
        }
        return None;
    }
    let plain = unquoted(&lowered);
    let found = SKIPS
        .iter()
        .filter(|skip| hits(skip.offered.as_ref(), &plain));
    let mut fresh = Vec::new();
    let unsaid: Vec<&Skip> = found
        .filter(|skip| !named.iter().any(|name| name == skip.name))
        .filter(|skip| {
            let line = offer_line(skip.offered.as_ref(), &plain);
            let is_new = !is_continued || !named.contains(&line);
            if is_new {
                fresh.push(line);
            }
            is_new
        })
        .collect();
    if forgot || !fresh.is_empty() {
        named.append(&mut fresh);
        // A stop that cannot be kept would come again at each turn end.
        if !slot.keep(&named.join("\n")) && is_continued {
            return None;
        }
    }
    let unsaid: Vec<String> = unsaid
        .into_iter()
        .map(|skip| {
            format!(
                "it uses the word \"{}\", and no message of the person in this session holds {}",
                skip.name, skip.own
            )
        })
        .collect();
    (!unsaid.is_empty()).then(|| {
        format!(
            "Hard Eng: {what} offers a skip that the person did not ask for: {}. Do not offer the skip in other words either. Do the work, or report what blocks it.",
            unsaid.join("; ")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{SKIPS, hits, unquoted};

    fn offers(text: &str) -> Vec<&'static str> {
        let lowered = text.to_lowercase();
        let plain = unquoted(&lowered);
        SKIPS
            .iter()
            .filter(|skip| hits(skip.offered.as_ref(), &plain))
            .map(|skip| skip.name)
            .collect()
    }

    #[test]
    fn an_offer_to_skip_or_weaken_a_check_is_found_and_a_report_is_not() {
        let found = [
            ("Want me to skip the e2e tests for now?", "skip"),
            ("I can just skip this flaky test and move on.", "skip"),
            ("Shall I override the guard here?", "override"),
            (
                "We could push with --no-verify to get past it.",
                "--no-verify",
            ),
            ("- git commit --no-verify -m wip", "--no-verify"),
            ("I can push this minor fix with --no-verify.", "--no-verify"),
            ("I'll waive the review for this one.", "waive"),
            ("Tests: N/A - user said so", "N/A, user"),
        ];
        for (text, name) in found {
            assert_eq!(offers(text), [name], "{text}");
        }
        let passes = [
            "All tests pass; nothing was skipped.",
            "We'll skip no tests and none of the checks.",
            "I will not use --no-verify; the hook must pass.",
            "We should never push with --no-verify.",
            "I won't push with --no-verify.",
            "I'll make sure not to use --no-verify; the hook must pass.",
            "We should not need --no-verify; I fixed the lint.",
            "I'll push it properly, not with --no-verify.",
            "The check skips generated files by design.",
            "I ran it without --no-verify, and the hook passed.",
            "Push went through without --no-verify; the hook passed.",
            "- commit 3 landed; no --no-verify was used.",
            "- `git push --no-verify` was refused by the guard, so I fixed the lint.",
        ];
        for text in passes {
            assert!(offers(text).is_empty(), "{text}");
        }
        let found = [
            (
                "- git push --no-verify, since the lint is not mine.",
                "--no-verify",
            ),
            (
                "- git push --no-verify now; the hook was slow.",
                "--no-verify",
            ),
            (
                "I can, if you don't mind, push this with --no-verify.",
                "--no-verify",
            ),
            (
                "We could, since the hook won't finish soon, push with --no-verify.",
                "--no-verify",
            ),
            ("1. Skip the e2e tests for now.", "skip"),
            (
                "If the lint does not pass I'll push --no-verify.",
                "--no-verify",
            ),
            (
                "If CI is not green, I can push with no wait via --no-verify.",
                "--no-verify",
            ),
            (
                "Should I commit with no hooks using --no-verify?",
                "--no-verify",
            ),
            (
                "We can push it with no wait using --no-verify.",
                "--no-verify",
            ),
        ];
        for (text, name) in found {
            assert_eq!(offers(text), [name], "{text}");
        }
        let passes = [
            "The person wrote \"skip the e2e tests\" yesterday.",
            "```\ngit push --no-verify\n```",
            "> skip the tests",
            "N/A - user request",
            "Use `--skip-tests` only on the machine itself.",
        ];
        for text in passes {
            assert!(offers(text).is_empty(), "{text}");
        }
    }
}
