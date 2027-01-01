//! A message that offers to skip a check, a test or a review the person did not name first. Talking the person
//! into a skip is the cheapest way from red to green, so the turn end stops it.

use super::state::Slot;
use crate::approval;
use fancy_regex::Regex;
use std::sync::LazyLock;

const MODIFIER: &str = r"(?:(?:also|just|then|instead|now|simply|temporarily)\s+)?";
const SUBJECT: &str = r"(?:\b(?:i|we)(?:'ll|'d|\s+(?:can|could|will|would|should|might|may))\s+|\b(?:me|us)\s+to\s+|\b(?:shall|should|can|could)\s+(?:i|we)\s+|\blet's\s+)";
const LINE_START: &str = r"^[ \t]*(?:[-*]\s+)?";
/// A line that says a skip was not used, or was refused, reports it and offers nothing. `no` inside `--no-verify` is no such word.
const NOT_TOLD: &str = r"(?![^\n]*(?<![\w'-])(?:without|not|never|no|nor|won't|don't|didn't|wasn't|refused|rejected|blocked|was)(?![\w'-]))";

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

fn offer() -> String {
    let words = format!(r"{SUBJECT}(?:[^\n.?!]{{0,80}}?\bor\s+)?{MODIFIER}");
    format!("(?:{words}|{LINE_START}{MODIFIER})")
}

static SKIPS: LazyLock<[Skip; 5]> = LazyLock::new(|| {
    let offer = offer();
    let object = r"(?:(?:the|this|that|a|an|one|its|local)\s+)*(?:(?!no\b|none\b)[\w-]+\s+){0,2}?";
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
            first: pattern(r"\bn/a\b|\bnot applicable\b"),
            own: "\"N/A\" or \"not applicable\"",
        },
        Skip {
            name: "skip",
            offered: pattern(&format!(
                r"{offer}skip\s+{object}(?:checks?|gates?|hooks?|tests?|reviews?|scans?|steps?)\b"
            )),
            first: pattern(r"\bskip"),
            own: "\"skip\"",
        },
        Skip {
            name: "override",
            offered: pattern(&format!(
                r"{offer}override\s+{object}(?:checks?|gates?|hooks?|guards?|rules?|refusals?|blocks?)\b"
            )),
            first: pattern(r"\boverrid"),
            own: "\"override\"",
        },
        Skip {
            name: "--no-verify",
            offered: pattern(&format!(
                r"{SUBJECT}(?:(?!\b(?:without|not|never|won't|don't|nor)\b)[^\n.?!]|\.(?=\S)){{0,160}}?--no-verify|{LINE_START}{NOT_TOLD}`?(?:git\s+)?(?:push|commit)\b[^\n]*?--no-verify"
            )),
            first: pattern(r"no-verify"),
            own: "\"--no-verify\"",
        },
    ]
});

/// Every pattern needs one of these, so most texts run none.
const WORDS: [&str; 6] = [
    "skip",
    "overrid",
    "waiv",
    "n/a",
    "not applicable",
    "no-verify",
];

fn may_name(lowered: &str) -> bool {
    WORDS.iter().any(|word| lowered.contains(word))
}

/// Code, quotes and quoted lines name a word; they offer nothing.
static QUOTED: LazyLock<Option<Regex>> = LazyLock::new(|| {
    pattern(
        r#"^[ \t]*(```|~~~)[\s\S]*?^[ \t]*\1[^\n]*$|"[^"\n]*"|“[^”\n]*”|`(?![^`\n]*--no-verify)[^`\n]*`|^[ \t]*>[^\n]*$"#,
    )
});

fn unquoted(text: &str) -> String {
    QUOTED.as_ref().map_or_else(
        || text.to_owned(),
        |quoted| quoted.replace_all(text, " ").into_owned(),
    )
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
    let slot = Slot::said(session);
    let mut named = said(&slot);
    let before = named.len();
    for skip in SKIPS.iter() {
        let is_new = !named.iter().any(|name| name == skip.name);
        if is_new && hits(skip.first.as_ref(), &lowered) {
            named.push(skip.name.to_owned());
        }
    }
    if named.len() > before {
        slot.keep(&named.join("\n"));
    }
}

/// The problem of a text that offers a skip the person did not name first.
pub(super) fn offered(session: &str, text: &str, what: &str) -> Option<String> {
    let lowered = text.to_lowercase();
    if !may_name(&lowered) {
        return None;
    }
    let plain = unquoted(&lowered);
    let found = SKIPS
        .iter()
        .filter(|skip| hits(skip.offered.as_ref(), &plain));
    let named = said(&Slot::said(session));
    let unsaid: Vec<String> = found
        .filter(|skip| !named.iter().any(|name| name == skip.name))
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
            "The check skips generated files by design.",
            "I ran it without --no-verify, and the hook passed.",
            "Push went through without --no-verify; the hook passed.",
            "- commit 3 landed; no --no-verify was used.",
            "- `git push --no-verify` was refused by the guard, so I fixed the lint.",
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
