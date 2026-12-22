use std::error::Error;
use std::io::{Cursor, Write};
use zip::CompressionMethod::{Deflated, Stored};
use zip::write::SimpleFileOptions;

const MAX_RECORD: usize = 8 * 1024 * 1024;
const MAX_UNPACKED: usize = 64 * 1024 * 1024;
const DOUBLED: &str = "two entries with one name";
const LARGE: &str = "an entry over 8 MiB";
const BROKEN: &str = "an entry that does not read to its end";
const NOT_TEXT: &str = "an entry that is not text";
const NOT_PLAIN: &str = "a zip archive that is not in the plain form";
const UNOPENABLE: &str = "an entry that cannot be opened";

pub type Row = (&'static str, Vec<u8>, &'static str);
pub type Entry<'a> = (&'a str, &'a [u8], zip::CompressionMethod);

pub fn written(entries: &[Entry]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body, method) in entries {
        writer.start_file(
            *name,
            SimpleFileOptions::default().compression_method(*method),
        )?;
        writer.write_all(body)?;
    }
    Ok(writer.finish()?.into_inner())
}

pub fn padded(text: &[u8], length: usize, tail: &[u8]) -> Vec<u8> {
    let mut body = text.to_vec();
    body.resize(length, b' ');
    body.extend_from_slice(tail);
    body
}

fn twin(name: &str) -> String {
    format!("~{}", name.get(1..).unwrap_or_default())
}

pub fn renamed(mut bytes: Vec<u8>, from: &str, to: &str) -> Vec<u8> {
    let (from, to) = (from.as_bytes(), to.as_bytes());
    let mut at = 0;
    while let Some(found) = bytes
        .get(at..)
        .and_then(|rest| rest.windows(from.len()).position(|window| window == from))
    {
        let start = at + found;
        if let Some(slot) = bytes.get_mut(start..start + from.len()) {
            slot.copy_from_slice(to);
        }
        at = start + from.len();
    }
    bytes
}

fn word_at(bytes: &[u8], at: usize) -> Result<u32, Box<dyn Error>> {
    let field = bytes.get(at..at + 4).ok_or("the archive is too short")?;
    Ok(u32::from_le_bytes(field.try_into()?))
}

pub fn patched(
    mut bytes: Vec<u8>,
    local: usize,
    central: usize,
    change: impl Fn(u32) -> u32,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let end = bytes
        .windows(4)
        .rposition(|window| window == b"PK\x05\x06")
        .ok_or("no end of the central directory")?;
    let directory = usize::try_from(word_at(&bytes, end + 16)?)?;
    for at in [local, directory + central] {
        let value = change(word_at(&bytes, at)?).to_le_bytes();
        bytes
            .get_mut(at..at + 4)
            .ok_or("the archive is too short")?
            .copy_from_slice(&value);
    }
    Ok(bytes)
}

pub fn counted(mut bytes: Vec<u8>, count: u16) -> Result<Vec<u8>, Box<dyn Error>> {
    let end = bytes
        .len()
        .checked_sub(22)
        .ok_or("the archive is too short")?;
    for at in [end + 8, end + 10] {
        bytes
            .get_mut(at..at + 2)
            .ok_or("the archive is too short")?
            .copy_from_slice(&count.to_le_bytes());
    }
    Ok(bytes)
}

pub fn at_limit(good: &[(String, Vec<u8>)]) -> Result<Vec<u8>, Box<dyn Error>> {
    let (name, record) = good.first().ok_or("one good record")?;
    let body = padded(record, MAX_RECORD, b"");
    let mut entries: Vec<Entry> = vec![(name.as_str(), body.as_slice(), Stored)];
    entries.extend(
        good.iter()
            .skip(1)
            .map(|(n, b)| (n.as_str(), b.as_slice(), Stored)),
    );
    written(&entries)
}

pub fn broken(good: &[(String, Vec<u8>)], failed: &[u8]) -> Result<Vec<Row>, Box<dyn Error>> {
    let (name, record) = good.first().ok_or("one good record")?;
    let rest: Vec<Entry> = good
        .iter()
        .skip(1)
        .map(|(n, b)| (n.as_str(), b.as_slice(), Stored))
        .collect();
    let first = |body: &[u8], method: zip::CompressionMethod| {
        let mut entries: Vec<Entry> = vec![(name.as_str(), body, method)];
        entries.extend(rest.iter().copied());
        written(&entries)
    };
    let max = u32::try_from(MAX_RECORD)?;
    let length = u32::try_from(record.len())?;
    let twin = twin(name);
    let doubled = |body: &[u8]| -> Result<Vec<u8>, Box<dyn Error>> {
        let mut entries: Vec<Entry> = vec![
            (twin.as_str(), body, Stored),
            (name.as_str(), record.as_slice(), Stored),
        ];
        entries.extend(rest.iter().copied());
        Ok(renamed(written(&entries)?, &twin, name))
    };
    let pads: Vec<String> = (0..512 - good.len())
        .map(|index| format!("pad/{index}.txt"))
        .collect();
    let mut many: Vec<Entry> = good
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice(), Stored))
        .collect();
    let mut low: Vec<Entry> = vec![(name.as_str(), record.as_slice(), Stored)];
    low.extend(rest.iter().copied());
    low.push((twin.as_str(), failed, Stored));
    many.extend(pads.iter().map(|pad| (pad.as_str(), &b""[..], Stored)));
    many.push(("~ad/0.txt", &b""[..], Stored));
    let zeros = vec![0; MAX_UNPACKED + 1];
    let mut hidden: Vec<Entry> = vec![("pad/big.bin", zeros.as_slice(), Deflated)];
    hidden.extend(good.iter().map(|(n, b)| (n.as_str(), b.as_slice(), Stored)));
    hidden.push(("~ad/big.bin", &b""[..], Stored));
    Ok(vec![
        (
            "a stored record of 8 MiB with a wrong check sum",
            patched(
                first(&padded(record, MAX_RECORD, b""), Stored)?,
                14,
                16,
                |sum| sum ^ 1,
            )?,
            BROKEN,
        ),
        (
            "a stored record of 8 MiB and one byte of space",
            first(&padded(record, MAX_RECORD + 1, b""), Stored)?,
            LARGE,
        ),
        (
            "a record padded to 8 MiB, then other bytes",
            first(&padded(record, MAX_RECORD, b"garbage"), Stored)?,
            LARGE,
        ),
        (
            "a record padded to 8 MiB, then bytes that are not UTF-8",
            first(&padded(record, MAX_RECORD, &[0xff, 0xfe]), Stored)?,
            LARGE,
        ),
        (
            "a deflated record of 8 MiB with a wrong check sum",
            patched(
                first(&padded(record, MAX_RECORD, b""), Deflated)?,
                14,
                16,
                |sum| sum ^ 1,
            )?,
            BROKEN,
        ),
        (
            "a deflated record that states 8 MiB and unpacks to more",
            patched(
                first(&padded(record, MAX_RECORD + 16, b""), Deflated)?,
                22,
                24,
                |_| max,
            )?,
            BROKEN,
        ),
        (
            "a deflated record that states its own length and unpacks to more",
            patched(
                first(&padded(record, record.len() + 4096, b""), Deflated)?,
                22,
                24,
                |_| length,
            )?,
            BROKEN,
        ),
        (
            "a record that is not UTF-8",
            first(&padded(record, record.len(), &[0xff]), Stored)?,
            NOT_TEXT,
        ),
        (
            "a stored record that states more than 8 MiB and holds fewer bytes",
            patched(first(record, Stored)?, 22, 24, |_| max + 1)?,
            LARGE,
        ),
        (
            "two entries with one name, the first not JSON",
            doubled(b"{bad")?,
            DOUBLED,
        ),
        (
            "two entries with one name, the first a failed record",
            doubled(failed)?,
            DOUBLED,
        ),
        (
            "513 entries with 512 names",
            renamed(written(&many)?, "~ad/0.txt", "pad/0.txt"),
            DOUBLED,
        ),
        (
            "a doubled name hides an entry of more than 64 MiB",
            renamed(written(&hidden)?, "~ad/big.bin", "pad/big.bin"),
            DOUBLED,
        ),
        (
            "a record, then a failed record with one name behind a count that leaves it out",
            counted(
                renamed(written(&low)?, &twin, name),
                u16::try_from(good.len())?,
            )?,
            NOT_PLAIN,
        ),
        (
            "an encrypted record",
            patched(first(record, Stored)?, 6, 8, |flags| flags | 1)?,
            UNOPENABLE,
        ),
    ])
}
