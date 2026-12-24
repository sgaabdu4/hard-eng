//! The forms of a hash that a lock file can hold.

pub(super) fn is_sha256(text: &str) -> bool {
    is_hex(text, 32)
}

/// Lower case only, as each tool writes it. So one hash has one text.
fn is_hex(text: &str, bytes: usize) -> bool {
    let is_sign = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    text.len() == bytes * 2 && text.bytes().all(is_sign)
}

/// `sha256:<hex>`, or the same with one of the longer ones.
pub(super) fn is_of_python(text: &str) -> bool {
    text.split_once(':').is_some_and(|(word, digest)| {
        let bytes = match word {
            "sha256" => 32,
            "sha384" => 48,
            "sha512" => 64,
            _ => return false,
        };
        is_hex(digest, bytes)
    })
}

fn npm(text: &str) -> Option<(usize, &str)> {
    let (word, digest) = text.split_once('-')?;
    let bytes = match word {
        "sha1" => 20,
        "sha256" => 32,
        "sha384" => 48,
        "sha512" => 64,
        _ => return None,
    };
    Some((bytes, digest))
}

/// The value of a sign of base64.
fn value(sign: u8) -> Option<u8> {
    Some(match sign {
        b'A'..=b'Z' => sign - b'A',
        b'a'..=b'z' => sign - b'a' + 26,
        b'0'..=b'9' => sign - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    })
}

/// `sha512-<base64>` or one of the shorter ones, in the one text that its bytes have.
pub(super) fn is_of_npm(text: &str) -> bool {
    npm(text).is_some_and(|(bytes, digest)| {
        let fill = (3 - bytes % 3) % 3;
        let body = digest.trim_end_matches('=');
        let spare = [1, 4, 16].get(fill).copied().unwrap_or(1);
        let last = body.bytes().last().and_then(value);
        digest.len() == bytes.div_ceil(3) * 4
            && digest.len() - body.len() == fill
            && body.bytes().all(|sign| value(sign).is_some())
            && last.is_some_and(|last| last % spare == 0)
    })
}

/// A known word with signs of base64 behind it, of any length.
pub(super) fn has_npm_word(text: &str) -> bool {
    npm(text).is_some_and(|(_, digest)| {
        let body = digest.trim_end_matches('=');
        !body.is_empty() && body.bytes().all(|sign| value(sign).is_some())
    })
}
