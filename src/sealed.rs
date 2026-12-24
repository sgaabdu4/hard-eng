//! A file that the program made for itself from another one. A cut file, one that another build made
//! in another way, or one made from something else would hide a finding, so it does not count.
use crate::store::Store;
use crate::tools::sha256_hex;
use std::fs;
use std::path::Path;

fn seal(source: &str, content: &[u8]) -> String {
    let build = env!("PROGRAM_BUILD");
    sha256_hex(&[format!("{build}\n{source}\n").as_bytes(), content].concat())
}

/// `source` names what the content was made from. A file that cannot be stored is made again.
pub(crate) fn keep(file: &Path, source: &str, content: &[u8]) {
    let text = [seal(source, content).as_bytes(), b"\n", content].concat();
    let _ = Store::save_stats(file, &text);
}

pub(crate) fn kept(file: &Path, source: &str) -> Option<Vec<u8>> {
    let mut text = fs::read(file).ok()?;
    let end = text.iter().position(|byte| *byte == b'\n')?;
    let content = text.split_off(end + 1);
    (text.strip_suffix(b"\n")? == seal(source, &content).as_bytes()).then_some(content)
}
