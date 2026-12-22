use hard_eng::forms::{
    ToldFault, is_digest, is_job_or_provider_name, is_name, is_object_id, is_path, is_test_name,
    told_faults,
};
use std::collections::BTreeSet;

fn is_letter_or_digit(c: char) -> bool {
    matches!(c, 'A'..='Z' | 'a'..='z' | '0'..='9')
}

fn assert_every_character(takes: fn(&str) -> bool, want: fn(char) -> [bool; 4]) {
    let frames = [["", ""], ["", "b"], ["b", ""], ["b", "b"]];
    assert_in_frames(frames, takes, want);
}

fn assert_in_frames<const N: usize>(
    frames: [[&str; 2]; N],
    takes: fn(&str) -> bool,
    want: fn(char) -> [bool; N],
) {
    let mut wrong = Vec::new();
    for c in '\0'..=char::MAX {
        for ([before, after], want) in frames.into_iter().zip(want(c)) {
            let text = format!("{before}{c}{after}");
            if takes(&text) != want {
                wrong.push(text);
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong, first {:?}",
        wrong.len(),
        wrong.first()
    );
}

fn assert_each(takes: fn(&str) -> bool, texts: &[&str], want: bool) {
    for text in texts {
        assert_eq!(takes(text), want, "{text:?}");
    }
}

fn is_path_mark(c: char) -> bool {
    [
        '.', '_', '-', '+', '@', '~', '#', '=', ',', '(', ')', '[', ']', '{', '}', '!', '$', '&',
        '\'',
    ]
    .contains(&c)
}

#[test]
fn a_path_takes_only_the_listed_characters() {
    assert_every_character(is_path, |c| {
        let edge = is_letter_or_digit(c) || is_path_mark(c);
        [edge && c != '.', edge, edge, edge || c == ' ' || c == '/']
    });
}

#[test]
fn an_inner_segment_takes_only_the_listed_characters() {
    let frames = [["s/", "/t"], ["s/", "b/t"], ["s/b", "/t"]];
    assert_in_frames(frames, is_path, |c| {
        let edge = is_letter_or_digit(c) || is_path_mark(c);
        [edge && c != '.', edge, edge]
    });
}

#[test]
fn a_path_is_good_only_when_each_segment_is_good() {
    let segments = [
        ("a", true),
        ("a b", true),
        ("...", true),
        (".a", true),
        ("a.", true),
        ("", false),
        (".", false),
        ("..", false),
        (" ", false),
        (" a", false),
        ("a ", false),
        ("a\\b", false),
        ("a:b", false),
        ("a\nb", false),
    ];
    let mut paths: Vec<(String, bool)> = segments
        .iter()
        .map(|(text, good)| (text.to_string(), *good))
        .collect();
    for _ in 0..2 {
        paths = paths
            .iter()
            .flat_map(|(path, good)| {
                segments
                    .iter()
                    .map(move |(next, too)| (format!("{path}/{next}"), *good && *too))
            })
            .chain(paths.iter().cloned())
            .collect();
    }
    assert_eq!(paths.iter().filter(|(_, good)| *good).count(), 180);
    for (path, good) in paths {
        assert_eq!(is_path(&path), good, "{path:?}");
    }
}

#[test]
fn a_path_has_no_length_limit() {
    let long = ["a"; 4096].join("/");
    assert_each(is_path, &[&long, &"a".repeat(4096)], true);
}

#[test]
fn an_object_id_holds_40_or_64_digits() {
    for length in 0..=130 {
        for digit in ["0", "9", "a", "f"] {
            let good = length == 40 || length == 64;
            assert_eq!(is_object_id(&digit.repeat(length)), good, "{length}");
        }
        for other in ["A", "F", "g", "/", ":", "`"] {
            assert!(!is_object_id(&other.repeat(length)), "{length} {other}");
        }
    }
    assert_each(
        is_object_id,
        &[&"\u{e9}".repeat(20), &"\u{e9}".repeat(32)],
        false,
    );
}

#[test]
fn an_object_id_takes_only_lower_case_hex_digits() {
    for length in [40, 64] {
        for at in [0, length / 2, length - 1] {
            let [before, after] = [at, length - 1 - at].map(|count| "0".repeat(count));
            let good: String = ('\0'..=char::MAX)
                .filter(|c| is_object_id(&format!("{before}{c}{after}")))
                .collect();
            assert_eq!(good, "0123456789abcdef", "{length} {at}");
        }
    }
}

#[test]
fn a_digest_holds_64_digits() {
    for length in 0..=130 {
        for digit in ["0", "9", "a", "f"] {
            assert_eq!(is_digest(&digit.repeat(length)), length == 64, "{length}");
        }
        for other in ["A", "F", "g", "/", ":", "`"] {
            assert!(!is_digest(&other.repeat(length)), "{length} {other}");
        }
    }
    assert!(!is_digest(&"\u{e9}".repeat(32)));
}

#[test]
fn a_digest_takes_only_lower_case_hex_digits() {
    for at in [0, 32, 63] {
        let [before, after] = [at, 63 - at].map(|count| "0".repeat(count));
        let good: String = ('\0'..=char::MAX)
            .filter(|c| is_digest(&format!("{before}{c}{after}")))
            .collect();
        assert_eq!(good, "0123456789abcdef", "{at}");
    }
}

#[test]
fn a_job_or_provider_name_takes_only_small_letters_digits_and_inner_hyphens() {
    assert_every_character(is_job_or_provider_name, |c| {
        let plain = matches!(c, 'a'..='z' | '0'..='9');
        [plain, plain, plain, plain || c == '-']
    });
    let good = ["a", "7", "a-b", "a-b-1", "550e8400-e29b"];
    assert_each(is_job_or_provider_name, &good, true);
    let bad = ["", "-", "--", "a--b", "a---b", "-a-b", "a-b-", "a-B"];
    assert_each(is_job_or_provider_name, &bad, false);
}

#[test]
fn a_job_or_provider_name_has_1_to_64_characters() {
    for length in 0..=130 {
        let good = (1..=64).contains(&length);
        assert_eq!(
            is_job_or_provider_name(&"a".repeat(length)),
            good,
            "{length}"
        );
    }
}

#[test]
fn a_name_takes_only_the_listed_characters() {
    assert_every_character(is_name, |c| {
        let first = is_letter_or_digit(c);
        let listed = first || ['.', '_', '-', '/', '+', '@', '#', '='].contains(&c);
        [first, first, listed, listed]
    });
}

#[test]
fn a_name_has_1_to_128_characters() {
    for length in 0..=260 {
        let good = (1..=128).contains(&length);
        assert_eq!(is_name(&"a".repeat(length)), good, "{length}");
    }
}

#[test]
fn a_name_may_repeat_each_mark() {
    for mark in ["-", "_", ".", "/", "+", "@", "#", "="] {
        for count in 1..=3 {
            let marks = mark.repeat(count);
            assert_each(
                is_name,
                &[&format!("a{marks}b"), &format!("a{marks}")],
                true,
            );
            assert_each(is_name, &[&marks, &format!("{marks}a")], false);
        }
    }
}

#[test]
fn a_test_name_takes_only_printable_ascii() {
    assert_every_character(is_test_name, |c| {
        let printable = (0x20..=0x7e).contains(&u32::from(c));
        let edge = printable && c != ' ';
        [is_letter_or_digit(c), edge, edge, printable]
    });
}

#[test]
fn a_test_name_has_1_to_512_characters_and_one_letter_or_digit() {
    for length in 0..=1030 {
        let good = (1..=512).contains(&length);
        assert_eq!(is_test_name(&"a".repeat(length)), good, "{length}");
        let dashes = "-".repeat(length);
        assert!(!is_test_name(&dashes), "{length}");
        let one_word = format!("{dashes}7");
        assert_eq!(is_test_name(&one_word), length < 512, "{length}");
    }
    assert_each(is_test_name, &["a", "Z", "0", "a > b: c?", "-a-"], true);
    assert_each(
        is_test_name,
        &["", " ", "- -", "?!", " a", "a ", " a "],
        false,
    );
}

fn is_told(text: &str) -> bool {
    told_faults(text).is_empty()
}

fn is_control(c: char) -> bool {
    matches!(u32::from(c), 0..=0x1f | 0x7f..=0x9f)
}

#[test]
fn told_text_takes_every_character_but_a_stray_control_character() {
    assert_every_character(is_told, |c| {
        let shown = !is_control(c) || c == '\n' || c == '\t';
        [is_letter_or_digit(c), shown, shown, shown]
    });
}

#[test]
fn told_text_holds_a_carriage_return_only_directly_before_a_line_feed() {
    let good = ["a\r\nb", "a\r\n", "\r\na", "\r\n\r\na", "a\n\r\nb"];
    assert_each(is_told, &good, true);
    let bad = [
        "a\rb", "a\r", "\ra", "a\r\r\nb", "a\n\rb", "a\r \nb", "a\r\nb\r",
    ];
    assert_each(is_told, &bad, false);
}

#[test]
fn each_fault_of_told_text_is_named_and_the_missing_word_is_first() {
    use ToldFault::{NoWord, StrayControl};
    for (text, faults) in [
        ("a", vec![]),
        ("", vec![NoWord]),
        (" \t\n", vec![NoWord]),
        ("\u{e9}\u{65e5}\u{200b}", vec![NoWord]),
        ("a\0", vec![StrayControl]),
        ("\0", vec![NoWord, StrayControl]),
        ("-\r", vec![NoWord, StrayControl]),
        ("-\r\n", vec![NoWord]),
    ] {
        assert_eq!(told_faults(text), faults, "{text:?}");
    }
}

/// The one path text of a file name, from the words of the rule.
fn written(name: &[u8]) -> String {
    let last = name.len().saturating_sub(1);
    let one = |(at, byte): (usize, &u8)| {
        let c = char::from(*byte);
        let is_edge = at == 0 || at == last;
        let stands = match c {
            ' ' => !is_edge,
            _ => is_letter_or_digit(c) || is_path_mark(c),
        };
        if stands {
            c.to_string()
        } else {
            format!("%{byte:02X}")
        }
    };
    name.iter().enumerate().map(one).collect()
}

fn names_up_to(longest: usize, alphabet: &[u8]) -> Vec<Vec<u8>> {
    let mut last = vec![vec![]];
    let mut all = Vec::new();
    for _ in 0..longest {
        last = last
            .iter()
            .flat_map(|name: &Vec<u8>| {
                alphabet
                    .iter()
                    .map(move |byte| [&name[..], &[*byte]].concat())
            })
            .collect();
        all.extend(last.iter().cloned());
    }
    all
}

#[test]
fn each_file_name_has_its_own_path_text() {
    let alphabet = b"aF025C3 .%#\n\\:\x01\x7f\xc3\xa9\xff";
    let names = names_up_to(3, alphabet);
    assert_eq!(names.len(), 19 + 19 * 19 + 19 * 19 * 19);
    let texts: BTreeSet<String> = names.iter().map(|name| written(name)).collect();
    assert_eq!(texts.len(), names.len());
    for text in &texts {
        let is_file_name = text != "." && text != "..";
        assert_eq!(is_path(text), is_file_name, "{text:?}");
        assert_eq!(is_path(&format!("s/{text}/t")), is_file_name, "{text:?}");
    }
}

/// The file name that a text would come from: each `%` with two hex digits is one byte.
fn read_back(text: &[u8]) -> Vec<u8> {
    let digit = |at: usize| char::from(*text.get(at)?).to_digit(16);
    let mut name = Vec::new();
    let mut at = 0;
    while let Some(byte) = text.get(at) {
        match (byte, digit(at + 1), digit(at + 2)) {
            (b'%', Some(high), Some(low)) => {
                name.extend(u8::try_from(high * 16 + low));
                at += 3;
            }
            _ => {
                name.push(*byte);
                at += 1;
            }
        }
    }
    name
}

#[test]
fn a_text_with_a_percent_sign_passes_only_when_a_file_name_gives_it() {
    let (mut good, mut bad) = (0, 0);
    for bytes in names_up_to(6, b"%025Fc ") {
        let name = read_back(&bytes);
        let text: String = bytes.iter().map(|byte| char::from(*byte)).collect();
        let want = !name.contains(&0) && !name.contains(&b'/') && written(&name) == text;
        assert_eq!(is_path(&text), want, "{text:?}");
        *(if want { &mut good } else { &mut bad }) += 1;
    }
    assert!(good > 1000 && bad > 1000, "{good} {bad}");
}

#[test]
fn a_percent_sign_needs_two_upper_case_hex_digits() {
    let passed = |before: &str, after: &str| -> String {
        ('\0'..=char::MAX)
            .filter(|c| is_path(&format!("{before}{c}{after}")))
            .collect()
    };
    assert_eq!(passed("b%", "3"), "0189ABCDEF");
    assert_eq!(passed("b%", "3b"), "0189ABCDEF");
    assert_eq!(passed("b%C", ""), "0123456789ABCDEF");
    assert_eq!(passed("b%C", "b"), "0123456789ABCDEF");
    assert_eq!(passed("b%", ""), "");
    assert_eq!(passed("", "%"), "");
    assert_each(
        is_path,
        &["%", "b%", "%b", "%C", "b%C", "%C/3", "%/C3"],
        false,
    );
}

#[test]
fn a_space_is_written_as_20_only_at_the_edge_of_a_segment() {
    let edge = [
        "%20a", "a%20", "%20", "%20%20", "a %20", "s/%20a/t", "s/a%20/t",
    ];
    assert_each(is_path, &edge, true);
    let inside = ["a%20b", "a%20%20", "%20%20a", "s/a%20b/t", "a%20b/t"];
    assert_each(is_path, &inside, false);
}

#[test]
fn a_percent_sign_names_a_byte_that_cannot_stand_there() {
    let mut good = 0;
    for byte in 0..=u8::MAX {
        for [before, after] in [["", ""], ["", "b"], ["b", ""], ["b", "b"]] {
            let name = [before.as_bytes(), &[byte], after.as_bytes()].concat();
            let text = format!("{before}%{byte:02X}{after}");
            let want = byte != 0 && byte != b'/' && written(&name) == text;
            assert_eq!(is_path(&text), want, "{text:?}");
            assert_eq!(is_path(&format!("s/{text}/t")), want, "{text:?}");
            good += usize::from(want);
        }
    }
    assert_eq!(good, 172 + 3 * 173);
}
